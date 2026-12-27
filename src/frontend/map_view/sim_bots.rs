//! Bot AI weapon cooldowns, aim spread, triggers, and per-tick stepping.

use super::sim::{
    NavPathMode, compute_og_fasttrace_path, compute_og_recursive_path,
    compute_reverse_dijkstra_path, find_og_jump_path_to_target, find_og_ledge_drop_path,
};
use super::types::*;
use super::*;

/// Returns `true` when `SHINE_AI_TRACE` is set to `1`/`true`/`yes` or `SHINE_AI_TRACE_OUT` is set.
/// Checked once per process so tracing has zero overhead when disabled.
fn ai_trace_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        if std::env::var("SHINE_AI_TRACE_OUT")
            .ok()
            .is_some_and(|v| !v.trim().is_empty())
        {
            return true;
        }
        std::env::var("SHINE_AI_TRACE")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
    })
}

// ApplyBotArrivalBraking (100dcaa0) acts on 3D speed before the movement command.
pub(super) fn apply_arrival_braking(velocity: &mut [f32; 3]) {
    let speed = velocity.iter().map(|v| v*v).sum::<f32>().sqrt();
    *velocity = if speed <= 120. { [0.; 3] } else { velocity.map(|v| v * ((speed - 120.) / speed)) };
}

fn ai_trace_step_sec() -> f32 {
    static STEP: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *STEP.get_or_init(|| {
        std::env::var("SHINE_AI_TRACE_STEP")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|&v| v.is_finite() && v > 0.0)
            .unwrap_or(0.0)
    })
}

fn write_ai_trace_line(line: &str) {
    #[cfg(not(target_os = "emscripten"))]
    {
        use std::io::Write;
        static OUT_FILE: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> =
            std::sync::OnceLock::new();
        let out = OUT_FILE.get_or_init(|| {
            let path = std::env::var("SHINE_AI_TRACE_OUT").ok()?;
            let trimmed = path.trim();
            if trimmed.is_empty() {
                return None;
            }
            let file = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(trimmed)
                .ok()?;
            Some(std::sync::Mutex::new(file))
        });
        if let Some(lock) = out {
            if let Ok(mut file) = lock.lock() {
                let _ = writeln!(file, "{line}");
                let _ = file.flush();
            }
            return;
        }
    }
    crate::frontend::log_line(line);
}

/// Returns the bitmask of owned non-pistol weapons with sufficient ammo (`1..=8`),
/// mirroring OG `GetEntityUsableWeaponsMask` (`0x100c0c80:28`).
/// Supersonic (`8`) shares cell ammo slot `6` and requires `ammo[6] > sonic_shot_size`.
pub(super) fn bot_usable_weapons_mask(bot: &BotActor, sonic_shot_size: i32) -> u32 {
    let mut mask = 0u32;
    for w in 1..9usize {
        let has_ammo = if w == 8 {
            bot.ammo[6] > sonic_shot_size
        } else {
            bot.ammo[w] > 0
        };
        if bot.owned_weapons[w] && has_ammo {
            mask |= 1u32 << w;
        }
    }
    mask
}

/// Computes the next bot fire cooldown matching OG `ShineEng.dll` `AICallback_*_Fire_Check*`
/// (`0x100af630`–`0x100b6360`) and `CheckBotWeaponFireConditions` (`0x100af3b0`).
///
/// Weapon animation interval and skill delay run in parallel (`max`, not `+`).
/// Burst/pause applies for `skill < 9` on MG/Elektra tier-0 visible and LOS-lost branches,
/// and on Hyperblaster LOS-lost branches.
pub(super) fn bot_weapon_fire_cooldown(
    weapon_idx: usize,
    skill: u8,
    wdef_interval: f32,
    rifle_delay: f32,
    fire_variant: u8,
    visible: bool,
    burst_elapsed: &mut f32,
    pause_remaining: &mut f32,
) -> f32 {
    let skill = skill.min(9);
    let skill_delay = f32::from(9 - skill);
    let use_burst_pause = skill < 9
        && ((matches!(weapon_idx, 1 | 7) && (fire_variant == 0 || !visible))
            || (weapon_idx == 6 && !visible));
    match weapon_idx {
        // Pistol (`0x100b5b60`): parallel `max(wdef_interval, (9 - skill) * 0.22s)`.
        0 => wdef_interval.max(skill_delay * 0.22),
        // Machinegun (`0x100af630`/`0x100afa60`), Hyperblaster (`0x100b0e60`/`0x100b1370`),
        // and Elektra (`0x100b5f30`/`0x100b6360`).
        1 | 6 | 7 => {
            if use_burst_pause {
                *burst_elapsed += wdef_interval;
                let burst_limit = 1.5 + f32::from(skill) * 0.2;
                if *burst_elapsed >= burst_limit {
                    *burst_elapsed = 0.0;
                    *pause_remaining = skill_delay * 0.2;
                }
            } else {
                *burst_elapsed = 0.0;
                *pause_remaining = 0.0;
            }
            wdef_interval
        }
        // Shotgun (`0x100b0050` / `0x100b0410`): parallel `max(wdef_interval, 0.35, (9 - skill) * 0.20s)`.
        2 => wdef_interval.max(0.35).max(skill_delay * 0.20),
        // Grenade launcher (`0x100b2440` / `0x100b2720`) / Rocket launcher (`0x100b2da0` / `0x100b30a0`)
        // / Supersonic (`0x100b5840`): parallel `max(wdef_interval, (9 - skill) * 0.35s)`.
        // Preserves RL skill-0 cooldown fix unless `legacy_og_bugs_enabled()`.
        3 | 5 | 8 => {
            if crate::engine::bot_logic::legacy_og_bugs_enabled() && weapon_idx == 5 && skill == 0 {
                wdef_interval
            } else {
                wdef_interval.max(skill_delay * 0.35)
            }
        }
        // Rifle (`0x100b07c0` / `0x100b0aa0`): parallel `max(wdef_interval, rifle_delay, (9 - skill) * 0.20s)`.
        4 => wdef_interval.max(rifle_delay).max(skill_delay * 0.20),
        _ => wdef_interval.max(0.35).max(skill_delay * 0.20),
    }
}

/// Returns the minimum `dot(forward, dir_to_target)` required before a bot pulls the trigger,
/// matching OG `ShineEng.dll` `AICallback_*_Fire_Check*` (`0x100af630`–`0x100b6360`).
pub(super) fn bot_weapon_aim_dot_threshold(weapon_idx: usize, skill: u8) -> f32 {
    match weapon_idx {
        6 => 0.65,                                   // Hyperblaster (`0x100b0e60` / `0x100b1370`)
        0 | 1 | 7 => 0.75,                           // Pistol, Machinegun, Elektra
        2 => if skill <= 4 { 0.75 } else { 0.85 },   // Shotgun (`0x100b0050` vs `0x100b0410`)
        3 => 0.85,                                   // Grenade launcher (`0x100b2440` / `0x100b2720`)
        5 => if skill <= 3 { 0.85 } else { 0.75 },   // Rocket launcher (`0x100b2da0` vs `0x100b3840`)
        4 => 0.95,                                   // Sniper rifle (`0x100b07c0` / `0x100b0aa0`)
        8 => 10.0_f32.to_radians().cos(),            // Supersonic (`0x100b5840`: Euclidean angle < 10 deg)
        _ => 0.75,
    }
}

/// Steps `current_yaw` toward `target_yaw` along the shortest angular arc, clamped to
/// `max_step_deg` (`32.0` deg/tick in `UpdateBotMovementAndAimControls` `0x100ce580`).
pub(super) fn bot_turn_toward_yaw(current_yaw: f32, target_yaw: f32, max_step_deg: f32) -> f32 {
    let mut delta = target_yaw - current_yaw;
    while delta > 180.0 { delta -= 360.0; }
    while delta < -180.0 { delta += 360.0; }
    let step = delta.clamp(-max_step_deg, max_step_deg);
    let mut result = current_yaw + step;
    while result > 180.0 { result -= 360.0; }
    while result < -180.0 { result += 360.0; }
    result
}

/// Predicts a 3D projectile target world position matching OG `PredictBotProjectileTargetPos`
/// (`0x100af1b0`), `HB_0/1/2`, `GL_0/1`, and `RL_0/1/2/3`.
pub(super) fn predict_bot_projectile_aim(
    start: [f32; 3],
    target_eye: [f32; 3],
    target_vel: [f32; 3],
    target_on_ground: bool,
    ground_vel: [f32; 3],
    weapon_idx: usize,
    fire_variant: u8,
    projectile_speed: f32,
    gravity: f32,
    seed: u32,
) -> [f32; 3] {
    let delta = [
        target_eye[0] - start[0],
        target_eye[1] - start[1],
        target_eye[2] - start[2],
    ];
    let dist = len3(delta);
    // No lead on Supersonic (`8`), HB_0, GL_0, or RL_0.
    if dist < 1e-4 || weapon_idx == 8 || fire_variant == 0 {
        return target_eye;
    }
    let mut rng = seed ^ 0xa511_e9b3;
    let (lead_speed, jitter_min, z_bias, use_full_predict) = match (weapon_idx, fire_variant) {
        (3, 1) => ((projectile_speed * 0.7).max(1.0), 0.92, 0.0, true),
        (5, 1) => (projectile_speed.max(1.0), 0.90, -10.0, false),
        (5, 2 | 3) => (projectile_speed.max(1.0), 0.92, 0.0, true),
        (6, 1) => (projectile_speed.max(1.0), 0.92, 0.0, false),
        (6, 2) => (projectile_speed.max(1.0), 0.92, 0.0, true),
        _ => (projectile_speed.max(1.0), 1.0, 0.0, false),
    };
    let jitter = jitter_min + (1.0 - jitter_min) * lcg_unit_f32(&mut rng);
    let t = (dist / lead_speed) * jitter;
    let (vx, vy, vz, lat_x, lat_y) = if !use_full_predict {
        // Linear `vel * t` (`HB_1` `0x100b1370`, `RL_1` `0x100b30a0`).
        (target_vel[0], target_vel[1], target_vel[2], 0.0, 0.0)
    } else {
        let (vx, vy, vz) = if target_on_ground {
            (
                target_vel[0] + ground_vel[0],
                target_vel[1] + ground_vel[1],
                target_vel[2] + ground_vel[2],
            )
        } else {
            (target_vel[0], target_vel[1], target_vel[2] - gravity * t * 0.5)
        };
        // Lateral perpendicular jitter matching `PredictBotProjectileTargetPos` (`0x100af1b0`).
        let v_xy = vx.hypot(vy);
        let (lx, ly) = if v_xy > 1e-3 {
            let lat = 320.0 * t * (lcg_unit_f32(&mut rng) - 0.5) * 0.1;
            (lat * (vy / v_xy), lat * (-vx / v_xy))
        } else {
            (0.0, 0.0)
        };
        (vx, vy, vz, lx, ly)
    };
    [
        target_eye[0] + vx * t + lat_x,
        target_eye[1] + vy * t + lat_y,
        target_eye[2] + vz * t + z_bias,
    ]
}

/// Resolves the lead aim point matching OG `AICallback_HYPERBLASTER_Fire_Check_1/2`
/// (`0x100b1370`/`0x100b1b40`), `AICallback_GLAUNCHER_Fire_Check_1` (`0x100b2720`),
/// and `AICallback_RLAUNCHER_Fire_Check_1/2/3` (`0x100b30a0`/`0x100b3840`/`0x100b40c0`).
///
/// - When `clamp_target_move` is true (`GL_1`, `HB_2`, `RL_2`, `RL_3`), clamps `predicted_pos`
///   against world collision along `target_pos -> predicted_pos`.
/// - `hit_tolerance` is `0.0` (exact clear trace only) for `HB_1/2`, `GL_1`, `RL_1/2`,
///   and `missile_radius * 0.7 + 8.0` for `RL_3` (`0x100b40c0:224`).
pub(super) fn resolve_projectile_lead_aim_point(
    start: [f32; 3],
    target_pos: [f32; 3],
    mut predicted_pos: [f32; 3],
    clamp_target_move: bool,
    hit_tolerance: f32,
    mut trace_hit: impl FnMut([f32; 3], [f32; 3]) -> Option<[f32; 3]>,
) -> [f32; 3] {
    let within = |a: [f32; 3], b: [f32; 3], r: f32| {
        let dx = a[0] - b[0];
        let dy = a[1] - b[1];
        let dz = a[2] - b[2];
        dx.abs() <= r && dy.abs() <= r && dz.abs() <= r && dx * dx + dy * dy + dz * dz <= r * r
    };
    if clamp_target_move
        && let Some(hit) = trace_hit(target_pos, predicted_pos)
    {
        predicted_pos = hit;
    }
    match trace_hit(start, predicted_pos) {
        None => return predicted_pos,
        Some(hit) if hit_tolerance > 0.0 && within(hit, predicted_pos, hit_tolerance) => return hit,
        Some(_) => {}
    }
    let mid = [
        0.5 * (predicted_pos[0] + target_pos[0]),
        0.5 * (predicted_pos[1] + target_pos[1]),
        0.5 * (predicted_pos[2] + target_pos[2]),
    ];
    match trace_hit(start, mid) {
        None => return mid,
        Some(hit) if hit_tolerance > 0.0 && within(hit, mid, hit_tolerance) => return hit,
        Some(_) => {}
    }
    target_pos
}

/// Returns `true` when firing a rocket is unsafe on the LOS-lost branch (`FL_ONLADDER`),
/// matching `AICallback_RLAUNCHER_Fire_Check_3` (`0x100b40c0:653`).
pub(super) fn rocket_fire_blocked_for_safety(on_ladder: bool, los_lost: bool) -> bool {
    on_ladder && los_lost
}

/// Maps native `PickupKind` to the OG `EvaluateBotItemGoalScore` (`0x100c0d20`) item ID.
pub(super) fn pickup_kind_to_og_item_id(kind: &PickupKind) -> u32 {
    match kind {
        PickupKind::Medipack => 0,
        PickupKind::Health { amount, .. } => {
            if *amount >= 100 { 4 } else if *amount >= 50 { 3 } else if *amount >= 25 { 2 } else { 1 }
        }
        PickupKind::Ammo { weapon_idx, .. } => match weapon_idx {
            1 => 5,
            2 => 6,
            5 => 7,
            3 => 8,
            6 | 8 => 9,
            4 => 10,
            7 => 11,
            _ => 5,
        },
        PickupKind::Weapon { weapon_idx, .. } => match weapon_idx {
            6 => 14,
            8 => 15,
            7 => 16,
            1 => 17,
            2 => 18,
            3 => 20,
            5 => 22,
            4 => 25,
            _ => 17,
        },
        PickupKind::Powerup(PowerupKind::Fatality) => 0x1f,
        PickupKind::Powerup(PowerupKind::Boomer) => 0x20,
        PickupKind::Powerup(PowerupKind::Protector) => 0x21,
        PickupKind::Powerup(PowerupKind::Pack) => 0x24,
        PickupKind::Armor { amount, .. } => if *amount >= 100 { 0x1e } else { 0x1d },
    }
}

/// Scores an item pickup goal for a bot matching OG `EvaluateBotItemGoalScore` (`0x100c0d20`).
pub(super) fn evaluate_bot_item_goal_score(bot: &BotActor, item_type: u32) -> f32 {
    let hp = bot.health as f32;
    let unarmed = !bot.owned_weapons[1..].iter().any(|&w| w);
    let ammo_val = |slot: usize| bot.ammo[slot] as f32;
    let mut bonus = 0.0f32;
    match item_type {
        // Medipack
        0 => {
            if bot.medipacks > 0 {
                if hp >= 75.0 { -300.0 } else { (80.0 - hp) * 15.0 + 700.0 }
            } else if hp < 75.0 {
                (80.0 - hp) * 15.0 + 1500.0
            } else {
                1500.0
            }
        }
        // Health packs (small/med/large/mega)
        1..=4 => {
            if hp < 25.0 { 200.0 }
            else if hp < 50.0 { 100.0 }
            else if hp < 75.0 { 40.0 }
            else if hp < 100.0 { 105.0 - hp }
            else { 0.0 }
        }
        // Ammo: bullets(1), shells(2), rockets(5), grenades(3), cells(6), slugs(4), elektra(7)
        5 => 200.0 - ammo_val(1),
        6 => 50.0 - ammo_val(2),
        7 => 50.0 - ammo_val(5),
        8 => 54.0 - ammo_val(3),
        9 => 200.0 - ammo_val(6),
        10 => 30.0 - ammo_val(4),
        11 => 200.0 - ammo_val(7),
        // Weapons: Hyperblaster(6), Supersonic(8), Elektra(7), MG(1), SG(2), GL(3), RL(5), Rifle(4)
        14 => {
            if unarmed { bonus = 220.0; }
            bonus + if !bot.owned_weapons[6] { 175.0 } else { 200.0 - ammo_val(6) }
        }
        15 => {
            if unarmed { bonus = 120.0; }
            bonus + if !bot.owned_weapons[8] { 150.0 } else { 200.0 - ammo_val(6) }
        }
        16 => {
            if unarmed { bonus = 120.0; }
            bonus + if !bot.owned_weapons[7] { 750.0 } else { 200.0 - ammo_val(7) }
        }
        17 => {
            if unarmed { bonus = 170.0; }
            if (bot.owned_weapons[6] && bot.ammo[6] > 39)
                || (bot.owned_weapons[3] && bot.ammo[3] > 4)
                || (bot.owned_weapons[5] && bot.ammo[5] > 4)
            {
                return bonus + 10.0;
            }
            bonus + if !bot.owned_weapons[1] { 140.0 } else { 80.0 - ammo_val(1) }
        }
        18 => {
            if unarmed { bonus = 150.0; }
            if (bot.owned_weapons[6] && bot.ammo[6] > 39)
                || (bot.owned_weapons[3] && bot.ammo[3] > 4)
                || (bot.owned_weapons[5] && bot.ammo[5] > 4)
            {
                return bonus + 10.0;
            }
            bonus + if !bot.owned_weapons[2] { 160.0 } else { 50.0 - ammo_val(2) }
        }
        20 => {
            if unarmed { bonus = 150.0; }
            bonus + if !bot.owned_weapons[3] { 130.0 } else { 55.0 - ammo_val(3) }
        }
        22 => {
            if unarmed { bonus = 220.0; }
            bonus + if !bot.owned_weapons[5] { 180.0 } else { 60.0 - ammo_val(5) }
        }
        25 => {
            if unarmed { bonus = 200.0; }
            bonus + if !bot.owned_weapons[4] { 230.0 } else { 50.0 - ammo_val(4) }
        }
        // Powerups (boomer/protector/fatality/armor) and CTF flags (when valid for team)
        0x1f | 0x20 | 0x21 | 0x24 => 500.0,
        0x22 => if bot.roster.option(b"t") == Some(b"1") { 500.0 } else { 0.0 },
        0x23 => if bot.roster.option(b"t") == Some(b"2") { 500.0 } else { 0.0 },
        _ => 0.0,
    }
}

/// Uniform aim-position jitter matching OG `BotGenerateRandomAimOffset` (`0x10066d90`):
/// `x ∈ [-13, +13]`, `y ∈ [-13, +13]`, `z ∈ [-29, +29]`.
pub(super) fn bot_random_aim_offset(seed: u32) -> [f32; 3] {
    let mut rng = seed ^ 0x7f4a_7c15;
    let x = (lcg_unit_f32(&mut rng) - 0.5) * 2.0 * 13.0;
    let y = (lcg_unit_f32(&mut rng) - 0.5) * 2.0 * 13.0;
    let z = (lcg_unit_f32(&mut rng) - 0.5) * 2.0 * 29.0;
    [x, y, z]
}

/// Applies OG bot angular aim wobble (`UpdateBotMovementAndAimControls` `0x100ce580`)
/// including proportional undershoot error and additive wobble, plus weapon spread
/// (`ServerFireHitscanAndSpawnImpact` `0x1011b060`) to a normalized aim vector.
pub(super) fn bot_apply_og_aim_and_spread(
    dir: [f32; 3],
    weapon_idx: usize,
    skill: u8,
    rules: &WeaponRulesOverrides,
    seed: u32,
) -> [f32; 3] {
    let mut rng = seed ^ 0x9e37_79b9;
    let mut next_centered = || lcg_unit_f32(&mut rng) - 0.5;
    let len_xy = dir[0].hypot(dir[1]);
    let (right, up) = if len_xy > 1e-4 {
        let r = [-dir[1] / len_xy, dir[0] / len_xy, 0.0];
        (r, cross3(dir, r))
    } else {
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
    };
    // Skill-scaled angular error: f = 10 - skill.
    // Additive wobble: (rand01 - 0.5) * f * (0.1*f + 1) * 0.5 deg.
    // Proportional undershoot gain: (rand01 - 0.7) * f * (0.2*f + 1) * 0.008.
    let f = 10.0 - f32::from(skill.min(9));
    let wobble_deg = f * (f * 0.1 + 1.0) * 0.5;
    let wobble_tan = (wobble_deg.to_radians()).tan();
    let prop_scale = f * (f * 0.2 + 1.0) * 0.008;
    let mut wx = next_centered() * wobble_tan + (next_centered() - 0.2) * prop_scale;
    let mut wy = next_centered() * wobble_tan + (next_centered() - 0.2) * prop_scale;
    // Weapon spread (`ServerFireHitscanAndSpawnImpact` `0x1011b060`): 2 * (rand - 0.5) * spread / 8192.
    let (hs, vs) = match weapon_idx {
        0 if rules.og_inaccuracy => (rules.pistol_hspread, rules.pistol_vspread),
        1 if rules.og_inaccuracy => (rules.machinegun_hspread, rules.machinegun_vspread),
        2 => (rules.shotgun_hspread, rules.shotgun_vspread),
        _ => (0, 0),
    };
    if hs > 0 || vs > 0 {
        wx += next_centered() * 2.0 * (hs as f32 / 8192.0);
        wy += next_centered() * 2.0 * (vs as f32 / 8192.0);
    }
    let raw = [
        dir[0] + right[0] * wx + up[0] * wy,
        dir[1] + right[1] * wx + up[1] * wy,
        dir[2] + right[2] * wx + up[2] * wy,
    ];
    let len = len3(raw).max(1e-6);
    [raw[0] / len, raw[1] / len, raw[2] / len]
}


impl LoadedMap {
    /// Apply the same approximate trigger rules used by the local player.
    pub(super) fn step_bot_triggers(&self, bot: &mut BotActor, dt: f32) -> Vec<(&'static str, [f32; 3])> {
        let mut sounds = Vec::new();
        bot.teleport_cooldown = (bot.teleport_cooldown - dt).max(0.0);
        bot.jumppad_cooldown = (bot.jumppad_cooldown - dt).max(0.0);
        bot.hurt_cooldown = (bot.hurt_cooldown - dt).max(0.0);
        if bot.teleport_cooldown <= 0.0 {
            if let Some(tp) = self.check_teleport(bot.feet) {
                let old_pos = bot.feet;
                bot.feet = tp.dest_origin;
                bot.yaw = tp.dest_yaw;
                bot.on_ground = false;
                bot.velocity = if let Some(max_speed) = tp.max_speed.filter(|&s| s > 0.0) {
                    let speed = bot.velocity.iter().map(|v| v * v).sum::<f32>().sqrt().min(max_speed);
                    let yaw = tp.dest_yaw.to_radians();
                    [yaw.cos() * speed, yaw.sin() * speed, 0.0]
                } else { [0.0; 3] };
                bot.teleport_cooldown = 0.25;
                bot.patrol_target = None;
                bot.patrol_previous = None;
                sounds.push(("misc/tele_in.wav", old_pos));
                sounds.push(("misc/tele_out.wav", tp.dest_origin));
            }
        }
        if let Some(jp) = self.check_jumppad(bot.feet) {
            if jp.continuous_push {
                let blend = (dt * 6.0).min(1.0);
                for i in 0..3 {
                    bot.velocity[i] += (jp.velocity[i] - bot.velocity[i]) * blend;
                }
                bot.on_ground = false;
            } else if bot.jumppad_cooldown <= 0.0 {
                bot.velocity = jp.velocity;
                bot.on_ground = false;
                bot.jumppad_cooldown = 0.15;
                sounds.push(("misc/jumppad_1.wav", bot.feet));
            }
        }
        if bot.hurt_cooldown <= 0.0 {
            if let Some((damage, interval)) = self.check_hurt(bot.feet) {
                let previous = bot.health;
                if damage < 0 {
                    // ApplyEntityDamageAndKnockback (0x101131e0): negative dmg heals up to 2 * max_health.
                    bot.health = (bot.health - damage).min(200);
                } else {
                    bot.health = (bot.health - damage).max(0);
                    bot.queue_damage_voice(previous);
                }
                bot.hurt_cooldown = interval;
                if bot.health == 0 {
                    bot.respawn_timer = BOT_RESPAWN_DELAY;
                    bot.deaths = bot.deaths.saturating_add(1);
                    bot.frags = bot.frags.saturating_sub(1);
                }
            }
        }
        sounds
    }

    /// Basic fallback behavior, not an interpreter for the loaded AI records.
    /// Team mode currently assumes the local player belongs to team 1.
    pub fn set_sim_time(&self, t: f32) {
        self.last_time.set(t);
    }

    pub fn step_bots(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>) -> BotStepResult {
        self.step_bots_with_rules(player_feet, team_game, impossible, dt, ctf, &WeaponRulesOverrides::default())
    }

    pub fn step_bots_with_rules(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>, rules: &WeaponRulesOverrides) -> BotStepResult {
        self.step_bots_with_rules_and_projectiles(player_feet, 100.0, team_game, impossible, dt, ctf, rules, &[])
    }

    /// Check `CheckBotEvasionStrafePosClear` (`0x100bda90`):
    /// step up 18 units, verify 32-unit midpoint and 64-unit endpoint horizontal clearance,
    /// and require solid floor within 80 units below so bots do not strafe off ledges.
    /// Returns true when `pos` lies inside a lift/elevator shaft (`func_plat` / entity type `0x46`
    /// in OG `AdvanceBotWaypointIndex` `0x100de9f0`), so waypoint advancement only holds for vertical
    /// floor changes on real elevators and never freezes bots on static ramps or stairs.
    pub(super) fn waypoint_on_lift(&self, pos: [f32; 3]) -> bool {
        self.lifts.iter().any(|l| {
            // Only vertical elevators/lifts carry bots between floors; horizontal sliding gates/doors
            // (e.g. `dem`/`dem_dom` `gate` with `dir=[1,0,0]`) must never trigger lift holds.
            let travel_z = l.direction[2] * l.distance;
            if travel_z.abs() < 32.0 {
                return false;
            }
            let height = l.bounds_max[2] - l.bounds_min[2];
            let z0 = l.bounds_min[2].min(l.bounds_min[2] + travel_z) - 64.0;
            let z1 = (l.bounds_min[2] + height)
                .max(l.bounds_min[2] + height + travel_z)
                + 64.0;
            pos[0] >= l.bounds_min[0] - 24.0
                && pos[0] <= l.bounds_max[0] + 24.0
                && pos[1] >= l.bounds_min[1] - 24.0
                && pos[1] <= l.bounds_max[1] + 24.0
                && pos[2] >= z0
                && pos[2] <= z1
        })
    }

    /// Resolve a serialized moving-ground refpoint against its named mover.
    /// Ambiguous coordinates or mover names are left unchanged rather than
    /// attributing a waypoint to the wrong entity.
    ///
    /// Matches OG `EntityMoveAttachedChildren` (`0x1004bee0:82-104`) and
    /// `CWaypointCluster::RecomputeWaypointClusterCenter` (`0x10110a10:49-54`):
    /// `live_pos = pGround_obj->aOrigin + node->aCargo_origin` (`lift.translation() + cargo_origin`).
    pub(super) fn live_waypoint_position(&self, pos: [f32; 3]) -> [f32; 3] {
        if self.lifts.is_empty() { return pos; }
        let mut points = self.bot_patrol_graph.iter().filter(|point| point.origin == pos);
        let Some(point) = points.next() else { return pos };
        if points.next().is_some() { return pos; }
        let Some(name) = point.ground_target_name.as_deref() else { return pos };
        let mut lifts = self.lifts.iter().filter(|lift| {
            lift.targetname.as_deref().is_some_and(|target| target.as_bytes().eq_ignore_ascii_case(name))
        });
        let Some(lift) = lifts.next() else { return pos };
        if lifts.next().is_some() { return pos; }
        let base = point.cargo_origin.unwrap_or(pos);
        let delta = lift.translation();
        std::array::from_fn(|i| base[i] + delta[i])
    }

    /// Current position-only cursor heuristic, not the original
    /// `AdvanceBotWaypointIndex` (`0x100de9f0`). The original tracks refpoint
    /// identities, mover associations and descriptor types; the positional
    /// height hold below can retain a stale lower-floor node on a moving lift.
    pub(super) fn advance_nav_path_cursor(&self, bot: &mut BotActor) {
        if bot.on_ground
            && bot.active_nav_path.get(bot.nav_path_cursor).is_some_and(|&wp| {
                (wp[2] - bot.feet[2]).abs() > 160.0
                    && !self.waypoint_on_lift(self.live_waypoint_position(wp))
                    && !self.player_on_ladder(wp)
            })
        {
            bot.active_nav_path.clear();
            bot.nav_path_cursor = 0;
            bot.nav_path_target = None;
            bot.ai.nav_jump_point = None;
            return;
        }
        while bot.nav_path_cursor + 1 < bot.active_nav_path.len() {
            let stored_wp = bot.active_nav_path[bot.nav_path_cursor];
            let wp = self.live_waypoint_position(stored_wp);
            let next_wp = self.live_waypoint_position(bot.active_nav_path[bot.nav_path_cursor + 1]);
            let wp_on_lift = self.waypoint_on_lift(wp);
            let next_floor_reached = (next_wp[2] - bot.feet[2]).abs() < 64.0;
            let hold_for_lift = wp_on_lift && !next_floor_reached;
            let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
            let lift_exit_ready = wp_on_lift && next_floor_reached && d_xy <= 96.0;
            // Long-range jump-pad / teleporter edges (e.g. `blade` `#460 -> #505`,
            // `d_xy = 1373u, dz = +222u`): do not mark the launch node reached while
            // still 48u away or 50u below it, which otherwise advances to the landing
            // node and immediately wipes the path on `|dz| > 160u`.
            let edge_xy = (next_wp[0] - wp[0]).hypot(next_wp[1] - wp[1]);
            let edge_dz = (next_wp[2] - wp[2]).abs();
            // Exact OG `HasBotReachedPathDescriptor` (`0x100d6fd0:149-163`): for downward
            // `CHANGE_BY_POINT_AND_FLY` ledge-drop descriptors, advance only once airborne
            // (or already past halfway / at landing floor height).
            let is_drop_edge = !wp_on_lift && next_wp[2] < wp[2] - 96.0;
            let is_jump_wp = bot.ai.nav_jump_point.is_some_and(|jp| {
                (wp[0] - jp[0]).hypot(wp[1] - jp[1]) < 8.0 && (wp[2] - jp[2]).abs() < 8.0
            });
            let is_transit_edge = !wp_on_lift && !is_drop_edge && (edge_xy > 400.0 || edge_dz > 160.0);
            let next_d_xy = (next_wp[0] - bot.feet[0]).hypot(next_wp[1] - bot.feet[1]);
            let bot_center_z = bot.feet[2] + 30.0;
            let bot_on_ladder = self.player_on_ladder(bot.feet);
            let wp_on_ladder = self.player_on_ladder(wp);
            let reached_wp = if is_jump_wp {
                // Hold the jump launch waypoint until airborne so the `<= 40u` jump trigger fires.
                (!bot.on_ground && d_xy <= 48.0) || next_d_xy < edge_xy * 0.5
            } else if is_drop_edge {
                (!bot.on_ground && (d_xy <= 40.0 || bot.feet[2] < wp[2] - 48.0))
                    || next_d_xy < edge_xy * 0.5
                    || (bot.feet[2] - next_wp[2]).abs() < 64.0
            } else if is_transit_edge {
                (d_xy <= 16.0 && (wp[2] - bot.feet[2]).abs() < 32.0)
                    || next_d_xy < edge_xy * 0.5
            } else if wp_on_ladder {
                (bot_on_ladder || bot.on_ground) && d_xy <= 48.0 && (wp[2] - bot.feet[2]).abs() < 64.0
            } else if !bot.on_ground && bot_on_ladder && bot.feet[2] < wp[2] - 26.0 {
                // Exact OG `HasBotReachedPathDescriptor` (`0x100d6fd0:50-59`): do not mark a
                // higher non-ladder waypoint reached while still climbing airborne on a ladder.
                false
            } else {
                // Graph waypoints sit at `floor_z + 30.0` (OG `HasBotReachedPathDescriptor`
                // `0x100d6fd0:102`, `_DAT_10156410 = 30.0`): upward tolerance `+20u` so a
                // +32u ledge is not prematurely marked reached, downward `-80u` so jump apex
                // still advances past floor nodes.
                let dz_to_center = wp[2] - bot_center_z;
                d_xy <= 48.0 && (-94.0..=20.0).contains(&dz_to_center)
            };
            if (reached_wp || lift_exit_ready) && !hold_for_lift {
                bot.nav_path_cursor += 1;
            } else {
                break;
            }
        }
    }

