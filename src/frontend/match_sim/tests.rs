//! Headless multi-player match simulation tests verifying generational IDs,
//! multi-human + bot interactions, zero-human matches, and RNG isolation.

use std::path::PathBuf;

use crate::engine::bot_logic::BotRosterEntry;
use crate::engine::ctf::Team;
use crate::engine::sim::{
    ActorId, CommandButtons, GameplayEvent, MatchWinner, PlayerCommand, PlayerId,
};
#[cfg(feature = "frontend")]
use crate::engine::sim::SimRng;
use crate::frontend::map_view::{load_headless_map, MapWorld, PickupKind, PLAYER_EYE_HEIGHT};

use super::state::{MatchState, PlayerState};
use super::step::{step_match, MatchStepConfig};
use super::test_data_dir;

fn load_enter_headless() -> Option<(PathBuf, MapWorld)> {
    let data = test_data_dir()?;
    let world = load_headless_map("Enter", &data.join("Maps"), Some(&data)).ok()?;
    Some((data, world))
}

fn make_dm_match(score_limit: Option<i32>, time_limit_secs: Option<f32>) -> MatchState {
    MatchState::new(
        "Enter".into(),
        "Deathmatch".into(),
        score_limit,
        time_limit_secs,
        None,
        None,
        None,
        1,
        Default::default(),
    )
}

fn spawn_player(ms: &mut MatchState, name: &str, feet: [f32; 3], team: Option<Team>) -> PlayerId {
    let mut player = PlayerState::new_spawned(feet, b"baster".to_vec(), team, None);
    player.name = name.to_string();
    player.on_ground = true;
    ms.players.insert(player)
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

fn aim_angles(from_feet: [f32; 3], to_feet: [f32; 3], target_height: f32) -> (f32, f32) {
    let dx = to_feet[0] - from_feet[0];
    let dy = to_feet[1] - from_feet[1];
    let dz = (to_feet[2] + target_height) - (from_feet[2] + PLAYER_EYE_HEIGHT);
    ((-dx).atan2(dy).to_degrees(), (-dz).atan2(dx.hypot(dy).max(1e-4)).to_degrees())
}

#[test]
fn stale_player_id_projectile_and_delayed_event_do_not_affect_slot_reuse() {
    let Some((data, mut map)) = load_enter_headless() else { return };
    let roster = [BotRosterEntry::parse(b"LR300 t=2 s=0 n=Target").unwrap()];
    let _ = map.spawn_bots_headless(&data, &roster, false);
    assert!(!map.bots.is_empty());

    let shooter_pos = [-160.0, 64.0, 4.0125];
    let target_pos = [-160.0, -48.0, 4.0125];
    map.bots[0].feet = target_pos;
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].on_ground = true;
    map.bots[0].fire_cooldown = 999.0;

    let mut ms = make_dm_match(Some(20), None);
    ms.weapon_rules.og_inaccuracy = false;
    let base_missile_dmg = ms.weapon_rules.damages[5];
    // Bot survives a normal rocket (base_missile_dmg), but dies if 4x boomer amplification leaks.
    map.bots[0].health = base_missile_dmg + 40;

    let pid_a = spawn_player(&mut ms, "Alice", shooter_pos, None);
    {
        let a = ms.players.get_mut(pid_a).unwrap();
        a.active_weapon = 5; // Rocket Launcher
        a.owned_weapons[5] = true;
        a.ammo[5] = 10;
    }

    let dt = 1.0 / 60.0;
    let (yaw, pitch) = aim_angles(shooter_pos, target_pos, 32.0);
    let mut fired_proj = false;
    for tick in 0..10 {
        let cmd = PlayerCommand {
            aim_yaw_deg: yaw,
            aim_pitch_deg: pitch,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let _ = step_match(&mut map, &mut ms, &[(pid_a, cmd)], dt, default_cfg((tick + 1) as f32 * dt));
        if !ms.projectiles.is_empty() {
            fired_proj = true;
            break;
        }
    }
    assert!(fired_proj, "expected Player A to launch a rocket");
    assert_eq!(ms.projectiles[0].owner_actor, Some(ActorId::Player(pid_a)));

    // Remove Player A and immediately spawn Player B reusing slot 0 with a new generation + boomer.
    assert!(ms.players.remove(pid_a).is_some());
    assert!(ms.players.get(pid_a).is_none(), "stale PlayerId must resolve to None");

    let pid_b = spawn_player(&mut ms, "Bob", [-160.0, 120.0, 4.0125], None);
    assert_eq!(pid_b.slot(), pid_a.slot(), "expected slot index reuse");
    assert_ne!(pid_b.generation(), pid_a.generation(), "expected bumped generation");
    assert!(ms.players.get(pid_a).is_none(), "stale PlayerId must never alias Player B");
    ms.players.get_mut(pid_b).unwrap().boomer_timer = 20.0;

    // Advance until Player A's rocket hits the bot.
    let mut saw_explosion = false;
    let mut bob_scored = false;
    for tick in 0..90 {
        let b_cmd = PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() };
        let events = step_match(
            &mut map,
            &mut ms,
            &[(pid_b, b_cmd)],
            dt,
            default_cfg(0.5 + (tick + 1) as f32 * dt),
        );
        if events.iter().any(|e| matches!(e, GameplayEvent::Explosion { weapon_idx: 5, .. })) {
            saw_explosion = true;
        }
        if events.iter().any(|e| matches!(e, GameplayEvent::ScoreChanged { actor: ActorId::Player(id), .. } if *id == pid_b)) {
            bob_scored = true;
        }
        if saw_explosion {
            break;
        }
    }
    assert!(saw_explosion, "expected stale-owner rocket to detonate");
    assert!(!bob_scored, "Player B must not receive credit for Player A's rocket");
    assert_eq!(ms.players.get(pid_b).unwrap().frags, 0);
    assert!(
        map.bots[0].health > 0,
        "Player B's boomer_timer must not amplify Player A's rocket (bot hp={})",
        map.bots[0].health
    );

    // Also verify a stale-owner rocket detonating next to Player B is NOT treated as self-damage.
    let b_pos = ms.players.get(pid_b).unwrap().feet_pos;
    let b_health_before = ms.players.get(pid_b).unwrap().health;
    ms.projectiles.push(crate::frontend::map_view::Projectile {
        id: ms.entity_ids.allocate(),
        owner_actor: Some(ActorId::Player(pid_a)),
        ..crate::frontend::map_view::Projectile::fire_player(
            5,
            [b_pos[0], b_pos[1], b_pos[2] + 8.0],
            ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            0.0,
            1000.0,
            2.0,
        )
    });
    let mut b_death_mod = None;
    for tick in 0..10 {
        let ev = step_match(
            &mut map,
            &mut ms,
            &[(pid_b, PlayerCommand::default())],
            dt,
            default_cfg(2.0 + (tick + 1) as f32 * dt),
        );
        for e in ev {
            if let GameplayEvent::PlayerDied { player_id, mod_key, .. } = e && player_id == pid_b {
                b_death_mod = Some(mod_key);
            }
        }
    }
    let b_after = ms.players.get(pid_b).unwrap();
    if b_after.death_cam.is_some() {
        assert_ne!(b_death_mod, Some("MOD19"), "stale-owner explosion must not count as Player B suicide");
        assert_eq!(b_after.frags, 0, "stale-owner kill must not decrement Player B frags");
    } else {
        assert!(b_after.health < b_health_before, "expected Player B to take splash damage from stale-owner rocket");
    }
}

