//! `map_view` test submodule: movement_physics.

use std::collections::HashMap;
use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::*;
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::LitGeometry;

use super::super::*;
use super::super::gl::*;
use super::super::types::*;
use super::super::loader::*;


#[test]
fn tactical_hit_location_and_bleed_rules_match_og() {
    assert_eq!(tactical_hit_location_and_multiplier(10.0, 0.0, PLAYER_EYE_HEIGHT), (2, 0.5));
    assert_eq!(tactical_hit_location_and_multiplier(40.0, 0.0, PLAYER_EYE_HEIGHT), (0, 1.0));
    assert_eq!(tactical_hit_location_and_multiplier(60.0, 0.0, PLAYER_EYE_HEIGHT), (3, 1.4));

    let mut rules = WeaponRulesOverrides::default();
    rules.tactical_mode = true;
    assert_eq!(tactical_bleed_dps(&[20, 0, 0, 0], &rules), 0.0);
    let dps = tactical_bleed_dps(&[40, 0, 0, 0], &rules);
    assert!((dps - 1.4).abs() < 1e-4);

    let scr = b".ModGame 'Tactical'\n(\ntct_critical_piersing = 20\ntct_piersing_damage = 1\ntct_piersing_factor = 0.02\ntct_drop_of_blood = 0.1\n)\n";
    let parsed = parse_weapon_rules_from_script(scr, "Tactical");
    assert!(parsed.tactical_mode);
    assert!((parsed.tct_critical_piersing - 20.0).abs() < 1e-4);
    assert!((parsed.tct_piersing_factor - 0.02).abs() < 1e-4);

    assert!((tactical_jump_speed(270.0, 20, &rules) - 270.0).abs() < 1e-4);
    assert!((tactical_jump_speed(270.0, 65, &rules) - 195.0).abs() < 1e-4);
    assert!((tactical_jump_speed(270.0, 120, &rules) - 120.0).abs() < 1e-4);
    assert_ne!(viewmodel_bob_angles(0.5, 200.0, 1.0, 0), [0.0; 3]);
}

#[test]
fn armor_absorption_and_bot_rocket_jump_match_og() {
    // Arcade armor: absorbs 0.7x damage, consumes (0.7*dmg - 2.0).
    let mut armor = 50;
    let absorbed = apply_armor_absorption(20, &mut armor, false, 0);
    assert_eq!(absorbed, 14);
    assert_eq!(armor, 38);
    // A single armor point still enables the full reduction for this hit.
    let mut last_point = 1;
    assert_eq!(apply_armor_absorption(89, &mut last_point, false, 0), 62);
    assert_eq!(last_point, 0);

    // Tactical torso (loc=0): absorbs 0.75 + armor*0.0005, consumes 0.25*dmg - 1.0.
    let mut armor_tct = 100;
    let abs_torso = apply_armor_absorption(40, &mut armor_tct, true, 0);
    assert_eq!(abs_torso, 32); // 40 * 0.80 = 32
    assert_eq!(armor_tct, 91); // 100 - (10 - 1) = 91

    // Tactical head/limbs (loc=3): absorbs 0.15x, consumes 0.1*dmg - 0.5.
    let mut armor_head = 100;
    let abs_head = apply_armor_absorption(40, &mut armor_head, true, 3);
    assert_eq!(abs_head, 6);
    assert_eq!(armor_head, 96);

    // Bot rocket jump conditions (CheckBotCanRocketJump 0x100e1a30).
    let mut bot = BotActor {
        entity_id: Default::default(),
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300 s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [0.0; 3],
        yaw: 0.0,
        health: 80,
        armor: 50,
        owned_weapons: [true, false, false, false, false, true, false, false, false],
        ammo: [999, 0, 0, 0, 0, 4, 0, 0, 0],
        frags: 0,
        deaths: 0,
        respawn_timer: 0.0,
        velocity: [0.0; 3],
        on_ground: true,
        partial_ground: false,
        knockback_time: 0.,
        landing_time: 0.,
        fire_cooldown: 0.0,
        fire_burst_elapsed: 0.0,
        fire_pause_remaining: 0.0,
        fire_animation_remaining: 0.0,
        aiming: false,
        aim_pitch: 0.0,
        switch_animation_remaining: 0.0,
        reload_sound_timer: None,
        hyperblaster_stop_timer: None,
        active_weapon: 5,
        crouching: false,
        pain_animation_remaining: 0.0,
        anim: PlayerAnimState::default(),
        death_variant: 0,
        death_raw_health: 0,
        pending_voice: None,
        gibbed_now: false,
        gibbed: false,
        drop_weapon_pending: false,
        water_level: 0,
        air_timer: 20.0,
        drown_tick_timer: 0.0,
        underwater_sound_timer: 0.0,
        step_sound_cooldown: 0.0,
        bob_cycle: 0.0,
        pain_voice_cooldown: 0.0,
        client_pain_sound_cooldown: 0.0,
        patrol_index: 0,
        stuck_time: 0.0,
        patrol_target: None,
        patrol_previous: None,
        strafe_side: false,
        deviation: Default::default(),
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        hurt_cooldown: 0.0,
        respawn_button_state: 0,
        hit_location_damage: [0; 4],
        hit_location_bleed: [0; 4],
        bleed_drop_timer: 0.0,
        bleed_accum: 0.0,
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        patrol_turn: 0,
        dom_recent_points: [None; 3],
        dom_recent_cursor: 0,
        dom_active_point: None,
        dom_last_failed_point: None,
        dom_stuck_count: 0,
        last_enemy_pos: None,
        last_enemy_lost_time: 0.0,
        ctf_defend_returning: false,
        ctf_defend_timer: 0.0,
        ctf_carrier_defend_target: None,
        item_states: std::collections::HashMap::new(),
        visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
        active_pickup_target: None,
        find_item_think_timer: 0.0,
        active_nav_path: Vec::new(),
        nav_path_cursor: 0,
        nav_path_target: None,
        walk_recent_clusters: Vec::new(),
        walk_timeout: 0.0,
        combat_target: None,
        combat_target_elapsed: 2.0,
        fighting_pros_target: None,
        ai: Default::default(),
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        medipacks: 0,
    };
    let mut rules = WeaponRulesOverrides::default();
    rules.tct_self_radius_damage_factor = 0.5;
    assert!(bot.can_rocket_jump(5, &rules));
    assert!(!bot.can_rocket_jump(4, &rules));
    rules.tactical_mode = true;
    assert!(!bot.can_rocket_jump(5, &rules));
    rules.tactical_mode = false;
    bot.health = 39;
    assert!(!bot.can_rocket_jump(5, &rules));
}

#[test]
fn respawns_rotate_avoid_occupants_and_respect_teams() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let point = |x| ([x, 0.0, 0.0], x);
    map.bot_spawns = vec![point(0.0), point(100.0), point(200.0)];
    map.team_spawns = [vec![point(300.0), point(400.0)], vec![point(500.0), point(600.0)]];
    assert_eq!(map.choose_spawn(false, Some(b"2"), &[]), point(0.0));
    assert_eq!(map.choose_spawn(false, None, &[[100.0, 0.0, 0.0]]), point(200.0));
    assert_eq!(map.choose_spawn(false, None, &[]), point(0.0));
    assert_eq!(map.choose_spawn(true, Some(b"1"), &[]), point(300.0));
    assert_eq!(map.choose_spawn(true, Some(b"1"), &[]), point(400.0));
    assert_eq!(map.choose_spawn(true, Some(b"2"), &[[500.0, 0.0, 0.0]]), point(600.0));
    assert_eq!(map.choose_spawn(true, Some(b"2"), &[[500.0, 0.0, 0.0], [600.0, 0.0, 0.0]]), point(500.0));
}

