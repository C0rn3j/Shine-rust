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
    WeaponDef { name: "Grenade Launcher", hand_smd: "hands/glauncher.smd", fire_interval: 0.891, damage: 90, is_projectile: true, projectile_speed: 720.0, projectile_gravity: 800.0, ammo_per_shot: 1, color: [0.35, 0.95, 0.35] },
    WeaponDef { name: "Rifle", hand_smd: "hands/rifle.smd", fire_interval: 2.2968, damage: 100, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.35, 0.85, 1.0] },
    WeaponDef { name: "Rocket Launcher", hand_smd: "hands/rlauncher.smd", fire_interval: 0.660, damage: 110, is_projectile: true, projectile_speed: 1050.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [1.0, 0.35, 0.15] },
    // Default Arcade profile damage and DLL-default w_blaster_speed. Native
    // does not yet load rules/config overrides or Tactical weapon damage.
    WeaponDef { name: "HyperBlaster", hand_smd: "hands/hyperblaster.smd", fire_interval: 0.099, damage: 17, is_projectile: true, projectile_speed: 1400.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.25, 0.65, 1.0] },
    WeaponDef { name: "Elektra", hand_smd: "hands/elektra.smd", fire_interval: 0.033, damage: 7, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.65, 0.85, 1.0] },
    WeaponDef { name: "Sonic", hand_smd: "hands/supersonic.smd", fire_interval: 2.640, damage: 140, is_projectile: true, projectile_speed: 500.0, projectile_gravity: 0.0, ammo_per_shot: 100, color: [0.95, 0.35, 1.0] },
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
    pub sonic_shot_size: i32,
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
            sonic_shot_size: 100,
            sonic_life_time: 3.0,
            sonic_prepare_buhhh_time: 0.7,
            sonic_init_damage_radius: 256.0,
            sonic_max_shockwave_damage: 150.0,
            sonic_gamma_of_wind: 0.95,
            sonic_cloud_radius: 150.0,
            sonic_cloud_max_damage: 120.0,
            sonic_max_wind_speed: 1000.0,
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
            tct_buhhh_kick_factor: 1.0,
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
    let mut dps = 0.0f32;
    for &b in bleed {
        let val = f32::from(b);
        if val > rules.tct_critical_piersing {
            dps += (val - rules.tct_critical_piersing) * rules.tct_piersing_factor + rules.tct_piersing_damage;
        }
    }
    dps
}

/// Packs `nOrgan_state` bitfield matching `CEntity::GetEntityInventoryItemFlags` (`0x1005c320`).
/// Bits `0..2` torso, `3..5` arms, `6..8` legs, `9..11` head; bit `14` (`0x4000`) auto-heal active.
pub fn tactical_organ_state_bits(
    organ_damage: [i16; 4],
    organ_bleed: [i8; 4],
    critical_piercing: f32,
    auto_heal_active: bool,
) -> u32 {
    let mut flags = if auto_heal_active { 0x4000u32 } else { 0 };
    for i in 0..4 {
        let dmg = organ_damage[i];
        let mut region = if dmg >= 50 { 2 } else if dmg >= 15 { 1 } else { 0 };
        if f32::from(organ_bleed[i]) > critical_piercing {
            region |= 4;
        }
        flags |= region << (i * 3);
    }
    flags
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
    let yr = yaw_deg.to_radians();
    let pr = pitch_deg.to_radians();
    let fwd = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
    let right = [yr.cos(), yr.sin(), 0.0];
    let f_dot = fwd[0] * dir[0] + fwd[1] * dir[1] + fwd[2] * dir[2];
    let r_dot = right[0] * dir[0] + right[1] * dir[1] + right[2] * dir[2];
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
        let abs = (dmg_f * 0.7).min(armor_f) as i32;
        let used = (dmg_f * 0.7 - 2.0).max(0.0);
        (abs, used)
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

    if total_bleed * pierce_factor > power {
        for b in organ_bleed.iter_mut() {
            let val = f32::from(*b);
            if val > crit_pierce && power > 0.0 {
                let excess = val - crit_pierce;
                let max_clear = power / pierce_factor;
                let cleared = excess.min(max_clear);
                power = (power - cleared * pierce_factor).max(0.0);
                *b = (val - cleared).round().max(0.0) as i8;
            }
        }
    }
    if power > 0.0 {
        for b in organ_bleed.iter_mut() {
            let val = f32::from(*b);
            if val > 0.0 && power > 0.0 {
                let max_clear = power / pierce_factor;
                let cleared = val.min(max_clear);
                power = (power - cleared * pierce_factor).max(0.0);
                *b = (val - cleared).round().max(0.0) as i8;
            }
        }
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
                    "tct_healthitem_in_tactical" => out.tct_healthitem_in_tactical = iv != 0,
                    _ => {}
                }
            }
            if let Ok(fv) = val.parse::<f32>() {
                match key {
                    "w_grenade_damage_radius" if fv > 0.0 => out.grenade_radius = fv,
                    "w_missile_damage_radius" if fv > 0.0 => out.missile_radius = fv,
                    "w_rifle_delay" if fv > 0.0 => out.rifle_delay = fv,
                    "w_sonic_life_time" if fv > 0.0 => out.sonic_life_time = fv,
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