#[test]
fn two_humans_and_a_bot_combat_telefrag_contested_pickup_and_frag_limit() {
    let Some((data, mut map)) = load_enter_headless() else { return };
    let pickup_idx = map
        .pickups
        .iter()
        .position(|p| p.respawn_timer <= 0.0 && matches!(p.kind, PickupKind::Health { .. } | PickupKind::Armor { .. } | PickupKind::Weapon { .. }))
        .expect("Enter should have at least one active pickup");
    let pickup_pos = map.pickups[pickup_idx].origin;

    // 1. Contested pickup awarded exactly once.
    let mut ms = make_dm_match(Some(2), None);
    ms.weapon_rules.og_inaccuracy = false;
    let pid_a = spawn_player(&mut ms, "Alice", pickup_pos, None);
    let pid_b = spawn_player(&mut ms, "Bob", pickup_pos, None);
    for pid in [pid_a, pid_b] {
        let p = ms.players.get_mut(pid).unwrap();
        p.health = 50;
        p.armor = 0;
        p.owned_weapons = [true, false, false, false, false, false, false, false, false];
        p.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
    }
    let dt = 1.0 / 60.0;
    let pickup_events = step_match(
        &mut map,
        &mut ms,
        &[(pid_a, PlayerCommand::default()), (pid_b, PlayerCommand::default())],
        dt,
        default_cfg(dt),
    );
    let collected = pickup_events
        .iter()
        .filter(|e| matches!(e, GameplayEvent::PickupCollected { .. }))
        .count();
    assert_eq!(collected, 1, "contested pickup must be awarded exactly once, got {collected}");

    // 2. Human A shoots Human B with Rifle -> B dies, A gets +1 frag.
    let pos_a = [-160.0, 64.0, 4.0125];
    let pos_b = [-160.0, -16.0, 4.0125];
    {
        let a = ms.players.get_mut(pid_a).unwrap();
        a.feet_pos = pos_a;
        a.velocity = [0.0; 3];
        a.on_ground = true;
        a.health = 100;
        a.active_weapon = 4;
        a.owned_weapons[4] = true;
        a.ammo[4] = 50;
        a.fire_cooldown = 0.0;
        a.weapon_fire_animation = None;
        a.weapon_switch = None;

        let b = ms.players.get_mut(pid_b).unwrap();
        b.feet_pos = pos_b;
        b.velocity = [0.0; 3];
        b.on_ground = true;
        b.health = 10;
        b.armor = 0;
    }
    let mut combat_events = Vec::new();
    for tick in 0..30 {
        let (yaw, pitch) = aim_angles(ms.players.get(pid_a).unwrap().feet_pos, ms.players.get(pid_b).unwrap().feet_pos, 32.0);
        let cmd_a = PlayerCommand {
            aim_yaw_deg: yaw,
            aim_pitch_deg: pitch,
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        combat_events.extend(step_match(
            &mut map,
            &mut ms,
            &[(pid_a, cmd_a), (pid_b, PlayerCommand::default())],
            dt,
            default_cfg((tick + 2) as f32 * dt),
        ));
        if ms.players.get(pid_b).unwrap().death_cam.is_some() {
            break;
        }
    }
    assert_eq!(ms.players.get(pid_a).unwrap().frags, 1, "expected A to gain 1 frag from killing B");
    assert!(ms.players.get(pid_b).unwrap().death_cam.is_some(), "expected B to die from rifle shot");
    assert!(combat_events.iter().any(|e| matches!(
        e,
        GameplayEvent::ScoreChanged { actor: ActorId::Player(id), delta: 1, new_frags: 1, .. } if *id == pid_a
    )));

    // 3. Respawn telefrag: constrain to a single spawn point where B is standing so A must
    //    telefrag B on respawn -> B dies gibbed and A reaches frag limit 2 (MatchEnded).
    let a_spawn = map.bot_spawns.first().copied().unwrap_or((map.spawn_pos, map.spawn_yaw));
    map.bot_spawns = vec![a_spawn];
    let a_spawn = a_spawn.0;
    {
        let a = ms.players.get_mut(pid_a).unwrap();
        a.health = 0;
        a.death_cam = Some(super::state::DeathCamera { elapsed: 2.1, yaw: 0.0 });
        a.velocity = [0.0; 3];
        a.death_gibbed = false;

        let b = ms.players.get_mut(pid_b).unwrap();
        b.death_cam = None;
        b.health = 100;
        b.armor = 0;
        b.feet_pos = a_spawn;
        b.velocity = [0.0; 3];
        b.on_ground = true;
    }
    let tele_events = step_match(
        &mut map,
        &mut ms,
        &[
            (
                pid_a,
                PlayerCommand {
                    held_buttons: CommandButtons::ATTACK,
                    pressed_buttons: CommandButtons::ATTACK,
                    ..Default::default()
                },
            ),
            (pid_b, PlayerCommand::default()),
        ],
        dt,
        default_cfg(2.0),
    );
    assert!(
        tele_events.iter().any(|e| matches!(e, GameplayEvent::PlayerDied { player_id, gibbed: true, .. } if *player_id == pid_b)),
        "expected B to die gibbed from respawn telefrag: {tele_events:?}"
    );
    assert_eq!(ms.players.get(pid_a).unwrap().frags, 2, "expected A to reach frag limit via telefrag");
    assert!(
        tele_events.iter().any(|e| matches!(e, GameplayEvent::MatchEnded { winner: MatchWinner::Player(id), .. } if *id == pid_a)),
        "expected MatchEnded with winner Player(a): {tele_events:?}"
    );

    // 4. Bot targets and damages living humans in a 2-human + 1-bot match.
    let (_, mut bot_map) = load_enter_headless().unwrap();
    let roster = [BotRosterEntry::parse(b"LR300 t=2 s=3 n=Hunter").unwrap()];
    let _ = bot_map.spawn_bots_headless(&data, &roster, false);
    let mut bot_ms = make_dm_match(Some(50), None);
    let h1 = spawn_player(&mut bot_ms, "H1", [-160.0, -16.0, 4.0125], None);
    let h2 = spawn_player(&mut bot_ms, "H2", [-160.0, -48.0, 4.0125], None);
    bot_map.bots[0].feet = [-160.0, 64.0, 4.0125];
    bot_map.bots[0].velocity = [0.0; 3];
    bot_map.bots[0].health = 100;
    bot_map.bots[0].on_ground = true;
    bot_map.bots[0].fire_cooldown = 0.0;

    let mut any_human_damaged = false;
    for tick in 0..180 {
        let ev = step_match(
            &mut bot_map,
            &mut bot_ms,
            &[(h1, PlayerCommand::default()), (h2, PlayerCommand::default())],
            dt,
            default_cfg((tick + 1) as f32 * dt),
        );
        if ev.iter().any(|e| matches!(e, GameplayEvent::PlayerDamaged { player_id, .. } if *player_id == h1 || *player_id == h2)) {
            any_human_damaged = true;
            break;
        }
    }
    let h1_hp = bot_ms.players.get(h1).unwrap().health;
    let h2_hp = bot_ms.players.get(h2).unwrap().health;
    assert!(
        any_human_damaged || h1_hp < 100 || h2_hp < 100,
        "expected bot to damage at least one human in 2-human + 1-bot match (h1={h1_hp}, h2={h2_hp})"
    );
}

#[test]
fn zero_human_match_runs_bots_and_finishes_cleanly() {
    let Some((data, mut map)) = load_enter_headless() else { return };
    let roster = [
        BotRosterEntry::parse(b"LR300 t=2 s=2 n=BotA").unwrap(),
        BotRosterEntry::parse(b"LR300 t=2 s=2 n=BotB").unwrap(),
    ];
    let _ = map.spawn_bots_headless(&data, &roster, false);
    assert!(map.bots.len() >= 2);

    let mut ms = make_dm_match(Some(5), Some(0.5));
    let dt = 1.0 / 60.0;
    let mut ended_event = None;
    for tick in 0..60 {
        let ev = step_match(&mut map, &mut ms, &[], dt, default_cfg((tick + 1) as f32 * dt));
        for e in ev {
            if let GameplayEvent::MatchEnded { winner, reason_key } = e {
                ended_event = Some((winner, reason_key));
            }
        }
        if ended_event.is_some() {
            break;
        }
    }
    assert!(ms.match_elapsed >= 0.5, "expected match clock to advance in 0-human match");
    let (winner, _) = ended_event.expect("expected 0-human match to reach time limit and emit MatchEnded");
    assert!(
        matches!(winner, MatchWinner::Bot(_) | MatchWinner::Draw),
        "expected Bot or Draw winner in 0-human match, got {winner:?}"
    );
}

#[cfg(feature = "frontend")]
#[test]
fn gameplay_rng_isolated_from_cosmetic_rng_and_presentation() {
    let Some((_, mut map_a)) = load_enter_headless() else { return };
    let data = test_data_dir().unwrap();
    let Ok(mut map_b) = crate::frontend::map_view::load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None) else { return };

    let start = [-160.0, 64.0, 4.0125];
    let mut ms_a = make_dm_match(Some(20), None);
    let mut ms_b = make_dm_match(Some(20), None);
    ms_a.gameplay_rng = SimRng::new(0xCAFE_BABE);
    ms_b.gameplay_rng = SimRng::new(0xCAFE_BABE);
    ms_a.weapon_rules.og_inaccuracy = true;
    ms_b.weapon_rules.og_inaccuracy = true;

    let pid_a = spawn_player(&mut ms_a, "P", start, None);
    let pid_b = spawn_player(&mut ms_b, "P", start, None);
    for (ms, pid) in [(&mut ms_a, pid_a), (&mut ms_b, pid_b)] {
        let p = ms.players.get_mut(pid).unwrap();
        p.active_weapon = 2; // Shotgun (uses gameplay_rng for pellet spread)
        p.owned_weapons[2] = true;
        p.ammo[2] = 50;
    }

    let dt = 1.0 / 60.0;
    let mut events_a = Vec::new();
    for tick in 0..90 {
        let cmd = PlayerCommand {
            aim_yaw_deg: 180.0,
            forward_move: if tick >= 10 && tick < 30 { 1.0 } else { 0.0 },
            held_buttons: if tick % 25 == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick % 25 == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        events_a.extend(step_match(&mut map_a, &mut ms_a, &[(pid_a, cmd)], dt, default_cfg((tick + 1) as f32 * dt)));
        // Perturb cosmetic RNG aggressively on map_b and drop all events.
        map_b.advance_effect_rng(999);
        let _ = step_match(&mut map_b, &mut ms_b, &[(pid_b, cmd)], dt, default_cfg((tick + 1) as f32 * dt));
        map_b.flush_world_visual_events();
    }
    assert!(!events_a.is_empty());

    let pa = ms_a.players.get(pid_a).unwrap();
    let pb = ms_b.players.get(pid_b).unwrap();
    assert_eq!(pa.feet_pos, pb.feet_pos);
    assert_eq!(pa.velocity, pb.velocity);
    assert_eq!(pa.health, pb.health);
    assert_eq!(pa.ammo, pb.ammo);
    assert_eq!(pa.frags, pb.frags);
    assert_eq!(ms_a.gameplay_rng.seed(), ms_b.gameplay_rng.seed());

    // Verify deterministic respawn selection is also isolated from cosmetic RNG.
    let (resp_a, yaw_a) = map_a.select_player_respawn_with_rng(false, None, &[], &mut ms_a.gameplay_rng);
    map_b.advance_effect_rng(4242);
    let (resp_b, yaw_b) = map_b.select_player_respawn_with_rng(false, None, &[], &mut ms_b.gameplay_rng);
    assert_eq!(resp_a, resp_b);
    assert_eq!(yaw_a, yaw_b);
    assert_eq!(ms_a.gameplay_rng.seed(), ms_b.gameplay_rng.seed());
}

#[test]
fn headless_map_load_retains_gameplay_data_without_gpu_uploads() {
    let Some((_, world)) = load_enter_headless() else { return };
    assert!(!world.name.is_empty());
    assert!(world.gravity > 0.0);
    assert!(!world.bot_spawns.is_empty(), "expected DM spawns");
    assert!(!world.pickups.is_empty(), "expected pickups");
    assert!(
        world.pickups.iter().all(|p| p.mins != p.maxs),
        "expected SMD pickup bounds computed without GPU uploads"
    );
    assert!(!world.surface_flags().is_empty(), "expected surface flags");
    assert!(!world.surface_materials().is_empty(), "expected surface materials");
    assert!(!world.bot_patrol_graph().is_empty(), "expected bot patrol graph");
    assert!(world.mover_count() > 0, "expected map movers");
    assert!(world.view_weapon_frame_times().iter().all(|&ft| ft.is_finite() && ft > 0.0));
}

#[test]
fn headless_world_steps_movers_pickups_projectiles_and_bots_without_renderer() {
    let Some((data, mut world)) = load_enter_headless() else { return };
    let roster = [BotRosterEntry::parse(b"LR300 t=2 s=1 n=HeadlessBot").unwrap()];
    let _ = world.spawn_bots_headless(&data, &roster, false);
    assert!(!world.bots.is_empty());

    let mut ms = make_dm_match(Some(10), None);
    let pid = spawn_player(&mut ms, "Runner", [-160.0, 64.0, 4.0125], None);
    {
        let p = ms.players.get_mut(pid).unwrap();
        p.active_weapon = 5;
        p.owned_weapons[5] = true;
        p.ammo[5] = 5;
    }

    let dt = 1.0 / 60.0;
    let mut saw_proj = false;
    let mut saw_explosion = false;
    let bot_start = world.bots[0].feet;
    for tick in 0..90 {
        let cmd = PlayerCommand {
            aim_yaw_deg: 180.0,
            forward_move: if tick < 20 { 1.0 } else { 0.0 },
            held_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            pressed_buttons: if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() },
            ..Default::default()
        };
        let events = step_match(&mut world, &mut ms, &[(pid, cmd)], dt, default_cfg((tick + 1) as f32 * dt));
        if !ms.projectiles.is_empty() {
            saw_proj = true;
        }
        if events.iter().any(|e| matches!(e, GameplayEvent::Explosion { weapon_idx: 5, .. })) {
            saw_explosion = true;
        }
    }
    assert!(saw_proj, "expected rocket launched on headless MapWorld");
    assert!(saw_explosion, "expected rocket detonation on headless MapWorld");
    assert!(ms.match_elapsed > 1.0);
    assert!(
        world.bots[0].feet != bot_start || world.bots[0].health != 100 || world.bots[0].fire_cooldown != 0.5,
        "expected bot AI to update on headless MapWorld"
    );
}

