//! Bot AI weapon cooldowns, aim spread, triggers, and per-tick stepping.

use super::super::types::*;

/// Returns `true` when `SHINE_AI_TRACE` is set to `1`/`true`/`yes` or `SHINE_AI_TRACE_OUT` is set.
/// Checked once per process so tracing has zero overhead when disabled.
pub(super) fn ai_trace_enabled() -> bool {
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
pub(in crate::frontend::map_view) fn apply_arrival_braking(velocity: &mut [f32; 3]) {
    let speed = velocity.iter().map(|v| v*v).sum::<f32>().sqrt();
    *velocity = if speed <= 120. { [0.; 3] } else { velocity.map(|v| v * ((speed - 120.) / speed)) };
}

pub(super) fn ai_trace_step_sec() -> f32 {
    static STEP: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *STEP.get_or_init(|| {
        std::env::var("SHINE_AI_TRACE_STEP")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|&v| v.is_finite() && v > 0.0)
            .unwrap_or(0.0)
    })
}

pub(super) fn write_ai_trace_line(line: &str) {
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
pub(in crate::frontend::map_view) fn bot_usable_weapons_mask(bot: &BotActor, sonic_shot_size: i32) -> u32 {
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
pub(in crate::frontend::map_view) fn bot_weapon_fire_cooldown(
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
pub(in crate::frontend::map_view) fn bot_weapon_aim_dot_threshold(weapon_idx: usize, skill: u8) -> f32 {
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
pub(in crate::frontend::map_view) fn bot_turn_toward_yaw(current_yaw: f32, target_yaw: f32, max_step_deg: f32) -> f32 {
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
pub(in crate::frontend::map_view) fn predict_bot_projectile_aim(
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
pub(in crate::frontend::map_view) fn resolve_projectile_lead_aim_point(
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
pub(in crate::frontend::map_view) fn rocket_fire_blocked_for_safety(on_ladder: bool, los_lost: bool) -> bool {
    on_ladder && los_lost
}

/// Maps native `PickupKind` to the OG `EvaluateBotItemGoalScore` (`0x100c0d20`) item ID.
pub(in crate::frontend::map_view) fn pickup_kind_to_og_item_id(kind: &PickupKind) -> u32 {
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
pub(in crate::frontend::map_view) fn evaluate_bot_item_goal_score(bot: &BotActor, item_type: u32) -> f32 {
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
pub(in crate::frontend::map_view) fn bot_random_aim_offset(seed: u32) -> [f32; 3] {
    let mut rng = seed ^ 0x7f4a_7c15;
    let x = (lcg_unit_f32(&mut rng) - 0.5) * 2.0 * 13.0;
    let y = (lcg_unit_f32(&mut rng) - 0.5) * 2.0 * 13.0;
    let z = (lcg_unit_f32(&mut rng) - 0.5) * 2.0 * 29.0;
    [x, y, z]
}

/// Applies OG bot angular aim wobble (`UpdateBotMovementAndAimControls` `0x100ce580`)
/// including proportional undershoot error and additive wobble, plus weapon spread
/// (`ServerFireHitscanAndSpawnImpact` `0x1011b060`) to a normalized aim vector.
pub(in crate::frontend::map_view) fn bot_apply_og_aim_and_spread(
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



/// Shared helper for bot rocket jumping (`CheckBotCanRocketJump` `0x100e1a30`)
/// when navigating toward a waypoint significantly above the bot.
#[allow(clippy::too_many_arguments)]
pub(super) fn maybe_bot_rocket_jump(
    bot: &mut BotActor,
    index: usize,
    start: [f32; 3],
    goal: [f32; 3],
    distance: f32,
    now_sec: f32,
    rules: &WeaponRulesOverrides,
    projectiles: &mut Vec<Projectile>,
    shots: &mut Vec<([f32; 3], usize)>,
    shot_yaws: &mut Vec<f32>,
) {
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
}