#[test]
fn worldspawn_gravity_uses_map_value_and_default() {
    let text = r#"{ "classname" "trigger_gravity" "sv_gravity" "12" }
                  { "SV_GRAVITY" "170" "classname" "WorldSpawn" }"#;
    assert_eq!(worldspawn_gravity(&parse_entities(text)), 170.0);
    assert_eq!(worldspawn_gravity(&parse_entities(r#"{ "classname" "worldspawn" }"#)), 800.0);
    assert_eq!(worldspawn_gravity(&parse_entities(r#"{ "classname" "worldspawn" "sv_gravity" "NaN" }"#)), 800.0);
}

#[test]
fn movement_friction_and_acceleration_preserve_strafe_momentum() {
    let settings = MovementSettings::from_worldspawn(&[]);
    let mut velocity = [320.0, 0.0, 0.0];
    apply_ground_friction(&mut velocity, [0.0, 0.0, 1.0], settings, 0.1);
    assert!((velocity[0] - 128.0).abs() < 0.001);
    accelerate_horizontal(&mut velocity, [0.0, 1.0], 320.0, 2.0, 0.1);
    assert!((velocity[1] - 64.0).abs() < 0.001);
    let mut airborne = [320.0, 0.0, 0.0];
    accelerate_horizontal(&mut airborne, [0.0, 1.0], 320.0, 2.0, 0.1);
    assert!(airborne[0].hypot(airborne[1]) > 320.0);
    accelerate_horizontal(&mut airborne, [1.0, 0.0], 320.0, 2.0, 0.1);
    assert_eq!(airborne[0], 320.0);
}

#[test]
fn ground_friction_scales_slope_tangent_but_preserves_normal_velocity() {
    let settings = MovementSettings::from_worldspawn(&[]);
    let normal = [-0.6, 0.0, 0.8];
    let mut velocity = [68.0, 0.0, 76.0]; // tangent [80, 0, 60] plus 20 along normal
    let total_speed = (68.0_f32.powi(2) + 76.0_f32.powi(2)).sqrt();
    let expected_tangent = 100.0 - total_speed * 0.1 * settings.friction;
    apply_ground_friction(&mut velocity, normal, settings, 0.1);
    let along_normal = velocity[0] * normal[0] + velocity[2] * normal[2];
    assert!((along_normal - 20.0).abs() < 0.001, "{velocity:?}");
    assert!((velocity[0] - (-12.0 + expected_tangent * 0.8)).abs() < 0.001);
    assert!((velocity[2] - (16.0 + expected_tangent * 0.6)).abs() < 0.001);
    let mut slow = [-11.6, 0.0, 16.3];
    apply_ground_friction(&mut slow, normal, settings, 0.1);
    assert!((slow[0] + 12.0).abs() < 0.001 && (slow[2] - 16.0).abs() < 0.001);
}

#[test]
fn medipack_tactical_healing_and_buhhh_kick_match_og() {
    let scr = b".ModGame 'Tactical'\n(\ntct_buhhh_kick_factor = 0.5\ntct_medipack_power = 100\ntct_medipack_piersing_factor = 0.1\ntct_medipack_damage_factor = 0.2\n)\n";
    let rules = parse_weapon_rules_from_script(scr, "Tactical");
    assert!((rules.tct_buhhh_kick_factor - 0.5).abs() < 1e-4);

    let mut health = 60;
    let mut organ_dmg = [0, 0, 50, 0];
    let mut organ_bleed = [30, 0, 20, 0];
    apply_medipack_tactical_healing(&mut health, 100, &mut organ_dmg, &mut organ_bleed, &rules);
    // 50 bleed * 0.1 = 5 power -> clears all bleed, 95 power left -> 47.5 HP (capped to 100) + rest heals leg damage.
    assert_eq!(organ_bleed, [0, 0, 0, 0]);
    assert_eq!(health, 100);
    assert_eq!(organ_dmg[2], 0);
}

#[test]
fn worldspawn_movement_settings_override_defaults_case_insensitively() {
    let entities = parse_entities(r#"{ "classname" "worldspawn" "pl_AirAccelerate" "4" "pl_maxairspeed" "100" }"#);
    let settings = MovementSettings::from_worldspawn(&entities);
    assert_eq!(settings.air_acceleration, 4.0);
    assert_eq!(settings.max_air_speed, 100.0);
    assert_eq!(settings.jump_speed, 300.0);
}

#[test]
fn tactical_organ_state_bits_and_sonic_prepare_cvar_match_og() {
    // Torso=20 (lvl 1), Arms=55 (lvl 2 + bleed), Legs=10 (lvl 0 + bleed), Head=0 (lvl 0), auto_heal=true.
    let bits = tactical_organ_state_bits([20, 55, 10, 0], [5, 25, 21, 0], 20.0, true);
    assert_eq!(bits & 0x7, 1);
    assert_eq!((bits >> 3) & 0x7, 2 | 4);
    assert_eq!((bits >> 6) & 0x7, 4);
    assert_eq!((bits >> 9) & 0x7, 0);
    assert_ne!(bits & 0x4000, 0);

    let scr = b".ModGame 'Tactical'\n(\nw_sonicpreparebuhhhtime = 0.7\n)\n";
    let rules = parse_weapon_rules_from_script(scr, "Tactical");
    assert!((rules.sonic_prepare_buhhh_time - 0.7).abs() < 1e-4);
}

#[test]
fn sonic_shockwave_impulse_matches_og() {
    let scr = b".ModGame 'Tactical'\n(\nw_sonicmaxquakeamplitude = 350\nw_sonicquakewavelength = 128\nw_sonicquake_h_waveamplitude = 0.5\nw_sonicmaxwindspeed = 800\n)\n";
    let rules = parse_weapon_rules_from_script(scr, "Tactical");
    assert_eq!(rules.sonic_max_quake_amplitude, 350.0);
    assert_eq!(rules.sonic_quake_wavelength, 128.0);
    assert!((rules.sonic_quake_h_wave_amplitude - 0.5).abs() < 1e-4);
    assert_eq!(rules.sonic_max_wind_speed, 800.0);

    let mut bot = BotActor {
        entity_id: Default::default(),
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300 s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [32.0, 0.0, 0.0],
        yaw: 0.0,
        health: 80,
        armor: 50,
        owned_weapons: [true; 9],
        ammo: [999; 9],
        frags: 0,
        deaths: 0,
        respawn_timer: 0.0,
        velocity: [0.0; 3],
        on_ground: true,
        partial_ground: false,
        knockback_time: 0.,
        landing_time: 0.,
        fire_cooldown: 0.0,
        fire_burst_elapsed: 0.0,
        fire_pause_remaining: 0.0,
        fire_animation_remaining: 0.0,
        aiming: false,
        aim_pitch: 0.0,
        switch_animation_remaining: 0.0,
        reload_sound_timer: None,
        hyperblaster_stop_timer: None,
        active_weapon: 0,
        crouching: false,
        pain_animation_remaining: 0.0,
        anim: PlayerAnimState::default(),
        death_variant: 0,
        death_raw_health: 0,
        pending_voice: None,
        gibbed_now: false,
        gibbed: false,
        drop_weapon_pending: false,
        water_level: 0,
        air_timer: 20.0,
        drown_tick_timer: 0.0,
        underwater_sound_timer: 0.0,
        step_sound_cooldown: 0.0,
        bob_cycle: 0.0,
        pain_voice_cooldown: 0.0,
        client_pain_sound_cooldown: 0.0,
        patrol_index: 0,
        stuck_time: 0.0,
        patrol_target: None,
        patrol_previous: None,
        strafe_side: false,
        deviation: Default::default(),
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        hurt_cooldown: 0.0,
        respawn_button_state: 0,
        hit_location_damage: [0; 4],
        hit_location_bleed: [0; 4],
        bleed_drop_timer: 0.0,
        bleed_accum: 0.0,
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        patrol_turn: 0,
        dom_recent_points: [None; 3],
        dom_recent_cursor: 0,
        dom_active_point: None,
        dom_last_failed_point: None,
        dom_stuck_count: 0,
        last_enemy_pos: None,
        last_enemy_lost_time: 0.0,
        ctf_defend_returning: false,
        ctf_defend_timer: 0.0,
        ctf_carrier_defend_target: None,
        item_states: std::collections::HashMap::new(),
        visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
        active_pickup_target: None,
        find_item_think_timer: 0.0,
        active_nav_path: Vec::new(),
        nav_path_cursor: 0,
        nav_path_target: None,
        walk_recent_clusters: Vec::new(),
        walk_timeout: 0.0,
        combat_target: None,
        combat_target_elapsed: 2.0,
        fighting_pros_target: None,
        ai: Default::default(),
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        medipacks: 0,
    };
    let cloud = super::super::SonicCloud::new([0.;3], None, &rules);
    bot.velocity = cloud.quake(bot.feet, &rules);
    assert_eq!(bot.velocity[2], rules.sonic_damage * (1. - (32_f32 / 256.).powi(2)));
    assert!((bot.velocity[0] + bot.velocity[2]).abs() < 1e-5);
}

#[test]
fn directional_damage_kick_matches_og() {
    // Unknown attacker -> negative pitch kick, zero roll.
    let (p0, r0) = compute_directional_damage_kick(80, 10, None, [0.0; 3], 0.0, 0.0);
    assert_eq!((p0, r0), (-5.0, 0.0));

    // Attacker directly ahead (cam_yaw=0 -> forward is +Y) -> negative pitch kick.
    let (p1, r1) = compute_directional_damage_kick(20, 8, Some([0.0, 100.0, 0.0]), [0.0; 3], 0.0, 0.0);
    assert!((p1 + 8.0).abs() < 1e-4);
    assert!(r1.abs() < 1e-4);
}

#[test]
fn shipped_worldspawn_gravity_values() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let maps = Path::new(&dir).join("Maps");
    for (name, expected) in [("leonova", 170.0), ("enter", 800.0)] {
        let path = find_map_file_ci(&maps, name).unwrap();
        let metadata = SlvMetadata::parse(&std::fs::read(path).unwrap()).unwrap();
        let text = String::from_utf8_lossy(&metadata.objects);
        assert_eq!(worldspawn_gravity(&parse_entities(&text)), expected);
    }
}

#[test]
fn airborne_acceleration_and_gravity_are_applied_to_player() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    if let Ok(hit) = map.trace_player_box(feet, [feet[0], feet[1], feet[2] - 64.0], &[]) {
        feet[2] -= hit.fraction * 64.0;
    }
    let mut velocity = [320.0, 0.0, 0.0];
    let mut grounded = true;
    map.step_player(&mut feet, &mut velocity, &mut grounded,
                    [0.0, 1.0], true, false, 0.0, 0.01);
    assert!(!grounded);
    assert!((velocity[2] - 292.0).abs() < 0.001);
    assert!((velocity[1] - 6.4).abs() < 0.001);
}

#[test]
fn shipped_enter_world_brush_trace_runs_at_spawn() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let start = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 8.0];
    let end = [start[0], start[1], start[2] - 256.0];
    let hit = map.collision.trace_world_brushes(start, end,
        [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0], [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0],
        map.first_node, CONTENTS_SOLID_MASK).unwrap();
    assert!(hit.fraction >= 0.0 && hit.fraction < 1.0, "{hit:?}");
    assert!(hit.normal[2] >= 0.7, "{hit:?}");
    let combined = map.trace_player_box(start, end, &[]).unwrap();
    assert!(combined.fraction <= hit.fraction, "{combined:?}");
    assert!(combined.normal.iter().all(|v| v.is_finite()));
}

#[test]
fn hyperblaster_swept_box_hits_enter_floor_before_its_center() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let start = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 48.0];
    let end = [start[0], start[1], start[2] - 256.0];
    let point = map.trace_world_box(start, end, [0.0; 3], [0.0; 3]).unwrap();
    let blaster = map.trace_world_box(start, end, [-4.0; 3], [4.0; 3]).unwrap();
    assert!(!blaster.start_solid, "{blaster:?}");
    assert!(blaster.fraction < point.fraction && point.fraction < 1.0, "{blaster:?} {point:?}");
    assert!(((point.fraction - blaster.fraction) * 256.0 - 4.0).abs() < 0.1);
}

#[test]
fn parses_info_player_start_from_sobjects() {
    let objects = br#"
    {
        "classname" "worldspawn"
        "message" "Entering to Trial"
    }
    {
        "classname" "info_player_deathmatch"
        "origin" "100 200 300"
        "angle" "90"
    }
    {
        "classname" "info_player_start"
        "origin" "-128.5 64 256.25"
        "angle" "180"
    }
    "#;
    let (pos, angle) = parse_spawn_point(objects).expect("spawn point");
    assert_eq!(pos, [-128.5, 64.0, 256.25]);
    assert_eq!(angle, 180.0);
}

#[test]
fn finds_shipped_enter_map_case_insensitively() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() {
        return;
    }
    let found = find_map_file_ci(&data, "Enter").expect("enter.SLV");
    assert!(found.is_file());
}

