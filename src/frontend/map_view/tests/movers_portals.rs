//! `map_view` test submodule: movers_portals.

use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::*;

use super::super::*;
use super::super::types::*;
use super::super::loader::*;
use super::super::sim::*;
use super::super::render::*;


#[test]
fn part_break0_parses_polysegs_and_one_shot_budget() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = EffectorScriptIndex::scan_directory(&data).unwrap();
    let tokens = scripts.get("partBreak0").expect("partBreak0 effector");
    let cfg = parse_particle_spray_config(tokens).expect("partBreak0 ParticleSpray config");
    assert_eq!(cfg.mode, ParticleSprayMode::PolySegs);
    assert_eq!(cfg.total_particles, 40);
    assert_eq!(cfg.emitter_life, Some(-1.0));
    assert!((cfg.segm_offs - 0.25).abs() < 1e-6);
    assert_eq!(cfg.segms_max, 4);

    let mut spray = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
    let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
    assert_eq!(spray.max_total_emits, Some(40));
    assert!(!spray.finished());
    for _ in 0..10 {
        spray.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    }
    assert_eq!(spray.emitted_total, 40);
    for _ in 0..40 {
        spray.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    }
    assert!(spray.finished());
}

#[test]
fn target_speaker_parses_and_steps_loops_and_periodic_sounds() {
    let entities = parse_entities(concat!(
        r#"{ "classname" "target_speaker" "origin" "0 0 0" "noise0" "ambient\torch1.wav" "spawnflags" "1" "volume" "256" }"#,
        "\n",
        r#"{ "classname" "target_speaker" "origin" "100 0 0" "noise0" "ambient/wind1.wav" "noise1" "ambient/wind3.wav" "tradius" "1.0" "randomwait" "0.0" "spawnflags" "4" }"#,
    ));
    let mut speakers = parse_target_speakers(&entities);
    assert_eq!(speakers.len(), 2);
    assert!((speakers[0].volume - 0.5).abs() < 1e-6);

    let mut saw_one_shot = false;
    let mut saw_loop = false;
    for _ in 0..10 {
        let (one_shots, loops) = step_target_speaker_list(&mut speakers, [0.0, 0.0, 0.0], 0.2);
        if !one_shots.is_empty() {
            saw_one_shot = true;
        }
        if loops.iter().any(|(p, g, _)| p == "ambient/torch1.wav" && (*g - 0.5).abs() < 1e-4) {
            saw_loop = true;
        }
    }
    assert!(saw_loop, "looping target_speaker should emit active loop");
    assert!(saw_one_shot, "periodic target_speaker should emit weighted one-shot");
    let (_, far_loops) = step_target_speaker_list(&mut speakers, [1050.0, 0.0, 0.0], 0.2);
    assert!(
        !far_loops.iter().any(|(p, _, _)| p == "ambient/torch1.wav"),
        "positional target_speaker must clip at g_flSound_nominal_clip_dist (1000.0)"
    );
    speakers[0].loop_active = false;
    let (_, toggled_loops) = step_target_speaker_list(&mut speakers, [0.0, 0.0, 0.0], 0.2);
    assert!(
        !toggled_loops.iter().any(|(p, _, _)| p == "ambient/torch1.wav"),
        "toggled-off looping target_speaker must stop emitting"
    );

    let wait_entities = parse_entities(
        r#"{ "classname" "target_speaker" "origin" "0 0 0" "noise0" "ambient/strange2.wav" "wait" "30" "randomwait" "3" "spawnflags" "0" "targetname" "Bell" }"#,
    );
    let wait_speakers = parse_target_speakers(&wait_entities);
    assert_eq!(wait_speakers.len(), 1);
    assert!((wait_speakers[0].tradius - 30.0).abs() < 1e-6);
    assert_eq!(wait_speakers[0].targetname.as_deref(), Some("bell"));
    assert!(!wait_speakers[0].loop_active);
}

#[test]
fn trigger_hurt_start_off_and_toggle_respects_spawnflags() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let submodels = vec![
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-32.0, -32.0, -32.0],
            bounds_max: [32.0, 32.0, 32.0],
            origin: [0.0; 3],
            radius: 32.0,
            source_words: [0; 3],
        },
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-16.0, -16.0, 0.0],
            bounds_max: [16.0, 16.0, 64.0],
            origin: [0.0; 3],
            radius: 16.0,
            source_words: [0; 3],
        },
    ];
    let entities = concat!(
        r#"{ "classname" "trigger_hurt" "model" "*1" "dmg" "25" "spawnflags" "3" "targetname" "hurt_toggle" }"#,
    );
    let (_, _, hurts) = parse_map_triggers(entities.as_bytes(), &submodels);
    map.hurts = hurts;
    assert_eq!(map.hurts.len(), 1);
    assert!(!map.hurts[0].active, "START_OFF (1) should disable trigger_hurt initially");
    assert!(map.check_hurt([0.0, 0.0, 8.0]).is_none());

    map.trigger_targets("hurt_toggle");
    assert_eq!(map.check_hurt([0.0, 0.0, 8.0]), Some((25, 0.1)));

    map.trigger_targets("hurt_toggle");
    assert!(map.check_hurt([0.0, 0.0, 8.0]).is_none(), "TOGGLE (2) should allow toggling off again");
}

#[test]
fn guards_healing_beams_preserve_negative_damage() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let healing: Vec<_> = map.hurts.iter().filter(|h| h.damage < 0).collect();
    assert_eq!(healing.len(), 4, "Guards.slv should load 4 stand-in healing beams near the flags");
    for h in healing {
        assert_eq!(h.damage, -2);
        assert_eq!(h.interval, 1.0);
        assert!(h.active);
    }
    assert_eq!(map.check_hurt([-2624.0, 256.0, 280.0]), Some((-2, 1.0)));
    assert_eq!(map.check_hurt([2624.0, -128.0, 280.0]), Some((-2, 1.0)));
}

