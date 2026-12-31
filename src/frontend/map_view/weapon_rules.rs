//! Weapon definitions, tactical damage rules, fall damage, and script overrides.

#[derive(Clone, Copy, Debug)]
pub struct WeaponDef {
    pub name: &'static str,
    pub hand_smd: &'static str,
    pub fire_interval: f32,
    pub damage: i32,
    pub is_projectile: bool,
    pub projectile_speed: f32,
    pub projectile_gravity: f32,
    pub ammo_per_shot: i32,
    pub color: [f32; 3],
}

// Cadences are estimates derived from the selected engine's descriptor frames
// and the shipped 0.033s action time, not measured shot-to-shot runtime data.
// MachineGun and HyperBlaster use steady-state loop events; Elektra invokes
// its beam event on every action frame. Rifle uses the default w_rifle_delay.
pub const WEAPONS: [WeaponDef; 9] = [
    WeaponDef { name: "Pistol", hand_smd: "hands/pistol.smd", fire_interval: 0.330, damage: 8, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 0, color: [1.0, 0.85, 0.35] },
    WeaponDef { name: "MachineGun", hand_smd: "hands/machinegun.smd", fire_interval: 0.1485, damage: 12, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [1.0, 0.75, 0.25] },
    WeaponDef { name: "Shotgun", hand_smd: "hands/shotgun.smd", fire_interval: 0.495, damage: 64, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [1.0, 0.55, 0.20] },
    WeaponDef { name: "Grenade Launcher", hand_smd: "hands/glauncher.smd", fire_interval: 0.891, damage: 90, is_projectile: true, projectile_speed: 700.0, projectile_gravity: 800.0, ammo_per_shot: 1, color: [0.35, 0.95, 0.35] },
    WeaponDef { name: "Rifle", hand_smd: "hands/rifle.smd", fire_interval: 2.2968, damage: 100, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.35, 0.85, 1.0] },
    WeaponDef { name: "Rocket Launcher", hand_smd: "hands/rlauncher.smd", fire_interval: 0.660, damage: 110, is_projectile: true, projectile_speed: 950.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [1.0, 0.35, 0.15] },
    // Default Arcade profile damage and DLL-default w_blaster_speed. Native
    // does not yet load rules/config overrides or Tactical weapon damage.
    WeaponDef { name: "HyperBlaster", hand_smd: "hands/hyperblaster.smd", fire_interval: 0.099, damage: 17, is_projectile: true, projectile_speed: 1400.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.25, 0.65, 1.0] },
    WeaponDef { name: "Elektra", hand_smd: "hands/elektra.smd", fire_interval: 0.033, damage: 7, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.65, 0.85, 1.0] },
    WeaponDef { name: "Sonic", hand_smd: "hands/supersonic.smd", fire_interval: 2.607, damage: 20, is_projectile: true, projectile_speed: 500.0, projectile_gravity: 0.0, ammo_per_shot: 20, color: [0.95, 0.35, 1.0] },
];

#[derive(Clone, Debug)]
pub struct WeaponRulesOverrides {
    pub damages: [i32; 9],
    pub kicks: [i32; 9],
    pub shotgun_pellets: usize,
    pub shotgun_hspread: i32,
    pub shotgun_vspread: i32,
    pub pistol_hspread: i32,
    pub pistol_vspread: i32,
    pub machinegun_hspread: i32,
    pub machinegun_vspread: i32,
    pub og_inaccuracy: bool,
    pub grenade_radius: f32,
    pub missile_radius: f32,
    pub rifle_delay: f32,
    pub max_lead_dist: f32,
    pub lead_dist_factor: i32,
    pub run_spread: f32,
    pub max_speed: f32,
    pub blaster_speed: f32,
    pub grenade_speed: f32,
    pub grenade_delay: f32,
    pub grenade_size: f32,
    pub missile_speed: f32,
    pub missile_size: f32,
    pub bot_damage_factor: f32,
    pub sonic_shot_size: i32,
    pub sonic_speed: f32,
    pub sonic_damage: f32,
    pub sonic_life_time: f32,
    pub sonic_prepare_buhhh_time: f32,
    pub sonic_init_damage_radius: f32,
    pub sonic_max_shockwave_damage: f32,
    pub sonic_gamma_of_wind: f32,
    pub sonic_cloud_radius: f32,
    pub sonic_cloud_max_damage: f32,
    pub sonic_max_wind_speed: f32,
    pub sonic_max_quake_amplitude: f32,
    pub sonic_quake_wavelength: f32,
    pub sonic_quake_h_wave_amplitude: f32,
    pub tactical_mode: bool,
    pub tct_critical_piersing: f32,
    pub tct_piersing_damage: f32,
    pub tct_piersing_factor: f32,
    pub tct_drop_of_blood: f32,
    pub tct_max_organ_damage: f32,
    pub tct_max_organ_piersing: f32,
    pub tct_medipack_power: f32,
    pub tct_medipack_piersing_factor: f32,
    pub tct_medipack_damage_factor: f32,
    pub tct_min_leg_damage: f32,
    pub tct_max_leg_damage: f32,
    pub tct_min_jump_speed: f32,
    pub tct_healthitem_in_tactical: bool,
    pub tct_knockback_factor: f32,
    pub tct_self_radius_damage_factor: f32,
    pub tct_buhhh_kick_factor: f32,
}

impl Default for WeaponRulesOverrides {
    fn default() -> Self {
        Self {
            damages: WEAPONS.map(|w| w.damage),
            kicks: [8, 8, 8, 20, 12, 30, 4, 0, 100],
            shotgun_pellets: 8,
            shotgun_hspread: 1200,
            shotgun_vspread: 1200,
            pistol_hspread: 600,
            pistol_vspread: 600,
            machinegun_hspread: 600,
            machinegun_vspread: 600,
            og_inaccuracy: true,
            grenade_radius: 180.0,
            missile_radius: 150.0,
            rifle_delay: 2.12,
            max_lead_dist: 1800.0,
            lead_dist_factor: 2,
            run_spread: 0.0,
            max_speed: 320.0,
            blaster_speed: 1400.0,
            grenade_speed: 700.0,
            grenade_delay: 2.2,
            grenade_size: 8.0,
            missile_speed: 950.0,
            missile_size: 4.0,
            bot_damage_factor: 1.0,
            sonic_shot_size: WEAPONS[8].ammo_per_shot,
            sonic_speed: WEAPONS[8].projectile_speed,
            sonic_damage: WEAPONS[8].damage as f32,
            sonic_life_time: 3.0,
            sonic_prepare_buhhh_time: 0.7,
            sonic_init_damage_radius: 256.0,
            sonic_max_shockwave_damage: 150.0,
            sonic_gamma_of_wind: 0.95,
            sonic_cloud_radius: 160.0,
            sonic_cloud_max_damage: 50.0,
            sonic_max_wind_speed: 2000.0,
            sonic_max_quake_amplitude: 500.0,
            sonic_quake_wavelength: 256.0,
            sonic_quake_h_wave_amplitude: 0.8,
            tactical_mode: false,
            tct_critical_piersing: 20.0,
            tct_piersing_damage: 1.0,
            tct_piersing_factor: 0.02,
            tct_drop_of_blood: 0.1,
            tct_max_organ_damage: 100.0,
            tct_max_organ_piersing: 100.0,
            tct_medipack_power: 100.0,
            tct_medipack_piersing_factor: 0.1,
            tct_medipack_damage_factor: 0.2,
            tct_min_leg_damage: 30.0,
            tct_max_leg_damage: 100.0,
            tct_min_jump_speed: 120.0,
            tct_healthitem_in_tactical: false,
            tct_knockback_factor: 1.0,
            tct_self_radius_damage_factor: 1.0,
            tct_buhhh_kick_factor: 0.5,
        }
    }
}

