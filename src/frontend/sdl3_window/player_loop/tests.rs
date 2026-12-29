//! Headless gameplay baseline fixtures and input/presentation separation tests.

use std::path::PathBuf;

use crate::engine::bot_logic::BotRosterEntry;
use crate::engine::sim::{
    CommandButtons, GameplayEvent, PlayerCommand, PlayerInputAccumulator,
};
use crate::frontend::map_view::{load_slv_map, LoadedMap, PickupKind};

use super::presentation::{
    apply_presentation_timers, consume_presentation_events, RecordingAudioSink,
};
use super::{step_gameplay, GameplayStepConfig};
use super::super::session::{ActiveGameSession, ViewOriginSpring, ViewWeaponSpring, ViewZoom};
use super::super::settings::{GameOptionsSettings, LocalizationTable};

fn test_data_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data"));
    dir.join("Maps").is_dir().then_some(dir)
}

fn load_enter_headless() -> Option<(PathBuf, LoadedMap)> {
    let data = test_data_dir()?;
    let map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).ok()?;
    Some((data, map))
}

fn make_test_session(feet: [f32; 3]) -> ActiveGameSession {
    ActiveGameSession {
        zoom: ViewZoom::default(),
        mission_title: "Enter".into(),
        task_type: "Deathmatch".into(),
        score_limit: Some(20),
        time_limit_secs: None,
        mission_index: None,
        briefing_text: None,
        match_result: None,
        match_end_reason: None,
        announcement_remaining: 0.0,
        ctf: None,
        team_score_audio: Default::default(),
        deathmatch_score_audio: Default::default(),
        bot_skill: 1,
        feet_pos: feet,
        velocity: [0.0; 3],
        on_ground: true,
        knockback_time: 0.0,
        landing_time: 0.0,
        noclip: false,
        god: false,
        notarget: false,
        fly: false,
        health: 100,
        deaths: 0,
        frags: 0,
        armor: 0,
        active_weapon: 0,
        owned_weapons: [true, false, false, false, false, false, false, false, false],
        ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0],
        fire_cooldown: 0.0,
        recoil_kick: 0.0,
        weapon_fire_animation: None,
        elektra_release_elapsed: None,
        machinegun_release_elapsed: None,
        hyperblaster_release_elapsed: None,
        hyperblaster_events: None,
        machinegun_events: None,
        elektra_events: None,
        muzzle_flash_timer: 0.0,
        last_hud_shot: None,
        projectiles: Vec::new(),
        impacts: Vec::new(),
        hurt_cooldown: 0.0,
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        player_model: b"baster".to_vec(),
        water_level: 0,
        underwater_sound_timer: 0.0,
        air_deadline: 20.0,
        liquid_pain_until: 0.0,
        drown_damage: 2,
        step_sound_cooldown: 0.0,
        pain_sound_cooldown: 0.0,
        brass_sound_timer: None,
        weapon_rules: Default::default(),
        sonic_clouds: Vec::new(),
        weapon_switch: None,
        pending_weapon_switch: None,
        weapon_hand: 0,
        v_gun_offset: [0.0; 3],
        tactical_bleed: [0; 4],
        tactical_bleed_accum: 0.0,
        tactical_bleed_drop_timer: 0.0,
        tactical_organ_damage: [0; 4],
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        view_weapon_spring: ViewWeaponSpring::default(),
        medipacks: 0,
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        target_player_hint: None,
        damage_view_kick: (0.0, 0.0, 0.0),
        damage_indicator: None,
        weapon_bar_highlight_timer: 0.0,
        pickup_hud: Default::default(),
        match_elapsed: 0.0,
        third_person: false,
        bob_cycle: 0.0,
        bob_xy_speed: 0.0,
        previous_view: Default::default(),
        view_origin_spring: ViewOriginSpring::default(),
        view_origin_spring_offset: [0.0; 3],
        death_cam: None,
        respawn_input_locked: false,
        death_gibbed: false,
        death_raw_health: 0,
        spread_rng: 0x9e37_79b9,
    }
}