#[test]
fn fixed_tick_commands_match_across_render_rates_and_headless() {
    let Some((data, _)) = load_enter_headless() else { return };
    let dt = crate::engine::sim::DEFAULT_TICK_DT;
    let total_ticks = 120u64;

    let cmd_for_tick = |tick: u64| -> PlayerCommand {
        if tick < 15 {
            PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() }
        } else if tick < 45 {
            PlayerCommand { aim_yaw_deg: 180.0, forward_move: 1.0, ..Default::default() }
        } else if tick == 45 {
            PlayerCommand {
                aim_yaw_deg: 180.0,
                forward_move: 1.0,
                held_buttons: CommandButtons::JUMP.union(CommandButtons::ATTACK),
                pressed_buttons: CommandButtons::JUMP.union(CommandButtons::ATTACK),
                ..Default::default()
            }
        } else if tick < 70 {
            PlayerCommand { aim_yaw_deg: 180.0, side_move: 1.0, ..Default::default() }
        } else {
            PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() }
        }
    };

    let setup = || {
        let mut world = load_headless_map("Enter", &data.join("Maps"), Some(&data)).unwrap();
        let roster = [BotRosterEntry::parse(b"LR300 t=2 s=0 n=Target").unwrap()];
        let _ = world.spawn_bots_headless(&data, &roster, false);
        world.bots[0].feet = [-160.0, -16.0, 4.0125];
        world.bots[0].velocity = [0.0; 3];
        world.bots[0].health = 10;
        world.bots[0].on_ground = true;
        world.bots[0].fire_cooldown = 999.0;

        let mut ms = make_dm_match(Some(20), None);
        ms.weapon_rules.og_inaccuracy = false;
        let pid = spawn_player(&mut ms, "P", [-160.0, 64.0, 4.0125], None);
        {
            let p = ms.players.get_mut(pid).unwrap();
            p.active_weapon = 4;
            p.owned_weapons[4] = true;
            p.ammo[4] = 50;
        }
        (world, ms, pid)
    };

    // Baseline: direct headless ticks.
    let (mut base_w, mut base_ms, base_pid) = setup();
    for tick in 1..=total_ticks {
        let cmd = cmd_for_tick(tick);
        let (_, sim_time_sec) = base_ms.clock.begin_tick();
        let _ = step_match(&mut base_w, &mut base_ms, &[(base_pid, cmd)], dt, default_cfg(sim_time_sec));
    }
    let bp = base_ms.players.get(base_pid).unwrap();

    // Render-rate schedules: 30 FPS, 60 FPS, 144 FPS, and jittery variable frame deltas.
    let schedules: [(&str, Vec<f32>); 4] = [
        ("30fps", vec![1.0 / 30.0]),
        ("60fps", vec![1.0 / 60.0]),
        ("144fps", vec![1.0 / 144.0]),
        ("jitter", vec![0.004, 0.029, 0.007, 0.050, 0.011, 0.018, 0.003, 0.035]),
    ];
    for (label, pattern) in schedules {
        let (mut w, mut ms, pid) = setup();
        let mut i = 0usize;
        let mut guard = 0usize;
        while ms.clock.tick_index() < total_ticks && guard < 10_000 {
            let remaining_ticks = total_ticks - ms.clock.tick_index();
            let frame_dt = pattern[i % pattern.len()].min(remaining_ticks as f32 * dt);
            i += 1;
            guard += 1;
            let _ = super::step_match_frame(
                &mut w,
                &mut ms,
                frame_dt,
                |tick, _| vec![(pid, cmd_for_tick(tick))],
                default_cfg(0.0),
            );
        }
        assert_eq!(ms.clock.tick_index(), total_ticks, "{label}: did not reach tick {total_ticks}");
        let p = ms.players.get(pid).unwrap();
        assert_eq!(ms.match_elapsed, base_ms.match_elapsed, "{label}: match_elapsed mismatch");
        assert_eq!(p.feet_pos, bp.feet_pos, "{label}: feet_pos mismatch");
        assert_eq!(p.velocity, bp.velocity, "{label}: velocity mismatch");
        assert_eq!(p.health, bp.health, "{label}: health mismatch");
        assert_eq!(p.ammo, bp.ammo, "{label}: ammo mismatch");
        assert_eq!(p.frags, bp.frags, "{label}: frags mismatch");
        assert_eq!(w.bots[0].health, base_w.bots[0].health, "{label}: bot health mismatch");
        assert_eq!(ms.gameplay_rng.seed(), base_ms.gameplay_rng.seed(), "{label}: rng mismatch");
    }
}