    pub(super) fn compute_bot_nav_path(
        &self,
        bot_idx: usize,
        bot_feet: [f32; 3],
        bot_health: i32,
        patrol_turn: usize,
        visible_hops: &std::collections::HashMap<usize, u8>,
        target_point: [f32; 3],
        fast_rand_idx: &mut u8,
    ) -> (Vec<[f32; 3]>, Option<[f32; 3]>) {
        let mode = NavPathMode::from_env();
        let mut seed = (bot_idx as u32).wrapping_mul(0x9e37_79b9)
            ^ self.rotator_time.to_bits()
            ^ (patrol_turn as u32);
        let path = match mode {
            NavPathMode::OgFastTrace => compute_og_fasttrace_path(
                &self.bot_patrol_graph,
                bot_feet,
                target_point,
                fast_rand_idx,
            ),
            NavPathMode::OgRecursive => compute_og_recursive_path(
                &self.bot_patrol_graph,
                bot_feet,
                target_point,
                &mut seed,
            ),
            NavPathMode::ReverseDijkstra => compute_reverse_dijkstra_path(
                &self.bot_patrol_graph,
                bot_feet,
                target_point,
                |a, b| {
                    let start = [a[0], a[1], a[2] + 32.0];
                    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let dist = len3(d);
                    dist <= 1.0
                        || self
                            .trace_ray(start, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                            .is_none()
                },
            ),
        };
        if matches!(mode, NavPathMode::OgRecursive | NavPathMode::OgFastTrace)
            && !self.bot_patrol_graph.is_empty()
            && (path.is_empty() || path.len() > 15)
        {
            let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
            };
            let need_drop = if path.is_empty() {
                true
            } else {
                let start_rp_z = self
                    .bot_patrol_graph
                    .iter()
                    .min_by(|a, b| dist_sq(a.origin, bot_feet).total_cmp(&dist_sq(b.origin, bot_feet)))
                    .map_or(bot_feet[2], |p| p.origin[2]);
                let target_rp_z = self
                    .bot_patrol_graph
                    .iter()
                    .min_by(|a, b| {
                        dist_sq(a.origin, target_point).total_cmp(&dist_sq(b.origin, target_point))
                    })
                    .map_or(target_point[2], |p| p.origin[2]);
                target_rp_z + 100.0 < start_rp_z
            };
            // Exact OG `UpdateBotIdealNavigationAndCombat` (`0x100cb570:404-411`).
            if need_drop {
                let drop_path = find_og_ledge_drop_path(
                    &self.bot_patrol_graph,
                    visible_hops,
                    bot_feet,
                    target_point,
                    bot_health,
                    self.gravity,
                    self.movement.max_speed,
                    self.movement.max_air_speed,
                    self.movement.air_acceleration,
                    &mut seed,
                    |a, b| {
                        self.trace_world_box(a, b, [-16.0, -16.0, -30.0], [16.0, 16.0, 30.0])
                            .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                    },
                );
                if !drop_path.is_empty() && (path.is_empty() || drop_path.len() < path.len()) {
                    return (drop_path, None);
                }
            }
            // Exact OG `UpdateBotIdealNavigationAndCombat` (`0x100cb570:481-514`):
            // when neither recursive nor ledge-drop finds a path, try `FindBotJumpPathToTarget`.
            if path.is_empty() {
                let (jump_path, jump_pt) = find_og_jump_path_to_target(
                    &self.bot_patrol_graph,
                    visible_hops,
                    bot_feet,
                    target_point,
                    self.movement.jump_speed,
                    self.movement.max_speed,
                    self.gravity,
                    &mut seed,
                    |a, b| {
                        self.trace_world_box(a, b, [-16.0, -16.0, -30.0], [16.0, 16.0, 30.0])
                            .map_or((true, 0.0), |h| (h.start_solid, h.fraction))
                    },
                );
                if !jump_path.is_empty() {
                    return (jump_path, jump_pt);
                }
            }
        }
        (path, None)
    }

    /// Exact OG `IsBotAirborneOrFalling` (`0x100da6c0`) ground-probe check.
    fn is_bot_airborne_or_falling(&self, bot: &BotActor) -> bool {
        if bot.on_ground || bot.water_level != 0 {
            return false;
        }
        let probe = self.gravity * 0.1 + 18.0;
        let hit_ground = self.trace_ray(
            [bot.feet[0], bot.feet[1], bot.feet[2] + 1.0],
            [0.0, 0.0, -1.0],
            probe + 1.0,
        );
        match hit_ground {
            None => true,
            Some(hit) => {
                let dist = (bot.feet[2] + 1.0) - hit[2];
                let speed_sq = bot.velocity[0] * bot.velocity[0]
                    + bot.velocity[1] * bot.velocity[1]
                    + bot.velocity[2] * bot.velocity[2];
                let thresh = self.gravity * 0.33 + 320.0;
                dist > probe * 0.5 && speed_sq <= thresh * thresh
            }
        }
    }

    pub(super) fn bot_strafe_clear(&self, feet: [f32; 3], dir_xy: [f32; 2]) -> bool {
        let len = dir_xy[0].hypot(dir_xy[1]);
        if len < 1e-4 {
            return false;
        }
        let dx = dir_xy[0] / len;
        let dy = dir_xy[1] / len;
        let raised = [feet[0], feet[1], feet[2] + 18.0];
        let mid = [raised[0] + dx * 32.0, raised[1] + dy * 32.0, raised[2]];
        let probe = [raised[0] + dx * 64.0, raised[1] + dy * 64.0, raised[2]];
        if self.box_solid(mid, PLAYER_RADIUS, PLAYER_HEIGHT)
            || self.box_solid(probe, PLAYER_RADIUS, PLAYER_HEIGHT)
            || self.trace_ray(raised, [dx, dy, 0.0], 64.0).is_some()
        {
            return false;
        }
        let floor_probe = [probe[0], probe[1], probe[2] - 80.0];
        self.trace_ray(probe, [0.0, 0.0, -1.0], 80.0).is_some() || self.box_solid(floor_probe, PLAYER_RADIUS, 4.0)
    }

    pub fn step_bots_with_rules_and_projectiles(
        &mut self,
        player_feet: [f32; 3],
        player_health: f32,
        team_game: bool,
        impossible: bool,
        dt: f32,
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        rules: &WeaponRulesOverrides,
        active_projectiles: &[Projectile],
    ) -> BotStepResult {
        self.step_bots_with_player_aim(player_feet, player_health, team_game, impossible, dt,
            ctf, rules, active_projectiles, None, false)
    }

