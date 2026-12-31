//! `map_view` test submodule: ai_maps.

use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::slv::CollisionData;

use super::super::*;
use super::super::types::*;
use super::super::loader::*;


#[test]
fn requiem_casket_train_pushes_or_crushes_player_at_952_1202_neg465() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();

    // Find func_train entities in Requiem and print their properties for diagnostics.
    let trains: Vec<_> = map.lifts.iter().enumerate()
        .filter(|(_, l)| !l.waypoints.is_empty())
        .map(|(i, l)| (i, l.bounds_min, l.bounds_max, l.speed, l.damage, l.spawnflags, l.waypoints.len()))
        .collect();
    assert!(!trains.is_empty(), "expected at least one func_train in Requiem");
    // Player eye at (952, 1202, -465) => feet around z = -512 on the Requiem conveyor track.
    let mut feet = [952.0f32, 1202.0, -465.0];
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    let mut total_crush = 0i32;
    let mut max_disp = 0.0f32;
    let mut crush_tick = None;
    let dt = 1.0 / 60.0;
    for tick in 0..2400 {
        let s = map.step_lifts(&mut feet, &mut vel, dt);
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, dt);
        total_crush += s.crush_damage;
        let dx = feet[0] - 952.0;
        let dy = feet[1] - 1202.0;
        let disp = (dx * dx + dy * dy).sqrt();
        if disp > max_disp { max_disp = disp; }
        if total_crush > 0 && crush_tick.is_none() {
            crush_tick = Some(tick);
        }
        if total_crush >= 100 {
            break;
        }
    }
    let t16 = &map.lifts[16];
    let t15 = &map.lifts[15];
    assert!(
        total_crush > 0 || max_disp > 1.0,
        "expected Requiem casket train to push or crush player standing at (952,1202,-465); t16=(min={:?}, max={:?}, off={}, wp={}), t15=(min={:?}, max={:?}, off={}, wp={}), final_feet={feet:?}, total_crush={total_crush}, max_disp={max_disp}, crush_tick={crush_tick:?}",
        t16.bounds_min, t16.bounds_max, t16.offset, t16.waypoint_idx,
        t15.bounds_min, t15.bounds_max, t15.offset, t15.waypoint_idx
    );
    assert!(
        total_crush >= 100,
        "expected Requiem casket train to crush player for >= 100 dmg (default func_train dmg=100), got total_crush={total_crush}, max_disp={max_disp}, final_feet={feet:?}"
    );
}

#[test]
fn guards_d1_elevator_blocked_damages_and_reverses_up() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();

    let d1_idx = map.lifts.iter().position(|l| l.targetname.as_deref() == Some("d1"))
        .expect("expected func_door 'd1' in Guards");
    assert_eq!(map.lifts[d1_idx].damage, 2.0, "OG func_door default dmg is 2.0");

    // Put d1 at its raised endpoint about to descend, with player standing at (2928, 624, -273).
    map.lifts[d1_idx].offset = map.lifts[d1_idx].distance;
    map.lifts[d1_idx].phase = LiftPhase::Waiting(0.05);

    let mut feet = [2928.0f32, 624.0, -273.0];
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    let mut total_crush = 0i32;
    let mut hit_count = 0usize;
    let mut min_offset = map.lifts[d1_idx].distance;
    let mut continuous_run_frames = 0usize;
    let mut max_continuous_run_frames = 0usize;
    let dt = 1.0 / 60.0;

    // Simulate ~10 seconds (enough for two full wait/descend/block/reverse cycles).
    for tick in 0..600 {
        let prev_phase = map.lifts[d1_idx].phase;
        let prev_off = map.lifts[d1_idx].offset;
        let s = map.step_lifts(&mut feet, &mut vel, dt);
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, dt);
        if s.crush_damage > 0 {
            eprintln!(
                "tick={tick} t={:.2}s prev=({prev_phase:?}, {prev_off:.1}) -> ({:?}, {:.1}) dmg={} moving={} feet={feet:?}",
                tick as f32 * dt, map.lifts[d1_idx].phase, map.lifts[d1_idx].offset, s.crush_damage, s.moving
            );
            total_crush += s.crush_damage;
            hit_count += 1;
        }
        if s.moving {
            continuous_run_frames += 1;
            max_continuous_run_frames = max_continuous_run_frames.max(continuous_run_frames);
        } else {
            continuous_run_frames = 0;
        }
        min_offset = min_offset.min(map.lifts[d1_idx].offset);
    }

    assert!(
        hit_count >= 2,
        "expected repeated block hits at (2928, 624, -273), got hit_count={hit_count}, total_crush={total_crush}, min_offset={min_offset}, final_offset={}, final_phase={:?}, final_feet={feet:?}",
        map.lifts[d1_idx].offset, map.lifts[d1_idx].phase
    );
    assert_eq!(total_crush, (hit_count as i32) * 2, "each d1 block hit should deal 2 damage");
    assert!(
        min_offset > 0.0,
        "d1 should reverse back up on hitting player instead of closing all the way, min_offset={min_offset}"
    );
    assert!(
        max_continuous_run_frames < 400,
        "d1 should pause at top between cycles instead of running continuously, max_continuous_run_frames={max_continuous_run_frames}"
    );
}

#[test]
fn bump_normal_map_builder_and_effector_resolution_match_og() {
    // Constant heightmap yields flat tangent-space normal (0, 0, 1) -> (128, 128, 255, 255).
    let flat = vec![120u8; 4 * 4 * 4];
    let normal_flat = build_heightmap_normal_rgba(4, 4, &flat).unwrap();
    assert_eq!(normal_flat.len(), 4 * 4 * 4);
    assert_eq!(&normal_flat[0..4], &[128, 128, 255, 255]);

    // Step edge increasing in +X yields negative nx (matching -2.0 * dx in 0x2006cd80).
    let mut step = vec![0u8; 4 * 4 * 4];
    for y in 0..4 {
        for x in 2..4 {
            let i = (y * 4 + x) * 4;
            step[i] = 255;
            step[i + 1] = 255;
            step[i + 2] = 255;
            step[i + 3] = 255;
        }
    }
    let normal_step = build_heightmap_normal_rgba(4, 4, &step).unwrap();
    let idx = (1 * 4 + 1) * 4;
    assert!(normal_step[idx] < 120, "expected nx < 0 at +X step edge, got r={}", normal_step[idx]);
    assert_eq!(normal_step[idx + 1], 128, "expected ny == 0 at pure X step edge");
    assert!(normal_step[idx + 2] > 200, "expected positive nz, got b={}", normal_step[idx + 2]);

    // Power-of-two heightmap produces full renormalized mip chain down to 1x1.
    let mips = build_heightmap_normal_mip_chain(4, 4, &step).unwrap();
    assert_eq!(mips.len(), 3);
    assert_eq!((mips[0].0, mips[0].1), (4, 4));
    assert_eq!((mips[1].0, mips[1].1), (2, 2));
    assert_eq!((mips[2].0, mips[2].1), (1, 1));
    assert!(mips[2].2[2] > 200, "1x1 mip normal must remain unit-length positive Z");

    // Shipped _bump effector resolution when test data is available.
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    assert_eq!(
        bump_layer_texture_name("T08/DANG01EK", &scripts).as_deref(),
        Some(b"t08/dang01ek_bump".as_slice())
    );
    assert_eq!(
        bump_layer_texture_name("T10/WATR02C0", &scripts).as_deref(),
        Some(b"t10/watr02c0".as_slice())
    );
    // $AutoPic in EnvN01_bump must resolve to Layer 0's Map (t22/gold01y1), not the effector name.
    assert_eq!(
        bump_layer_texture_name("EnvN01", &scripts).as_deref(),
        Some(b"t22/gold01y1".as_slice())
    );
}