#[test]
fn enter_slv_spawn_lands_on_solid_floor_and_does_not_fall_through() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() {
        return;
    }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).expect("load enter.SLV");
    let mut feet = map.spawn_pos;
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    // Simulate 2 seconds of gravity (120 frames at 60 Hz)
    for _ in 0..120 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(on_ground, "player should land on solid floor, feet={feet:?}");
    assert!(feet[2] >= -4.0 && feet[2] <= 40.0, "unexpected floor height feet={feet:?}");
}

#[test]
fn enter_stationary_player_remains_at_rest_after_landing() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    for dt in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0] {
        let mut feet = map.spawn_pos;
        let mut velocity = [0.0; 3];
        let mut grounded = false;
        for _ in 0..600 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, dt);
        }
        let start = feet;
        for frame in 0..300 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, dt);
            assert!((feet[2] - start[2]).abs() < 0.001,
                "dt={dt} frame={frame} start={start:?} feet={feet:?} velocity={velocity:?} grounded={grounded}");
        }
    }
}

#[test]
fn enter_live_swept_movement_walks_and_stays_grounded() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    let mut velocity = [0.0; 3];
    let mut grounded = false;
    for _ in 0..120 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(grounded, "{feet:?}");
    let start = feet;
    for _ in 0..12 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [1.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(feet.iter().all(|v| v.is_finite()));
    assert!((feet[0] - start[0]).abs() > 0.1, "start={start:?}, end={feet:?}");
    assert!(grounded, "start={start:?}, end={feet:?}");
}

#[test]
#[ignore = "reproduces verified OG PlayerWalkMoveCandidate (0x10121200) 0.75s landing overbounce at 20/60/120 Hz (matches og-{20,60,120}.actor.csv.gz Case 3); kept for OG parity until movement/tick divergence is decided"]
fn enter_released_strafe_tap_does_not_accelerate_on_landing() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    for hz in [20, 60, 120] {
        for side in [-1., 1.] {
            let mut feet = [-160., 64., 4.0125];
            let mut velocity = [0.0_f32; 3];
            let mut grounded = true;
            let (mut knock, mut land) = (0., 0.);
            for tick in 0..hz {
                let tapping = (13 * hz / 20..14 * hz / 20).contains(&tick);
                let before = velocity[0].hypot(velocity[1]);
                let wish = if tapping { [side, 0.] } else { [0.; 2] };
                map.step_player_timed(&mut feet, &mut velocity, &mut grounded, wish,
                    tick == 0, false, 0., 1. / hz as f32, &mut knock, &mut land);
                if tapping {
                    assert!(!grounded && velocity[2] < 0. && velocity[0] * side > 0.);
                } else if tick >= 14 * hz / 20 {
                    assert!(velocity[0].hypot(velocity[1]) <= before + 0.001,
                        "{hz} Hz tick {tick}: speed {before} became {velocity:?}");
                }
            }
            assert!(grounded && velocity[0] == 0. && velocity[1] == 0.);
        }
    }
}

#[test]
fn enter_held_jump_repeats_after_landing_and_stops_on_release() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    let mut velocity = [0.0; 3];
    let mut grounded = false;
    for _ in 0..120 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(grounded);
    let mut jumps = 0;
    for _ in 0..360 {
        let was_grounded = grounded;
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], true, false, 0.0, 1.0 / 60.0);
        if was_grounded && !grounded && velocity[2] > 0.0 { jumps += 1; }
    }
    assert!(jumps >= 2, "held jump should repeat, got {jumps}");
    for _ in 0..180 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(grounded, "released jump should leave player grounded");
}

#[test]
fn skips_nodraw_clgauge_and_resolves_scripted_textures() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() {
        return;
    }
    let scripts = EffectorScriptIndex::scan_directory(&data).unwrap();
    assert!(classify_material(b"T00/CLGAUGE", SURF_NODRAW, Some(&scripts)).is_none());
    assert!(classify_material(b"T00/CLIP", 0x200010, Some(&scripts)).is_none());
    assert!(classify_material(b"T00/TRIGGER", 0, Some(&scripts)).is_none());
    let (tex, _) = classify_material(b"FireCtfBlueN01", 0x200000, Some(&scripts)).expect("FireCtfBlueN01");
    assert_eq!(tex, b"test/bluegradient1");
}

#[test]
fn masked_and_flare_materials_keep_their_wall_rendering_modes() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(br#"
        .Effector 'grate' (
          ShineMap ( TransHole LMRes = 16 LFType = alpha LFPerPixel )
          Params ( )
          Layer '0' ( Map = test/grate Blend 'ONE ZERO' AlphaFunc = GE128 DepthMask RgbGen = identity )
          Layer '1' ( Map = $lightmap RgbGen = identity Blend 'DST_COLOR ZERO' DepthFunc = equal )
        )
        .Effector 'lamp' (
          ShineMap ( SurfLight = 100 ) Params ( )
          Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 )
          Layer '0' ( Map = $lightmap )
          Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )
        )
    "#).unwrap();
    assert_eq!(classify_material(b"grate", 0, Some(&scripts)),
        Some((b"test/grate".to_vec(), SurfaceBlend::Cutout)));
    assert_eq!(classify_material(b"lamp", 0, Some(&scripts)),
        Some((b"probe/light_001".to_vec(), SurfaceBlend::Opaque)));
}