#[test]
fn candidate_tick_rates_stay_within_movement_tolerance() {
    let Some((_, _)) = load_enter_headless() else { return };
    let start = [-160.0, 64.0, 4.0125];
    let mut finals = Vec::new();
    for hz in [20u32, 60, 120] {
        let Some((_, mut world)) = load_enter_headless() else { return };
        let mut ms = make_dm_match(Some(20), None);
        ms.clock = crate::engine::sim::MatchClock::new(hz);
        let pid = spawn_player(&mut ms, "P", start, None);
        let dt = 1.0 / hz as f32;
        let total_ticks = (hz as f32 * 2.0) as u64;
        let jump_tick = hz as u64 / 2;
        for tick in 0..total_ticks {
            let t = tick as f32 * dt;
            let cmd = PlayerCommand {
                aim_yaw_deg: 180.0,
                forward_move: if (0.25..1.0).contains(&t) { 1.0 } else { 0.0 },
                held_buttons: if tick == jump_tick { CommandButtons::JUMP } else { CommandButtons::empty() },
                pressed_buttons: if tick == jump_tick { CommandButtons::JUMP } else { CommandButtons::empty() },
                ..Default::default()
            };
            let _ = step_match(&mut world, &mut ms, &[(pid, cmd)], dt, default_cfg((tick + 1) as f32 * dt));
        }
        let p = ms.players.get(pid).unwrap();
        assert!(p.on_ground, "{hz}Hz: expected player to land after jump");
        assert!(
            (p.feet_pos[2] - start[2]).abs() < 2.0,
            "{hz}Hz: expected return to floor Z: {:?} -> {:?}",
            start,
            p.feet_pos
        );
        assert!(
            p.feet_pos[1] < start[1] - 100.0,
            "{hz}Hz: expected substantial -Y travel: {:?} -> {:?}",
            start,
            p.feet_pos
        );
        finals.push((hz, p.feet_pos));
    }
    let y60 = finals[1].1[1];
    for (hz, pos) in finals {
        assert!(
            (pos[1] - y60).abs() < 40.0,
            "{hz}Hz Y={:.2} drifted too far from 60Hz Y={y60:.2}",
            pos[1]
        );
    }
}