#[test]
fn func_train_waits_and_teleports_on_path_corner_flags() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let submodels = vec![
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-1000.0; 3],
            bounds_max: [1000.0; 3],
            origin: [0.0; 3],
            radius: 1000.0,
            source_words: [0; 3],
        },
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-10.0, -10.0, -10.0],
            bounds_max: [10.0, 10.0, 10.0],
            origin: [0.0; 3],
            radius: 10.0,
            source_words: [0; 3],
        },
    ];
    let entities = concat!(
        r#"{ "classname" "func_train" "model" "*1" "target" "c1" "speed" "100" }"#, "\n",
        r#"{ "classname" "path_corner" "targetname" "c1" "origin" "0 0 0" "target" "c2" }"#, "\n",
        r#"{ "classname" "path_corner" "targetname" "c2" "origin" "100 0 0" "wait" "0.5" "target" "c3" }"#, "\n",
        r#"{ "classname" "path_corner" "targetname" "c3" "origin" "300 0 0" "spawnflags" "1" "target" "c1" }"#, "\n",
    );
    map.lifts = parse_lifts(entities.as_bytes(), &submodels).into_iter().map(|(_, l)| l).collect();
    assert_eq!(map.lifts.len(), 1);
    let mut feet = [0.0, 0.0, 500.0];
    let mut vel = [0.0; 3];
    map.step_lifts(&mut feet, &mut vel, 1.0);
    // Reached c2 (wait=0.5), should now be waiting at c2.
    assert!(map.lifts[0].waypoint_wait > 0.4, "train should pause at c2 wait=0.5");
    map.step_lifts(&mut feet, &mut vel, 0.6);
    // Wait expired -> advances past teleport c3 back to c1!
    assert_eq!(map.lifts[0].waypoint_wait, 0.0);
    assert_eq!(map.lifts[0].waypoint_idx, 2, "should teleport to c3");
    assert!((map.lifts[0].bounds_min[0] - 300.0).abs() < 1e-4, "train bounds_min should align to c3 origin");
    let enter_map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert_eq!(enter_map.ground_surface_material([137.0, 900.0, 31.0]), None);
    let mut down_vel = [0.0f32, 0.0, -300.0];
    project_ground_velocity(&mut down_vel, [0.0, 0.0, 1.0]);
    assert!(down_vel[2].abs() < 1e-4, "project_ground_velocity must not reflect downward velocity upward: {down_vel:?}");

    let mut seed = 0x1234_5678u32;
    let mut next_u32 = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let mut feet = [-224.0f32, -384.0, 3.0];
    let mut vel = [0.0f32; 3];
    let mut grounded = false;
    let mut hold_left = 0u32;
    let mut wait_left = 5u32;
    let mut wish = [0.0f32, 0.0];
    for step in 0..3_000 {
        if step % 37 == 0 {
            let ang = ((next_u32() >> 16) as f32 / 65535.0) * std::f32::consts::TAU;
            wish = if (next_u32() & 3) == 0 { [0.0, 0.0] } else { [ang.cos(), ang.sin()] };
        }
        if hold_left > 0 {
            hold_left -= 1;
        } else if wait_left > 0 {
            wait_left -= 1;
            if wait_left == 0 {
                hold_left = 1 + (next_u32() % 12);
                wait_left = 20 + (next_u32() % 60);
            }
        }
        let jump = hold_left > 0;
        let dt = 0.004 + ((next_u32() >> 16) as f32 / 65535.0) * 0.025;
        let pre_vz = vel[2];
        enter_map.step_player(&mut feet, &mut vel, &mut grounded, wish, jump, false, 0.0, dt);
        assert!(
            jump || vel[2] <= pre_vz + 20.0 || vel[2] <= 5.0,
            "unexpected upward bounce without jump at step={step}: pre_vz={pre_vz} -> vz={} feet={feet:?}",
            vel[2]
        );
    }
}

#[test]
fn refinery_crane_moves_between_waypoints_and_door_frame_does_not_stick() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(!map.lifts.is_empty());
    let mut feet = [342.0f32, -379.0, -1.0];
    let mut vel = [0.0f32; 3];
    let mut grounded = false;
    let (sy, cy) = 105.0f32.to_radians().sin_cos();
    for frame in 0..60 {
        let jump = frame == 3 || frame == 4;
        map.step_player(&mut feet, &mut vel, &mut grounded, [cy, sy], jump, false, 0.0, 1.0 / 60.0);
    }
    let mid = feet;
    for _ in 0..45 {
        map.step_player(&mut feet, &mut vel, &mut grounded, [-cy, -sy], false, false, 0.0, 1.0 / 60.0);
    }
    let moved_back = ((feet[0] - mid[0]).powi(2) + (feet[1] - mid[1]).powi(2)).sqrt();
    assert!(feet[2] < 5.0 && moved_back > 20.0, "jumping into Refinery door frame should not freeze in mid-air: mid={mid:?} feet={feet:?} moved_back={moved_back}");

    // Crane (func_train) should stay above z=24 and smoothly move back up after its 5s wait.
    let mut dummy_feet = [0.0f32; 3];
    let mut dummy_vel = [0.0f32; 3];
    let mut min_z = f32::INFINITY;
    for _ in 0..50 {
        map.step_lifts(&mut dummy_feet, &mut dummy_vel, 0.1);
        min_z = min_z.min(map.lifts[0].bounds_min[2] + map.lifts[0].direction[2] * map.lifts[0].offset);
    }
    assert!(min_z >= 30.0, "Refinery crane should not go through the floor: min_z={min_z}");
    // Wait 5s at bottom, then verify it moves back upward smoothly (not snapping).
    for _ in 0..55 {
        map.step_lifts(&mut dummy_feet, &mut dummy_vel, 0.1);
    }
    let z_after_wait = map.lifts[0].bounds_min[2] + map.lifts[0].direction[2] * map.lifts[0].offset;
    assert!(z_after_wait > 32.0 && z_after_wait < 120.0, "Refinery crane should move back up smoothly: z={z_after_wait}");
}

#[test]
fn area_portal_graph_toggles_connectivity_with_ref_counts() {
    let mut graph = AreaPortalGraph {
        num_areas: 3,
        connections: vec![0; 9],
        area_flood: vec![0; 3],
    };
    graph.rebuild_flood();
    assert!(!graph.areas_connected(0, 1));
    assert!(!graph.areas_connected(1, 2));
    graph.set_portal(0, 1, true);
    graph.set_portal(1, 2, true);
    assert!(graph.areas_connected(0, 2));
    graph.set_portal(0, 1, false);
    assert!(!graph.areas_connected(0, 1));
    assert!(graph.areas_connected(1, 2));
}

#[test]
fn third_person_camera_clamps_pitch_and_backs_off() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let eye = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + super::super::PLAYER_EYE_HEIGHT];
    let (cam, out_yaw, out_pitch) = map.calculate_third_person_camera(eye, map.spawn_yaw - 90.0, 80.0, 50.0, 0.0);
    assert!((out_yaw - (map.spawn_yaw - 90.0)).abs() < 1e-4);
    assert!(out_pitch.is_finite() && out_pitch.abs() <= 89.0);
    assert_ne!(cam, eye);
}

#[test]
fn dropped_weapon_slots_survive_frame_cleanup_and_cool_down_after_collection() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.join("Maps").is_dir() { return; }
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).unwrap();
    map.pickups.clear();
    map.entity_slots.time = 4.;
    let spawn = map.spawn_pos;
    map.drop_weapon_at(spawn, 5, 10);
    let slot = map.pickups[0].entity_slot.unwrap();
    let slots: Vec<_> = map.pickups.iter().filter_map(|p| p.entity_slot).collect();
    map.entity_slots.finish_frame(4., slots.into_iter());
    map.entity_slots.time = 7.;
    let other = map.entity_slots.allocate(7.).unwrap();
    assert_ne!(other, slot);
    let origin = map.pickups[0].origin;
    assert_eq!(map.step_pickups(origin, 100, 0, 0.05).len(), 1);
    assert!(map.pickups.is_empty());
    assert_ne!(map.entity_slots.allocate(9.), Some(slot));
    assert_eq!(map.entity_slots.allocate(9.01), Some(slot));
}

#[test]
fn drop_weapon_at_spawns_one_shot_pickup_and_despawns_after_45s() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let before = map.pickups.len();
    let spawn = map.spawn_pos;
    map.drop_weapon_at(spawn, 0, 99);
    assert_eq!(map.pickups.len(), before);
    map.drop_weapon_at(spawn, 2, 10);
    assert_eq!(map.pickups.len(), before + 1);
    assert!(matches!(map.pickups.last().unwrap().kind, super::super::PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 }));
    assert!(map.step_pickups([0.0; 3], 100, 0, 45.0).is_empty());
    assert_eq!(map.pickups.len(), before);
}

#[test]
fn load_local_player_model_resolves_model_and_team_skin() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let mut uploaded = Vec::new();
    assert!(map.load_local_player_model(&data_dir, b"lr300", true, Some(b"1"), |tex| {
        uploaded.push(String::from_utf8_lossy(tex).into_owned());
        Some(42)
    }));
    let model = map.local_player_model.as_ref().expect("local player model loaded");
    assert_eq!(model.model.texture_id, 42);
    assert!(uploaded.iter().any(|t| t.to_ascii_lowercase().contains("blue")), "expected blue team skin, got {uploaded:?}");
    assert!(super::super::is_robotic_player_model(b"lr300"));
    assert!(!super::super::is_robotic_player_model(b"baster"));
}