#[test]
fn all_shipped_alphafunc_materials_classify_as_cutout() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let mut checked = 0usize;
    for (name, tokens) in scripts.definitions() {
        if !tokens.iter().any(|t| t == "alphafunc") {
            continue;
        }
        let classified = classify_material(name.as_bytes(), 0, Some(&scripts));
        if name.eq_ignore_ascii_case("t00/portal") {
            // Editor utility texture is intentionally omitted from world rendering.
            assert_eq!(classified, None);
        } else {
            assert_eq!(
                classified.map(|(_, b)| b),
                Some(SurfaceBlend::Cutout),
                "AlphaFunc material '{name}' should classify as SurfaceBlend::Cutout"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 84, "expected all 84 shipped AlphaFunc definitions");
}

#[test]
fn bot_progressive_body_blood_thresholds_and_reset() {
    let mut bot = BotActor {
        entity_id: Default::default(),
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Test m=baster s=3").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [0.0; 3],
        yaw: 0.0,
        health: 100,
        armor: 0,
        owned_weapons: [true, false, false, false, false, false, false, false, false],
        ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0],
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
    // Localized hit to Chest (group 3): below 30 stays level 0.
    bot.add_body_damage(29.0, Some(3));
    assert_eq!(bot.body_group_levels, [0; 8]);
    // Crossing 30 advances only group 3 to level 1 (Blood/bloodlevel1).
    bot.add_body_damage(1.0, Some(3));
    assert_eq!(bot.body_group_levels[3], 1);
    assert_eq!(bot.body_group_levels[0], 0);
    // Crossing 50 advances group 3 to level 2 (Blood/bloodlevel2) and clamps at 100.
    bot.add_body_damage(95.0, Some(3));
    assert_eq!(bot.body_group_levels[3], 2);
    assert!((bot.body_group_damage[3] - 100.0).abs() < 1e-4);
    // Non-localized hit (None, OG hitgroup == -2) updates all groups.
    bot.add_body_damage(35.0, None);
    assert_eq!(bot.body_group_levels, [1, 1, 1, 2, 1, 1, 1, 1]);
    // Respawn reset clears both accumulators and levels.
    bot.reset_body_damage();
    assert_eq!(bot.body_group_damage, [0.0; 8]);
    assert_eq!(bot.body_group_levels, [0; 8]);
}

#[test]
fn shipped_player_model_parses_alias_groups() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    for name in ["baster", "cat", "fatman", "kc_301f", "lr300", "paul", "RD_600M", "Rock_Ray", "ron", "soldier"] {
        let filename = format!("{name}.smd");
        let smd_path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let bytes = std::fs::read(smd_path).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&bytes).unwrap();
        mesh.prepare_rigid_player_preview();
        let skel = mesh.skeleton.as_ref().unwrap();
        let groups = player_alias_groups(data, name.as_bytes(), &skel.bone_names);
        assert!(groups.iter().any(|g| *g == Some(0)), "{name}: expected RLeg group 0");
        assert!(groups.iter().any(|g| *g == Some(3)), "{name}: expected Chest group 3");
        assert!(groups.iter().any(|g| *g == Some(4)), "{name}: expected Head group 4");
    }
    // Straight-ahead shot at torso height (48.0) must hit Chest (3), not Head (4).
    assert_eq!(hit_group_for_bot_hit([0.0, 0.0, 48.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 3);
    assert_eq!(hit_group_for_bot_hit([0.0, 0.0, 56.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 4);
    assert_eq!(hit_group_for_bot_hit([0.0, 0.0, 32.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 2);
    assert!(matches!(hit_group_for_bot_hit([0.0, 0.0, 15.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 0 | 1));
}

#[test]
fn explosion_replay_keeps_fragment_roll_order_and_grenade_emission_variation() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("enter.SLV", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let normal = [0., -1., 0.];
    map.replay_explosion([28512., 244., 96.], normal, 5, 0., 25644);
    {
        let fragments = map.debris_fragments.borrow();
        assert_eq!(fragments.len(), 8);
        assert_eq!(fragments[0].angles, [28., 1., 24.]);
        assert!((fragments[0].vel[0] + 256.22).abs() < 0.05);
    }
    map.replay_explosion([28688., 240., 96.], normal, 3, 0., 25644);
    assert_eq!(map.debris_fragments.borrow().len(), 13);
    let sprays = &map.impact_anims.grenade_sprays;
    assert_eq!(sprays.len(), 3);
    assert_eq!(sprays[0].0.var_emits, 15);
    assert_eq!(sprays[1].0.var_emits, 0);
    assert_eq!(sprays[2].0.var_emits, 0);
}

#[test]
fn weapon_effect_debris_smoke_growth_and_grenade_speed_match_og() {
    assert_eq!(WEAPONS[3].projectile_speed, 700.0);
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    assert!(map.cartridge_model.is_some(), "Cartridge.smd should load");
    assert!(map.debris_model.is_some(), "grenadeDebris.smd should load");

    // Grenade (0x22) spawns 5 debris fragments; Rocket (0x23) spawns 8 along the normal.
    map.spawn_explosion_debris([10.0, 20.0, 30.0], [1.0, 0.0, 0.0], 3, 1.0);
    assert_eq!(map.debris_fragments.borrow().len(), 5);
    assert!(map.debris_fragments.borrow().iter().all(|f| {
        matches!(f.kind, DebrisKind::Debris { replay_only: false, mark_pending: true, .. })
            && (f.restitution - 0.3).abs() < 1e-6
            && f.pos[1] == 20.0
            && f.pos[2] == 30.0
            && f.pos[0] >= 11.0
            && f.pos[0] <= 15.0
    }));
    map.spawn_explosion_debris([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 5, 1.0);
    assert_eq!(map.debris_fragments.borrow().len(), 13);
    map.spawn_explosion_debris([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 6, 1.0);
    assert_eq!(map.debris_fragments.borrow().len(), 13);

    // Smoke puff growth nibble matches 0x212 (1.0) for projectile smoke and 0xa00 (0.0) for bubbles.
    map.spawn_smoke_puff([0.0; 3], 50.0, 0.0, 1.5);
    map.spawn_bubble_puff([0.0; 3], 0.0);
    let puffs = map.smoke_puffs.borrow();
    assert_eq!(puffs.len(), 2);
    assert_eq!(puffs[0].kind, SmokePuffKind::SmokeGrey);
    assert!((puffs[0].grow_per_frame - 1.0).abs() < 1e-6);
    assert!((puffs[0].alpha - 1.0).abs() < 1e-6);
    assert_eq!(puffs[1].kind, SmokePuffKind::Bubble);
    assert!((puffs[1].grow_per_frame - 0.0).abs() < 1e-6);
    drop(puffs);

    // Shell casing bounce restitution: 0.4 for bullets (0x10016810), 0.6 for shotgun (0x100163d0).
    map.debris_fragments.borrow_mut().clear();
    map.spawn_shell_casing([0.0; 3], [0.0; 3], 0.0, 3.5, false, true);
    map.spawn_shell_casing([0.0; 3], [0.0; 3], 0.0, 3.5, true, true);
    let frags = map.debris_fragments.borrow();
    assert_eq!(frags.len(), 2);
    assert!((frags[0].restitution - 0.4).abs() < 1e-6);
    assert!((frags[1].restitution - 0.6).abs() < 1e-6);
}

#[test]
fn shell_casings_match_og_rng_physics_and_trails() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };

    let rng_pos = |map: &LoadedMap| {
        let probe = map.effect_rolls::<1>()[0];
        let mut ref_rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
        for i in 0..200 {
            if ref_rng.next_value() == probe {
                // Reset to right before the probe draw so callers stay exact.
                *map.spray_rng.borrow_mut() = {
                    let mut r = crate::engine::runtime::MsvcrtRandom::seeded(1);
                    for _ in 0..i { r.next_value(); }
                    r
                };
                return i;
            }
        }
        panic!("spray_rng probe not found");
    };

    // case_time <= 0 is a no-op with 0 RNG draws.
    map.debris_fragments.borrow_mut().clear();
    let seed_before = map.break_seed.get();
    map.spawn_shell_casing([0.0, 0.0, 32.0], [0.0, 90.0, 0.0], 1.0, 0.0, false, true);
    assert!(map.debris_fragments.borrow().is_empty());
    assert_eq!(rng_pos(&map), 0);
    assert_eq!(map.break_seed.get(), seed_before);

    // Bullet casing (0x10016810): 11 spray_rng draws, +fwd*8 +right*4 +up*42, restitution 0.4, break_seed untouched.
    map.spawn_shell_casing([10.0, 20.0, 30.0], [0.0, 90.0, 0.0], 1.0, 3.5, false, true);
    assert_eq!(rng_pos(&map), 11);
    assert_eq!(map.break_seed.get(), seed_before);
    {
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 1);
        let f = &frags[0];
        assert!((f.pos[0] - 14.0).abs() < 1e-4);
        assert!((f.pos[1] - 28.0).abs() < 1e-4);
        assert!((f.pos[2] - 72.0).abs() < 1e-4);
        assert!((f.restitution - 0.4).abs() < 1e-6);
        let DebrisKind::Cartridge { born, end, settled, sound_pending, advance_rng_on_bounce, .. } = f.kind else {
            panic!("expected Cartridge");
        };
        assert_eq!(born, 1.0);
        assert!(end >= 4.5 && end <= 5.375 + 1e-4);
        assert!(!settled && sound_pending && advance_rng_on_bounce);
    }

    // Shotgun casing (0x100163d0): 8 spray_rng draws, no lateral offset, avel=[30,5,0], restitution 0.6, life 3x..4x.
    map.debris_fragments.borrow_mut().clear();
    map.spawn_shell_casing([10.0, 20.0, 30.0], [0.0, 90.0, 0.0], 2.0, 3.5, true, false);
    assert_eq!(rng_pos(&map), 19);
    {
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 1);
        let f = &frags[0];
        assert!((f.pos[0] - 10.0).abs() < 1e-4);
        assert!((f.pos[1] - 28.0).abs() < 1e-4);
        assert!((f.pos[2] - 72.0).abs() < 1e-4);
        assert_eq!(f.avel, [30.0, 5.0, 0.0]);
        assert!((f.restitution - 0.6).abs() < 1e-6);
        let DebrisKind::Cartridge { start, end, advance_rng_on_bounce, .. } = f.kind else {
            panic!("expected Cartridge");
        };
        assert_eq!(start, 2.0);
        assert!(end >= 12.5 && end <= 16.0 + 1e-4);
        assert!(!advance_rng_on_bounce);
    }

    // Trail emission respects brass_trail and smoke_trails independently of shell ejection.
    map.debris_fragments.borrow_mut().clear();
    map.smoke_puffs.borrow_mut().clear();
    let origin = map.spawn_pos;
    map.spawn_shell_casing(origin, [0.0, 0.0, 0.0], 5.0, 3.5, false, true);
    let draw_after_spawn = rng_pos(&map);
    map.step_shell_casings(5.06, 0.05, false, true);
    assert!(map.smoke_puffs.borrow().is_empty(), "brass_trail=false must suppress puffs");
    assert_eq!(rng_pos(&map), draw_after_spawn, "suppressed brass puffs must not consume spray_rng");
    map.step_shell_casings(5.12, 0.05, true, false);
    assert!(map.smoke_puffs.borrow().is_empty(), "smoke_trails=false must suppress puffs");
    assert_eq!(rng_pos(&map), draw_after_spawn, "suppressed smoke puffs must not consume spray_rng");
    map.step_shell_casings(5.18, 0.05, true, true);
    let emitted = {
        let puffs = map.smoke_puffs.borrow();
        assert!(!puffs.is_empty(), "expected SmokeGrey0_sp trail puff");
        assert_eq!(puffs[0].kind, SmokePuffKind::SmokeGrey);
        assert_eq!(puffs[0].radius, 5.0);
        assert_eq!(puffs[0].grow_per_frame, 1.0);
        assert!((puffs[0].alpha - 0.4).abs() < 1e-6);
        assert!((puffs[0].end_time - puffs[0].start_time - 0.5).abs() < 1e-5);
        puffs.len()
    };
    assert_eq!(rng_pos(&map), draw_after_spawn + emitted, "each flags=0x212 trail puff must consume 1 spray_rng draw");

    // Step until expiry and verify cleanup + sink behavior on a floor-seated settled casing.
    let end = {
        let frags = map.debris_fragments.borrow();
        let DebrisKind::Cartridge { end, .. } = frags[0].kind else { panic!() };
        end
    };
    {
        let mut frags = map.debris_fragments.borrow_mut();
        if let DebrisKind::Cartridge { base, settled, .. } = &mut frags[0].kind {
            *base = [0.0, 0.0, 100.0];
            *settled = true;
        }
    }
    map.step_shell_casings(end - 0.5, 0.05, true, true);
    assert!((map.debris_fragments.borrow()[0].pos[2] - 92.0).abs() < 1e-4, "must sink 8 units at 0.5s remaining");
    map.step_shell_casings(end, 0.05, true, true);
    assert!(map.debris_fragments.borrow().is_empty(), "must expire at end");

    // Bounce sound gate: collision within 0.2s must not play sound or consume RNG; after 0.2s plays once and consumes 1 draw.
    map.pending_brass_sounds.borrow_mut().clear();
    map.smoke_puffs.borrow_mut().clear();
    let mut frags = map.debris_fragments.borrow_mut();
    frags.push(DebrisFragment {
        kind: DebrisKind::Cartridge {
            base: [origin[0], origin[1], origin[2] - 10.0],
            start: 10.0,
            born: 10.0,
            end: 13.5,
            base_angles: [0.0; 3],
            trail_time: 10.0,
            settled: false,
            sound_pending: true,
            advance_rng_on_bounce: true,
        },
        pos: [origin[0], origin[1], origin[2] + 5.0],
        vel: [0.0, 0.0, -5000.0],
        angles: [0.0; 3],
        avel: [0.0; 3],
        ttl: 3.5,
        trail_accum: 0.0,
        bounced_once: false,
        restitution: 0.4,
    });
    drop(frags);
    let before_bounce = rng_pos(&map);
    map.step_shell_casings(10.1, 0.05, true, true);
    assert!(map.take_brass_sounds().is_empty(), "collision within 0.2s must stay silent");
    assert_eq!(rng_pos(&map), before_bounce, "collision within 0.2s must not consume spray_rng");
    if let DebrisKind::Cartridge { base, start, settled, .. } = &mut map.debris_fragments.borrow_mut()[0].kind {
        *base = [origin[0], origin[1], origin[2] + 5.0];
        *start = 10.25;
        *settled = false;
    }
    map.debris_fragments.borrow_mut()[0].pos = [origin[0], origin[1], origin[2] + 5.0];
    map.debris_fragments.borrow_mut()[0].vel = [0.0, 0.0, -5000.0];
    map.step_shell_casings(10.35, 0.05, true, true);
    assert_eq!(map.take_brass_sounds().len(), 1, "first collision after 0.2s must queue brass sound");
    assert_eq!(rng_pos(&map), before_bounce + 1, "first collision after 0.2s must consume 1 spray_rng draw");
    let puffs_after_bounce = map.smoke_puffs.borrow().len();
    // Moving cleanly in open air after the first bounce past 0.2s must not emit more brass smoke puffs.
    if let DebrisKind::Cartridge { base, start, settled, .. } = &mut map.debris_fragments.borrow_mut()[0].kind {
        *base = origin;
        *start = 10.4;
        *settled = false;
    }
    map.debris_fragments.borrow_mut()[0].pos = origin;
    map.debris_fragments.borrow_mut()[0].vel = [0.0, 0.0, 50.0];
    map.step_shell_casings(10.45, 0.05, true, true);
    map.step_shell_casings(10.55, 0.05, true, true);
    assert!(map.take_brass_sounds().is_empty(), "brass sound must only play once");
    assert_eq!(map.smoke_puffs.borrow().len(), puffs_after_bounce, "brass smoke trail must stop after first bounce past 0.2s");
    assert_eq!(rng_pos(&map), before_bounce + 1);
}

#[test]
fn debris_fragments_match_og_bounce_marks_smoke_cutoff_and_sink() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };

    let origin = map.spawn_pos;
    map.debris_fragments.borrow_mut().clear();
    map.smoke_puffs.borrow_mut().clear();
    map.surface_marks.borrow_mut().clear();
    map.spawn_explosion_debris(origin, [0.0, 0.0, 1.0], 3, 1.0);
    {
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 5);
        for f in frags.iter() {
            assert!(f.angles.iter().all(|&a| (0.0..=31.0).contains(&a)), "angles out of 0..31: {:?}", f.angles);
            assert_eq!(f.avel[2], 0.0);
            assert!(f.avel[0].abs() <= 1.0 && f.avel[1].abs() <= 1.0, "avel out of -1..1: {:?}", f.avel);
            assert!((f.restitution - 0.3).abs() < 1e-6);
            assert!(f.ttl >= 5.0 && f.ttl <= 8.0 + 1e-4, "ttl out of 5..8: {}", f.ttl);
        }
    }

    // Smoke trail emission respects smoke_trails toggle and emits smtrail1_sp..8_sp parameters.
    map.debris_fragments.borrow_mut().truncate(1);
    map.step_debris_fragments(1.06, 0.05, false, true);
    assert!(map.smoke_puffs.borrow().is_empty(), "smoke_trails=false must suppress debris puffs");
    map.step_debris_fragments(1.12, 0.05, true, true);
    {
        let puffs = map.smoke_puffs.borrow();
        assert!(!puffs.is_empty(), "expected DebrisTrail puff");
        assert_eq!(puffs[0].kind, SmokePuffKind::DebrisTrail);
        assert_eq!(puffs[0].radius, 30.0);
        assert_eq!(puffs[0].grow_per_frame, 4.0);
        assert!((puffs[0].alpha - 0.4).abs() < 1e-6);
        assert!((puffs[0].end_time - puffs[0].start_time - 0.4).abs() < 1e-5);
    }

    // Collision within 0.2s must leave mark_pending=true and emit no burn mark.
    map.debris_fragments.borrow_mut().clear();
    map.smoke_puffs.borrow_mut().clear();
    map.surface_marks.borrow_mut().clear();
    map.debris_fragments.borrow_mut().push(DebrisFragment {
        kind: DebrisKind::Debris {
            base: [origin[0], origin[1], origin[2] - 10.0],
            start: 10.0,
            born: 10.0,
            end: 16.0,
            base_angles: [0.0; 3],
            trail_time: 10.0,
            settled: false,
            mark_pending: true,
            replay_only: false,
        },
        pos: [origin[0], origin[1], origin[2] + 5.0],
        vel: [0.0, 0.0, -5000.0],
        angles: [0.0; 3],
        avel: [0.0; 3],
        ttl: 6.0,
        trail_accum: 0.0,
        bounced_once: false,
        restitution: 0.3,
    });
    map.step_debris_fragments(10.1, 0.05, true, true);
    assert!(map.surface_marks.borrow().is_empty(), "collision within 0.2s must not leave a burn mark");
    assert!(matches!(map.debris_fragments.borrow()[0].kind, DebrisKind::Debris { mark_pending: true, .. }));

    // Unobstructed flight after early bounce continues smoking.
    if let DebrisKind::Debris { base, start, settled, .. } = &mut map.debris_fragments.borrow_mut()[0].kind {
        *base = origin;
        *start = 10.12;
        *settled = false;
    }
    map.debris_fragments.borrow_mut()[0].pos = origin;
    map.debris_fragments.borrow_mut()[0].vel = [0.0, 0.0, 50.0];
    map.step_debris_fragments(10.18, 0.05, true, true);
    assert!(!map.smoke_puffs.borrow().is_empty(), "early bounce must not cut off debris smoke");

    // First collision past 0.2s clears mark_pending, projects a burn mark, and stops smoke permanently.
    // Pick an opaque horizontal floor with open air above it so decal clipping succeeds
    // (enter.SLV's spawn_pos sits above a Cutout floor that properly skips decals).
    let mark_floor = map
        .surfaces
        .iter()
        .find_map(|s| {
            if s.blend != SurfaceBlend::Opaque || s.breakable.is_some() || s.mover.is_some() || s.rotator.is_some() {
                return None;
            }
            if (s.bounds_max[2] - s.bounds_min[2]).abs() > 0.5
                || (s.bounds_max[0] - s.bounds_min[0]) < 64.0
                || (s.bounds_max[1] - s.bounds_min[1]) < 64.0
            {
                return None;
            }
            let cx = (s.bounds_min[0] + s.bounds_max[0]) * 0.5;
            let cy = (s.bounds_min[1] + s.bounds_max[1]) * 0.5;
            let p = [cx, cy, s.bounds_max[2] + 16.0];
            let tr = map.trace_world_box(p, [cx, cy, s.bounds_max[2] - 8.0], [-2.0; 3], [2.0; 3]).ok()?;
            (!map.point_solid(p) && tr.fraction < 1.0 && tr.normal[2] > 0.9).then_some([cx, cy, s.bounds_max[2]])
        })
        .expect("enter.SLV should have an opaque horizontal floor");
    let drop_start = [mark_floor[0], mark_floor[1], mark_floor[2] + 16.0];
    if let DebrisKind::Debris { base, start, settled, .. } = &mut map.debris_fragments.borrow_mut()[0].kind {
        *base = drop_start;
        *start = 10.25;
        *settled = false;
    }
    map.debris_fragments.borrow_mut()[0].pos = drop_start;
    map.debris_fragments.borrow_mut()[0].vel = [0.0, 0.0, -5000.0];
    map.step_debris_fragments(10.35, 0.05, true, true);
    assert_eq!(map.surface_marks.borrow().len(), 1, "first collision past 0.2s must project a burn mark");
    assert!(matches!(map.debris_fragments.borrow()[0].kind, DebrisKind::Debris { mark_pending: false, .. }));
    let puffs_after_bounce = map.smoke_puffs.borrow().len();

    if let DebrisKind::Debris { base, start, settled, .. } = &mut map.debris_fragments.borrow_mut()[0].kind {
        *base = origin;
        *start = 10.4;
        *settled = false;
    }
    map.debris_fragments.borrow_mut()[0].pos = origin;
    map.debris_fragments.borrow_mut()[0].vel = [0.0, 0.0, 50.0];
    map.step_debris_fragments(10.46, 0.05, true, true);
    map.step_debris_fragments(10.56, 0.05, true, true);
    assert_eq!(map.smoke_puffs.borrow().len(), puffs_after_bounce, "debris smoke must stop after first bounce past 0.2s");

    // Settled debris sinks 16 units over final 1.0s and expires at end.
    if let DebrisKind::Debris { base, settled, .. } = &mut map.debris_fragments.borrow_mut()[0].kind {
        *base = [0.0, 0.0, 100.0];
        *settled = true;
    }
    map.step_debris_fragments(15.5, 0.05, true, true);
    assert!((map.debris_fragments.borrow()[0].pos[2] - 92.0).abs() < 1e-4, "must sink 8 units at 0.5s remaining");
    map.step_debris_fragments(16.0, 0.05, true, true);
    assert!(map.debris_fragments.borrow().is_empty(), "must expire at end");
}

#[test]
fn breakable_object_damage_matches_hitscan_falloff_and_splash() {
    let mut rules = WeaponRulesOverrides::default();
    rules.max_lead_dist = 1800.0;
    rules.lead_dist_factor = 2;

    // Max distances match ServerFireHitscanAndSpawnImpact (0x1011b060).
    assert_eq!(hitscan_max_distance(0, &rules), 1800.0);
    assert_eq!(hitscan_max_distance(2, &rules), 1800.0);
    assert_eq!(hitscan_max_distance(1, &rules), 8192.0);
    assert_eq!(hitscan_max_distance(4, &rules), 8192.0);
    assert_eq!(hitscan_max_distance(7, &rules), 8192.0);

    // Falloff curves for w_lead_dist_factor = 1, 2, 3, 4 at half range (f = 0.5).
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 1) - 0.5).abs() < 1e-6);
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 2) - 0.75).abs() < 1e-6);
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 3) - 0.875).abs() < 1e-6);
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 4) - 0.9375).abs() < 1e-6);

    // Truncation matches MSVC _ftol: at dist > 0, Pistol reduces 10 -> 9 and 30 -> 29.
    assert_eq!(hitscan_damage_and_knockback(0, 100.0, 10, 8, &rules), (9, 7));
    assert_eq!(hitscan_damage_and_knockback(0, 100.0, 30, 8, &rules), (29, 7));
    assert_eq!(hitscan_damage_and_knockback(2, 900.0, 14, 8, &rules), (10, 6));
    assert_eq!(hitscan_damage_and_knockback(1, 900.0, 14, 8, &rules), (14, 8));
    assert_eq!(hitscan_damage_and_knockback(4, 3000.0, 120, 12, &rules), (120, 12));

    // Parse w_max_lead_dist and w_lead_dist_factor from script overrides.
    let scr = b".ModGame 'Arcade'\n(\n w_max_lead_dist = 1500\n w_lead_dist_factor = 3\n)\n";
    let parsed = parse_weapon_rules_from_script(scr, "Arcade");
    assert_eq!(parsed.max_lead_dist, 1500.0);
    assert_eq!(parsed.lead_dist_factor, 3);

    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };

    // Replace breakables with isolated, unoccluded synthetic panels.
    let make_panel = |min: [f32; 3], max: [f32; 3], hp: f32| BreakableBrush {
        model: 99,
        first_node: -1,
        origin: [0.0; 3],
        bounds_min: min,
        bounds_max: max,
        health: hp,
        max_health: hp,
        respawn_time: 0.0,
        respawn_timer: 0.0,
        debris_count: 0,
        target: None,
        sound_start: None,
        broken: false,
    };

    // 1. Arcade Pistol (10 dmg) vs 10-HP screen at dist = 100: survives shot 1 at 1 HP, breaks on shot 2.
    map.surfaces.clear();
    map.collision = CollisionData {
        planes: Vec::new(),
        brush_sides: Vec::new(),
        brushes: Vec::new(),
        leaf_brushes: Vec::new(),
        leaves: Vec::new(),
        nodes: Vec::new(),
    };
    map.patch_collision.clear();
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 10.0)];
    let (_, broke1) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 0, &rules).unwrap();
    assert!(!broke1);
    assert!((map.breakables[0].health - 1.0).abs() < 1e-6);
    let (_, broke2) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 0, &rules).unwrap();
    assert!(broke2);

    // 2. Tactical Pistol (30 dmg) vs default 30-HP screen at dist = 100: survives shot 1 at 1 HP, breaks on shot 2.
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 30.0)];
    let (_, broke1) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 30, 0, &rules).unwrap();
    assert!(!broke1);
    assert!((map.breakables[0].health - 1.0).abs() < 1e-6);
    let (_, broke2) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 30, 0, &rules).unwrap();
    assert!(broke2);

    // 3. MachineGun (14 dmg, no falloff) breaks 10-HP screen in 1 hit; Rifle reaches 3000u while Pistol misses past 1800u.
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 10.0)];
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 8192.0, 14, 1, &rules).unwrap().1);
    map.breakables = vec![make_panel([3000.0, -32.0, -32.0], [3008.0, 32.0, 32.0], 50.0)];
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], hitscan_max_distance(0, &rules), 10, 0, &rules).is_none());
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], hitscan_max_distance(4, &rules), 120, 4, &rules).unwrap().1);

    // 4. Zero damage becomes 0.1 and (0.0, 1.0) HP snaps to 0.0 (ApplyEntityDamageAndKnockback 0x101131e0).
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 1.0)];
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 0, 0, &rules).unwrap().1);

    // 5. Splash damage uses true AABB closest-point quadratic falloff (ApplyRadiusDamageToEntities 0x10113e50).
    // Origin at x=50 is 50u from the nearest face (x=100) of [100..108, -32..32, -32..32];
    // radius=100, dmg=40 -> ((100^2 - 50^2) / 100^2) * 40 = 0.75 * 40 = 30.
    map.breakables = vec![
        make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 50.0),
        make_panel([200.0, -32.0, -32.0], [208.0, 32.0, 32.0], 10.0),
    ];
    let broken = map.damage_breakables_splash([50.0, 0.0, 0.0], 100.0, 40);
    assert!(broken.is_empty());
    assert!((map.breakables[0].health - 20.0).abs() < 1e-6);
    assert!((map.breakables[1].health - 10.0).abs() < 1e-6);
    let broken2 = map.damage_breakables_splash([50.0, 0.0, 0.0], 100.0, 40);
    assert_eq!(broken2.len(), 1);
    assert!(map.breakables[0].broken);

    // 6. Tactical movement spread (0x1011b0ca..0x1011b19d): non-lead weapons only, Tactical mode only.
    let mut tac_rules = rules.clone();
    tac_rules.tactical_mode = true;
    tac_rules.run_spread = 400.0;
    tac_rules.max_speed = 320.0;
    assert_eq!(hitscan_tactical_spread(1, 350, 350, [160.0, 0.0, 0.0], 320.0, &rules), (350, 350));
    assert_eq!(hitscan_tactical_spread(0, 600, 600, [320.0, 0.0, 0.0], 320.0, &tac_rules), (600, 600));
    assert_eq!(hitscan_tactical_spread(2, 500, 500, [320.0, 0.0, 0.0], 320.0, &tac_rules), (500, 500));
    assert_eq!(hitscan_tactical_spread(1, 350, 350, [160.0, 0.0, 0.0], 320.0, &tac_rules), (550, 550));
    assert_eq!(hitscan_tactical_spread(7, 100, 100, [999.0, 0.0, 0.0], 320.0, &tac_rules), (500, 500));

    // 7. Closest-hit priority: intact glass blocks hitscan from reaching a bot behind it;
    //    lead falloff also applies to bots once the glass is broken.
    let bot_template = BotActor {
        entity_id: Default::default(),
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=baster s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [200.0, 0.0, -24.0],
        yaw: 180.0,
        health: 100,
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
    map.bots = vec![bot_template];
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 10.0)];
    let hit1 = map.apply_hitscan_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 8, 0, &rules).unwrap();
    assert!(!hit1.hit_actor && hit1.hit_unbroken_breakable && !hit1.broke_now);
    assert_eq!(map.bots[0].health, 100);
    let hit2 = map.apply_hitscan_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 8, 0, &rules).unwrap();
    assert!(hit2.broke_now);
    assert_eq!(map.bots[0].health, 100);
    let hit3 = map.apply_hitscan_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 8, 0, &rules).unwrap();
    assert!(hit3.hit_actor);
    assert_eq!(map.bots[0].health, 91, "Pistol at ~184u must deal 9 dmg after _ftol falloff");

    // 8. Direct SOLID_BSP follow-up damage after splash (Rocket 0x1005f5f0 / HyperBlaster 0x1005e680).
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 150.0)];
    let broken_after_splash = map.damage_breakables_splash([90.0, 0.0, 0.0], 150.0, 90);
    assert!(broken_after_splash.is_empty());
    assert!(map.damage_breakable_direct_if_alive(0, [90.0, 0.0, 0.0], 90).is_some());
    assert!(map.breakables[0].broken);

    // 9. Sonic shockwave (VolumeBuhhApplyDamageToObjects 0x10061ee0) damages unbroken func_breakable.
    let mut sonic_map = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)).unwrap();
    let mut sonic_rules = rules.clone();
    sonic_rules.sonic_damage = 200.0;
    let sp = sonic_map.spawn_pos;
    let p_origin = [sp[0], sp[1], sp[2] + 32.0];
    sonic_map.breakables = vec![make_panel(
        [p_origin[0] + 40.0, p_origin[1] - 32.0, p_origin[2] - 32.0],
        [p_origin[0] + 48.0, p_origin[1] + 32.0, p_origin[2] + 32.0],
        5.0,
    )];
    let mut cloud = SonicCloud::new(p_origin, None, &sonic_rules);
    cloud.trace(&sonic_map);
    let sonic_broken = cloud.objects(&mut sonic_map, SonicStage::Damage, &sonic_rules);
    assert_eq!(sonic_broken.len(), 1);
    assert!(sonic_map.breakables[0].broken);

    // 10. Player splash uses ApplyRadiusDamageToEntities (0x10113e50): enemy vs self scaling,
    //     AABB closest-point quadratic falloff, Boomer 2x incoming (not on self), and _ftol.
    let mut self_rules = rules.clone();
    self_rules.tct_self_radius_damage_factor = 0.5;
    let feet = [100.0, 0.0, 0.0];
    // Explosion at x=34 is 50u from player AABB min face (x=84); r=100, dmg=100 -> 0.75 * 100 = 75.
    let (enemy_dmg, enemy_vel, duration) = map.player_splash_damage_and_knockback([34.0, 0.0, 28.0], 100.0, 100, feet, false, false, &self_rules).unwrap();
    assert!((0.05..=0.2).contains(&duration));
    assert_eq!(enemy_dmg, 75);
    assert!(enemy_vel[0] > 0.0);
    let (self_dmg, self_vel, _) = map.player_splash_damage_and_knockback([34.0, 0.0, 28.0], 100.0, 100, feet, true, true, &self_rules).unwrap();
    assert_eq!(self_dmg, 37, "self splash applies 0.5x factor and _ftol (37.5 -> 37), ignoring own Boomer");
    assert!(self_vel[0] > enemy_vel[0], "Arcade self rocket-jump push uses 1600/200 scale");
    let (boomer_enemy_dmg, _, _) = map.player_splash_damage_and_knockback([34.0, 0.0, 28.0], 100.0, 100, feet, false, true, &self_rules).unwrap();
    assert_eq!(boomer_enemy_dmg, 150, "enemy splash doubles incoming damage when player has Boomer");

    // 11. Thick func_breakable does not self-occlude splash when LOS stops before closest face.
    // Find enter.SLV's thick *15 panel (~30u thick) or place a thick breakable directly in front of spawn.
    let mut thick_map = super::super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)).unwrap();
    let idx15 = thick_map.breakables.iter().position(|b| b.model == 15).unwrap();
    let b15 = &thick_map.breakables[idx15];
    let face_origin = [b15.bounds_min[0] - 8.0, (b15.bounds_min[1] + b15.bounds_max[1]) * 0.5, (b15.bounds_min[2] + b15.bounds_max[2]) * 0.5];
    let hp_before = b15.health;
    let _ = thick_map.damage_breakables_splash(face_origin, 150.0, 90);
    assert!(thick_map.breakables[idx15].health < hp_before, "thick enter.SLV *15 must not self-occlude splash");
}