#[test]
fn console_and_death_camera_do_not_pause_world_or_other_players_while_offline_pause_does() {
    let Some((data, mut world)) = load_enter_headless() else { return };
    let roster = [BotRosterEntry::parse(b"LR300 t=2 s=2 n=ActiveBot").unwrap()];
    let _ = world.spawn_bots_headless(&data, &roster, false);

    let mut ms = make_dm_match(Some(20), None);
    let pid_a = spawn_player(&mut ms, "Host", [-160.0, 64.0, 4.0125], None);
    let pid_b = spawn_player(&mut ms, "Guest", [-160.0, -16.0, 4.0125], None);
    // Put Player A in death camera (and also send neutral console-open commands).
    {
        let a = ms.players.get_mut(pid_a).unwrap();
        a.health = 0;
        a.death_cam = Some(super::state::DeathCamera { elapsed: 0.0, yaw: 180.0 });
    }
    let b_start = ms.players.get(pid_b).unwrap().feet_pos;
    let bot_start = world.bots[0].feet;
    let dt = crate::engine::sim::DEFAULT_TICK_DT;

    for tick in 0..30 {
        let cmd_a = PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() }; // neutral (console open)
        let cmd_b = PlayerCommand { aim_yaw_deg: 180.0, forward_move: 1.0, ..Default::default() };
        let _ = step_match(
            &mut world,
            &mut ms,
            &[(pid_a, cmd_a), (pid_b, cmd_b)],
            dt,
            default_cfg((tick + 1) as f32 * dt),
        );
    }
    assert!(ms.match_elapsed > 0.4, "match clock must advance during death cam / console");
    assert!(
        ms.players.get(pid_b).unwrap().feet_pos != b_start,
        "Player B must keep moving while Player A is in death cam / console"
    );
    assert!(
        world.bots[0].feet != bot_start || world.bots[0].fire_cooldown != 0.5,
        "bots must keep stepping while Player A is in death cam / console"
    );

    // Explicit offline pause freezes clock, players, and bots completely.
    ms.offline_paused = true;
    let elapsed_before = ms.match_elapsed;
    let b_before = ms.players.get(pid_b).unwrap().feet_pos;
    let bot_before = world.bots[0].feet;
    let (ticks_ran, ev) = super::step_match_frame(
        &mut world,
        &mut ms,
        0.05,
        |_, _| vec![(pid_b, PlayerCommand { forward_move: 1.0, aim_yaw_deg: 180.0, ..Default::default() })],
        default_cfg(0.0),
    );
    assert_eq!(ticks_ran, 0);
    assert!(ev.is_empty());
    assert_eq!(ms.match_elapsed, elapsed_before);
    assert_eq!(ms.players.get(pid_b).unwrap().feet_pos, b_before);
    assert_eq!(world.bots[0].feet, bot_before);
}