/// Surface flag that suppresses fall landing events in `ComputePlayerCrashLandDamage` (`0x10121b00`).
pub const SURF_NO_FALL_DAMAGE: u32 = 0x0100_0000;

/// Quantized landing impact speed matching `CPlayerMoveLocals::ComputePlayerCrashLandDamage` (`0x10121b00`).
/// Returns `Some((impact_speed * 0.1) as i32 as f32 * 10.0)` when impact exceeds `200.0`, or `None` if skipped.
pub fn compute_fall_impact_speed(
    prev_origin_z: f32,
    cur_origin_z: f32,
    prev_vel: [f32; 3],
    gravity: f32,
    ducked: bool,
    water_level: u8,
    ground_normal: [f32; 3],
    surface_flags: u32,
) -> Option<f32> {
    if surface_flags & SURF_NO_FALL_DAMAGE != 0 || water_level >= 3 {
        return None;
    }
    let vz = prev_vel[2];
    let accel = -gravity * 0.5;
    let disc = vz * vz - -(cur_origin_z - prev_origin_z) * accel * 4.0;
    if disc < 0.0 {
        return None;
    }
    let mut delta = if accel.abs() > 1e-6 {
        ((-vz - disc.sqrt()) / (accel + accel)) * (-gravity) + vz
    } else {
        vz
    };
    if ducked {
        delta *= 2.0;
    }
    match water_level {
        2 => delta *= 0.25,
        1 => delta *= 0.5,
        _ => {}
    }
    if -delta < 1.0 {
        return None;
    }
    let vx = prev_vel[0];
    let vy = prev_vel[1];
    let len = (vx * vx + vy * vy + delta * delta).sqrt();
    let (dx, dy, dz) = if len == 0.0 {
        (0.0, 0.0, 0.0)
    } else {
        let inv = 1.0 / len;
        (vx * inv, vy * inv, delta * inv)
    };
    let dot = (dx * ground_normal[0] + dy * ground_normal[1] + dz * ground_normal[2]).abs();
    let weighted = ((vx * 0.5) * (vx * 0.5) + (vy * 0.5) * (vy * 0.5) + delta * delta).sqrt();
    let impact_speed = weighted * (dot * 0.6 + 0.4);
    if impact_speed > 200.0 {
        let parm = (impact_speed * 0.1) as i32;
        Some(parm as f32 * 10.0)
    } else {
        None
    }
}

/// Fall damage formula matching `CalculateFallDamageFromSpeed` (`0x10114480`).
/// Arcade (`!tactical_mode`) is linear above `600.0`; Tactical (`tactical_mode`) is quadratic above `sqrt(330000)`.
pub fn calculate_fall_damage_from_speed(speed: f32, tactical_mode: bool) -> f32 {
    if tactical_mode {
        if speed * speed > 330_000.0 {
            (speed * speed - 330_000.0) * 0.00025
        } else {
            0.0
        }
    } else if speed > 600.0 {
        (speed - 550.0) * 0.04
    } else {
        0.0
    }
}

/// Tactical jump speed throttling matching `GetEntityHealthFactorNormalized` (`0x1005c410`).
pub fn tactical_jump_speed(normal_jump: f32, leg_damage: i16, rules: &WeaponRulesOverrides) -> f32 {
    if !rules.tactical_mode {
        return normal_jump;
    }
    let dmg = f32::from(leg_damage);
    if dmg <= rules.tct_min_leg_damage {
        return normal_jump;
    }
    if dmg > rules.tct_max_leg_damage {
        return rules.tct_min_jump_speed;
    }
    let span = (rules.tct_max_leg_damage - rules.tct_min_leg_damage).max(1e-3);
    ((rules.tct_max_leg_damage - dmg) * (normal_jump - rules.tct_min_jump_speed)) / span + rules.tct_min_jump_speed
}

/// Hit-location index (`0` = torso, `2` = legs, `3` = head) and Tactical damage multiplier
/// matching `ApplyEntityDamageAndKnockback` (`0x101131e0`).
pub fn tactical_hit_location_and_multiplier(hit_z: f32, feet_z: f32, view_height: f32) -> (usize, f32) {
    let dz = hit_z - feet_z;
    if dz < 30.0 {
        (2, 0.5)
    } else if dz <= view_height - 4.0 {
        (0, 1.0)
    } else {
        (3, 1.4)
    }
}

/// Per-second Tactical bleed damage rate matching `ProcessPlayerEntityDamageAndPhysics` (`0x101183b0`).
pub fn tactical_bleed_dps(bleed: &[i8; 4], rules: &WeaponRulesOverrides) -> f32 {
    if !rules.tactical_mode {
        return 0.0;
    }
    bleed
        .iter()
        .map(|&b| f32::from(b))
        .filter(|&val| val > rules.tct_critical_piersing)
        .map(|val| (val - rules.tct_critical_piersing) * rules.tct_piersing_factor + rules.tct_piersing_damage)
        .sum()
}

/// Packs `nOrgan_state` bitfield matching `CEntity::GetEntityInventoryItemFlags` (`0x1005c320`).
/// Bits `0..2` torso, `3..5` arms, `6..8` legs, `9..11` head; bit `14` (`0x4000`) auto-heal active.
pub fn tactical_organ_state_bits(
    organ_damage: [i16; 4],
    organ_bleed: [i8; 4],
    critical_piercing: f32,
    auto_heal_active: bool,
) -> u32 {
    let base = if auto_heal_active { 0x4000u32 } else { 0 };
    organ_damage.iter().zip(organ_bleed).enumerate().fold(base, |flags, (i, (&dmg, bleed))| {
        let severity = if dmg >= 50 { 2 } else if dmg >= 15 { 1 } else { 0 };
        let bleeding = if f32::from(bleed) > critical_piercing { 4 } else { 0 };
        flags | ((severity | bleeding) << (i * 3))
    })
}

/// Directional damage view kick matching `ClientComputeDirectionalViewResponse` (`0x100118f0`).
/// Returns `(damage_pitch, damage_roll)` degrees before `0.5s` decay.
pub fn compute_directional_damage_kick(
    health: i32,
    damage: i32,
    attacker_pos: Option<[f32; 3]>,
    player_pos: [f32; 3],
    yaw_deg: f32,
    pitch_deg: f32,
) -> (f32, f32) {
    let scale = if health < 40 { 1.0 } else { 40.0 / health.max(1) as f32 };
    let dmg = (damage.max(0) as f32 * scale).clamp(5.0, 10.0);
    let Some(apos) = attacker_pos else {
        return (-dmg, 0.0);
    };
    let dx = apos[0] - player_pos[0];
    let dy = apos[1] - player_pos[1];
    let dz = apos[2] - player_pos[2];
    let len = (dx * dx + dy * dy + dz * dz).sqrt();
    if len <= 1e-4 {
        return (-dmg, 0.0);
    }
    let dir = [dx / len, dy / len, dz / len];
    let (fwd, right, _) = super::camera_axes(yaw_deg, pitch_deg);
    let f_dot = super::types::dot3(fwd, dir);
    let r_dot = super::types::dot3(right, dir);
    (-(f_dot * dmg), r_dot * dmg)
}

/// Armor damage absorption matching `ApplyArmorDamageAbsorption` (`0x10113cf0`).
/// Returns the damage absorbed; deducts armor points from `*armor`.
pub fn apply_armor_absorption(damage: i32, armor: &mut i32, tactical: bool, hit_location: usize) -> i32 {
    if damage <= 0 || *armor <= 0 {
        return 0;
    }
    let dmg_f = damage as f32;
    let armor_f = *armor as f32;
    let (absorbed, armor_used) = if !tactical {
        // 10113d61 stores the product as a double before ftol. In particular
        // a 90-point lava hit absorbs 62 (62.99999999999999), not 63.
        // The engine clamps the remaining balance, not the absorbed damage.
        let product = f64::from(damage) * 0.7;
        *armor = (f64::from(*armor) - (product - 2.0).max(0.0)).max(0.0) as i32;
        return product as i32;
    } else if hit_location == 0 {
        let factor = 0.75 + armor_f * 0.01 * 0.05;
        let abs = (dmg_f * factor).min(armor_f) as i32;
        let used = (dmg_f * 0.25 - 1.0).max(0.0);
        (abs, used)
    } else if matches!(hit_location, 1..=3) || hit_location == usize::MAX {
        let abs = (dmg_f * 0.15).min(armor_f) as i32;
        let used = (dmg_f * 0.1 - 0.5).max(0.0);
        (abs, used)
    } else {
        return damage;
    };
    *armor = (armor_f - armor_used).max(0.0) as i32;
    absorbed
}