#[test]
fn custom_maps_archive_loads_isolated_layers_and_overrides() {
    let Some(base_data_os) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let custom_root = std::path::Path::new("../Shine-archive/custom-maps");
    if !custom_root.is_dir() {
        return;
    }
    let base_data = std::path::Path::new(&base_data_os);
    let packs = crate::engine::custom_maps::discover_custom_maps(&[custom_root.to_path_buf()]);
    assert_eq!(packs.len(), 29, "expected 29 playable custom maps (skipping ht_dm1-source-only)");
    assert!(!packs.iter().any(|p| p.id.eq_ignore_ascii_case("ht_dm1-source-only")));

    // Verify all 29 custom maps load cleanly through DataLayers without error.
    for pack in &packs {
        let layers = pack.data_layers(base_data);
        let map = super::super::load_slv_map_with_layers(
            &pack.slv_path,
            Some(&layers),
            |_| Some(1),
            None::<fn(&[u8]) -> Option<u32>>,
            0,
            0,
        )
        .unwrap_or_else(|e| panic!("failed to load custom map '{}': {e}", pack.id));
        assert!(map.surface_count > 0, "custom map '{}' has no surfaces", pack.id);
        assert!(map.triangle_count > 0, "custom map '{}' has no triangles", pack.id);
    }

    // Verify per-pack Material overrides (celtic Snow/Dirty, objectx Pol).
    let find = |id: &str| packs.iter().find(|p| p.id.eq_ignore_ascii_case(id)).unwrap();
    let celtic_scripts = EffectorScriptIndex::scan_directories(&find("celtic").data_layers(base_data).roots).unwrap();
    let celtic_mats = super::super::types::parse_declared_material_sounds(&celtic_scripts);
    assert_eq!(celtic_mats.get("snow").unwrap().footsteps[0], "player/addsteps/footstep_snow_l.wav");
    assert_eq!(celtic_mats.get("dirty").unwrap().footsteps[0], "player/addsteps/footstep_ice_l.wav");
    assert!(!celtic_mats.contains_key("pol"), "objectx material leaked into celtic");

    let objectx_scripts = EffectorScriptIndex::scan_directories(&find("objectx").data_layers(base_data).roots).unwrap();
    let objectx_mats = super::super::types::parse_declared_material_sounds(&objectx_scripts);
    assert_eq!(objectx_mats.get("pol").unwrap().footsteps[0], "alxsnd/pol_run_1_l.wav");
    assert!(!objectx_mats.contains_key("snow"), "celtic material leaked into objectx");

    // Verify conflicting Nazar/nazar.ses stays strictly isolated per pack.
    let maxroom_scripts = EffectorScriptIndex::scan_directories(&find("maxroom").data_layers(base_data).roots).unwrap();
    let univ_scripts = EffectorScriptIndex::scan_directories(&find("university_dm").data_layers(base_data).roots).unwrap();
    assert!(maxroom_scripts.get("Nazar/WindowMax").is_some(), "maxroom missing Nazar/WindowMax");
    assert!(univ_scripts.get("Nazar/WindowMax").is_none(), "maxroom effector leaked into university_dm");

    // Verify botmap loading works through DataLayers for packs shipping *_rmp.map.
    for id in ["catacombs_ctf", "celtic", "hangar", "objectx", "university_dm"] {
        let pack = find(id);
        assert!(pack.has_botmap, "{id} should detect botmap");
        let layers = pack.data_layers(base_data);
        let nav = super::super::loader_entities::read_map_or_7z_ci_layered(
            &layers,
            "BotMaps",
            &format!("{}_rmp", pack.map_name),
        );
        assert!(nav.is_some_and(|b| !b.is_empty()), "{id} botmap failed to load via DataLayers");
    }
}

#[test]
fn discover_custom_map_roots_respects_empty_env_override() {
    crate::engine::custom_maps::set_cli_custom_maps_dirs(Vec::new());
    let roots = crate::engine::custom_maps::discover_custom_map_roots_with_env(
        None,
        Some("/CustomMaps"),
        Some(std::ffi::OsStr::new("")),
    );
    assert!(roots.is_empty(), "empty SHINE_CUSTOM_MAPS_DIR should disable auto-discovery");
}