#[test]
fn match_runner_two_independent_streams_full_lifecycle_and_clean_restart() {
    let Some(data) = test_data_dir() else { return };
    let config = super::MatchConfig {
        map_name: "Enter".to_string(),
        task_type: "Deathmatch".to_string(),
        score_limit: Some(2),
        gameplay_seed: 0x5EED_0053,
        ..Default::default()
    };
    let Ok(mut runner) = super::MatchRunner::load(config, &data.join("Maps"), Some(&data)) else {
        return;
    };

    let alpha_id = runner.join_player("Alpha".to_string(), None, b"baster".to_vec());
    let beta_id = runner.join_player("Beta".to_string(), None, b"baster".to_vec());
    assert_ne!(alpha_id, beta_id);
    let post_join_seed = runner.match_state.gameplay_rng.seed();
    let post_join_alpha_pos = runner.match_state.players.get(alpha_id).unwrap().feet_pos;
    let post_join_beta_pos = runner.match_state.players.get(beta_id).unwrap().feet_pos;

    // 1. Movement from two independent command streams.
    let alpha_start = [-160.0, 64.0, 4.0125];
    let beta_start = [-160.0, -32.0, 4.0125];
    {
        let a = runner.match_state.players.get_mut(alpha_id).unwrap();
        a.feet_pos = alpha_start;
        a.velocity = [0.0; 3];
        a.on_ground = true;
        a.aim_yaw_deg = 180.0;
        let b = runner.match_state.players.get_mut(beta_id).unwrap();
        b.feet_pos = beta_start;
        b.velocity = [0.0; 3];
        b.on_ground = true;
        b.aim_yaw_deg = 0.0;
    }
    for _ in 0..15 {
        let _ = runner.step_tick(&[
            (alpha_id, PlayerCommand { forward_move: 1.0, aim_yaw_deg: 180.0, ..Default::default() }),
            (beta_id, PlayerCommand { side_move: 1.0, aim_yaw_deg: 0.0, ..Default::default() }),
        ]);
    }
    let alpha_after_move = runner.match_state.players.get(alpha_id).unwrap().feet_pos;
    let beta_after_move = runner.match_state.players.get(beta_id).unwrap().feet_pos;
    assert!(
        alpha_after_move[1] < alpha_start[1] - 5.0,
        "Alpha should advance along -Y: {alpha_start:?} -> {alpha_after_move:?}"
    );
    assert!(
        beta_after_move[0] > beta_start[0] + 5.0,
        "Beta should strafe along +X: {beta_start:?} -> {beta_after_move:?}"
    );

    // 2. Contested pickup awarded exactly once.
    let pickup_idx = runner
        .world
        .pickups
        .iter()
        .position(|p| matches!(p.kind, PickupKind::Health { .. }))
        .expect("Enter must have a health pickup");
    let pickup_pos = runner.world.pickups[pickup_idx].origin;
    runner.world.pickups[pickup_idx].respawn_timer = 0.0;
    for pid in [alpha_id, beta_id] {
        let p = runner.match_state.players.get_mut(pid).unwrap();
        p.feet_pos = pickup_pos;
        p.velocity = [0.0; 3];
        p.health = 50;
        p.on_ground = true;
    }
    let pickup_events = runner.step_tick(&[
        (alpha_id, PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() }),
        (beta_id, PlayerCommand { aim_yaw_deg: 0.0, ..Default::default() }),
    ]);
    let collected_count = pickup_events
        .iter()
        .filter(|e| matches!(e, GameplayEvent::PickupCollected { .. }))
        .count();
    assert_eq!(collected_count, 1, "contested pickup must be awarded exactly once");
    assert!(runner.world.pickups[pickup_idx].respawn_timer > 0.0);
    let hp_a = runner.match_state.players.get(alpha_id).unwrap().health;
    let hp_b = runner.match_state.players.get(beta_id).unwrap().health;
    assert_eq!(
        (hp_a > 50, hp_b > 50),
        (true, false),
        "exactly one player should receive the contested health pickup (got A={hp_a}, B={hp_b})"
    );

    // Helper: position Alpha facing Beta in the open corridor and fire Rifle until a kill event fires.
    let fire_rifle_kill = |runner: &mut super::MatchRunner| -> Vec<GameplayEvent> {
        {
            let a = runner.match_state.players.get_mut(alpha_id).unwrap();
            a.feet_pos = [-160.0, 64.0, 4.0125];
            a.velocity = [0.0; 3];
            a.on_ground = true;
            a.active_weapon = 4; // Rifle (100 damage hitscan)
            a.owned_weapons[4] = true;
            a.ammo[4] = 10;
            a.fire_cooldown = 0.0;
            a.weapon_fire_animation = None;
            a.weapon_switch = None;
            let b = runner.match_state.players.get_mut(beta_id).unwrap();
            b.feet_pos = [-160.0, -32.0, 4.0125];
            b.velocity = [0.0; 3];
            b.on_ground = true;
            b.health = 100;
            b.armor = 0;
        }
        let mut all = Vec::new();
        for tick in 0..40 {
            let press = if tick == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() };
            all.extend(runner.step_tick(&[
                (alpha_id, PlayerCommand {
                    aim_yaw_deg: 180.0,
                    aim_pitch_deg: 0.0,
                    held_buttons: press,
                    pressed_buttons: press,
                    ..Default::default()
                }),
                (beta_id, PlayerCommand { aim_yaw_deg: 0.0, ..Default::default() }),
            ]));
            if runner.match_state.players.get(beta_id).unwrap().death_cam.is_some() {
                break;
            }
        }
        all
    };

    // 3. First kill credited to Alpha.
    let kill1_events = fire_rifle_kill(&mut runner);
    assert!(
        kill1_events.iter().any(|e| matches!(e, GameplayEvent::PlayerDied { player_id, .. } if *player_id == beta_id)),
        "expected PlayerDied for Beta"
    );
    assert!(
        kill1_events.iter().any(|e| matches!(e, GameplayEvent::ScoreChanged { actor, delta: 1, new_frags: 1, .. } if *actor == ActorId::Player(alpha_id))),
        "expected ScoreChanged crediting Alpha"
    );
    assert_eq!(runner.match_state.players.get(alpha_id).unwrap().frags, 1);
    assert_eq!(runner.match_state.players.get(beta_id).unwrap().deaths, 1);
    assert!(runner.match_state.match_outcome.is_none(), "frag_limit=2 should not end match on frag 1");

    // 4. Victim respawn after death-cam delay.
    let mut respawned = false;
    for _ in 0..160 {
        let ev = runner.step_tick(&[
            (alpha_id, PlayerCommand { aim_yaw_deg: 180.0, ..Default::default() }),
            (beta_id, PlayerCommand {
                aim_yaw_deg: 0.0,
                held_buttons: CommandButtons::ATTACK,
                pressed_buttons: CommandButtons::ATTACK,
                ..Default::default()
            }),
        ]);
        if ev.iter().any(|e| matches!(e, GameplayEvent::PlayerRespawned { player_id, .. } if *player_id == beta_id)) {
            respawned = true;
            break;
        }
    }
    assert!(respawned, "expected Beta to respawn after death-cam elapsed");
    assert_eq!(runner.match_state.players.get(beta_id).unwrap().health, 100);
    assert!(runner.match_state.players.get(beta_id).unwrap().death_cam.is_none());

    // 5. Second kill hits frag limit (2) and ends the match with Alpha as winner.
    let kill2_events = fire_rifle_kill(&mut runner);
    assert_eq!(runner.match_state.players.get(alpha_id).unwrap().frags, 2);
    assert!(
        kill2_events.iter().any(|e| matches!(e, GameplayEvent::MatchEnded { winner: MatchWinner::Player(id), .. } if *id == alpha_id)),
        "expected MatchEnded with Alpha as winner"
    );
    assert_eq!(
        runner.match_state.match_outcome.map(|(w, _)| w),
        Some(MatchWinner::Player(alpha_id))
    );

    // Seed active projectile and sonic cloud so restart must clear both queues.
    runner.match_state.projectiles.push(crate::frontend::map_view::Projectile::fire_player(
        5,
        [-160.0, 64.0, 52.0],
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        1.0,
        500.0,
        runner.match_state.match_elapsed,
    ));
    runner.match_state.sonic_clouds.push(crate::frontend::map_view::SonicCloud::new(
        [-160.0, 0.0, 32.0],
        None,
        &runner.match_state.weapon_rules,
    ));
    assert!(!runner.match_state.projectiles.is_empty());
    assert!(!runner.match_state.sonic_clouds.is_empty());

    // 6. Clean restart resets scores, deaths, outcome, timers, projectiles, sonic clouds, pickups, RNG, and loadouts.
    runner.restart();
    assert!(runner.match_state.match_outcome.is_none());
    assert_eq!(runner.match_state.match_elapsed, 0.0);
    assert_eq!(runner.match_state.clock.tick_index(), 0);
    assert!(runner.match_state.projectiles.is_empty());
    assert!(runner.match_state.sonic_clouds.is_empty());
    assert_eq!(runner.match_state.gameplay_rng.seed(), post_join_seed);
    assert_eq!(runner.match_state.players.get(alpha_id).unwrap().feet_pos, post_join_alpha_pos);
    assert_eq!(runner.match_state.players.get(beta_id).unwrap().feet_pos, post_join_beta_pos);
    assert!(runner.world.pickups.iter().all(|p| p.respawn_timer == 0.0));
    for pid in [alpha_id, beta_id] {
        let p = runner.match_state.players.get(pid).unwrap();
        assert_eq!(p.frags, 0);
        assert_eq!(p.deaths, 0);
        assert_eq!(p.health, 100);
        assert_eq!(p.armor, 0);
        assert_eq!(p.active_weapon, 0);
        assert!(p.death_cam.is_none());
        assert_eq!(p.ammo[4], 0);
    }

    // Confirm match continues stepping cleanly after restart.
    let pre_restart_alpha = runner.match_state.players.get(alpha_id).unwrap().feet_pos;
    for _ in 0..10 {
        let _ = runner.step_tick(&[
            (alpha_id, PlayerCommand { forward_move: 1.0, aim_yaw_deg: 180.0, ..Default::default() }),
            (beta_id, PlayerCommand { forward_move: 1.0, aim_yaw_deg: 0.0, ..Default::default() }),
        ]);
    }
    assert!(runner.match_state.match_elapsed > 0.1);
    assert_ne!(
        runner.match_state.players.get(alpha_id).unwrap().feet_pos,
        pre_restart_alpha
    );
}

