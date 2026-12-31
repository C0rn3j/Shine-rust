//! Headless gameplay baseline fixtures and input/presentation separation tests.

use std::path::PathBuf;

use crate::engine::bot_logic::BotRosterEntry;
use crate::engine::sim::{
    CommandButtons, GameplayEvent, PlayerCommand, PlayerId, PlayerInputAccumulator,
};
use crate::frontend::map_view::{load_slv_map, LoadedMap, PickupKind};

use super::presentation::{
    apply_presentation_timers, consume_presentation_events, RecordingAudioSink,
};
use super::{begin_player_death, MatchStepConfig};
use crate::frontend::match_sim::{step_match, test_data_dir};
use super::super::session::{LocalPresentationState, MatchState, PlayerState};
use super::super::settings::{GameOptionsSettings, LocalizationTable};

fn load_enter_headless() -> Option<(PathBuf, LoadedMap)> {
    let data = test_data_dir()?;
    let map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).ok()?;
    Some((data, map))
}

fn make_test_match(feet: [f32; 3]) -> (MatchState, PlayerId) {
    let mut ms = MatchState::new(
        "Enter".into(),
        "Deathmatch".into(),
        Some(20),
        None,
        None,
        None,
        None,
        1,
        Default::default(),
    );
    let mut player = PlayerState::new_spawned(feet, b"baster".to_vec(), None, None);
    player.on_ground = true;
    let pid = ms.players.insert(player);
    (ms, pid)
}

fn default_cfg(sim_time_sec: f32) -> MatchStepConfig {
    MatchStepConfig {
        force_respawn_delay: 0.0,
        auto_switch_weapon: false,
        sim_time_sec,
        falling_damage: true,
        friendly_fire: true,
    }
}

fn step_gameplay(
    map: &mut crate::frontend::map_view::MapWorld,
    ms: &mut MatchState,
    pid: PlayerId,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: MatchStepConfig,
) -> Vec<GameplayEvent> {
    step_match(map, ms, &[(pid, *cmd)], dt, cfg)
}

fn aim_at_bot(map: &LoadedMap, player: &PlayerState) -> (f32, f32) {
    let bf = map.bots[0].feet;
    let dx = bf[0] - player.feet_pos[0];
    let dy = bf[1] - player.feet_pos[1];
    let dz = (bf[2] + 32.0) - (player.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT);
    ((-dx).atan2(dy).to_degrees(), (-dz).atan2(dx.hypot(dy).max(1e-4)).to_degrees())
}