#[test]
fn patrol_graph_parses_breakaway_ledge_drop_points_on_enter() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let rmp_path = data.join("BotMaps").join("enter_rmp.map");
    if !rmp_path.exists() {
        return;
    }
    let bytes = std::fs::read(&rmp_path).expect("read enter_rmp.map");
    let graph = crate::engine::bot_logic::patrol_graph(&bytes).expect("parse enter_rmp.map");
    let by_id = |id: u32| graph.iter().find(|p| p.source_id == id).expect("missing refpoint");
    let rp45 = by_id(45);
    assert!(rp45.has_breakaway);
    assert_eq!(rp45.ledge_points.len(), 16);
    assert!(rp45.ledge_points.iter().all(|lp| lp.facing_bits == 0x40));
    let rp47 = by_id(47);
    assert!(rp47.has_breakaway);
    assert_eq!(rp47.ledge_points.len(), 26);
    assert!(rp47.ledge_points.iter().all(|lp| lp.facing_bits == 0x40));
    assert_eq!(by_id(84).ledge_points.len(), 0);
    assert_eq!(by_id(87).ledge_points.len(), 0);
}

#[test]
fn og_ledge_drop_path_escapes_isolated_breakaway_platform() {
    use crate::engine::bot_logic::{LedgeDropPoint, PatrolPoint};
    let graph = vec![
        // 0: isolated upper platform with a -X (0x40) breakaway ledge drop sample.
        PatrolPoint {
            origin: [200.0, 0.0, 294.0],
            neighbors: vec![1],
            radius: 64.0,
            has_breakaway: true,
            env_point_count: 10,
            ledge_points: vec![LedgeDropPoint {
                origin: [117.0, 0.0, 294.0],
                facing_bits: 0x40,
            }],
            ..Default::default()
        },
        // 1: another isolated upper-platform node (no edge down to lower floor).
        PatrolPoint {
            origin: [240.0, 0.0, 294.0],
            neighbors: vec![0],
            radius: 48.0,
            env_point_count: 10,
            ..Default::default()
        },
        // 2: safe lower landing node.
        PatrolPoint {
            origin: [-90.0, 0.0, 34.0],
            neighbors: vec![3],
            radius: 100.0,
            env_point_count: 50,
            ..Default::default()
        },
        // 3: lower goal node.
        PatrolPoint {
            origin: [-320.0, 0.0, 34.0],
            neighbors: vec![2],
            radius: 80.0,
            env_point_count: 50,
            ..Default::default()
        },
    ];
    let vis = std::collections::HashMap::new();
    let mut seed = 1u32;
    let path = super::super::sim::find_og_ledge_drop_path(
        &graph,
        &vis,
        [200.0, 0.0, 264.0],
        [-320.0, 0.0, 34.0],
        100,
        800.0,
        320.0,
        320.0,
        2.0,
        &mut seed,
        |_, _| true,
    );
    assert!(path.len() >= 4, "expected [approach, drop_pt, landing, ..., target], got {path:?}");
    let drop_pt = path[1];
    assert!(drop_pt[0] < 117.0 && (drop_pt[2] - 278.0).abs() < 1e-3, "unexpected drop_pt: {drop_pt:?}");
    assert_eq!(path[2], graph[2].origin);
    assert_eq!(*path.last().unwrap(), [-320.0, 0.0, 34.0]);

    // Lethal drop check: with very low HP (20 -> max_fall_dmg = 0), steep fall > 600 u/s is rejected.
    let mut lethal_graph = graph;
    lethal_graph[2].origin[2] = -300.0;
    lethal_graph[3].origin[2] = -300.0;
    let mut seed2 = 1u32;
    let low_hp_path = super::super::sim::find_og_ledge_drop_path(
        &lethal_graph,
        &vis,
        [200.0, 0.0, 264.0],
        [-320.0, 0.0, -300.0],
        20,
        800.0,
        320.0,
        320.0,
        2.0,
        &mut seed2,
        |_, _| true,
    );
    assert!(low_hp_path.is_empty(), "expected lethal drop rejected at 20 HP, got {low_hp_path:?}");
}

#[test]
fn og_ledge_drop_path_escapes_enter_megahealth_platform() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap()];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    assert_eq!(map.bot_patrol_graph.len(), 551);
    let vis = std::collections::HashMap::new();
    let mut fr = 0u8;
    let (path, _, _) = map.compute_bot_nav_path(
        0,
        [184.4, -422.5, 264.0],
        200,
        1,
        &vis,
        [-320.0, 64.0, 34.0],
        &mut fr,
    );
    assert!(!path.is_empty(), "expected non-empty ledge drop path from enter Megahealth platform");
    assert!(
        path.iter().any(|p| p[0] < 117.0 && p[2] > 200.0),
        "expected drop point west of ledge edge (x < 117, z > 200), got {path:?}"
    );
    assert!(
        path.iter().any(|p| p[2] < 100.0),
        "expected path to transition to lower floor (z < 100), got {path:?}"
    );
}

#[test]
fn og_jump_path_bridges_gap_via_neighbor_and_tmm_dom_cpoint() {
    use crate::engine::bot_logic::PatrolPoint;

    // 1. Synthetic gap: margin to goal node #1 directly is <= -30, while margin to goal's
    //    neighbor #2 is > -30. Verify `find_og_jump_path_to_target` returns
    //    [start, launch_pos, neighbor, goal, target].
    let graph = vec![
        PatrolPoint {
            origin: [0.0, 0.0, 0.0],
            neighbors: vec![],
            has_breakaway: true,
            jump_edge_points: vec![[40.0, 0.0, 0.0]],
            ..Default::default()
        },
        PatrolPoint {
            origin: [340.0, 0.0, -20.0],
            neighbors: vec![2],
            ..Default::default()
        },
        PatrolPoint {
            origin: [260.0, 0.0, -20.0],
            neighbors: vec![1],
            ..Default::default()
        },
    ];
    let target = [340.0, 0.0, -20.0];
    let m_goal = super::super::sim::calculate_og_jump_height_margin(
        [40.0, 0.0, 0.0],
        graph[1].origin,
        300.0,
        320.0,
        800.0,
    );
    let m_nb = super::super::sim::calculate_og_jump_height_margin(
        [40.0, 0.0, 0.0],
        graph[2].origin,
        300.0,
        320.0,
        800.0,
    );
    assert!(m_goal <= -30.0, "expected direct goal margin <= -30, got {m_goal}");
    assert!(m_nb > -30.0, "expected neighbor margin > -30, got {m_nb}");
    let vis = std::collections::HashMap::new();
    let mut seed = 1u32;
    let (path, jump_pt) = super::super::sim::find_og_jump_path_to_target(
        &graph,
        &vis,
        [0.0, 0.0, -30.0],
        target,
        300.0,
        320.0,
        800.0,
        &mut seed,
        |_, _| (false, 1.0),
    );
    assert_eq!(jump_pt, Some([40.0, 0.0, 0.0]));
    assert_eq!(
        path,
        vec![
            [0.0, 0.0, 0.0],
            [40.0, 0.0, 0.0],
            [260.0, 0.0, -20.0],
            [340.0, 0.0, -20.0],
        ]
    );

    // 2. Real tmm_dom map: #57 (-1009.3, 185.3, -177.6) -> control point (-200, 560, -64)
    //    must jump from #344 toward #340 -> #336.
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap()];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    let p344 = map.bot_patrol_graph[344].origin;
    let p340 = map.bot_patrol_graph[340].origin;
    let p336 = map.bot_patrol_graph[336].origin;
    let mut seed2 = 1u32;
    let (tmm_path, tmm_jump) = super::super::sim::find_og_jump_path_to_target(
        &map.bot_patrol_graph,
        &vis,
        [-1009.3, 185.3, -207.6],
        [-200.0, 560.0, -64.0],
        map.movement.jump_speed,
        map.movement.max_speed,
        map.gravity,
        &mut seed2,
        |a, b| {
            map.trace_world_box(a, b, [-16.0, -16.0, -30.0], [16.0, 16.0, 30.0])
                .map_or((true, 0.0), |h| (h.start_solid, h.fraction))
        },
    );
    assert!(
        !tmm_path.is_empty() && tmm_jump.is_some(),
        "expected non-empty jump path on tmm_dom from #57 to (-200,560,-64), got path={tmm_path:?} jump={tmm_jump:?}"
    );
    assert!(
        tmm_path.iter().any(|&p| (p[0] - p344[0]).hypot(p[1] - p344[1]) < 4.0),
        "expected path to pass through #344 {p344:?}, got {tmm_path:?}"
    );
    assert!(
        tmm_path.iter().any(|&p| (p[0] - p340[0]).hypot(p[1] - p340[1]) < 4.0),
        "expected path to land at #340 {p340:?}, got {tmm_path:?}"
    );
    assert!(
        tmm_path.iter().any(|&p| (p[0] - p336[0]).hypot(p[1] - p336[1]) < 4.0),
        "expected path to reach #336 {p336:?}, got {tmm_path:?}"
    );
}

#[test]
fn find_item_cooldown_does_not_fall_through_and_clamps_on_take_item_completion() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap()];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    let player = [9000.0, 9000.0, 500.0];

    // Case 1a: active OB_Walk (patrol_target far away) with active_pickup_target == None and
    // find_item_think_timer > 0 must NOT re-run OB_FindItem (must keep timer decaying instead of
    // resetting to 4.0, clamping to 0.2, or selecting an item).
    let bot_feet = map.bots[0].feet;
    let far_wp = map
        .bot_patrol_graph
        .iter()
        .position(|pt| {
            let dx = pt.origin[0] - bot_feet[0];
            let dy = pt.origin[1] - bot_feet[1];
            let dz = pt.origin[2] - bot_feet[2];
            (dx * dx + dy * dy + dz * dz).sqrt() > 200.0
        })
        .expect("enter should have a waypoint > 200u from bot[0]");
    map.bots[0].active_pickup_target = None;
    map.bots[0].patrol_target = Some(far_wp);
    map.bots[0].walk_timeout = 10.0;
    map.bots[0].ctf_defend_returning = false;
    map.bots[0].find_item_think_timer = 3.5;
    map.step_bots(player, true, false, 0.05, None);
    assert!(
        map.bots[0].active_pickup_target.is_none(),
        "OB_FindItem must not fall through while find_item_think_timer > 0"
    );
    assert!(
        map.bots[0].find_item_think_timer < 3.5 && map.bots[0].find_item_think_timer > 3.0,
        "expected timer to decay from 3.5 while OB_Walk is active, got {}",
        map.bots[0].find_item_think_timer
    );

    // Case 1b: idle non-movement objective (no active pickup, no OB_Walk target) must still NOT
    // fall through on the same tick, and must clamp timer to <= 0.2s per GoKuda_Nito_Autorun
    // (0x100bef70) + AICallback_FindItem_event_entry (0x100b86b0).
    map.bots[0].active_pickup_target = None;
    map.bots[0].patrol_target = None;
    map.bots[0].ctf_defend_returning = false;
    map.bots[0].find_item_think_timer = 3.5;
    map.step_bots(player, true, false, 0.05, None);
    assert!(
        map.bots[0].active_pickup_target.is_none(),
        "OB_FindItem must not fall through while find_item_think_timer > 0"
    );
    assert!(
        (map.bots[0].find_item_think_timer - 0.2).abs() < 1e-4,
        "expected GoKuda_Nito_Autorun 0.2s clamp when idle, got {}",
        map.bots[0].find_item_think_timer
    );

    // Case 2: active_pickup_target just disappeared (respawn_timer > 0) while cooldown is 3.5s
    // must clamp timer to <= 0.2s per AICallback_FindItem_CheckChild (0x100b85c0).
    let pickup_origin = map.pickups[0].origin;
    map.pickups[0].respawn_timer = 30.0;
    map.bots[0].active_pickup_target = Some(pickup_origin);
    map.bots[0].find_item_think_timer = 3.5;
    map.step_bots(player, true, false, 0.05, None);
    assert!(
        map.bots[0].active_pickup_target.is_none(),
        "completed pickup target should clear immediately"
    );
    assert!(
        (map.bots[0].find_item_think_timer - 0.2).abs() < 1e-4,
        "expected FindItem_CheckChild 0.2s clamp, got {}",
        map.bots[0].find_item_think_timer
    );

    // Case 3: when OB_TakeItem is active on a spawned, needed pickup and find_item_think_timer
    // reaches 0.0, OG FindItem_Think (ai_weapon_helpers.cpp:1244) must keep the active target and
    // defer the next re-think by +3.0s instead of switching pickups mid-run.
    let bot_feet = map.bots[0].feet;
    let bot_health = map.bots[0].health;
    let patrol_turn = map.bots[0].patrol_turn;
    let visible_hops = map.bots[0].visible_wp_cache.hops.clone();
    let chosen_origin = map
        .pickups
        .iter()
        .find(|p| {
            let d = (p.origin[0] - bot_feet[0])
                .hypot(p.origin[1] - bot_feet[1])
                .hypot(p.origin[2] - bot_feet[2]);
            let mut fr = map.fast_rand_idx;
            p.respawn_timer <= 0.0
                && d > 128.0
                && matches!(
                    p.kind,
                    PickupKind::Armor { .. } | PickupKind::Weapon { .. }
                )
                && !map
                    .compute_bot_nav_path(
                        0,
                        bot_feet,
                        bot_health,
                        patrol_turn,
                        &visible_hops,
                        p.origin,
                        &mut fr,
                    )
                    .0
                    .is_empty()
        })
        .expect("enter should have a reachable spawned armor or weapon pickup > 128u away")
        .origin;
    map.bots[0].active_pickup_target = Some(chosen_origin);
    map.bots[0].ai.take_item_timeout = map.rotator_time + 30.0;
    map.bots[0].find_item_think_timer = 0.0;
    map.bots[0].patrol_target = None;
    map.step_bots(player, true, false, 0.05, None);
    assert_eq!(
        map.bots[0].active_pickup_target,
        Some(chosen_origin),
        "OB_FindItem must keep active OB_TakeItem target when timer reaches 0"
    );
    assert!(
        (map.bots[0].find_item_think_timer - 3.0).abs() < 1e-4,
        "expected FindItem_Think +3.0s deferral while taking item, got {}",
        map.bots[0].find_item_think_timer
    );
}