#[test]
fn fixed_corona_preview_is_bounded_and_requires_the_expected_effect() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(br#"
      .Effector 'LensFlareN06' (
        ClientEffect 'PolyBlend' ( Trace Scale = -1.5 Orients (0) )
        Layer '0' ( Map = lens/6 Blend 'ONE ONE' )
      )
      .Effector 'lamp' (
        ShineMap ( SurfLight = 100 ) Params ( )
        Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 )
        Layer '0' ( Map = $lightmap )
        Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )
      )
    "#).unwrap();
    let lamp = scripts.get("lamp").unwrap();
    assert_eq!(fixed_corona_color(lamp, &scripts), Some([0.2, 0.2, 1.0]));
    assert_eq!(fixed_corona_color(lamp, &EffectorScriptIndex::default()), None);
    let mut invalid = lamp.to_vec();
    let i = invalid.iter().position(|t| t == ".2").unwrap();
    invalid[i] = "2".into();
    assert_eq!(fixed_corona_color(&invalid, &scripts), None);
}

#[test]
fn shipped_blue_corona_is_recognized_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
    assert_eq!(fixed_corona_color(scripts.get("flare22").unwrap(), &scripts), Some([0.2, 0.2, 1.0]));
    let texture = crate::renderer::formats::resource::load_named_texture_source(
        &Path::new(&data).join("Textures"), b"lens/6", 32 * 1024 * 1024, 8 * 1024 * 1024,
    ).unwrap();
    assert!(texture.width > 0 && texture.height > 0);
}

#[test]
fn flare_parser_supports_offset_identity_lightstyle_and_emit_type() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(br#"
        .Effector 'LensFlareN06' (
          ClientEffect PolyBlend ( Layer '0' ( Map = lens/6 ) )
        )
        .Effector 'lamp_ext' (
          ShineMap ( SurfLight = 100 ) Params ( )
          Flare ( Flare = lensflaren06 RgbStyle 'Identity' ColorScale = 0.5 Offset = 4.5 EmitType = Point )
        )
        .Effector 'lamp_style' (
          ShineMap ( SurfLight = 100 ) Params ( )
          Flare ( Flare = lensflaren06 RgbStyle 'LightStyle' 33 ColorScale = 0.75 )
        )
        .Effector 'lamp_poly' (
          Flare ( Flare = lensflaren06 RgbStyle Identity EmitType = Poly )
        )
    "#).unwrap();
    let ext = parse_surface_flare(scripts.get("lamp_ext").unwrap(), &scripts).unwrap();
    assert_eq!(ext.color, [0.5, 0.5, 0.5]);
    assert_eq!(ext.offset, 4.5);
    assert!(ext.emit_point);
    assert_eq!(ext.light_style, None);

    let styled = parse_surface_flare(scripts.get("lamp_style").unwrap(), &scripts).unwrap();
    assert_eq!(styled.color, [0.75, 0.75, 0.75]);
    assert_eq!(styled.offset, 0.0);
    assert!(styled.emit_point);
    assert!(!parse_surface_flare(scripts.get("lamp_poly").unwrap(), &scripts).unwrap().emit_point);
    assert_eq!(styled.light_style, Some(33));
}

#[test]
fn enter_corona_n01_and_lighting_n10_n11_scripts_parse_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();

    let n05 = parse_surface_flare(scripts.get("LampFlareN05").unwrap(), &scripts).unwrap();
    assert_eq!(n05.texture, b"lens/14");
    assert_eq!(n05.scale, -1.0);
    assert_eq!(n05.color, [0.0, 0.0, 2.0]);

    let cor = parse_surface_flare(scripts.get("CorLamp").unwrap(), &scripts).unwrap();
    assert_eq!(cor.texture, b"lens/6");
    assert_eq!(cor.scale, -1.5);
    assert!((cor.color[2] - 1.0).abs() < 1e-6);

    let n10 = lighting_n10_layers(scripts.get("LightingN10").unwrap()).unwrap();
    assert_eq!(n10.len(), 4);
    assert_eq!(n10[0].rotate_deg_per_sec, 10.0);
    assert_eq!(n10[3].alpha, 0.4);

    let (tex, tint, wave, overlay) = lighting_n11_script(scripts.get("LightingN11").unwrap()).unwrap();
    assert_eq!(tex, b"t50/wyell01");
    assert_eq!(tint, [0.8, 0.9, 0.1, 1.0]);
    assert_eq!(wave.amp, 2.0);
    assert_eq!(overlay.name, b"t98/lasr02g5");
    assert_eq!(overlay.scale, [-1.0, -1.0]);

    for n in ["LightingN12", "LightingN13", "LightingN16"] {
        assert!(lighting_n11_script(scripts.get(n).unwrap()).is_some(), "{n}");
    }
    let n22 = lighting_n10_layers(scripts.get("LightingN22").unwrap()).unwrap();
    assert_eq!(n22.len(), 1);
    assert!(n22[0].turbulence);
    assert!(red_ctf_script(scripts.get("FireCtfRedN01").unwrap()));
    assert_eq!(
        single_layer_additive_tcmod(scripts.get("LightingN14").unwrap()),
        Some((b"t98/lasr04g4".to_vec(), [0.5, 0.5], 1000.0)),
    );
    assert_eq!(
        single_layer_additive_tcmod(scripts.get("LightingN15").unwrap()),
        Some((b"t98/lasr04g4".to_vec(), [0.5, 0.5], -1000.0)),
    );
}