#[test]
fn spawn_player_gibs_creates_type6_gib_fragments() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    assert_eq!(map.gib_models.len(), 8, "shipped human gibs table should load 8 models");
    assert_eq!(map.robot_gib_models.len(), 8, "shipped lr300 gibs table should load 8 models");
    assert_eq!(map.impact_anims.mark_blood.len(), 4, "BloodMark0..3 should load");
    assert_eq!(map.impact_anims.mark_oil.len(), 4, "OilMark0..3 should load");
    assert_ne!(map.impact_anims.mark_blood_flow, 0, "markBloodFlow0 should load");
    assert!(map.impact_anims.blood_trail.iter().all(Option::is_some), "BloodTrail0..1 should load");
    assert_eq!(map.impact_anims.blood.len(), 5);
    assert_eq!(map.impact_anims.oil.len(), 5);
    for kind in [WorldEffectKind::BloodTrail, WorldEffectKind::OilTrail] {
        map.spawn_world_effect(kind, map.spawn_pos, None, 2.0);
    }
    map.advance_world_effects(3.5);
    {
        let effects = map.world_effects.borrow();
        assert!(matches!(&effects[..], [
            MovingWorldEffect::BloodTrail(BloodTrail { oil: false, .. }),
            MovingWorldEffect::BloodTrail(BloodTrail { oil: true, .. }),
        ]));
    }
    map.advance_world_effects(4.0);
    assert!(map.world_effects.borrow().is_empty());
    assert!(map.debris_fragments.borrow().is_empty());
    map.spawn_player_gibs(map.spawn_pos);
    {
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 8);
        assert!(frags.iter().all(|f| matches!(f.kind, super::super::DebrisKind::Gib(i) if i < map.gib_models.len())));
    }
    map.debris_fragments.borrow_mut().clear();
    map.spawn_player_gibs_ex(map.spawn_pos, true);
    {
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 8);
        assert!(frags.iter().all(|f| matches!(f.kind, super::super::DebrisKind::RobotGib(i) if i < map.robot_gib_models.len())));
    }
}

#[test]
fn bot_gibbing_matches_og_threshold_and_corpse_explode() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let bot_pos = [map.spawn_pos[0], map.spawn_pos[1] + 128.0, map.spawn_pos[2]];
    let eye_pos = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 32.0];
    let mk_bot = |health| BotActor {
        entity_id: Default::default(),
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=baster s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: bot_pos,
        yaw: 0.0,
        health,
        armor: 0,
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
        active_weapon: 2,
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

    // 1. PlayerDie (0x10116d40): flGib_health = -50.0.
    //    100 - 149 = -49 -> dead non-gibbed (cDeadflag == 1).
    let mut b1 = mk_bot(100);
    b1.apply_raw_health_damage(149);
    assert_eq!(b1.health, 0);
    assert!(!b1.gibbed);
    assert!(!b1.take_gibbed());
    assert_eq!(b1.take_voice(), Some(BotVoice::Death));

    // Any positive damage on a dead non-gibbed corpse triggers CommitPlayerEntityRespawnState (PlayerExplode).
    b1.apply_raw_health_damage(1);
    assert!(b1.gibbed);
    assert!(b1.take_gibbed());
    assert_eq!(b1.take_voice(), None, "corpse gib must not queue a second death voice");

    // 100 - 150 = -50 -> instant gib on death.
    let mut b2 = mk_bot(100);
    b2.apply_raw_health_damage(150);
    assert_eq!(b2.health, 0);
    assert!(b2.gibbed);
    assert!(b2.take_gibbed());

    // 2. Shotgun burst (16 x 15 dmg) kills and gibs a 100 HP bot on the next pellet; remaining pellets pass through.
    map.bots = vec![mk_bot(100)];
    let mut hits = 0;
    for _ in 0..16 {
        if map.damage_bot_ray_tactical(eye_pos, [0.0, 1.0, 0.0], 512.0, 15, 8, None).is_some() {
            hits += 1;
        }
    }
    assert_eq!(hits, 8, "7 pellets kill (100 -> -5), 8th pellet gibs corpse, 9..16 pass through");
    assert_eq!(map.bots[0].health, 0);
    assert_eq!(map.bots[0].deaths, 1, "gibbing the corpse must not double-count deaths");
    assert!(map.bots[0].gibbed);
    assert!(map.bots[0].take_gibbed());

    // 3. Splash damage uses -50 threshold (not amount >= 50) and gibs corpses on follow-up splash.
    map.bots = vec![mk_bot(100)];
    let rules = super::super::WeaponRulesOverrides::default();
    map.damage_bots_splash_with_rules(bot_pos, 200.0, 102, None, &rules);
    assert_eq!(map.bots[0].health, 0);
    assert!(!map.bots[0].gibbed, "splash leaving raw health > -50 should not instant-gib");
    map.damage_bots_splash_with_rules(bot_pos, 200.0, 20, None, &rules);
    assert!(map.bots[0].gibbed, "follow-up splash must gib non-gibbed corpse");
    assert_eq!(map.bots[0].deaths, 1);

    // 4. Telefrag gibs dead non-gibbed corpses without double-counting kills/deaths.
    map.bots = vec![BotActor { health: 0, gibbed: false, deaths: 1, ..mk_bot(0) }];
    let killed = map.telefrag_bots_at(bot_pos);
    assert!(killed.is_empty());
    assert!(map.bots[0].gibbed);
    assert!(map.bots[0].take_gibbed());
    assert_eq!(map.bots[0].deaths, 1);

    // 5. CopyPlayerToBodyQue (0x101175c0): corpse health = raw_health + 60, gibs at <= 0.
    map.player_corpses.clear();
    map.player_corpse_cursor = 0;
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, -25, true);
    assert_eq!(map.player_corpses[0].health, 35);
    assert!(map.damage_player_corpses_ray(eye_pos, [0.0, 1.0, 0.0], 512.0, 20).is_some());
    assert_eq!(map.player_corpses[0].health, 15);
    assert!(map.take_gibbed_corpses().is_empty());
    assert_eq!(map.damage_player_corpses_ray(eye_pos, [0.0, 1.0, 0.0], 512.0, 15).map(|(_, r)| r), Some(true));
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, true)]);
    assert!(map.player_corpses.is_empty());

    // Splash and telefrag also gib bodyque corpses.
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, 0, false);
    assert_eq!(map.player_corpses[0].health, 60);
    map.damage_player_corpses_splash(bot_pos, 200.0, 80);
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, false)]);
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, 0, false);
    map.telefrag_player_corpses_at(bot_pos);
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, false)]);

    // 6. Closest-hit priority & ServerFireHitscanAndSpawnImpact (0x1011b060) pPlayer_state != NULL blood gate:
    //    bodyque corpse in front of an alive bot absorbs the hit and emits no blood/oil until gibbed.
    let behind_pos = [bot_pos[0], bot_pos[1] + 96.0, bot_pos[2]];
    map.bots = vec![BotActor { feet: behind_pos, health: 100, ..mk_bot(0) }];
    map.player_corpses.clear();
    map.player_corpse_cursor = 0;
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, -30, false);
    assert_eq!(map.player_corpses[0].health, 30);
    let (_, blood, oil) = map.damage_bot_or_corpse_ray_tactical(eye_pos, [0.0, 1.0, 0.0], 512.0, 12, 0, None).unwrap();
    assert!(!blood && !oil, "non-gibbing hit on bodyque corpse must not emit blood/oil");
    assert_eq!(map.bots[0].health, 100, "bot behind bodyque corpse must not be hit");
    assert_eq!(map.player_corpses[0].health, 18);
    let (_, blood, oil) = map.damage_bot_or_corpse_ray_tactical(eye_pos, [0.0, 1.0, 0.0], 512.0, 18, 0, None).unwrap();
    assert!(blood && !oil, "gibbing hit on human bodyque corpse emits blood");
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, false)]);
}