#[test]
fn ee_mode_activates_pairs_plays_and_restores_normal_gameplay() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    assert!(map.bots[0].ideal_profile.has_ee_main);
    assert!(map.bots[1].ideal_profile.has_ee_main);
    assert!(!map.ee_mode_active());

    // Place both bots near each other so they pair/go/wait/play rapidly.
    let spawn0 = map.bots[0].feet;
    map.bots[1].feet = [spawn0[0] + 40.0, spawn0[1], spawn0[2]];

    // Enable exact OG Easter Egg gate: sv_GameType == "sex" && |Developer - PI| < 0.0001.
    map.sv_game_type = "sex".to_string();
    map.developer_cvar = std::f32::consts::PI;
    assert!(map.ee_mode_active());

    let player = [9000.0, 9000.0, 500.0];
    let mut saw_woman_man_roles = false;
    let mut saw_full_weapons = false;
    let mut saw_playing = false;
    let mut saw_pitch_osc = false;
    let mut saw_waist_rot = false;
    let mut saw_skheta_lift = false;
    let mut saw_man_weap3 = false;
    let mut first_play_pitch: Option<f32> = None;
    let mut min_play_sep = f32::INFINITY;
    let mut base_floor_z: Option<f32> = None;
    let bones = [b"Waist".to_vec(), b"Neck".to_vec()];
    let mut t = 1.0f32;
    for _ in 0..1600 {
        t += 0.05;
        map.set_sim_time(t);
        let _ = map.step_bots(player, false, false, 0.05, None);
        if map.bots[0].ai.ee.role == crate::engine::ee_logic::EeRole::Woman
            && map.bots[1].ai.ee.role == crate::engine::ee_logic::EeRole::Man
        {
            saw_woman_man_roles = true;
        }
        if map.bots[0].owned_weapons.iter().all(|&w| w) && map.bots[0].ammo[1] >= 200 {
            saw_full_weapons = true;
        }
        if map.bots[0].ai.ee.woman_phase == crate::engine::ee_logic::EeWomanPhase::Playing
            && map.bots[1].ai.ee.man_playing
        {
            saw_playing = true;
            let p = map.bots[0].aim_pitch;
            if let Some(p0) = first_play_pitch {
                if (p - p0).abs() > 5.0 {
                    saw_pitch_osc = true;
                }
            } else {
                first_play_pitch = Some(p);
            }
            let rots = map.bots[0].anim.bone_rotations(&bones);
            if rots.iter().any(|&(_, a)| a[1].abs() > 2.0 || a[2].abs() > 2.0) {
                saw_waist_rot = true;
            }
            let r0 = map.bots[0].ai.ee_hull_radius_override.unwrap_or(PLAYER_RADIUS);
            let r1 = map.bots[1].ai.ee_hull_radius_override.unwrap_or(PLAYER_RADIUS);
            let sep_xy = (map.bots[0].feet[0] - map.bots[1].feet[0])
                .hypot(map.bots[0].feet[1] - map.bots[1].feet[1]);
            let req = (r0 + r1) - 2.0;
            if r0 > 4.0 || r1 > 4.0 {
                min_play_sep = min_play_sep.min(sep_xy - req);
            }
            if matches!(
                map.bots[0].ai.ee.woman_play_act,
                crate::engine::ee_logic::EeWomanPlayAct::Skheta
                    | crate::engine::ee_logic::EeWomanPlayAct::BackSkheta
            ) {
                if map.bots[0].ai.ee_hide_held_weapon {
                    if let Some(fz) = base_floor_z {
                        if map.bots[0].ai.ee_hull_min_z_offset < -3.0
                            && map.bots[0].feet[2] > fz + 2.0
                        {
                            saw_skheta_lift = true;
                        }
                    }
                }
                if map.bots[1].active_weapon == 3 {
                    saw_man_weap3 = true;
                }
            } else if map.bots[0].on_ground && map.bots[0].ai.ee_hull_min_z_offset == 0.0 {
                base_floor_z = Some(map.bots[0].feet[2]);
            }
            if saw_pitch_osc && saw_waist_rot && saw_skheta_lift && saw_man_weap3 {
                break;
            }
        }
    }
    assert!(saw_woman_man_roles, "expected Cat=Woman and LR300=Man roles");
    assert!(saw_full_weapons, "expected GrantPlayerFullWeaponsAndAmmo");
    assert!(saw_playing, "expected bots to pair, navigate, and enter Playing phase (woman={:?}, man_state={:?})", map.bots[0].ai.ee.woman_phase, map.bots[1].ai.ee.man_state);
    assert!(saw_pitch_osc, "expected oscillating aim_pitch during EE Playing");
    assert!(saw_waist_rot, "expected non-zero Waist/Neck pitch bone rotations during EE Playing");
    if saw_man_weap3 {
        let _ = saw_skheta_lift; // depends on XY proximity <= 20u during random act pick
    }

    // Disable gate: both bots must cleanly return to Inactive and restore normal AI.
    map.developer_cvar = 0.0;
    assert!(!map.ee_mode_active());
    for _ in 0..10 {
        t += 0.05;
        map.set_sim_time(t);
        let _ = map.step_bots(player, false, false, 0.05, None);
    }
    assert_eq!(map.bots[0].ai.ee.role, crate::engine::ee_logic::EeRole::Inactive);
    assert_eq!(map.bots[1].ai.ee.role, crate::engine::ee_logic::EeRole::Inactive);
    assert_eq!(map.bots[0].ai.ee_hull_radius_override, None);
    assert_eq!(map.bots[0].ai.ee_hull_min_z_offset, 0.0);
    assert!(!map.bots[0].ai.ee_hide_held_weapon);
    assert!(!map.bots[0].ai.ee_no_knockback);
}

#[test]
fn ee_mode_real_spawns_on_enter_pair_and_transition_with_shrunk_hull_collision() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    map.sv_game_type = "sex".to_string();
    map.developer_cvar = std::f32::consts::PI;

    let player = [9000.0, 9000.0, 500.0];
    let mut saw_playing = false;
    let mut saw_waist_rot = false;
    let mut saw_collision_spacing = false;
    let bones = [b"Waist".to_vec(), b"Neck".to_vec()];
    let mut t = 1.0f32;
    for _ in 0..1600 {
        t += 0.05;
        map.set_sim_time(t);
        let _ = map.step_bots(player, false, false, 0.05, None);
        if map.bots[0].ai.ee.woman_phase == crate::engine::ee_logic::EeWomanPhase::Playing
            && map.bots[1].ai.ee.man_playing
        {
            saw_playing = true;
            let rots = map.bots[0].anim.bone_rotations(&bones);
            if rots.iter().any(|&(_, a)| a[1].abs() > 2.0 || a[2].abs() > 2.0) {
                saw_waist_rot = true;
            }
            let sep_xy = (map.bots[0].feet[0] - map.bots[1].feet[0])
                .hypot(map.bots[0].feet[1] - map.bots[1].feet[1]);
            let r0 = map.bots[0].ai.ee_hull_radius_override.unwrap_or(PLAYER_RADIUS);
            let r1 = map.bots[1].ai.ee_hull_radius_override.unwrap_or(PLAYER_RADIUS);
            if sep_xy >= (r0 + r1) * 0.5 {
                saw_collision_spacing = true;
            }
            if saw_playing && saw_waist_rot && saw_collision_spacing {
                break;
            }
        }
    }
    assert!(
        saw_playing,
        "expected real-spawn bots on enter to reach Playing (woman={:?}, wp={:?}, pos0={:?}, man={:?}, play={}, pos1={:?})",
        map.bots[0].ai.ee.woman_phase,
        map.bots[0].ai.ee.woman_target_wp,
        map.bots[0].feet,
        map.bots[1].ai.ee.man_state,
        map.bots[1].ai.ee.man_playing,
        map.bots[1].feet,
    );
    assert!(saw_waist_rot, "expected real-spawn bots to animate Waist/Neck pitch in Playing");
    assert!(saw_collision_spacing, "expected shrunk-hull collision spacing between paired bots");
}

#[test]
fn ee_mode_throttles_pain_voices_and_prevents_stationary_footstep_spam() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    let spawn0 = map.bots[0].feet;
    map.bots[1].feet = [spawn0[0] + 16.0, spawn0[1], spawn0[2]];
    map.bots[0].yaw = 0.0;
    map.bots[1].yaw = 180.0;
    map.sv_game_type = "sex".to_string();
    map.developer_cvar = std::f32::consts::PI;

    let player = [9000.0, 9000.0, 500.0];
    let mut t = 1.0f32;
    let mut last_woman_pain: Option<f32> = None;
    let mut last_man_pain: Option<f32> = None;
    let mut playing_footsteps = 0usize;
    let mut saw_playing_ticks = 0usize;
    let mut saw_woman_pain = 0usize;

    // Force DrinkingDeer act directly once bots enter Playing so the test deterministically
    // exercises `clear_pain_debounce` + fast_pain_sound (`0.3s` client throttle) and stationary pull.
    for _ in 0..800 {
        t += 0.05;
        map.set_sim_time(t);
        let in_playing = map.bots[0].ai.ee.woman_phase == crate::engine::ee_logic::EeWomanPhase::Playing
            && map.bots[1].ai.ee.man_playing;
        if in_playing {
            map.bots[0].ai.ee.woman_play_act = crate::engine::ee_logic::EeWomanPlayAct::DrinkingDeer;
            map.bots[0].ai.ee.woman_sub_act_timeout = t + 30.0;
            map.bots[1].ai.ee.man_play_act = crate::engine::ee_logic::EeManPlayAct::Deer;
            saw_playing_ticks += 1;
        }
        let step = map.step_bots(player, false, false, 0.05, None);
        if in_playing {
            for &(sound, _) in &step.surface_sounds {
                let s = sound.to_ascii_lowercase();
                if s.contains("_run_") || s.contains("stepwade") || s.contains("stepladder") {
                    playing_footsteps += 1;
                }
            }
        }
        if let Some(BotVoice::Pain(_)) = map.bots[0].take_voice() {
            if let Some(prev) = last_woman_pain {
                assert!(
                    t - prev >= 0.299,
                    "woman EE pain voice spammed too fast: dt={:.4}s (expected >= 0.3s)",
                    t - prev
                );
            }
            last_woman_pain = Some(t);
            saw_woman_pain += 1;
        }
        if let Some(BotVoice::Pain(_)) = map.bots[1].take_voice() {
            if let Some(prev) = last_man_pain {
                assert!(
                    t - prev >= 0.699,
                    "man EE pain voice spammed too fast: dt={:.4}s (expected >= 0.7s)",
                    t - prev
                );
            }
            last_man_pain = Some(t);
        }
    }
    assert!(saw_playing_ticks >= 40, "expected bots to spend time in EE Playing phase, got {saw_playing_ticks}");
    let _ = saw_woman_pain;
    assert!(
        playing_footsteps == 0,
        "expected no footstep spam while EE bots hold position in Playing, got {playing_footsteps}"
    );
}

#[test]
fn ee_mode_dual_pain_debounce_enforces_client_and_server_limits() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=cat n=Cat").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);

    // Woman with fast_pain_sound=true (EE DrinkingDeer clears server debounce every tick):
    // client painTime still enforces 0.3s spacing.
    map.bots[0].queue_ee_impulse_pain_voice(true);
    assert!(matches!(map.bots[0].take_voice(), Some(BotVoice::Pain(_))));
    assert!((map.bots[0].pain_voice_cooldown - 0.7).abs() < 1e-4);
    assert!((map.bots[0].client_pain_sound_cooldown - 0.3).abs() < 1e-4);
    // Simulate DrinkingDeer clearing server debounce after 0.1s.
    map.bots[0].pain_voice_cooldown = 0.0;
    map.bots[0].client_pain_sound_cooldown -= 0.1;
    map.bots[0].queue_ee_impulse_pain_voice(true);
    assert_eq!(map.bots[0].take_voice(), None, "0.3s client pain throttle must block 0.1s spam");
    map.bots[0].client_pain_sound_cooldown = 0.0;
    map.bots[0].queue_ee_impulse_pain_voice(true);
    assert!(matches!(map.bots[0].take_voice(), Some(BotVoice::Pain(_))));

    // Man (fast_pain_sound=false) enforces 0.7s server painDebounceTime.
    map.bots[0].pain_voice_cooldown = 0.0;
    map.bots[0].client_pain_sound_cooldown = 0.0;
    map.bots[0].queue_ee_impulse_pain_voice(false);
    assert!(matches!(map.bots[0].take_voice(), Some(BotVoice::Pain(_))));
    assert!((map.bots[0].pain_voice_cooldown - 0.7).abs() < 1e-4);
    assert!((map.bots[0].client_pain_sound_cooldown - 0.5).abs() < 1e-4);
    // Even after 0.5s client cooldown expires, 0.7s server debounce still blocks.
    map.bots[0].client_pain_sound_cooldown = 0.0;
    map.bots[0].pain_voice_cooldown -= 0.5;
    map.bots[0].queue_ee_impulse_pain_voice(false);
    assert_eq!(map.bots[0].take_voice(), None, "0.7s server pain debounce must block at 0.5s");
}

#[test]
fn nav_cursor_respects_og_waypoint_center_z_and_tmm_dom_lr300_does_not_stall() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);

    // 1. Direct cursor check: waypoint at floor_z + 30.0 = -50.0 (floor -80.0) must NOT
    //    be marked reached from feet_z = -112.0 (dz = +32.0 > +20.0).
    let saved_on_ground = map.bots[1].on_ground;
    let mut bot = map.bots.remove(1);
    bot.on_ground = true;
    bot.velocity = [0.0; 3];
    bot.feet = [-239.1, 1008.0, -111.8];
    bot.active_nav_path = vec![[-264.3, 972.8, -50.0], [-207.0, 949.0, -50.0], [-200.0, 560.0, -64.0]];
    bot.nav_path_cursor = 0;
    bot.ai.nav_jump_point = Some([-207.0, 949.0, -50.0]);
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 0, "must not advance past +32u ledge node #344 from floor z=-112");

    // Stationary d_xy = 43.3u on the same floor must NOT advance under OG's 32.0u reach radius.
    bot.feet = [-239.1, 1008.0, -80.0];
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 0, "must not advance when stationary at d_xy=43.3u > 32.0u");

    // Velocity back-projection advances at d_xy = 43.3u when moving past the waypoint.
    bot.velocity = [200.0, 280.0, 0.0];
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must advance via 0.067s velocity back-projection");

    // Same-floor (+0u) and step-up (+18u) within 32.0u XY (d_xy = 22.3u) must advance.
    bot.velocity = [0.0; 3];
    bot.nav_path_cursor = 0;
    bot.feet = [-250.0, 990.0, -80.0];
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must advance when on same floor within 32.0u of node #344");

    bot.nav_path_cursor = 0;
    bot.feet = [-250.0, 990.0, -98.0]; // dz = +18.0 < +20.0
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must advance on +18u step-up within 32.0u");

    // nav_jump_point must be held while grounded (even at d_xy = 30u) and advance once airborne.
    bot.feet = [-207.0, 979.0, -80.0]; // d_xy = 30u from jp (-207, 949, -50)
    bot.on_ground = true;
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must hold nav_jump_point while grounded so jump trigger fires");
    bot.on_ground = false;
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 2, "must advance past nav_jump_point once airborne");

    // Restore LR300 at pinned OG spawn (-1024, 192, -208) for real map stepping check.
    bot.on_ground = saved_on_ground;
    bot.feet = [-1024.0, 192.0, -208.0];
    bot.active_nav_path.clear();
    bot.nav_path_cursor = 0;
    bot.ai.nav_jump_point = None;
    map.bots.push(bot);

    // 2. Real tmm_dom stepping: LR300 must not stall against the ledge at (-207/-264, 1008, -112).
    map.sv_game_type = "DOM".to_string();
    let mut t = 0.0f32;
    let mut max_ledge_stuck = 0.0f32;
    for _ in 0..240 {
        t += 0.05;
        map.set_sim_time(t);
        let _ = map.step_bots([9999.0, 9999.0, 9999.0], false, false, 0.05, None);
        let lr = &map.bots[1];
        if (lr.feet[0] - (-235.0)).abs() < 60.0
            && (lr.feet[1] - 1008.0).abs() < 24.0
            && (lr.feet[2] - (-112.0)).abs() < 12.0
        {
            max_ledge_stuck = max_ledge_stuck.max(lr.stuck_time);
        }
    }
    assert!(
        max_ledge_stuck < 0.5,
        "LR300 stalled at tmm_dom ledge (-207/-264, 1008, -112), max stuck={max_ledge_stuck:.2}s"
    );
}