#[test]
fn breakable_light_toggles_targeted_lightstyle_on_destruction() {
    let entities = parse_entities(
        "{ \"classname\" \"light\" \"targetname\" \"lamp_a\" \"style\" \"32\" \"spawnflags\" \"0\" }\n\
         { \"classname\" \"func_breakable\" \"model\" \"*1\" \"inithealth\" \"25\" \"target\" \"lamp_a\" }\n"
    );
    let submodels = vec![
        crate::renderer::formats::slv::Submodel { bounds_min: [-512.0; 3], bounds_max: [512.0; 3], origin: [0.0; 3], radius: 512.0, source_words: [0; 3] },
        crate::renderer::formats::slv::Submodel { bounds_min: [32.0, -8.0, 0.0], bounds_max: [48.0, 8.0, 16.0], origin: [0.0; 3], radius: 16.0, source_words: [0; 3] },
    ];
    let light_styles = parse_light_styles(&entities);
    let breakables = parse_breakables(&entities, &submodels);
    assert_eq!(light_styles.len(), 1);
    assert!(light_styles[0].on);
    assert_eq!(breakables.len(), 1);

    let mut map = LoadedMap {
        world: MapWorld {
            hurt_clock: 0.0,
            name: "test".into(),
            gravity: 800.0,
            movement: MovementSettings::from_worldspawn(&entities),
            item_respawn: ItemRespawnSettings::default(),
            door_sound_defaults: DoorSoundDefaults::default(),
            bodyque_time: 10.0,
            weapons_stay: false,
            allow_powerups: true,
            team_game_pickups: false,
            mark_time: 200.0,
            collision: CollisionData {
                planes: Vec::new(),
                brush_sides: Vec::new(),
                brushes: Vec::new(),
                leaf_brushes: Vec::new(),
                leaves: Vec::new(),
                nodes: Vec::new(),
            },
            patch_collision: Vec::new(),
            first_node: 0,
            brush_radii: Vec::new(),
            area_portals: AreaPortalGraph::default(),
            sky_texture_infos: Vec::new(),
            surface_materials: Vec::new(),
            surface_material_sounds: Vec::new(),
            surface_flags: Vec::new(),
            view_weapon_frame_times: [0.033; 9],
            dom_mark_bounds: [None; 3],
            spawn_pos: [0.0; 3],
            spawn_yaw: 0.0,
            bot_spawns: Vec::new(),
            team_spawns: [Vec::new(), Vec::new()],
            og_dm_spawns: Vec::new(),
            og_team_spawns: [Vec::new(), Vec::new()],
            spawn_cursors: std::array::from_fn(|_| std::cell::Cell::new(0)),
            ctf_bases: None,
            dom_points: Vec::new(),
            dom_scores: [0, 0],
            dom_clock: Default::default(),
            dom_commander: Default::default(),
            sv_game_type: "DM".to_string(),
            developer_cvar: 0.0,
            ee_event_queue: Vec::new(),
            bot_patrol_graph: Vec::new(),
            bot_refpoint_clusters: Vec::new(),
            fast_rand_idx: 0,
            bot_entity_ids: Default::default(),
            bots: Vec::new(),
            jumppads: Vec::new(),
            teleports: Vec::new(),
            hurts: Vec::new(),
            gravity_triggers: Vec::new(),
            gravity_controls: Vec::new(),
            lifts: Vec::new(),
            rotators: Vec::new(),
            rotator_time: 0.0,
            rotator_triggers: Vec::new(),
            effect_triggers: Vec::new(),
            trigger_relays: Vec::new(),
            pending_triggers: Vec::new(),
            rotator_damage_cooldown: 0.0,
            rotator_one_shots: Vec::new(),
            breakables,
            target_speakers: Vec::new(),
            last_break_sound: None,
            powerup_respawned: false,
            pickups: Vec::new(),
            entity_slots: Default::default(),
            player_corpses: Vec::new(),
            player_corpse_cursor: 0,
            last_time: std::cell::Cell::new(0.0),
            pending_blood_splatters: Vec::new(),
            pending_bleed_marks: Vec::new(),
            pending_triggered_targets: Vec::new(),
            pending_breakable_debris: Vec::new(),
        },
        surfaces: Vec::new(),
        fog_equal: Vec::new(),
        overlay_surfaces: Vec::new(),
        detail_surfaces: Vec::new(),
        opaque_surfaces: Vec::new(),
        translucent_surfaces: Vec::new(),
        portal_surfaces: Vec::new(),
        flare_surfaces: Vec::new(),
        inline_brush_surfaces: Vec::new(),
        wall_occluder_candidates: Vec::new(),
        has_sky_surface: false,
        procedural_texture_ids: Vec::new(),
        liquid_colors: Default::default(),
        fog_only: Vec::new(),
        sky: None,
        fog_texture: 0,
        view_fogs: Vec::new(),
        owned_textures: Vec::new(),
        purple_fire: None,
        blue_fire: None,
        red_fire: None,
        spark_procedures: std::cell::RefCell::new(Vec::new()),
        live_spark_rng: Default::default(),
        procedure_leaves: Vec::new(),
        queue_faces: Vec::new(),
        live_spark_start: Default::default(),
        water_procedures: std::cell::RefCell::new(Vec::new()),
        deferred_water_binds: Default::default(),
        lava_source_updated: Default::default(),
        lava: None,
        load_view: [0.; 3],
        demo_procedures: false,
        world_procedure_ids: Vec::new(),
        inline_procedures: Vec::new(),
        demo_mirror_model: None,
        demo_brush_models: Vec::new(),
        surface_count: 0,
        triangle_count: 0,
        particle_sprays: std::cell::RefCell::new(Vec::new()),
        demo_spray_templates: Default::default(),
        poly_blends: Vec::new(),
        sky_planets: Vec::new(),
        sun_dir: [0.441835, 0.56807, 0.694313],
        sun_flare: Vec::new(),
        world_detail: 1,
        impact_anims: ImpactAnimSet::default(),
        map_effect_flares: Vec::new(),
        break_spray: None,
        break_flashes: std::cell::RefCell::new(Vec::new()),
        break_seed: std::cell::Cell::new(1),
        has_intermission_candidates: false,
        spray_rng: std::cell::RefCell::new(crate::engine::runtime::MsvcrtRandom::seeded(1)),
        spray_alpha: Default::default(),
        locked_pvs_pos: std::cell::Cell::new(None),
        sonic_preshot_start: std::cell::Cell::new(None),
        light_styles,
        animated_light_styles: HashMap::new(),
        base_lightmaps: Vec::new(),
        lightmap_ids: Vec::new(),
        no_mipmaps_textures: Vec::new(),
        style_atlases: None,
        lightmap_style_refs: Vec::new(),
        animated_style_faces: Vec::new(),
        placement_ticks: Vec::new(),
        lightmaps_dirty: std::cell::Cell::new(false),
        last_light_styles_opt: std::cell::Cell::new([true, false]),
        last_lightstyle_tick: std::cell::Cell::new(0),
        debris_model: None,
        gib_models: Vec::new(),
        robot_gib_models: Vec::new(),
        cartridge_model: None,
        grenade_model: None,
        rocket_model: None,
        debris_fragments: std::cell::RefCell::new(Vec::new()),
        replay_brass: Vec::new(),
        replay_dlights: Vec::new(),
        replay_smoke: Vec::new(),
        pending_brass_sounds: std::cell::RefCell::new(Vec::new()),
        pending_gib_sounds: std::cell::RefCell::new(Vec::new()),
        world_effects: std::cell::RefCell::new(Vec::new()),
        curved_effects: std::cell::RefCell::new(Vec::new()),
        screen_blood_until: std::cell::Cell::new(0.0),
        screen_blood_amount: std::cell::Cell::new(5.0),
        screen_blood_offset: std::cell::Cell::new([0.0, 0.0]),
        smoke_grey_sp_textures: Vec::new(),
        smoke_debris_sp_textures: Vec::new(),
        dlight_spot_texture: 0,
        detail_mask: 0,
        smoke_puffs: std::cell::RefCell::new(Vec::new()),
        last_flare_time: std::cell::Cell::new(0.0),
        corona_frame: Default::default(),
        pickup_models: Vec::new(),
        pickup_simple_icons: HashMap::new(),
        torch_model: None,
        torches: Vec::new(),
        trees: Vec::new(),
        ctf_flag_models: [None, None],
        dom_mark_models: [None, None, None],
        hand_models: Default::default(),
        local_player_model: None,
        local_player_anim: std::cell::RefCell::new(PlayerAnimState::default()),
        local_player_anim_time: std::cell::Cell::new(-1.0),
        local_player_prev_fire_age: std::cell::Cell::new(None),
        bot_models: Vec::new(),
        visibility: None,
        light_grid: None,
        surface_marks: std::cell::RefCell::new(Vec::new()),
        hb_waves: std::cell::RefCell::new(Vec::new()),
        demo_smd_models: std::collections::HashMap::new(),
        demo_entities: Vec::new(),
    };

    let (hit1, broke1) = map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 10).unwrap();
    map.flush_world_visual_events();
    assert!((hit1[0] - 32.0).abs() < 1e-4);
    assert!(!broke1);
    assert!(map.light_styles[0].on);

    let (_hit2, broke2) = map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 20).unwrap();
    map.flush_world_visual_events();
    assert!(broke2);
    assert!(map.breakables[0].broken);
    assert!(!map.light_styles[0].on);
    assert!(map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 20).is_none());

    // SampleWorldAndDynamicLightingAtPoint (0x20049420): no-light-grid fallback,
    // zero-distance dlight contribution, and unclamped direct light.
    let (amb0, dir0, _) = map.sample_light_grid_and_dlights_scaled([0.0, 0.0, 0.0], &[], 0.5, 1.0);
    assert!((amb0[0] - 182.0 / 255.0).abs() < 1e-5);
    assert!((dir0[0] - 150.0 / 255.0).abs() < 1e-5);
    let dlights = [([0.0, 0.0, 0.0], 128.0, [1.0, 0.5, 0.0])];
    let (amb1, dir1, _) = map.sample_light_grid_and_dlights_scaled([0.0, 0.0, 0.0], &dlights, 0.5, 1.0);
    let expected_contrib = (128.0f32 * 128.0 * 16.0) / (16.0 * 16.0) / 255.0;
    assert!((amb1[0] - 182.0 / 255.0).abs() < 1e-5);
    assert!((dir1[0] - (150.0 / 255.0 + expected_contrib)).abs() < 1e-4);
    assert!(dir1[0] > 1.0, "direct light must stay unclamped until per-vertex dot shading");
}

#[test]
fn shipped_lightflows_use_the_low_opacity_preview_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
    for (name, texture, top) in [
        ("flown01", b"t22/fire01v0".as_slice(), 25),
        ("lightflown01", b"t10/watr02c4".as_slice(), 25),
        ("lightflown02", b"t10/watr02cf".as_slice(), 25),
        ("lightflown03", b"t10/watr02c8".as_slice(), 25),
        ("lightflown04", b"t22/fire02r0".as_slice(), 30),
        ("lightflown05", b"t09/lite11e0".as_slice(), 30),
    ] {
        assert_eq!(classify_material(name.as_bytes(), 0, Some(&scripts)),
            Some((texture.to_vec(), SurfaceBlend::VertDecay(VertDecay { top, bottom: 0, height: 1 }))));
    }
}

#[test]
fn lightflow_preview_rejects_unmodeled_decay_and_layers() {
    let script = "ShineMap ( NoLightmap ) Params ( NoSpots Cull = None ) \
        Layer '0' ( Map = t10/watr02cf Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' \
        AlphaGen 'VertDecay' (0.1 0 1) )";
    let tokenize = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    assert_eq!(lightflow_wall_preview(&tokenize(script)), Some((b"t10/watr02cf".to_vec(),
        VertDecay { top: 25, bottom: 0, height: 1 })));
    assert!(lightflow_wall_preview(&tokenize(&script.replace("NoSpots ", ""))).is_some());
    assert!(lightflow_wall_preview(&tokenize(&script.replace("0.1 0 1", "0.1 0 0"))).is_none());
    assert!(lightflow_wall_preview(&tokenize(&script.replace("Cull = None", "Cull = Front"))).is_none());
    assert!(lightflow_wall_preview(&tokenize(&format!("{script} Layer '1' ( Map = t00/x )"))).is_none());
}