#[test]
fn settled_grenade_stops_emitting_smoke_trail() {
    let Some((_, mut world)) = load_enter_headless() else { return };
    let mut ms = make_dm_match(Some(10), None);
    let dt = 1.0 / 20.0;
    let mut proj = crate::frontend::map_view::Projectile::fire_player(
        3,
        world.spawn_pos,
        ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        1.0,
        0.0,
        0.0,
    );
    proj.vel = [0.0, 0.0, -50.0];
    proj.next_trail_time = 0.0;
    proj.id = ms.entity_ids.allocate();
    ms.projectiles.push(proj);

    let mut settled_trail_events = 0usize;
    let mut saw_settled = false;
    for tick in 0..40 {
        let now = (tick + 1) as f32 * dt;
        let was_settled = ms.projectiles.first().is_some_and(|p| p.is_settled());
        let events = step_match(&mut world, &mut ms, &[], dt, default_cfg(now));
        if was_settled {
            saw_settled = true;
            settled_trail_events += events
                .iter()
                .filter(|e| matches!(e, GameplayEvent::ProjectileTrail { weapon_idx: 3, .. }))
                .count();
        }
    }
    assert!(saw_settled, "expected grenade to settle on floor");
    assert_eq!(settled_trail_events, 0, "settled grenade must not emit ProjectileTrail events");
}