#[test]
fn camera_pitch_matches_original_forward_and_frustum() {
    // enter-sp-2bots, first presented DLL frame and frame 50.
    for (yaw, pitch, expected) in [
        (175.1001, -5.322918, [-0.08504689, -0.99204886, 0.09276886]),
        (10.691, 14.187272, [-0.17984957, 0.95267206, -0.24509203]),
    ] {
        let (forward, right, up) = camera_axes(yaw, pitch);
        for i in 0..3 {
            assert!((forward[i] - expected[i]).abs() < 0.0001);
            assert!((cross3(right, forward)[i] - up[i]).abs() < 0.0001);
        }
        let planes = frustum_planes_world([0.0; 3], yaw, pitch, 0.0, crate::renderer::projection::ViewFov::from_vertical(15.0, 1.0));
        assert!(!aabb_outside_frustum(&planes, expected, expected));
        let opposite = [expected[0], expected[1], -expected[2]];
        assert!(aabb_outside_frustum(&planes, opposite, opposite));
    }
}

#[test]
fn frustum_aabb_culling_rejects_behind_and_outside_bounds() {
    let planes = frustum_planes_world([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, crate::renderer::projection::ViewFov::from_vertical(90.0, 1.0));
    // Directly in front (+Y) should be visible
    assert!(!aabb_outside_frustum(&planes, [-10.0, 50.0, -10.0], [10.0, 70.0, 10.0]));
    // Completely behind (-Y) should be culled
    assert!(aabb_outside_frustum(&planes, [-10.0, -70.0, -10.0], [10.0, -50.0, 10.0]));
    // Far to the right (+X) outside 45-deg half-FOV should be culled
    assert!(aabb_outside_frustum(&planes, [100.0, 10.0, -5.0], [120.0, 20.0, 5.0]));

    // Just above the top edge (z=102..106 at y=100, 90-deg vFOV) is culled without bob,
    // but kept visible when view bob pitches up by 5 degrees or lifts the camera by 6 units.
    let top_edge_min = [-5.0, 99.0, 102.0];
    let top_edge_max = [5.0, 101.0, 106.0];
    assert!(aabb_outside_frustum(&planes, top_edge_min, top_edge_max));
    let pitched_planes = frustum_planes_world([0.0, 0.0, 0.0], 0.0, -5.0, 0.0, crate::renderer::projection::ViewFov::from_vertical(90.0, 1.0));
    assert!(!aabb_outside_frustum(&pitched_planes, top_edge_min, top_edge_max));
    let bobbed_planes = frustum_planes_world([0.0, 0.0, 6.0], 0.0, 0.0, 0.0, crate::renderer::projection::ViewFov::from_vertical(90.0, 1.0));
    assert!(!aabb_outside_frustum(&bobbed_planes, top_edge_min, top_edge_max));

    // With +90 deg roll on a 16:9 frustum (tan_v = 1.0, tan_h = 1.777), eye +Y (top) points
    // toward world +X and eye -X (left) points toward world +Z.
    let unrolled_wide = frustum_planes_world([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, crate::renderer::projection::ViewFov::from_vertical(90.0, 16.0 / 9.0));
    let rolled_wide = frustum_planes_world([0.0, 0.0, 0.0], 0.0, 0.0, 90.0, crate::renderer::projection::ViewFov::from_vertical(90.0, 16.0 / 9.0));
    let high_z = [-5.0, 99.0, 150.0];
    let high_z_max = [5.0, 101.0, 155.0];
    assert!(aabb_outside_frustum(&unrolled_wide, high_z, high_z_max));
    assert!(!aabb_outside_frustum(&rolled_wide, high_z, high_z_max));
    let far_x = [150.0, 99.0, -5.0];
    let far_x_max = [155.0, 101.0, 5.0];
    assert!(!aabb_outside_frustum(&unrolled_wide, far_x, far_x_max));
    assert!(aabb_outside_frustum(&rolled_wide, far_x, far_x_max));
}

#[test]
fn parse_portal_cameras_resolves_target_portal_and_rotation() {
    let ents = parse_entities(
        r#"
        {
            "classname" "target_portal"
            "targetname" "cam_dest"
            "origin" "100 200 300"
            "angles" "10 90 0"
        }
        {
            "classname" "func_portal"
            "model" "*1"
            "target" "cam_dest"
            "rotate" "25"
        }
        "#,
    );
    let submodels = vec![
        crate::renderer::formats::slv::Submodel { bounds_min: [0.0; 3], bounds_max: [0.0; 3], origin: [0.0; 3], radius: 0.0, source_words: [0; 3] },
        crate::renderer::formats::slv::Submodel { bounds_min: [0.0; 3], bounds_max: [10.0; 3], origin: [0.0; 3], radius: 10.0, source_words: [0, 0, 1] },
    ];
    let cams = parse_portal_cameras(&ents, &submodels);
    assert_eq!(cams.len(), 1);
    assert_eq!(cams[0].0, 1);
    assert_eq!(cams[0].1.target_origin, [100.0, 200.0, 300.0]);
    assert_eq!(cams[0].1.target_angles, [10.0, 90.0, 0.0]);
    assert_eq!(cams[0].1.rotate_speed, 25.0);
}

#[test]
fn damage_bots_splash_tracks_bot_vs_bot_kills_and_self_suicide() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Gregor m=ron").unwrap(),
    ];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    let spawn = map.bots[0].feet;
    map.bots[0].health = 50;
    map.bots[0].armor = 0;
    map.bots[1].feet = [spawn[0] + 20.0, spawn[1], spawn[2]];
    map.bots[1].health = 40;
    map.bots[1].armor = 0;

    let kills = map.damage_bots_splash_with_rules(
        [spawn[0] + 10.0, spawn[1], spawn[2] + 24.0],
        120.0,
        150,
        Some(0),
        &WeaponRulesOverrides::default(),
    );
    assert_eq!(kills, vec![(0, 0), (0, 1)]);
    assert_eq!(map.bots[0].health, 0);
    assert_eq!(map.bots[1].health, 0);
    // Bot 0 suicided (-1) and killed bot 1 (+1) -> net 0 frags, 1 death each.
    assert_eq!(map.bots[0].frags, 0);
    assert_eq!(map.bots[0].deaths, 1);
    assert_eq!(map.bots[1].deaths, 1);
}

#[test]
fn target_bot_under_crosshair_and_telefrag_work_as_expected() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    let bpos = map.bots[0].feet;
    assert_eq!(
        map.target_bot_under_crosshair([bpos[0] - 80.0, bpos[1], bpos[2] + 32.0], [1.0, 0.0, 0.0], 512.0),
        Some(0),
    );
    assert_eq!(map.telefrag_bots_at(bpos), vec![0]);
    assert_eq!(map.bots[0].health, 0);
    assert_eq!(map.bots[0].deaths, 1);
}

#[test]
fn armor_pickups_cap_at_200_even_from_197() {
    let (_, combat) = pickup_spec_for_classname("item_armor_combat").unwrap();
    let (_, jacket) = pickup_spec_for_classname("item_armor_jacket").unwrap();
    let (_, body) = pickup_spec_for_classname("item_armor_body").unwrap();
    assert_eq!(combat, PickupKind::Armor { amount: 50, max_armor: 200 });
    assert_eq!(jacket, PickupKind::Armor { amount: 25, max_armor: 200 });
    assert_eq!(body, PickupKind::Armor { amount: 100, max_armor: 200 });
    assert_eq!(jacket.og_classname(), "item_armor_jacket");
    assert_eq!(combat.og_classname(), "item_armor_combat");
    assert_eq!(body.og_classname(), "item_armor_body");
}