fn default_cfg(sim_time_sec: f32) -> GameplayStepConfig {
    GameplayStepConfig {
        force_respawn_delay: 0.0,
        auto_switch_weapon: false,
        sim_time_sec,
    }
}

fn run_movement_sequence(map: &mut LoadedMap, sess: &mut ActiveGameSession, collect_events: bool) -> (bool, bool, Vec<GameplayEvent>) {
    let dt = 1.0 / 60.0;
    let mut t = 0.0f32;
    let mut saw_jump_event = false;
    let mut saw_airborne = false;
    let mut events = Vec::new();
    // Settle, walk forward (yaw 180 -> +X is side, +Y is -sin/cos: yaw 180 gives fwd=[0,-1]), strafe, jump, land.
    for tick in 0..140 {
        t += dt;
        let cmd = if tick < 15 {
            PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() }
        } else if tick < 35 {
            PlayerCommand { forward_move: 1.0, aim_yaw_deg: 180.0, ..Default::default() }
        } else if tick < 50 {
            PlayerCommand { side_move: 1.0, aim_yaw_deg: 180.0, ..Default::default() }
        } else if tick == 50 {
            PlayerCommand {
                forward_move: 1.0,
                aim_yaw_deg: 180.0,
                held_buttons: CommandButtons::JUMP,
                pressed_buttons: CommandButtons::JUMP,
                ..Default::default()
            }
        } else {
            PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() }
        };
        let step_ev = step_gameplay(map, sess, &cmd, dt, default_cfg(t));
        if step_ev.iter().any(|e| matches!(e, GameplayEvent::PlayerJumped { .. })) {
            saw_jump_event = true;
        }
        if !sess.on_ground {
            saw_airborne = true;
        }
        if collect_events {
            events.extend(step_ev);
        }
    }
    (saw_jump_event, saw_airborne, events)
}