#[test]
fn submerged_lava_armor_matches_original() {
    let mut armor = 100;
    for (absorbed, remaining) in [(62, 39), (62, 0), (0, 0)] {
        assert_eq!(apply_armor_absorption(90, &mut armor, false, 0), absorbed);
        assert_eq!(armor, remaining);
    }
}

/// Tactical medipack healing matching `ApplyMedipackTacticalHealing` (`0x101187d0`).
/// Stops critical bleeding (`> tct_critical_piersing`) first, then general bleeding,
/// and splits remaining power 50/50 between HP (up to `max_health`, capped at 100) and organ damage.
pub fn apply_medipack_tactical_healing(
    health: &mut i32,
    max_health: i32,
    organ_damage: &mut [i16; 4],
    organ_bleed: &mut [i8; 4],
    rules: &WeaponRulesOverrides,
) {
    if *health <= 0 {
        return;
    }
    let mut power = rules.tct_medipack_power;
    let pierce_factor = rules.tct_medipack_piersing_factor.max(0.1);
    let damage_factor = rules.tct_medipack_damage_factor;
    let crit_pierce = rules.tct_critical_piersing;

    let total_bleed: f32 = organ_bleed.iter().map(|&b| f32::from(b).max(0.0)).sum();
    let total_organ_dmg: f32 = organ_damage.iter().map(|&d| f32::from(d).max(0.0)).sum();
    let organ_cost = total_organ_dmg * damage_factor;

    let clear_bleed_above = |bleeds: &mut [i8; 4], threshold: f32, power: &mut f32| {
        for b in bleeds.iter_mut() {
            let val = f32::from(*b);
            if val > threshold && *power > 0.0 {
                let cleared = (val - threshold).min(*power / pierce_factor);
                *power = (*power - cleared * pierce_factor).max(0.0);
                *b = (val - cleared).round().max(0.0) as i8;
            }
        }
    };
    if total_bleed * pierce_factor > power {
        clear_bleed_above(organ_bleed, crit_pierce, &mut power);
    }
    if power > 0.0 {
        clear_bleed_above(organ_bleed, 0.0, &mut power);
    }

    if power <= 0.0 {
        return;
    }
    let half = power * 0.5;
    let mut hp_budget = half;
    let mut organ_budget = half;
    if organ_cost < half {
        hp_budget += half - organ_cost;
    }
    if *health > 100 {
        organ_budget += hp_budget;
        hp_budget = 0.0;
    }
    let missing_hp = (max_health - *health).max(0) as f32;
    if missing_hp < hp_budget {
        organ_budget += hp_budget - missing_hp;
        hp_budget = missing_hp;
    }
    *health = (*health + hp_budget.round() as i32).min(max_health);

    if organ_budget > 0.0 && damage_factor > 0.0 {
        let per_organ_cap = organ_budget / (4.0 * damage_factor);
        for d in organ_damage.iter_mut() {
            let val = f32::from(*d);
            if val > 0.0 && organ_budget > 0.0 {
                let heal = val.min(per_organ_cap).min(organ_budget / damage_factor);
                organ_budget = (organ_budget - heal * damage_factor).max(0.0);
                *d = (val - heal).round().max(0.0) as i16;
            }
        }
        if organ_budget > 0.0 {
            for d in organ_damage.iter_mut() {
                let val = f32::from(*d);
                if val > 0.0 && organ_budget > 0.0 {
                    let heal = val.min(organ_budget / damage_factor);
                    organ_budget = (organ_budget - heal * damage_factor).max(0.0);
                    *d = (val - heal).round().max(0.0) as i16;
                }
            }
        }
    }
}

/// Max trace range matching `ServerFireHitscanAndSpawnImpact` (`0x1011b060`):
/// lead weapons (`param_6 == 5`: Pistol, Shotgun) use `w_max_lead_dist` (`1800.0`),
/// while MachineGun (`0xf`), Rifle (`0x18`), and Elektra (`4`) use `8192.0`.
pub fn hitscan_max_distance(weapon_idx: usize, rules: &WeaponRulesOverrides) -> f32 {
    if matches!(weapon_idx, 0 | 2) {
        rules.max_lead_dist
    } else {
        8192.0
    }
}

/// Distance-falloff multiplier matching `ServerFireHitscanAndSpawnImpact` (`0x1011b5c8..0x1011b608`).
/// Computes `1.0 - f^pow` for `f = dist / max_lead_dist` and `pow = w_lead_dist_factor`
/// (`<= 1` linear, `2` quadratic, `3` cubic, `>= 4` quartic).
pub fn hitscan_lead_falloff_factor(dist: f32, max_lead_dist: f32, lead_dist_factor: i32) -> f32 {
    if !dist.is_finite() || !max_lead_dist.is_finite() || max_lead_dist <= 0.0 {
        return 0.0;
    }
    let f = (dist / max_lead_dist).clamp(0.0, 1.0);
    match lead_dist_factor {
        ..=1 => 1.0 - f,
        2 => 1.0 - f * f,
        3 => 1.0 - f * f * f,
        _ => 1.0 - f * f * f * f,
    }
}

/// Hitscan damage and knockback after `ServerFireHitscanAndSpawnImpact` (`0x1011b5c3..0x1011b62d`)
/// distance falloff. For Pistol (`0`) and Shotgun (`2`), MSVC `_ftol` truncates toward zero so any
/// distance `> 0` reduces `10` -> `<= 9` and `30` -> `<= 29`.
pub fn hitscan_damage_and_knockback(
    weapon_idx: usize,
    dist: f32,
    damage: i32,
    knockback: i32,
    rules: &WeaponRulesOverrides,
) -> (i32, i32) {
    if matches!(weapon_idx, 0 | 2) {
        let factor = hitscan_lead_falloff_factor(dist, rules.max_lead_dist, rules.lead_dist_factor);
        ((damage as f32 * factor) as i32, (knockback as f32 * factor) as i32)
    } else {
        (damage, knockback)
    }
}

/// Tactical movement-speed spread bonus matching `ServerFireHitscanAndSpawnImpact`
/// (`0x1011b0ca..0x1011b19d`). When `tactical_mode` is active and the weapon is non-lead
/// (`nEffectType != 5`, i.e., not Pistol or Shotgun), adds
/// `(min(speed, pl_maxspeed) * w_run_spread) / pl_maxspeed` to both `hspread` and `vspread`.
pub fn hitscan_tactical_spread(
    weapon_idx: usize,
    base_hspread: i32,
    base_vspread: i32,
    velocity: [f32; 3],
    max_speed: f32,
    rules: &WeaponRulesOverrides,
) -> (i32, i32) {
    if !rules.tactical_mode || matches!(weapon_idx, 0 | 2) || rules.run_spread == 0.0 {
        return (base_hspread, base_vspread);
    }
    let cap = if max_speed.is_finite() && max_speed > 0.0 { max_speed } else { rules.max_speed };
    if !cap.is_finite() || cap <= 0.0 {
        return (base_hspread, base_vspread);
    }
    let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2])
        .sqrt()
        .min(cap);
    let bonus = (speed * rules.run_spread) / cap;
    (
        (base_hspread as f32 + bonus) as i32,
        (base_vspread as f32 + bonus) as i32,
    )
}