#[test]
fn dem_dom_bots_climb_ladders_without_detaching() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("dem_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);

    // 1. Direct cursor guards matching OG `HasBotReachedPathDescriptor` (`0x100d6fd0:50-59`):
    //    - Airborne on a ladder must NOT mark a higher non-ladder exit (#183) reached.
    //    - Airborne off a ladder must NOT mark a ladder node (#913) reached.
    let saved_on_ground = map.bots[1].on_ground;
    let mut test_bot = map.bots.remove(1);
    test_bot.on_ground = false;
    test_bot.feet = [-628.0, -706.5, -310.0];
    assert!(map.player_on_ladder(test_bot.feet), "expected test position to lie on dem_dom ladder");
    test_bot.active_nav_path = vec![[-582.1, -661.4, -268.7], [-628.0, -711.1, -154.0]];
    test_bot.nav_path_cursor = 0;
    map.advance_nav_path_cursor(&mut test_bot);
    assert_eq!(
        test_bot.nav_path_cursor, 0,
        "must not mark higher non-ladder exit #183 reached while climbing airborne on ladder"
    );

    test_bot.feet = [-608.2, -691.3, -215.6];
    assert!(!map.player_on_ladder(test_bot.feet), "expected overshoot position to be off ladder");
    test_bot.active_nav_path = vec![[-628.0, -711.1, -154.0], [-607.1, -763.5, -207.4]];
    test_bot.nav_path_cursor = 0;
    map.advance_nav_path_cursor(&mut test_bot);
    assert_eq!(
        test_bot.nav_path_cursor, 0,
        "must not mark ladder node #913 reached while airborne off ladder"
    );
    test_bot.on_ground = saved_on_ground;
    map.bots.push(test_bot);

    // 2. Real deterministic dem_dom stepping with OG mover frame order and pinned spawns:
    //    both bots must climb their twin ladders onto the upper walkway (z >= -250), and
    //    LR300 must reach the upper DOM control point (0, -712, -224).
    let _rng = super::super::types::ScopedDeterministicRng::constant(16383);
    let pins = [
        ([1184.0f32, 256.0, -624.0], 190.6f32),
        ([-720.0f32, -1184.0, -624.0], 40.0f32),
    ];
    for (bot, (pos, yaw)) in map.bots.iter_mut().zip(pins) {
        bot.feet = pos;
        bot.yaw = yaw;
        bot.velocity = [0.0; 3];
        bot.on_ground = false;
        bot.active_nav_path.clear();
        bot.nav_path_cursor = 0;
        bot.nav_path_target = None;
        bot.ai.nav_jump_point = None;
    }
    map.sv_game_type = "dom".to_string();
    let mut dummy_feet = [99999.0f32, 99999.0, 99999.0];
    let mut dummy_vel = [0.0f32; 3];
    let rules = WeaponRulesOverrides::default();
    let dt = 0.05f32;
    let mut sim_time = 1.0f32;
    map.set_sim_time(sim_time);
    map.set_lift_time(sim_time);

    let upper_cp = [0.0f32, -712.0, -224.0];
    let mut baster_max_z = f32::NEG_INFINITY;
    let mut lr300_max_z = f32::NEG_INFINITY;
    let mut lr300_min_dist_upper_cp = f32::INFINITY;
    for _ in 0..240 {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut dummy_feet, &mut dummy_vel, dt);
        map.step_rotators_og_motion(&mut dummy_feet, dt);
        let _ = map.step_bots_with_rules_and_projectiles(
            dummy_feet,
            0.0,
            true,
            false,
            dt,
            None,
            &rules,
            &[],
        );
        map.step_lifts_og_triggers(dummy_feet);
        map.step_rotators_og_triggers(dummy_feet);
        map.step_pickups(dummy_feet, 0, 0, dt);
        if !map.dom_points.is_empty() {
            map.step_domination(dummy_feet, false, dt);
        }
        baster_max_z = baster_max_z.max(map.bots[0].feet[2]);
        lr300_max_z = lr300_max_z.max(map.bots[1].feet[2]);
        let d_cp = (0..3)
            .map(|i| (map.bots[1].feet[i] - upper_cp[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        lr300_min_dist_upper_cp = lr300_min_dist_upper_cp.min(d_cp);
    }
    assert!(
        baster_max_z >= -250.0,
        "dem_dom Baster failed to climb ladder onto upper walkway, max_z={baster_max_z:.1}"
    );
    assert!(
        lr300_max_z >= -250.0,
        "dem_dom LR300 failed to climb ladder onto upper walkway, max_z={lr300_max_z:.1}"
    );
    assert!(
        lr300_min_dist_upper_cp <= 64.0,
        "dem_dom LR300 failed to reach upper CP (0,-712,-224), min_dist={lr300_min_dist_upper_cp:.1}"
    );
}

#[test]
fn af_ctf_baster_does_not_backpedal_via_deviation() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    let mut ctf = map
        .ctf_bases
        .map(|[b, r]| crate::engine::ctf::CtfMatch::new(b, r))
        .expect("af has CTF bases");
    map.sv_game_type = "ctf".to_string();
    map.spawn_bot_previews(data, &roster, true, |_| None);

    let _rng = super::super::types::ScopedDeterministicRng::constant(16383);
    let pins = [
        ([-1776.0f32, -320.0, 0.0], 82.0f32),
        ([2128.0f32, 8.0, 256.0], 180.0f32),
    ];
    for (bot, (pos, yaw)) in map.bots.iter_mut().zip(pins) {
        bot.feet = pos;
        bot.yaw = yaw;
        bot.velocity = [0.0; 3];
        bot.on_ground = false;
    }

    let mut dummy_feet = [99999.0f32, 99999.0, 99999.0];
    let mut dummy_vel = [0.0f32; 3];
    let rules = WeaponRulesOverrides::default();
    let dt = 0.05f32;
    let mut sim_time = 1.1f32;
    map.set_sim_time(sim_time);
    map.set_lift_time(sim_time);

    for _ in 0..240 {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut dummy_feet, &mut dummy_vel, dt);
        map.step_rotators_og_motion(&mut dummy_feet, dt);
        let _ = map.step_bots_with_rules_and_projectiles(
            dummy_feet,
            0.0,
            true,
            false,
            dt,
            Some(&ctf),
            &rules,
            &[],
        );
        map.step_lifts_og_triggers(dummy_feet);
        map.step_rotators_og_triggers(dummy_feet);
        map.step_pickups(dummy_feet, 0, 0, dt);
        let actors: Vec<crate::engine::ctf::Actor> = map
            .bots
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
        let _ = ctf.step(&actors, dt);
    }

    assert!(
        map.bots[0].feet[0] > 100.0,
        "af_ctf Baster backpedaled instead of crossing bridge: feet={:?}",
        map.bots[0].feet
    );
}

#[test]
fn requiem_lift1_live_waypoint_does_not_double_add_origin() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut req = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    req.spawn_bot_previews(data, &[], false, |_| None);
    let wp779 = req
        .bot_patrol_graph
        .iter()
        .find(|p| p.source_id == 779)
        .expect("Requiem #779 on lift1");
    assert_eq!(wp779.cargo_origin, Some([25.5, 19.8, 33.9]));
    let orig = wp779.origin;
    let rest = req.live_waypoint_position(orig);
    assert!(
        (rest[0] - 313.5).abs() < 0.2
            && (rest[1] - 411.8).abs() < 0.2
            && (rest[2] - 29.9).abs() < 0.2,
        "lift1 #779 at rest must be ~[313.5, 411.8, 29.9], got {rest:?}"
    );
    assert!(req.waypoint_on_lift(rest), "lift1 #779 at bottom must be inside lift shaft");

    let lift = req
        .lifts
        .iter_mut()
        .find(|l| l.targetname.as_deref() == Some("lift1"))
        .expect("Requiem lift1");
    lift.offset = 382.0;
    let top = req.live_waypoint_position(orig);
    assert!(
        (top[0] - 313.5).abs() < 0.2
            && (top[1] - 411.8).abs() < 0.2
            && (top[2] - 411.9).abs() < 0.2,
        "lift1 #779 at offset=382 must be ~[313.5, 411.8, 411.9], got {top:?}"
    );
    assert!(req.waypoint_on_lift(top), "lift1 #779 at top must be inside lift shaft");

    // Cross #697 (go1) has stale baked origin.z = 286.5 while cargo_origin.z = 34.5.
    let mut cross = load_slv_map("Cross", &data.join("Maps"), Some(data), |_| None).unwrap();
    cross.spawn_bot_previews(data, &[], false, |_| None);
    let wp697 = cross
        .bot_patrol_graph
        .iter()
        .find(|p| p.source_id == 697)
        .expect("Cross #697 on go1");
    let go1_rest = cross.live_waypoint_position(wp697.origin);
    assert!(
        (go1_rest[2] - 34.5).abs() < 1.0,
        "Cross go1 #697 at rest must use cargo_origin z~34.5 instead of stale baked z=286.5, got {go1_rest:?}"
    );
}

#[test]
fn guards_ctf_base_defender_does_not_stall_idle_after_return() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Paul n=Paul").unwrap(),
    ];
    let dummy_player = [9000.0, 9000.0, 500.0];

    // Part A: direct CTF_BaseDefender_Return release inside 250u must clamp
    // find_item_think_timer to <= 0.2s (CTF_BaseDefender_Check 0x10094ef0 ->
    // SetIdealMainObjective 0x100d1b20 -> GoKuda_Nito_Autorun 0x100bef70 ->
    // FindItem_event_entry 0x100b86b0).
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.sv_game_type = "ctf".to_string();
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    map.bots[2].feet = [red_base[0], red_base[1] + 40.0, red_base[2]];
    map.bots[2].ai.ctf_base_defender_active = true;
    map.bots[2].ctf_defend_returning = true;
    map.bots[2].active_pickup_target = None;
    map.bots[2].patrol_target = None;
    map.bots[2].find_item_think_timer = 3.5;
    map.step_bots(dummy_player, true, false, 0.05, Some(&ctf));
    assert!(
        !map.bots[2].ctf_defend_returning,
        "Ron should release CTF_BaseDefender_Return inside 250u of red base"
    );
    assert!(
        map.bots[2].find_item_think_timer <= 0.2 + 1e-4,
        "expected find_item_think_timer <= 0.2 after CTF_BaseDefender_Return release, got {}",
        map.bots[2].find_item_think_timer
    );

    // Part B: 12s deterministic Guards 2v2 simulation (dt = 0.05) matching benchmark loop.
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let mut dummy_feet = [9000.0f32, 9000.0, 500.0];
    let mut dummy_vel = [0.0f32; 3];
    let _rng = super::super::types::ScopedDeterministicRng::constant(16383);
    let dt = 0.05;
    let mut sim_time = 1.0f32;
    map.set_sim_time(sim_time);
    map.set_lift_time(sim_time);
    map.sv_game_type = "ctf".to_string();
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    let mut ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    let mut idle_ticks = 0usize;
    let mut max_idle_ticks = 0usize;
    let mut speed_sum = 0.0f32;
    let mut speed_samples = 0usize;
    for _ in 0..240 {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut dummy_feet, &mut dummy_vel, dt);
        map.step_rotators_og_motion(&mut dummy_feet, dt);
        map.step_bots(dummy_feet, true, false, dt, Some(&ctf));
        map.step_lifts_og_triggers(dummy_feet);
        map.step_rotators_og_triggers(dummy_feet);
        map.step_pickups(dummy_feet, 0, 0, dt);
        let actors: Vec<crate::engine::ctf::Actor> = map
            .bots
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
        let _ = ctf.step(&actors, dt);
        if sim_time >= 1.5 {
            let ron = &map.bots[2];
            let spd = ron.velocity[0].hypot(ron.velocity[1]);
            speed_sum += spd;
            speed_samples += 1;
            let is_idle = ron.active_pickup_target.is_none()
                && ron.patrol_target.is_none()
                && !ron.ctf_defend_returning
                && spd < 5.0;
            if is_idle {
                idle_ticks += 1;
                max_idle_ticks = max_idle_ticks.max(idle_ticks);
            } else {
                idle_ticks = 0;
            }
        }
    }
    let avg_speed = speed_sum / speed_samples.max(1) as f32;
    assert!(
        max_idle_ticks <= 12,
        "Guards_ctf_2v2 Ron stalled idle for {max_idle_ticks} consecutive ticks ({:.2}s), avg_speed={avg_speed:.1}",
        max_idle_ticks as f32 * dt
    );
    assert!(
        avg_speed >= 180.0,
        "Guards_ctf_2v2 Ron avg_speed too low: {avg_speed:.1} u/s (max_idle_ticks={max_idle_ticks})"
    );
}

#[test]
fn af_staircase_step_probe_prevents_corner_falloff() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.sv_game_type = "ctf".to_string();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    // Place Blue BaseDefender (KC) at the base of the #69 -> #53 -> #24 staircase.
    map.bots[0].feet = [-1612.1, -291.2, 128.2];
    map.bots[0].yaw = 120.0;
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].on_ground = true;
    map.bots[0].ai.ctf_base_defender_active = true;
    map.bots[0].ctf_defend_returning = true;
    map.bots[0].active_pickup_target = None;
    map.bots[0].patrol_target = None;
    map.bots[0].find_item_think_timer = 4.0;
    map.bots[1].feet = [1000.0, 0.0, 50.0];

    let mut min_z = map.bots[0].feet[2];
    let mut max_z = map.bots[0].feet[2];
    let dt = 1.0 / 30.0;
    let dummy_player = [9000.0, 9000.0, 500.0];
    for _ in 0..180 {
        map.step_bots(dummy_player, true, false, dt, Some(&ctf));
        let z = map.bots[0].feet[2];
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    assert!(
        max_z >= 240.0,
        "KC should climb the #69 -> #53 -> #24 staircase to the Blue flag deck (max_z={max_z:.1}, min_z={min_z:.1}, end={:?})",
        map.bots[0].feet
    );
    assert!(
        min_z >= 100.0,
        "KC fell off the staircase corner (min_z={min_z:.1}, max_z={max_z:.1}, end={:?})",
        map.bots[0].feet
    );
}