#[test]
fn pickup_respawn_delays_and_ammo_values_match_original() {
    assert_eq!(PickupKind::Armor { amount: 50, max_armor: 200 }.respawn_delay(), 20.0);
    assert_eq!(PickupKind::Health { amount: 25, overheal: false }.respawn_delay(), 30.0);
    assert_eq!(PickupKind::Health { amount: 100, overheal: true }.respawn_delay(), 120.0);
    assert_eq!(PickupKind::Weapon { weapon_idx: 5, ammo_amount: 5 }.respawn_delay(), 10.0);
    assert_eq!(PickupKind::Weapon { weapon_idx: 8, ammo_amount: 100 }.respawn_delay(), 90.0);
    assert_eq!(PickupKind::Powerup(PowerupKind::Fatality).respawn_delay(), 120.0);
    assert_eq!(pickup_spec_for_classname("weapon_supersonic").unwrap().1, PickupKind::Weapon { weapon_idx: 8, ammo_amount: 100 });
    assert_eq!(pickup_spec_for_classname("ammo_bullets").unwrap().1, PickupKind::Ammo { weapon_idx: 1, amount: 50 });
    assert_eq!(pickup_spec_for_classname("ammo_rockets").unwrap().1, PickupKind::Ammo { weapon_idx: 5, amount: 5 });
    assert_eq!(pickup_spec_for_classname("item_health_small").unwrap().1, PickupKind::Health { amount: 10, overheal: false });
    assert_eq!(pickup_spec_for_classname("item_health").unwrap().1, PickupKind::Health { amount: 25, overheal: false });
    assert_eq!(pickup_spec_for_classname("item_health_large").unwrap().1, PickupKind::Health { amount: 50, overheal: false });
    assert_eq!(pickup_spec_for_classname("item_health_mega").unwrap().1, PickupKind::Health { amount: 100, overheal: true });
    assert_eq!(pickup_spec_for_classname("item_health_small").unwrap().1.simple_icon_name(), "si_health_t");
    assert_eq!(pickup_spec_for_classname("item_health").unwrap().1.simple_icon_name(), "si_health_s");
    assert_eq!(pickup_spec_for_classname("item_health_large").unwrap().1.simple_icon_name(), "si_health_l");
    assert_eq!(pickup_spec_for_classname("item_health_mega").unwrap().1.simple_icon_name(), "si_health_h");
    assert_eq!(pickup_spec_for_classname("item_armor_combat").unwrap().1.simple_icon_name(), "si_armor_1");
    assert_eq!(pickup_spec_for_classname("item_armor_body").unwrap().1.simple_icon_name(), "si_armor_2");
    assert_eq!(pickup_spec_for_classname("weapon_supersonic").unwrap().1.simple_icon_name(), "si_sonic");
    assert_eq!(pickup_spec_for_classname("weapon_pistol").unwrap().1.simple_icon_z_offset(), 0.0);
    assert_eq!(pickup_spec_for_classname("ammo_bullets").unwrap().1.simple_icon_z_offset(), 27.0);
    assert_eq!(pickup_spec_for_classname("item_armor_body").unwrap().1.simple_icon_z_offset(), 38.0);
    assert_eq!(pickup_spec_for_classname("item_health_small").unwrap().1.simple_icon_z_offset(), 20.0);
}

#[test]
fn trial_installation_fatality_pickup_overlaps_player_via_item_aabb() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let data = Path::new(&data);
    let mut map = load_slv_map("trial", &data.join("Maps"), Some(data), |_| Some(1))
        .expect("load trial.slv");
    let idx = map
        .pickups
        .iter()
        .position(|p| {
            p.kind == PickupKind::Powerup(PowerupKind::Fatality)
                && (p.origin[0] - 1248.0).abs() < 4.0
                && (p.origin[1] - 592.0).abs() < 4.0
        })
        .expect("trial.slv should contain item_fatality near (1248, 592, -224)");
    let item = &map.pickups[idx];
    eprintln!(
        "trial item_fatality: origin={:?} mins={:?} maxs={:?} abs_max_z={}",
        item.origin,
        item.mins,
        item.maxs,
        item.origin[2] + item.maxs[2]
    );
    assert!(
        item.origin[2] + item.maxs[2] >= -193.0,
        "item_fatality AABB should reach player feet at z=-193"
    );
    let collected = map.step_pickups([1254.0, 602.0, -193.0], 100, 0, 0.016);
    assert_eq!(collected, vec![PickupKind::Powerup(PowerupKind::Fatality)]);
}

#[test]
fn bot_animation_slots_use_weapon_specific_standing_and_running_actions() {
    let make_action = |name: &[u8]| crate::renderer::formats::sma::Action {
        name: name.to_vec(),
        frame_time: Some(0.1),
        track_count: 1,
        tracks: vec![crate::renderer::formats::sma::BoneTrack {
            bone_name: b"Legs".to_vec(),
            keys: vec![crate::renderer::formats::sma::KeyFrame {
                frame: 5, flags: 0, rotation: [0.0; 3], translation: [0.0; 3],
            }],
        }],
    };
    let actions = vec![
        make_action(b"staying_legs"),
        make_action(b"running_legs"),
        make_action(b"staying_pistol"),
        make_action(b"running_pistol2"),
        make_action(b"staying_shotgun2"),
        make_action(b"running_shotgun2"),
    ];
    let stay = bot_animation_slots(&actions, [0.0, 0.0, 0.0], 0.25, None, 2, 0.0).unwrap();
    assert!(actions[stay[1].action_index].name.eq_ignore_ascii_case(b"staying_shotgun2"));
    let run = bot_animation_slots(&actions, [200.0, 0.0, 0.0], 0.25, None, 2, 0.0).unwrap();
    assert!(actions[run[1].action_index].name.eq_ignore_ascii_case(b"running_shotgun2"));
}

#[test]
fn lava_wall_preview_parses_green_sludge_tint() {
    let tokens: Vec<String> = [
        "shinemap", "(", "nolightmap", ")", "params", "(", "sort", "=", "water",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=", "liquids/lava01",
        "procedure", "=", "lava01", "blend", "src_alpha one_minus_src_alpha",
        "rgbgen", "fixed", "(", "0.01", "1", "0.01", "1", ")",
        "texcoordmod", "(", "turbulence", "(", "const", "=", "0", "scale", "=", "0.2",
        "start", "=", "0", "freq", "=", "0.02", ")", "stretch", "(", "form", "=", "1",
        "const", "=", "1", "scale", "=", "0.1", "start", "=", "64", "freq", "=", "0.05", ")", ")", ")",
    ].into_iter().map(str::to_string).collect();
    let (tex, tint) = crate::renderer::formats::resource::lava_wall_preview(&tokens).unwrap();
    assert_eq!(tex, b"liquids/lava01");
    assert_eq!(tint, [0.01, 1.0, 0.01, 1.0]);
}

#[test]
fn pool_n01_water_proc_spec_skips_lightmap_layer() {
    let tokens: Vec<String> = [
        "layer", "0", "(", "map", "=", "$lightmap", ")",
        "layer", "1", "(", "map", "=", "t98/flor05a3",
        "procedure", "=", "proforpool01", "blend", "dst_color zero", ")",
    ].into_iter().map(str::to_string).collect();
    assert_eq!(
        water_proc_spec(&tokens),
        Some((b"t98/flor05a3".to_vec(), "water::proforpool01"))
    );
}