#[test]
fn vert_decay_fades_from_batch_maximum_to_bottom_alpha() {
    let decay = VertDecay { top: 200, bottom: 20, height: 10 };
    assert_eq!(vert_decay_alpha(decay, 100.0, 100.0), Some(200));
    assert_eq!(vert_decay_alpha(decay, 100.0, 95.0), Some(110));
    assert_eq!(vert_decay_alpha(decay, 100.0, 90.0), Some(20));
    assert_eq!(vert_decay_alpha(decay, 100.0, 80.0), Some(20));
    assert_eq!(vert_decay_alpha(decay, 100.0, 101.0), Some(200));
    assert_eq!(vert_decay_alpha(decay, f32::NAN, 1.0), None);
}

#[test]
fn sky_script_recognizes_cloudless_and_colored_sky() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let bare = tokens("Params ( SkyBox = t99/sky50 )");
    let (_, name, gradient, _, _, _) = sky_script(&bare).unwrap();
    assert!(name.is_empty());
    assert_eq!(gradient.colors, [[1.0; 3]; 4]);
    let cloud = tokens("Params ( SkyBox = t99/sky01 ) Layer '0' ( Map = t99/cloud_up CloudsDepth = 2048 CloudsSize = 4 CloudsSpeed = 0.25 SkyPointColor ( 0.9 0.5 0.2 ) )");
    let (base, texture, gradient, speed, depth, size) = sky_script(&cloud).unwrap();
    assert_eq!((base, texture), (b"t99/sky01".to_vec(), b"t99/cloud_up".to_vec()));
    assert_eq!(gradient.colors, [[0.9, 0.5, 0.2]; 4]);
    assert_eq!((speed, depth, size), (0.25, 2048.0, 4.0));
    assert!(sky_script(&tokens("Params ( SkyBox = ../invalid )")).is_none());
}

#[test]
fn cloud_plane_uses_original_extent_and_script_parameters() {
    let quad = cloud_preview_quad(2048.0, 4.0, 0.25, 0.0);
    assert_eq!(quad[0], ([-1024.0, -1024.0, 128.0], [0.0, 0.0]));
    assert_eq!(quad[2], ([1024.0, 1024.0, 128.0], [8.0, 8.0]));
    let animated = cloud_preview_quad(2100.0, 2.0, 0.25, 20.0);
    assert_eq!(animated[0], ([-1024.0, -1024.0, 131.25], [0.25, -0.25]));
    assert_eq!(animated[2].1, [4.25, 3.75]);
}

#[test]
fn shipped_sky_materials_and_archaic_future_surfaces_are_detected() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let (base, cloud, gradient, speed, depth, size) = sky_script(scripts.get("EveYellowGal").unwrap()).unwrap();
    assert_eq!(base, b"t99/sky01");
    assert_eq!(cloud, b"t99/cloud_up");
    assert_eq!(gradient.colors, [[0.98, 0.54, 0.20], [0.50, 0.32, 0.15], [0.15, 0.10, 0.08], [0.0; 3]]);
    assert_eq!(gradient.point, [3500., 2000.]);
    assert_eq!(gradient.zones, [4000., 6000.]);
    assert_eq!(speed, 0.25);
    assert_eq!((depth, size), (2048.0, 4.0));
    for suffix in ["_ft", "_bk", "_lf", "_rt", "_dn"] {
        let name = format!("t99/sky01{suffix}");
        crate::renderer::formats::resource::load_named_texture_source(
            &data.join("Textures"), name.as_bytes(), 32 * 1024 * 1024, 8 * 1024 * 1024,
        ).unwrap();
    }
    let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(map.sky.is_some());
    assert!(map.surfaces.iter().any(|s| s.blend == SurfaceBlend::Sky));

    let mut sky_maps = 0;
    let mut unsupported = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(data.join("Maps")).unwrap().flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("slv")) { continue; }
        let bytes = std::fs::read(&path).unwrap();
        let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
        for info in &lit.geometry.texture_info {
            let name = String::from_utf8_lossy(&info.name);
            if let Some(tokens) = scripts.get(&name) {
                if tokens.iter().any(|t| t == "skybox") {
                    sky_maps += 1;
                    if sky_script(tokens).is_none() {
                        unsupported.insert(name.to_string());
                    }
                }
            }
        }
    }
    assert!(sky_maps > 1);
    assert!(unsupported.is_empty(), "unsupported sky scripts: {unsupported:?}");
}

#[test]
fn shipped_sky_and_spark_lightning_scripts_are_recognized() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    for (sky_name, expected_bolt, expected_tex) in [
        ("InfRedGalLi", "li03", b"lightning/lightning_r01".as_slice()),
        ("NightBlueLi", "li02", b"lightning/lightning_b01".as_slice()),
        ("StormBlueLi", "li03", b"lightning/lightning_r01".as_slice()),
    ] {
        let spec = sky_lightning_script(scripts.get(sky_name).unwrap()).unwrap();
        assert_eq!(spec.effector_name, expected_bolt);
        assert_eq!(spec.distance, [3200.0, 32000.0]);
        assert_eq!(spec.delay, [5.0, 9.0]);
        let (tex, depth, size) = sky_lightning_bolt_layer(scripts.get(&spec.effector_name).unwrap()).unwrap();
        assert_eq!(tex, expected_tex);
        assert_eq!((depth, size), (2048.0, 1.0));
        let mut rt = SkyLightningRuntime::new(1, depth, size, spec);
        assert!(rt.update(0.1).is_none());
        let mut flashed = false;
        for step in 1..200 {
            if rt.update(step as f32 * 0.1).is_some() {
                flashed = true;
                break;
            }
        }
        assert!(flashed, "{sky_name} should trigger a flash within 20s");
    }
    assert_eq!(
        generic_spark_proc_spec(scripts.get("Hell10").unwrap()),
        Some((b"test/firegradient10".to_vec(), "sparks::hellfire10")),
    );
    assert_eq!(
        generic_spark_proc_spec(scripts.get("HellBlue01").unwrap()),
        Some((b"test/hellbluegradient01".to_vec(), "sparks::helllightning01")),
    );
    assert_eq!(
        generic_spark_proc_spec(scripts.get("HellRed01").unwrap()),
        Some((b"test/hellredgradient01".to_vec(), "sparks::helllightning01")),
    );
}

#[test]
fn shipped_map_vert_decay_materials_are_recognized() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let mut found = std::collections::BTreeSet::new();
    let mut unsupported = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(data.join("Maps")).unwrap().flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("slv")) { continue; }
        let name = path.file_stem().unwrap().to_string_lossy();
        let bytes = std::fs::read(&path).unwrap();
        let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
        for info in &lit.geometry.texture_info {
            let material = String::from_utf8_lossy(&info.name);
            if let Some(tokens) = scripts.get(&material) {
                if tokens.iter().any(|token| token == "vertdecay") {
                    found.insert(material.to_ascii_lowercase());
                    if lightflow_wall_preview(tokens).is_none() {
                        unsupported.insert(format!("{name}: {material}"));
                    }
                }
            }
        }
    }
    assert!(found.contains("flown01"));
    assert!(unsupported.is_empty(), "unsupported map VertDecay scripts: {unsupported:?}");
}

#[test]
fn enter_fluorescent_lightflow_bottom_fades_with_its_connected_sides() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bottom = map.surfaces.iter().find(|surf| {
        matches!(surf.blend, SurfaceBlend::VertDecay(_))
            && surf.vertices.iter().all(|v| v.position[2] == -24.0)
            && surf.vertices.iter().any(|v| v.position[0] == 1080.0 && v.position[1] == 520.0)
    }).expect("fluorescent fixture lightflow bottom");
    assert_eq!(bottom.decay_max_z, 156.0);
    let SurfaceBlend::VertDecay(decay) = bottom.blend else { unreachable!() };
    assert!(bottom.vertices.iter().all(|v| vert_decay_alpha(decay, bottom.decay_max_z, v.position[2]) == Some(0)));
}

#[test]
fn archaic_future_purple_lightflow_bottom_fades() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bottoms: Vec<_> = map.surfaces.iter().filter(|s|
        matches!(s.blend, SurfaceBlend::VertDecay(_))
            && s.vertices.iter().all(|v| v.position[2] == 0.0)).collect();
    assert_eq!(bottoms.len(), 2);
    for surface in bottoms {
        assert_eq!(surface.decay_max_z, 304.0);
        let SurfaceBlend::VertDecay(decay) = surface.blend else { unreachable!() };
        assert!(surface.vertices.iter().all(|v|
            vert_decay_alpha(decay, surface.decay_max_z, v.position[2]) == Some(0)));
    }
}