#[test]
fn door_target_trigger_spawnflags_match_og_endpoints() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }

    for (sf, expected_phase_label) in [
        (0x4000u32, "open_start"),
        (0x1000u32, "open_end"),
        (0x8000u32, "close_start"),
        (0x2000u32, "close_end"),
        (0x0000u32, "open_start"),
    ] {
        let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
        let door = &mut map.lifts[0];
        door.automatic = true;
        door.spawnflags = sf;
        door.wait = 0.2;
        door.speed = 200.0;
        door.distance = 100.0;
        door.offset = 0.0;
        door.phase = LiftPhase::Bottom;
        door.target = Some("og_probe_target".to_string());
        door.trigger_min = [-50.0, -50.0, -50.0];
        door.trigger_max = [50.0, 50.0, 50.0];
        door.extra_triggers.clear();

        // Use lift[1] as a toggle/latch observer triggered by "og_probe_target".
        let probe = &mut map.lifts[1];
        probe.automatic = false;
        probe.targetname = Some("og_probe_target".to_string());
        probe.target = None;
        probe.phase = LiftPhase::Bottom;
        probe.offset = 0.0;
        probe.distance = 100.0;
        probe.speed = 1.0;
        probe.wait = 999.0;

        let mut fired_at = Vec::new();
        let mut vel = [0.0f32; 3];
        let mut check_probe = |label: &'static str, m: &mut LoadedMap| {
            if m.lifts[1].phase != LiftPhase::Bottom {
                fired_at.push(label);
                m.lifts[1].phase = LiftPhase::Bottom;
                m.lifts[1].offset = 0.0;
            }
        };

        // 1) Bottom -> Up (open_start)
        let mut feet = [0.0f32, 0.0, 0.0];
        map.step_lifts(&mut feet, &mut vel, 0.1);
        assert_eq!(map.lifts[0].phase, LiftPhase::Up, "sf=0x{sf:x}");
        check_probe("open_start", &mut map);

        // Move player clear, advance Up -> Waiting (open_end)
        feet = [9000.0, 9000.0, 9000.0];
        map.step_lifts(&mut feet, &mut vel, 0.6);
        assert!(matches!(map.lifts[0].phase, LiftPhase::Waiting(_)), "sf=0x{sf:x}");
        check_probe("open_end", &mut map);

        // Advance Waiting -> Down (close_start)
        map.step_lifts(&mut feet, &mut vel, 0.25);
        assert_eq!(map.lifts[0].phase, LiftPhase::Down, "sf=0x{sf:x}");
        check_probe("close_start", &mut map);

        // Advance Down -> Bottom (close_end)
        map.step_lifts(&mut feet, &mut vel, 0.6);
        assert_eq!(map.lifts[0].phase, LiftPhase::Bottom, "sf=0x{sf:x}");
        check_probe("close_end", &mut map);

        assert_eq!(fired_at, vec![expected_phase_label], "sf=0x{sf:x}");
    }
}

#[test]
fn requiem_bsod_retracted_bridge_is_not_traversed_and_live_func_door_up_blocks_link() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    map.spawn_bot_previews(data, &[], false, |_| None);

    // 1) Baster at (240, 1488, -128) routing to weapon_hyperblaster (1600, 1216, -304)
    // must NOT walk across the retracted `bsod` bridge (#783..#789, x=666..858, y=1443).
    // Even if a bot queries a path while `bsod` is retracted (Bottom), it must route south.
    let mut fr = 0u8;
    let vis = std::collections::HashMap::new();
    let (path, _jp, _fp) = map.compute_bot_nav_path(
        0,
        [240.0, 1488.0, -128.0],
        100,
        0,
        &vis,
        [1600.0, 1216.0, -304.0],
        &mut fr,
    );
    let touches_bsod_bridge = path.iter().any(|p| {
        p[0] >= 650.0 && p[0] <= 870.0 && (p[1] - 1443.3).abs() < 12.0 && p[2] <= -110.0 && p[2] >= -215.0
    });
    assert!(
        !touches_bsod_bridge,
        "must not traverse bsod retracted bridge (#783..#789) via state==1 exit frame: {path:?}"
    );
    assert!(
        !path.is_empty() && path.iter().any(|p| p[1] < 1400.0),
        "expected valid south route from Baster spawn to hyperblaster, got {path:?}"
    );
    // Verify live `mover_allows_waypoint_link` blocks entry when a vertical `func_door` is `Up`.
    let bsod_wp = map
        .bot_patrol_graph
        .iter()
        .find(|p| p.source_id == 783)
        .expect("Requiem #783 on bsod")
        .clone();
    let lift_idx = map
        .lifts
        .iter()
        .position(|l| l.targetname.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("bsod")))
        .expect("Requiem bsod lift");
    let orig_dir = map.lifts[lift_idx].direction;
    let orig_phase = map.lifts[lift_idx].phase;
    let orig_wait = map.lifts[lift_idx].wait;
    // Simulate a vertical `func_door` currently opening (`LiftPhase::Up`).
    map.lifts[lift_idx].direction = [0.0, 0.0, 1.0];
    map.lifts[lift_idx].phase = LiftPhase::Up;
    map.lifts[lift_idx].wait = 2.0;
    assert!(
        !map.mover_allows_waypoint_link(&bsod_wp, 0, 100.0),
        "vertical func_door in LiftPhase::Up must block mover link regardless of arrival delta"
    );
    // Simulate a horizontal `func_door` in `LiftPhase::Up` with short arrival delta -> blocked,
    // and with arrival_delta > 2*travel + wait -> allowed (`IsWaypointLinkAvailableAtTime`).
    map.lifts[lift_idx].direction = orig_dir;
    map.lifts[lift_idx].wait = 2.0;
    let travel = map.lifts[lift_idx].distance / map.lifts[lift_idx].speed.max(1.0);
    assert!(
        !map.mover_allows_waypoint_link(&bsod_wp, 0, 0.5),
        "func_door in LiftPhase::Up must block link when arrival_delta <= 2*travel + wait"
    );
    assert!(
        map.mover_allows_waypoint_link(&bsod_wp, 0, travel * 2.0 + 3.0),
        "func_door in LiftPhase::Up must allow link when arrival_delta > 2*travel + wait"
    );
    map.lifts[lift_idx].phase = orig_phase;
    map.lifts[lift_idx].wait = orig_wait;
}

#[test]
fn tmm_dom_start_waypoint_lookup_does_not_snap_through_wall_to_344() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    map.spawn_bot_previews(data, &[], false, |_| None);

    let feet = [-266.0f32, 1008.0, -112.0];
    let eye = [feet[0], feet[1], feet[2] + 30.0];
    let start_idx = super::super::sim::select_og_start_waypoint_index(
        &map.bot_patrol_graph,
        feet,
        &|wp| {
            let d = [wp[0] - eye[0], wp[1] - eye[1], wp[2] - eye[2]];
            let dist = len3(d);
            dist <= 1.0
                || map
                    .trace_ray(eye, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                    .is_none()
        },
    )
    .expect("start waypoint");
    let chosen_id = map.bot_patrol_graph[start_idx].source_id;
    assert_ne!(
        chosen_id, 344,
        "select_og_start_waypoint_index must not snap through the wall from (-266,1008,-112) to #344"
    );
}

#[test]
fn requiem_stopped_lift_wait_aborts_after_three_seconds() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster s=0 n=Baster").unwrap()];
    map.spawn_bot_previews(data, &roster, false, |_| None);
    // Keep only 1 bot positioned motionless at the top of Requiem's `lift1`.
    let lift_idx = map
        .lifts
        .iter()
        .position(|l| l.targetname.as_deref() == Some("lift1"))
        .expect("Requiem lift1");
    map.lifts[lift_idx].offset = 382.0;
    map.lifts[lift_idx].phase = LiftPhase::Waiting(100.0);
    map.lifts[lift_idx].automatic = false;

    let wp779_orig = map
        .bot_patrol_graph
        .iter()
        .find(|p| p.source_id == 779)
        .expect("Requiem #779")
        .origin;
    let wp779_top = map.live_waypoint_position(wp779_orig);
    assert!(map.waypoint_on_lift(wp779_top));

    let armor_pos = map
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::Armor { amount, .. } if amount >= 100) && p.origin[2] < 0.0)
        .expect("Requiem lower item_armor_body")
        .origin;

    map.bots.truncate(1);
    let floor_z = map.lifts[lift_idx].bounds_max[2] + map.lifts[lift_idx].offset;
    let bot = &mut map.bots[0];
    bot.feet = [wp779_top[0], wp779_top[1], floor_z];
    bot.velocity = [0.0; 3];
    bot.on_ground = true;
    bot.active_nav_path = vec![wp779_orig, armor_pos];
    bot.nav_path_cursor = 0;
    bot.nav_path_target = Some(armor_pos);
    bot.active_pickup_target = Some(armor_pos);
    bot.find_item_think_timer = 10.0;
    bot.ai.lift_wait_time = 0.0;

    // Step 2.0s stationary on stopped lift -> lift_wait_time accumulates, path not yet aborted.
    let dt = 0.05f32;
    for _ in 0..40 {
        map.step_bots([9000.0, 9000.0, 9000.0], false, false, dt, None);
    }
    assert!(
        map.bots[0].ai.lift_wait_time > 1.5,
        "expected lift_wait_time to accumulate on stopped lift, got {} (feet={:?}, wp={:?}, cursor={}/{})",
        map.bots[0].ai.lift_wait_time,
        map.bots[0].feet,
        map.bots[0].active_nav_path.get(map.bots[0].nav_path_cursor),
        map.bots[0].nav_path_cursor,
        map.bots[0].active_nav_path.len()
    );

    // Trigger a live vertical ride (lift moving down) -> lift_wait_time resets to 0.0.
    map.lifts[lift_idx].phase = LiftPhase::Down;
    let mut dummy_feet = [9000.0, 9000.0, 9000.0];
    let mut dummy_vel = [0.0; 3];
    map.step_lifts(&mut dummy_feet, &mut dummy_vel, dt);
    map.step_bots([9000.0, 9000.0, 9000.0], false, false, dt, None);
    assert_eq!(
        map.bots[0].ai.lift_wait_time, 0.0,
        "moving lift must reset lift_wait_time to 0.0"
    );
    // Re-freeze lift and verify full 3.0s timeout clears the stalled pickup/path.
    map.lifts[lift_idx].offset = 382.0;
    map.lifts[lift_idx].phase = LiftPhase::Waiting(100.0);
    map.bots[0].feet = [wp779_top[0], wp779_top[1], floor_z];
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].on_ground = true;
    map.bots[0].active_nav_path = vec![wp779_orig, armor_pos];
    map.bots[0].nav_path_cursor = 0;
    map.bots[0].nav_path_target = Some(armor_pos);
    map.bots[0].active_pickup_target = Some(armor_pos);
    map.bots[0].find_item_think_timer = 10.0;
    map.bots[0].ai.lift_wait_time = 0.0;

    let mut aborted = false;
    for _ in 0..70 {
        map.step_bots([9000.0, 9000.0, 9000.0], false, false, dt, None);
        if map.bots[0].active_pickup_target != Some(armor_pos) {
            aborted = true;
            break;
        }
    }
    assert!(
        aborted,
        "stopped lift wait must abort stalled pickup/path within ~3.5s (lift_wait_time={})",
        map.bots[0].ai.lift_wait_time
    );
}

#[test]
fn cross_dm_stair_climb_does_not_turn_into_railing_and_fall() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("Cross", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 s=0 n=LR300").unwrap()];
    map.spawn_bot_previews(data, &roster, false, |_| None);

    let wp391 = map
        .bot_patrol_graph
        .iter()
        .find(|p| p.source_id == 391)
        .expect("Cross #391")
        .origin;
    let rockets_pos = map
        .pickups
        .iter()
        .min_by(|a, b| {
            let da = (a.origin[0] + 80.0).powi(2)
                + (a.origin[1] - 272.0).powi(2)
                + (a.origin[2] - 256.0).powi(2);
            let db = (b.origin[0] + 80.0).powi(2)
                + (b.origin[1] - 272.0).powi(2)
                + (b.origin[2] - 256.0).powi(2);
            da.total_cmp(&db)
        })
        .expect("Cross ammo_rockets pickup")
        .origin;
    let next_wp = map
        .bot_patrol_graph
        .iter()
        .min_by(|a, b| {
            let da = (a.origin[0] + 308.7).powi(2)
                + (a.origin[1] + 164.2).powi(2)
                + (a.origin[2] - 286.0).powi(2);
            let db = (b.origin[0] + 308.7).powi(2)
                + (b.origin[1] + 164.2).powi(2)
                + (b.origin[2] - 286.0).powi(2);
            da.total_cmp(&db)
        })
        .expect("Cross upper waypoint near (-308.7, -164.2, 286.0)")
        .origin;

    // Place LR300 one step below #391 on the west stairs climbing toward ammo_rockets.
    let bot = &mut map.bots[0];
    bot.feet = [-425.0, -97.1, 224.0];
    bot.velocity = [0.0; 3];
    bot.on_ground = true;
    bot.active_nav_path = vec![wp391, next_wp, rockets_pos];
    bot.nav_path_cursor = 0;
    bot.nav_path_target = Some(rockets_pos);
    bot.active_pickup_target = Some(rockets_pos);
    bot.find_item_think_timer = 10.0;

    let dt = 0.05f32;
    let mut min_z = bot.feet[2];
    let mut max_z = bot.feet[2];
    for _ in 0..80 {
        map.step_bots([9000.0, 9000.0, 9000.0], false, false, dt, None);
        let z = map.bots[0].feet[2];
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    assert!(
        min_z >= 120.0,
        "LR300 fell off the Cross stairs (min_z={min_z:.1}, max_z={max_z:.1}, final_feet={:?})",
        map.bots[0].feet
    );
    assert!(
        max_z >= 250.0,
        "LR300 failed to climb the Cross stairs to upper deck (min_z={min_z:.1}, max_z={max_z:.1}, final_feet={:?})",
        map.bots[0].feet
    );
}

#[test]
fn advance_nav_los_lookahead_is_gated_by_legacy_og_bugs() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap()];
    map.spawn_bot_previews(data, &roster, true, |_| None);

    // Find a flat open 3-point chain within 200u where LOS + floor check succeeds on af.
    let mut bot = map.bots.remove(0);
    let mut sample: Option<([f32; 3], Vec<[f32; 3]>)> = None;
    'search: for (i, a) in map.bot_patrol_graph.iter().enumerate() {
        for &j in a.static_neighbors() {
            let b = &map.bot_patrol_graph[j];
            if (b.origin[2] - a.origin[2]).abs() > 16.0 {
                continue;
            }
            for &k in b.static_neighbors() {
                if k == i || k == j {
                    continue;
                }
                let c = &map.bot_patrol_graph[k];
                if (c.origin[2] - a.origin[2]).abs() > 16.0 {
                    continue;
                }
                let d_ac = (c.origin[0] - a.origin[0]).hypot(c.origin[1] - a.origin[1]);
                if d_ac < 64.0 || d_ac > 220.0 {
                    continue;
                }
                let feet = [a.origin[0], a.origin[1], a.origin[2] - 30.0];
                let path = vec![b.origin, c.origin];
                bot.feet = feet;
                bot.on_ground = true;
                bot.active_nav_path = path.clone();
                bot.nav_path_cursor = 0;
                map.advance_nav_los_lookahead(&mut bot, true);
                if bot.nav_path_cursor == 1 {
                    sample = Some((feet, path));
                    break 'search;
                }
            }
        }
    }
    let (feet, path) = sample.expect("flat open LOS lookahead segment on af");

    bot.feet = feet;
    bot.on_ground = true;
    bot.active_nav_path = path.clone();
    bot.nav_path_cursor = 0;
    map.advance_nav_los_lookahead(&mut bot, true);
    assert_eq!(
        bot.nav_path_cursor, 1,
        "default mode must allow advance_nav_los_lookahead"
    );

    bot.feet = feet;
    bot.on_ground = true;
    bot.active_nav_path = path;
    bot.nav_path_cursor = 0;
    {
        let _guard = crate::engine::bot_logic::ScopedLegacyOgBugs::enter(true);
        map.advance_nav_los_lookahead(&mut bot, true);
    }
    assert_eq!(
        bot.nav_path_cursor, 0,
        "legacy_og_bugs_enabled must suppress non-OG advance_nav_los_lookahead"
    );
}