#[test]
fn baseline_fixture_movement_walk_jump_land() {
    let Some((_, mut map)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let mut sess = make_test_session(start);
    let (saw_jump_event, saw_airborne, _) = run_movement_sequence(&mut map, &mut sess, true);

    assert!(saw_jump_event, "expected PlayerJumped event on tick 50");
    assert!(saw_airborne, "expected player to become airborne during jump");
    assert!(sess.feet_pos.iter().all(|v| v.is_finite()));
    assert!(sess.velocity.iter().all(|v| v.is_finite()));
    assert!(sess.on_ground, "expected player to land after jump: feet={:?} vel={:?}", sess.feet_pos, sess.velocity);
    // Forward at yaw 180 moves along -Y; strafe right at yaw 180 moves along -X.
    assert!(sess.feet_pos[1] < start[1] - 20.0, "expected -Y forward motion: {:?} -> {:?}", start, sess.feet_pos);
    assert!(sess.feet_pos[0] < start[0] - 20.0, "expected -X strafe motion: {:?} -> {:?}", start, sess.feet_pos);
    assert!((sess.feet_pos[2] - start[2]).abs() < 2.0, "expected return to floor Z: {:?} -> {:?}", start, sess.feet_pos);
}

#[test]
fn baseline_fixture_firing_and_bot_kill_scores_frag() {
    let Some((data, mut map)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let roster = [BotRosterEntry::parse(b"LR300 t=2 s=0 n=Target").unwrap()];
    let _ = map.spawn_bot_previews(&data, &roster, false, |_| None);
    assert!(!map.bots.is_empty());
    // Place target bot straight along -Y (yaw = 180 -> fwd = [0, -1]) in the open corridor.
    let target_pos = [-160.0, -16.0, 4.0125];
    let eye = [start[0], start[1], start[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT];
    assert!(
        map.trace_ray(eye, [0.0, -1.0, 0.0], (start[1] - target_pos[1]).abs()).is_none(),
        "expected clear line of sight along -Y from {eye:?} to {target_pos:?}"
    );
    map.bots[0].feet = target_pos;
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].health = 10;
    map.bots[0].on_ground = true;
    map.bots[0].fire_cooldown = 999.0;

    let mut sess = make_test_session(start);
    // Rifle (slot 4) has ammo_per_shot=1, damage=100, and fires on 1*ft.
    sess.active_weapon = 4;
    sess.owned_weapons[4] = true;
    sess.ammo[4] = 50;
    sess.weapon_rules.og_inaccuracy = false;

    let dt = 1.0 / 60.0;
    let mut events = Vec::new();
    for tick in 0..30 {
        let bf = map.bots[0].feet;
        let dx = bf[0] - sess.feet_pos[0];
        let dy = bf[1] - sess.feet_pos[1];
        let dz = (bf[2] + 32.0) - (sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT);
        let aim_yaw = (-dx).atan2(dy).to_degrees();
        let aim_pitch = (-dz).atan2(dx.hypot(dy).max(1e-4)).to_degrees();
        let cmd = PlayerCommand {
            aim_yaw_deg: aim_yaw,
            aim_pitch_deg: aim_pitch,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        events.extend(step_gameplay(&mut map, &mut sess, &cmd, dt, default_cfg((tick + 1) as f32 * dt)));
    }

    assert_eq!(sess.ammo[4], 49, "expected rifle ammo to decrement by 1");
    assert!(map.bots[0].health <= 0, "expected target bot dead, hp={}", map.bots[0].health);
    assert_eq!(sess.frags, 1, "expected 1 frag credited to player");
    assert!(events.iter().any(|e| matches!(e, GameplayEvent::WeaponFired { weapon_idx: 4, .. })), "missing WeaponFired");
    assert!(events.iter().any(|e| matches!(e, GameplayEvent::HitscanHit { weapon_idx: 4, hit_actor: true, .. })), "missing actor HitscanHit");
    assert!(events.iter().any(|e| matches!(e, GameplayEvent::ScoreChanged { delta: 1, new_frags: 1, .. })), "missing ScoreChanged");
}

#[test]
fn baseline_fixture_pickup_awards_item_and_emits_event() {
    let Some((_, mut map)) = load_enter_headless() else { return };
    let pickup_idx = map
        .pickups
        .iter()
        .position(|p| p.respawn_timer <= 0.0 && matches!(p.kind, PickupKind::Health { .. } | PickupKind::Armor { .. } | PickupKind::Weapon { .. }))
        .expect("Enter should have at least one active pickup");
    let pos = map.pickups[pickup_idx].origin;
    let kind = map.pickups[pickup_idx].kind;

    let mut sess = make_test_session(pos);
    sess.health = 50;
    sess.armor = 0;
    sess.owned_weapons = [true, false, false, false, false, false, false, false, false];
    sess.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];

    let cmd = PlayerCommand::default();
    let events = step_gameplay(&mut map, &mut sess, &cmd, 1.0 / 60.0, default_cfg(0.05));

    assert!(events.iter().any(|e| matches!(e, GameplayEvent::PickupCollected { .. })), "expected PickupCollected event");
    match kind {
        PickupKind::Health { .. } => assert!(sess.health > 50, "expected health to increase from 50"),
        PickupKind::Armor { .. } => assert!(sess.armor > 0, "expected armor to increase from 0"),
        PickupKind::Weapon { weapon_idx, .. } => {
            assert!(sess.owned_weapons[weapon_idx], "expected weapon {weapon_idx} owned");
        }
        _ => {}
    }
}

#[test]
fn baseline_fixture_death_and_respawn_resets_loadout() {
    let Some((_, mut map)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let mut sess = make_test_session(start);
    sess.health = 1;
    sess.armor = 50;
    sess.active_weapon = 2;
    sess.owned_weapons[2] = true;
    sess.ammo[2] = 10;
    sess.weapon_rules.tactical_mode = true;
    sess.weapon_rules.tct_critical_piersing = 0.0;
    sess.weapon_rules.tct_piersing_damage = 20.0;
    sess.tactical_bleed = [1, 0, 0, 0];

    let dt = 0.05;
    let events = step_gameplay(&mut map, &mut sess, &PlayerCommand::default(), dt, default_cfg(dt));
    assert_eq!(sess.health, 0);
    assert_eq!(sess.deaths, 1);
    assert!(sess.death_cam.is_some());
    assert!(events.iter().any(|e| matches!(e, GameplayEvent::PlayerDied { deaths: 1, .. })), "missing PlayerDied");

    // Advance past minimum death-cam delay (DeathCamera::advance requires strict elapsed > 2.0s).
    let mut respawn_events = Vec::new();
    for tick in 0..45 {
        let attack = tick >= 40;
        let cmd = PlayerCommand {
            held_buttons: if attack { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 40 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        respawn_events.extend(step_gameplay(&mut map, &mut sess, &cmd, dt, default_cfg((tick + 2) as f32 * dt)));
        if sess.death_cam.is_none() {
            break;
        }
    }

    assert_eq!(sess.health, 100);
    assert_eq!(sess.armor, 0);
    assert_eq!(sess.active_weapon, 0);
    assert!(sess.death_cam.is_none());
    assert!(respawn_events.iter().any(|e| matches!(e, GameplayEvent::PlayerRespawned { .. })), "missing PlayerRespawned");
    assert!(respawn_events.iter().any(|e| matches!(e, GameplayEvent::CameraSnap { .. })), "missing CameraSnap on respawn");
}

#[test]
fn gameplay_consequences_apply_when_events_are_dropped() {
    let Some((data, mut map_with_events)) = load_enter_headless() else { return };
    let Some((_, mut map_dropped)) = load_enter_headless() else { return };

    // 1. Movement
    let start = [-160.0, 64.0, 4.0125];
    let mut s_ev = make_test_session(start);
    let mut s_drop = make_test_session(start);
    let _ = run_movement_sequence(&mut map_with_events, &mut s_ev, true);
    let _ = run_movement_sequence(&mut map_dropped, &mut s_drop, false);
    assert_eq!(s_ev.feet_pos, s_drop.feet_pos);
    assert_eq!(s_ev.velocity, s_drop.velocity);
    assert_eq!(s_ev.on_ground, s_drop.on_ground);

    // 2. Firing & bot kill
    let roster = [BotRosterEntry::parse(b"LR300 t=2 s=0 n=Target").unwrap()];
    let target_pos = [-160.0, -16.0, 4.0125];
    for map in [&mut map_with_events, &mut map_dropped] {
        let _ = map.spawn_bot_previews(&data, &roster, false, |_| None);
        map.bots[0].feet = target_pos;
        map.bots[0].velocity = [0.0; 3];
        map.bots[0].health = 10;
        map.bots[0].on_ground = true;
        map.bots[0].fire_cooldown = 999.0;
    }
    let mut s_ev = make_test_session(start);
    let mut s_drop = make_test_session(start);
    for s in [&mut s_ev, &mut s_drop] {
        s.active_weapon = 4;
        s.owned_weapons[4] = true;
        s.ammo[4] = 50;
        s.weapon_rules.og_inaccuracy = false;
    }
    let dt = 1.0 / 60.0;
    let aim_at = |map: &LoadedMap, sess: &ActiveGameSession| {
        let bf = map.bots[0].feet;
        let dx = bf[0] - sess.feet_pos[0];
        let dy = bf[1] - sess.feet_pos[1];
        let dz = (bf[2] + 32.0) - (sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT);
        ((-dx).atan2(dy).to_degrees(), (-dz).atan2(dx.hypot(dy).max(1e-4)).to_degrees())
    };
    for tick in 0..30 {
        let (yaw_ev, pitch_ev) = aim_at(&map_with_events, &s_ev);
        let cmd_ev = PlayerCommand {
            aim_yaw_deg: yaw_ev,
            aim_pitch_deg: pitch_ev,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let ev = step_gameplay(&mut map_with_events, &mut s_ev, &cmd_ev, dt, default_cfg((tick + 1) as f32 * dt));
        assert!(!ev.is_empty());
        let (yaw_drop, pitch_drop) = aim_at(&map_dropped, &s_drop);
        let cmd_drop = PlayerCommand {
            aim_yaw_deg: yaw_drop,
            aim_pitch_deg: pitch_drop,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let _ = step_gameplay(&mut map_dropped, &mut s_drop, &cmd_drop, dt, default_cfg((tick + 1) as f32 * dt));
    }
    assert_eq!(s_drop.ammo[4], 49);
    assert_eq!(s_drop.frags, 1);
    assert_eq!(s_ev.ammo, s_drop.ammo);
    assert_eq!(s_ev.frags, s_drop.frags);
    assert_eq!(map_ev_hp(&map_with_events), map_ev_hp(&map_dropped));

    // 3. Death & respawn with dropped events
    s_drop.health = 1;
    s_drop.armor = 40;
    s_drop.weapon_rules.tactical_mode = true;
    s_drop.weapon_rules.tct_critical_piersing = 0.0;
    s_drop.weapon_rules.tct_piersing_damage = 20.0;
    s_drop.tactical_bleed = [1, 0, 0, 0];
    let _ = step_gameplay(&mut map_dropped, &mut s_drop, &PlayerCommand::default(), 0.05, default_cfg(1.0));
    assert_eq!((s_drop.health, s_drop.deaths), (0, 1));
    for tick in 0..45 {
        let cmd = PlayerCommand {
            held_buttons: if tick >= 40 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let _ = step_gameplay(&mut map_dropped, &mut s_drop, &cmd, 0.05, default_cfg(1.0 + tick as f32 * 0.05));
        if s_drop.death_cam.is_none() {
            break;
        }
    }
    assert_eq!((s_drop.health, s_drop.armor, s_drop.death_cam.is_none()), (100, 0, true));
}

fn map_ev_hp(map: &LoadedMap) -> i32 {
    map.bots[0].health
}

#[test]
fn single_shot_across_multi_tick_frame_produces_one_effect() {
    let Some((_, mut map)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let mut sess = make_test_session(start);
    // Rifle (slot 4): ammo_per_shot=1, single_shot_time=ft (0.033s), shell-ejecting.
    sess.active_weapon = 4;
    sess.owned_weapons[4] = true;
    sess.ammo[4] = 50;
    sess.weapon_rules.og_inaccuracy = false;

    let mut acc = PlayerInputAccumulator::new();
    // Single short tap pressed and released before the 3-tick frame runs.
    acc.press(CommandButtons::ATTACK);
    acc.release(CommandButtons::ATTACK);

    let tick_dt = 1.0 / 60.0;
    let frame_dt = tick_dt * 3.0;
    let mut frame_events = Vec::new();
    let mut last_cmd = PlayerCommand::default();
    for tick in 0..3 {
        let cmd = acc.consume_tick();
        last_cmd = cmd;
        frame_events.extend(step_gameplay(
            &mut map,
            &mut sess,
            &cmd,
            tick_dt,
            default_cfg((tick + 1) as f32 * tick_dt),
        ));
    }

    let fired_count = frame_events
        .iter()
        .filter(|e| matches!(e, GameplayEvent::WeaponFired { .. }))
        .count();
    assert_eq!(fired_count, 1, "expected exactly 1 WeaponFired across 3 ticks, got {fired_count}");
    assert_eq!(sess.ammo[4], 49, "expected ammo decremented by exactly 1");

    let mut opts = GameOptionsSettings::default();
    opts.shell_ejection = true;
    let loc = LocalizationTable::default();
    let mut hud_feed = Vec::new();
    let mut audio = RecordingAudioSink::default();

    apply_presentation_timers(&mut map, &mut sess, &last_cmd, frame_dt, &opts, &mut audio, frame_dt);
    let out = consume_presentation_events(
        &mut map,
        &mut sess,
        &frame_events,
        &opts,
        &loc,
        &mut hud_feed,
        3.0,
        &mut audio,
        frame_dt,
    );

    assert_eq!(audio.weapon_fire_sounds, 1, "expected 1 weapon fire sound, got {:?}", audio.sounds);
    assert_eq!(out.counts.weapon_fire_sounds, 1);
    assert_eq!(out.counts.shell_casings_spawned, 1);
    assert!(sess.recoil_kick > 0.0, "expected recoil_kick applied once, got {}", sess.recoil_kick);
}