    pub(crate) fn step_bots_with_player_aim(
        &mut self,
        player_feet: [f32; 3],
        player_health: f32,
        team_game: bool,
        impossible: bool,
        dt: f32,
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        rules: &WeaponRulesOverrides,
        active_projectiles: &[Projectile],
        player_aim: Option<(usize, Option<usize>)>,
        player_notarget: bool,
    ) -> BotStepResult {
        if !dt.is_finite() || dt <= 0.0 { return BotStepResult::default(); }
        let mut bots = std::mem::take(&mut self.bots);
        let ladder_nodes: Vec<usize> = self
            .bot_patrol_graph
            .iter()
            .enumerate()
            .filter_map(|(i, n)| (n.poi_type == 7).then_some(i))
            .collect();
        let threats = std::cell::OnceCell::new();
        let team_of = |bot: &BotActor| bot.roster.option(b"t").map(|v| v.to_vec());
        let mut snapshot: Vec<_> = bots.iter().map(|b| (b.feet, b.health > 0, team_of(b))).collect();
        let snapshot_vel: Vec<_> = bots.iter().map(|b| (b.velocity, b.on_ground)).collect();
        let snapshot_yaw: Vec<_> = bots.iter().map(|b| b.yaw).collect();
        let snapshot_combat: Vec<_> = bots.iter().map(|b| (b.health, b.combat_target, b.frags)).collect();
        let snapshot_weapons: Vec<_> = bots.iter().map(|b| (b.active_weapon, b.owned_weapons, b.ammo)).collect();
        let lift_ground_vel = |feet: [f32; 3]| -> [f32; 3] {
            for lift in &self.lifts {
                let on_top = feet[0] >= lift.bounds_min[0] - PLAYER_RADIUS
                    && feet[0] <= lift.bounds_max[0] + PLAYER_RADIUS
                    && feet[1] >= lift.bounds_min[1] - PLAYER_RADIUS
                    && feet[1] <= lift.bounds_max[1] + PLAYER_RADIUS
                    && (feet[2] - lift.bounds_max[2]).abs() <= 8.0;
                if on_top {
                    return match lift.phase {
                        LiftPhase::Up => [
                            lift.direction[0] * lift.speed,
                            lift.direction[1] * lift.speed,
                            lift.direction[2] * lift.speed,
                        ],
                        LiftPhase::Down => [
                            -lift.direction[0] * lift.speed,
                            -lift.direction[1] * lift.speed,
                            -lift.direction[2] * lift.speed,
                        ],
                        LiftPhase::Bottom | LiftPhase::Waiting(_) => [0.0; 3],
                    };
                }
            }
            [0.0; 3]
        };
        let mut ctf_actors: Vec<crate::engine::ctf::Actor> = bots
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let team = match b.roster.option(b"t") {
                    Some(b"1") => crate::engine::ctf::Team::Blue,
                    Some(b"2") => crate::engine::ctf::Team::Red,
                    _ => return None,
                };
                Some(crate::engine::ctf::Actor {
                    id: i + 1,
                    team,
                    position: b.feet,
                    alive: b.health > 0,
                    deaths: b.deaths,
                })
            })
            .collect();
        // OG `AICallback_CTF_Commander_Think` (`0x10093ea0`) counts all alive `entity_type == 0x29`
        // teammates (including human players). Skip far-off synthetic test positions (`> 4000u`).
        if team_game && ctf.is_some() && player_feet.iter().all(|v| v.is_finite() && v.abs() < 4000.0) {
            ctf_actors.push(crate::engine::ctf::Actor {
                id: 0,
                team: crate::engine::ctf::Team::Blue,
                position: player_feet,
                alive: true,
                deaths: 0,
            });
        }
        // OG `AICallback_DOM_Commander_Think` (`0x100983e0`) stateful team role machine.
        if team_game && !self.dom_points.is_empty() {
            for team_num in [1u8, 2u8] {
                let team_bytes = if team_num == 1 { b"1" } else { b"2" };
                let mut dom_actors = Vec::new();
                if team_num == 1 && !player_notarget && player_feet.iter().all(|v| v.is_finite() && v.abs() < 4000.0) {
                    dom_actors.push(crate::engine::bot_logic::DomActorSnapshot {
                        id: 0,
                        team: 1,
                        alive: player_health > 0.0,
                        health: player_health,
                        armor: 0,
                        has_usable_weapon: true,
                    });
                }
                for (i, b) in bots.iter().enumerate() {
                    if snapshot[i].2.as_deref() == Some(&team_bytes[..]) {
                        let usable = bot_usable_weapons_mask(b, rules.sonic_shot_size) != 0;
                        dom_actors.push(crate::engine::bot_logic::DomActorSnapshot {
                            id: i + 1,
                            team: team_num,
                            alive: b.health > 0,
                            health: b.health as f32,
                            armor: b.armor,
                            has_usable_weapon: usable,
                        });
                    }
                }
                let owned_pts: Vec<usize> = self
                    .dom_points
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.owner_team == team_num)
                    .map(|(i, _)| i)
                    .collect();
                let unowned_pts = self.dom_points.len().saturating_sub(owned_pts.len());
                self.dom_commander.update_team(team_num, &dom_actors, &owned_pts, unowned_pts);
            }
        }
        let mut bot_damage = Vec::new();
        let mut breakable_damage = Vec::new();
        let mut button_damage = Vec::new();
        let mut player_damage = Vec::new();
        let mut player_damage_hits = Vec::new();
        let mut shots = Vec::new();
        let mut shot_yaws = Vec::new();
        let mut tick_fire_events: Vec<(usize, [f32; 3], [f32; 3])> = Vec::new();
        let mut spawns = Vec::new();
        let mut projectiles = Vec::new();
        let mut surface_sounds = Vec::new();
        let mut dropped_weapons = Vec::new();
        let mut death_splatters = Vec::new();
        let mut pending_corpses = Vec::new();
        let mut bot_kills = Vec::new();
        let mut bot_env_deaths = Vec::new();
        let mut bot_chat: Vec<(String, String)> = Vec::new();
        // Step `EE_*` (`0x1009fcf0..0x100a4760`) state machines across all bots when enabled
        // (or when tearing down previously active `EE_*` state after disabling cvar).
        let ee_active = self.ee_mode_active();
        let any_ee_state = ee_active
            || !self.ee_event_queue.is_empty()
            || bots.iter().any(|b| b.ai.ee.role != crate::engine::ee_logic::EeRole::Inactive);
        let ee_outputs: Vec<crate::engine::ee_logic::EeBotOutput> = if any_ee_state {
            let incoming = std::mem::take(&mut self.ee_event_queue);
            let now_ee = self.last_time.get().max(self.rotator_time);
            let ee_snaps: Vec<crate::engine::ee_logic::EeActorSnapshot> = bots
                .iter()
                .map(|b| {
                    let cur_wp = if self.bot_patrol_graph.is_empty() {
                        None
                    } else {
                        self.bot_patrol_graph
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, c)| {
                                let da = (a.origin[0] - b.feet[0]).powi(2)
                                    + (a.origin[1] - b.feet[1]).powi(2)
                                    + (a.origin[2] - (b.feet[2] + 30.0)).powi(2);
                                let dc = (c.origin[0] - b.feet[0]).powi(2)
                                    + (c.origin[1] - b.feet[1]).powi(2)
                                    + (c.origin[2] - (b.feet[2] + 30.0)).powi(2);
                                da.total_cmp(&dc)
                            })
                            .map(|(i, _)| i)
                    };
                    let cur_cluster = cur_wp.and_then(|i| self.bot_patrol_graph[i].cluster_idx);
                    crate::engine::ee_logic::EeActorSnapshot {
                        feet: b.feet,
                        yaw: b.yaw,
                        alive: b.health > 0,
                        on_ground: b.on_ground,
                        current_wp: cur_wp,
                        current_cluster: cur_cluster,
                    }
                })
                .collect();
            let mut next_queue = Vec::new();
            let mut outputs = Vec::with_capacity(bots.len());
            for (i, b) in bots.iter_mut().enumerate() {
                let model_bytes = b.roster.option(b"m").unwrap_or(&b.roster.logic);
                let per_bot_in: Vec<crate::engine::ee_logic::EeEvent> = incoming
                    .iter()
                    .copied()
                    .filter(|e| e.target_bot == i)
                    .collect();
                let mut rng_seed = now_ee.to_bits()
                    ^ (i as u32).wrapping_mul(0x9e37_79b9)
                    ^ (b.ai.ee.slot0 as u32);
                let mut r01 = || lcg_unit_f32(&mut rng_seed);
                let out = crate::engine::ee_logic::step_ee_bot(
                    i,
                    model_bytes,
                    b.ideal_profile.has_ee_main,
                    ee_active,
                    now_ee,
                    &mut b.ai.ee,
                    &ee_snaps,
                    &self.bot_patrol_graph,
                    &per_bot_in,
                    &mut r01,
                );
                next_queue.extend(out.outgoing_events.iter().copied());
                outputs.push(out);
            }
            self.ee_event_queue = next_queue;
            outputs
        } else {
            Vec::new()
        };
        // Shared helper for bot rocket jumping (`CheckBotCanRocketJump` `0x100e1a30`)
        // when navigating toward a waypoint significantly above the bot.
        let maybe_rocket_jump = |bot: &mut BotActor,
                                 index: usize,
                                 start: [f32; 3],
                                 goal: [f32; 3],
                                 distance: f32,
                                 now_sec: f32,
                                 projectiles: &mut Vec<Projectile>,
                                 shots: &mut Vec<([f32; 3], usize)>,
                                 shot_yaws: &mut Vec<f32>| {
            let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
            if goal[2] - bot.feet[2] > 48.0
                && distance < 256.0
                && bot.fire_cooldown <= 0.0
                && bot.can_rocket_jump(skill, rules)
            {
                bot.active_weapon = 5;
                bot.ammo[5] = (bot.ammo[5] - 1).max(0);
                bot.velocity[2] = 270.0;
                bot.on_ground = false;
                let wdef = WEAPONS[5];
                projectiles.push(Projectile::from_motion(
                    5, [bot.feet[0], bot.feet[1], bot.feet[2] + 16.0],
                    [0.0, 0.0, -wdef.projectile_speed], now_sec, Some(index),
                ));
                shots.push((start, 5));
                shot_yaws.push(bot.yaw);
                bot.fire_cooldown = wdef.fire_interval.max(0.35);
                bot.fire_animation_remaining = 0.132;
            }
        };
        for (index, bot) in bots.iter_mut().enumerate() {
            bot.pain_voice_cooldown = (bot.pain_voice_cooldown - dt).max(0.0);
            if bot.drop_weapon_pending {
                bot.drop_weapon_pending = false;
                dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
            }
            if bot.health <= 0 {
                // Removing the model on a gib does not stop dead-player
                // movement. ApplyPlayerGroundFriction (10121710) subtracts
                // 20 units/s per grounded dead-player command.
                // ThinkBotObject runs every 100 ms. A deadline inside a
                // movement dispatch creates two distinct dead-player commands.
                let start = self.entity_slots.time;
                let deadline = ((start + 0.001) * 10.).floor() * 0.1 + 0.1;
                let first = if deadline < start + dt - 0.001 { deadline - start } else { dt };
                for (part, slice) in [first, dt - first].into_iter().enumerate() {
                    if slice <= 0. { continue; }
                    if bot.on_ground && (part > 0 || bot.respawn_timer < BOT_RESPAWN_DELAY) {
                        let speed = bot.velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
                        bot.velocity = if speed > 20. {
                            bot.velocity.map(|v| v / speed * (speed - 20.))
                        } else { [0.; 3] };
                    }
                    if !bot.on_ground || bot.velocity != [0.; 3] {
                        self.step_player_with_actors(
                            &mut bot.feet, &mut bot.velocity, &mut bot.on_ground,
                            [0.; 2], false, false, 0., slice, &[],
                            &mut bot.knockback_time, &mut bot.landing_time,
                        );
                    }
                }
                // Fallback until objective/event execution is ported: treat the
                // S_Respawn attack request as held while dead. Button encoding
                // and the server deadline check are based on the original.
                crate::engine::bot_logic::update_command_button(&mut bot.respawn_button_state, true);
                let command = crate::engine::bot_logic::consume_attack_command(&mut bot.respawn_button_state);
                bot.respawn_timer -= dt;
                if bot.respawn_timer < 0.0 && command & 1 != 0 {
                    if !bot.gibbed {
                        pending_corpses.push((
                            bot.feet,
                            bot.velocity,
                            bot.on_ground,
                            bot.yaw,
                            (bot.death_variant % 6) as u8,
                            bot.death_raw_health,
                            bot.is_robotic(),
                            index,
                            bot.body_group_levels,
                        ));
                    }
                    let mut occupied = vec![player_feet];
                    occupied.extend(snapshot.iter().filter(|(_, alive, _)| *alive).map(|(feet, _, _)| *feet));
                    (bot.feet, bot.yaw) = self.choose_spawn(team_game, bot.roster.option(b"t"), &occupied);
                    for (other_idx, (ofeet, oalive, _)) in snapshot.iter().enumerate() {
                        if other_idx != index && *oalive
                            && (ofeet[0] - bot.feet[0]).abs() < PLAYER_RADIUS * 2.0
                            && (ofeet[1] - bot.feet[1]).abs() < PLAYER_RADIUS * 2.0
                            && ofeet[2] < bot.feet[2] + PLAYER_HEIGHT
                            && ofeet[2] + PLAYER_HEIGHT > bot.feet[2]
                        {
                            bot_damage.push((index, other_idx, 10_000));
                        }
                    }
                    spawns.push(bot.feet);
                    snapshot[index].0 = bot.feet;
                    snapshot[index].1 = true;
                    bot.health = 100;
                    bot.death_raw_health = 0;
                    bot.armor = 0;
                    bot.reset_body_damage();
                    bot.owned_weapons = [true, false, false, false, false, false, false, false, false];
                    bot.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
                    bot.velocity = [0.0; 3];
                    bot.on_ground = false;
                    bot.fire_cooldown = 1.0;
                    bot.fire_burst_elapsed = 0.0;
                    bot.fire_pause_remaining = 0.0;
                    bot.fire_animation_remaining = 0.0;
                    bot.aiming = false;
                    bot.aim_pitch = 0.0;
                    bot.switch_animation_remaining = 0.0;
                    bot.reload_sound_timer = None;
                    bot.hyperblaster_stop_timer = None;
                    bot.active_weapon = 0;
                    bot.pain_animation_remaining = 0.0;
                    bot.anim.reset(0, bot.yaw);
                    bot.pain_voice_cooldown = 0.0;
                    bot.stuck_time = 0.0;
                    bot.patrol_target = None;
                    bot.patrol_previous = None;
                    bot.last_enemy_pos = None;
                    bot.ctf_defend_returning = false;
                    bot.dom_active_point = None;
                    bot.dom_last_failed_point = None;
                    bot.ctf_defend_timer = 0.0;
                    bot.ctf_carrier_defend_target = None;
                    bot.last_enemy_lost_time = 0.0;
                    bot.deviation = Default::default();
                    bot.teleport_cooldown = 0.0;
                    bot.jumppad_cooldown = 0.0;
                    bot.hurt_cooldown = 0.0;
                    bot.respawn_button_state = 0;
                    bot.hit_location_damage = [0; 4];
                    bot.hit_location_bleed = [0; 4];
                    bot.bleed_drop_timer = 0.0;
                    bot.bleed_accum = 0.0;
                    bot.boomer_timer = 0.0;
                    bot.protector_timer = 0.0;
                    bot.protector_regen_timer = 0.0;
                    bot.fatality_timer = 0.0;
                    bot.medipacks = 0;
                    bot.gibbed = false;
                    bot.water_level = 0;
                    bot.air_timer = 20.0;
                    bot.drown_tick_timer = 0.0;
                    bot.underwater_sound_timer = 0.0;
                    bot.step_sound_cooldown = 0.0;
                    bot.bob_cycle = 0.0;
                    bot.active_pickup_target = None;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.find_item_think_timer = 0.0;
                    bot.walk_timeout = 0.0;
                    bot.combat_target = None;
                    bot.combat_target_elapsed = 0.0;
                    bot.fighting_pros_target = None;
                    let say_bank = std::mem::take(&mut bot.ai.say_bank);
                    bot.ai = crate::frontend::map_view::types::BotAiRuntimeState {
                        say_bank,
                        spawn_time: self.rotator_time,
                        ..Default::default()
                    };
                    surface_sounds.push(("misc/spawn.wav", bot.feet));
                }
                continue;
            }
            bot.boomer_timer = (bot.boomer_timer - dt).max(0.0);
            bot.fatality_timer = (bot.fatality_timer - dt).max(0.0);
            if bot.protector_timer > 0.0 {
                bot.protector_timer = (bot.protector_timer - dt).max(0.0);
                bot.protector_regen_timer += dt;
                if bot.protector_regen_timer >= 1.0 {
                    bot.protector_regen_timer -= 1.0;
                    bot.health = (bot.health + 5).min(200);
                    bot.armor = (bot.armor + 5).min(200);
                }
            }
            // Exact OG `AICallback_GetItems_Check` (`0x100b6ab0:33-42`).
            if bot.medipacks > 0
                && bot.health >= 1
                && bot.health < 75
                && (bot.health < 50
                    || (rules.tactical_mode && bot.hit_location_bleed.iter().any(|&b| b > 0)))
            {
                bot.medipacks -= 1;
                apply_medipack_tactical_healing(
                    &mut bot.health,
                    100,
                    &mut bot.hit_location_damage,
                    &mut bot.hit_location_bleed,
                    rules,
                );
            }
            if rules.tactical_mode {
                let bleed_dmg = tactical_bleed_dps(&bot.hit_location_bleed, rules) * dt;
                if bleed_dmg > 0.0 {
                    bot.bleed_drop_timer = (bot.bleed_drop_timer + bleed_dmg).min(rules.tct_drop_of_blood);
                    if bot.on_ground && bot.bleed_drop_timer >= rules.tct_drop_of_blood {
                        let kind = if bot.is_robotic() { SurfaceMarkKind::Oil } else { SurfaceMarkKind::Blood };
                        self.project_surface_mark(
                            [bot.feet[0], bot.feet[1], bot.feet[2] + 4.0],
                            [0.0, 0.0, 1.0],
                            10.0,
                            kind,
                            [1.0; 4],
                        );
                        bot.bleed_drop_timer = 0.0;
                    }
                    bot.bleed_accum += bleed_dmg;
                    let whole = bot.bleed_accum.floor() as i32;
                    if whole > 0 {
                        bot.bleed_accum -= whole as f32;
                        bot.apply_combat_damage(whole);
                        if bot.health == 0 {
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                            death_splatters.push((bot.feet, bot.is_robotic()));
                            bot_env_deaths.push(index);
                            continue;
                        }
                    }
                }
            }
            bot.fire_cooldown = (bot.fire_cooldown - dt).max(0.0);
            bot.fire_pause_remaining = (bot.fire_pause_remaining - dt).max(0.0);
            let prev_shots_len = shots.len();
            bot.fire_animation_remaining = (bot.fire_animation_remaining - dt).max(0.0);
            bot.switch_animation_remaining = (bot.switch_animation_remaining - dt).max(0.0);
            bot.pain_animation_remaining = (bot.pain_animation_remaining - dt).max(0.0);
            if let Some(ee_out) = ee_outputs.get(index) {
                bot.ai.ee_hull_radius_override = ee_out.hull_radius_override;
                bot.ai.ee_hull_min_z_offset = ee_out.hull_min_z_offset;
                bot.ai.ee_no_knockback = ee_out.no_knockback;
                if ee_out.grant_full_weapons {
                    // `GrantPlayerFullWeaponsAndAmmo` (`0x100a1a20`).
                    bot.owned_weapons = [true; 9];
                    bot.ammo = [200; 9];
                }
                if ee_out.trigger_gibs {
                    // `EE_MAN_Control_CheckChild` (`0x1009ff90`): `SNAP_EVENT_PLAYER_GIBS` for LR300.
                    bot.gibbed_now = true;
                    bot.gibbed = true;
                    death_splatters.push((bot.feet, bot.is_robotic()));
                    surface_sounds.push(("misc/gibs.wav", bot.feet));
                }
                if ee_out.trigger_fuckme_chat {
                    let now_say = self.last_time.get();
                    if now_say >= bot.ai.say_last_time + 5.0 {
                        bot.ai.say_burst_count = 0;
                    }
                    if bot.ai.say_burst_count < 3 {
                        if bot.ai.say_burst_count == 0 {
                            bot.ai.say_last_time = now_say;
                        }
                        bot.ai.say_burst_count = bot.ai.say_burst_count.saturating_add(1);
                        let name = String::from_utf8_lossy(
                            bot.roster.option(b"n").unwrap_or(&bot.roster.logic),
                        )
                        .into_owned();
                        bot_chat.push((name, "FUCKME".to_string()));
                    }
                }
                if ee_out.suppress_combat {
                    if let Some(slot) = ee_out.force_weapon_slot {
                        bot.active_weapon = slot.min(WEAPONS.len() - 1);
                    }
                    if ee_out.no_knockback {
                        bot.knockback_time = 0.0;
                    }
                    let mut wish = [0.0f32; 2];
                    let mut ee_pitch = 0.0f32;
                    if let Some(aim) = ee_out.aim_target {
                        let dx = aim[0] - bot.feet[0];
                        let dy = aim[1] - bot.feet[1];
                        let dz = aim[2] - (bot.feet[2] + PLAYER_EYE_HEIGHT);
                        let horiz = dx.hypot(dy);
                        if horiz > 1e-3 {
                            bot.yaw = dy.atan2(dx).to_degrees();
                        }
                        ee_pitch = (-dz.atan2(horiz.max(1e-3)).to_degrees()).clamp(-89.0, 89.0);
                    }
                    if !ee_out.hold_position
                        && let Some(target_pt) = ee_out.nav_target
                    {
                        let target_changed = ee_out.nav_repath
                            || bot.nav_path_target.is_none_or(|t| {
                                (t[0] - target_pt[0]).hypot(t[1] - target_pt[1]) > 48.0
                            });
                        if (target_changed || bot.nav_path_cursor >= bot.active_nav_path.len())
                            && !self.bot_patrol_graph.is_empty()
                        {
                            let mut fr = self.fast_rand_idx;
                            let vis = bot.visible_wp_cache.hops.clone();
                            let (path, jump_pt) = self.compute_bot_nav_path(
                                index,
                                bot.feet,
                                bot.health,
                                1,
                                &vis,
                                target_pt,
                                &mut fr,
                            );
                            self.fast_rand_idx = fr;
                            bot.active_nav_path = path;
                            bot.nav_path_cursor = 0;
                            bot.nav_path_target = Some(target_pt);
                            bot.ai.nav_jump_point = jump_pt;
                        }
                        let steer = bot
                            .active_nav_path
                            .get(bot.nav_path_cursor)
                            .copied()
                            .unwrap_or(target_pt);
                        let dx = steer[0] - bot.feet[0];
                        let dy = steer[1] - bot.feet[1];
                        let dxy = dx.hypot(dy);
                        if dxy <= 24.0 && bot.nav_path_cursor < bot.active_nav_path.len() {
                            bot.nav_path_cursor += 1;
                        }
                        if dxy > 4.0 {
                            let desired_yaw = dy.atan2(dx).to_degrees();
                            if ee_out.aim_target.is_none() {
                                bot.yaw = desired_yaw;
                            }
                            wish = [dx / dxy, dy / dxy];
                        }
                    }
                    if bot.on_ground
                        && let Some((partner_pos, scale, xy_only)) = ee_out.velocity_pull
                    {
                        let mut dx = partner_pos[0] - bot.feet[0];
                        let mut dy = partner_pos[1] - bot.feet[1];
                        let mut dz = if xy_only { 0.0 } else { partner_pos[2] - bot.feet[2] };
                        let len = (dx * dx + dy * dy + dz * dz).sqrt();
                        if len > 1e-4 {
                            dx /= len;
                            dy /= len;
                            dz /= len;
                        }
                        if xy_only {
                            if dx.abs() > dy.abs() + 0.01 {
                                dy *= 1.5;
                            } else if dy.abs() > dx.abs() + 0.01 {
                                dx *= 1.5;
                            }
                        } else if dx.abs() <= dy.abs() {
                            dx *= 2.0;
                        } else {
                            dy *= 2.0;
                        }
                        bot.velocity[0] = (bot.velocity[0] + dx * scale) * 0.5;
                        bot.velocity[1] = (bot.velocity[1] + dy * scale) * 0.5;
                        bot.velocity[2] = (bot.velocity[2] + (dz - 0.3) * scale) * 0.5;
                    }
                    if let Some((push_pos, weight)) = ee_out.impulse_push {
                        let dx = bot.feet[0] - push_pos[0];
                        let dy = bot.feet[1] - push_pos[1];
                        let len = dx.hypot(dy).max(1.0);
                        let push_speed = (weight * 0.5).clamp(0.0, 200.0);
                        bot.velocity[0] += (dx / len) * push_speed;
                        bot.velocity[1] += (dy / len) * push_speed;
                    }
                    let solid_actors: Vec<[f32; 3]> = if ee_out
                        .hull_radius_override
                        .is_some_and(|r| r < PLAYER_RADIUS)
                    {
                        // Exact OG `CSVPIdealBotObject::nHullRadius = 4/5`: allow paired
                        // `EE_*` bots to stand within `20u` without `PLAYER_RADIUS=16` blocking.
                        Vec::new()
                    } else {
                        std::iter::once(player_feet)
                            .chain(
                                snapshot
                                    .iter()
                                    .enumerate()
                                    .filter(|&(i, (_, alive, _))| i != index && *alive)
                                    .map(|(_, (feet, _, _))| *feet),
                            )
                            .collect()
                    };
                    let _ = ee_out.disallow_jump;
                    self.step_player_with_actors(
                        &mut bot.feet,
                        &mut bot.velocity,
                        &mut bot.on_ground,
                        wish,
                        false,
                        false,
                        ee_pitch,
                        dt,
                        &solid_actors,
                        &mut bot.knockback_time,
                        &mut bot.landing_time,
                    );
                    if ee_out.no_knockback {
                        bot.knockback_time = 0.0;
                    }
                    snapshot[index].0 = bot.feet;
                    continue;
                }
            }
            let start = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_EYE_HEIGHT];
            if let Some((weapon_idx, wav, remaining)) = bot.reload_sound_timer.as_mut() {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    let (weapon_idx, wav) = (*weapon_idx, *wav);
                    bot.reload_sound_timer = None;
                    if bot.active_weapon == weapon_idx && bot.ammo[weapon_idx] > 0 {
                        surface_sounds.push((wav, start));
                    }
                }
            }
            // OG `StopHyperblasterFireAnimationAndSound` (`0x1011d690`): emit `stop.wav`
            // when the bot stops firing the hyperblaster, switches away, or runs dry.
            if let Some(remaining) = bot.hyperblaster_stop_timer.as_mut() {
                *remaining -= dt;
                if *remaining <= 0.0 || bot.active_weapon != 6 || bot.ammo[6] <= 0 {
                    bot.hyperblaster_stop_timer = None;
                    surface_sounds.push(("weapon/hyperblaster/stop.wav", start));
                }
            }
            let own_team = snapshot[index].2.as_deref();
            // None target means the player; Some(i) selects another bot.
            let mut candidates = Vec::new();
            if !player_notarget && (!team_game || own_team != Some(&b"1"[..])) {
                candidates.push((None, player_feet));
            }
            for (other, (feet, alive, team)) in snapshot.iter().enumerate() {
                if other == index || !alive { continue; }
                if team_game && own_team.is_some() && own_team == team.as_deref() { continue; }
                candidates.push((Some(other), *feet));
            }
            // Compute DOM escort/role flags from stateful `DOM_Commander_Think` (`0x100983e0`).
            let bot_dom_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
            let dom_assignment = if team_game && !self.dom_points.is_empty() {
                Some(self.dom_commander.assignment(bot_dom_team, index + 1))
            } else {
                None
            };
            let dom_escort_owner: Option<usize> = dom_assignment
                .filter(|a| a.role == crate::engine::bot_logic::DomRole::OwnerDefender)
                .and_then(|a| a.escort_owner)
                .and_then(|id| if id == 0 { None } else { Some(id - 1) });
            let dom_escort_owner_id: Option<usize> = dom_assignment
                .filter(|a| a.role == crate::engine::bot_logic::DomRole::OwnerDefender)
                .and_then(|a| a.escort_owner);
            let dom_is_points_defender = dom_assignment
                .is_some_and(|a| a.role == crate::engine::bot_logic::DomRole::PointsDefender);
            let dom_is_other_attacker = dom_assignment
                .is_some_and(|a| a.role == crate::engine::bot_logic::DomRole::OtherAttacker);
            let dom_is_attack_enemy_points = dom_assignment
                .is_some_and(|a| a.role == crate::engine::bot_logic::DomRole::AttackEnemyPoints);
            let dom_defend_points = dom_assignment
                .map_or([None, None], |a| a.defend_points);
            let bot_landing_active = !bot.on_ground && bot.water_level == 0 && bot.velocity[2] < -100.0;
            let bot_ctf_role_info = ctf.and_then(|ctf| {
                let team = match own_team {
                    Some(b"1") => crate::engine::ctf::Team::Blue,
                    Some(b"2") => crate::engine::ctf::Team::Red,
                    _ => return None,
                };
                let actor = crate::engine::ctf::Actor {
                    id: index + 1,
                    team,
                    position: bot.feet,
                    alive: true,
                    deaths: bot.deaths,
                };
                let role = ctf.assign_role(&ctf_actors, actor);
                Some((team, role, ctf.bases[team.index()]))
            });
            let nearest_cluster_for_pos = |pos: [f32; 3]| -> Option<usize> {
                if self.bot_patrol_graph.is_empty() || self.bot_refpoint_clusters.is_empty() {
                    return None;
                }
                let rp_idx = self
                    .bot_patrol_graph
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let da = (a.origin[0] - pos[0]).powi(2)
                            + (a.origin[1] - pos[1]).powi(2)
                            + (a.origin[2] - pos[2]).powi(2);
                        let db = (b.origin[0] - pos[0]).powi(2)
                            + (b.origin[1] - pos[1]).powi(2)
                            + (b.origin[2] - pos[2]).powi(2);
                        da.total_cmp(&db)
                    })
                    .map(|(i, _)| i)?;
                self.bot_patrol_graph[rp_idx]
                    .cluster_idx
                    .or_else(|| {
                        self.bot_refpoint_clusters
                            .iter()
                            .position(|c| c.points.contains(&rp_idx))
                    })
                    .or_else(|| {
                        self.bot_refpoint_clusters
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, b)| {
                                let da = (a.origin[0] - pos[0]).powi(2)
                                    + (a.origin[1] - pos[1]).powi(2)
                                    + (a.origin[2] - pos[2]).powi(2);
                                let db = (b.origin[0] - pos[0]).powi(2)
                                    + (b.origin[1] - pos[1]).powi(2)
                                    + (b.origin[2] - pos[2]).powi(2);
                                da.total_cmp(&db)
                            })
                            .map(|(i, _)| i)
                    })
            };
            bot.combat_target_elapsed = (bot.combat_target_elapsed + dt).min(10.0);
            let player_targeting_me = player_health > 0.0
                && player_aim.is_some_and(|(_, target)| target == Some(index));
            let player_target_entity: Option<Option<usize>> = if player_health > 0.0 {
                player_aim.and_then(|(_, target)| target.map(Some))
            } else {
                None
            };
            let visible_enemies: Vec<(Option<usize>, [f32; 3], f32)> = candidates
                .into_iter()
                .filter_map(|(id, feet)| {
                    let target = [feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT];
                    let delta: [f32; 3] = std::array::from_fn(|i| target[i] - start[i]);
                    let dist = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                    if dist <= 1.0
                        || self.trace_ray(start, delta.map(|v| v / dist), dist).is_some()
                    {
                        return None;
                    }
                    Some((id, delta, dist))
                })
                .collect();
            // Update `C_EnemyState` (`0x100a4ba0`/`0x100a50e0`) belief memory.
            let now_es = self.last_time.get();
            for st in bot.ai.enemy_states.values_mut() {
                st.visible_now = false;
                if now_es >= st.attacker_expire_time {
                    st.attacker_target = None;
                }
            }
            for &(eid, edelta, _edist) in &visible_enemies {
                let epos = [start[0] + edelta[0], start[1] + edelta[1], start[2] + edelta[2]];
                let (ehp, e_tgt) = match eid {
                    Some(oidx) => (snapshot_combat[oidx].0 as f32, snapshot_combat[oidx].1),
                    None => (player_health, player_target_entity),
                };
                let st = bot.ai.enemy_states.entry(eid).or_default();
                st.last_seen_pos = epos;
                st.last_visible_time = now_es;
                st.visible_now = true;
                st.estimated_hp = ehp.max(2.0);
                if let Some(et) = e_tgt {
                    st.attacker_target = Some(et);
                    st.attacker_expire_time = now_es + 5.0;
                }
            }
            // `S_CheckAttack` (`0x100c56c0`): turn toward an out-of-LOS attacker when within skill threshold.
            if visible_enemies.is_empty() {
                let (sy, cy) = bot.yaw.to_radians().sin_cos();
                for (oidx, (ofeet, oalive, oteam)) in snapshot.iter().enumerate() {
                    if oidx == index || !*oalive || (team_game && oteam.as_deref() == own_team) {
                        continue;
                    }
                    if snapshot_combat[oidx].1 == Some(Some(index)) {
                        let dx = ofeet[0] - bot.feet[0];
                        let dy = ofeet[1] - bot.feet[1];
                        let dist = dx.hypot(dy);
                        let dot = if dist > 1e-3 { (dx * cy + dy * sy) / dist } else { 1.0 };
                        if crate::engine::bot_logic::check_attack_awareness(dist, dot) {
                            bot.ai.last_attacker_alert_pos = Some(*ofeet);
                            let st = bot.ai.enemy_states.entry(Some(oidx)).or_default();
                            st.last_seen_pos = *ofeet;
                            break;
                        }
                    }
                }
            } else {
                bot.ai.last_attacker_alert_pos = None;
            }
            // Per-bot `R_*_Fighting` (`0x10079850`..`0x10091900`, `0x100c26d0`) target-switch hysteresis.
            let curr_entry = bot
                .combat_target
                .and_then(|cid| visible_enemies.iter().find(|e| e.0 == cid).copied());
            let selected = visible_enemies
                .iter().copied()
                .max_by(|a, b| {
                    let score = |cand: &(Option<usize>, [f32; 3], f32)| -> f32 {
                        let same_target = Some(cand.0) == bot.combat_target;
                        let mut s = match bot.ideal_profile.fighting_proc {
                            crate::engine::bot_logic::BotItemPersona::Generic => {
                                let mut v = -200.0;
                                if same_target {
                                    v += 300.0;
                                } else if bot.combat_target.is_some() && bot.combat_target_elapsed < 2.0 {
                                    v -= (2.0 - bot.combat_target_elapsed) * 2600.0;
                                }
                                v
                            }
                            crate::engine::bot_logic::BotItemPersona::Mario => {
                                if same_target {
                                    200.0
                                } else {
                                    let mut v = -200.0;
                                    if bot.combat_target.is_some() && bot.combat_target_elapsed < 2.0 {
                                        v -= (2.0 - bot.combat_target_elapsed) * 900.0;
                                    }
                                    v
                                }
                            }
                            _ => -200.0,
                        };
                        // Per-bot `R_*_Fighting_Control`: `Baster`/`Lr300`/`Ron`/`Gregor` shared
                        // (`0x1007a380`), `Mario` (`0x10080850`), fallback generic (`0x100c3170`).
                        let (targeting_me, enemy_hp, enemy_frags) = match cand.0 {
                            Some(oidx) => {
                                let (ehp, etgt, efrags) = snapshot_combat[oidx];
                                (etgt == Some(Some(index)), ehp as f32, efrags as i32)
                            }
                            None => (player_targeting_me, player_health, 0),
                        };
                        let cand_visible = bot
                            .ai
                            .enemy_states
                            .get(&cand.0)
                            .is_some_and(|st| st.visible_now);
                        if let Some((curr_id, curr_delta, curr_d)) = curr_entry
                            && cand.0 != curr_id
                        {
                            // Exact OG `R_*_Fighting`: penalize/weight switching FROM bot TO human.
                            if curr_id.is_some() && cand.0.is_none() {
                                let d1 = bot
                                    .roster
                                    .option(b"s")
                                    .and_then(|v| std::str::from_utf8(v).ok())
                                    .and_then(|v| v.parse::<u8>().ok())
                                    .unwrap_or(5)
                                    .min(9) as f32;
                                s += match bot.ideal_profile.fighting_proc {
                                    crate::engine::bot_logic::BotItemPersona::Baster => d1 * 19.0 - 100.0,
                                    crate::engine::bot_logic::BotItemPersona::Mario => d1 * 25.0 - 100.0,
                                    crate::engine::bot_logic::BotItemPersona::Lr300 => d1 * 5.0 - 50.0,
                                    crate::engine::bot_logic::BotItemPersona::Ron => d1 * 22.0 - 120.0,
                                    crate::engine::bot_logic::BotItemPersona::Gregor => d1 * 28.0 - 100.0,
                                    crate::engine::bot_logic::BotItemPersona::Generic => d1 * 150.0 - 200.0,
                                };
                            }
                            let (curr_targeting_me, curr_frags) = match curr_id {
                                Some(oidx) => {
                                    let (_, etgt, efrags) = snapshot_combat[oidx];
                                    (etgt == Some(Some(index)), efrags as i32)
                                }
                                None => (player_targeting_me, 0),
                            };
                            let curr_d2 = curr_d * curr_d;
                            let cand_d2 = cand.2 * cand.2;
                            s += crate::engine::bot_logic::fighting_enemy_score_delta_for_persona(
                                bot.ideal_profile.fighting_proc,
                                curr_d2,
                                cand_d2,
                                true,
                                true,
                                curr_targeting_me,
                                targeting_me,
                                curr_frags,
                                enemy_frags,
                            );
                            let resolve_weapons = |eid: Option<usize>| -> (usize, [bool; 9], [i32; 9]) {
                                match eid {
                                    Some(idx) => snapshot_weapons[idx],
                                    None => {
                                        let w = player_aim.map_or(0, |(w, _)| w).min(8);
                                        let mut ow = [false; 9];
                                        let mut am = [0i32; 9];
                                        ow[w] = true;
                                        am[if w == 8 { 6 } else { w }] = 100;
                                        (w, ow, am)
                                    }
                                }
                            };
                            let (cw, cow, cam) = resolve_weapons(curr_id);
                            let (aw, aow, aam) = resolve_weapons(cand.0);
                            let curr_pwr = crate::engine::bot_logic::evaluate_enemy_threat_power(
                                curr_delta, cw, &cow, &cam,
                            );
                            let cand_pwr = crate::engine::bot_logic::evaluate_enemy_threat_power(
                                cand.1, aw, &aow, &aam,
                            );
                            let d_ratio = if curr_d2 > 1e-3 {
                                (cand_d2 / curr_d2).clamp(0.1, 10.0)
                            } else {
                                1.0
                            };
                            s += crate::engine::bot_logic::fighting_enemy_threat_power_delta(
                                curr_pwr, cand_pwr, d_ratio,
                            );
                            let skill_d3 = bot
                                .roster
                                .option(b"s")
                                .and_then(|v| std::str::from_utf8(v).ok())
                                .and_then(|v| v.parse::<u8>().ok())
                                .or(bot.ideal_profile.base_skill_override)
                                .unwrap_or(5)
                                .min(9);
                            s += crate::engine::bot_logic::fighting_skill_hysteresis_delta(
                                bot.ideal_profile.fighting_proc,
                                bot.combat_target_elapsed,
                                skill_d3,
                            );
                            if let (Some(curr_st), Some(cand_st)) = (
                                bot.ai.enemy_states.get(&curr_id),
                                bot.ai.enemy_states.get(&cand.0),
                            ) {
                                s += crate::engine::bot_logic::fighting_eff_hp_delta(
                                    curr_st.estimated_hp,
                                    cand_st.estimated_hp,
                                );
                                s += crate::engine::bot_logic::fighting_non_visible_candidate_penalty(
                                    cand_st.visible_now,
                                );
                                if bot.ideal_profile.fighting_proc == crate::engine::bot_logic::BotItemPersona::Lr300
                                    && let Some(cand_idx) = cand.0
                                    && let Some(Some(tidx)) = snapshot_combat[cand_idx].1
                                    && tidx != index
                                {
                                    let cand_pos = snapshot[cand_idx].0;
                                    let tgt_pos = snapshot[tidx].0;
                                    let d_cand_tgt = (cand_pos[0] - tgt_pos[0])
                                        .hypot(cand_pos[1] - tgt_pos[1])
                                        .hypot(cand_pos[2] - tgt_pos[2]);
                                    s += crate::engine::bot_logic::lr300_fighting_third_party_delta(
                                        cand.2,
                                        d_cand_tgt,
                                        false,
                                    );
                                }
                            }
                        }
                        s += crate::engine::bot_logic::fighting_control_enemy_score_delta_for_persona(
                            bot.ideal_profile.fighting_control_proc,
                            targeting_me,
                            bot.health as f32,
                            enemy_hp,
                            bot.frags as i32,
                            enemy_frags,
                            cand.1[2],
                            cand.2,
                            cand_visible,
                        );
                        if let Some(owner_idx) = dom_escort_owner {
                            let (targeting_teammate, targeting_owner) = match cand.0 {
                                Some(oidx) => match snapshot_combat[oidx].1 {
                                    Some(Some(tidx)) => {
                                        let same_team = snapshot[tidx].2.as_deref() == own_team;
                                        (same_team, tidx == owner_idx)
                                    }
                                    _ => (false, false),
                                },
                                None => (false, false),
                            };
                            s += crate::engine::bot_logic::dom_owner_defender_enemy_score_delta(
                                targeting_teammate,
                                targeting_owner,
                                0,
                            );
                        }
                        if dom_is_other_attacker {
                            let targeting_teammate = match cand.0 {
                                Some(oidx) => matches!(
                                    snapshot_combat[oidx].1,
                                    Some(Some(tidx)) if snapshot[tidx].2.as_deref() == own_team
                                ),
                                None => false,
                            };
                            s += crate::engine::bot_logic::dom_other_attacker_score_delta(
                                1,
                                1,
                                targeting_teammate,
                            );
                        }
                        if let (Some(ctf_ref), Some((team, role, own_stand))) = (ctf, bot_ctf_role_info) {
                            let enemy_pos = [start[0] + cand.1[0], start[1] + cand.1[1], start[2] + cand.1[2]];
                            let enemy_idx = if team == crate::engine::ctf::Team::Blue { 1 } else { 0 };
                            let d_enemy_stand = (enemy_pos[0] - own_stand[0])
                                .hypot(enemy_pos[1] - own_stand[1])
                                .hypot(enemy_pos[2] - own_stand[2]);
                            let (same_c, adj_c) = match (
                                nearest_cluster_for_pos(enemy_pos),
                                nearest_cluster_for_pos(own_stand),
                            ) {
                                (Some(ec), Some(sc)) if ec == sc => (true, false),
                                (Some(ec), Some(sc)) => (
                                    false,
                                    self.bot_refpoint_clusters[sc].neighbor_clusters.contains(&ec),
                                ),
                                _ => (false, false),
                            };
                            let enemy_carries_own = matches!(
                                ctf_ref.flags[team.index()],
                                crate::engine::ctf::FlagState::Carried { actor: id, .. }
                                    if cand.0.is_some_and(|oidx| id == oidx + 1)
                            );
                            let bot_carries_enemy = matches!(
                                ctf_ref.flags[enemy_idx],
                                crate::engine::ctf::FlagState::Carried { actor: id, .. }
                                    if id == index + 1
                            );
                            if ctf_ref.assault {
                                let flag_pos = ctf_ref.position(team);
                                let d_enemy_flag = (enemy_pos[0] - flag_pos[0])
                                    .hypot(enemy_pos[1] - flag_pos[1])
                                    .hypot(enemy_pos[2] - flag_pos[2]);
                                s += crate::engine::bot_logic::ass_main_enemy_score_delta(
                                    1,
                                    bot_carries_enemy,
                                    enemy_carries_own,
                                    d_enemy_stand,
                                    d_enemy_flag,
                                    same_c,
                                    adj_c,
                                );
                            } else {
                                s += crate::engine::bot_logic::ctf_main_enemy_score_delta(
                                    1,
                                    bot_carries_enemy,
                                    enemy_carries_own,
                                    d_enemy_stand,
                                    same_c,
                                    adj_c,
                                );
                            }
                            match role {
                                crate::engine::ctf::CtfRole::Carrier => {
                                    let (cd, _abort) = crate::engine::bot_logic::ctf_carrier_enemy_score_delta(
                                        1,
                                        targeting_me,
                                        !bot_carries_enemy,
                                        matches!(ctf_ref.flags[team.index()], crate::engine::ctf::FlagState::Carried { .. }),
                                    );
                                    s += if ctf_ref.assault {
                                        crate::engine::bot_logic::ass_carrier_score_delta(1, 1, bot.ai.carrier_stuck_count)
                                    } else {
                                        cd
                                    };
                                }
                                crate::engine::ctf::CtfRole::FlagReturn => {
                                    s += if ctf_ref.assault {
                                        crate::engine::bot_logic::ass_flag_return_score_delta(
                                            1, 1, false, false, false, bot.stuck_time > 0.5,
                                            enemy_carries_own, enemy_carries_own, false, false,
                                        )
                                    } else {
                                        crate::engine::bot_logic::ctf_flag_return_enemy_score_delta(enemy_carries_own)
                                    };
                                }
                                crate::engine::ctf::CtfRole::BaseDefender => {
                                    let d_bot = (bot.feet[0] - own_stand[0])
                                        .hypot(bot.feet[1] - own_stand[1])
                                        .hypot(bot.feet[2] - own_stand[2]);
                                    if ctf_ref.assault {
                                        let unarmed = bot_usable_weapons_mask(bot, rules.sonic_shot_size) == 0;
                                        s += crate::engine::bot_logic::ass_base_defender_enemy_score_delta(
                                            1, d_enemy_stand, d_bot, same_c, adj_c, enemy_carries_own, unarmed,
                                        );
                                    } else {
                                        s += crate::engine::bot_logic::ctf_base_defender_enemy_score_delta(
                                            1,
                                            d_enemy_stand,
                                            d_bot,
                                            same_c,
                                            adj_c,
                                            enemy_carries_own,
                                            bot.owned_weapons[1..].iter().any(|&w| w),
                                        );
                                    }
                                }
                                crate::engine::ctf::CtfRole::CarrierDefender => {
                                    let friendly_carrier_id = match ctf_ref.flags[enemy_idx] {
                                        crate::engine::ctf::FlagState::Carried { actor: id, .. } => Some(id),
                                        _ => None,
                                    };
                                    let enemy_target_id = cand.0.and_then(|oidx| snapshot_combat[oidx].1);
                                    let (tgt_teammate, tgt_carrying_enemy_flag, tgt_matches_carrier) =
                                        match enemy_target_id {
                                            Some(Some(tidx)) => {
                                                let is_tm = snapshot[tidx].2.as_deref() == own_team;
                                                let is_carrier = friendly_carrier_id == Some(tidx + 1);
                                                (is_tm, is_carrier, is_carrier)
                                            }
                                            Some(None) => {
                                                let is_tm = own_team == Some(b"1");
                                                let is_carrier = friendly_carrier_id == Some(0);
                                                (is_tm, is_carrier, is_carrier)
                                            }
                                            None => (false, false, false),
                                        };
                                    s += if ctf_ref.assault {
                                        crate::engine::bot_logic::ass_carrier_defender_enemy_score_delta(
                                            1,
                                            tgt_teammate,
                                            tgt_carrying_enemy_flag,
                                            tgt_matches_carrier,
                                        )
                                    } else {
                                        crate::engine::bot_logic::ctf_carrier_defender_enemy_score_delta(
                                            1,
                                            tgt_teammate,
                                            tgt_carrying_enemy_flag,
                                            tgt_matches_carrier,
                                        )
                                    };
                                }
                            }
                        }
                        if bot_landing_active {
                            s += crate::engine::bot_logic::r_landing_score_delta(1, 1);
                        }
                        s
                    };
                    score(a)
                        .total_cmp(&score(b))
                        .then_with(|| b.0.is_some().cmp(&a.0.is_some()))
                });
            if let Some((new_id, _, _)) = selected {
                if bot.combat_target != Some(new_id) {
                    bot.combat_target = Some(new_id);
                    bot.combat_target_elapsed = 0.0;
                    bot.fighting_pros_target = None;
                }
            } else {
                bot.combat_target = None;
                bot.combat_target_elapsed = 2.0;
                bot.fighting_pros_target = None;
            }
            let mut wish = [0.0; 2];
            let mut trace_wp: Option<[f32; 3]> = None;
            if let Some((target_id, delta, target_dist)) = selected {
                bot.last_enemy_pos = Some([start[0] + delta[0], start[1] + delta[1], start[2] + delta[2]]);
                bot.last_enemy_lost_time = 0.0;
                let horizontal = delta[0].hypot(delta[1]);
                let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                    .and_then(|s| s.parse::<u8>().ok())
                    .or(bot.ideal_profile.base_skill_override)
                    .unwrap_or(0)
                    .min(9);
                let eval_combat = crate::engine::bot_logic::evaluate_bot_combat_weapons_and_profiles(
                    &crate::engine::bot_logic::CombatWeaponEvalInput {
                        persona: bot.ideal_profile.fighting_check_proc,
                        health: bot.health as f32,
                        distance: target_dist,
                        dz_bot_minus_enemy: -delta[2],
                        visible: true,
                        active_weapon: bot.active_weapon,
                        owned_weapons: bot.owned_weapons,
                        ammo: bot.ammo,
                        skill,
                        gravity: self.gravity,
                        sonic_shot_size: rules.sonic_shot_size,
                        pistol_hspread: rules.pistol_hspread,
                        pistol_vspread: rules.pistol_vspread,
                        shotgun_hspread: rules.shotgun_hspread,
                        shotgun_vspread: rules.shotgun_vspread,
                        max_lead_dist: 4000.0,
                    },
                );
                if horizontal > 1.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    // `UpdateBotMovementAndAimControls` (`0x100ce580`): clamp yaw turn rate (`32 deg` / 30Hz tick).
                    let max_turn = (32.0 * (dt * 30.0).max(0.5)).min(180.0);
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    // Exact OG `S_DuringSooting` (`+100.0`) vs `S_NewEvas`/`S_NewPros`/`S_NewDuel`
                    // (`0..30`): when `OB_TakeItem` (`R_*_TakeItem` `0x10079460..0x100c23e0`),
                    // `DOM_OB_Check_Point` (`DOM_R_CHECK_POINT` `0x1009be30`, `-6000.0`), or
                    // `CTF_OB_Carrier` (`CTF_R_Carrier` `0x100967d0`, `-700.0`) is active, keep
                    // executing the objective's movement while aiming and shooting at `selected`.
                    let mut combat_move_penalty = 0.0f32;
                    if let Some(prev_pickup) = bot.active_pickup_target {
                        if let Some(p) = self.pickups.iter().find(|p| p.origin == prev_pickup && p.respawn_timer <= 0.0) {
                            let cur_item_id = pickup_kind_to_og_item_id(&p.kind);
                            let cur_dist = (p.origin[0] - bot.feet[0])
                                .hypot(p.origin[1] - bot.feet[1])
                                .hypot(p.origin[2] - bot.feet[2]);
                            let has_usable_weapon = bot_usable_weapons_mask(bot, rules.sonic_shot_size) != 0;
                            let has_any_owned_weapon = bot.owned_weapons[1..].iter().any(|&w| w);
                            let eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                health: bot.health as f32,
                                armor: bot.armor,
                                has_medipack: bot.medipacks > 0,
                                owned_weapons: bot.owned_weapons,
                                ammo: bot.ammo,
                                has_usable_weapon,
                                item_staleness: 0.0,
                                enemy_unseen_time: (self.rotator_time - bot.ai.spawn_time).max(0.0),
                                hurt_damage: 0.0,
                                sonic_shot_size: rules.sonic_shot_size,
                            };
                            let cur_goal_score = bot
                                .ideal_profile
                                .base_get_item_proc
                                .evaluate_item_goal(cur_item_id, &eval_input)
                                .flatten()
                                .unwrap_or_else(|| evaluate_bot_item_goal_score(bot, cur_item_id));
                            let has_valid_nav = !bot.active_nav_path.is_empty()
                                && bot.nav_path_cursor < bot.active_nav_path.len();
                            let rem_hops = bot
                                .active_nav_path
                                .len()
                                .saturating_sub(bot.nav_path_cursor) as i32;
                            combat_move_penalty += crate::engine::bot_logic::take_item_combat_movement_penalty_for_persona(
                                bot.ideal_profile.take_item_proc,
                                cur_dist,
                                cur_goal_score,
                                cur_item_id as i32,
                                bot.health as f32,
                                has_usable_weapon,
                                has_any_owned_weapon,
                                has_valid_nav,
                                bot.active_nav_path.len() <= 1 && has_valid_nav,
                                rem_hops,
                            );
                        }
                    } else if team_game && !self.dom_points.is_empty() && bot.dom_active_point.is_some() {
                        combat_move_penalty -= 6000.0;
                    } else if let Some(ctf_ref) = ctf {
                        if let Some(team) = match own_team {
                            Some(b"1") => Some(crate::engine::ctf::Team::Blue),
                            Some(b"2") => Some(crate::engine::ctf::Team::Red),
                            _ => None,
                        } {
                            let actor = crate::engine::ctf::Actor {
                                id: index + 1,
                                team,
                                position: bot.feet,
                                alive: true,
                                deaths: bot.deaths,
                            };
                            if ctf_ref.assign_role(&ctf_actors, actor) == crate::engine::ctf::CtfRole::Carrier {
                                combat_move_penalty -= 700.0;
                            }
                        }
                    }
                    let skill_for_combat = skill;
                    {
                        let usable_mask = bot_usable_weapons_mask(bot, rules.sonic_shot_size);
                        let enemy_hp = target_id
                            .and_then(|id| snapshot_combat.get(id))
                            .map_or(player_health, |c| c.0 as f32);
                        let submode_bias = crate::engine::bot_logic::base_get_item_combat_score_delta(
                            bot.ideal_profile.base_get_item_proc,
                            2,
                            bot.health as f32,
                            bot.armor,
                            usable_mask,
                            100.0,
                            enemy_hp,
                            100.0,
                            true,
                        );
                        if submode_bias < -500.0 && bot.active_pickup_target.is_some() {
                            combat_move_penalty += submode_bias;
                        }
                    }
                    // Exact OG `R_Baster_BaseOrgCtrl` (`0x1007a100:64-77`): suppress category-1
                    // combat movement subtypes `2..=4` when airborne/falling with main objective.
                    let airborne_with_main_obj = self.is_bot_airborne_or_falling(bot)
                        && (bot.combat_target.is_some()
                            || bot.active_pickup_target.is_some()
                            || bot.ctf_defend_returning);
                    combat_move_penalty += crate::engine::bot_logic::base_org_ctrl_airborne_action_penalty(
                        bot.ideal_profile.base_org_ctrl_proc,
                        1,
                        2,
                        airborne_with_main_obj,
                    );
                    if bot.ai.combat_submode.is_none()
                        || !crate::engine::bot_logic::check_combat_submode_valid(
                            bot.ai.combat_submode.unwrap(),
                            bot.ai.combat_start_dist,
                            target_dist,
                            true,
                            0.0,
                        )
                    {
                        bot.ai.combat_submode = Some(eval_combat.selected_profile);
                        bot.ai.combat_start_dist = target_dist.max(100.0);
                        bot.ai.combat_submode_timer = 0.0;
                    }
                    bot.ai.combat_submode_timer += dt;
                    bot.ai.combat_pros_staleness += dt;
                    if combat_move_penalty >= -70.0 {
                        let prof = &bot.ideal_profile;
                        let active_mode = bot.ai.combat_submode.unwrap_or(eval_combat.selected_profile);
                        let enemy_feet = target_id.map_or(player_feet, |tid| snapshot[tid].0);
                        let enemy_pos_30 = [enemy_feet[0], enemy_feet[1], enemy_feet[2] + 30.0];
                        let enemy_fwd = match target_id {
                            Some(tid) => {
                                let (sy, cy) = snapshot_yaw[tid].to_radians().sin_cos();
                                [cy, sy, 0.0]
                            }
                            None => if target_dist > 1e-4 {
                                [-delta[0] / target_dist, -delta[1] / target_dist, -delta[2] / target_dist]
                            } else { [1.0, 0.0, 0.0] },
                        };
                        let mut rng_ev = self.last_time.get().to_bits()
                            ^ (index as u32).wrapping_mul(0x9e37_79b9)
                            ^ (bot.ai.combat_submode_timer.to_bits());
                        // `FightingEvas_Think` (`0x100bcc60`) / `FightingPros_Think` (`0x100bde10`)
                        // timed/6.5% random strafe-side flip.
                        let flip_period = (10.0 - skill_for_combat as f32) * 0.02 + 0.4
                            + if skill_for_combat >= 8 { (lcg_unit_f32(&mut rng_ev) * 2.0 - 1.0) * 0.2 } else { 0.0 };
                        bot.ai.combat_strafe_flip_timer += dt;
                        if bot.ai.combat_strafe_flip_timer >= flip_period && lcg_unit_f32(&mut rng_ev) > 0.935 {
                            bot.strafe_side = !bot.strafe_side;
                            bot.ai.combat_strafe_flip_timer = 0.0;
                        }
                        if active_mode == crate::engine::bot_logic::CombatSubMode::Evas
                            && bot.health < 25 && bot.medipacks == 0
                        {
                            // Per-bot `*_FightingEvas_GetTargetsFild` (`0x100772a0`..`0x100bc760`).
                            let other_enemies: Vec<[f32; 3]> = visible_enemies.iter()
                                .filter(|e| e.0 != target_id)
                                .map(|e| [start[0] + e.1[0], start[1] + e.1[1], start[2] + e.1[2]])
                                .collect();
                            let evas_wp = if !self.bot_patrol_graph.is_empty() {
                                crate::engine::bot_logic::select_fighting_evas_waypoint(
                                    prof.fighting_evas_targets_proc,
                                    &self.bot_patrol_graph,
                                    bot.feet,
                                    bot.water_level > 0,
                                    enemy_feet,
                                    &other_enemies,
                                )
                            } else { None };
                            if let Some(wp) = evas_wp {
                                let wx = wp[0] - bot.feet[0];
                                let wy = wp[1] - bot.feet[1];
                                let wd = wx.hypot(wy);
                                if wd > 24.0 {
                                    wish = [wx / wd, wy / wd];
                                }
                            } else {
                                let back = [-(delta[0] / horizontal), -(delta[1] / horizontal)];
                                if self.bot_strafe_clear(bot.feet, back) {
                                    wish = back;
                                }
                            }
                        } else if active_mode == crate::engine::bot_logic::CombatSubMode::Pros {
                            // Per-bot `*_FightingPros_GetTargetsFild` (`0x100778b0`..`0x100bd5e0`)
                            // with `1.0s` hold & arrival latch to prevent Voronoi oscillation.
                            let cached = bot.fighting_pros_target.map(|(wp, rem)| {
                                let rem = rem - dt;
                                if rem > 0.0 {
                                    bot.fighting_pros_target = Some((wp, rem));
                                    Some(wp)
                                } else {
                                    bot.fighting_pros_target = None;
                                    None
                                }
                            }).flatten();
                            let tactical = match cached {
                                Some(wp_opt) => wp_opt,
                                None => {
                                    if !self.bot_patrol_graph.is_empty() && target_dist > 1e-4 {
                                        let picked = crate::engine::bot_logic::select_fighting_pros_waypoint_for_persona(
                                            prof.fighting_pros_targets_proc,
                                            &self.bot_patrol_graph,
                                            bot.feet,
                                            bot.water_level > 0,
                                            enemy_pos_30,
                                            enemy_fwd,
                                            eval_combat.selected_weapon,
                                            &prof.fighting_pros,
                                        );
                                        if let Some(wp) = picked {
                                            bot.fighting_pros_target = Some((Some(wp), 1.0));
                                        }
                                        picked
                                    } else {
                                        None
                                    }
                                }
                            };
                            if let Some(wp) = tactical {
                                let wx = wp[0] - bot.feet[0];
                                let wy = wp[1] - bot.feet[1];
                                let wd = wx.hypot(wy);
                                if wd > 24.0 {
                                    wish = [wx / wd, wy / wd];
                                } else {
                                    if let Some((_, rem)) = bot.fighting_pros_target {
                                        bot.fighting_pros_target = Some((None, rem));
                                    }
                                    wish = [delta[0] / horizontal, delta[1] / horizontal];
                                }
                            } else {
                                wish = [delta[0] / horizontal, delta[1] / horizontal];
                            }
                        } else if active_mode == crate::engine::bot_logic::CombatSubMode::Duel
                            && horizontal > 256.0
                            && !self.bot_patrol_graph.is_empty()
                        {
                            // Per-bot `*_FightingDuel_GetTargetsFild` (`0x10077fc0`..`0x100be8f0`).
                            let cached = bot.fighting_pros_target.map(|(wp, rem)| {
                                let rem = rem - dt;
                                if rem > 0.0 {
                                    bot.fighting_pros_target = Some((wp, rem));
                                    Some(wp)
                                } else {
                                    bot.fighting_pros_target = None;
                                    None
                                }
                            }).flatten();
                            let duel_wp = match cached {
                                Some(wp_opt) => wp_opt,
                                None => {
                                    let picked = crate::engine::bot_logic::select_fighting_duel_waypoint(
                                        prof.fighting_duel_targets_proc,
                                        &self.bot_patrol_graph,
                                        bot.feet,
                                        bot.water_level > 0,
                                        enemy_feet,
                                        enemy_fwd,
                                        eval_combat.selected_weapon,
                                    );
                                    if let Some(wp) = picked {
                                        bot.fighting_pros_target = Some((Some(wp), 1.0));
                                    }
                                    picked
                                }
                            };
                            if let Some(wp) = duel_wp {
                                let wx = wp[0] - bot.feet[0];
                                let wy = wp[1] - bot.feet[1];
                                let wd = wx.hypot(wy);
                                if wd > 24.0 {
                                    wish = [wx / wd, wy / wd];
                                } else if let Some((_, rem)) = bot.fighting_pros_target {
                                    bot.fighting_pros_target = Some((None, rem));
                                }
                            }
                        }
                        // Exact OG `FightingEvas_Think` (`0x100bcc60`: 50% back bias) /
                        // `FightingPros_Think` (`0x100bde10`: 10% back bias) close-range strafe.
                        if horizontal < 512.0 && bot.on_ground {
                            let enter_ok = bot.ai.combat_evas_active || lcg_unit_f32(&mut rng_ev) > 0.8;
                            if enter_ok {
                                bot.ai.combat_evas_active = true;
                                let fwd = [delta[0] / horizontal, delta[1] / horizontal];
                                let side = if bot.strafe_side { 1.0 } else { -1.0 };
                                let back_prob = if active_mode == crate::engine::bot_logic::CombatSubMode::Evas { 0.5 } else { 0.9 };
                                let blend_bias = if lcg_unit_f32(&mut rng_ev) > back_prob {
                                    -1.0
                                } else if horizontal > 180.0 {
                                    1.0
                                } else if horizontal < 100.0 {
                                    -1.0
                                } else {
                                    0.0
                                };
                                let make_evas = |s: f32| {
                                    let vx = -fwd[1] * s + fwd[0] * blend_bias;
                                    let vy = fwd[0] * s + fwd[1] * blend_bias;
                                    let l = vx.hypot(vy);
                                    if l > 1e-4 { [vx / l, vy / l] } else { [-fwd[1] * s, fwd[0] * s] }
                                };
                                let cand = make_evas(side);
                                let opp = make_evas(-side);
                                if self.bot_strafe_clear(bot.feet, cand) {
                                    wish = cand;
                                } else if self.bot_strafe_clear(bot.feet, opp) {
                                    bot.strafe_side = !bot.strafe_side;
                                    wish = opp;
                                } else {
                                    bot.strafe_side = !bot.strafe_side;
                                }
                            }
                        } else {
                            bot.ai.combat_evas_active = false;
                        }
                    }
                }
                let weapon_idx = eval_combat.selected_weapon;
                let target_pitch = if horizontal > 1.0 {
                    (-delta[2].atan2(horizontal).to_degrees()).clamp(-75.0, 75.0)
                } else {
                    0.0
                };
                let facing_dot = if horizontal > 1.0 {
                    let yaw_rad = bot.yaw.to_radians();
                    (yaw_rad.cos() * delta[0] + yaw_rad.sin() * delta[1]) / horizontal
                } else {
                    1.0
                };
                let aim_aligned = if weapon_idx == 8 {
                    // Exact OG `AICallback_SUPERSONIC_Fire_Check` (`0x100b5840:55-90`):
                    // Euclidean pitch/yaw angle error magnitude < 10.0 degrees.
                    let target_yaw = if horizontal > 1.0 {
                        delta[1].atan2(delta[0]).to_degrees()
                    } else {
                        bot.yaw
                    };
                    let mut dyaw = target_yaw - bot.yaw;
                    while dyaw > 180.0 { dyaw -= 360.0; }
                    while dyaw <= -180.0 { dyaw += 360.0; }
                    let mut dpitch = target_pitch - bot.aim_pitch;
                    while dpitch > 180.0 { dpitch -= 360.0; }
                    while dpitch <= -180.0 { dpitch += 360.0; }
                    dpitch.hypot(dyaw) < 10.0
                } else if crate::engine::bot_logic::legacy_og_bugs_enabled()
                    && weapon_idx == 2
                    && skill <= 4
                {
                    // Exact OG `AICallback_SHOTGUN_Fire_Check_0` (`0x100b0050:76-96`):
                    // subtracts `55.0` eye height from `dir.z` *after* normalizing.
                    let inv = if target_dist > 1e-4 { 1.0 / target_dist } else { 0.0 };
                    let dir = [delta[0] * inv, delta[1] * inv, delta[2] * inv - 55.0];
                    let (sy, cy) = bot.yaw.to_radians().sin_cos();
                    let (sp, cp) = bot.aim_pitch.to_radians().sin_cos();
                    let fwd = [cp * cy, cp * sy, -sp];
                    fwd[0] * dir[0] + fwd[1] * dir[1] + fwd[2] * dir[2] > 0.75
                } else {
                    facing_dot > bot_weapon_aim_dot_threshold(weapon_idx, skill)
                };
                // OG `ClientSelectWeaponAnimationForMovement` (`0x100110f0`) &
                // `ClientUpdateWaistAndTorsoAim` (`0x10010270`): keep aiming stance and
                // track target pitch on Waist/Neck while facing/engaging target.
                bot.aiming = facing_dot > 0.25 || bot.fire_animation_remaining > 0.0;
                bot.aim_pitch = target_pitch;
                if aim_aligned && bot.fire_cooldown <= 0.0 && bot.fire_pause_remaining <= 0.0 {
                    let wdef = WEAPONS[weapon_idx];
                    let ammo_slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                    let ammo_cost = if weapon_idx == 8 { rules.sonic_shot_size } else { wdef.ammo_per_shot };
                    let next_ammo = (bot.ammo[ammo_slot] - ammo_cost.max(0)).max(0);
                    let shot_seed = (self.last_time.get().to_bits())
                        ^ ((index as u32).wrapping_mul(0x45d9_f3b))
                        ^ ((next_ammo as u32).wrapping_mul(0x9e37_79b9))
                        ^ (shots.len() as u32);
                    let fire_variant = bot.ideal_profile.weapon_fire_variant(weapon_idx, skill);
                    let base_dir = if wdef.is_projectile && target_dist > 1e-4 {
                        let (tvel, ton_ground) = target_id
                            .map(|tid| snapshot_vel[tid])
                            .unwrap_or(([0.0; 3], true));
                        let jitter = if skill < 9 { bot_random_aim_offset(shot_seed) } else { [0.0; 3] };
                        let mut target_eye = [
                            start[0] + delta[0] + jitter[0],
                            start[1] + delta[1] + jitter[1],
                            start[2] + delta[2] + jitter[2],
                        ];
                        // Weapon-specific aim Z-offsets (`HB`, `RL_2`, `RL_3` `C_EnemyPredict` blend).
                        if weapon_idx == 6 && target_dist < 160.0 {
                            target_eye[2] -= 6.0;
                        } else if weapon_idx == 5
                            && fire_variant == 3
                            && ton_ground
                            && target_dist / wdef.projectile_speed.max(1.0) > 0.4
                        {
                            let pred_pt = crate::engine::bot_logic::predict_enemy_position(
                                &self.bot_patrol_graph,
                                target_eye,
                                tvel,
                                target_dist / wdef.projectile_speed.max(1.0),
                                skill,
                                0.0,
                            );
                            for c in 0..3 {
                                target_eye[c] = 0.5 * (target_eye[c] + pred_pt[c]);
                            }
                        } else if weapon_idx == 5
                            && fire_variant == 2
                            && ton_ground
                            && target_dist < 512.0
                            && delta[2] > 64.0
                        {
                            target_eye[2] += 10.0;
                        }
                        let ground_vel = if ton_ground {
                            target_id
                                .map(|tid| lift_ground_vel(snapshot[tid].0))
                                .unwrap_or_else(|| lift_ground_vel(player_feet))
                        } else {
                            [0.0; 3]
                        };
                        let predicted_pos = predict_bot_projectile_aim(
                            start,
                            target_eye,
                            tvel,
                            ton_ground,
                            ground_vel,
                            weapon_idx,
                            fire_variant,
                            wdef.projectile_speed,
                            self.gravity,
                            shot_seed,
                        );
                        let resolved = if matches!(
                            (weapon_idx, fire_variant),
                            (3, 1) | (6, 1 | 2) | (5, 1 | 2 | 3)
                        ) {
                            let clamp_target_move = matches!(
                                (weapon_idx, fire_variant),
                                (3, 1) | (6, 2) | (5, 2 | 3)
                            );
                            let hit_tolerance = if (weapon_idx, fire_variant) == (5, 3) {
                                rules.missile_radius * 0.7 + 8.0
                            } else {
                                0.0
                            };
                            resolve_projectile_lead_aim_point(
                                start,
                                target_eye,
                                predicted_pos,
                                clamp_target_move,
                                hit_tolerance,
                                |a, b| {
                                    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                                    let dist = len3(d);
                                    if dist <= 1e-3 {
                                        None
                                    } else {
                                        self.trace_ray(a, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                                    }
                                },
                            )
                        } else {
                            predicted_pos
                        };
                        let rd = [resolved[0] - start[0], resolved[1] - start[1], resolved[2] - start[2]];
                        let rl = len3(rd).max(1e-6);
                        [rd[0] / rl, rd[1] / rl, rd[2] / rl]
                    } else if target_dist > 1e-4 {
                        delta.map(|v| v / target_dist)
                    } else {
                        [bot.yaw.to_radians().cos(), bot.yaw.to_radians().sin(), 0.0]
                    };
                    let spread_dir = bot_apply_og_aim_and_spread(base_dir, weapon_idx, skill, rules, shot_seed);
                    // `CheckOrRequestBotWeapon` (`0x100af500`): if switching weapons,
                    // start switch animation/sound and return without firing the same tick.
                    if bot.active_weapon != weapon_idx {
                        surface_sounds.push(("weapon/change.wav", start));
                        bot.switch_animation_remaining = 0.35;
                        bot.active_weapon = weapon_idx;
                        bot.fire_cooldown = bot.fire_cooldown.max(0.1);
                    } else {
                    let _fire_variant = bot.ideal_profile.weapon_fire_variant(weapon_idx, skill);
                    if ammo_cost > 0 {
                        bot.ammo[ammo_slot] = next_ammo;
                    }
                    let base_damage = 6 + i32::from(skill) / 3;
                    let weapon_damage = if weapon_idx == 0 {
                        base_damage
                    } else {
                        (rules.damages[weapon_idx] / 3).max(base_damage)
                    };
                    let base_dmg = if impossible { weapon_damage * 3 / 2 } else { weapon_damage };
                    let damage = if bot.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
                    if wdef.is_projectile && target_dist > 1e-4 {
                        let now_sec = self.last_time.get();
                        // InitializeGrenadeProjectile (0x1005e9e0): forward * w_grenade_speed + up * 100.
                        let ref_up = if spread_dir[2].abs() < 0.99 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
                        let right = normalize3_or(cross3(spread_dir, ref_up), [1.0, 0.0, 0.0]);
                        let up = cross3(right, spread_dir);
                        projectiles.push(Projectile::launch(
                            weapon_idx, start, spread_dir, up, rules.sonic_speed, now_sec, Some(index),
                        ));
                    } else {
                        let max_dist = hitscan_max_distance(weapon_idx, rules);
                        let brk_hit = self.trace_breakable_ray(start, spread_dir, max_dist);
                        let btn_hit = self.trace_button_ray(start, spread_dir, max_dist);
                        let actor_hit_dist = if let Some(target) = target_id {
                            player_ray_distance(start, spread_dir, snapshot[target].0, (target_dist + 48.0).min(max_dist))
                        } else {
                            player_ray_distance(start, spread_dir, player_feet, (target_dist + 48.0).min(max_dist))
                        };
                        let obj_dist = match (brk_hit, btn_hit) {
                            (Some((_, d1, _)), Some((_, d2, _))) => Some(d1.min(d2)),
                            (Some((_, d1, _)), None) => Some(d1),
                            (None, Some((_, d2, _))) => Some(d2),
                            (None, None) => None,
                        };
                        let hit_object_first = match (obj_dist, actor_hit_dist) {
                            (Some(od), Some(ad)) => od < ad,
                            (Some(_), None) => true,
                            _ => false,
                        };
                        if hit_object_first {
                            if let Some((idx, d, pos)) = brk_hit && btn_hit.is_none_or(|(_, bd, _)| d <= bd) {
                                let (scaled, _) = hitscan_damage_and_knockback(weapon_idx, d, damage, 0, rules);
                                let eff = if scaled == 0 { 0.1 } else { scaled as f32 };
                                breakable_damage.push((idx, pos, spread_dir, eff));
                            } else if let Some((idx, d, _)) = btn_hit {
                                let (scaled, _) = hitscan_damage_and_knockback(weapon_idx, d, damage, 0, rules);
                                let eff = if scaled == 0 { 0.1 } else { scaled as f32 };
                                button_damage.push((idx, eff));
                            }
                        } else if let Some(hit_dist) = actor_hit_dist {
                            let (scaled, _) = hitscan_damage_and_knockback(weapon_idx, hit_dist, damage, 0, rules);
                            if scaled > 0 {
                                if let Some(target) = target_id {
                                    bot_damage.push((index, target, scaled));
                                } else {
                                    player_damage.push((index, scaled));
                                    player_damage_hits.push([
                                        start[0] + spread_dir[0] * hit_dist,
                                        start[1] + spread_dir[1] * hit_dist,
                                        start[2] + spread_dir[2] * hit_dist,
                                    ]);
                                }
                            }
                        }
                    }
                    shots.push((start, weapon_idx));
                    shot_yaws.push(bot.yaw);
                    let (sy, cy) = bot.yaw.to_radians().sin_cos();
                    let (sp, cp) = bot.aim_pitch.to_radians().sin_cos();
                    tick_fire_events.push((index, start, [cp * cy, cp * sy, -sp]));
                    // OG `AICallback_*_Fire_Check*` (`0x100af630`–`0x100b6360`) + `CheckBotWeaponFireConditions` (`0x100af3b0`):
                    // bots obey both the weapon's own fire interval and the skill-scaled cooldown / burst-pause cycle.
                    bot.fire_cooldown = bot_weapon_fire_cooldown(
                        weapon_idx,
                        skill,
                        wdef.fire_interval,
                        rules.rifle_delay,
                        fire_variant,
                        true,
                        &mut bot.fire_burst_elapsed,
                        &mut bot.fire_pause_remaining,
                    );
                    bot.fire_animation_remaining = 0.132;
                    // OG `ThinkWeaponShotgun` (`0x1011c9d0` -> `0x1011c950`) and
                    // `PlayGrenadePostFireReloadAnim` (`0x1011c520`): emit reload sound via
                    // `ServerObjectAddSoundEvent` after fire animation ends if ammo remains.
                    if weapon_idx == 2 && bot.ammo[2] > 0 {
                        let ft = self.view_weapon_frame_time(2);
                        bot.reload_sound_timer = Some((2, "weapon/shotgun/shotgun_reload.wav", 13.0 * ft));
                    } else if weapon_idx == 3 && bot.ammo[3] > 0 {
                        let ft = self.view_weapon_frame_time(3);
                        bot.reload_sound_timer = Some((3, "weapon/gl/reload.wav", 9.0 * ft));
                    } else if weapon_idx == 6 {
                        // OG `WeaponUse_Hyperblaster` (`0x1011d6f0`): emit `start_1.wav` on spin-up.
                        if bot.hyperblaster_stop_timer.is_none() {
                            surface_sounds.push(("weapon/hyperblaster/start_1.wav", start));
                        }
                        bot.hyperblaster_stop_timer = Some(0.25);
                    }
                    }
                }
            } else {
                // Exact OG post-LOS suppression durations (`0x100afa60`, `0x100b0e60`..`0x100b6360`).
                bot.last_enemy_lost_time += dt;
                let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                    .and_then(|s| s.parse::<u8>().ok())
                    .or(bot.ideal_profile.base_skill_override)
                    .unwrap_or(0)
                    .min(9);
                let widx = bot.active_weapon;
                let fire_variant = bot.ideal_profile.weapon_fire_variant(widx, skill);
                let max_suppress = match (widx, fire_variant) {
                    (1, 1) | (7, 1) => 0.5,
                    (6, 0) => 0.3,
                    (6, 1 | 2) => 0.6,
                    (5, 1) => 0.6,
                    (5, 2) => 1.5,
                    (5, 3) => if bot.ammo[5] >= 3 { 32.0 } else { 3.0 },
                    _ => 0.0,
                };
                if max_suppress > 0.0 && bot.last_enemy_lost_time <= max_suppress {
                    bot.aiming = true;
                } else {
                    bot.fire_burst_elapsed = 0.0;
                    bot.aiming = bot.fire_animation_remaining > 0.0;
                    if !bot.aiming {
                        bot.aim_pitch *= 1.0 - (dt * 6.0).min(1.0);
                        if bot.aim_pitch.abs() < 0.1 {
                            bot.aim_pitch = 0.0;
                        }
                    }
                }
                let rocket_ladder_blocked = widx == 5
                    && rocket_fire_blocked_for_safety(self.player_on_ladder(bot.feet), true);
                if max_suppress > 0.0
                    && !rocket_ladder_blocked
                    && bot.last_enemy_lost_time <= max_suppress
                    && bot.fire_cooldown <= 0.0
                    && bot.fire_pause_remaining <= 0.0
                    && let Some(lpos) = bot.last_enemy_pos
                {
                    let delta = [lpos[0] - start[0], lpos[1] - start[1], lpos[2] - start[2]];
                    let dist = len3(delta);
                    let wdef = WEAPONS[widx];
                    let ammo_slot = if widx == 8 { 6 } else { widx };
                    let ammo_cost = if widx == 8 { rules.sonic_shot_size } else { wdef.ammo_per_shot };
                    if dist > 48.0 && dist < 1200.0 && bot.ammo[ammo_slot] >= ammo_cost {
                        let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                        let max_turn = (32.0 * (dt * 30.0).max(0.5)).min(180.0);
                        bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                        let dir = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
                        let now_sec = self.last_time.get();
                        bot.ammo[ammo_slot] = (bot.ammo[ammo_slot] - ammo_cost.max(0)).max(0);
                        if wdef.is_projectile {
                            // Suppressive projectile fire uses a straight, non-bouncing shot.
                            let mut shot = Projectile::from_motion(
                                widx, start, dir.map(|x| x * wdef.projectile_speed), now_sec, Some(index),
                            );
                            shot.bounce = false;
                            projectiles.push(shot);
                        } else {
                            // Hitscan suppression (`MG_1` / `ELEKTRA_1`): never spawn a zero-speed Projectile.
                            let max_dist = hitscan_max_distance(widx, rules);
                            let base_damage = 6 + i32::from(skill) / 3;
                            let weapon_damage = (rules.damages[widx] / 3).max(base_damage);
                            let damage = if bot.boomer_timer > 0.0 { weapon_damage * 4 } else { weapon_damage };
                            if let Some((bidx, d, pos)) = self.trace_breakable_ray(start, dir, max_dist) {
                                let (scaled, _) = hitscan_damage_and_knockback(widx, d, damage, 0, rules);
                                breakable_damage.push((bidx, pos, dir, if scaled == 0 { 0.1 } else { scaled as f32 }));
                            } else if let Some((bidx, d, _)) = self.trace_button_ray(start, dir, max_dist) {
                                let (scaled, _) = hitscan_damage_and_knockback(widx, d, damage, 0, rules);
                                button_damage.push((bidx, if scaled == 0 { 0.1 } else { scaled as f32 }));
                            }
                        }
                        shots.push((start, widx));
                        shot_yaws.push(bot.yaw);
                        tick_fire_events.push((index, start, dir));
                        bot.fire_cooldown = bot_weapon_fire_cooldown(
                            widx, skill, wdef.fire_interval, rules.rifle_delay, fire_variant, false,
                            &mut bot.fire_burst_elapsed, &mut bot.fire_pause_remaining,
                        );
                        bot.fire_animation_remaining = 0.132;
                        if widx == 6 {
                            if bot.hyperblaster_stop_timer.is_none() {
                                surface_sounds.push(("weapon/hyperblaster/start_1.wav", start));
                            }
                            bot.hyperblaster_stop_timer = Some(0.25);
                        }
                    }
                } else if bot.last_enemy_lost_time > max_suppress.max(1.0) {
                    bot.last_enemy_pos = None;
                }
            }
            // Match OG `AICallback_FightingEvas_Think` (`0x100bcc60`): when combat evasion
            // returns without a clear strafe direction (`wish == [0, 0]`), keep executing the
            // underlying movement objective (`OB_FindItem`, `OB_Walk`, CTF, DOM) while still
            // aiming and firing at `selected`.
            let trace_on = ai_trace_enabled();
            let mut trace_top_items = String::new();
            let mut trace_role: &'static str = "none";
            let mut trace_branch: &'static str = if selected.is_some() && wish != [0.0, 0.0] {
                "OB_Fighting"
            } else {
                "none"
            };
            let mut trace_target: Option<[f32; 3]> = None;
            if wish == [0.0, 0.0] {
                let combat_yaw = selected.map(|_| bot.yaw);
                // Real OG behavior confirmed from `captures/KC37.log` and `captures/LR30037.log`:
                // - When unarmed (pistol only), unowned weapons score ~+4000 higher than armor/ammo
                //   so both `Carrier` and `BaseDefender` grab a real weapon before rushing objectives.
                // - When both flags are carried (`CTF_Carrier_Check` `0x10094650`), the carrier also
                //   opportunistically grabs pickups within `400 + 100*unarmed + 2*(100-hp)`.
                // Exact OG `GetEntityUsableWeaponsMask` (`0x100c0c80`): non-pistol weapon with ammo > 0.
                let has_usable_weapon = bot_usable_weapons_mask(bot, rules.sonic_shot_size) != 0;
                let unarmed = !has_usable_weapon;
                // Refresh per-bot 256-node / 32-hop BFS cache (`RefreshBotVisibleWaypoints` `0x100e2610`).
                let cached_bot_rp = if !self.bot_patrol_graph.is_empty() {
                    let brp = self.bot_patrol_graph.iter().enumerate().min_by(|(_, a), (_, b)| {
                        let da = (a.origin[0] - bot.feet[0]).powi(2) + (a.origin[1] - bot.feet[1]).powi(2) + (a.origin[2] - bot.feet[2]).powi(2);
                        let db = (b.origin[0] - bot.feet[0]).powi(2) + (b.origin[1] - bot.feet[1]).powi(2) + (b.origin[2] - bot.feet[2]).powi(2);
                        da.total_cmp(&db)
                    }).map(|(i, _)| i);
                    let skip_spawn_wp_cache = crate::engine::bot_logic::legacy_og_bugs_enabled()
                        && !bot.ai.spawn_waypoint_initialized;
                    if skip_spawn_wp_cache {
                        bot.visible_wp_cache = Default::default();
                    } else if let Some(bot_rp) = brp {
                        bot.visible_wp_cache.refresh(&self.bot_patrol_graph, bot_rp);
                    }
                    brp
                } else {
                    None
                };
                if bot.ai.nearest_rp_cache_graph_len != self.bot_patrol_graph.len() {
                    bot.ai.nearest_rp_cache.clear();
                    bot.ai.nearest_rp_cache_graph_len = self.bot_patrol_graph.len();
                }
                let rp_cache = std::cell::RefCell::new(std::mem::take(&mut bot.ai.nearest_rp_cache));
                let visible_wp_count = if self.bot_patrol_graph.is_empty() {
                    0
                } else {
                    bot.visible_wp_cache.count
                };
                let now_time = self.rotator_time;
                bot.find_item_think_timer = (bot.find_item_think_timer - dt).max(0.0);
                let nearest_rp = |pos: [f32; 3]| -> Option<usize> {
                    if self.bot_patrol_graph.is_empty() {
                        return None;
                    }
                    let key = [pos[0].to_bits(), pos[1].to_bits(), pos[2].to_bits()];
                    if let Some(&idx) = rp_cache.borrow().get(&key) {
                        return Some(idx);
                    }
                    let idx = self.bot_patrol_graph
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let da = (a.origin[0] - pos[0]).powi(2) + (a.origin[1] - pos[1]).powi(2) + (a.origin[2] - pos[2]).powi(2);
                            let db = (b.origin[0] - pos[0]).powi(2) + (b.origin[1] - pos[1]).powi(2) + (b.origin[2] - pos[2]).powi(2);
                            da.total_cmp(&db)
                        })
                        .map(|(i, _)| i)?;
                    rp_cache.borrow_mut().insert(key, idx);
                    Some(idx)
                };
                let mut chosen_pickup_target: Option<[f32; 3]> = None;
                let mut ran_find_item_think = false;
                let mut take_item_just_completed = false;
                let mut find_best_item = |b: &BotActor, max_dist: f32, min_score: f32, role_ctx: Option<(crate::engine::bot_logic::CtfItemRole, bool, bool, bool, [f32; 3], bool, bool)>| -> Option<[f32; 3]> {
                    // Exact OG `AICallback_FindItem_Think` (`0x100b7c90`) `4.0s` cadence:
                    // keep pursuing the committed `active_pickup_target` while it remains
                    // spawned and needed so bots do not ping-pong at 60 Hz across a `64.0u`
                    // `C_ItemState` bad_position boundary.
                    if b.find_item_think_timer > 0.0 {
                        if let Some(prev) = b.active_pickup_target {
                            // Exact OG `AICallback_TakeItem_Check` (`0x100b7520:104, 115`): abort
                            // on 30.0s timeout or when respawn timer exceeds `4.0s` / empty pad.
                            let timed_out = b.ai.take_item_timeout > 0.0
                                && now_time > b.ai.take_item_timeout;
                            let prev_dist = (prev[0] - b.feet[0])
                                .hypot(prev[1] - b.feet[1])
                                .hypot(prev[2] - b.feet[2]);
                            if !timed_out
                                && let Some(p) = self.pickups.iter().find(|p| {
                                    p.origin == prev
                                        && (p.respawn_timer <= 0.0
                                            || (p.respawn_timer <= 4.0 && prev_dist > 64.0))
                                })
                            {
                                let item_id = pickup_kind_to_og_item_id(&p.kind);
                                let eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                    health: b.health as f32,
                                    armor: b.armor,
                                    has_medipack: b.medipacks > 0,
                                    owned_weapons: b.owned_weapons,
                                    ammo: b.ammo,
                                    has_usable_weapon,
                                    item_staleness: 0.0,
                                    enemy_unseen_time: (now_time - b.ai.spawn_time).max(0.0),
                                    hurt_damage: 0.0,
                                    sonic_shot_size: rules.sonic_shot_size,
                                };
                                let still_wanted = match b
                                    .ideal_profile
                                    .base_get_item_proc
                                    .evaluate_item_goal(item_id, &eval_input)
                                {
                                    Some(Some(v)) => v > 0.0,
                                    Some(None) => false,
                                    None => evaluate_bot_item_goal_score(b, item_id) > 0.0,
                                };
                                if still_wanted {
                                    chosen_pickup_target = Some(prev);
                                    return Some(prev);
                                }
                            }
                            take_item_just_completed = true;
                        }
                        // Exact OG `AICallback_FindItem_Think` (`0x100b7c90`): never fall through
                        // the 4.0s cooldown while `OB_FindItem` is waiting to re-think.
                        return None;
                    }
                    ran_find_item_think = true;
                    let mut candidates: Vec<(f32, f32, _)> = self.pickups
                        .iter()
                        // Exact OG `AICallback_C_NearstItems` (`0x100a57d0`): include spawned items
                        // and items respawning within `20.0s` (penalized by `R_*_BaseGetItem`).
                        .filter(|p| p.respawn_timer <= 20.0)
                        .filter_map(|p| {
                            let d_xy = (p.origin[0] - b.feet[0]).hypot(p.origin[1] - b.feet[1]);
                            let dz = p.origin[2] - b.feet[2];
                            let d = d_xy.hypot(dz);
                            if d > max_dist { return None; }
                            // Exact OG `TakeItem_Check` (`0x100b7520:104`): avoid camping on empty pads.
                            let respawn_ok = p.respawn_timer <= 0.0
                                || (p.respawn_timer <= 4.0 && d / 320.0 >= p.respawn_timer)
                                || (b.ideal_profile.base_get_item_proc
                                    == crate::engine::bot_logic::BotItemPersona::Mario
                                    && p.respawn_timer <= 20.0
                                    && d / 320.0 >= p.respawn_timer - 1.0);
                            if !respawn_ok {
                                return None;
                            }
                            let item_state = b.item_states.get(&item_state_key(p.origin));
                            // Exact OG `AICallback_FindItem_Think` (`0x100b7c90`): skip items within 64u
                            // of any recorded failed/blocked position in `C_ItemState`.
                            if item_state.is_some_and(|st| st.is_bad_position(b.feet)) {
                                return None;
                            }
                            if let Some(st) = item_state {
                                let p_skip = crate::engine::bot_logic::nearest_items_fail_skip_prob(
                                    st.fail_count,
                                    (now_time - st.last_visited).max(0.0),
                                );
                                if p_skip > 0.0 {
                                    let mut r = now_time.to_bits()
                                        ^ (index as u32).wrapping_mul(0x9e37_79b9)
                                        ^ p.origin[0].to_bits();
                                    if lcg_unit_f32(&mut r) < p_skip {
                                        return None;
                                    }
                                }
                            }
                            // Exact OG `SortItemEntitiesByDistance` (`0x100a56a0`): Z delta weighted by 1.25.
                            let dz_sort = dz * 1.25;
                            let d_sort_sq = d_xy * d_xy + dz_sort * dz_sort;
                            Some((d_sort_sq, d, p))
                        })
                        .collect();
                    // Exact OG `AICallback_C_NearstItems` (`0x100a57d0`): sort all valid items by
                    // Z-weighted distance from bot and keep up to 24 nearest (`0x17 < index`).
                    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
                    candidates.truncate(24);
                    let nearest_cluster = |pos: [f32; 3]| -> Option<usize> {
                        let rp_idx = nearest_rp(pos)?;
                        self.bot_patrol_graph[rp_idx]
                            .cluster_idx
                            .or_else(|| {
                                self.bot_refpoint_clusters
                                    .iter()
                                    .position(|c| c.points.contains(&rp_idx))
                            })
                            .or_else(|| {
                                self.bot_refpoint_clusters
                                    .iter()
                                    .enumerate()
                                    .min_by(|(_, a), (_, b)| {
                                        let da = (a.origin[0] - pos[0]).powi(2) + (a.origin[1] - pos[1]).powi(2) + (a.origin[2] - pos[2]).powi(2);
                                        let db = (b.origin[0] - pos[0]).powi(2) + (b.origin[1] - pos[1]).powi(2) + (b.origin[2] - pos[2]).powi(2);
                                        da.total_cmp(&db)
                                    })
                                    .map(|(i, _)| i)
                            })
                    };
                    let own_stand_cluster = role_ctx.and_then(|(_, _, _, _, own_stand, base_def_active, _)| {
                        if base_def_active && !self.bot_refpoint_clusters.is_empty() {
                            nearest_cluster(own_stand)
                        } else {
                            None
                        }
                    });
                    let mut scored: Vec<(f32, u32, f32, f32, f32, [f32; 3])> = candidates
                        .into_iter()
                        .filter_map(|(_, d, p)| {
                            let d_xy = (p.origin[0] - b.feet[0]).hypot(p.origin[1] - b.feet[1]);
                            let item_id = pickup_kind_to_og_item_id(&p.kind);
                            let item_state = b.item_states.get(&item_state_key(p.origin));
                            let item_rp = if !self.bot_patrol_graph.is_empty() {
                                let rp_idx = nearest_rp(p.origin)?;
                                let rp = &self.bot_patrol_graph[rp_idx];
                                // Exact OG `C_Nearst_Items` / `FindItem_Think` (`0x100b7c90`) filter:
                                // skip if item is > 288u from its linked refpoint on X/Y, > 144u on Z
                                // (`2*dz > 288`), or `dx^2 + dy^2 + (2*dz)^2 > 82944.0` (`288^2`).
                                // Mario (`0x1007b350`) and Lr300 (`0x10081800`) do NOT apply this filter.
                                if !matches!(
                                    b.ideal_profile.find_item_think_proc,
                                    crate::engine::bot_logic::BotItemPersona::Mario
                                        | crate::engine::bot_logic::BotItemPersona::Lr300
                                ) {
                                    let rdx = p.origin[0] - rp.origin[0];
                                    let rdy = p.origin[1] - rp.origin[1];
                                    let rdz2 = (p.origin[2] - rp.origin[2]) * 2.0;
                                    if rdx.abs() > 288.0 || rdy.abs() > 288.0 || rdz2.abs() > 288.0
                                        || rdx * rdx + rdy * rdy + rdz2 * rdz2 > 82944.0
                                    {
                                        return None;
                                    }
                                }
                                Some(rp_idx)
                            } else {
                                None
                            };
                            // Exact OG `FindItem_Think` (`0x100b7c90`): pass `Some(hops)` when inside
                            // the 256-node BFS cache, or `None` when outside (triggers the
                            // `urge * 0.7 + clamp(((bot.z - 100) - item.z) * 0.006, 0, 3.072)` branch).
                            let hops = item_rp
                                .and_then(|rp_idx| b.visible_wp_cache.hops.get(&rp_idx))
                                .map(|&h| f32::from(h));
                            // Intentional non-OG patch (ReverseDijkstra mode only): when BFS completed
                            // below the 256-node cap, skip items absent from `hops` so reverse-Dijkstra
                            // does not route to a disconnected node across a solid wall.
                            // Exact OG `FindItem_Think` (`0x100b7c90`) does NOT skip them — it relies on
                            // the `else` branch below (`clamp(((bot.z - 100) - item.z) * 0.006, 0, 3.072)`)
                            // so bots can drop off isolated high ledges like `enter` cluster 15.
                            if NavPathMode::from_env() == NavPathMode::ReverseDijkstra
                                && hops.is_none()
                                && item_rp.is_some()
                                && (4..256).contains(&b.visible_wp_cache.count)
                            {
                                return None;
                            }
                            let item_z = item_rp.map_or(p.origin[2], |rp_idx| {
                                self.bot_patrol_graph[rp_idx].origin[2]
                            });
                            let mut fp = crate::engine::bot_logic::find_item_fp_factor_for_persona(
                                b.ideal_profile.find_item_think_proc,
                                visible_wp_count,
                                b.feet[2],
                                item_z,
                                hops,
                            );
                            // Exact OG `FindItem_Think` (`0x100b7c90`): initial `flScore` checks `> 10`
                            // while `ScoreBotItemGoal*` subtracts `damage * 800.0` for any `damage > 0`.
                            let hurt_damage_any = item_rp.and_then(|rp_idx| {
                                let pt = &self.bot_patrol_graph[rp_idx];
                                self.hurts.iter().find(|h| {
                                    h.active && h.damage > 0 && (0..3).all(|a| {
                                        pt.origin[a] >= h.bounds_min[a] && pt.origin[a] <= h.bounds_max[a]
                                    })
                                }).map(|h| h.damage)
                            });
                            let hurt_damage_gt10 = hurt_damage_any.filter(|&d| d > 10);
                            let last_visited = item_state.map_or(0.0, |st| st.last_visited);
                            let mut score_init = if let Some(dmg) = hurt_damage_gt10 {
                                dmg as f32 * -800.0
                            } else {
                                let fail_count = item_state.map_or(0, |st| st.fail_count);
                                let freshness = (now_time - last_visited).clamp(0.0, 300.0) * 2.0;
                                let fail_pen = match b.ideal_profile.find_item_think_proc {
                                    crate::engine::bot_logic::BotItemPersona::Mario
                                    | crate::engine::bot_logic::BotItemPersona::Lr300 => -30.0,
                                    _ => -50.0,
                                };
                                f32::from(fail_count) * fail_pen + freshness
                            };
                            if matches!(
                                b.ideal_profile.find_item_think_proc,
                                crate::engine::bot_logic::BotItemPersona::Mario
                                    | crate::engine::bot_logic::BotItemPersona::Lr300
                            ) && hurt_damage_gt10.is_none()
                            {
                                let mut enemies_prox: Vec<([f32; 3], bool, bool)> = snapshot
                                    .iter()
                                    .enumerate()
                                    .filter(|&(oi, o)| {
                                        oi != index
                                            && o.1
                                            && (!team_game || o.2.as_deref() != own_team)
                                    })
                                    .map(|(oi, o)| {
                                        let is_cur = b.combat_target == Some(Some(oi));
                                        let targets_me = snapshot_combat[oi].1 == Some(Some(index));
                                        (o.0, is_cur, targets_me)
                                    })
                                    .collect();
                                if !player_notarget
                                    && player_health > 0.0
                                    && (!team_game || own_team != Some(&b"1"[..]))
                                {
                                    enemies_prox.push((
                                        player_feet,
                                        b.combat_target == Some(None),
                                        player_targeting_me,
                                    ));
                                }
                                score_init += crate::engine::bot_logic::find_item_enemy_proximity_score(
                                    b.ideal_profile.find_item_think_proc,
                                    b.health as f32,
                                    b.armor,
                                    has_usable_weapon,
                                    b.owned_weapons[5] && b.ammo[5] > 0,
                                    b.owned_weapons[4] && b.ammo[4] > 0,
                                    b.feet,
                                    p.origin,
                                    &enemies_prox,
                                );
                            }
                            // Exact OG `FindItem_Think` (`0x100b7c90` / `0x1007b350` / `0x10081800`):
                            // require clear LOS (`C_ItemState.flLast_value > 0`). Mario uses `|dz| < 32`
                            // and `fp *= 5.0` only; others use `|dz| < 48`, `+100.0`, and `fp *= 5.0`.
                            let is_mario_fi = b.ideal_profile.find_item_think_proc
                                == crate::engine::bot_logic::BotItemPersona::Mario;
                            let z_lim = if is_mario_fi { 32.0 } else { 48.0 };
                            if b.on_ground
                                && (p.origin[0] - b.feet[0]).abs() <= 128.0
                                && (p.origin[1] - b.feet[1]).abs() <= 128.0
                                && d_xy <= 128.0
                                && (p.origin[2] - b.feet[2]).abs() < z_lim
                            {
                                let it_pos = [p.origin[0], p.origin[1], p.origin[2] + 16.0];
                                let idelta = [it_pos[0] - start[0], it_pos[1] - start[1], it_pos[2] - start[2]];
                                let idist = len3(idelta);
                                let los_clear = idist <= 1.0
                                    || self.trace_ray(start, idelta.map(|v| v / idist), idist).is_none();
                                if los_clear {
                                    if !is_mario_fi {
                                        score_init += 100.0;
                                    }
                                    fp *= 5.0;
                                }
                            }
                            // Per-bot `R_*_BaseGetItem` dispatch (`Data/Scripts/*.map` → `ShineEng.dll`):
                            // `Baster` (`0x100790a0`/`0x100786e0`), `Mario` (`0x1007f4e0`/`0x1007ec00`),
                            // `Lr300` (`0x10085e60`/`0x10085450`), `Ron` (`0x1008b4d0`/`0x1008ab50`),
                            // `Gregor` (`0x10091190`/`0x10090640`), fallback `AICallback_R_BaseGetItem`.
                            let eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                health: b.health as f32,
                                armor: b.armor,
                                has_medipack: b.medipacks > 0,
                                owned_weapons: b.owned_weapons,
                                ammo: b.ammo,
                                has_usable_weapon,
                                item_staleness: (now_time - last_visited).max(0.0),
                                enemy_unseen_time: (now_time - b.ai.spawn_time).max(0.0),
                                hurt_damage: hurt_damage_any.unwrap_or(0) as f32,
                                sonic_shot_size: rules.sonic_shot_size,
                            };
                            let (dfp_mario, dscore_mario) =
                                if b.ideal_profile.base_get_item_proc == crate::engine::bot_logic::BotItemPersona::Mario
                                    && p.respawn_timer > 0.0
                                {
                                    let travel = d / 320.0;
                                    crate::engine::bot_logic::mario_find_item_respawn_arrival_boost(
                                        p.respawn_timer,
                                        travel,
                                    )
                                } else {
                                    (0.0, 0.0)
                                };
                            let fp = fp + dfp_mario;
                            let (raw, base_score, cand_needed) = match b.ideal_profile.base_get_item_proc.evaluate_item_goal(item_id, &eval_input) {
                                Some(Some(v)) => {
                                    let is_dropped = p.despawn_timer.is_some();
                                    let adj = crate::engine::bot_logic::apply_dropped_item_goal_modifier(
                                        b.ideal_profile.base_get_item_proc,
                                        item_id,
                                        is_dropped,
                                        true,
                                        &b.owned_weapons,
                                        &b.ammo,
                                        v,
                                    ) + crate::engine::bot_logic::ctf_flag_item_goal_score(
                                        item_id,
                                        if own_team == Some(b"2") { 2 } else { 1 },
                                    );
                                    (adj, (fp + 1.0) * adj + dscore_mario, true)
                                }
                                Some(None) => {
                                    let pen = match b.ideal_profile.base_get_item_proc {
                                        crate::engine::bot_logic::BotItemPersona::Mario
                                        | crate::engine::bot_logic::BotItemPersona::Gregor => -1000.0,
                                        _ => -100.0,
                                    };
                                    (0.0, pen, false)
                                }
                                None => {
                                    let v = evaluate_bot_item_goal_score(b, item_id);
                                    (v, (fp + 1.0) * v + dscore_mario, v > 0.0)
                                }
                            };
                            let ctf_delta = if let Some((role, own_carried, own_home, i_carry, own_stand, base_def_active, base_def_is_main)) = role_ctx {
                                let d_stand = (p.origin[0] - own_stand[0])
                                    .hypot(p.origin[1] - own_stand[1])
                                    .hypot(p.origin[2] - own_stand[2]);
                                // Exact OG lookup (`R_BaseDefender` `0x10096c60`):
                                // `cluster = *(int *)(entity->refpoint + 0xd4)` via `refpoint` membership.
                                let (same_cluster, adj_cluster) = if base_def_active && !self.bot_refpoint_clusters.is_empty() {
                                    match (nearest_cluster(p.origin), own_stand_cluster) {
                                        (Some(ic), Some(sc)) if ic == sc => (true, false),
                                        (Some(ic), Some(sc)) => (false, self.bot_refpoint_clusters[sc].neighbor_clusters.contains(&ic)),
                                        _ => (false, false),
                                    }
                                } else {
                                    (false, false)
                                };
                                crate::engine::bot_logic::ctf_take_item_score_delta(
                                    &crate::engine::bot_logic::CtfItemScoreParams {
                                        role,
                                        item_id,
                                        is_own_flag: false,
                                        is_enemy_flag: false,
                                        is_dropped_flag: false,
                                        own_flag_carried: own_carried,
                                        own_flag_home: own_home,
                                        bot_carries_enemy_flag: i_carry,
                                        has_usable_weapon,
                                        bot_armor: b.armor,
                                        carrier_stuck_count: b.ai.carrier_stuck_count,
                                        dist_to_bot: d,
                                        dist_to_own_flag: d_stand,
                                        base_defender_active: base_def_active,
                                        base_defender_is_main: base_def_is_main,
                                        same_cluster_as_own_flag: same_cluster,
                                        adj_cluster_as_own_flag: adj_cluster,
                                    },
                                )
                            } else {
                                // Exact OG: the +4000.0 unarmed weapon boost exists strictly inside
                                // `AICallback_CTF_R_Carrier` (`0x100967d0`), not non-CTF modes.
                                // `EvaluateBotItemGoalScore` (`0x100c0d20`) already adds the unarmed
                                // weapon bonus (+120..+220) in TDM/DM/Domination.
                                0.0
                            };
                            let base_org_delta = {
                                let bad_pos_near = item_state.is_some_and(|st| {
                                    st.bad_positions.iter().any(|bp| {
                                        let dx = bp[0] - b.feet[0];
                                        let dy = bp[1] - b.feet[1];
                                        let dz = bp[2] - b.feet[2];
                                        dx.abs() <= 64.0 && dy.abs() <= 64.0 && dz.abs() <= 64.0
                                            && dx * dx + dy * dy + dz * dz <= 4096.0
                                    })
                                });
                                let has_breakaway = item_rp.is_some_and(|idx| self.bot_patrol_graph[idx].has_breakaway);
                                let bot_rp = cached_bot_rp;
                                let same_rp = item_rp.is_some() && item_rp == bot_rp;
                                // Match OG `IsBotAirborneOrFalling` (`0x100da6c0`): only suppress
                                // category-6 items when the bot has no solid ground within
                                // `gravity * 0.1 + 18.0` units below (prevents 4u step-down lips
                                // on `af` from triggering `-20000.0`).
                                let airborne_with_main_obj = self.is_bot_airborne_or_falling(b)
                                    && (b.active_pickup_target.is_some() || b.ctf_defend_returning);
                                crate::engine::bot_logic::base_org_ctrl_item_score_delta_for_persona(
                                    b.ideal_profile.base_org_ctrl_proc,
                                    d,
                                    bad_pos_near,
                                    has_breakaway,
                                    b.water_level > 0,
                                    same_rp,
                                ) + crate::engine::bot_logic::base_org_ctrl_airborne_item_penalty(
                                    b.ideal_profile.base_org_ctrl_proc,
                                    airborne_with_main_obj,
                                )
                            };
                            let active_enemy_ctx = if let Some((target_id, enemy_delta, _)) = selected {
                                let enemy_hp = target_id
                                    .and_then(|id| snapshot_combat.get(id))
                                    .map_or(player_health, |c| c.0 as f32);
                                let st_opt = b.ai.enemy_states.get(&target_id);
                                let vis_now = st_opt.map_or(true, |st| st.visible_now);
                                let dt_vis = st_opt.map_or(0.0, |st| (now_es - st.last_visible_time).max(0.0));
                                Some((enemy_delta, enemy_hp, vis_now, dt_vis))
                            } else {
                                b.ai.enemy_states
                                    .iter()
                                    .filter(|(_, st)| (now_es - st.last_visible_time) <= 5.0)
                                    .max_by(|a, c| a.1.last_visible_time.total_cmp(&c.1.last_visible_time))
                                    .map(|(_, st)| {
                                        let ed = [
                                            st.last_seen_pos[0] - start[0],
                                            st.last_seen_pos[1] - start[1],
                                            st.last_seen_pos[2] - start[2],
                                        ];
                                        (ed, st.estimated_hp, st.visible_now, (now_es - st.last_visible_time).max(0.0))
                                    })
                            };
                            let has_any_owned_weapon = b.owned_weapons[1..].iter().any(|&w| w);
                            let evas_delta = if let Some((enemy_delta, enemy_hp, vis_now, dt_vis)) = active_enemy_ctx {
                                let e_dist = (enemy_delta[0] * enemy_delta[0]
                                    + enemy_delta[1] * enemy_delta[1]
                                    + enemy_delta[2] * enemy_delta[2])
                                    .sqrt();
                                let to_item = [
                                    p.origin[0] - b.feet[0],
                                    p.origin[1] - b.feet[1],
                                    p.origin[2] - b.feet[2],
                                ];
                                let dot = if d > 1e-3 && e_dist > 1e-3 {
                                    (to_item[0] * enemy_delta[0]
                                        + to_item[1] * enemy_delta[1]
                                        + to_item[2] * enemy_delta[2])
                                        / (d * e_dist)
                                } else {
                                    0.0
                                };
                                let engage_dist = (b.ideal_profile.enemy_critical_dist * 0.45).clamp(160.0, 480.0);
                                let pros_vis_window = match b.ideal_profile.fighting_pros_proc {
                                    crate::engine::bot_logic::BotItemPersona::Generic => !vis_now && dt_vis <= 3.0,
                                    crate::engine::bot_logic::BotItemPersona::Mario => vis_now && dt_vis <= 5.0,
                                    _ => vis_now && dt_vis <= 3.0,
                                };
                                let duel_vis_window = match b.ideal_profile.fighting_duel_proc {
                                    crate::engine::bot_logic::BotItemPersona::Generic => !vis_now && dt_vis <= 3.0,
                                    _ => vis_now && dt_vis <= 3.0,
                                };
                                let fighting_base = crate::engine::bot_logic::fighting_item_score_delta_for_persona(
                                    b.ideal_profile.fighting_proc,
                                    item_id,
                                    enemy_hp,
                                    b.active_weapon,
                                    &b.owned_weapons,
                                    has_usable_weapon,
                                    &b.ammo,
                                );
                                fighting_base + if b.health < 25 && b.medipacks == 0 {
                                    let mario_evas_pen = if b.ideal_profile.fighting_evas_proc
                                        == crate::engine::bot_logic::BotItemPersona::Mario
                                    {
                                        crate::engine::bot_logic::mario_fighting_evas_hp_armor_penalty(
                                            b.health as f32,
                                            b.armor,
                                        )
                                    } else {
                                        0.0
                                    };
                                    mario_evas_pen + crate::engine::bot_logic::fighting_evas_item_score_delta_for_persona(
                                        b.ideal_profile.fighting_evas_proc,
                                        item_id,
                                        b.health as f32,
                                        b.medipacks > 0,
                                        has_any_owned_weapon,
                                        d,
                                        e_dist,
                                        dot,
                                        fp,
                                    )
                                } else if e_dist > engage_dist {
                                    crate::engine::bot_logic::fighting_pros_item_score_delta_for_persona(
                                        b.ideal_profile.fighting_pros_proc,
                                        raw,
                                        b.health as f32,
                                        b.armor,
                                        enemy_hp,
                                        pros_vis_window,
                                        d,
                                        e_dist,
                                        dot,
                                        fp,
                                    )
                                } else {
                                    crate::engine::bot_logic::fighting_duel_item_score_delta_for_persona(
                                        b.ideal_profile.fighting_duel_proc,
                                        duel_vis_window,
                                        d,
                                        e_dist,
                                        dot,
                                        fp,
                                    )
                                }
                            } else {
                                0.0
                            };
                            let dom_def_delta = if team_game && !self.dom_points.is_empty() {
                                let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                                let usable_mask = bot_usable_weapons_mask(b, rules.sonic_shot_size);
                                let nearest_owned_dist = if dom_is_points_defender {
                                    self.dom_points
                                        .iter()
                                        .filter(|pt| pt.owner_team == bot_team)
                                        .map(|pt| {
                                            let dx = p.origin[0] - pt.origin[0];
                                            let dy = p.origin[1] - pt.origin[1];
                                            let dz = p.origin[2] - pt.origin[2];
                                            (dx * dx + dy * dy + dz * dz).sqrt()
                                        })
                                        .min_by(f32::total_cmp)
                                } else {
                                    None
                                };
                                let mario_dom = if b.ideal_profile.base_get_item_proc
                                    == crate::engine::bot_logic::BotItemPersona::Mario
                                {
                                    crate::engine::bot_logic::mario_base_get_item_dom_delta(
                                        usable_mask,
                                        b.armor,
                                        b.health as f32,
                                    )
                                } else {
                                    0.0
                                };
                                let take_dom = if b.active_pickup_target.is_some() {
                                    crate::engine::bot_logic::take_item_dom_score_delta(
                                        b.ideal_profile.take_item_proc,
                                        raw,
                                        usable_mask,
                                        b.armor,
                                        b.health as f32,
                                    )
                                } else {
                                    0.0
                                };
                                nearest_owned_dist
                                    .map(|dist| {
                                        crate::engine::bot_logic::dom_points_defender_full_score_delta(
                                            6,
                                            0,
                                            dist,
                                            dist,
                                            dist < 256.0,
                                            false,
                                            b.dom_active_point.is_some(),
                                            !has_usable_weapon,
                                        )
                                    })
                                    .unwrap_or(0.0)
                                    + mario_dom
                                    + take_dom
                                    + if dom_escort_owner.is_some() {
                                        crate::engine::bot_logic::DOM_OWNER_DEFENDER_ITEM_PENALTY
                                    } else {
                                        0.0
                                    }
                                    + if dom_is_other_attacker {
                                        crate::engine::bot_logic::dom_other_attacker_score_delta(6, 0, false)
                                    } else {
                                        0.0
                                    }
                            } else {
                                0.0
                            };
                            let landing_delta = if bot_landing_active {
                                crate::engine::bot_logic::r_landing_score_delta(6, 0)
                            } else {
                                0.0
                            };
                            let take_item_delta = if let Some(prev) = b.active_pickup_target {
                                if p.origin != prev {
                                    if let Some(cur_p) = self.pickups.iter().find(|cp| cp.origin == prev && cp.respawn_timer <= 0.0) {
                                        let cur_id = pickup_kind_to_og_item_id(&cur_p.kind);
                                        let cur_eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                            health: b.health as f32,
                                            armor: b.armor,
                                            has_medipack: b.medipacks > 0,
                                            owned_weapons: b.owned_weapons,
                                            ammo: b.ammo,
                                            has_usable_weapon,
                                            item_staleness: 0.0,
                                            enemy_unseen_time: (now_time - b.ai.spawn_time).max(0.0),
                                            hurt_damage: hurt_damage_any.unwrap_or(0) as f32,
                                            sonic_shot_size: rules.sonic_shot_size,
                                        };
                                        let cur_goal = match b
                                            .ideal_profile
                                            .base_get_item_proc
                                            .evaluate_item_goal(cur_id, &cur_eval_input)
                                        {
                                            Some(Some(v)) => v,
                                            Some(None) => 0.0,
                                            None => evaluate_bot_item_goal_score(b, cur_id),
                                        };
                                        let cur_d = ((prev[0] - b.feet[0]).powi(2)
                                            + (prev[1] - b.feet[1]).powi(2)
                                            + (prev[2] - b.feet[2]).powi(2))
                                            .sqrt();
                                        let cur_is_health = cur_id <= 4;
                                        let has_valid_nav = !b.active_nav_path.is_empty()
                                            && b.nav_path_cursor < b.active_nav_path.len();
                                        let direct_path = b.active_nav_path.len() <= 1 && has_valid_nav;
                                        let rem_hops = b
                                            .active_nav_path
                                            .len()
                                            .saturating_sub(b.nav_path_cursor) as i32;
                                        crate::engine::bot_logic::take_item_score_delta_for_persona(
                                            b.ideal_profile.take_item_proc,
                                            cur_d,
                                            cur_goal,
                                            cur_is_health,
                                            b.health as f32,
                                            d,
                                            cand_needed,
                                            raw,
                                            fp,
                                            p.respawn_timer.max(0.0),
                                            has_valid_nav,
                                            direct_path,
                                            rem_hops,
                                        )
                                    } else {
                                        0.0
                                    }
                                } else {
                                    0.0
                                }
                            } else {
                                0.0
                            };
                            let respawn_delta = if cand_needed {
                                crate::engine::bot_logic::base_get_item_respawn_penalty(
                                    p.respawn_timer,
                                )
                            } else {
                                0.0
                            };
                            let weighted = base_score
                                + score_init
                                + respawn_delta
                                + ctf_delta
                                + base_org_delta
                                + evas_delta
                                + dom_def_delta
                                + landing_delta
                                + take_item_delta;
                            Some((weighted, item_id, raw, fp, ctf_delta, p.origin))
                        })
                        .collect();
                    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
                    if trace_on && !scored.is_empty() {
                        use std::fmt::Write;
                        trace_top_items.clear();
                        trace_top_items.push('[');
                        for (i, (tot, id, raw, fp, ctf_d, orig)) in scored.iter().take(3).enumerate() {
                            if i > 0 { trace_top_items.push(','); }
                            let _ = write!(
                                trace_top_items,
                                "id={id}:tot={tot:.0}(r={raw:.0},fp={fp:.1},c={ctf_d:.0}@({:.0},{:.0},{:.0}))",
                                orig[0], orig[1], orig[2]
                            );
                        }
                        trace_top_items.push(']');
                    }
                    let chosen = scored.first().filter(|x| x.0 > min_score).map(|x| x.5);
                    if chosen.is_some() {
                        chosen_pickup_target = chosen;
                    }
                    chosen
                };
                // Exact OG Domination arbitration (`AICallback_DOM_FREE_WALKER_Think` `0x100995b0`
                // + `AICallback_DOM_R_CHECK_POINT` `0x1009be30`):
                // - While `DOM_OB_Check_Point` is active (`dom_active_point` is still unowned by our
                //   team), `DOM_R_CHECK_POINT` applies `-36000.0` to all category-6 actions including
                //   `S_TakeItem`, locking the bot onto capturing that point until done or `NO_TRACE`.
                // - When `DOM_OB_Check_Point` is NOT active (at spawn, after capture, or after
                //   `NO_TRACE`), `OB_FindItem` (`S_TakeItem`) competes head-to-head against
                //   `DOM_S_Check_Point` (e.g. `tmm_dom` Baster grabbing `weapon_rocketlauncher`
                //   `plus=5011.6` over `DOM_S_Check_Point` `plus=1800..2886`).
                let mut dom_think_fired = false;
                if ctf.is_none() && team_game && !self.dom_points.is_empty() {
                    let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                    if let Some(active_idx) = bot.dom_active_point {
                        if !self.dom_points.get(active_idx).is_some_and(|p| p.owner_team != bot_team) {
                            bot.dom_active_point = None;
                            bot.dom_last_failed_point = None;
                        }
                    }
                    if !bot.ai.dom_think_initialized {
                        bot.ai.dom_think_initialized = true;
                        bot.ai.dom_think_timer = 0.05;
                    } else {
                        bot.ai.dom_think_timer -= dt;
                        if bot.ai.dom_think_timer <= 0.0 {
                            dom_think_fired = true;
                            bot.ai.dom_think_timer = if dom_is_attack_enemy_points { 1.0 } else { 1.5 };
                        }
                    }
                }
                let opportunistic_pickup = if ctf.is_none() && self.dom_points.is_empty() {
                    find_best_item(bot, f32::INFINITY, 0.0, None)
                } else if ctf.is_none() && team_game && !self.dom_points.is_empty() && bot.dom_active_point.is_none() {
                    let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                    let own_owned = self.dom_points.iter().filter(|p| p.owner_team == bot_team).count();
                    let unowned_count = self.dom_points.len().saturating_sub(own_owned);
                    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
                    };
                    let skip_failed = if unowned_count > 1 {
                        bot.dom_last_failed_point
                            .filter(|&(_, fpos)| dist_sq(bot.feet, fpos) <= 96.0 * 96.0)
                            .map(|(fi, _)| fi)
                    } else {
                        None
                    };
                    let best_dom_score = self
                        .dom_points
                        .iter()
                        .enumerate()
                        .filter(|(pt_idx, pt)| pt.owner_team != bot_team && skip_failed != Some(*pt_idx))
                        .map(|(pt_idx, pt)| {
                            let d3 = dist_sq(pt.origin, bot.feet).sqrt();
                            let hops = if !self.bot_patrol_graph.is_empty() {
                                nearest_rp(pt.origin).and_then(|rp| bot.visible_wp_cache.hops.get(&rp).copied())
                            } else {
                                None
                            };
                            let is_recent = bot.dom_recent_points.contains(&Some(pt_idx));
                            let is_last_failed = bot.dom_last_failed_point.is_some_and(|(fi, _)| fi == pt_idx);
                            let hurt_dmg = self.check_hurt(pt.origin).map_or(0, |(dmg, _)| dmg);
                            if dom_is_attack_enemy_points {
                                let crowded_count = snapshot.iter().enumerate().filter(|(other_i, (other_feet, other_alive, other_team))| {
                                    *other_i != index
                                        && *other_alive
                                        && other_team.as_deref() == own_team
                                        && dist_sq(pt.origin, *other_feet) < dist_sq(pt.origin, bot.feet)
                                }).count();
                                crate::engine::bot_logic::dom_attack_enemy_points_score(
                                    hops,
                                    d3,
                                    pt.owner_team == 0,
                                    crowded_count,
                                    is_recent,
                                    is_last_failed,
                                    own_owned < unowned_count,
                                    hurt_dmg,
                                )
                            } else {
                                crate::engine::bot_logic::dom_free_walker_point_score(
                                    own_owned,
                                    unowned_count,
                                    pt.owner_team == 0,
                                    d3,
                                    hops,
                                    is_recent,
                                    hurt_dmg,
                                )
                            }
                        })
                        .fold(0.0f32, f32::max);
                    // Exact OG DOM think cadences: `DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150:274`)
                    // runs every `1.0s`, `DOM_FREE_WALKER_Think` (`0x100995b0:220`) runs every `1.5s`,
                    // and `DOM_OB_Main_Think` schedules the first think at `now + 0.05s`. While
                    // `OB_TakeItem` is active, a positive `DOM_S_Check_Point` preempts `OB_TakeItem`
                    // (`TAKEITEM_END_NOT_MAIN`). Skip when `DOM_OB_OWNER_DEFENDER` is active.
                    let dom_preempts_take_item = bot.active_pickup_target.is_some()
                        && dom_think_fired
                        && bot.find_item_think_timer > 0.0
                        && best_dom_score > 0.0
                        && dom_escort_owner.is_none();
                    if dom_preempts_take_item {
                        None
                    } else {
                        find_best_item(bot, f32::INFINITY, best_dom_score, None)
                    }
                } else {
                    None
                };
                // `AICallback_CTF_BaseDefender_Check` (`0x10094ef0`) / `Think` (`0x10095130`) /
                // `R_BaseDefender` (`0x10096c60`):
                // - `returning = true` (`pMain_objective == CTF_OB_BaseDefender`): navigate back to
                //   own flag stand via the waypoint graph; release at 3D dist < 250u (or stuck > 1.5s).
                // - `returning = false` (released to `OB_FindItem`): every 2.0s check if 3D dist > 450u
                //   and re-engage `BaseDefender`.
                trace_branch = if opportunistic_pickup.is_some() { "opportunistic_pickup" } else { "none" };
                let target_point = opportunistic_pickup.or_else(|| ctf.and_then(|ctf| {
                let team = match own_team { Some(b"1") => crate::engine::ctf::Team::Blue, Some(b"2") => crate::engine::ctf::Team::Red, _ => return None };
                let actor = crate::engine::ctf::Actor { id: index + 1, team, position: bot.feet, alive: true, deaths: bot.deaths };
                let role = ctf.assign_role(&ctf_actors, actor);
                let goal = ctf.goal_for_team(&ctf_actors, actor);
                if trace_on {
                    trace_role = match role {
                        crate::engine::ctf::CtfRole::Carrier => "CTF_OB_Carrier",
                        crate::engine::ctf::CtfRole::BaseDefender => "CTF_OB_BaseDefender",
                        crate::engine::ctf::CtfRole::CarrierDefender => "CTF_OB_CarrierDefender",
                        crate::engine::ctf::CtfRole::FlagReturn => "CTF_OB_FlagReturn",
                    };
                }
                if role == crate::engine::ctf::CtfRole::BaseDefender {
                    if !bot.ai.ctf_base_defender_active {
                        bot.ai.ctf_base_defender_active = true;
                        bot.ctf_defend_returning = true;
                    }
                    let dx = goal[0] - bot.feet[0];
                    let dy = goal[1] - bot.feet[1];
                    let dz = goal[2] - bot.feet[2];
                    let dist3 = (dx * dx + dy * dy + dz * dz).sqrt();
                    let own_carried = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Carried { .. });
                    let own_home = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Home);
                    let enemy_idx = if team == crate::engine::ctf::Team::Blue { 1 } else { 0 };
                    let i_carry = matches!(ctf.flags[enemy_idx], crate::engine::ctf::FlagState::Carried { actor: id, .. } if id == index + 1);
                    let own_stand = ctf.bases[team.index()];
                    let chasing_flag_within_800 = bot.active_pickup_target.is_some_and(|t| {
                        let is_flag = if ctf.assault {
                            match ctf.flags[1] {
                                crate::engine::ctf::FlagState::Dropped { position: fpos, .. } => {
                                    (t[0] - fpos[0]).hypot(t[1] - fpos[1]) < 32.0
                                        && (t[2] - fpos[2]).abs() < 64.0
                                }
                                _ => false,
                            }
                        } else {
                            bot.stuck_time <= 0.5
                                && [crate::engine::ctf::Team::Blue, crate::engine::ctf::Team::Red]
                                    .into_iter()
                                    .filter(|&ft| !matches!(ctf.flags[ft.index()], crate::engine::ctf::FlagState::Carried { .. }))
                                    .any(|ft| {
                                        let fpos = ctf.position(ft);
                                        (t[0] - fpos[0]).hypot(t[1] - fpos[1]) < 32.0
                                            && (t[2] - fpos[2]).abs() < 64.0
                                    })
                        };
                        if !is_flag {
                            return false;
                        }
                        let fx = t[0] - bot.feet[0];
                        let fy = t[1] - bot.feet[1];
                        let fz = t[2] - bot.feet[2];
                        fx.abs() <= 800.0 && fy.abs() <= 800.0 && fz.abs() <= 800.0
                            && (fx * fx + fy * fy + fz * fz) <= 640_000.0
                    });
                    if bot.ctf_defend_returning {
                        // Exact OG `AICallback_CTF_BaseDefender_Check` (`0x10094ef0`):
                        // only release back to parent (`OB_FindItem`) when `nNav_stuck_flag != 0`
                        // (path completed / arrived or stuck) AND `dist3 < 250.0`.
                        let nav_done_or_arrived = dist3 < 96.0
                            || bot.stuck_time >= 0.5
                            || (!bot.active_nav_path.is_empty()
                                && bot.nav_path_target.is_some_and(|t| {
                                    (t[0] - goal[0]).hypot(t[1] - goal[1]) < 32.0
                                })
                                && bot.nav_path_cursor >= bot.active_nav_path.len());
                        if dist3 < 250.0 && nav_done_or_arrived && bot.active_pickup_target.is_none() {
                            bot.ctf_defend_returning = false;
                            bot.ctf_defend_timer = 2.0;
                            // Exact OG `CTF_BaseDefender_Check` (`0x10094ef0`) -> `SetIdealMainObjective(CTF_OB_Main)`
                            // (`0x100d1b20`) + `GoKuda_Nito_Autorun` (`0x100bef70`, event `0x1b/0x03`) ->
                            // `AICallback_FindItem_event_entry` (`0x100b86b0`): wake `OB_FindItem` within `<= 0.2s`
                            // instead of sitting idle until the `4.0s` cadence expires.
                            bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                        } else {
                            // Exact OG `AICallback_CTF_R_BaseDefender` (`0x10096c60`) +
                            // `AICallback_FindItem_CheckChild` (`0x100b85c0`): evaluate
                            // `OB_FindItem` with the `-1200.0` main-objective penalty before
                            // canceling an active `OB_TakeItem`, so high-value pickups do not
                            // trigger a 0.2s blind 180-degree turnaround toward base every 2.0s.
                            if let Some(p) = find_best_item(
                                bot,
                                f32::INFINITY,
                                0.0,
                                Some((crate::engine::bot_logic::CtfItemRole::BaseDefender, own_carried, own_home, i_carry, own_stand, true, true)),
                            ) {
                                bot.ctf_defend_timer = 2.0;
                                trace_branch = "OB_FindItem";
                                return Some(p);
                            }
                            if bot.active_pickup_target.take().is_some() {
                                bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                            }
                            trace_branch = "CTF_BaseDefender_Return";
                            return Some(goal);
                        }
                    } else {
                        bot.ctf_defend_timer -= dt;
                        if bot.ctf_defend_timer <= 0.0 {
                            bot.ctf_defend_timer = if ctf.assault { 4.0 } else { 2.0 };
                            let should_ret = if ctf.assault {
                                crate::engine::bot_logic::ass_base_defender_should_return(
                                    dist3,
                                    bot.stuck_time > 0.5,
                                    chasing_flag_within_800,
                                )
                            } else {
                                dist3 > 450.0 && !chasing_flag_within_800
                            };
                            if should_ret {
                                bot.ctf_defend_returning = true;
                                if bot.active_pickup_target.is_some() {
                                    // Force immediate re-score under `base_def_is_main = true`
                                    // (`-1200.0`) below instead of blindly dropping the target
                                    // for 0.2s.
                                    bot.find_item_think_timer = 0.0;
                                }
                            }
                        }
                    }
                    // Apply exact OG `AICallback_CTF_R_BaseDefender` (`0x10096c60`) stand-distance
                    // scoring (`+400` inside `400u`, `-(min(d, 1200) - 400) * 12` beyond, plus
                    // `-1200.0` when `CTF_OB_BaseDefender` is active main objective).
                    let is_main = bot.ctf_defend_returning;
                    if let Some(p) = find_best_item(
                        bot,
                        f32::INFINITY,
                        0.0,
                        Some((crate::engine::bot_logic::CtfItemRole::BaseDefender, own_carried, own_home, i_carry, own_stand, true, is_main)),
                    ) {
                        trace_branch = "OB_FindItem";
                        return Some(p);
                    }
                    // Exact OG `AICallback_CTF_R_BaseDefender` (`0x10096c60:74-91`) +
                    // `AICallback_CTF_BaseDefender_Think` (`0x10095130`): when no item is wanted
                    // and the defender is already past its return leash, return to base instead of
                    // falling through to `OB_Walk` and wandering across the map.
                    let should_ret_when_idle = if ctf.assault {
                        crate::engine::bot_logic::ass_base_defender_should_return(
                            dist3,
                            bot.stuck_time > 0.5,
                            chasing_flag_within_800,
                        )
                    } else {
                        dist3 > 450.0 && !chasing_flag_within_800
                    };
                    if is_main || should_ret_when_idle {
                        bot.ctf_defend_returning = true;
                        if bot.active_pickup_target.take().is_some() {
                            bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                        }
                        trace_branch = "CTF_BaseDefender_Return";
                        return Some(goal);
                    }
                    // FindItem also submits S_Walk (0x100b8427), even when
                    // every item scores poorly. Let the normal walk fallback
                    // run instead of clearing its target every frame.
                    return None;
                }
                bot.ai.ctf_base_defender_active = false;
                bot.ctf_defend_returning = false;
                if role == crate::engine::ctf::CtfRole::Carrier {
                    if bot.stuck_time > 0.5 {
                        bot.ai.carrier_stuck_count = (bot.ai.carrier_stuck_count + 1).min(20);
                    } else if bot.stuck_time <= 0.0 {
                        bot.ai.carrier_stuck_count = 0;
                    }
                    let own_carried = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Carried { .. });
                    let own_home = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Home);
                    let enemy_idx = if team == crate::engine::ctf::Team::Blue { 1 } else { 0 };
                    let i_carry = matches!(ctf.flags[enemy_idx], crate::engine::ctf::FlagState::Carried { actor: id, .. } if id == index + 1);
                    let own_stand = ctf.bases[team.index()];
                    if i_carry && own_carried {
                        let radius = 400.0
                            + if unarmed { 100.0 } else { 0.0 }
                            + if bot.health < 55 { 2.0 * (100 - bot.health) as f32 } else { 0.0 };
                        let dist3_to_stand = (bot.feet[0] - own_stand[0])
                            .hypot(bot.feet[1] - own_stand[1])
                            .hypot(bot.feet[2] - own_stand[2]);
                        if dist3_to_stand <= radius
                            && let Some(p) = find_best_item(
                                bot,
                                f32::INFINITY,
                                0.0,
                                Some((crate::engine::bot_logic::CtfItemRole::Carrier, own_carried, own_home, i_carry, own_stand, false, false)),
                            )
                        {
                            trace_branch = "CTF_Carrier_Pickup";
                            return Some(p);
                        }
                    // When `!i_carry`, `AICallback_CTF_Carrier_Check` (`0x10094650`) emits
                    // `S_TakeItem(enemy_flag)` (`+1700.0`, `ExRu=3`) on every AI tick unless
                    // `OB_Landing` is active or `pMain_objective` is already
                    // `OB_TakeItem(enemy_flag)`. Even though `AICallback_CTF_R_Carrier` (`0x100967d0`)
                    // adds `+4000.0` for weapons while unarmed, `AICallback_FindItem_Think`
                    // (`0x100b7c90`) only runs once per `4.0s` cooldown and is immediately
                    // overridden on the next AI tick (0.1s later) by `CTF_OB_Carrier` heading
                    // straight for the enemy flag.
                    }
                }
                if role == crate::engine::ctf::CtfRole::CarrierDefender
                    || role == crate::engine::ctf::CtfRole::FlagReturn
                {
                    // Exact OG `AICallback_CTF_CarrierDefender_Think/GetTargetsFild` (`0x100954e0` /
                    // `0x10095670`) and `AICallback_CTF_FlagReturn_Think/GetTargetsFild` (`0x10095950` /
                    // `0x10095c40`): refresh every 1.0s and target the carrier's refpoint origin
                    // (`move_to = 2 RPOINT`), never chasing exact millimeter coordinates every frame.
                    bot.ctf_defend_returning = false;
                    bot.ctf_defend_timer -= dt;
                    if bot.ctf_carrier_defend_target.is_none() || bot.ctf_defend_timer <= 0.0 {
                        bot.ctf_defend_timer = 1.0;
                        let snapped = self.bot_patrol_graph.iter()
                            .min_by(|a, b| {
                                let da = (a.origin[0] - goal[0]).powi(2)
                                    + (a.origin[1] - goal[1]).powi(2)
                                    + (a.origin[2] - goal[2]).powi(2);
                                let db = (b.origin[0] - goal[0]).powi(2)
                                    + (b.origin[1] - goal[1]).powi(2)
                                    + (b.origin[2] - goal[2]).powi(2);
                                da.total_cmp(&db)
                            })
                            .map_or(goal, |n| n.origin);
                        bot.ctf_carrier_defend_target = Some(snapped);
                    }
                    trace_branch = trace_role;
                    return bot.ctf_carrier_defend_target;
                }
                bot.ctf_carrier_defend_target = None;
                trace_branch = trace_role;
                Some(goal)
            }));
                if bot.active_pickup_target != chosen_pickup_target {
                    bot.ai.take_item_timeout = if chosen_pickup_target.is_some() {
                        now_time + 30.0
                    } else {
                        0.0
                    };
                }
                bot.active_pickup_target = chosen_pickup_target;
                if ran_find_item_think {
                    // Exact OG `AICallback_S_TakeItem` (`0x100c47ee`): write `g_flServer_game_time`
                    // to `C_ItemState` float slot 3 (`last_visited`) when `S_TakeItem` commits to a
                    // target, NOT only on physical pickup. This drops freshness from +600 to 0 so
                    // failing at point A and point B naturally rotates the bot to fresh items
                    // instead of looping A <-> B.
                    if let Some(chosen) = chosen_pickup_target {
                        let st = bot.item_states.entry(item_state_key(chosen)).or_default();
                        st.last_visited = now_time;
                    }
                    // Exact OG `AICallback_FindItem_Think` (`0x100b7c90`): re-evaluate every 4.0s.
                    bot.find_item_think_timer = 4.0;
                } else if take_item_just_completed {
                    // Exact OG `AICallback_FindItem_CheckChild` (`0x100b85c0`): schedule `OB_FindItem`
                    // re-think `0.2s` after `OB_TakeItem` completes instead of same-tick fall-through.
                    bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                }
                bot.ai.spawn_waypoint_initialized = true;
                let mut nav_handled = false;
                if let Some(target_point) = target_point {
                // OG `CTF_Carrier_Check` (`0x10094650`), `CTF_BaseDefender_Check` (`0x10094ef0`),
                // `CTF_CarrierDefender_Check` (`0x10095410`), and `CTF_FlagReturn_Check` (`0x10095880`)
                // delegate movement to the Ideal World waypoint graph (`SearchWaypointPathRecursive`
                // `0x100d1f10`) rather than walking in a straight line into walls.
                // Compute & cache the full waypoint path once per target change, matching OG
                // `ReconstructWaypointPathDescriptors` (`0x10108610`: `pPathResult+0x28`, cursor `+0x528`).
                // `SHINE_AI_PATHING=og|dijkstra` selects `OgRecursive` (default) or `ReverseDijkstra`.
                let goal = if !self.bot_patrol_graph.is_empty() {
                    let target_changed = bot.nav_path_target.is_none_or(|t| {
                        (t[0] - target_point[0]).powi(2)
                            + (t[1] - target_point[1]).powi(2)
                            + (t[2] - target_point[2]).powi(2)
                            > 24.0 * 24.0
                    });
                    let mut preserved_walk_path = false;
                    if target_changed || bot.nav_path_cursor >= bot.active_nav_path.len() {
                        let mut fr = self.fast_rand_idx;
                        let (path, jump_pt) = self.compute_bot_nav_path(
                            index,
                            bot.feet,
                            bot.health,
                            bot.patrol_turn,
                            &bot.visible_wp_cache.hops,
                            target_point,
                            &mut fr,
                        );
                        self.fast_rand_idx = fr;
                        if path.is_empty()
                            && bot.active_pickup_target.is_none()
                            && bot.patrol_target.is_some()
                            && !bot.active_nav_path.is_empty()
                        {
                            // Do not clobber an active OB_Walk path when the higher-level
                            // CTF/DOM target returns NO_TRACE (fixes 30 Hz path thrashing on PONR).
                            preserved_walk_path = true;
                        } else {
                            bot.active_nav_path = path;
                            bot.nav_path_cursor = 0;
                            bot.nav_path_target = Some(target_point);
                            bot.ai.nav_jump_point = jump_pt;
                            crate::engine::bot_logic::slim_polish_trigger_hurt_detour(
                                &self.bot_patrol_graph,
                                &mut bot.active_nav_path,
                                bot.nav_path_cursor,
                            );
                            if bot.ai.nav_jump_point.is_none() {
                                let p_skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                                    .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                                let p_qual = bot.ideal_profile.polish_quality_for_skill(p_skill);
                                let p_proc = bot.ideal_profile.polish_check_proc;
                                crate::engine::bot_logic::polish_nav_path_nodes(
                                    p_proc,
                                    p_qual,
                                    &self.bot_patrol_graph,
                                    &mut bot.active_nav_path,
                                    bot.nav_path_cursor,
                                    |a, b| {
                                        self.trace_world_box(
                                            a,
                                            b,
                                            [-16.0, -16.0, -24.0],
                                            [16.0, 16.0, 32.0],
                                        )
                                        .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                                    },
                                );
                            }
                        }
                    }
                    // OG `AdvanceBotWaypointIndex` (`0x100de9f0`): first jump forward to the
                    // highest-index same-floor node within 256u with clear LOS so meandering
                    // `SearchWaypointPathRecursive` (`0x100d1f10`) loops are cut straight across,
                    // without skipping past elevator floor-height transitions (`|dz| >= 64u`).
                    if !preserved_walk_path
                        && bot.nav_path_cursor + 1 < bot.active_nav_path.len()
                        && bot.on_ground
                        && !self.player_on_ladder(bot.feet)
                    {
                        let sweep_start = [bot.feet[0], bot.feet[1], bot.feet[2] + 18.0];
                        let is_jump_pt = |p: [f32; 3]| {
                            bot.ai.nav_jump_point.is_some_and(|jp| {
                                (p[0] - jp[0]).hypot(p[1] - jp[1]) < 8.0
                                    && (p[2] - jp[2]).abs() < 8.0
                            })
                        };
                        let same_floor = |p: [f32; 3]| (p[2] - bot.feet[2]).abs() < 64.0;
                        let mut safe_limit = bot.nav_path_cursor;
                        while safe_limit + 1 < bot.active_nav_path.len() {
                            let wp = bot.active_nav_path[safe_limit];
                            let next_wp = bot.active_nav_path[safe_limit + 1];
                            if is_jump_pt(wp)
                                || is_jump_pt(next_wp)
                                || self.player_on_ladder(wp)
                                || self.player_on_ladder(next_wp)
                            {
                                break;
                            }
                            if same_floor(wp) && same_floor(next_wp) {
                                safe_limit += 1;
                            } else {
                                break;
                            }
                        }
                        for j in (bot.nav_path_cursor + 1..=safe_limit).rev() {
                            let wp = bot.active_nav_path[j];
                            let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
                            if d_xy <= 256.0 && same_floor(wp) {
                                let sweep_end = [wp[0], wp[1], wp[2] - 12.0];
                                if d_xy <= 1.0
                                    || self
                                        .trace_world_box(
                                            sweep_start,
                                            sweep_end,
                                            [-16.0, -16.0, 0.0],
                                            [16.0, 16.0, 46.0],
                                        )
                                        .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                                {
                                    bot.nav_path_cursor = j;
                                    break;
                                }
                            }
                        }
                    }
                    if !preserved_walk_path {
                        self.advance_nav_path_cursor(bot);
                    }
                    let wp = if preserved_walk_path {
                        None
                    } else {
                        bot.active_nav_path
                            .get(bot.nav_path_cursor)
                            .copied()
                            .map(|wp| self.live_waypoint_position(wp))
                    };
                    // Exact OG `UpdateBotIdealNavigationAndCombat` (`0x100cb570`): when
                    // `SearchWaypointPathRecursive` (`0x100d1f10`) returns no path, OG sets
                    // `*(short*)(this + 0xe96) = 0xffff` (nav-stuck) and returns 0 instead of
                    // falling back to cluster centroids or walking blindly across walls/lava.
                    match wp {
                        Some(p) => Some(p),
                        None if preserved_walk_path => None,
                        None => {
                            let d_xy = (target_point[0] - bot.feet[0]).hypot(target_point[1] - bot.feet[1]);
                            let d_z = (target_point[2] - bot.feet[2]).abs();
                            if d_xy <= 288.0 && d_z <= 96.0 {
                                Some(target_point)
                            } else {
                                if let Some(prev_pickup) = bot.active_pickup_target.take() {
                                    let st = bot.item_states.entry(item_state_key(prev_pickup)).or_default();
                                    st.fail_count = st.fail_count.saturating_add(1);
                                    st.record_bad_position(bot.feet);
                                    // Exact OG `AICallback_FindItem_GetTargetsFild` (`0x100b8560`):
                                    // immediately re-evaluate `OB_FindItem` after `TAKEITEM_END_BOT_IN_BAD_POI`
                                    // so the bot picks the next reachable item (e.g. `enter` DM `LR300`
                                    // frames 00002..00004: mega -> GL -> MG).
                                    bot.find_item_think_timer = 0.0;
                                }
                                bot.nav_path_target = None;
                                None
                            }
                        }
                    }
                } else {
                    Some(target_point)
                };
                if let Some(goal) = goal {
                nav_handled = true;
                // Exact OG `AICallback_Walk_Check` (`0x100bb420`): `OB_Walk` terminates with
                // `NOT_MAIN` whenever another objective takes over `pMain_objective`.
                bot.patrol_target = None;
                if bot.stuck_time == 0.0
                    && let Some(active_pickup) = bot.active_pickup_target
                    && let Some(st) = bot.item_states.get_mut(&item_state_key(active_pickup))
                {
                    st.fail_count = 0;
                }
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 20.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    let max_turn = if selected.is_some() {
                        (32.0 * (dt * 30.0).max(0.5)).min(180.0)
                    } else {
                        (crate::engine::bot_logic::og_nav_turn_rate_deg(skill) * (dt * 10.0)).min(180.0)
                    };
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    let desired = [delta[0] / distance, delta[1] / distance];
                    wish = crate::engine::bot_logic::og_select_8way_move_wish(
                        bot.yaw,
                        desired,
                        bot.velocity,
                        !bot.on_ground,
                        false,
                        self.movement.acceleration,
                    );
                    if bot.stuck_time >= 0.75 {
                        let side = if bot.strafe_side { 1.0 } else { -1.0 };
                        let perp = [-desired[1] * side, desired[0] * side];
                        if self.bot_strafe_clear(bot.feet, perp) {
                            wish = perp;
                        } else if self.bot_strafe_clear(bot.feet, [-perp[0], -perp[1]]) {
                            bot.strafe_side = !bot.strafe_side;
                            wish = [-perp[0], -perp[1]];
                        } else if self.bot_strafe_clear(bot.feet, [-desired[0], -desired[1]]) {
                            wish = [-desired[0], -desired[1]];
                        }
                    }
                    maybe_rocket_jump(bot, index, start, goal, distance, self.last_time.get(), &mut projectiles, &mut shots, &mut shot_yaws);
                } else if bot.stuck_time >= 0.75 {
                    let dir = if bot.strafe_side { [1.0, 0.0] } else { [-1.0, 0.0] };
                    if self.bot_strafe_clear(bot.feet, dir) {
                        wish = dir;
                    } else {
                        bot.strafe_side = !bot.strafe_side;
                        wish = [-dir[0], -dir[1]];
                    }
                }
                trace_target = Some(target_point);
                trace_wp = Some(goal);
                }
            }
            if !nav_handled && team_game && !self.dom_points.is_empty() && let Some((pt_idx, target_point)) = {
                let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                let escort_pos = dom_escort_owner_id.and_then(|id| {
                    if id == 0 {
                        if !player_notarget && player_health > 0.0 {
                            Some(player_feet)
                        } else {
                            None
                        }
                    } else {
                        snapshot.get(id - 1).filter(|(_, alive, _)| *alive).map(|(f, _, _)| *f)
                    }
                });
                if let Some(owner_feet) = escort_pos {
                    let near_point = self
                        .dom_points
                        .iter()
                        .enumerate()
                        .filter(|(_, pt)| pt.owner_team != bot_team)
                        .find(|(_, pt)| {
                            crate::engine::bot_logic::dom_owner_defender_point_in_range(owner_feet, pt.origin)
                        })
                        .map(|(i, pt)| (i, pt.origin));
                    let owner_dist3 = (owner_feet[0] - bot.feet[0])
                        .hypot(owner_feet[1] - bot.feet[1])
                        .hypot(owner_feet[2] - bot.feet[2]);
                    let keep_escort = bot.ctf_carrier_defend_target.is_some() && owner_dist3 > 180.0;
                    if near_point.is_some() {
                        bot.ctf_carrier_defend_target = None;
                        near_point
                    } else if owner_dist3 > 300.0 || keep_escort {
                        bot.ctf_defend_timer -= dt;
                        if bot.ctf_carrier_defend_target.is_none() || bot.ctf_defend_timer <= 0.0 {
                            bot.ctf_defend_timer = 1.0;
                            let snapped = self.bot_patrol_graph.iter()
                                .min_by(|a, b| {
                                    let da = (a.origin[0] - owner_feet[0]).powi(2)
                                        + (a.origin[1] - owner_feet[1]).powi(2)
                                        + (a.origin[2] - owner_feet[2]).powi(2);
                                    let db = (b.origin[0] - owner_feet[0]).powi(2)
                                        + (b.origin[1] - owner_feet[1]).powi(2)
                                        + (b.origin[2] - owner_feet[2]).powi(2);
                                    da.total_cmp(&db)
                                })
                                .map_or(owner_feet, |n| n.origin);
                            bot.ctf_carrier_defend_target = Some(snapped);
                        }
                        bot.ctf_carrier_defend_target.map(|p| (usize::MAX, p))
                    } else {
                        bot.ctf_carrier_defend_target = None;
                        None
                    }
                } else if dom_is_points_defender
                    && let Some(def_pt) = dom_defend_points[0]
                        .or(dom_defend_points[1])
                        .filter(|&i| i < self.dom_points.len())
                {
                    let pt = &self.dom_points[def_pt];
                    let d_xy = (pt.origin[0] - bot.feet[0]).hypot(pt.origin[1] - bot.feet[1]);
                    if pt.owner_team != bot_team || d_xy > 1000.0 {
                        Some((def_pt, pt.origin))
                    } else if let Some(alt) = dom_defend_points[1].filter(|&i| i < self.dom_points.len() && i != def_pt) {
                        let apt = &self.dom_points[alt];
                        if apt.owner_team != bot_team || d_xy < 200.0 {
                            Some((alt, apt.origin))
                        } else {
                            Some((def_pt, pt.origin))
                        }
                    } else {
                        Some((def_pt, pt.origin))
                    }
                } else if let Some(active_idx) = bot.dom_active_point.filter(|&i| {
                    self.dom_points.get(i).is_some_and(|p| p.owner_team != bot_team)
                }) {
                    Some((active_idx, self.dom_points[active_idx].origin))
                } else {
                let own_owned = self.dom_points.iter().filter(|p| p.owner_team == bot_team).count();
                let unowned_count = self.dom_points.len().saturating_sub(own_owned);
                let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
                };
                let skip_failed = if unowned_count > 1 {
                    bot.dom_last_failed_point
                        .filter(|&(_, fpos)| dist_sq(bot.feet, fpos) <= 96.0 * 96.0)
                        .map(|(fi, _)| fi)
                } else {
                    None
                };
                self.dom_points.iter()
                    .enumerate()
                    .filter(|(pt_idx, pt)| pt.owner_team != bot_team && skip_failed != Some(*pt_idx))
                    .max_by(|(ia, a), (ib, b)| {
                        let score = |pt_idx: usize, pt: &DominationPoint| {
                            let my_dist = dist_sq(pt.origin, bot.feet).sqrt();
                            let hops = if !self.bot_patrol_graph.is_empty() {
                                nearest_rp(pt.origin).and_then(|rp| bot.visible_wp_cache.hops.get(&rp).copied())
                            } else {
                                None
                            };
                            let is_recent = bot.dom_recent_points.contains(&Some(pt_idx));
                            let is_last_failed = bot.dom_last_failed_point.is_some_and(|(fi, _)| fi == pt_idx);
                            let hurt_dmg = self.check_hurt(pt.origin).map_or(0, |(dmg, _)| dmg);
                            let crowded_count = snapshot.iter().enumerate().filter(|(other_i, (other_feet, other_alive, other_team))| {
                                *other_i != index
                                    && *other_alive
                                    && other_team.as_deref() == own_team
                                    && dist_sq(pt.origin, *other_feet) < dist_sq(pt.origin, bot.feet)
                            }).count();
                            if dom_is_attack_enemy_points {
                                crate::engine::bot_logic::dom_attack_enemy_points_score(
                                    hops,
                                    my_dist,
                                    pt.owner_team == 0,
                                    crowded_count,
                                    is_recent,
                                    is_last_failed,
                                    own_owned < unowned_count,
                                    hurt_dmg,
                                )
                            } else {
                                crate::engine::bot_logic::dom_free_walker_point_score(
                                    own_owned,
                                    unowned_count,
                                    pt.owner_team == 0,
                                    my_dist,
                                    hops,
                                    is_recent,
                                    hurt_dmg,
                                ) - crowded_count as f32 * 250.0
                            }
                        };
                        score(*ia, a)
                            .total_cmp(&score(*ib, b))
                            .then_with(|| dist_sq(b.origin, bot.feet).total_cmp(&dist_sq(a.origin, bot.feet)))
                    })
                    .map(|(i, pt)| (i, pt.origin))
                }
            } {
                // Record visited control points in the 3-slot ring buffer when reached.
                let pt_dist = (target_point[0] - bot.feet[0]).hypot(target_point[1] - bot.feet[1]);
                if pt_idx != usize::MAX && pt_dist < 96.0 && (target_point[2] - bot.feet[2]).abs() < 80.0
                    && !bot.dom_recent_points.contains(&Some(pt_idx))
                {
                    let slot = bot.dom_recent_cursor % 3;
                    bot.dom_recent_points[slot] = Some(pt_idx);
                    bot.dom_recent_cursor = (slot + 1) % 3;
                }
                // Compute & cache the full waypoint path once per target change, matching OG
                // `ReconstructWaypointPathDescriptors` (`0x10108610`: `pPathResult+0x28`, cursor `+0x528`).
                // `SHINE_AI_PATHING=og|dijkstra` selects `OgRecursive` (default) or `ReverseDijkstra`.
                let goal = if !self.bot_patrol_graph.is_empty() {
                    let target_changed = bot.nav_path_target.is_none_or(|t| {
                        (t[0] - target_point[0]).powi(2)
                            + (t[1] - target_point[1]).powi(2)
                            + (t[2] - target_point[2]).powi(2)
                            > 24.0 * 24.0
                    });
                    if target_changed || bot.nav_path_cursor >= bot.active_nav_path.len() {
                        let mut fr = self.fast_rand_idx;
                        let (path, jump_pt) = self.compute_bot_nav_path(
                            index,
                            bot.feet,
                            bot.health,
                            bot.patrol_turn,
                            &bot.visible_wp_cache.hops,
                            target_point,
                            &mut fr,
                        );
                        self.fast_rand_idx = fr;
                        bot.active_nav_path = path;
                        bot.nav_path_cursor = 0;
                        bot.nav_path_target = Some(target_point);
                        bot.ai.nav_jump_point = jump_pt;
                        crate::engine::bot_logic::slim_polish_trigger_hurt_detour(
                            &self.bot_patrol_graph,
                            &mut bot.active_nav_path,
                            bot.nav_path_cursor,
                        );
                        if bot.ai.nav_jump_point.is_none() {
                            let p_skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                                .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                            let p_qual = bot.ideal_profile.polish_quality_for_skill(p_skill);
                            let p_proc = bot.ideal_profile.polish_check_proc;
                            crate::engine::bot_logic::polish_nav_path_nodes(
                                p_proc,
                                p_qual,
                                &self.bot_patrol_graph,
                                &mut bot.active_nav_path,
                                bot.nav_path_cursor,
                                |a, b| {
                                    self.trace_world_box(
                                        a,
                                        b,
                                        [-16.0, -16.0, -24.0],
                                        [16.0, 16.0, 32.0],
                                    )
                                    .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                                },
                            );
                        }
                    }
                    // OG `AdvanceBotWaypointIndex` (`0x100de9f0`): first jump forward to the
                    // highest-index same-floor node within 256u with clear LOS so meandering
                    // `SearchWaypointPathRecursive` (`0x100d1f10`) loops are cut straight across,
                    // without skipping past elevator floor-height transitions (`|dz| >= 64u`).
                    if bot.nav_path_cursor + 1 < bot.active_nav_path.len()
                        && bot.on_ground
                        && !self.player_on_ladder(bot.feet)
                    {
                        let sweep_start = [bot.feet[0], bot.feet[1], bot.feet[2] + 18.0];
                        let is_jump_pt = |p: [f32; 3]| {
                            bot.ai.nav_jump_point.is_some_and(|jp| {
                                (p[0] - jp[0]).hypot(p[1] - jp[1]) < 8.0
                                    && (p[2] - jp[2]).abs() < 8.0
                            })
                        };
                        let same_floor = |p: [f32; 3]| (p[2] - bot.feet[2]).abs() < 64.0;
                        let mut safe_limit = bot.nav_path_cursor;
                        while safe_limit + 1 < bot.active_nav_path.len() {
                            let wp = bot.active_nav_path[safe_limit];
                            let next_wp = bot.active_nav_path[safe_limit + 1];
                            if is_jump_pt(wp)
                                || is_jump_pt(next_wp)
                                || self.player_on_ladder(wp)
                                || self.player_on_ladder(next_wp)
                            {
                                break;
                            }
                            if same_floor(wp) && same_floor(next_wp) {
                                safe_limit += 1;
                            } else {
                                break;
                            }
                        }
                        for j in (bot.nav_path_cursor + 1..=safe_limit).rev() {
                            let wp = bot.active_nav_path[j];
                            let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
                            if d_xy <= 256.0 && same_floor(wp) {
                                let sweep_end = [wp[0], wp[1], wp[2] - 12.0];
                                if d_xy <= 1.0
                                    || self
                                        .trace_world_box(
                                            sweep_start,
                                            sweep_end,
                                            [-16.0, -16.0, 0.0],
                                            [16.0, 16.0, 46.0],
                                        )
                                        .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                                {
                                    bot.nav_path_cursor = j;
                                    break;
                                }
                            }
                        }
                    }
                    self.advance_nav_path_cursor(bot);
                    let wp = bot
                        .active_nav_path
                        .get(bot.nav_path_cursor)
                        .copied()
                        .map(|wp| self.live_waypoint_position(wp));
                    match wp {
                        Some(p) => Some(p),
                        None => {
                            // Match OG `DOM_OB_Check_Point` `result = 1 (NO_TRACE)` (verified on
                            // `tmm_dom` `LR300*.log` frame `00006.0`): when no path exists to a
                            // distant/different-floor DOM point, mark it recent and abort instead
                            // of walking blindly into a wall or pit.
                            let d_xy = (target_point[0] - bot.feet[0]).hypot(target_point[1] - bot.feet[1]);
                            let d_z = (target_point[2] - bot.feet[2]).abs();
                            if d_xy > 288.0 || d_z > 96.0 {
                                if pt_idx != usize::MAX {
                                    bot.dom_last_failed_point = Some((pt_idx, bot.feet));
                                    if !bot.dom_recent_points.contains(&Some(pt_idx)) {
                                        let slot = bot.dom_recent_cursor % 3;
                                        bot.dom_recent_points[slot] = Some(pt_idx);
                                        bot.dom_recent_cursor = (slot + 1) % 3;
                                    }
                                }
                                bot.dom_active_point = None;
                                bot.nav_path_target = None;
                                None
                            } else {
                                Some(target_point)
                            }
                        }
                    }
                } else {
                    Some(target_point)
                };
                if let Some(goal) = goal {
                nav_handled = true;
                // Exact OG `AICallback_Walk_Check` (`0x100bb420`): `OB_Walk` terminates with
                // `NOT_MAIN` whenever `DOM_OB_Check_Point` takes over `pMain_objective`.
                bot.patrol_target = None;
                if bot.stuck_time == 0.0
                    && let Some(active_pickup) = bot.active_pickup_target
                    && let Some(st) = bot.item_states.get_mut(&item_state_key(active_pickup))
                {
                    st.fail_count = 0;
                }
                if pt_idx != usize::MAX {
                    bot.dom_active_point = Some(pt_idx);
                }
                trace_role = if dom_escort_owner.is_some() {
                    "DOM_OB_OWNER_DEFENDER"
                } else {
                    "DOM_OB_Check_Point"
                };
                trace_branch = trace_role;
                trace_target = Some(target_point);
                trace_wp = Some(goal);
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 20.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    let max_turn = if selected.is_some() {
                        (32.0 * (dt * 30.0).max(0.5)).min(180.0)
                    } else {
                        (crate::engine::bot_logic::og_nav_turn_rate_deg(skill) * (dt * 10.0)).min(180.0)
                    };
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    let desired = [delta[0] / distance, delta[1] / distance];
                    wish = crate::engine::bot_logic::og_select_8way_move_wish(
                        bot.yaw,
                        desired,
                        bot.velocity,
                        !bot.on_ground,
                        false,
                        self.movement.acceleration,
                    );
                    if bot.stuck_time >= 0.75 {
                        let side = if bot.strafe_side { 1.0 } else { -1.0 };
                        let perp = [-desired[1] * side, desired[0] * side];
                        if self.bot_strafe_clear(bot.feet, perp) {
                            wish = perp;
                        } else if self.bot_strafe_clear(bot.feet, [-perp[0], -perp[1]]) {
                            bot.strafe_side = !bot.strafe_side;
                            wish = [-perp[0], -perp[1]];
                        } else if self.bot_strafe_clear(bot.feet, [-desired[0], -desired[1]]) {
                            wish = [-desired[0], -desired[1]];
                        }
                    }
                    maybe_rocket_jump(bot, index, start, goal, distance, self.last_time.get(), &mut projectiles, &mut shots, &mut shot_yaws);
                } else if bot.stuck_time >= 0.75 {
                    let dir = if bot.strafe_side { [1.0, 0.0] } else { [-1.0, 0.0] };
                    if self.bot_strafe_clear(bot.feet, dir) {
                        wish = dir;
                    } else {
                        bot.strafe_side = !bot.strafe_side;
                        wish = [-dir[0], -dir[1]];
                    }
                }
                }
            }
            if !nav_handled && !self.bot_patrol_graph.is_empty() {
                nav_handled = true;
                // Exact OG `AICallback_Walk_GetTargetsFild` (`0x100bb610`) +
                // `AICallback_S_Walk` (`0x100c5be0`, 15.0s timeout).
                trace_branch = "OB_Walk";
                bot.walk_timeout = (bot.walk_timeout - dt).max(0.0);
                let graph = &self.bot_patrol_graph;
                let clusters = &self.bot_refpoint_clusters;
                let cluster_of = |idx: usize| {
                    graph
                        .get(idx)
                        .and_then(|pt| pt.cluster_idx)
                        .or_else(|| clusters.iter().position(|c| c.points.contains(&idx)))
                };
                let need_new_target = match bot.patrol_target {
                    None => true,
                    Some(t) if t >= graph.len() || bot.walk_timeout <= 0.0 => true,
                    Some(t) => {
                        // Exact OG `AICallback_Walk_Check` (`0x100bb420:50`): AT_TARGET_POI when
                        // `nNav_stuck_flag == 0` AND 3D distance from `(bot.x, bot.y, bot.z + 30.0) <= 80.0u`.
                        let o = graph[t].origin;
                        let dx = o[0] - bot.feet[0];
                        let dy = o[1] - bot.feet[1];
                        let dz = o[2] - (bot.feet[2] + 30.0);
                        bot.stuck_time == 0.0
                            && dx.abs() <= 80.0
                            && dy.abs() <= 80.0
                            && dz.abs() <= 80.0
                            && dx * dx + dy * dy + dz * dz <= 6400.0
                    }
                };
                let mut walk_active = true;
                if need_new_target {
                    // Exact OG `AICallback_Walk_Check` (`0x100bb420`): clear completed/expired
                    // `OB_Walk` state before deciding whether a new `S_Walk` can start.
                    bot.patrol_target = None;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.ai.nav_jump_point = None;
                    // Exact OG `S_Walk` emission (`0x100b7c90:117`, `0x1007b350:106`,
                    // `0x10081800:98`): only `OB_FindItem` emits `S_Walk` on its `4.0s` think
                    // cadence. And `AICallback_CTF_R_BaseDefender` (`0x10096c60:74-91`) applies
                    // `-2000.0` to `S_Walk` when `> 200.0u` from own flag stand.
                    let base_def_blocks_walk = bot_ctf_role_info.is_some_and(|(_, role, own_stand)| {
                        role == crate::engine::ctf::CtfRole::BaseDefender && {
                            let d_stand = (bot.feet[0] - own_stand[0])
                                .hypot(bot.feet[1] - own_stand[1])
                                .hypot(bot.feet[2] - own_stand[2]);
                            crate::engine::bot_logic::ctf_base_defender_walk_score_delta(d_stand) < 0.0
                        }
                    });
                    if (!ran_find_item_think && bot.find_item_think_timer > 0.0)
                        || base_def_blocks_walk
                    {
                        walk_active = false;
                        trace_branch = "none";
                        // Exact OG `GoKuda_Nito_Autorun` (`0x100bef70`) on non-movement main objectives
                        // (`CTF_OB_Main`, `DOM_OB_Main`, `ASS_OB_Main`, `OB_FindItem`, `OB_Respawn`): emits
                        // event `0x1b/0x03` (`Internal/NecessaryToGo_Kuda_Nito`), which
                        // `AICallback_FindItem_event_entry` (`0x100b86b0`) handles by clamping `OB_FindItem`'s
                        // next think to `<= 0.2s` (also covering `OB_Walk` `AT_TARGET_POI` via
                        // `AICallback_FindItem_CheckChild` `0x100b85c0` without causing 60 Hz ping-pong).
                        bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                    } else {
                    if !ran_find_item_think {
                        bot.find_item_think_timer = 4.0;
                    }
                    let bot_rp = cached_bot_rp;
                    let cur_cluster = bot_rp.and_then(cluster_of);
                    let history_cap = (clusters.len() / 3).min(8);
                    let mut rng = (bot.patrol_turn as u32)
                        .wrapping_mul(0x9e37_79b9)
                        ^ (index as u32).wrapping_mul(0x85eb_ca6b)
                        ^ self.rotator_time.to_bits();
                    let mut isolated_fallback = false;
                    let mut cands: Vec<(usize, u8)> = bot
                        .visible_wp_cache
                        .hops
                        .iter()
                        .map(|(&idx, &h)| (idx, h))
                        .collect();
                    cands.sort_unstable_by_key(|&(idx, h)| (h, idx));
                    // Exact OG `AICallback_Walk_GetTargetsFild` (`0x100bb610`): when the 256-node
                    // visible BFS finds `< 10` nodes (isolated ledge/island like Site667 #297/#301),
                    // pick a random non-adjacent cluster (up to 20 tries) and run a 512-node / 18-hop
                    // BFS from a random refpoint in that cluster.
                    if cands.len() < 10 && !clusters.is_empty() {
                        isolated_fallback = true;
                        let mut picked_cluster = None;
                        let mut last_ci: Option<usize> = None;
                        for _ in 0..20 {
                            let ci = (lcg_unit_f32(&mut rng) * clusters.len() as f32) as usize % clusters.len();
                            if !clusters[ci].points.is_empty() {
                                last_ci = Some(ci);
                            }
                            let excluded = cur_cluster.is_some_and(|cc| {
                                ci == cc || clusters[cc].neighbor_clusters.contains(&ci)
                            });
                            if !excluded
                                && !clusters[ci].neighbor_clusters.is_empty()
                                && !clusters[ci].points.is_empty()
                            {
                                picked_cluster = Some(ci);
                                break;
                            }
                        }
                        if picked_cluster.is_none() {
                            if crate::engine::bot_logic::legacy_og_bugs_enabled() {
                                // Exact OG bug (`AICallback_Walk_GetTargetsFild` `0x100bb610`):
                                // keeps whatever non-null `pCVar13` was tested on the 20th try.
                                picked_cluster = last_ci;
                            } else {
                                let start_ci = last_ci.unwrap_or(0);
                                for off in 0..clusters.len() {
                                    let ci = (start_ci + off) % clusters.len();
                                    let excluded = cur_cluster.is_some_and(|cc| {
                                        ci == cc || clusters[cc].neighbor_clusters.contains(&ci)
                                    });
                                    if !excluded
                                        && !clusters[ci].neighbor_clusters.is_empty()
                                        && !clusters[ci].points.is_empty()
                                    {
                                        picked_cluster = Some(ci);
                                        break;
                                    }
                                }
                                if picked_cluster.is_none() {
                                    picked_cluster = last_ci;
                                }
                            }
                        }
                        if let Some(ci) = picked_cluster {
                            let pts = &clusters[ci].points;
                            let seed_rp = pts[(lcg_unit_f32(&mut rng) * pts.len() as f32) as usize % pts.len()];
                            if seed_rp < graph.len() {
                                let mut visited = std::collections::HashSet::with_capacity(512);
                                let mut q = std::collections::VecDeque::new();
                                visited.insert(seed_rp);
                                q.push_back((seed_rp, 0u8));
                                let mut expanded = Vec::with_capacity(512);
                                expanded.push((seed_rp, 0u8));
                                while let Some((u, d)) = q.pop_front() {
                                    if expanded.len() >= 512 || d >= 18 {
                                        continue;
                                    }
                                    for &nb in &graph[u].neighbors {
                                        if nb < graph.len() && visited.insert(nb) {
                                            expanded.push((nb, d + 1));
                                            q.push_back((nb, d + 1));
                                            if expanded.len() >= 512 {
                                                break;
                                            }
                                        }
                                    }
                                }
                                cands = expanded;
                            }
                        }
                    }
                    let count = cands.len();
                    let mut urge = count as f32 * 0.015_625;
                    if urge > 1.0 {
                        urge = (urge - 1.0) * 0.3 + 1.0;
                    }
                    if urge > 2.0 {
                        urge = (urge - 2.0) * 0.3 + 2.0;
                    }
                    let mut top: [(usize, f32); 4] = [(usize::MAX, -100_000.0); 4];
                    for &(idx, hops) in &cands {
                        if idx >= graph.len() {
                            continue;
                        }
                        let pt = &graph[idx];
                        let mut score = (3.0 - urge) * (f32::from(hops) * 25.0);
                        if pt.has_trigger_hurt {
                            score -= 1_000_000.0;
                        }
                        let cl = cluster_of(idx);
                        if cl.is_some() && cl == cur_cluster {
                            score -= 1_300.0;
                        } else if isolated_fallback {
                            let dx = pt.origin[0] - bot.feet[0];
                            let dy = pt.origin[1] - bot.feet[1];
                            let dz = pt.origin[2] - bot.feet[2];
                            score -= dx.hypot(dy) - dz * dz * 0.1;
                        }
                        if let Some(c) = cl
                            && bot.walk_recent_clusters.contains(&c)
                        {
                            score -= 500.0;
                        }
                        score += (3.0 - urge) * (pt.origin[2] - (bot.feet[2] + 40.0));
                        if bot.water_level > 0 {
                            let dz_w = (pt.origin[2] - (bot.feet[2] + 40.0)).clamp(0.0, 256.0);
                            score += dz_w * 4.0;
                        }
                        score += (pt.neighbors.len() as f32) * 20.0;
                        score += (pt.env_point_count as f32) * 0.5;
                        for pos in 0..4 {
                            if score > top[pos].1 {
                                for shift in (pos + 1..4).rev() {
                                    top[shift] = top[shift - 1];
                                }
                                top[pos] = (idx, score);
                                break;
                            }
                        }
                    }
                    let picked = if top[0].0 != usize::MAX {
                        let best_score = top[0].1;
                        let mut pool = 1usize;
                        for slot in &top[1..] {
                            if slot.0 != usize::MAX && slot.1 > best_score * 0.5 {
                                pool += 1;
                            }
                        }
                        let pick_i = (lcg_unit_f32(&mut rng) * pool as f32) as usize % pool;
                        top[pick_i].0
                    } else if !cands.is_empty() {
                        cands[(lcg_unit_f32(&mut rng) * cands.len() as f32) as usize % cands.len()].0
                    } else {
                        bot_rp.unwrap_or(0)
                    };
                    if let Some(c) = cluster_of(picked)
                        && history_cap > 0
                    {
                        bot.walk_recent_clusters.insert(0, c);
                        bot.walk_recent_clusters.truncate(history_cap);
                    }
                    bot.patrol_previous = bot.patrol_target;
                    bot.patrol_target = Some(picked);
                    bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    bot.walk_timeout = 15.0;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.ai.nav_jump_point = None;
                    }
                }
                if walk_active {
                let target_point = graph[bot.patrol_target.unwrap_or(0)].origin;
                let target_changed = bot.nav_path_target.is_none_or(|t| {
                    (t[0] - target_point[0]).powi(2)
                        + (t[1] - target_point[1]).powi(2)
                        + (t[2] - target_point[2]).powi(2)
                        > 24.0 * 24.0
                });
                if target_changed || bot.nav_path_cursor >= bot.active_nav_path.len() {
                    let mut fr = self.fast_rand_idx;
                    let (path, jump_pt) = self.compute_bot_nav_path(
                        index,
                        bot.feet,
                        bot.health,
                        bot.patrol_turn,
                        &bot.visible_wp_cache.hops,
                        target_point,
                        &mut fr,
                    );
                    self.fast_rand_idx = fr;
                    let no_trace_clear = if path.is_empty() {
                        let eye = [bot.feet[0], bot.feet[1], bot.feet[2] + 32.0];
                        let tpos = [target_point[0], target_point[1], target_point[2] + 16.0];
                        let d = [tpos[0] - eye[0], tpos[1] - eye[1], tpos[2] - eye[2]];
                        let dist = len3(d);
                        (target_point[2] - bot.feet[2]).abs() > 96.0
                            || (dist > 1.0
                                && self
                                    .trace_ray(eye, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                                    .is_some())
                    } else {
                        false
                    };
                    if no_trace_clear {
                        bot.active_nav_path.clear();
                        bot.nav_path_cursor = 0;
                        bot.nav_path_target = None;
                        bot.ai.nav_jump_point = None;
                        bot.patrol_target = None;
                        bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    } else {
                        bot.active_nav_path = path;
                        bot.nav_path_cursor = 0;
                        bot.nav_path_target = Some(target_point);
                        bot.ai.nav_jump_point = jump_pt;
                        crate::engine::bot_logic::slim_polish_trigger_hurt_detour(
                            &self.bot_patrol_graph,
                            &mut bot.active_nav_path,
                            bot.nav_path_cursor,
                        );
                        if bot.ai.nav_jump_point.is_none() {
                            let p_skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                                .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                            let p_qual = bot.ideal_profile.polish_quality_for_skill(p_skill);
                            let p_proc = bot.ideal_profile.polish_check_proc;
                            crate::engine::bot_logic::polish_nav_path_nodes(
                                p_proc,
                                p_qual,
                                &self.bot_patrol_graph,
                                &mut bot.active_nav_path,
                                bot.nav_path_cursor,
                                |a, b| {
                                    self.trace_world_box(
                                        a,
                                        b,
                                        [-16.0, -16.0, -24.0],
                                        [16.0, 16.0, 32.0],
                                    )
                                    .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                                },
                            );
                        }
                    }
                }
                // OG `AdvanceBotWaypointIndex` (`0x100de9f0`): first jump forward to the
                // highest-index same-floor node within 256u with clear LOS so meandering
                // `SearchWaypointPathRecursive` (`0x100d1f10`) loops are cut straight across,
                // without skipping past elevator floor-height transitions (`|dz| >= 64u`).
                if bot.nav_path_cursor + 1 < bot.active_nav_path.len()
                    && bot.on_ground
                    && !self.player_on_ladder(bot.feet)
                {
                    let eye = [bot.feet[0], bot.feet[1], bot.feet[2] + 32.0];
                    let is_jump_pt = |p: [f32; 3]| {
                        bot.ai.nav_jump_point.is_some_and(|jp| {
                            (p[0] - jp[0]).hypot(p[1] - jp[1]) < 8.0
                                && (p[2] - jp[2]).abs() < 8.0
                        })
                    };
                    let same_floor = |p: [f32; 3]| (p[2] - bot.feet[2]).abs() < 64.0;
                    let mut safe_limit = bot.nav_path_cursor;
                    while safe_limit + 1 < bot.active_nav_path.len() {
                        let wp = bot.active_nav_path[safe_limit];
                        let next_wp = bot.active_nav_path[safe_limit + 1];
                        if is_jump_pt(wp)
                            || is_jump_pt(next_wp)
                            || self.player_on_ladder(wp)
                            || self.player_on_ladder(next_wp)
                        {
                            break;
                        }
                        if same_floor(wp) && same_floor(next_wp) {
                            safe_limit += 1;
                        } else {
                            break;
                        }
                    }
                    for j in (bot.nav_path_cursor + 1..=safe_limit).rev() {
                        let wp = bot.active_nav_path[j];
                        let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
                        if d_xy <= 256.0 && same_floor(wp) {
                            let d = [wp[0] - bot.feet[0], wp[1] - bot.feet[1], wp[2] - bot.feet[2]];
                            let dist = len3(d);
                            if dist <= 1.0
                                || self
                                    .trace_ray(eye, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                                    .is_none()
                            {
                                bot.nav_path_cursor = j;
                                break;
                            }
                        }
                    }
                }
                self.advance_nav_path_cursor(bot);
                let goal = bot
                    .active_nav_path
                    .get(bot.nav_path_cursor)
                    .copied()
                    .map(|wp| self.live_waypoint_position(wp))
                    .unwrap_or(target_point);
                trace_target = Some(target_point);
                trace_wp = Some(goal);
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 1.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    let max_turn = if selected.is_some() {
                        (32.0 * (dt * 30.0).max(0.5)).min(180.0)
                    } else {
                        (crate::engine::bot_logic::og_nav_turn_rate_deg(skill) * (dt * 10.0)).min(180.0)
                    };
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    let desired = [delta[0] / distance, delta[1] / distance];
                    wish = crate::engine::bot_logic::og_select_8way_move_wish(
                        bot.yaw,
                        desired,
                        bot.velocity,
                        !bot.on_ground,
                        false,
                        self.movement.acceleration,
                    );
                    if bot.stuck_time >= 0.75 {
                        let side = if bot.strafe_side { 1.0 } else { -1.0 };
                        let perp = [-desired[1] * side, desired[0] * side];
                        if self.bot_strafe_clear(bot.feet, perp) {
                            wish = perp;
                        } else if self.bot_strafe_clear(bot.feet, [-perp[0], -perp[1]]) {
                            bot.strafe_side = !bot.strafe_side;
                            wish = [-perp[0], -perp[1]];
                        } else if self.bot_strafe_clear(bot.feet, [-desired[0], -desired[1]]) {
                            wish = [-desired[0], -desired[1]];
                        }
                    }
                    maybe_rocket_jump(bot, index, start, goal, distance, self.last_time.get(), &mut projectiles, &mut shots, &mut shot_yaws);
                }
                }
            }
            if !nav_handled && !self.bot_spawns.is_empty() {
                trace_branch = "patrol_spawns";
                // Fallback patrol, not the original navigation graph.
                bot.patrol_index %= self.bot_spawns.len();
                let goal = self.bot_spawns[bot.patrol_index].0;
                trace_target = Some(goal);
                trace_wp = Some(goal);
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance < 48.0 {
                    bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                } else {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            }
                if let Some(yaw) = combat_yaw {
                    bot.yaw = yaw;
                }
                bot.ai.nearest_rp_cache = rp_cache.into_inner();
            }
            let on_ladder_now = self.player_on_ladder(bot.feet);
            let mut bot_jump = false;
            if !on_ladder_now && bot.water_level < 2 {
                let now_sec = self.last_time.get();
                bot.deviation.prune_expired_attackers(now_sec);
                let danger = visible_enemies.iter().map(|&(id, _, dist)| {
                    let (targeting, weapon) = match id {
                        // OG `OTHER_Deviation_Think` (`0x100ac8a0:210`) reads `C_EnemyState` slot 8,
                        // written only by `AICallback_S_CheckAttack` (`0x100c56c0`) on weapon-fire
                        // event `0x16` (`Fire/*`) and cleared after `5.0s` (`0x100a50e0`).
                        Some(j) => (bot.deviation.is_attacked_by(j, now_sec), Some(snapshot_weapons[j].0)),
                        None if player_health > 0.0 => player_aim.map_or((false, None),
                            |(weapon, target)| (target == Some(index), Some(weapon))),
                        None => return 0.0,
                    };
                    bot.ideal_profile.deviation_danger(dist, targeting, weapon)
                }).sum();
                // `GL/RL_Deviation_EventEntry` (`0x100a8f20`/`0x100abfd0`): wake deviation think on
                // fresh rocket/grenade spawn events; weapon-fire wake-ups (`0x100add90`) fire below.
                if active_projectiles.iter().any(|p| {
                    p.owner_bot != Some(index)
                        && matches!(p.weapon_idx, 3 | 5)
                        && (now_sec - p.spawn_time).abs() <= dt + 1e-4
                }) {
                    bot.deviation.notify_threat_event();
                }
                let mut fr = self.fast_rand_idx;
                let dev_out = self.bot_deviation(bot, index, wish, danger, dt, &mut fr,
                    || threats.get_or_init(|| self.predict_threats(active_projectiles, self.last_time.get())));
                self.fast_rand_idx = fr;
                if let Some((dir, jump)) = dev_out {
                    wish = dir;
                    bot_jump = jump;
                    trace_branch = "Deviation";
                }
            } else {
                bot.deviation.held = None;
            }
            if trace_on {
                let t_now = self.last_time.get();
                let step_sec = ai_trace_step_sec();
                let emit_this_tick = if step_sec > 0.0 {
                    // Emit on ticks aligned with `step_sec` (e.g. 0.10s = 10 Hz matching OG ThinkBotObject).
                    let prev_bucket = ((t_now - dt) / step_sec + 1e-4).floor();
                    let cur_bucket = (t_now / step_sec + 1e-4).floor();
                    cur_bucket > prev_bucket
                } else {
                    true
                };
                if emit_this_tick {
                    let bot_name_bytes = bot.roster.option(b"n").unwrap_or(&bot.roster.logic);
                    let bot_name = String::from_utf8_lossy(bot_name_bytes).replace(' ', "_");
                    let team_s = match own_team {
                        Some(b"1") => "B",
                        Some(b"2") => "R",
                        _ => "N",
                    };
                    let mut own_w: u16 = 0;
                    for (w_idx, &owned) in bot.owned_weapons.iter().enumerate() {
                        if owned && w_idx < 16 {
                            own_w |= 1u16 << w_idx;
                        }
                    }
                    let fmt_pt = |p: Option<[f32; 3]>| match p {
                        Some(v) => format!("({:.1},{:.1},{:.1})", v[0], v[1], v[2]),
                        None => "none".to_string(),
                    };
                    let target_cls = trace_target.and_then(|tp| {
                        if let Some(c) = ctf {
                            for (fi, &base) in c.bases.iter().enumerate() {
                                let fp = match c.flags[fi] {
                                    crate::engine::ctf::FlagState::Home => base,
                                    crate::engine::ctf::FlagState::Dropped { position, .. } => position,
                                    crate::engine::ctf::FlagState::Carried { .. } => continue,
                                };
                                if (tp[0] - fp[0]).hypot(tp[1] - fp[1]).hypot(tp[2] - fp[2]) < 32.0 {
                                    return Some(if fi == 0 { "team_ctf_blueflag" } else { "team_ctf_redflag" });
                                }
                            }
                        }
                        self.pickups
                            .iter()
                            .find(|p| (tp[0] - p.origin[0]).hypot(tp[1] - p.origin[1]).hypot(tp[2] - p.origin[2]) < 16.0)
                            .map(|p| p.kind.og_classname())
                    });
                    let cls_suffix = match target_cls {
                        Some(cls) => format!(" target_cls={cls}"),
                        None => String::new(),
                    };
                    let items_suffix = if trace_top_items.is_empty() {
                        String::new()
                    } else {
                        format!(" top={trace_top_items}")
                    };
                    let nav_cur = bot.nav_path_cursor;
                    let nav_len = bot.active_nav_path.len();
                    write_ai_trace_line(&format!(
                        "[AI_TRACE] t={t_now:.2} bot={bot_name} idx={index} team={team_s} pos=({:.1},{:.1},{:.1}) vel=({:.1},{:.1},{:.1}) yaw={:.1} hp={} arm={} weap={} own_w={own_w:#06x} stuck={:.2} role={trace_role} nav={nav_cur}/{nav_len} obj={trace_branch} target={} wp={} wish=({:.2},{:.2}){cls_suffix}{items_suffix}",
                        bot.feet[0], bot.feet[1], bot.feet[2],
                        bot.velocity[0], bot.velocity[1], bot.velocity[2],
                        bot.yaw, bot.health, bot.armor, bot.active_weapon, bot.stuck_time,
                        fmt_pt(trace_target), fmt_pt(trace_wp),
                        wish[0], wish[1],
                    ));
                }
            }
            let previous = bot.feet;
            let was_on_ground = bot.on_ground;
            let pre_step_vel = bot.velocity;
            let pre_step_water = bot.water_level;
            let mut solid_actors = vec![player_feet];
            solid_actors.extend(snapshot.iter().enumerate()
                .filter(|(other, (_, alive, _))| *other != index && *alive)
                .map(|(_, (feet, _, _))| *feet));
            // OG `GetActiveLadderOrJumpDir` (`0x100f71a0`) + `StepBotNavigationPath` (`0x100d2a20`):
            // when the bot is on a ladder (`FL_ONLADDER` `0x100000`) or parked at a `poitype == 7`
            // ladder waypoint, steer along `ladder_dir` and climb up/down instead of stalling
            // with `wish = [0.0, 0.0]` at `d_xy <= 20.0`.
            let mut bot_pitch = 0.0f32;
            let active_wp = bot.active_nav_path.get(bot.nav_path_cursor).copied().or(trace_wp);
            if let Some(wp) = active_wp {
                let find_ladder = |p: [f32; 3]| {
                    ladder_nodes.iter().find_map(|&idx| {
                        let n = &self.bot_patrol_graph[idx];
                        ((n.origin[0] - p[0]).hypot(n.origin[1] - p[1]) <= 24.0
                            && (n.origin[2] - p[2]).abs() <= 48.0)
                            .then_some(n)
                    })
                };
                let ladder_node = find_ladder(wp);
                let next_ladder = bot.active_nav_path.get(bot.nav_path_cursor + 1).and_then(|&nwp| find_ladder(nwp));
                let prev_ladder = bot
                    .nav_path_cursor
                    .checked_sub(1)
                    .and_then(|prev_idx| bot.active_nav_path.get(prev_idx))
                    .and_then(|&pwp| find_ladder(pwp));
                let feet_ladder = on_ladder_now.then(|| {
                    ladder_nodes
                        .iter()
                        .filter_map(|&idx| {
                            let n = &self.bot_patrol_graph[idx];
                            let d_xy_n = (n.origin[0] - bot.feet[0]).hypot(n.origin[1] - bot.feet[1]);
                            let dz_n = (n.origin[2] - bot.feet[2]).abs();
                            (d_xy_n <= 32.0 && dz_n <= 140.0).then_some((d_xy_n + dz_n * 0.25, n))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, n)| n)
                }).flatten();
                let active_ladder = if on_ladder_now {
                    ladder_node.or(prev_ladder).or(feet_ladder).or(next_ladder)
                } else {
                    ladder_node.or(next_ladder)
                };
                let ldir_xy = active_ladder
                    .and_then(|n| n.ladder_dir)
                    .map(|d| {
                        let l = d[0].hypot(d[1]);
                        if l > 1e-4 { [d[0] / l, d[1] / l] } else { [0.0, 0.0] }
                    })
                    .filter(|&d| d != [0.0, 0.0]);
                let dz = wp[2] - bot.feet[2];
                let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
                if on_ladder_now {
                    // OG `StepBotNavigationPath` (`0x100d2a20`): climb when target is above,
                    // descend (`0x400`) when target is below, and do not stall at a ladder
                    // waypoint whose Z is already reached — complete/advance the path instead.
                    if dz > 16.0 {
                        bot_jump = true;
                        bot_pitch = -45.0;
                        // OG `UpdateBotMovementAndAimControls` (`0x100ce580:1405-1445`, `local_76 = 0`):
                        // hug `ladder_dir` while climbing airborne below the upper floor so `wish`
                        // toward the exit node does not pull the bot horizontally off the ladder face.
                        if !bot.on_ground && dz > 26.0 {
                            if let Some(d) = ldir_xy {
                                let dot = wish[0] * d[0] + wish[1] * d[1];
                                if dot < 0.25 || ladder_node.is_some() || prev_ladder.is_some() {
                                    wish = d;
                                }
                            }
                        }
                    } else if dz < -16.0 || (active_ladder.is_none() && d_xy > 32.0) {
                        bot_pitch = 45.0;
                    } else if d_xy <= 32.0 {
                        if bot.nav_path_cursor + 1 < bot.active_nav_path.len() {
                            bot.nav_path_cursor += 1;
                        } else {
                            // Reached final ladder node (`0xe95 = 1`): clear stale nav target
                            // and descend off the ladder instead of hanging against its face.
                            bot.active_nav_path.clear();
                            bot.nav_path_cursor = 0;
                            bot.nav_path_target = None;
                            bot.ai.nav_jump_point = None;
                            bot.patrol_target = None;
                            bot_pitch = 45.0;
                        }
                    }
                    if wish == [0.0, 0.0] {
                        if let Some(d) = ldir_xy {
                            wish = d;
                        } else if d_xy > 1e-2 {
                            wish = [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy];
                        }
                    }
                } else if (active_ladder.is_some() || self.player_on_ladder(wp))
                    && d_xy <= 36.0
                    && wish == [0.0, 0.0]
                {
                    if let Some(d) = ldir_xy {
                        wish = d;
                        bot.yaw = d[1].atan2(d[0]).to_degrees();
                    } else if d_xy > 1e-2 {
                        wish = [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy];
                        bot.yaw = wish[1].atan2(wish[0]).to_degrees();
                    }
                    if dz > 8.0 {
                        bot_jump = true;
                        bot_pitch = -45.0;
                    } else if dz < -8.0 {
                        bot_pitch = 45.0;
                    }
                }
            }
            // Exact OG `AICallback_Swimming_Think` (`0x100bf2c0`): swim upward when deeply
            // submerged with >= 2.0s air remaining and stuck / no target / far non-ladder target.
            if bot.water_level >= 3 {
                let target_dist = trace_target.map_or(0.0, |tp| {
                    (tp[0] - bot.feet[0]).hypot(tp[1] - bot.feet[1]).hypot(tp[2] - bot.feet[2])
                });
                let direct_path = bot.active_nav_path.len() <= 1 && !bot.active_nav_path.is_empty();
                let wp_is_ladder = bot.active_nav_path.get(bot.nav_path_cursor).is_some_and(|&wp| {
                    ladder_nodes.iter().any(|&idx| {
                        let n = &self.bot_patrol_graph[idx];
                        (n.origin[0] - wp[0]).hypot(n.origin[1] - wp[1]) <= 24.0
                            && (n.origin[2] - wp[2]).abs() <= 48.0
                    })
                });
                if crate::engine::bot_logic::swimming_should_ascend(
                    bot.water_level,
                    bot.air_timer,
                    bot.stuck_time >= 0.5,
                    trace_target.is_some(),
                    target_dist,
                    wp_is_ladder,
                    direct_path,
                ) {
                    bot_jump = true;
                }
            }
            // Exact OG `FindBotJumpPathToTarget` (`0x100e0500`) launch trigger: jump when
            // reaching the `CHANGE_BY_POINT_AND_JUMP` edge position with a subsequent waypoint.
            if bot.on_ground
                && let Some(jp) = bot.ai.nav_jump_point
                && bot.nav_path_cursor + 1 < bot.active_nav_path.len()
                && (jp[0] - bot.feet[0]).hypot(jp[1] - bot.feet[1]) <= 40.0
                && ((jp[2] - 30.0) - bot.feet[2]).abs() <= 32.0
            {
                bot_jump = true;
            }
            if bot.on_ground
                && !on_ladder_now
                && bot.water_level == 0
                && bot.stuck_time >= 0.85
                && wish != [0.0, 0.0]
                && !self.waypoint_on_lift(bot.feet)
                && !self.bot_strafe_clear(bot.feet, [-wish[1], wish[0]])
                && !self.bot_strafe_clear(bot.feet, [wish[1], -wish[0]])
            {
                bot_jump = true;
            }
            // Exact OG `AICallback_OriginControl_Check` (`0x100ba8f0`), `S_Landing` (`0x100c5b50`),
            // `Landing_Check` (`0x100bafe0`), and `Landing_GetTargetsFild` (`0x100bb0f0`).
            let has_main_obj = trace_target.is_some()
                || bot.active_pickup_target.is_some()
                || bot.patrol_target.is_some();
            if bot.on_ground || bot.water_level > 0 {
                bot.ai.landing_active = false;
                bot.ai.landing_target = None;
                bot.ai.landing_timeout = 0.0;
            } else if bot.ai.landing_active {
                bot.ai.landing_timeout -= dt;
                if bot.ai.landing_timeout <= 0.0 {
                    bot.ai.landing_active = false;
                    bot.ai.landing_target = None;
                } else if let Some(lt) = bot.ai.landing_target {
                    let ldx = lt[0] - bot.feet[0];
                    let ldy = lt[1] - bot.feet[1];
                    let ld = ldx.hypot(ldy);
                    if ld > 8.0 {
                        wish = [ldx / ld, ldy / ld];
                    }
                }
            } else if crate::engine::bot_logic::origin_control_should_land(
                !bot.on_ground && bot.water_level == 0,
                bot.velocity[2],
                self.gravity,
                has_main_obj,
                bot.stuck_time >= 0.5 || trace_wp.is_none(),
            ) {
                if let Some(lt) = crate::engine::bot_logic::select_landing_waypoint(
                    &self.bot_patrol_graph,
                    bot.feet,
                    bot.velocity,
                    self.gravity,
                ) {
                    bot.ai.landing_active = true;
                    bot.ai.landing_target = Some(lt);
                    bot.ai.landing_timeout = 20.0;
                }
            }
            // Exact OG `AICallback_OriginControl_Think` (`0x100baa90`) 0.3s anti-stuck watchdog.
            bot.ai.origin_ctrl_timer += dt;
            if bot.ai.origin_ctrl_timer >= 0.3 {
                bot.ai.origin_ctrl_timer -= 0.3;
                let cur_i = [
                    bot.feet[0] as i32,
                    bot.feet[1] as i32,
                    bot.feet[2] as i32,
                ];
                if bot.health <= 1 || (!bot.on_ground && !on_ladder_now) || !has_main_obj {
                    bot.ai.origin_ctrl_stuck_ticks = 0;
                    bot.ai.origin_ctrl_stationary_ticks = 0;
                } else {
                    if bot.stuck_time >= 0.5 {
                        bot.ai.origin_ctrl_stuck_ticks += 1;
                    } else {
                        bot.ai.origin_ctrl_stuck_ticks = 0;
                    }
                    let ddx = bot.feet[0] - bot.ai.origin_ctrl_last_pos[0] as f32;
                    let ddy = bot.feet[1] - bot.ai.origin_ctrl_last_pos[1] as f32;
                    let ddz = bot.feet[2] - bot.ai.origin_ctrl_last_pos[2] as f32;
                    if ddx.abs() <= 3.0 && ddy.abs() <= 3.0 && ddz.abs() <= 3.0
                        && ddx * ddx + ddy * ddy + ddz * ddz <= 9.0
                    {
                        bot.ai.origin_ctrl_stationary_ticks += 1;
                    } else {
                        bot.ai.origin_ctrl_stationary_ticks = 0;
                    }
                    bot.ai.origin_ctrl_last_pos = cur_i;
                    let mut kick_rng = self.last_time.get().to_bits()
                        ^ (index as u32).wrapping_mul(0x9e37_79b9)
                        ^ bot.ai.origin_ctrl_stationary_ticks;
                    let r_jump = lcg_unit_f32(&mut kick_rng);
                    let r_x = lcg_unit_f32(&mut kick_rng);
                    let r_y = lcg_unit_f32(&mut kick_rng);
                    if bot.on_ground
                        && let Some(([kvx, kvy], should_jump)) =
                            crate::engine::bot_logic::origin_control_anti_stuck_kick(
                                bot.ai.origin_ctrl_stationary_ticks,
                                bot.ai.origin_ctrl_stuck_ticks,
                                bot.crouching,
                                self.movement.max_speed,
                                r_jump,
                                r_x,
                                r_y,
                            )
                    {
                        bot.velocity[0] = kvx;
                        bot.velocity[1] = kvy;
                        if should_jump {
                            bot_jump = true;
                        }
                    }
                }
            }
            // Exact OG `AICallback_SlimPolish_Check` (`0x100c0710`):
            // 1. Per-tick `BOT_JUMP` when on ground/in water on a `trigger_hurt` refpoint (`nCont_flags & 2`).
            // 2. Per-tick detour inspection over `cursor + 1 .. cursor + 5` as the bot advances along the path.
            if !self.hurts.is_empty() {
                if (bot.on_ground || bot.water_level > 0)
                    && crate::engine::bot_logic::slim_polish_hurt_escape(
                        &self.bot_patrol_graph,
                        bot.feet,
                        false,
                    )
                {
                    bot_jump = true;
                }
                if bot.active_nav_path.len() >= 3 && bot.stuck_time == 0.0 {
                    crate::engine::bot_logic::slim_polish_trigger_hurt_detour(
                        &self.bot_patrol_graph,
                        &mut bot.active_nav_path,
                        bot.nav_path_cursor,
                    );
                }
            }
            // Exact OG `AICallback_SlimPolish_Think` (`0x100c0a20`) 0.5s hurt-escape check.
            bot.ai.slim_polish_timer += dt;
            if bot.ai.slim_polish_timer >= 0.5 {
                bot.ai.slim_polish_timer -= 0.5;
                let in_hurt = self.check_hurt(bot.feet).is_some_and(|(d, _)| d > 0);
                if has_main_obj
                    && crate::engine::bot_logic::slim_polish_hurt_escape(
                        &self.bot_patrol_graph,
                        bot.feet,
                        in_hurt,
                    )
                    && in_hurt
                {
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.ai.nav_jump_point = None;
                    bot_jump = true;
                }
            }
            self.step_player_with_actors(&mut bot.feet, &mut bot.velocity, &mut bot.on_ground,
                wish, bot_jump, false, bot_pitch, dt, &solid_actors, &mut bot.knockback_time, &mut bot.landing_time);
            if !was_on_ground && bot.on_ground {
                let (ground_normal, ground_flags, ground_mat) = self.ground_surface_info(bot.feet);
                // ComputePlayerCrashLandDamage (0x10121b00) -> ServerProcessRecentPlayerEvents (0x1004d5e0):
                // AI bots (CEntity::nEntity_type == 0x29) take 0.5x fall damage, bypassing armor.
                if let Some(fall_speed) = compute_fall_impact_speed(
                    previous[2],
                    bot.feet[2],
                    pre_step_vel,
                    self.gravity,
                    bot.crouching,
                    pre_step_water,
                    ground_normal,
                    ground_flags,
                ) {
                    if let Some(mat) = ground_mat {
                        surface_sounds.push((mat.jump_sound(), bot.feet));
                    }
                    let fall_dmg = calculate_fall_damage_from_speed(fall_speed, rules.tactical_mode);
                    if fall_dmg > 1.0 {
                        let bot_dmg = fall_dmg * 0.5;
                        let take = if rules.tactical_mode {
                            if !bot.is_robotic() {
                                let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                                bot.hit_location_damage[2] =
                                    (f32::from(bot.hit_location_damage[2]) + bot_dmg).min(max_dmg) as i16;
                            }
                            bot_dmg * 0.5
                        } else {
                            bot_dmg
                        };
                        let apply_dmg = take.round() as i32;
                        if apply_dmg > 0 {
                            let prev_hp = bot.health;
                            bot.add_body_damage(apply_dmg as f32, None);
                            bot.apply_raw_health_damage(apply_dmg);
                            bot.queue_damage_voice(prev_hp);
                            if bot.health == 0 {
                                bot.respawn_timer = BOT_RESPAWN_DELAY;
                                bot.deaths = bot.deaths.saturating_add(1);
                                bot.frags = bot.frags.saturating_sub(1);
                                death_splatters.push((bot.feet, bot.is_robotic()));
                                bot_env_deaths.push(index);
                            }
                        }
                    }
                }
            }
            if bot.health > 0 {
                surface_sounds.extend(self.step_bot_triggers(bot, dt));
            }
            let new_wl = self.player_water_level(bot.feet);
            let old_wl = bot.water_level;
            if (old_wl == 0 && new_wl > 0) || (old_wl < 3 && new_wl == 3) {
                surface_sounds.push(("player/water_in.wav", bot.feet));
            } else if (old_wl > 0 && new_wl == 0) || (old_wl == 3 && new_wl < 3) {
                surface_sounds.push(("player/water_out.wav", bot.feet));
            }
            bot.water_level = new_wl;
            if self.player_eyes_in_water(bot.feet) {
                bot.underwater_sound_timer -= dt;
                if bot.underwater_sound_timer <= 0.0 {
                    surface_sounds.push(("player/player_underwater.wav", bot.feet));
                    bot.underwater_sound_timer = 12.0;
                }
                bot.air_timer -= dt;
                if bot.air_timer <= 0.0 {
                    bot.drown_tick_timer -= dt;
                    if bot.drown_tick_timer <= 0.0 {
                        bot.drown_tick_timer = 1.0;
                        bot.add_body_damage(2.0, None);
                        bot.apply_raw_health_damage(2);
                        if bot.health == 0 {
                            bot.pending_voice = Some(BotVoice::Drown);
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                            death_splatters.push((bot.feet, bot.is_robotic()));
                            bot_env_deaths.push(index);
                        } else {
                            bot.pending_voice = Some(BotVoice::Gurp);
                        }
                    }
                }
            } else {
                bot.air_timer = 20.0;
                bot.drown_tick_timer = 0.0;
                bot.underwater_sound_timer = 0.0;
            }
            bot.step_sound_cooldown = (bot.step_sound_cooldown - dt).max(0.0);
            if self.player_on_ladder(bot.feet) {
                if bot.step_sound_cooldown <= 0.0 && (wish != [0.0, 0.0] || bot.velocity[2].abs() > 40.0) {
                    surface_sounds.push(("Player/StepLadder.wav", bot.feet));
                    bot.step_sound_cooldown = 0.35;
                }
            } else if bot.on_ground {
                let speed = (bot.velocity[0] * bot.velocity[0] + bot.velocity[1] * bot.velocity[1] + bot.velocity[2] * bot.velocity[2]).sqrt();
                if speed < 5.0 {
                    bot.bob_cycle = 0.0;
                } else {
                    let prev_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    bot.bob_cycle = (bot.bob_cycle + speed * dt * 0.0055).fract();
                    let new_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    if prev_half != new_half && speed >= 120.0 {
                        if new_wl >= 1 {
                            surface_sounds.push(("player/stepwade.wav", bot.feet));
                        } else {
                            let mat = if bot.is_robotic() { Some(SurfaceMaterial::Metal) } else { self.ground_surface_material(bot.feet) };
                            if let Some(mat) = mat {
                                let sounds = mat.footstep_sounds();
                                surface_sounds.push((sounds[(new_half as usize) & 1], bot.feet));
                            }
                        }
                    }
                }
            } else {
                bot.bob_cycle = 0.0;
            }
            let fired_this_tick = shots.len() > prev_shots_len;
            let jumped_this_tick = (bot_jump && was_on_ground)
                || (was_on_ground && !bot.on_ground && bot.velocity[2] > 140.0);
            bot.anim.step(
                PlayerAnimInput {
                    velocity: bot.velocity,
                    yaw_deg: bot.yaw,
                    aim_pitch_deg: bot.aim_pitch,
                    active_weapon: bot.active_weapon,
                    aiming: bot.aiming,
                    fired: fired_this_tick,
                    switching: bot.switch_animation_remaining > 0.0,
                    switch_progress: (bot.switch_animation_remaining > 0.0)
                        .then_some(((0.35 - bot.switch_animation_remaining) / 0.35).clamp(0.0, 1.0)),
                    on_ground: bot.on_ground,
                    jumped: jumped_this_tick,
                    crouching: bot.crouching,
                    water_level: bot.water_level,
                },
                dt,
            );
            snapshot[index].0 = bot.feet;
            snapshot[index].1 = bot.health > 0;
            let moved_vec = [bot.feet[0] - previous[0], bot.feet[1] - previous[1]];
            let moved = moved_vec[0].hypot(moved_vec[1]);
            let moved_z = (bot.feet[2] - previous[2]).abs();
            let moved_toward_wp = trace_wp.map_or(moved, |wp| {
                let to_wp = [wp[0] - previous[0], wp[1] - previous[1]];
                let d = to_wp[0].hypot(to_wp[1]);
                if d > 1e-4 {
                    (moved_vec[0] * to_wp[0] + moved_vec[1] * to_wp[1]) / d
                } else {
                    moved
                }
            });
            // Exact OG `AICallback_OriginControl_event_entry` (`0x100bada0`):
            // apply horizontal separation velocity nudge when airborne and touching
            // another alive bot (or standing on top of one while unstuck is active).
            for (other_idx, (ofeet, oalive, _)) in snapshot.iter().enumerate() {
                if other_idx == index || !*oalive {
                    continue;
                }
                if (ofeet[0] - bot.feet[0]).abs() < PLAYER_RADIUS * 2.0
                    && (ofeet[1] - bot.feet[1]).abs() < PLAYER_RADIUS * 2.0
                    && ofeet[2] < bot.feet[2] + PLAYER_HEIGHT
                    && ofeet[2] + PLAYER_HEIGHT > bot.feet[2]
                {
                    let standing_on_other = bot.feet[2] >= ofeet[2] + PLAYER_HEIGHT * 0.75;
                    if let Some(new_vel) = crate::engine::bot_logic::origin_control_separation_velocity(
                        bot.feet,
                        *ofeet,
                        bot.velocity,
                        bot.on_ground,
                        standing_on_other,
                        bot.stuck_time >= 0.5,
                    ) {
                        bot.velocity = new_vel;
                        break;
                    }
                }
            }
            let is_overhead = |p: [f32; 3]| {
                (p[0] - bot.feet[0]).hypot(p[1] - bot.feet[1]) <= 24.0
                    && (p[2] - bot.feet[2]).abs() > 20.0
                    && !self.waypoint_on_lift(p)
            };
            let overhead_pickup_stall = bot.active_pickup_target.is_some_and(is_overhead)
                || trace_wp.is_some_and(is_overhead);
            // Measure progress toward `trace_wp` while unstuck-strafing (`stuck_time >= 0.75`)
            // so sliding sideways along a wall cannot oscillate `stuck_time` around `0.74 <-> 0.76`.
            // Treat vertical motion (riding an elevator/lift/jump pad) as progress so bots
            // never abort a ride halfway down or up.
            let progress = if bot.stuck_time >= 0.75 || (trace_wp.is_some() && bot.combat_target.is_none()) {
                moved_toward_wp
            } else {
                moved
            };
            // Treat vertical motion only on a lift (`on_ground`), ladder (`on_ladder`), or
            // jumppad (`|vz| > 320`) as progress; jumping repeatedly in place against a wall
            // or railing (`!on_ground`, `|vz| <= 300`) must accumulate `stuck_time` instead of
            // resetting it to 0.00 forever.
            let on_ladder_after = self.player_on_ladder(bot.feet);
            let ladder_z_progress = trace_wp.map_or(moved_z, |wp| {
                (wp[2] - previous[2]).abs() - (wp[2] - bot.feet[2]).abs()
            });
            let vertical_ride = (((bot.on_ground && self.waypoint_on_lift(bot.feet))
                || bot.velocity[2].abs() > 320.0)
                && moved_z >= dt * 20.0)
                || (on_ladder_after && ladder_z_progress >= dt * 20.0);
            if (wish != [0.0, 0.0] || overhead_pickup_stall)
                && progress < dt * 20.0
                && !vertical_ride
            {
                bot.stuck_time += dt;
                if bot.stuck_time >= 1.0 {
                    // Record OG `C_ItemState` nav-stuck fail_count + bad_positions
                    // (`AICallback_TakeItem_Check` `0x100b7520`) before resetting `stuck_time`.
                    if let Some(prev_pickup) = bot.active_pickup_target.take() {
                        let st = bot.item_states.entry(item_state_key(prev_pickup)).or_default();
                        st.fail_count = st.fail_count.saturating_add(1);
                        st.record_bad_position(bot.feet);
                        // Exact OG `AICallback_FindItem_event_entry` (`0x100b86b0`, event `0x1b/0x03`):
                        // trigger an immediate re-think on nav-stuck.
                        bot.find_item_think_timer = 0.0;
                    }
                    if !self.bot_spawns.is_empty() {
                        bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                    }
                    if let Some(prev_patrol) = bot.patrol_target.take() {
                        bot.patrol_previous = Some(prev_patrol);
                        // Match OG `FindItem_CheckChild` (`0x100b85c0`) `0.2s` re-think cadence
                        // when `OB_Walk` aborts on stuck so bots never freeze idle for `4.0s`.
                        bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                    } else {
                        bot.patrol_previous = None;
                    }
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    bot.strafe_side = !bot.strafe_side;
                    bot.stuck_time = 0.0;
                }
            } else {
                // Decay slower than accumulation so symmetric back-and-forth oscillation
                // (+d toward wp, -d away) cannot keep `stuck_time` pinned at 0.00 forever.
                bot.stuck_time = (bot.stuck_time - dt * 0.5).max(0.0);
            }
        }
        for (attacker, target, damage) in bot_damage {
            let mut died = false;
            {
                let bot = &mut bots[target];
                if bot.health > 0 && damage > 0 {
                    bot.apply_combat_damage(damage);
                    if bot.health == 0 {
                        bot.respawn_timer = BOT_RESPAWN_DELAY;
                        bot.deaths = bot.deaths.saturating_add(1);
                        if bot.drop_weapon_pending {
                            bot.drop_weapon_pending = false;
                            dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
                        }
                        death_splatters.push((bot.feet, bot.is_robotic()));
                        died = true;
                    }
                }
            }
            if died {
                bots[attacker].frags = bots[attacker].frags.saturating_add(1);
                bot_kills.push((attacker, target, bots[attacker].active_weapon));
                // `AICallback_Say_event_entry` (`0x100c42a0`) / `C_BotSay_Init` (`0x100c4530`).
                let now_say = self.last_time.get();
                let mut say_rng = now_say.to_bits() ^ (attacker as u32).wrapping_mul(0x9e37_79b9) ^ (target as u32);
                let ru = lcg_unit_f32(&mut say_rng);
                let a = &mut bots[attacker];
                if let Some(line) = a.ai.say_bank.try_pick_kill_line(
                    now_say,
                    &mut a.ai.say_last_time,
                    &mut a.ai.say_burst_count,
                    ru,
                ) {
                    let name = String::from_utf8_lossy(a.roster.option(b"n").unwrap_or(&a.roster.logic)).into_owned();
                    bot_chat.push((name, line));
                }
            }
        }
        // Dispatch weapon-fire event `0x16` mirroring `AICallback_S_CheckAttack` (`0x100c56c0`)
        // and `AICallback_OTHER_Deviation_EventEntry` (`0x100add90`).
        let now_fire = self.last_time.get();
        for (attacker, fire_origin, fire_fwd) in tick_fire_events {
            let attacker_team = snapshot[attacker].2.as_deref();
            for (victim_idx, victim) in bots.iter_mut().enumerate() {
                if victim_idx == attacker || victim.health <= 0 {
                    continue;
                }
                if team_game && attacker_team.is_some() && victim.roster.option(b"t") == attacker_team {
                    continue;
                }
                let delta = [
                    victim.feet[0] - fire_origin[0],
                    victim.feet[1] - fire_origin[1],
                    victim.feet[2] - fire_origin[2],
                ];
                let dist = len3(delta);
                if dist <= 1024.0 {
                    victim.deviation.notify_threat_event();
                    let aim_dot = if dist > 1e-4 {
                        (fire_fwd[0] * delta[0] + fire_fwd[1] * delta[1] + fire_fwd[2] * delta[2]) / dist
                    } else {
                        1.0
                    };
                    if crate::engine::bot_logic::og_check_attack_aim_hit(dist, aim_dot) {
                        victim.deviation.record_attacked_by(attacker, now_fire);
                    }
                }
            }
        }
        // Clear dead/respawning attackers from all bots' `C_EnemyState` slot-8 records (`0x100c4990`).
        let dead_attackers: Vec<usize> = (0..bots.len())
            .filter(|&i| !snapshot[i].1 || bots[i].health <= 0)
            .collect();
        for dead_idx in dead_attackers {
            bots[dead_idx].deviation.clear_all_attackers();
            for victim in &mut bots {
                victim.deviation.clear_attacker(dead_idx);
            }
        }
        self.bots = bots;
        for (idx, pos, dir, dmg) in breakable_damage {
            if idx < self.breakables.len() && !self.breakables[idx].broken {
                self.apply_breakable_damage(idx, pos, dir, dmg);
            }
        }
        for (idx, dmg) in button_damage {
            if idx < self.effect_triggers.len() {
                self.apply_button_damage(idx, dmg);
            }
        }
        for (feet, velocity, on_ground, yaw, death_variant, raw_health, is_robot, bot_index, body_group_levels) in pending_corpses {
            self.push_bodyque_corpse(
                feet,
                velocity,
                on_ground,
                yaw,
                self.rotator_time,
                BOT_RESPAWN_DELAY,
                death_variant,
                raw_health,
                is_robot,
                Some(bot_index),
                body_group_levels,
            );
        }
        for (feet, robotic) in death_splatters {
            self.splatter_blood_nearby([feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5], [0.0, 0.0, -1.0], robotic);
        }
        for (feet, weapon_idx, ammo) in dropped_weapons {
            self.drop_weapon_at(feet, weapon_idx, ammo);
        }
        BotStepResult { player_damage, player_damage_hits, shots, shot_yaws, spawns, projectiles, surface_sounds, bot_kills, bot_env_deaths, bot_chat }
    }

}