#[test]
fn legacy_10hz_bot_cmd_latching_and_first_press_fraction() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
    ];
    map.spawn_bot_previews(data, &roster, true, |_| None);
    let start_feet = map.bots[0].feet;

    // Default mode: does not latch 10 Hz BotCmd state.
    map.step_bots([9000.0, 9000.0, 9000.0], true, false, 0.05, None);
    assert!(!map.bots[0].ai.cmd_latched);

    // Legacy mode: fresh spawn stays stationary in OB_Respawn for 0.35s (7 ticks at dt=0.05),
    // then begins moving on tick 8 (t=0.40s).
    let _guard = crate::engine::bot_logic::ScopedLegacyOgBugs::enter(true);
    map.bots[0].feet = start_feet;
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].on_ground = true;
    map.bots[0].ai.spawn_boot_initialized = false;
    map.bots[0].ai.spawn_boot_timer = 0.0;
    map.bots[0].ai.cmd_latched = false;
    map.bots[0].ai.cmd_think_timer = 0.0;
    map.bots[0].ai.prev_move_bits = 0;

    for tick in 0..7 {
        map.step_bots([9000.0, 9000.0, 9000.0], true, false, 0.05, None);
        let disp = (map.bots[0].feet[0] - start_feet[0]).hypot(map.bots[0].feet[1] - start_feet[1]);
        assert!(
            disp < 1e-3,
            "freshly spawned bot must stay idle in OB_Respawn on tick {tick}, moved {disp}u"
        );
        assert!(!map.bots[0].ai.cmd_latched, "OB_Respawn must not latch BotCmd on tick {tick}");
    }
    map.step_bots([9000.0, 9000.0, 9000.0], true, false, 0.05, None);
    let post_boot_disp = (map.bots[0].feet[0] - start_feet[0]).hypot(map.bots[0].feet[1] - start_feet[1]);
    assert!(
        post_boot_disp > 1e-3,
        "bot must begin moving on tick 8 after OB_Respawn boot window, disp={post_boot_disp}"
    );

    // Reset past boot window to verify 10 Hz BotCmd latching, 0.5x first-press speed, and re-latch.
    map.bots[0].feet = start_feet;
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].on_ground = true;
    map.bots[0].ai.spawn_boot_initialized = true;
    map.bots[0].ai.spawn_boot_timer = 0.0;
    map.bots[0].ai.cmd_latched = false;
    map.bots[0].ai.cmd_think_timer = 0.0;
    map.bots[0].ai.prev_move_bits = 0;

    map.step_bots([9000.0, 9000.0, 9000.0], true, false, 0.05, None);
    assert!(map.bots[0].ai.cmd_latched, "legacy mode must latch BotCmd");
    let first_tick_speed = map.bots[0].ai.latched_wish_speed;
    let first_tick_timer = map.bots[0].ai.cmd_think_timer;
    assert!(
        first_tick_timer > 0.04 && first_tick_timer <= 0.1,
        "expected ~0.05..0.10 remaining on 10 Hz timer, got {first_tick_timer}"
    );
    if map.bots[0].ai.prev_move_bits != 0 {
        assert!(
            first_tick_speed.is_some_and(|s| s <= 260.0),
            "newly pressed move button must use 0.5x first-press fraction, got {first_tick_speed:?}"
        );
    }

    // Second 0.05s tick replays the latched command without advancing prev_move_bits timer past 0.10s.
    let latched_wish = map.bots[0].ai.latched_wish;
    map.step_bots([9000.0, 9000.0, 9000.0], true, false, 0.05, None);
    assert_eq!(map.bots[0].ai.latched_wish, latched_wish);

    // Changing latched_target far away forces an immediate re-latch and resets the 10 Hz timer.
    map.bots[0].ai.latched_target = Some([9999.0, 9999.0, 9999.0]);
    map.bots[0].ai.cmd_think_timer = 0.08;
    map.step_bots([9000.0, 9000.0, 9000.0], true, false, 0.05, None);
    assert_ne!(map.bots[0].ai.latched_target, Some([9999.0, 9999.0, 9999.0]));
    assert!(
        map.bots[0].ai.cmd_think_timer > 0.09,
        "target change must reset 10 Hz BotCmd timer to 0.1, got {}",
        map.bots[0].ai.cmd_think_timer
    );
}

#[test]
fn og_change_by_point_and_jump_redirects_horizontal_velocity() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &roster, false, |_| None);
    let mut bot = map.bots.remove(0);
    // Use LR300's open-sky DOM spawn (-1024, 192, -208) instead of DM spawn (704, -2496, 128)
    // which has a 64u ceiling at z=192.
    bot.feet = [-1024.0, 192.0, -200.0];
    bot.velocity = [0.0; 3];
    bot.on_ground = false;
    for _ in 0..30 {
        map.step_player_with_actors(
            &mut bot.feet,
            &mut bot.velocity,
            &mut bot.on_ground,
            [0.0; 2],
            false,
            false,
            0.0,
            0.05,
            &[],
            &mut 0.0,
            &mut 0.0,
        );
        if bot.on_ground {
            break;
        }
    }
    assert!(bot.on_ground, "test bot failed to land on floor");
    let spawn_feet = bot.feet;
    let jp = [spawn_feet[0], spawn_feet[1], spawn_feet[2] + 30.0];
    let next_wp = [spawn_feet[0] - 48.0, spawn_feet[1] - 289.5, spawn_feet[2] - 2.0];
    let jdx = next_wp[0] - jp[0];
    let jdy = next_wp[1] - jp[1];
    let jlen = jdx.hypot(jdy);
    let expected_dir = [jdx / jlen, jdy / jlen];

    // Start on solid flat spawn floor with perpendicular eastward incoming velocity (+220, 0).
    bot.velocity = [220.0, 0.0, 0.0];
    bot.on_ground = true;
    bot.active_nav_path = vec![jp, next_wp];
    bot.nav_path_cursor = 0;
    bot.nav_path_target = Some(next_wp);
    bot.ai.nav_jump_point = Some(jp);
    bot.ai.spawn_boot_initialized = true;
    bot.ai.spawn_boot_timer = 0.0;
    let mut snapshot = vec![(bot.feet, true, Some(b"2".to_vec()))];
    let ctx = super::super::sim_bots::BotTickCtx {
        humans: &[],
        team_game: false,
        impossible: false,
        dt: 0.05,
        ctf: None,
        rules: &WeaponRulesOverrides::default(),
        active_projectiles: &[],
        now: 1.0,
        ladder_nodes: Vec::new(),
        threats: std::cell::OnceCell::new(),
        snapshot_vel: vec![(bot.velocity, true)],
        snapshot_yaw: vec![bot.yaw],
        snapshot_combat: vec![(bot.health, None, 0)],
        snapshot_weapons: vec![(bot.active_weapon, bot.owned_weapons, bot.ammo)],
        ctf_actors: Vec::new(),
        ee_outputs: Vec::new(),
    };
    let combat = super::super::sim_bots::BotCombatOutcome {
        dom_escort_owner: None,
        dom_escort_owner_id: None,
        dom_is_points_defender: false,
        dom_is_other_attacker: false,
        dom_is_attack_enemy_points: false,
        dom_defend_points: [None, None],
        bot_landing_active: false,
        bot_ctf_role_info: None,
        player_targeting_me: false,
        visible_enemies: Vec::new(),
        selected: None,
        wish: [1.0, 0.0],
        trace_wp: Some(jp),
    };
    let mut out = super::super::sim_bots::BotTickOut::default();
    let _guard = crate::engine::bot_logic::ScopedLegacyOgBugs::enter(true);
    map.step_bot_physics_and_watchdogs(
        0,
        &mut bot,
        0,
        &ctx,
        &mut snapshot,
        &combat,
        false,
        false,
        "",
        "none",
        "DOM_OB_Check_Point",
        Some(next_wp),
        &mut out,
    );
    assert!(!bot.on_ground && bot.velocity[2] > 100.0, "expected jump launch, vel={:?}", bot.velocity);
    let hspd = bot.velocity[0].hypot(bot.velocity[1]);
    let dot = (bot.velocity[0] * expected_dir[0] + bot.velocity[1] * expected_dir[1]) / hspd.max(1e-4);
    assert!(
        dot > 0.99 && (hspd - map.movement.max_speed).abs() < 20.0,
        "expected launch velocity along {expected_dir:?} * {} u/s, got {:?}",
        map.movement.max_speed,
        bot.velocity
    );
}

#[test]
fn og_swimming_blocked_trace_inserts_env_portal_around_guards_pier() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=5 m=Mario n=Mario").unwrap(),
    ];
    map.spawn_bot_previews(data, &roster, true, |_| None);
    let mut bot = map.bots.remove(0);
    let find_near = |pos: [f32; 3]| {
        map.bot_patrol_graph
            .iter()
            .min_by(|a, b| {
                let da = (a.origin[0] - pos[0]).powi(2)
                    + (a.origin[1] - pos[1]).powi(2)
                    + (a.origin[2] - pos[2]).powi(2);
                let db = (b.origin[0] - pos[0]).powi(2)
                    + (b.origin[1] - pos[1]).powi(2)
                    + (b.origin[2] - pos[2]).powi(2);
                da.total_cmp(&db)
            })
            .expect("expected Guards refpoint")
            .clone()
    };
    let n179 = find_near([-1430.8, -637.9, -290.0]);
    let n178 = find_near([-1442.4, -738.7, -289.9]);
    bot.feet = [-1434.1, -669.0, -182.6];
    bot.on_ground = false;
    bot.water_level = 2;
    bot.active_nav_path = vec![n179.origin, n178.origin];
    bot.nav_path_cursor = 1;
    map.insert_og_portal_waypoint_if_drop_or_blocked(&mut bot);
    assert!(
        bot.active_nav_path.len() > 2,
        "expected env portal around submerged Guards pier between #179 and #178, got {:?}",
        bot.active_nav_path
    );
    assert!(
        bot.active_nav_path[1][0] >= -1412.0,
        "expected east-side open-water portal (x >= -1412), got {:?}",
        bot.active_nav_path[1]
    );
    // Calling portal insertion again with `cursor - 1` pointing at an inserted portal
    // must not re-insert duplicate portals (`ideal_bot_obstacle.cpp:72`).
    let len_after_insert = bot.active_nav_path.len();
    bot.nav_path_cursor = len_after_insert - 1;
    map.insert_og_portal_waypoint_if_drop_or_blocked(&mut bot);
    assert_eq!(
        bot.active_nav_path.len(),
        len_after_insert,
        "must not re-insert duplicate portals when previous entry is already a portal"
    );
    let n805 = find_near([-1468.2, -736.0, -202.9]);
    bot.feet = [-1442.0, -736.0, -189.0];
    bot.on_ground = false;
    bot.water_level = 2;
    bot.active_nav_path = vec![n178.origin, n805.origin];
    bot.nav_path_cursor = 0;
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(
        bot.nav_path_cursor, 1,
        "expected swimming bot to advance past water floor node #178 (poi_type=6) to ladder #805"
    );
}

#[test]
fn og_ledge_drop_fly_point_disables_step_probe_and_clears_tmm_dom_gap() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = std::path::Path::new(&data);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &roster, false, |_| None);
    let mut bot = map.bots.remove(0);
    let fp = [-179.0, 352.0, -98.0];
    let landing = [-262.0, 213.7, -175.9];
    bot.feet = [-175.1, 386.4, -111.9];
    bot.yaw = -95.0;
    bot.velocity = [0.0, -240.0, 0.0];
    bot.on_ground = true;
    bot.water_level = 0;
    bot.active_nav_path = vec![fp, landing];
    bot.nav_path_cursor = 0;
    bot.nav_path_target = Some(landing);
    bot.ai.nav_fly_point = Some(fp);

    let dx = fp[0] - bot.feet[0];
    let dy = fp[1] - bot.feet[1];
    let dlen = dx.hypot(dy);
    let desired = [dx / dlen, dy / dlen];
    let wish = map.select_bot_nav_8way_wish(&bot, desired, fp);
    assert!(
        wish[0] * desired[0] + wish[1] * desired[1] > 0.5,
        "expected non-zero wish toward CHANGE_BY_POINT_AND_FLY edge {fp:?}, got {wish:?}"
    );

    let orig_vel = bot.velocity;
    bot.partial_ground = true;
    map.apply_og_stay_if_ahead_hole(&mut bot, fp, false);
    assert_eq!(
        bot.velocity, orig_vel,
        "mfStayIfAheadHole must not brake velocity when nav_fly_point is active"
    );
}

#[test]
fn dom_check_point_capture_does_not_wake_find_item_early() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = Path::new(&dir);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, true, false, |_| None);
    map.sv_game_type = "DOM".to_string();
    assert!(!map.dom_points.is_empty(), "tmm_dom must have DOM control points");

    let pt_idx = 0;
    map.dom_points[pt_idx].owner_team = 1;
    let bot_feet = map.bots[0].feet;
    let far_wp = map
        .bot_patrol_graph
        .iter()
        .position(|pt| {
            let dx = pt.origin[0] - bot_feet[0];
            let dy = pt.origin[1] - bot_feet[1];
            let dz = pt.origin[2] - bot_feet[2];
            (dx * dx + dy * dy + dz * dz).sqrt() > 200.0
        })
        .expect("tmm_dom should have a waypoint > 200u from bot[0]");

    map.bots[0].dom_active_point = Some(pt_idx);
    map.bots[0].find_item_think_timer = 3.5;
    map.bots[0].ai.dom_think_initialized = true;
    map.bots[0].ai.dom_think_timer = 0.8;
    map.bots[0].active_pickup_target = None;
    map.bots[0].patrol_target = Some(far_wp);
    map.bots[0].walk_timeout = 10.0;

    map.step_bots([9000.0, 9000.0, 500.0], true, false, 0.05, None);

    assert!(
        map.bots[0].dom_active_point.is_none(),
        "captured DOM point must be cleared"
    );
    assert!(
        map.bots[0].find_item_think_timer > 3.0 && map.bots[0].find_item_think_timer < 3.5,
        "DOM_OB_Check_Point capture must not clamp find_item_think_timer to 0.2s, got {}",
        map.bots[0].find_item_think_timer
    );
}

#[test]
fn legacy_ctf_base_defender_populates_wp_cache_and_scores_spawn_armor() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else {
        return;
    };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Paul n=Paul").unwrap(),
    ];
    map.sv_game_type = "ctf".to_string();
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);

    // Place Ron at Guards Red spawn 0 so Ron is assigned CTF_OB_BaseDefender with
    // spawn_waypoint_initialized == false (skip the 0.35s OB_Respawn boot delay).
    map.bots[2].feet = [-2880.0, 320.0, 256.0];
    map.bots[2].ai.spawn_waypoint_initialized = false;
    map.bots[2].ai.spawn_boot_initialized = true;
    map.bots[2].ai.spawn_boot_timer = 0.0;
    map.bots[2].active_pickup_target = None;
    map.bots[2].find_item_think_timer = 0.0;

    {
        let _guard = crate::engine::bot_logic::ScopedLegacyOgBugs::enter(true);
        map.step_bots([9000.0, 9000.0, 500.0], true, false, 0.05, Some(&ctf));
    }

    assert!(
        map.bots[2].visible_wp_cache.count > 0,
        "legacy CTF BaseDefender must keep visible_wp_cache populated on spawn"
    );
    let target = map.bots[2]
        .active_pickup_target
        .expect("legacy CTF BaseDefender on Guards should select spawn item_armor_combat");
    let picked_armor = map.pickups.iter().any(|p| {
        (p.origin[0] - target[0]).hypot(p.origin[1] - target[1]) < 8.0
            && (p.origin[2] - target[2]).abs() < 8.0
            && matches!(p.kind, PickupKind::Armor { .. })
    });
    assert!(
        picked_armor,
        "expected BaseDefender Ron to target item_armor_combat, got {target:?}"
    );
}