pub fn parse_weapon_rules_from_script(bytes: &[u8], mod_game: &str) -> WeaponRulesOverrides {
    let mut out = WeaponRulesOverrides {
        tactical_mode: mod_game.eq_ignore_ascii_case("Tactical"),
        ..Default::default()
    };
    let text = String::from_utf8_lossy(bytes);
    let mut in_mod = false;
    let mut depth = 0i32;
    let target = format!(".ModGame '{mod_game}'");
    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if !in_mod {
            if line.eq_ignore_ascii_case(&target) {
                in_mod = true;
                depth = 0;
            }
            continue;
        }
        if line.starts_with('(') {
            depth += 1;
            continue;
        }
        if line.starts_with(')') {
            depth -= 1;
            if depth <= 0 {
                break;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if let Ok(iv) = val.parse::<i32>() {
                match key {
                    "w_pistol_damage" => out.damages[0] = iv,
                    "w_pistol_kick" => out.kicks[0] = iv,
                    "w_pistol_hspread" if iv >= 0 => out.pistol_hspread = iv,
                    "w_pistol_vspread" if iv >= 0 => out.pistol_vspread = iv,
                    "w_machinegun_damage" => out.damages[1] = iv,
                    "w_machinegun_kick" => out.kicks[1] = iv,
                    "w_machinegun_hspread" if iv >= 0 => out.machinegun_hspread = iv,
                    "w_machinegun_vspread" if iv >= 0 => out.machinegun_vspread = iv,
                    "w_shotgun_damage" => out.damages[2] = iv,
                    "w_shotgun_kick" => out.kicks[2] = iv,
                    "w_shotgun_nlead" if iv > 0 => out.shotgun_pellets = iv as usize,
                    "w_shotgun_hspread" if iv >= 0 => out.shotgun_hspread = iv,
                    "w_shotgun_vspread" if iv >= 0 => out.shotgun_vspread = iv,
                    "w_grenade_damage" => out.damages[3] = iv,
                    "w_rifle_damage" => out.damages[4] = iv,
                    "w_rifle_kick" => out.kicks[4] = iv,
                    "w_missile_damage" => out.damages[5] = iv,
                    "w_hyperblaster_damage" => out.damages[6] = iv,
                    "w_hyperblaster_kick" => out.kicks[6] = iv,
                    "w_sonicmaxdamage" => out.damages[8] = iv,
                    "w_sonic_shot_size" if iv > 0 => out.sonic_shot_size = iv,
                    "w_lead_dist_factor" => out.lead_dist_factor = iv,
                    "tct_healthitem_in_tactical" => out.tct_healthitem_in_tactical = iv != 0,
                    _ => {}
                }
            }
            if let Ok(fv) = val.parse::<f32>() {
                match key {
                    "w_grenade_damage_radius" if fv > 0.0 => out.grenade_radius = fv,
                    "w_grenade_speed" if fv > 0.0 => out.grenade_speed = fv,
                    "w_grenade_delay" if fv > 0.0 => out.grenade_delay = fv,
                    "w_grenade_size" if fv > 0.0 => out.grenade_size = fv,
                    "w_missile_damage_radius" if fv > 0.0 => out.missile_radius = fv,
                    "w_missile_speed" if fv > 0.0 => out.missile_speed = fv,
                    "w_missile_size" if fv > 0.0 => out.missile_size = fv,
                    "w_blaster_speed" if fv > 0.0 => out.blaster_speed = fv,
                    "bot_damage_factor" if fv >= 0.0 => out.bot_damage_factor = fv,
                    "w_rifle_delay" if fv > 0.0 => out.rifle_delay = fv,
                    "w_max_lead_dist" if fv > 0.0 => out.max_lead_dist = fv,
                    "w_lead_dist_factor" => out.lead_dist_factor = fv as i32,
                    "w_run_spread" if fv >= 0.0 => out.run_spread = fv,
                    "pl_maxspeed" if fv > 0.0 => out.max_speed = fv,
                    "w_sonic_life_time" if fv > 0.0 => out.sonic_life_time = fv,
                    "w_ssonic_speed" if fv > 0.0 => out.sonic_speed = fv,
                    "w_sonicmaxdamage" if fv >= 0.0 => out.sonic_damage = fv,
                    "w_sonicpreparebuhhhtime" if fv >= 0.0 => out.sonic_prepare_buhhh_time = fv,
                    "w_sonicinitdamageradius" if fv > 0.0 => out.sonic_init_damage_radius = fv,
                    "w_sonicmaxshockwavedamage" if fv >= 0.0 => out.sonic_max_shockwave_damage = fv,
                    "w_sonic_gamma_of_wind" if fv >= 0.0 => out.sonic_gamma_of_wind = fv,
                    "w_sonicdamagecloudradius" if fv > 0.0 => out.sonic_cloud_radius = fv,
                    "w_soniccloudmaxdamage" if fv >= 0.0 => out.sonic_cloud_max_damage = fv,
                    "w_sonicmaxwindspeed" if fv >= 0.0 => out.sonic_max_wind_speed = fv,
                    "w_sonicmaxquakeamplitude" if fv >= 0.0 => out.sonic_max_quake_amplitude = fv,
                    "w_sonicquakewavelength" if fv > 0.0 => out.sonic_quake_wavelength = fv,
                    "w_sonicquake_h_waveamplitude" if fv >= 0.0 => out.sonic_quake_h_wave_amplitude = fv,
                    "tct_critical_piersing" if fv >= 0.0 => out.tct_critical_piersing = fv,
                    "tct_piersing_damage" if fv >= 0.0 => out.tct_piersing_damage = fv,
                    "tct_piersing_factor" if fv >= 0.0 => out.tct_piersing_factor = fv,
                    "tct_drop_of_blood" if fv > 0.0 => out.tct_drop_of_blood = fv,
                    "tct_max_organ_damage" if fv > 0.0 => out.tct_max_organ_damage = fv,
                    "tct_max_organ_piersing" if fv > 0.0 => out.tct_max_organ_piersing = fv,
                    "tct_medipack_power" if fv > 0.0 => out.tct_medipack_power = fv,
                    "tct_medipack_piersing_factor" if fv > 0.0 => out.tct_medipack_piersing_factor = fv,
                    "tct_medipack_damage_factor" if fv >= 0.0 => out.tct_medipack_damage_factor = fv,
                    "tct_knockback_factor" if fv >= 0.0 => out.tct_knockback_factor = fv,
                    "tct_self_radius_damage_factor" if fv >= 0.0 => out.tct_self_radius_damage_factor = fv,
                    "tct_buhhh_kick_factor" if fv >= 0.0 => out.tct_buhhh_kick_factor = fv,
                    "tct_min_leg_damage" if fv >= 0.0 => out.tct_min_leg_damage = fv,
                    "tct_max_leg_damage" if fv > 0.0 => out.tct_max_leg_damage = fv,
                    "tct_min_jump_speed" if fv >= 0.0 => out.tct_min_jump_speed = fv,
                    _ => {}
                }
            }
        }
    }
    out
}

#[test]
pub(super) fn hyperblaster_uses_arcade_damage_and_default_projectile_speed() {
    let weapon = WEAPONS[6];
    assert_eq!(weapon.damage, 17);
    assert_eq!(weapon.projectile_speed, 1400.0);
    assert_eq!(weapon.ammo_per_shot, 1);
    assert_eq!(weapon.projectile_gravity, 0.0);
    assert!(weapon.is_projectile);
}

pub(crate) fn shotgun_cycle_times(frame_time: f32) -> (f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let fire_end = 15.0 * frame_time;
    // The timing field is changed after dispatch, so the first already
    // scheduled frame retains its original duration.
    (fire_end, fire_end + frame_time + 44.0 * frame_time * 0.8)
}

pub(crate) fn grenade_cycle_times(frame_time: f32) -> (f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    (10.0 * frame_time, 27.0 * frame_time)
}