#[test]
fn fontain_blue_90_rotates_var_start_pos_and_spawns_plane_collide_sparks() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let tokens = scripts.get("FontainBlue90").expect("shipped FontainBlue90");
    let cfg = parse_particle_spray_config(tokens).expect("FontainBlue90 ParticleSpray");
    assert_eq!(cfg.mode, ParticleSprayMode::Lines);
    let collide = cfg.collide_plane.as_ref().expect("Collide Plane");
    assert_eq!(collide.plane_offset, [0.0, 0.0, -64.0]);
    assert_eq!(collide.num_sparks, 2);
    assert_eq!(collide.sparks.mode, ParticleSprayMode::Polygons);

    let mut inst = ParticleSprayInstance::new([-188.0, 538.0, -284.0], 270.0, cfg);
    let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
    inst.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    // With angle=270, VarStartPos (0, 12, 0.5) spreads across X rather than staying at x=0.
    assert!(inst.particles.iter().any(|p| !p.is_spark && p.origin[0].abs() > 0.1));
    // Step ~1s so droplets fall 64 units to the pool plane and spawn bouncing sparks.
    for _ in 0..40 {
        inst.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    }
    assert!(inst.particles.iter().any(|p| p.is_spark && p.velocity[2] > 0.0));
}

#[test]
fn enter_walk_down_ramp_from_392_neg360_51_does_not_stick_at_high_fps() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    for dt in [1.0 / 60.0f32, 1.0 / 144.0, 1.0 / 240.0] {
        let mut feet = [392.0, -360.0, 51.0];
        let mut vel = [0.0f32; 3];
        let mut on_ground = false;
        for _ in 0..30 {
            map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
        }
        for _ in 0..(1.0 / dt) as usize {
            map.step_player(&mut feet, &mut vel, &mut on_ground, [1.0, 0.0], false, false, 0.0, dt);
        }
        assert!(feet[0] > 600.0 && feet[2] < -40.0, "got stuck at dt={dt}: feet={feet:?} vel={vel:?}");
    }
}

#[test]
fn corpse_flow_growth_steps_one_unit_per_frame() {
    let mut flow = PoolGrowth {
        normal: [0.0, 0.0, 1.0],
        angle: 0.0,
        radius: PoolGrowth::INITIAL_RADIUS,
        last_time: None,
    };
    assert_eq!(flow.step(0.05), 5.0);
    // Repeated evaluation in the same frame (e.g. mirror pass) does not double-step.
    assert_eq!(flow.step(0.05), 5.0);
    assert_eq!(flow.step(0.10), 6.0);
}

#[test]
fn corpse_flow_expands_once_on_landing_and_bakes_in_place() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |name| {
        Some(if name.eq_ignore_ascii_case(b"blood/blood_7oil") { 2 } else { 1 })
    }).unwrap();
    for (oil, texture) in [(false, 1), (true, 2)] {
        // Drop onto the solid ramp; the spawn platform is a cutout grate.
        let feet = [430.0, -360.0, 60.0];
        map.push_bodyque_corpse(feet, [0.; 3], false, 0., 0., 0., 0, -1, oil, Some(0), [0; 8], None);
        map.emit_corpse_flows(true);
        assert!(map.surface_marks.borrow().is_empty());
        for _ in 0..60 {
            map.step_player_corpses(1.0 / 60.0);
            map.emit_corpse_flows(true);
        }
        let mut marks = map.surface_marks.borrow_mut();
        assert_eq!(marks.len(), 1, "{:?}", map.player_corpses);
        let mut mark = marks.pop().unwrap();
        assert_eq!(mark.tex_id, texture);
        let extent = |m: &SurfaceMark| m.polygons.iter().flat_map(|p| &p.verts)
            .map(|(p, _)| (p[0] - m.origin[0]).hypot(p[1] - m.origin[1])).fold(0.0, f32::max);
        let start = extent(&mark);
        map.update_pool_geometry(&mut mark, 0.4);
        let mid = extent(&mark);
        assert!(start > 0.0 && mid > start && mark.flow.is_some(), "{start} -> {mid} at {:?}", mark.origin);
        map.update_pool_geometry(&mut mark, 1.6);
        assert!(extent(&mark) > mid && mark.flow.is_none());
    }
}

#[test]
fn blood_decal_on_enter_slope_clips_to_sloped_triangle() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    map.impact_anims.mark_blood = vec![1];
    map.splatter_blood_nearby([430.0, -360.0, 10.0], [0.0, 0.0, -1.0], false);
    let marks = map.surface_marks.borrow();
    assert!(!marks.is_empty(), "expected blood mark on slope");
    let mark = marks.last().unwrap();
    assert!(!mark.polygons.is_empty(), "expected clipped polygon");
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for poly in &mark.polygons {
        for &(p, _) in &poly.verts {
            min_z = min_z.min(p[2]);
            max_z = max_z.max(p[2]);
        }
    }
    assert!(max_z - min_z > 2.0, "blood mark on slope should tilt along Z, got z range {min_z}..{max_z}");
}

#[test]
fn decal_and_hyperblaster_effectors_parse_from_shipped_data() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let orient_table = vec![OrientBasis::default()];
    for name in [
        "S/bullet_mrk",
        "S/burn_med_mrk",
        "HB_Mark",
        "HBFly",
        "HBfly_trail",
        "waterBubble0",
        "HBExpWave",
        "PlSprFriend",
    ] {
        let tokens = scripts.get(name).unwrap_or_else(|| panic!("missing effector '{name}'"));
        let spec = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table)
            .unwrap_or_else(|| panic!("failed to parse effector '{name}'"));
        assert!(!spec.frames.is_empty(), "effector '{name}' has no texture frames");
    }
    let tex_dir = data.join("Textures");
    let loaded = crate::renderer::formats::resource::load_named_texture_source(&tex_dir, b"gfx/pulser_ribbon", 32 * 1024 * 1024, 8 * 1024 * 1024);
    eprintln!("gfx/pulser_ribbon: {:?}", loaded.as_ref().map(|t| (t.width, t.height, t.pixels.len())));
    for name in ["polyBeamBlaster0", "polyBeamMgun0", "polyBeamSonic0", "PulserRibbon"] {
        let spec = scripts.get(name).and_then(|t| crate::renderer::formats::resource::parse_poly_blend_spec(t, &orient_table));
        eprintln!("beam '{name}': {spec:?}");
    }
}

#[test]
fn elektra_pulser_ribbon_spawns_and_loads_texture() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |name| {
        if name.eq_ignore_ascii_case(b"gfx/pulser_ribbon") { Some(42) } else { Some(1) }
    }).unwrap();
    eprintln!("pulser_ribbon loaded: {:?}", map.impact_anims.pulser_ribbon.as_ref().map(|(s, f)| (s.width, s.height, s.blend_src, s.blend_dst, f.clone())));
    let test_basis = CameraBasis {
        eye: [0.0, 0.0, 48.0],
        fwd: [0.0, 1.0, 0.0],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        fov_x: 90.0,
    };
    let test_pose = ViewWeaponPose { fire_elapsed: Some(0.1), release_elapsed: None, shotgun_reload: false };
    let barrel = map.view_weapon_barrel_world_pos(7, test_basis, test_pose);
    eprintln!("elektra barrel: {barrel:?}");
    let sonic_barrel = map.view_weapon_barrel_world_pos(8, test_basis, test_pose);
    eprintln!("sonic barrel: {sonic_barrel:?}");
    // Fallback offset when no bone is found is [0.0, 14.0, 44.0].
    assert_ne!(sonic_barrel, [0.0, 14.0, 44.0], "Sonic should resolve Basebone2 instead of fallback offset");
    map.spawn_pulser_ribbon_and_mark(barrel, [0.0, 200.0, 48.0], [0.0, -1.0, 0.0], 1.0);
    let curved = map.curved_effects.borrow();
    eprintln!("curved count: {}, first: {:?}", curved.len(), curved.first().map(|c| (c.p0, c.p1, c.p2, c.p3, c.v1, c.v2, c.radius, c.duration, c.flags, &c.frames)));
    assert_eq!(curved.len(), 1);
}