fn run_movement_sequence(
    map: &mut crate::frontend::map_view::MapWorld,
    ms: &mut MatchState,
    pid: PlayerId,
    collect_events: bool,
) -> (bool, bool, Vec<GameplayEvent>) {
    let dt = 1.0 / 60.0;
    let mut t = 0.0f32;
    let mut saw_jump_event = false;
    let mut saw_airborne = false;
    let mut events = Vec::new();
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
        let step_ev = step_gameplay(map, ms, pid, &cmd, dt, default_cfg(t));
        if step_ev.iter().any(|e| matches!(e, GameplayEvent::PlayerJumped { .. })) {
            saw_jump_event = true;
        }
        if !ms.players.get(pid).unwrap().on_ground {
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
    let (mut ms, pid) = make_test_match(start);
    let (saw_jump_event, saw_airborne, _) = run_movement_sequence(&mut map, &mut ms, pid, true);
    let p = ms.players.get(pid).unwrap();

    assert!(saw_jump_event, "expected PlayerJumped event on tick 50");
    assert!(saw_airborne, "expected player to become airborne during jump");
    assert!(p.feet_pos.iter().all(|v| v.is_finite()));
    assert!(p.velocity.iter().all(|v| v.is_finite()));
    assert!(p.on_ground, "expected player to land after jump: feet={:?} vel={:?}", p.feet_pos, p.velocity);
    assert!(p.feet_pos[1] < start[1] - 20.0, "expected -Y forward motion: {:?} -> {:?}", start, p.feet_pos);
    assert!(p.feet_pos[0] < start[0] - 20.0, "expected -X strafe motion: {:?} -> {:?}", start, p.feet_pos);
    assert!((p.feet_pos[2] - start[2]).abs() < 2.0, "expected return to floor Z: {:?} -> {:?}", start, p.feet_pos);
}

#[test]
fn baseline_fixture_firing_and_bot_kill_scores_frag() {
    let Some((data, mut map)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let roster = [BotRosterEntry::parse(b"LR300 t=2 s=0 n=Target").unwrap()];
    let _ = map.spawn_bot_previews(&data, &roster, false, |_| None);
    assert!(!map.bots.is_empty());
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

    let (mut ms, pid) = make_test_match(start);
    ms.weapon_rules.og_inaccuracy = false;
    {
        let p = ms.players.get_mut(pid).unwrap();
        p.active_weapon = 4;
        p.owned_weapons[4] = true;
        p.ammo[4] = 50;
    }

    let dt = 1.0 / 60.0;
    let mut events = Vec::new();
    for tick in 0..30 {
        let (aim_yaw, aim_pitch) = aim_at_bot(&map, ms.players.get(pid).unwrap());
        let cmd = PlayerCommand {
            aim_yaw_deg: aim_yaw,
            aim_pitch_deg: aim_pitch,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        events.extend(step_gameplay(&mut map, &mut ms, pid, &cmd, dt, default_cfg((tick + 1) as f32 * dt)));
    }

    let p = ms.players.get(pid).unwrap();
    assert_eq!(p.ammo[4], 49, "expected rifle ammo to decrement by 1");
    assert!(map.bots[0].health <= 0, "expected target bot dead, hp={}", map.bots[0].health);
    assert_eq!(p.frags, 1, "expected 1 frag credited to player");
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

    let (mut ms, pid) = make_test_match(pos);
    {
        let p = ms.players.get_mut(pid).unwrap();
        p.health = 50;
        p.armor = 0;
        p.owned_weapons = [true, false, false, false, false, false, false, false, false];
        p.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
    }

    let cmd = PlayerCommand::default();
    let events = step_gameplay(&mut map, &mut ms, pid, &cmd, 1.0 / 60.0, default_cfg(0.05));
    let p = ms.players.get(pid).unwrap();

    assert!(events.iter().any(|e| matches!(e, GameplayEvent::PickupCollected { .. })), "expected PickupCollected event");
    match kind {
        PickupKind::Health { .. } => assert!(p.health > 50, "expected health to increase from 50"),
        PickupKind::Armor { .. } => assert!(p.armor > 0, "expected armor to increase from 0"),
        PickupKind::Weapon { weapon_idx, .. } => {
            assert!(p.owned_weapons[weapon_idx], "expected weapon {weapon_idx} owned");
        }
        _ => {}
    }
}

#[test]
fn baseline_fixture_death_and_respawn_resets_loadout() {
    let Some((_, mut map)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let (mut ms, pid) = make_test_match(start);
    ms.weapon_rules.tactical_mode = true;
    ms.weapon_rules.tct_critical_piersing = 0.0;
    ms.weapon_rules.tct_piersing_damage = 20.0;
    {
        let p = ms.players.get_mut(pid).unwrap();
        p.health = 1;
        p.armor = 50;
        p.active_weapon = 2;
        p.owned_weapons[2] = true;
        p.ammo[2] = 10;
        p.tactical_bleed = [1, 0, 0, 0];
    }

    let dt = 0.05;
    let events = step_gameplay(&mut map, &mut ms, pid, &PlayerCommand::default(), dt, default_cfg(dt));
    {
        let p = ms.players.get(pid).unwrap();
        assert_eq!(p.health, 0);
        assert_eq!(p.deaths, 1);
        assert!(p.death_cam.is_some());
    }
    assert!(events.iter().any(|e| matches!(e, GameplayEvent::PlayerDied { deaths: 1, .. })), "missing PlayerDied");

    let mut respawn_events = Vec::new();
    for tick in 0..45 {
        let attack = tick >= 40;
        let cmd = PlayerCommand {
            held_buttons: if attack { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 40 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        respawn_events.extend(step_gameplay(&mut map, &mut ms, pid, &cmd, dt, default_cfg((tick + 2) as f32 * dt)));
        if ms.players.get(pid).unwrap().death_cam.is_none() {
            break;
        }
    }

    let p = ms.players.get(pid).unwrap();
    assert_eq!(p.health, 100);
    assert_eq!(p.armor, 0);
    assert_eq!(p.active_weapon, 0);
    assert!(p.death_cam.is_none());
    assert!(respawn_events.iter().any(|e| matches!(e, GameplayEvent::PlayerRespawned { .. })), "missing PlayerRespawned");
    assert!(respawn_events.iter().any(|e| matches!(e, GameplayEvent::CameraSnap { .. })), "missing CameraSnap on respawn");
}

#[test]
fn gameplay_consequences_apply_when_events_are_dropped() {
    let Some((data, mut map_with_events)) = load_enter_headless() else { return };
    let Some((_, mut map_dropped)) = load_enter_headless() else { return };

    let start = [-160.0, 64.0, 4.0125];
    let (mut m_ev, p_ev) = make_test_match(start);
    let (mut m_drop, p_drop) = make_test_match(start);
    let _ = run_movement_sequence(&mut map_with_events, &mut m_ev, p_ev, true);
    let _ = run_movement_sequence(&mut map_dropped, &mut m_drop, p_drop, false);
    {
        let a = m_ev.players.get(p_ev).unwrap();
        let b = m_drop.players.get(p_drop).unwrap();
        assert_eq!(a.feet_pos, b.feet_pos);
        assert_eq!(a.velocity, b.velocity);
        assert_eq!(a.on_ground, b.on_ground);
    }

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
    let (mut m_ev, p_ev) = make_test_match(start);
    let (mut m_drop, p_drop) = make_test_match(start);
    for (m, pid) in [(&mut m_ev, p_ev), (&mut m_drop, p_drop)] {
        m.weapon_rules.og_inaccuracy = false;
        let p = m.players.get_mut(pid).unwrap();
        p.active_weapon = 4;
        p.owned_weapons[4] = true;
        p.ammo[4] = 50;
    }
    let dt = 1.0 / 60.0;
    for tick in 0..30 {
        let (yaw_ev, pitch_ev) = aim_at_bot(&map_with_events, m_ev.players.get(p_ev).unwrap());
        let cmd_ev = PlayerCommand {
            aim_yaw_deg: yaw_ev,
            aim_pitch_deg: pitch_ev,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let ev = step_gameplay(&mut map_with_events, &mut m_ev, p_ev, &cmd_ev, dt, default_cfg((tick + 1) as f32 * dt));
        assert!(!ev.is_empty());
        let (yaw_drop, pitch_drop) = aim_at_bot(&map_dropped, m_drop.players.get(p_drop).unwrap());
        let cmd_drop = PlayerCommand {
            aim_yaw_deg: yaw_drop,
            aim_pitch_deg: pitch_drop,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let _ = step_gameplay(&mut map_dropped, &mut m_drop, p_drop, &cmd_drop, dt, default_cfg((tick + 1) as f32 * dt));
    }
    {
        let a = m_ev.players.get(p_ev).unwrap();
        let b = m_drop.players.get(p_drop).unwrap();
        assert_eq!(b.ammo[4], 49);
        assert_eq!(b.frags, 1);
        assert_eq!(a.ammo, b.ammo);
        assert_eq!(a.frags, b.frags);
    }
    assert_eq!(map_with_events.bots[0].health, map_dropped.bots[0].health);

    m_drop.weapon_rules.tactical_mode = true;
    m_drop.weapon_rules.tct_critical_piersing = 0.0;
    m_drop.weapon_rules.tct_piersing_damage = 20.0;
    {
        let p = m_drop.players.get_mut(p_drop).unwrap();
        p.health = 1;
        p.armor = 40;
        p.tactical_bleed = [1, 0, 0, 0];
    }
    let _ = step_gameplay(&mut map_dropped, &mut m_drop, p_drop, &PlayerCommand::default(), 0.05, default_cfg(1.0));
    {
        let p = m_drop.players.get(p_drop).unwrap();
        assert_eq!((p.health, p.deaths), (0, 1));
    }
    for tick in 0..45 {
        let cmd = PlayerCommand {
            held_buttons: if tick >= 40 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let _ = step_gameplay(&mut map_dropped, &mut m_drop, p_drop, &cmd, 0.05, default_cfg(1.0 + tick as f32 * 0.05));
        if m_drop.players.get(p_drop).unwrap().death_cam.is_none() {
            break;
        }
    }
    let p = m_drop.players.get(p_drop).unwrap();
    assert_eq!((p.health, p.armor, p.death_cam.is_none()), (100, 0, true));
}

#[test]
fn single_shot_across_multi_tick_frame_produces_one_effect() {
    let Some((_, mut map)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let (mut ms, pid) = make_test_match(start);
    ms.weapon_rules.og_inaccuracy = false;
    {
        let p = ms.players.get_mut(pid).unwrap();
        p.active_weapon = 4;
        p.owned_weapons[4] = true;
        p.ammo[4] = 50;
    }

    let mut acc = PlayerInputAccumulator::new();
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
            &mut ms,
            pid,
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
    assert_eq!(ms.players.get(pid).unwrap().ammo[4], 49, "expected ammo decremented by exactly 1");

    let mut opts = GameOptionsSettings::default();
    opts.shell_ejection = true;
    opts.smoke_trails = true;
    let loc = LocalizationTable::default();
    let mut hud_feed = Vec::new();
    let mut audio = RecordingAudioSink::default();
    let mut pres = LocalPresentationState::default();

    apply_presentation_timers(&mut map, &ms, &mut pres, Some(pid), &last_cmd, frame_dt, &opts, true, &mut audio, frame_dt);
    let out = consume_presentation_events(
        &mut map,
        &ms,
        &mut pres,
        Some(pid),
        &frame_events,
        &opts,
        3.5,
        90.0,
        &loc,
        &mut hud_feed,
        3.0,
        &mut audio,
        frame_dt,
    );

    assert_eq!(audio.weapon_fire_sounds, 1, "expected 1 weapon fire sound, got {:?}", audio.sounds);
    assert_eq!(out.counts.weapon_fire_sounds, 1);
    assert_eq!(out.counts.shell_casings_spawned, 1);
    assert!(pres.recoil_kick > 0.0, "expected recoil_kick applied once, got {}", pres.recoil_kick);
    assert_eq!(map.shell_casing_count(), 1, "expected unified Cartridge fragment");
    // Stepping live presentation timers advances the unified casing and emits SmokeGrey puffs.
    apply_presentation_timers(
        &mut map, &ms, &mut pres, Some(pid), &last_cmd, frame_dt, &opts, true, &mut audio, frame_dt + 0.06,
    );
    assert!(map.smoke_grey_puff_count() > 0, "expected SmokeGrey puff from live casing step");
}

#[test]
fn singleplayer_baseline_fixtures_and_team_scoring_via_match_runner() {
    use crate::engine::ctf::Team;
    use crate::frontend::match_sim::{preview_team_scores, MatchConfig, MatchRunner};

    let Some(data) = test_data_dir() else { return };
    let maps_dir = data.join("Maps");

    // 1. Movement + Pickup + Death/Respawn through MatchRunner with exact singleplayer parity.
    let cfg = MatchConfig {
        map_name: "Enter".to_string(),
        task_type: "Deathmatch".to_string(),
        score_limit: Some(20),
        bot_roster: vec![BotRosterEntry::parse(b"LR300 t=2 s=1 n=Enemy").unwrap()],
        ..Default::default()
    };
    let Ok(mut runner) = MatchRunner::load(cfg, &maps_dir, Some(&data)) else { return };
    let pid = runner.join_player("Player".to_string(), None, b"baster".to_vec());

    // Movement: walk, strafe, jump, land.
    let start = [-160.0, 64.0, 4.0125];
    {
        let p = runner.match_state.players.get_mut(pid).unwrap();
        p.feet_pos = start;
        p.velocity = [0.0; 3];
        p.on_ground = true;
    }
    if let Some(bot) = runner.world.bots.first_mut() {
        bot.feet = [2000.0, 2000.0, 0.0];
        bot.velocity = [0.0; 3];
    }
    let (saw_jump, saw_airborne, _) =
        run_movement_sequence(&mut runner.world, &mut runner.match_state, pid, false);
    assert!(saw_jump && saw_airborne, "expected jump and airborne ticks through MatchRunner");

    // Firing + bot kill scores a frag through MatchRunner.
    {
        let p = runner.match_state.players.get_mut(pid).unwrap();
        p.feet_pos = [-160.0, 64.0, 4.0125];
        p.velocity = [0.0; 3];
        p.on_ground = true;
        p.health = 100;
        p.death_cam = None;
        p.active_weapon = 4;
        p.owned_weapons[4] = true;
        p.ammo[4] = 10;
        p.fire_cooldown = 0.0;
        p.weapon_fire_animation = None;
        p.weapon_switch = None;
        let bot = &mut runner.world.bots[0];
        bot.feet = [-160.0, -32.0, 4.0125];
        bot.velocity = [0.0; 3];
        bot.health = 100;
        bot.armor = 0;
        bot.fire_cooldown = 999.0;
    }
    runner.match_state.weapon_rules.og_inaccuracy = false;
    let mut ev = Vec::new();
    for tick in 0..30 {
        let press = if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() };
        ev.extend(runner.step_tick(&[(pid, PlayerCommand {
            aim_yaw_deg: 180.0,
            aim_pitch_deg: 0.0,
            held_buttons: press,
            pressed_buttons: press,
            ..Default::default()
        })]));
        if runner.world.bots[0].health <= 0 {
            break;
        }
    }
    assert!(ev.iter().any(|e| matches!(e, GameplayEvent::WeaponFired { weapon_idx: 4, .. })));
    assert_eq!(runner.match_state.players.get(pid).unwrap().ammo[4], 9);
    assert!(runner.world.bots[0].health <= 0, "expected rifle hit to kill bot via MatchRunner");
    assert_eq!(runner.match_state.players.get(pid).unwrap().frags, 1);

    // Pickup awards item through MatchRunner.
    let hp_idx = runner.world.pickups.iter().position(|p| matches!(p.kind, PickupKind::Health { .. })).unwrap();
    let hp_pos = runner.world.pickups[hp_idx].origin;
    runner.world.pickups[hp_idx].respawn_timer = 0.0;
    {
        let p = runner.match_state.players.get_mut(pid).unwrap();
        p.feet_pos = hp_pos;
        p.velocity = [0.0; 3];
        p.health = 50;
    }
    let pickup_ev = runner.step_tick(&[(pid, PlayerCommand::default())]);
    assert!(pickup_ev.iter().any(|e| matches!(e, GameplayEvent::PickupCollected { .. })));
    assert!(runner.match_state.players.get(pid).unwrap().health > 50);

    // Death and respawn resets loadout through MatchRunner.
    let mut death_ev = Vec::new();
    {
        let p = runner.match_state.players.get_mut(pid).unwrap();
        p.health = 0;
        begin_player_death(&mut runner.world, pid, p, 180.0, false, "MOD1", b"Killed", None, &mut death_ev);
    }
    let mut respawned = false;
    for _ in 0..160 {
        let ev = runner.step_tick(&[(pid, PlayerCommand {
            held_buttons: CommandButtons::ATTACK,
            pressed_buttons: CommandButtons::ATTACK,
            ..Default::default()
        })]);
        if ev.iter().any(|e| matches!(e, GameplayEvent::PlayerRespawned { player_id, .. } if *player_id == pid)) {
            respawned = true;
            break;
        }
    }
    assert!(respawned);
    let p = runner.match_state.players.get(pid).unwrap();
    assert_eq!(p.active_weapon, 0);
    assert_eq!(p.ammo[4], 0);
    assert_eq!(p.health, 100);

    // 2. Team scoring (TDM) via MatchRunner: killing an enemy bot credits Blue, friendly-fire penalizes Blue.
    let tdm_cfg = MatchConfig {
        map_name: "Enter".to_string(),
        task_type: "Team".to_string(),
        score_limit: Some(5),
        bot_roster: vec![
            BotRosterEntry::parse(b"LR300 t=2 s=1 n=RedBot").unwrap(),
            BotRosterEntry::parse(b"Baster t=1 s=1 n=BlueBot").unwrap(),
        ],
        ..Default::default()
    };
    let Ok(mut tdm) = MatchRunner::load(tdm_cfg, &maps_dir, Some(&data)) else { return };
    tdm.match_state.weapon_rules.og_inaccuracy = false;
    let blue_id = tdm.join_player("BlueLead".to_string(), Some(Team::Blue), b"baster".to_vec());
    {
        let p = tdm.match_state.players.get_mut(blue_id).unwrap();
        p.feet_pos = [-160.0, 64.0, 4.0125];
        p.velocity = [0.0; 3];
        p.on_ground = true;
        p.active_weapon = 4;
        p.owned_weapons[4] = true;
        p.ammo[4] = 5;
        p.fire_cooldown = 0.0;
        p.weapon_switch = None;
        tdm.world.bots[0].feet = [-160.0, -32.0, 4.0125];
        tdm.world.bots[0].health = 100;
        tdm.world.bots[0].armor = 0;
        tdm.world.bots[0].fire_cooldown = 999.0;
        tdm.world.bots[1].feet = [2000.0, 2000.0, 0.0];
        tdm.world.bots[1].fire_cooldown = 999.0;
    }
    for tick in 0..30 {
        let press = if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() };
        let _ = tdm.step_tick(&[(blue_id, PlayerCommand {
            aim_yaw_deg: 180.0,
            held_buttons: press,
            pressed_buttons: press,
            ..Default::default()
        })]);
        if tdm.world.bots[0].health <= 0 {
            break;
        }
    }
    let bot_scores: Vec<_> = tdm.world.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
    let (blue_score, red_score) = preview_team_scores(tdm.match_state.players.get(blue_id).unwrap().frags, &bot_scores);
    assert_eq!((blue_score, red_score), (1, 0), "TDM kill of RedBot must credit Blue team");
}

#[test]
fn landing_event_drives_weapon_spring_dip_smoothly_for_normal_and_rocket_weapons() {
    let Some((_, mut map)) = load_enter_headless() else { return };
    let opts = GameOptionsSettings::default();
    let loc = LocalizationTable::default();
    let cmd = PlayerCommand::default();

    for (weapon, expected_vel, max_travel) in [(0usize, -2.5f32, 16.0f32), (5usize, -0.625f32, 4.0f32)] {
        let (mut ms, pid) = make_test_match(map.spawn_pos);
        ms.players.get_mut(pid).unwrap().active_weapon = weapon;
        let mut pres = LocalPresentationState::default();
        let mut hud_feed = Vec::new();
        let mut audio = RecordingAudioSink::default();
        let events = [GameplayEvent::PlayerLanded {
            player_id: pid,
            pos: map.spawn_pos,
            fall_speed: 700.0,
            fall_damage: 0.0,
            tactical_kick: None,
            ground_jump_sound: None,
        }];
        let _ = consume_presentation_events(
            &mut map, &ms, &mut pres, Some(pid), &events, &opts, 3.5, 90.0, &loc, &mut hud_feed, 3.0, &mut audio, 0.0,
        );
        assert_eq!(pres.view_weapon_spring.vel_z, expected_vel, "weapon {weapon}");
        apply_presentation_timers(&mut map, &ms, &mut pres, Some(pid), &cmd, 0.05, &opts, true, &mut audio, 0.05);
        assert!(pres.view_weapon_spring.rendered_z < 0.0, "weapon {weapon} must dip downward");
        assert!(pres.view_weapon_spring.rendered_z >= -max_travel, "weapon {weapon} exceeded limit");
        // Verify smooth recovery across frames and across on_ground toggles.
        let mut prev = pres.view_weapon_spring.rendered_z;
        for f in 0..90 {
            ms.players.get_mut(pid).unwrap().on_ground = f % 2 == 0;
            apply_presentation_timers(&mut map, &ms, &mut pres, Some(pid), &cmd, 1.0 / 60.0, &opts, true, &mut audio, 0.05 + (f + 1) as f32 / 60.0);
            let cur = pres.view_weapon_spring.rendered_z;
            assert!((cur - prev).abs() < 1.5, "weapon {weapon} jumped {prev} -> {cur} on frame {f}");
            prev = cur;
        }
        assert!(pres.view_weapon_spring.rendered_z.abs() < 0.05, "weapon {weapon} did not settle");
    }
}

#[test]
fn grenade_detonation_variants_spawn_debris_and_smoke_trails() {
    use crate::engine::sim::ProjectileImpactKind;
    let Some((_, mut map)) = load_enter_headless() else { return };
    let (ms, _) = make_test_match(map.spawn_pos);
    let opts = GameOptionsSettings {
        smoke_trails: true,
        bullet_marks: true,
        ..Default::default()
    };
    let loc = LocalizationTable::default();
    let mut hud_feed = Vec::new();
    let mut audio = RecordingAudioSink::default();
    let mut pres = LocalPresentationState::default();
    let cmd = PlayerCommand::default();
    let origin = map.spawn_pos;

    for (i, kind) in [
        ProjectileImpactKind::Fuse,
        ProjectileImpactKind::BotBlood,
        ProjectileImpactKind::Expired,
    ]
    .into_iter()
    .enumerate()
    {
        let events = [GameplayEvent::ProjectileImpactVisual {
            weapon_idx: 3,
            pos: origin,
            normal: [0.0, 0.0, 1.0],
            kind,
        }];
        let _ = consume_presentation_events(
            &mut map, &ms, &mut pres, None, &events, &opts, 3.5, 90.0, &loc, &mut hud_feed, 3.0, &mut audio, 1.0,
        );
        assert_eq!(
            map.debris_fragment_count(),
            (i + 1) * 5,
            "grenade {kind:?} must spawn 5 debris fragments"
        );
    }

    apply_presentation_timers(&mut map, &ms, &mut pres, None, &cmd, 0.06, &opts, true, &mut audio, 1.06);
    assert!(map.debris_smoke_puff_count() > 0, "expected DebrisTrail puffs from grenade debris");
}