pub(crate) fn hyperblaster_startup_duration(frame_time: f32) -> f32 {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    10.0 * frame_time
}

// Approximate the original 59..61 post-fire action: the callback scales the
// frame duration after dispatch, leaving the first scheduled frame unchanged.
pub(crate) fn rifle_cycle_times_with_delay(frame_time: f32, rifle_delay: f32) -> (f32, f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let delay = if rifle_delay.is_finite() && rifle_delay > 0.0 { rifle_delay } else { 2.12 };
    let fire_end = 5.0 * frame_time;
    let slow_frame_start = fire_end + frame_time;
    (fire_end, slow_frame_start, slow_frame_start + frame_time * 30.0 * delay)
}

pub(crate) fn rifle_cycle_times(frame_time: f32) -> (f32, f32, f32) {
    rifle_cycle_times_with_delay(frame_time, 2.12)
}

/// `(fire_event_time, fly_sound_time, cycle_end)` for `ThinkWeaponSupersonic` (`0x1011daa0`):
/// dispatches `20..60` (40 steps) then doubles `flFrame_time` after dispatch, so the first step
/// (`20 -> 21`) uses `1 * ft` and the remaining 39 steps (`21 -> 60`) use `2 * ft`.
pub(crate) fn sonic_cycle_times(frame_time: f32) -> (f32, f32, f32) {
    let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    (23.0 * ft, 29.0 * ft, 79.0 * ft)
}

/// `(holster_first, holster_last, draw_first, draw_last)` from `ShineEng.dll` viewmodel
/// descriptors (`0x10190808..0x10191058`). Sparse tracks hold their last
/// key; the action clock still runs through the descriptor's final interval.
/// Note: MachineGun (`1`) plays both holster (`100..88`) and draw (`88..58`) in reverse
/// (`0x20000000` flag in `StartSmdAnimationActionWithFrameRanges`), and scales draw
/// `flFrame_time *= 1.5` after dispatch.
pub fn weapon_switch_frames(weapon: usize) -> (u16, u16, u16, u16) {
    match weapon {
        0 => (230, 255, 255, 340),
        1 => (100, 88, 88, 58),
        2 => (120, 130, 140, 150),
        3 => (30, 50, 50, 101),
        4 => (30, 40, 42, 60),
        5 => (75, 100, 100, 126),
        6 => (200, 230, 230, 261),
        7 => (60, 80, 80, 100),
        8 => (60, 80, 80, 101),
        _ => (50, 50, 50, 50),
    }
}

/// Total duration in seconds for a weapon's holster (`is_draw = false`) or draw (`is_draw = true`)
/// animation, matching `ShineEng.dll` (`ThinkWeapon*`) + `RendOGL.dll` reverse/post-dispatch scaling.
pub fn weapon_switch_duration(weapon: usize, is_draw: bool, frame_time: f32) -> f32 {
    let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let (hf, hl, df, dl) = weapon_switch_frames(weapon);
    let (first, last) = if is_draw { (df, dl) } else { (hf, hl) };
    let steps = first.abs_diff(last) as f32;
    if steps <= 0.0 {
        return 0.0;
    }
    if weapon == 1 && is_draw {
        // ThinkWeaponMachineGun (0x1011c0e0) multiplies flFrame_time by 1.5 after dispatch.
        ft + (steps - 1.0) * (ft * 1.5)
    } else {
        steps * ft
    }
}

/// All 63 lowercase OG `ShineEng.dll` cvar names backed directly by [`WeaponRulesOverrides`].
pub const WEAPON_RULE_CVAR_NAMES: &[&str] = &[
    "bot_damage_factor",
    "pl_maxspeed",
    "tct_buhhh_kick_factor",
    "tct_critical_piersing",
    "tct_drop_of_blood",
    "tct_healthitem_in_tactical",
    "tct_knockback_factor",
    "tct_max_leg_damage",
    "tct_max_organ_damage",
    "tct_max_organ_piersing",
    "tct_medipack_damage_factor",
    "tct_medipack_piersing_factor",
    "tct_medipack_power",
    "tct_min_jump_speed",
    "tct_min_leg_damage",
    "tct_piersing_damage",
    "tct_piersing_factor",
    "tct_self_radius_damage_factor",
    "w_blaster_speed",
    "w_grenade_damage",
    "w_grenade_damage_radius",
    "w_grenade_delay",
    "w_grenade_size",
    "w_grenade_speed",
    "w_hyperblaster_damage",
    "w_hyperblaster_kick",
    "w_lead_dist_factor",
    "w_machinegun_damage",
    "w_machinegun_hspread",
    "w_machinegun_kick",
    "w_machinegun_vspread",
    "w_max_lead_dist",
    "w_missile_damage",
    "w_missile_damage_radius",
    "w_missile_size",
    "w_missile_speed",
    "w_pistol_damage",
    "w_pistol_hspread",
    "w_pistol_kick",
    "w_pistol_vspread",
    "w_rifle_damage",
    "w_rifle_delay",
    "w_rifle_kick",
    "w_run_spread",
    "w_shotgun_damage",
    "w_shotgun_hspread",
    "w_shotgun_kick",
    "w_shotgun_nlead",
    "w_shotgun_vspread",
    "w_sonic_gamma_of_wind",
    "w_sonic_life_time",
    "w_sonic_shot_size",
    "w_soniccloudmaxdamage",
    "w_sonicdamagecloudradius",
    "w_sonicinitdamageradius",
    "w_sonicmaxdamage",
    "w_sonicmaxquakeamplitude",
    "w_sonicmaxshockwavedamage",
    "w_sonicmaxwindspeed",
    "w_sonicpreparebuhhhtime",
    "w_sonicquake_h_waveamplitude",
    "w_sonicquakewavelength",
    "w_ssonic_speed",
];