#[test]
fn walking_diagonally_up_enter_slope_does_not_drift_sideways() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    let wish = [-0.95f32, 0.312];
    let mut feet = [700.0, -360.0, -50.0];
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    for _ in 0..30 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    for _ in 0..60 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, wish, false, false, 0.0, 1.0 / 144.0);
    }
    assert!(on_ground, "player should stay grounded while walking up slope");
    assert!(vel[2].abs() < 1e-4, "grounded slope velocity should flatten Z without upward bounce, got {vel:?}");
    let ratio = vel[1] / vel[0].abs();
    assert!((ratio - (0.312 / 0.95)).abs() < 0.05, "diagonal up-slope movement drifted sideways: ratio={ratio:.3}, vel={vel:?}");
}

#[test]
fn blade_button_triggers_death_doors() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("blade", &data, data.parent(), |_| None).unwrap();
    let death_doors: Vec<usize> = map
        .lifts
        .iter()
        .enumerate()
        .filter(|(_, l)| l.targetname.as_deref() == Some("death"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(death_doors.len(), 2, "expected two func_door lifts targeted by 'death'");
    for &i in &death_doors {
        assert!(!map.lifts[i].automatic, "death doors should not open automatically");
        assert_eq!(map.lifts[i].phase, LiftPhase::Bottom);
    }
    // Step onto button *11 (bounds x: 863..897, y: -17..17, z: -113..-105).
    let mut button_feet = [880.0, 0.0, -106.0];
    let mut vel = [0.0f32; 3];
    map.set_rotator_time(1.0);
    map.step_rotators(&mut button_feet, 1.0 / 60.0);
    for &i in &death_doors {
        assert_eq!(map.lifts[i].phase, LiftPhase::Up, "stepping on red button should open death doors");
    }
    let _ = map.step_lifts(&mut button_feet, &mut vel, 0.1);
    for &i in &death_doors {
        assert!(map.lifts[i].offset > 1.0, "death door should translate open after button press");
    }
    let button_lift_idx = map
        .effect_triggers
        .iter()
        .find(|t| t.is_button && t.target == "death")
        .and_then(|t| t.button_lift)
        .expect("Blade Run red button should be backed by a moving Lift");
    assert!(
        (map.lifts[button_lift_idx].distance - 4.0).abs() < 1e-4,
        "Blade Run button travel should match OG (8.0 inflated height - 4.0 default lip = 4.0), got {}",
        map.lifts[button_lift_idx].distance
    );
    let pressed_z = map.lifts[button_lift_idx].translation()[2];
    assert!(
        pressed_z < -0.5,
        "stepping on Blade Run button should visually press it down, got translation z={pressed_z}"
    );
    // Advance past the button wait (3.0s) and return travel so it pops back up to rest.
    for _ in 0..80 {
        let _ = map.step_lifts(&mut button_feet, &mut vel, 0.1);
    }
    assert_eq!(map.lifts[button_lift_idx].phase, LiftPhase::Bottom);
    assert!(
        map.lifts[button_lift_idx].translation()[2].abs() < 1e-4,
        "Blade Run button should return back up to rest position"
    );
    let sniper = map
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::Weapon { weapon_idx: 4, .. }))
        .expect("expected sniper rifle pickup on Blade Run");
    assert!(
        sniper.origin[2] > 190.0 && sniper.origin[2] < 240.0,
        "sniper rifle should rest on top of the closed death trap doors (~z=193..220), got {:?}",
        sniper.origin
    );
    // Blade Run mega medkit (EQU.ses 'medikithuge') omits RgbGen, so OG renders it Identity (unlit white)
    // instead of applying directional LightingDiffuse shading (0x200747d0 flag 0x8000000 / 0x2004a2d0 mode 0).
    let medkit = map
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::Health { amount: 100, overheal: true }))
        .expect("expected mega medkit pickup on Blade Run");
    assert!(
        !map.pickup_models[medkit.model_index].lighting_diffuse,
        "medikithuge omits RgbGen=LightingDiffuse and should render Identity"
    );
}

#[test]
fn blade_jump_pads_have_arrow_layers() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut next_id = 1u32;
    let map = load_slv_map("blade", &data, data.parent(), |_| {
        let id = next_id;
        next_id += 1;
        Some(id)
    }).unwrap();
    let anim_count = map.surfaces.iter()
        .filter(|s| s.extra_wall_layers.iter().any(|l| l.animation.is_some()))
        .count();
    assert_eq!(anim_count, 10, "expected all 10 JumpArowN04 jump pads to load with animated arrow layers");
}

#[test]
fn cross_jump_pads_load_over_flare_n01_additive_blue_stars() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut next_id = 1u32;
    let map = load_slv_map("Cross", &data, data.parent(), |_| {
        let id = next_id;
        next_id += 1;
        Some(id)
    }).unwrap();
    let star_pads: Vec<_> = map.surfaces.iter()
        .filter(|s| matches!(s.blend, SurfaceBlend::Additive)
            && s.animation.as_ref().is_some_and(|a| a.frames.len() == 6 && (a.frame_seconds - 0.05).abs() < 1e-5)
            // Fixed RGB is truncated to bytes by wall_tint before modulation.
            && (s.tint[0] - 25.0 / 255.0).abs() < 1e-5
            && (s.tint[1] - 0.2).abs() < 1e-5
            && (s.tint[2] - 1.0).abs() < 1e-5
            && s.cull_mode == 2)
        .collect();
    assert_eq!(star_pads.len(), 3, "expected all 3 OverFlareN01 blue star jump pads in Cross.slv");
}

#[test]
fn cross_medkit_trigger_opens_rotating_doors() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Cross", &data, data.parent(), |_| Some(1)).unwrap();
    let open01_indices: Vec<usize> = map.rotators.iter().enumerate()
        .filter(|(_, r)| r.targetname.as_deref() == Some("open01") && r.door_target_angle.is_some())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(open01_indices.len(), 2, "expected 2 func_door_rotating gates with targetname open01");
    for &i in &open01_indices {
        assert!(!map.rotators[i].door_automatic, "targeted doors should wait for trigger_multiple");
        assert_eq!(map.rotators[i].door_angle, 0.0);
        assert_eq!(
            map.rotators[i].sounds,
            MoverSoundSet::default(),
            "func_door_rotating open01 gate {i} should have no default sounds (OG 0x10071df0)"
        );
    }

    // Step player into trigger_multiple *5 (-1184..-1120, -640..-512, 288..384).
    let mut feet = [-1152.0f32, -576.0, 296.0];
    let _ = map.step_rotators(&mut feet, 0.2);
    let (one_shots, loops) = map.take_rotator_sounds();
    assert!(one_shots.is_empty(), "open01 rotating gates should not emit one-shot door sounds: {one_shots:?}");
    assert!(loops.is_empty(), "open01 rotating gates should not emit looping door sounds: {loops:?}");
    for &i in &open01_indices {
        assert!(
            map.rotators[i].door_angle > 10.0,
            "open01 gate {i} should swing open after entering trigger_multiple: angle={}",
            map.rotators[i].door_angle
        );
    }
}

#[test]
fn domination_scoring_uses_total_over_owned_interval() {
    let mut clock = DominationClock::default();
    let mut scores = [0, 0];
    let mut points = [1, 0, 0].map(|owner_team| DominationPoint { origin: [0.0; 3], owner_team });
    clock.step(4.0, &points, &mut scores);
    clock.step(1.0, &points, &mut scores); // arm at 5 for 11
    points[1].owner_team = 1;
    points[2].owner_team = 1;
    clock.step(6.0, &points, &mut scores); // equality, no rescaling
    clock.step(0.05, &points, &mut scores); // between polls
    assert_eq!(scores, [0, 0]);
    clock.step(0.05, &points, &mut scores);
    assert_eq!(scores, [1, 0]);
    clock.step(2.1, &points, &mut scores);
    assert_eq!(scores, [2, 0]);
    points.fill(DominationPoint { origin: [0.0; 3], owner_team: 0 });
    clock.step(10.0, &points, &mut scores);
    points[0].owner_team = 1;
    points[1].owner_team = 2;
    clock.step(0.1, &points, &mut scores); // recapture vs first possession
    assert_eq!(scores, [3, 0]);
    clock.step(30.0, &points, &mut scores); // both due, no catch-up
    assert_eq!(scores, [4, 1]);
}