#[test]
fn blood_preview_is_bounded_and_expires() {
    let origin = [10.0, 20.0, 30.0];
    assert_eq!(blood_preview_particles(origin, 0.5), vec![origin; 5]);
    let later = blood_preview_particles(origin, 0.25);
    assert_eq!(later.len(), 5);
    assert_ne!(later[0], origin);
    assert_eq!(later, blood_preview_particles(origin, 0.25));
    assert!(blood_preview_particles(origin, 0.0).is_empty());
    assert!(blood_preview_particles(origin, f32::NAN).is_empty());
    assert!(blood_preview_particles([f32::INFINITY, 0.0, 0.0], 0.5).is_empty());
}

#[test]
fn airborne_gib_trails_expand_sink_and_fade_for_two_seconds() {
    let trail = BloodTrail { origin: [2., 4., 80.], start: 5., seed: 35, oil: false, sprite: Default::default() };
    let initial = trail.state(5.).unwrap();
    let mid = trail.state(6.).unwrap();
    let late = trail.state(6.9).unwrap();
    assert_eq!(initial.radius, 21.);
    assert_eq!(mid.radius, 22.);
    assert_eq!(late.radius, 23.);
    assert_eq!(mid.origin, [2., 4., 55.]);
    assert_eq!(mid.color, [251. / 255., 251. / 255., 251. / 255., 127. / 255.]);
    assert_eq!(late.angle_deg, initial.angle_deg);
    assert!(late.radius > mid.radius && late.origin[2] < mid.origin[2] && late.color[3] < 0.1);
    assert!(trail.state(7.).is_none());
}

#[test]
fn air_blood_sprite_animates_expands_fades_and_sinks() {
    let origin = [10.0, 20.0, 100.0];
    let sprite = AirBloodSprite::default();
    let start = sprite.evaluate(0.0, origin, 1.0, 1.0, 5, 42).expect("start state");
    let mid = sprite.evaluate(0.5, origin, 0.5, 1.0, 5, 42).expect("mid state");
    assert_eq!(sprite.evaluate(0.5, origin, 0.5, 1.0, 5, 42), Some(mid));
    let end = sprite.evaluate(0.99, origin, 0.01, 1.0, 5, 42).expect("near-end state");
    assert_eq!(start.variant_idx, 0);
    assert_eq!(mid.variant_idx, 2);
    assert_eq!(end.variant_idx, 4);
    assert_eq!([start.radius, mid.radius, end.radius], [21., 22., 23.]);
    assert!((start.origin[2] - 100.0).abs() < 1e-4);
    assert!((mid.origin[2] - 75.0).abs() < 1e-4);
    assert!((end.origin[2] - 50.5).abs() < 1e-4);
    assert!((start.color[3] - 1.0).abs() < 1e-4);
    assert_eq!(mid.color, [1., 1., 1., 127. / 255.]);
    assert_eq!(end.color[3], 2. / 255.);
    assert_eq!(start.angle_deg, mid.angle_deg);
    assert_eq!(mid.angle_deg, end.angle_deg);
    assert!(sprite.evaluate(1.0, origin, 0.0, 1.0, 5, 42).is_none());
    assert!(sprite.evaluate(1.0, origin, 0.5, 1.0, 0, 42).is_none());
}

#[test]
fn air_blood_growth_counts_client_frames_at_different_rates() {
    for hz in [20, 60, 120] {
        let mut sprite = AirBloodSprite::default();
        sprite.angle_deg = Some(-255.42894);
        for frame in 1..=9 {
            let now = frame as f32 / hz as f32;
            let state = sprite.evaluate(now, [0.; 3], 1. - now, 1., 5, 42).unwrap();
            assert_eq!(state.radius, 20. + frame as f32);
            assert_eq!(state.angle_deg, -255.42894);
            assert_eq!(sprite.step(now), state.radius);
        }
    }
}

#[test]
fn shipped_held_weapons_separate_body_and_flash_faces() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let models = Path::new(&data).join("models");
    for weapon in WEAPONS {
        let bytes = std::fs::read(models.join(weapon.hand_smd)).unwrap();
        let mesh = crate::renderer::formats::smd::SmdModelData::parse(&bytes).unwrap();
        let (triangles, flash_triangles) = held_weapon_triangles(&mesh, weapon.hand_smd).unwrap();
        let body = mesh.skeleton.as_ref().unwrap().vertex_ranges[0];
        let body_faces = mesh.faces.iter().filter(|(face, _)|
            crate::renderer::formats::smd::face_in_vertex_range(*face, body)).count();
        assert!(body_faces > 0);
        assert_eq!(triangles.len(), body_faces * 3);
        let flash = mesh.skeleton.as_ref().unwrap().shipped_hand_flash_range(weapon.hand_smd.as_bytes()).unwrap();
        let flash_faces = mesh.faces.iter().filter(|(face, _)|
            crate::renderer::formats::smd::face_in_vertex_range(*face, flash)).count();
        assert_eq!(flash_triangles.len(), flash_faces * 3);
        if weapon.hand_smd == "hands/pistol.smd" {
            assert!(flash_faces > 0);
            assert!(body_faces < mesh.faces.len());
            // In the shipped pistol, vertex 47 is the muzzle lip and
            // vertex 0 is the heel of the grip. Both must survive.
            let point = |vertex| {
                let corner = mesh.faces.iter().flat_map(|(face, _)| face)
                    .position(|&i| i == vertex).unwrap();
                triangles[corner].0
            };
            let (muzzle, grip) = (point(47), point(0));
            assert!(muzzle[1] > grip[1] + 10.0 && muzzle[2] > grip[2]);
        }
    }
}

#[test]
fn pickup_visual_rotation_distinguishes_weapons_and_ammo() {
    let weapon = PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 };
    let armor = PickupKind::Armor { amount: 25, max_armor: 100 };
    let ammo = PickupKind::Ammo { weapon_idx: 2, amount: 10 };
    let health = PickupKind::Health { amount: 25, overheal: false };
    assert_eq!(pickup_visual_yaw(weapon, 30.0, 1.0), 205.78125);
    assert_eq!(pickup_visual_yaw(weapon, 0.0, 2.03833), 358.2421875);
    assert_eq!(pickup_visual_yaw(weapon, 0.0, 2.1884766), 24.609375);
    assert_eq!(pickup_visual_yaw(weapon, 30.0, 2.048), 30.0);
    assert_eq!(pickup_visual_yaw(armor, 30.0, 1.0), 205.78125);
    assert_eq!(pickup_visual_yaw(PickupKind::Powerup(PowerupKind::Fatality), 30.0, 1.0), 205.78125);
    assert_eq!(pickup_visual_yaw(PickupKind::Powerup(PowerupKind::Boomer), 30.0, 1.0), 205.78125);
    assert_eq!(pickup_visual_yaw(PickupKind::Powerup(PowerupKind::Protector), 30.0, 1.0), 205.78125);
    assert_eq!(pickup_visual_yaw(ammo, 30.0, 1.0), 30.0);
    assert_eq!(pickup_visual_yaw(health, 30.0, 1.0), 30.0);
}

#[test]
fn pickup_drop_uses_box_extent_and_keeps_start_solid_or_missing_floor() {
    use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};
    let planes: Vec<_> = [
        ([1., 0., 0.], 100.), ([-1., 0., 0.], 100.),
        ([0., 1., 0.], 100.), ([0., -1., 0.], 100.),
        ([0., 0., 1.], 0.), ([0., 0., -1.], 10.),
    ].into_iter().map(|(normal, distance)| Plane { normal, distance, source_type: 3, sign_bits: 0 }).collect();
    let leaf = Leaf { cluster: 0, area: 0, bounds_min: [-1000; 3], bounds_max: [1000; 3],
        first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 1, source_2c: 0 };
    let collision = CollisionData { planes, brush_sides: (0..6).map(|plane| BrushSide { plane, texture_info: -1, surface_flags: 0 }).collect(),
        brushes: vec![[0, 6, 1]], leaf_brushes: vec![0], leaves: vec![leaf], nodes: vec![] };
    let min = [-2., -2., -5.];
    let max = [2., 2., 5.];
    let dropped = drop_pickup_to_world(&collision, !0, [0., 0., 100.], min, max);
    assert!((dropped[2] - 5.).abs() < 0.02, "{dropped:?}");
    assert_eq!(drop_pickup_to_world(&collision, !0, [0., 0., 2.], min, max), [0., 0., 2.]);
    assert_eq!(drop_pickup_to_world(&collision, !0, [300., 0., 100.], min, max), [300., 0., 100.]);
}