impl WeaponRulesOverrides {
    /// Returns `(canonical_og_name, current_value, og_default)` for a cvar backed by
    /// `WeaponRulesOverrides`, matching defaults in `decomp/src/ShineEng/cvar_defs.cpp`.
    pub fn query_cvar(&self, name: &str) -> Option<(&'static str, String, &'static str)> {
        let lower = name.to_ascii_lowercase();
        let (canonical, value, default) = match lower.as_str() {
            // Pistol
            "w_pistol_damage" => ("w_pistol_damage", self.damages[0].to_string(), "8"),
            "w_pistol_kick" => ("w_pistol_kick", self.kicks[0].to_string(), "8"),
            "w_pistol_hspread" => ("w_pistol_hspread", self.pistol_hspread.to_string(), "600"),
            "w_pistol_vspread" => ("w_pistol_vspread", self.pistol_vspread.to_string(), "600"),
            // Machinegun
            "w_machinegun_damage" => ("w_machinegun_damage", self.damages[1].to_string(), "8"),
            "w_machinegun_kick" => ("w_machinegun_kick", self.kicks[1].to_string(), "8"),
            "w_machinegun_hspread" => ("w_machinegun_hspread", self.machinegun_hspread.to_string(), "350"),
            "w_machinegun_vspread" => ("w_machinegun_vspread", self.machinegun_vspread.to_string(), "350"),
            // Shotgun
            "w_shotgun_damage" => ("w_shotgun_damage", self.damages[2].to_string(), "6"),
            "w_shotgun_kick" => ("w_shotgun_kick", self.kicks[2].to_string(), "8"),
            "w_shotgun_nlead" => ("w_shotgun_nlead", self.shotgun_pellets.to_string(), "12"),
            "w_shotgun_hspread" => ("w_shotgun_hspread", self.shotgun_hspread.to_string(), "500"),
            "w_shotgun_vspread" => ("w_shotgun_vspread", self.shotgun_vspread.to_string(), "500"),
            // Grenade
            "w_grenade_damage" => ("w_grenade_damage", self.damages[3].to_string(), "120"),
            "w_grenade_damage_radius" => ("w_grenade_damage_radius", self.grenade_radius.to_string(), "120"),
            "w_grenade_delay" => ("w_grenade_delay", self.grenade_delay.to_string(), "2.2"),
            "w_grenade_size" => ("w_grenade_size", self.grenade_size.to_string(), "8"),
            "w_grenade_speed" => ("w_grenade_speed", self.grenade_speed.to_string(), "700"),
            // Rifle
            "w_rifle_damage" => ("w_rifle_damage", self.damages[4].to_string(), "65"),
            "w_rifle_kick" => ("w_rifle_kick", self.kicks[4].to_string(), "20"),
            "w_rifle_delay" => ("w_rifle_delay", self.rifle_delay.to_string(), "2.12"),
            // Missile
            "w_missile_damage" => ("w_missile_damage", self.damages[5].to_string(), "90"),
            "w_missile_damage_radius" => ("w_missile_damage_radius", self.missile_radius.to_string(), "120"),
            "w_missile_size" => ("w_missile_size", self.missile_size.to_string(), "4"),
            "w_missile_speed" => ("w_missile_speed", self.missile_speed.to_string(), "950"),
            // Hyperblaster
            "w_blaster_speed" => ("w_blaster_speed", self.blaster_speed.to_string(), "1400"),
            "w_hyperblaster_damage" => ("w_hyperblaster_damage", self.damages[6].to_string(), "8"),
            "w_hyperblaster_kick" => ("w_hyperblaster_kick", self.kicks[6].to_string(), "4"),
            // Bot damage factor
            "bot_damage_factor" => ("bot_damage_factor", self.bot_damage_factor.to_string(), "1"),
            // Sonic
            "w_sonicmaxdamage" => ("w_sonicmaxdamage", self.sonic_damage.to_string(), "20"),
            "w_sonic_shot_size" => ("w_sonic_shot_size", self.sonic_shot_size.to_string(), "20"),
            "w_ssonic_speed" => ("w_ssonic_speed", self.sonic_speed.to_string(), "500"),
            "w_sonic_life_time" => ("w_sonic_life_time", self.sonic_life_time.to_string(), "3"),
            "w_sonicpreparebuhhhtime" => ("w_sonicpreparebuhhhtime", self.sonic_prepare_buhhh_time.to_string(), "0.7"),
            "w_sonicinitdamageradius" => ("w_sonicinitdamageradius", self.sonic_init_damage_radius.to_string(), "256"),
            "w_sonicmaxshockwavedamage" => ("w_sonicmaxshockwavedamage", self.sonic_max_shockwave_damage.to_string(), "150"),
            "w_sonic_gamma_of_wind" => ("w_sonic_gamma_of_wind", self.sonic_gamma_of_wind.to_string(), "0.95"),
            "w_sonicdamagecloudradius" => ("w_sonicdamagecloudradius", self.sonic_cloud_radius.to_string(), "160"),
            "w_soniccloudmaxdamage" => ("w_soniccloudmaxdamage", self.sonic_cloud_max_damage.to_string(), "50"),
            "w_sonicmaxwindspeed" => ("w_sonicmaxwindspeed", self.sonic_max_wind_speed.to_string(), "2000"),
            "w_sonicmaxquakeamplitude" => ("w_sonicmaxquakeamplitude", self.sonic_max_quake_amplitude.to_string(), "500"),
            "w_sonicquakewavelength" => ("w_sonicquakewavelength", self.sonic_quake_wavelength.to_string(), "256"),
            "w_sonicquake_h_waveamplitude" => ("w_sonicquake_h_waveamplitude", self.sonic_quake_h_wave_amplitude.to_string(), "0.8"),
            // Spread / lead / speed
            "w_max_lead_dist" => ("w_max_lead_dist", self.max_lead_dist.to_string(), "1800"),
            "w_lead_dist_factor" => ("w_lead_dist_factor", self.lead_dist_factor.to_string(), "2"),
            "w_run_spread" => ("w_run_spread", self.run_spread.to_string(), "0"),
            "pl_maxspeed" => ("pl_maxspeed", self.max_speed.to_string(), "320"),
            // Tactical
            "tct_critical_piersing" => ("tct_critical_piersing", self.tct_critical_piersing.to_string(), "20"),
            "tct_piersing_damage" => ("tct_piersing_damage", self.tct_piersing_damage.to_string(), "1"),
            "tct_piersing_factor" => ("tct_piersing_factor", self.tct_piersing_factor.to_string(), "0.03"),
            "tct_drop_of_blood" => ("tct_drop_of_blood", self.tct_drop_of_blood.to_string(), "1"),
            "tct_max_organ_damage" => ("tct_max_organ_damage", self.tct_max_organ_damage.to_string(), "100"),
            "tct_max_organ_piersing" => ("tct_max_organ_piersing", self.tct_max_organ_piersing.to_string(), "100"),
            "tct_medipack_power" => ("tct_medipack_power", self.tct_medipack_power.to_string(), "100"),
            "tct_medipack_piersing_factor" => ("tct_medipack_piersing_factor", self.tct_medipack_piersing_factor.to_string(), "0.1"),
            "tct_medipack_damage_factor" => ("tct_medipack_damage_factor", self.tct_medipack_damage_factor.to_string(), "0.2"),
            "tct_min_leg_damage" => ("tct_min_leg_damage", self.tct_min_leg_damage.to_string(), "30"),
            "tct_max_leg_damage" => ("tct_max_leg_damage", self.tct_max_leg_damage.to_string(), "100"),
            "tct_min_jump_speed" => ("tct_min_jump_speed", self.tct_min_jump_speed.to_string(), "120"),
            "tct_healthitem_in_tactical" => ("tct_healthitem_in_tactical", i32::from(self.tct_healthitem_in_tactical).to_string(), "0"),
            "tct_knockback_factor" => ("tct_knockback_factor", self.tct_knockback_factor.to_string(), "1.0"),
            "tct_self_radius_damage_factor" => ("tct_self_radius_damage_factor", self.tct_self_radius_damage_factor.to_string(), "0.5"),
            "tct_buhhh_kick_factor" => ("tct_buhhh_kick_factor", self.tct_buhhh_kick_factor.to_string(), "0.5"),
            _ => return None,
        };
        Some((canonical, value, default))
    }

    /// Updates a cvar backed by `WeaponRulesOverrides`. Returns `None` if `name` is unknown,
    /// `Some(Ok((canonical, value)))` on success, or `Some(Err(usage))` on invalid input.
    pub fn set_cvar(&mut self, name: &str, raw: &str) -> Option<Result<(&'static str, String), &'static str>> {
        let lower = name.to_ascii_lowercase();
        let trimmed = raw.trim();
        let parse_i32_any = || trimmed.parse::<i32>().ok();
        let parse_i32_nonneg = || trimmed.parse::<i32>().ok().filter(|&v| v >= 0);
        let parse_i32_pos = || trimmed.parse::<i32>().ok().filter(|&v| v > 0);
        let parse_f32_nonneg = || trimmed.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0);
        let parse_f32_pos = || trimmed.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0);

        macro_rules! set_i32 {
            ($canonical:expr, $field:expr, $parser:expr, $usage:expr) => {{
                match $parser() {
                    Some(v) => {
                        $field = v;
                        return Some(Ok(($canonical, v.to_string())));
                    }
                    None => return Some(Err($usage)),
                }
            }};
        }
        macro_rules! set_f32 {
            ($canonical:expr, $field:expr, $parser:expr, $usage:expr) => {{
                match $parser() {
                    Some(v) => {
                        $field = v;
                        return Some(Ok(($canonical, v.to_string())));
                    }
                    None => return Some(Err($usage)),
                }
            }};
        }