#[test]
fn domination_waypoint_goal_routes_through_patrol_graph() {
    use crate::engine::bot_logic::PatrolPoint;
    let graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1], ..Default::default() },
        PatrolPoint { origin: [0.0, 200.0, 0.0], neighbors: vec![0, 2], ..Default::default() },
        PatrolPoint { origin: [200.0, 200.0, 0.0], neighbors: vec![1], ..Default::default() },
    ];
    let target = [210.0, 200.0, 0.0];
    // From node 0, first hop toward node 2 must go through corner node 1.
    assert_eq!(domination_next_waypoint_goal(&graph, [5.0, 5.0, 0.0], target), [0.0, 200.0, 0.0]);
    // Once near node 2, steer directly onto the control point origin.
    assert_eq!(domination_next_waypoint_goal(&graph, [195.0, 200.0, 0.0], target), target);
}

#[test]
fn domination_waypoint_goal_does_not_oscillate_across_voronoi_boundary() {
    use crate::engine::bot_logic::PatrolPoint;
    let pp = |origin, neighbors| PatrolPoint {
        origin,
        neighbors,
        radius: 0.0,
        has_trigger_hurt: false,
        has_breakaway: false,
        has_teleport: false,
        has_jumppad: false,
        has_door_trigger: false,
        has_water: false,
        poi_type: 0,
        ladder_dir: None,
        ..Default::default()
    };
    // Mirrors `enter_rmp.map` nodes 274 (1191,941,-222) -> elevator 548 (1407,941,-218) -> 287 (1409,737,-34),
    // while nearby 275 (1321,955,-225) routes back through 274.
    let graph = vec![
        pp([1191.2, 940.7, -222.0], vec![1, 2]), // 0: 274
        pp([1321.4, 955.3, -225.2], vec![0]),    // 1: 275
        pp([1407.0, 940.9, -218.0], vec![3]),    // 2: 548 (elevator)
        pp([1409.0, 737.1, -34.0], vec![]),      // 3: 287 (upper floor)
    ];
    let target = [1408.0, 640.0, -33.0];
    let mut seed = 42u32;
    let og_path = super::super::sim::compute_og_recursive_path(&graph, [1255.0, 941.0, -253.0], target, &mut seed);
    assert_eq!(og_path, vec![[1407.0, 940.9, -218.0], [1409.0, 737.1, -34.0], target]);
    let rd_path = super::super::sim::compute_reverse_dijkstra_path(&graph, [1255.0, 941.0, -253.0], target, |_, _| true);
    assert_eq!(rd_path, vec![[1407.0, 940.9, -218.0], [1409.0, 737.1, -34.0], target]);
    // Unreachable disconnected goal returns empty path in OgRecursive mode.
    let mut seed2 = 7u32;
    let disconnected = vec![pp([0.0, 0.0, 0.0], vec![]), pp([500.0, 0.0, 0.0], vec![])];
    assert!(super::super::sim::compute_og_recursive_path(&disconnected, [0.0, 0.0, 0.0], [500.0, 0.0, 0.0], &mut seed2).is_empty());
}

#[test]
fn domination_blue_teammate_bot_does_not_attack_player() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("blade", &data, data.parent(), |_| Some(1)).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=9 m=kc_301f n=TestBlue").unwrap()];
    let _ = map.spawn_bot_previews(data.parent().unwrap(), &roster, true, |_| Some(1));
    assert_eq!(map.bots.len(), 1);
    let player_feet = [0.0, 0.0, 0.0];
    map.bots[0].feet = [80.0, 0.0, 0.0];
    map.bots[0].fire_cooldown = 0.0;
    let res = map.step_bots_with_rules_and_projectiles(
        player_feet,
        100.0,
        true,
        false,
        0.1,
        None,
        &WeaponRulesOverrides::default(),
        &[],
    );
    assert!(res.player_damage.is_empty(), "Blue teammate bot must not damage player in team mode");
}

#[test]
fn fall_damage_matches_og_compute_and_formula() {
    use super::super::types::{calculate_fall_damage_from_speed, compute_fall_impact_speed, SURF_NO_FALL_DAMAGE};

    // Level floor, standing, dry: speed = 700 -> quantized 700.0
    let spd = compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -700.0], 800.0, false, 0, [0.0, 0.0, 1.0], 0);
    assert_eq!(spd, Some(700.0));

    // Ducking doubles delta in ComputePlayerCrashLandDamage (0x10121b00)
    let duck_spd = compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -350.0], 800.0, true, 0, [0.0, 0.0, 1.0], 0);
    assert_eq!(duck_spd, Some(700.0));

    // Water attenuation: level 1 -> 0.5x, level 2 -> 0.25x, level 3 -> None
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -800.0], 800.0, false, 1, [0.0, 0.0, 1.0], 0), Some(400.0));
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -1000.0], 800.0, false, 2, [0.0, 0.0, 1.0], 0), Some(250.0));
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -1000.0], 800.0, false, 3, [0.0, 0.0, 1.0], 0), None);

    // Surface flag 0x1000000 suppresses fall event
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -1000.0], 800.0, false, 0, [0.0, 0.0, 1.0], SURF_NO_FALL_DAMAGE), None);

    // Threshold: <= 200.0 emits no event
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -200.0], 800.0, false, 0, [0.0, 0.0, 1.0], 0), None);

    // CalculateFallDamageFromSpeed (0x10114480): Arcade linear vs Tactical quadratic
    assert_eq!(calculate_fall_damage_from_speed(600.0, false), 0.0);
    assert!((calculate_fall_damage_from_speed(700.0, false) - 6.0).abs() < 1e-4);
    assert_eq!(calculate_fall_damage_from_speed(570.0, true), 0.0);
    assert!((calculate_fall_damage_from_speed(700.0, true) - 40.0).abs() < 1e-4);
}

#[test]
fn mirror_clip_and_frustum_reflection_helpers() {
    use super::super::render::{aabb_behind_clip_plane, aabb_outside_frustum, frustum_planes_world, reflect_frustum_planes};

    // Clip plane y >= 0
    let clip = [0.0, 1.0, 0.0, 0.0];
    assert!(aabb_behind_clip_plane(clip, [-10.0, -20.0, -10.0], [10.0, -1.0, 10.0]));
    assert!(!aabb_behind_clip_plane(clip, [-10.0, -20.0, -10.0], [10.0, 5.0, 10.0]));
    assert!(!aabb_behind_clip_plane(clip, [-10.0, 1.0, -10.0], [10.0, 20.0, 10.0]));

    // Camera at (0, -100, 0) looking +Y (yaw = 0) at mirror plane y = 0 (normal = (0, -1, 0)).
    // Reflected camera is at (0, +100, 0) looking -Y.
    let planes = frustum_planes_world([0.0, -100.0, 0.0], 0.0, 0.0, 0.0, crate::renderer::projection::ViewFov::from_vertical(90.0, 1.0));
    let refl = reflect_frustum_planes(&planes, [0.0, -1.0, 0.0], [0.0, 100.0, 0.0]);
    // Point behind the reflected camera (y = +150) is outside reflected frustum.
    assert!(aabb_outside_frustum(&refl, [-5.0, 140.0, -5.0], [5.0, 160.0, 5.0]));
    // Point in front of the reflected camera toward the mirror (y = 0) is inside.
    assert!(!aabb_outside_frustum(&refl, [-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]));
}