#[test]
fn pickup_drop_centers_asymmetric_health_bounds() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() {
        return;
    }
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).unwrap();
    // Drop onto an isolated horizontal floor using Gameplay01's medikit bounds.
    use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};
    map.collision = CollisionData {
        planes: vec![Plane { normal: [0., 0., 1.], distance: 0., source_type: 2, sign_bits: 0 }],
        brush_sides: vec![BrushSide { plane: 0, texture_info: -1, surface_flags: 0 }],
        brushes: vec![[0, 1, 1]],
        leaf_brushes: vec![0],
        leaves: vec![Leaf { cluster: 0, area: 0, bounds_min: [-2000; 3], bounds_max: [2000; 3],
            first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 1, source_2c: 0 }],
        nodes: vec![],
    };
    map.first_node = !0;
    map.patch_collision.clear();
    map.lifts.clear();
    map.rotators.clear();
    let dropped = map.drop_pickup_to_world_and_objects([0., 0., 48.],
        [-28.358154, -16.912994, 0.001125], [23.611237, 17.458014, 26.031246]);
    assert_eq!(dropped, [0., 0., 0.011372894]);
}

#[test]
fn enter_slv_pickups_use_their_model_bind_orientation() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() {
        return;
    }
    let map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).unwrap();
    let health = map.pickups.iter().find(|p| matches!(p.kind, PickupKind::Health { amount: 25, .. })).unwrap();
    let shotgun = map.pickups.iter().find(|p| matches!(p.kind, PickupKind::Weapon { weapon_idx: 2, .. })).unwrap();
    let health = &map.pickup_models[health.model_index].mesh;
    let shotgun = &map.pickup_models[shotgun.model_index].mesh;
    // health25 stands on its base; the shotgun barrel runs along world X at zero yaw.
    assert!(health.bounds_min[2].abs() < 0.1);
    assert!((health.bounds_max[2] - 26.03).abs() < 0.1);
    assert!((shotgun.bounds_max[0] - shotgun.bounds_min[0] - 80.41).abs() < 0.1);
    assert!((shotgun.bounds_max[2] - shotgun.bounds_min[2] - 23.39).abs() < 0.1);
}

#[test]
fn enter_slv_parses_jumppad_teleports_and_hurt_triggers() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() {
        return;
    }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).expect("load enter.SLV");
    assert_eq!(map.jumppads.len(), 1);
    assert!(map.jumppads[0].velocity[2] > 700.0, "jumppad should launch upward: {:?}", map.jumppads[0].velocity);
    assert_eq!(map.teleports.len(), 2);
    assert_eq!(map.hurts.len(), 1);
    assert_eq!(map.hurts[0].damage, 101);
    assert!(map.pickups.len() >= 18, "expected pickups in enter.SLV, got {}", map.pickups.len());
}

#[test]
fn enter_rotating_brushes_are_positioned_and_assigned_to_surfaces() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert_eq!(map.rotators.len(), 2);
    let mirror = &map.rotators[0];
    assert_eq!(mirror.origin, [224.0, -1664.0, 64.0]);
    assert_eq!(mirror.axis, [0.0, 0.0, 1.0]);
    assert_eq!(mirror.speed, 35.0);
    assert!(mirror.starts_on);
    assert!(map.surfaces.iter().any(|s| s.rotator == Some(0)));
    assert!(map.surfaces.iter().any(|s| s.rotator == Some(1)));
    let p = mirror.transform_point([10.0, 0.0, 0.0], 90.0 / 35.0);
    assert!((p[0] - 224.0).abs() < 0.001 && (p[1] + 1654.0).abs() < 0.001);
    assert_eq!(map.rotators[1].axis, [0.0, 0.0, -1.0]);
}

#[test]
fn refinery_grinder_pitch_rotators_match_engine_axis_sign() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert_eq!(map.rotators.len(), 2);
    // spawnflags 9 (START_ON | pitch): AnglesToForwardRightUpVectors maps +pitch to +Y rotation
    // (forward (1,0,0) -> (cos a, 0, -sin a)).
    assert_eq!(map.rotators[0].axis, [0.0, 1.0, 0.0]);
    let p0 = map.rotators[0].rotate_vector([1.0, 0.0, 0.0], 90.0 / map.rotators[0].speed, false);
    assert!(p0[0].abs() < 0.001 && p0[1].abs() < 0.001 && (p0[2] + 1.0).abs() < 0.001);
    // spawnflags 11 (START_ON | REVERSE | pitch): -Y rotation.
    assert_eq!(map.rotators[1].axis, [0.0, -1.0, 0.0]);
    let p1 = map.rotators[1].rotate_vector([1.0, 0.0, 0.0], 90.0 / map.rotators[1].speed, false);
    assert!(p1[0].abs() < 0.001 && p1[1].abs() < 0.001 && (p1[2] - 1.0).abs() < 0.001);
}

#[test]
fn enter_and_refinery_spark_client_effects_parse_and_step() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);

    let enter = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let enter_sprays = enter.particle_sprays.borrow();
    assert_eq!(
        enter_sprays
            .iter()
            .filter(|s| s.config.mode == ParticleSprayMode::Polygons)
            .count(),
        2
    );
    let enter_sparks: Vec<_> = enter_sprays
        .iter()
        .enumerate()
        .filter(|(_, s)| s.config.mode == ParticleSprayMode::Lines)
        .collect();
    assert_eq!(enter_sparks.len(), 1);
    let (enter_spark_idx, enter_spark) = enter_sparks[0];
    assert_eq!(enter_spark.emitter_origin, [-397.0, -127.0, 96.0]);
    assert_eq!(enter_spark.config.mode, ParticleSprayMode::Lines);
    assert_eq!(enter_spark.config.total_particles, 30);
    assert_eq!(enter_spark.config.blend_src, GL_SRC_ALPHA);
    assert_eq!(enter_spark.config.blend_dst, GL_ONE_MINUS_SRC_ALPHA);
    drop(enter_sprays);
    enter.particle_sprays.borrow_mut()[enter_spark_idx]
        .step_with_time(0.1, 0.1, &mut enter.spray_rng.borrow_mut());
    assert!(!enter.particle_sprays.borrow()[enter_spark_idx].particles.is_empty());

    let refinery = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
    let ref_sprays = refinery.particle_sprays.borrow();
    let (ref_spark_idx, ref_spark) = ref_sprays
        .iter()
        .enumerate()
        .find(|(_, s)| s.emitter_origin == [478.0, 165.0, 444.0])
        .expect("Refinery should have SparksN* spray at [478, 165, 444]");
    assert_eq!(ref_spark.config.mode, ParticleSprayMode::Lines);
    assert_eq!(ref_spark.config.blend_src, GL_ONE);
    assert_eq!(ref_spark.config.blend_dst, GL_ONE);
    drop(ref_sprays);
    refinery.particle_sprays.borrow_mut()[ref_spark_idx]
        .step_with_time(0.1, 0.1, &mut refinery.spray_rng.borrow_mut());
    assert!(!refinery.particle_sprays.borrow()[ref_spark_idx].particles.is_empty());
}

#[test]
fn enter_rotating_brush_collision_follows_visual_pose() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let rot = &map.rotators[0];
    let mut point = None;
    for x in (-48..=48).step_by(4) {
        for y in (-8..=8).step_by(2) {
            for z in (-52..=60).step_by(4) {
                let p = [x as f32, y as f32, z as f32];
                if map.collision.find_point_leaf(p, rot.first_node).ok()
                    .and_then(|leaf| map.collision.point_contents_in_leaf(leaf, p).ok())
                    .is_some_and(|c| c & CONTENTS_SOLID_MASK != 0) {
                    point = Some(p);
                    break;
                }
            }
            if point.is_some() { break; }
        }
        if point.is_some() { break; }
    }
    let local = point.expect("rotator has solid BSP");
    let time = 90.0 / rot.speed;
    let world = rot.transform_point(local, time);
    map.set_rotator_time(time);
    assert!(map.point_solid(world));
    assert!(map.box_solid([world[0], world[1], world[2] - 2.0], 0.1, 4.0));
    let round_trip = map.rotators[0].local_point(world, time);
    assert!((0..3).all(|i| (round_trip[i] - local[i]).abs() < 0.001));
}

#[test]
fn enter_mirror_surface_has_a_texture_fallback() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let (texture, _) = classify_material(b"MirrorN03", 0x800, Some(&scripts))
        .expect("portal mirror should have a visible fallback");
    assert_eq!(texture.to_ascii_lowercase(), b"t07/glas02e0");
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &data.join("Textures"), &texture, 32 * 1024 * 1024, 8 * 1024 * 1024,
    );
    assert!(source.is_ok());
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    assert!(map.surfaces.iter().filter(|s| s.rotator == Some(0)).count() >= 18);
}