        match lower.as_str() {
            // Pistol
            "w_pistol_damage" => set_i32!("w_pistol_damage", self.damages[0], parse_i32_nonneg, "Usage: w_pistol_damage <int >= 0>"),
            "w_pistol_kick" => set_i32!("w_pistol_kick", self.kicks[0], parse_i32_any, "Usage: w_pistol_kick <int>"),
            "w_pistol_hspread" => set_i32!("w_pistol_hspread", self.pistol_hspread, parse_i32_nonneg, "Usage: w_pistol_hspread <int >= 0>"),
            "w_pistol_vspread" => set_i32!("w_pistol_vspread", self.pistol_vspread, parse_i32_nonneg, "Usage: w_pistol_vspread <int >= 0>"),
            // Machinegun
            "w_machinegun_damage" => set_i32!("w_machinegun_damage", self.damages[1], parse_i32_nonneg, "Usage: w_machinegun_damage <int >= 0>"),
            "w_machinegun_kick" => set_i32!("w_machinegun_kick", self.kicks[1], parse_i32_any, "Usage: w_machinegun_kick <int>"),
            "w_machinegun_hspread" => set_i32!("w_machinegun_hspread", self.machinegun_hspread, parse_i32_nonneg, "Usage: w_machinegun_hspread <int >= 0>"),
            "w_machinegun_vspread" => set_i32!("w_machinegun_vspread", self.machinegun_vspread, parse_i32_nonneg, "Usage: w_machinegun_vspread <int >= 0>"),
            // Shotgun
            "w_shotgun_damage" => set_i32!("w_shotgun_damage", self.damages[2], parse_i32_nonneg, "Usage: w_shotgun_damage <int >= 0>"),
            "w_shotgun_kick" => set_i32!("w_shotgun_kick", self.kicks[2], parse_i32_any, "Usage: w_shotgun_kick <int>"),
            "w_shotgun_nlead" => match parse_i32_pos() {
                Some(v) => {
                    self.shotgun_pellets = v as usize;
                    Some(Ok(("w_shotgun_nlead", v.to_string())))
                }
                None => Some(Err("Usage: w_shotgun_nlead <int > 0>")),
            },
            "w_shotgun_hspread" => set_i32!("w_shotgun_hspread", self.shotgun_hspread, parse_i32_nonneg, "Usage: w_shotgun_hspread <int >= 0>"),
            "w_shotgun_vspread" => set_i32!("w_shotgun_vspread", self.shotgun_vspread, parse_i32_nonneg, "Usage: w_shotgun_vspread <int >= 0>"),
            // Grenade
            "w_grenade_damage" => set_i32!("w_grenade_damage", self.damages[3], parse_i32_nonneg, "Usage: w_grenade_damage <int >= 0>"),
            "w_grenade_damage_radius" => set_f32!("w_grenade_damage_radius", self.grenade_radius, parse_f32_pos, "Usage: w_grenade_damage_radius <float > 0>"),
            "w_grenade_delay" => set_f32!("w_grenade_delay", self.grenade_delay, parse_f32_pos, "Usage: w_grenade_delay <float > 0>"),
            "w_grenade_size" => set_f32!("w_grenade_size", self.grenade_size, parse_f32_pos, "Usage: w_grenade_size <float > 0>"),
            "w_grenade_speed" => set_f32!("w_grenade_speed", self.grenade_speed, parse_f32_pos, "Usage: w_grenade_speed <float > 0>"),
            // Rifle
            "w_rifle_damage" => set_i32!("w_rifle_damage", self.damages[4], parse_i32_nonneg, "Usage: w_rifle_damage <int >= 0>"),
            "w_rifle_kick" => set_i32!("w_rifle_kick", self.kicks[4], parse_i32_any, "Usage: w_rifle_kick <int>"),
            "w_rifle_delay" => set_f32!("w_rifle_delay", self.rifle_delay, parse_f32_pos, "Usage: w_rifle_delay <float > 0>"),
            // Missile
            "w_missile_damage" => set_i32!("w_missile_damage", self.damages[5], parse_i32_nonneg, "Usage: w_missile_damage <int >= 0>"),
            "w_missile_damage_radius" => set_f32!("w_missile_damage_radius", self.missile_radius, parse_f32_pos, "Usage: w_missile_damage_radius <float > 0>"),
            "w_missile_size" => set_f32!("w_missile_size", self.missile_size, parse_f32_pos, "Usage: w_missile_size <float > 0>"),
            "w_missile_speed" => set_f32!("w_missile_speed", self.missile_speed, parse_f32_pos, "Usage: w_missile_speed <float > 0>"),
            // Hyperblaster
            "w_blaster_speed" => set_f32!("w_blaster_speed", self.blaster_speed, parse_f32_pos, "Usage: w_blaster_speed <float > 0>"),
            "w_hyperblaster_damage" => set_i32!("w_hyperblaster_damage", self.damages[6], parse_i32_nonneg, "Usage: w_hyperblaster_damage <int >= 0>"),
            "w_hyperblaster_kick" => set_i32!("w_hyperblaster_kick", self.kicks[6], parse_i32_any, "Usage: w_hyperblaster_kick <int>"),
            // Bot damage factor
            "bot_damage_factor" => set_f32!("bot_damage_factor", self.bot_damage_factor, parse_f32_nonneg, "Usage: bot_damage_factor <float >= 0>"),
            // Sonic
            "w_sonicmaxdamage" => match parse_f32_nonneg() {
                Some(v) => {
                    self.sonic_damage = v;
                    self.damages[8] = v.round() as i32;
                    Some(Ok(("w_sonicmaxdamage", v.to_string())))
                }
                None => Some(Err("Usage: w_sonicmaxdamage <float >= 0>")),
            },
            "w_sonic_shot_size" => set_i32!("w_sonic_shot_size", self.sonic_shot_size, parse_i32_pos, "Usage: w_sonic_shot_size <int > 0>"),
            "w_ssonic_speed" => set_f32!("w_ssonic_speed", self.sonic_speed, parse_f32_pos, "Usage: w_ssonic_speed <float > 0>"),
            "w_sonic_life_time" => set_f32!("w_sonic_life_time", self.sonic_life_time, parse_f32_pos, "Usage: w_sonic_life_time <float > 0>"),
            "w_sonicpreparebuhhhtime" => set_f32!("w_sonicpreparebuhhhtime", self.sonic_prepare_buhhh_time, parse_f32_nonneg, "Usage: w_sonicpreparebuhhhtime <float >= 0>"),
            "w_sonicinitdamageradius" => set_f32!("w_sonicinitdamageradius", self.sonic_init_damage_radius, parse_f32_pos, "Usage: w_sonicinitdamageradius <float > 0>"),
            "w_sonicmaxshockwavedamage" => set_f32!("w_sonicmaxshockwavedamage", self.sonic_max_shockwave_damage, parse_f32_nonneg, "Usage: w_sonicmaxshockwavedamage <float >= 0>"),
            "w_sonic_gamma_of_wind" => set_f32!("w_sonic_gamma_of_wind", self.sonic_gamma_of_wind, parse_f32_nonneg, "Usage: w_sonic_gamma_of_wind <float >= 0>"),
            "w_sonicdamagecloudradius" => set_f32!("w_sonicdamagecloudradius", self.sonic_cloud_radius, parse_f32_pos, "Usage: w_sonicdamagecloudradius <float > 0>"),
            "w_soniccloudmaxdamage" => set_f32!("w_soniccloudmaxdamage", self.sonic_cloud_max_damage, parse_f32_nonneg, "Usage: w_soniccloudmaxdamage <float >= 0>"),
            "w_sonicmaxwindspeed" => set_f32!("w_sonicmaxwindspeed", self.sonic_max_wind_speed, parse_f32_nonneg, "Usage: w_sonicmaxwindspeed <float >= 0>"),
            "w_sonicmaxquakeamplitude" => set_f32!("w_sonicmaxquakeamplitude", self.sonic_max_quake_amplitude, parse_f32_nonneg, "Usage: w_sonicmaxquakeamplitude <float >= 0>"),
            "w_sonicquakewavelength" => set_f32!("w_sonicquakewavelength", self.sonic_quake_wavelength, parse_f32_pos, "Usage: w_sonicquakewavelength <float > 0>"),
            "w_sonicquake_h_waveamplitude" => set_f32!("w_sonicquake_h_waveamplitude", self.sonic_quake_h_wave_amplitude, parse_f32_nonneg, "Usage: w_sonicquake_h_waveamplitude <float >= 0>"),
            // Spread / lead / speed
            "w_max_lead_dist" => set_f32!("w_max_lead_dist", self.max_lead_dist, parse_f32_pos, "Usage: w_max_lead_dist <float > 0>"),
            "w_lead_dist_factor" => set_i32!("w_lead_dist_factor", self.lead_dist_factor, parse_i32_any, "Usage: w_lead_dist_factor <int>"),
            "w_run_spread" => set_f32!("w_run_spread", self.run_spread, parse_f32_nonneg, "Usage: w_run_spread <float >= 0>"),
            "pl_maxspeed" => set_f32!("pl_maxspeed", self.max_speed, parse_f32_pos, "Usage: pl_maxspeed <float > 0>"),
            // Tactical
            "tct_critical_piersing" => set_f32!("tct_critical_piersing", self.tct_critical_piersing, parse_f32_nonneg, "Usage: tct_critical_piersing <float >= 0>"),
            "tct_piersing_damage" => set_f32!("tct_piersing_damage", self.tct_piersing_damage, parse_f32_nonneg, "Usage: tct_piersing_damage <float >= 0>"),
            "tct_piersing_factor" => set_f32!("tct_piersing_factor", self.tct_piersing_factor, parse_f32_nonneg, "Usage: tct_piersing_factor <float >= 0>"),
            "tct_drop_of_blood" => set_f32!("tct_drop_of_blood", self.tct_drop_of_blood, parse_f32_pos, "Usage: tct_drop_of_blood <float > 0>"),
            "tct_max_organ_damage" => set_f32!("tct_max_organ_damage", self.tct_max_organ_damage, parse_f32_pos, "Usage: tct_max_organ_damage <float > 0>"),
            "tct_max_organ_piersing" => set_f32!("tct_max_organ_piersing", self.tct_max_organ_piersing, parse_f32_pos, "Usage: tct_max_organ_piersing <float > 0>"),
            "tct_medipack_power" => set_f32!("tct_medipack_power", self.tct_medipack_power, parse_f32_pos, "Usage: tct_medipack_power <float > 0>"),
            "tct_medipack_piersing_factor" => set_f32!("tct_medipack_piersing_factor", self.tct_medipack_piersing_factor, parse_f32_nonneg, "Usage: tct_medipack_piersing_factor <float >= 0>"),
            "tct_medipack_damage_factor" => set_f32!("tct_medipack_damage_factor", self.tct_medipack_damage_factor, parse_f32_nonneg, "Usage: tct_medipack_damage_factor <float >= 0>"),
            "tct_min_leg_damage" => set_f32!("tct_min_leg_damage", self.tct_min_leg_damage, parse_f32_nonneg, "Usage: tct_min_leg_damage <float >= 0>"),
            "tct_max_leg_damage" => set_f32!("tct_max_leg_damage", self.tct_max_leg_damage, parse_f32_pos, "Usage: tct_max_leg_damage <float > 0>"),
            "tct_min_jump_speed" => set_f32!("tct_min_jump_speed", self.tct_min_jump_speed, parse_f32_nonneg, "Usage: tct_min_jump_speed <float >= 0>"),
            "tct_healthitem_in_tactical" => match parse_i32_any() {
                Some(v) => {
                    let on = v != 0;
                    self.tct_healthitem_in_tactical = on;
                    Some(Ok(("tct_healthitem_in_tactical", i32::from(on).to_string())))
                }
                None => Some(Err("Usage: tct_healthitem_in_tactical <0|1>")),
            },
            "tct_knockback_factor" => set_f32!("tct_knockback_factor", self.tct_knockback_factor, parse_f32_nonneg, "Usage: tct_knockback_factor <float >= 0>"),
            "tct_self_radius_damage_factor" => set_f32!("tct_self_radius_damage_factor", self.tct_self_radius_damage_factor, parse_f32_nonneg, "Usage: tct_self_radius_damage_factor <float >= 0>"),
            "tct_buhhh_kick_factor" => set_f32!("tct_buhhh_kick_factor", self.tct_buhhh_kick_factor, parse_f32_nonneg, "Usage: tct_buhhh_kick_factor <float >= 0>"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod cvar_tests {
    use super::*;

    #[test]
    fn all_weapon_rule_cvar_names_are_queryable_and_settable() {
        assert_eq!(WEAPON_RULE_CVAR_NAMES.len(), 63);
        let mut seen = std::collections::BTreeSet::new();
        for &name in WEAPON_RULE_CVAR_NAMES {
            assert!(seen.insert(name), "duplicate weapon rule cvar {name}");
            let mut rules = WeaponRulesOverrides::default();
            let (canonical, cur, _default) = rules
                .query_cvar(name)
                .unwrap_or_else(|| panic!("query_cvar missing {name}"));
            assert!(canonical.eq_ignore_ascii_case(name), "canonical mismatch for {name}: {canonical}");
            let upper = name.to_ascii_uppercase();
            assert!(rules.query_cvar(&upper).is_some(), "case-insensitive query failed for {name}");
            let set_res = rules
                .set_cvar(name, "1")
                .unwrap_or_else(|| panic!("set_cvar missing {name}"));
            assert!(set_res.is_ok(), "set_cvar {name} 1 failed: {set_res:?}");
            // Invalid values must return Err without mutating.
            let after_one = rules.query_cvar(name).unwrap().1;
            for bad in ["NaN", "-5", "abc"] {
                if matches!(name, "w_pistol_kick" | "w_machinegun_kick" | "w_shotgun_kick" | "w_rifle_kick" | "w_hyperblaster_kick" | "w_lead_dist_factor" | "tct_healthitem_in_tactical") && bad == "-5" {
                    continue;
                }
                assert!(
                    rules.set_cvar(name, bad).unwrap().is_err(),
                    "expected Err for {name} = {bad}, got Ok"
                );
                assert_eq!(rules.query_cvar(name).unwrap().1, after_one, "{name} mutated on {bad}");
            }
            let _ = cur;
        }
    }

    #[test]
    fn sonic_damage_updates_both_fields_and_defaults_match_og() {
        let mut rules = WeaponRulesOverrides::default();
        assert_eq!(rules.query_cvar("w_pistol_damage").unwrap().2, "8");
        assert_eq!(rules.query_cvar("w_shotgun_nlead").unwrap().2, "12");
        assert_eq!(rules.query_cvar("tct_medipack_power").unwrap().2, "100");
        assert_eq!(rules.query_cvar("pl_maxspeed").unwrap().2, "320");
        assert_eq!(rules.query_cvar("w_blaster_speed").unwrap().2, "1400");
        assert_eq!(rules.query_cvar("w_grenade_speed").unwrap().2, "700");
        assert_eq!(rules.query_cvar("w_grenade_delay").unwrap().2, "2.2");
        assert_eq!(rules.query_cvar("w_grenade_size").unwrap().2, "8");
        assert_eq!(rules.query_cvar("w_missile_speed").unwrap().2, "950");
        assert_eq!(rules.query_cvar("w_missile_size").unwrap().2, "4");
        assert_eq!(rules.query_cvar("bot_damage_factor").unwrap().2, "1");
        assert_eq!(rules.set_cvar("w_sonicmaxdamage", "42.6").unwrap(), Ok(("w_sonicmaxdamage", "42.6".to_string())));
        assert_eq!(rules.sonic_damage, 42.6);
        assert_eq!(rules.damages[8], 43);
    }
}