#[test]
fn player_crouch_lowers_hull_eye_and_speed_and_restores_in_open() {
    let Some((_, mut world)) = load_enter_headless() else { return };
    let dt = 1.0 / 60.0;
    let start = [-160.0, 64.0, 4.0125];

    let mut ms_stand = make_dm_match(None, None);
    let pid_stand = spawn_player(&mut ms_stand, "Stand", start, None);
    let mut ms_crouch = make_dm_match(None, None);
    let pid_crouch = spawn_player(&mut ms_crouch, "Crouch", start, None);

    // Let both settle on the floor first.
    for tick in 0..10 {
        let now = (tick + 1) as f32 * dt;
        let _ = step_match(&mut world, &mut ms_stand, &[], dt, default_cfg(now));
        let _ = step_match(&mut world, &mut ms_crouch, &[], dt, default_cfg(now));
    }

    let stand_cmd = PlayerCommand { forward_move: 1.0, aim_yaw_deg: 0.0, ..Default::default() };
    let crouch_cmd = PlayerCommand {
        forward_move: 1.0,
        aim_yaw_deg: 0.0,
        held_buttons: CommandButtons::CROUCH,
        ..Default::default()
    };
    for tick in 10..70 {
        let now = (tick + 1) as f32 * dt;
        let _ = step_match(&mut world, &mut ms_stand, &[(pid_stand, stand_cmd)], dt, default_cfg(now));
        let _ = step_match(&mut world, &mut ms_crouch, &[(pid_crouch, crouch_cmd)], dt, default_cfg(now));
    }

    let p_stand = ms_stand.players.get(pid_stand).unwrap();
    let p_crouch = ms_crouch.players.get(pid_crouch).unwrap();
    assert!(!p_stand.crouching);
    assert_eq!(p_stand.eye_height(), 55.0);
    assert_eq!(p_stand.hull_height(), 64.0);
    assert!(p_crouch.crouching);
    assert_eq!(p_crouch.eye_height(), 35.0);
    assert_eq!(p_crouch.hull_height(), 32.0);
    let stand_speed = p_stand.velocity[0].hypot(p_stand.velocity[1]);
    let crouch_speed = p_crouch.velocity[0].hypot(p_crouch.velocity[1]);
    assert!(
        crouch_speed > 0.0 && crouch_speed < stand_speed * 0.4,
        "expected crouched speed ({crouch_speed}) well below standing ({stand_speed})"
    );

    // Releasing CROUCH in open space restores standing state.
    let _ = step_match(&mut world, &mut ms_crouch, &[(pid_crouch, stand_cmd)], dt, default_cfg(71.0 * dt));
    let p_crouch = ms_crouch.players.get(pid_crouch).unwrap();
    assert!(!p_crouch.crouching);
    assert_eq!(p_crouch.eye_height(), 55.0);
    assert_eq!(p_crouch.hull_height(), 64.0);
}

#[test]
fn crouch_retains_ducked_under_low_ceiling_and_submerges_eye_sooner() {
    let Some(data) = test_data_dir() else { return };
    let maps = data.join("Maps");
    let Ok(enter) = load_headless_map("Enter", &maps, Some(&data)) else { return };

    // Find a valid floor spot with ceiling clearance between 34 and 60 units (fits crouched 32, blocks standing 64).
    let mut low_spot = None;
    'search: for x in (-600..=600).step_by(32) {
        for y in (-600..=600).step_by(32) {
            for z in (-200..=200).step_by(16) {
                let feet = [x as f32, y as f32, z as f32];
                if !enter.box_solid(feet, 16.0, 32.0) && enter.box_solid(feet, 16.0, 64.0) {
                    low_spot = Some(feet);
                    break 'search;
                }
            }
        }
    }
    if let Some(spot) = low_spot {
        let mut feet = spot;
        let mut vel = [0.0; 3];
        let mut on_ground = false;
        let mut ducked = true;
        enter.step_player_full(
            &mut feet, &mut vel, &mut on_ground, [0.0; 2], false, false, 0.0, 1.0 / 60.0,
            &mut 0.0, &mut 0.0, false, &mut ducked,
        );
        assert!(ducked, "must stay crouched under low ceiling at {spot:?}");
        let mut open_feet = enter.spawn_pos;
        enter.step_player_full(
            &mut open_feet, &mut vel, &mut on_ground, [0.0; 2], false, false, 0.0, 1.0 / 60.0,
            &mut 0.0, &mut 0.0, false, &mut ducked,
        );
        assert!(!ducked, "must stand back up in open space at {:?}", enter.spawn_pos);
    }

    // On tmm_dom pool, find water surface Z at (-600, 560) and stand 45 units below it:
    // standing eye (55) is above water (level 2), crouched eye (35) is submerged (level 3).
    if maps.join("tmm_dom.slv").is_file()
        && let Ok(tmm) = load_headless_map("tmm_dom", &maps, Some(&data))
    {
        let mut water_z = None;
        for z in (-600..=-400).rev() {
            if tmm.point_in_liquid([-600.0, 560.0, z as f32]) {
                water_z = Some(z as f32);
                break;
            }
        }
        let surface = water_z.expect("expected water surface in tmm_dom pool");
        let feet = [-600.0, 560.0, surface - 45.0];
        assert_eq!(tmm.player_water_level_with_eye(feet, 55.0), 2);
        assert_eq!(tmm.player_water_level_with_eye(feet, 35.0), 3);
    }
}
