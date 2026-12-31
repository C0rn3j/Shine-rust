//! Headless multi-player match tick (`step_match`) and fixed-tick frame runner (`step_match_frame`).
//!
//! Explicit per-tick update order (deterministic across headless and rendered clients):
//! 1. Early out if `match_state.offline_paused`; sync `world.set_rotator_time(match_elapsed)`;
//!    if `briefing_text` is active, handle spectator free-fly / dismiss and advance `match_elapsed`.
//! 2. Apply discrete commands (weapon switch, medipack) and death-camera countdown / respawn.
//! 3. Advance shared world movers (`step_brush_frame_multi`, `step_rotators_multi`, `step_breakables`) once.
//! 4. Step per-player physics, jumps, landing damage, water, footsteps, teleports, jumppads, crusher.
//! 5. Step bot AI once across all active humans (`step_bots_multi`) + per-player bleed/hurt/liquid hazards.
//! 6. Step pickups once across all living players and bots (`step_pickups_multi`).
//! 7. Step each player's weapon state machine and firing once (`step_player_weapon_and_fire`) + direct hitscan frag credit.
//! 8. Step all projectiles and sonic clouds once (`step_projectiles_and_explosions`).
//! 9. Advance `match_elapsed += dt`, step CTF / Domination / announcers, drain bot/corpse gibs & voices,
//!    and evaluate win / time-limit conditions (`evaluate_match_result`).

use crate::engine::ctf::{Actor, Team};
use crate::engine::sim::{
    ActorId, BotVoiceCue, CommandButtons, FootstepKind, GameplayEvent, PlayerCommand, PlayerId,
    ScoreChangeReason, WeaponSelect,
};
use crate::frontend::map_view::{
    apply_armor_absorption, apply_body_group_damage, apply_medipack_tactical_healing,
    calculate_fall_damage_from_speed, camera_axes, compute_fall_impact_speed,
    is_robotic_player_model, tactical_jump_speed, BotVoice, HumanBotTarget, MapWorld,
    SurfaceMaterial, PLAYER_EYE_HEIGHT,
};

use super::combat::{
    apply_bot_results_to_match, apply_pickup_to_player, apply_player_respawn_telefrags,
    begin_player_death, step_player_hazards,
};
use super::projectiles::step_projectiles_and_explosions;
use super::state::{is_dm_task_type, is_team_game, player_frag_delta, team_scores, MatchState};
use super::weapons::{cycle_owned_weapon_with_ammo, request_weapon_switch, WeaponSwitchState};

/// Non-input configuration passed into a single headless [`step_match`] call.
#[derive(Clone, Copy, Debug)]
pub struct MatchStepConfig {
    pub force_respawn_delay: f32,
    pub auto_switch_weapon: bool,
    pub sim_time_sec: f32,
    pub falling_damage: bool,
    pub friendly_fire: bool,
}

/// Advances the match using its fixed-tick [`MatchClock`](crate::engine::sim::MatchClock).
/// Returns `(ticks_executed, events)` and does not accumulate time while `offline_paused` is set.
pub fn step_match_frame(
    map: &mut MapWorld,
    match_state: &mut MatchState,
    frame_dt: f32,
    mut commands_for_tick: impl FnMut(u64, f32) -> Vec<(PlayerId, PlayerCommand)>,
    cfg_template: MatchStepConfig,
) -> (u32, Vec<GameplayEvent>) {
    if match_state.offline_paused {
        return (0, Vec::new());
    }
    let tick_dt = match_state.clock.tick_dt();
    let ticks = match_state.clock.advance_frame(frame_dt);
    let mut events = Vec::new();
    for _ in 0..ticks {
        let (tick_idx, sim_time_sec) = match_state.clock.begin_tick();
        let cmds = commands_for_tick(tick_idx, sim_time_sec);
        let cfg = MatchStepConfig { sim_time_sec, ..cfg_template };
        events.extend(step_match(map, match_state, &cmds, tick_dt, cfg));
    }
    (ticks, events)
}

/// Advances the shared match simulation by one tick for `0`, `1`, or `N` human players plus bots.
///
/// Gameplay consequences always apply even if the caller discards the returned events.
pub fn step_match(
    map: &mut MapWorld,
    match_state: &mut MatchState,
    commands: &[(PlayerId, PlayerCommand)],
    dt: f32,
    cfg: MatchStepConfig,
) -> Vec<GameplayEvent> {
    let mut events = Vec::new();
    if match_state.offline_paused {
        return events;
    }
    map.set_rotator_time(match_state.match_elapsed);
    let player_ids = match_state.players.ids();
    let rules = match_state.weapon_rules.clone();
    let team_game = is_team_game(&match_state.task_type);
    let match_elapsed = match_state.match_elapsed;

    // Pair each live player (deterministic slot order) with its command for this tick.
    let resolved_cmds: Vec<(PlayerId, PlayerCommand)> = player_ids
        .iter()
        .map(|&pid| {
            let cmd = commands
                .iter()
                .find(|(id, _)| *id == pid)
                .map(|(_, c)| *c)
                .unwrap_or_else(|| {
                    let p = match_state.players.get(pid).unwrap();
                    PlayerCommand {
                        aim_yaw_deg: p.aim_yaw_deg,
                        aim_pitch_deg: p.aim_pitch_deg,
                        ..Default::default()
                    }
                });
            (pid, cmd)
        })
        .collect();

    // 1. Briefing overlay freezes world/bots and allows spectator free-fly until dismissed.
    if match_state.briefing_text.is_some() {
        events.push(GameplayEvent::StopDoorLoop);
        let mut dismissed_by: Option<PlayerId> = None;
        for &(pid, ref cmd) in &resolved_cmds {
            let p = match_state.players.get_mut(pid).unwrap();
            p.aim_yaw_deg = cmd.aim_yaw_deg;
            p.aim_pitch_deg = cmd.aim_pitch_deg;
            p.last_cmd_seq = cmd.seq;
            let dismiss = cmd.is_active(CommandButtons::DISMISS_BRIEFING)
                || cmd.is_active(CommandButtons::ATTACK)
                || cmd.is_active(CommandButtons::JUMP);
            if dismiss && dismissed_by.is_none() {
                dismissed_by = Some(pid);
                break;
            }
            let speed = if cmd.is_active(CommandButtons::SPRINT) { 900.0 } else { 360.0 } * dt;
            let (fwd, right, _) = camera_axes(cmd.aim_yaw_deg, cmd.aim_pitch_deg);
            let mut eye = [p.feet_pos[0], p.feet_pos[1], p.feet_pos[2] + PLAYER_EYE_HEIGHT];
            for i in 0..3 {
                eye[i] += (fwd[i] * cmd.forward_move + right[i] * cmd.side_move) * speed;
            }
            eye[2] += cmd.up_move * speed;
            p.feet_pos = [eye[0], eye[1], eye[2] - PLAYER_EYE_HEIGHT];
        }
        if let Some(pid) = dismissed_by {
            match_state.briefing_text = None;
            let feet = map.spawn_pos;
            let p = match_state.players.get_mut(pid).unwrap();
            p.aim_yaw_deg = map.spawn_yaw - 90.0;
            p.aim_pitch_deg = 0.0;
            p.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
            p.feet_pos = feet;
            p.velocity = [0.0; 3];
            p.on_ground = false;
            p.fire_cooldown = 0.2;
            events.push(GameplayEvent::BriefingDismissed { spawn_pos: feet });
            events.push(GameplayEvent::CameraSnap {
                player_id: pid,
                yaw_deg: map.spawn_yaw - 90.0,
                pitch_deg: Some(0.0),
                reset_origin_spring: false,
                clear_attack_input: true,
            });
        }
        match_state.match_elapsed += dt;
        return events;
    }

    // 2. Discrete command actions (weapon selection, medipack) + death-cam countdown/respawn.
    let mut active_players: Vec<(PlayerId, PlayerCommand)> = Vec::with_capacity(resolved_cmds.len());
    for (pid, cmd) in resolved_cmds {
        let active_ft = match_state
            .players
            .get(pid)
            .map_or(0.033, |p| map.view_weapon_frame_time(p.active_weapon));
        let mut do_noclip = false;
        let mut do_respawn = false;
        {
            let p = match_state.players.get_mut(pid).unwrap();
            p.aim_yaw_deg = cmd.aim_yaw_deg;
            p.aim_pitch_deg = cmd.aim_pitch_deg;
            p.last_cmd_seq = cmd.seq;

            if p.death_cam.is_none() {
                if let Some(sel) = cmd.weapon_select {
                    let target = match sel {
                        WeaponSelect::Slot(slot) => Some(usize::from(slot)),
                        WeaponSelect::Cycle(delta) => {
                            let forward = delta > 0;
                            let steps = delta.unsigned_abs() as usize;
                            let mut cur = p.active_weapon;
                            let mut picked = None;
                            for _ in 0..steps {
                                if let Some(next) = cycle_owned_weapon_with_ammo(
                                    &p.owned_weapons, &p.ammo, cur, forward, &rules,
                                ) {
                                    cur = next;
                                    picked = Some(next);
                                } else {
                                    break;
                                }
                            }
                            picked
                        }
                    };
                    if let Some(target) = target && request_weapon_switch(p, target, active_ft) {
                        events.push(GameplayEvent::WeaponSwitchStarted { player_id: pid, target });
                    }
                }
                if cmd.was_pressed(CommandButtons::USE_MEDIPACK) && p.medipacks > 0 && p.health > 0 {
                    p.medipacks -= 1;
                    apply_medipack_tactical_healing(
                        &mut p.health, 100, &mut p.tactical_organ_damage, &mut p.tactical_bleed, &rules,
                    );
                    events.push(GameplayEvent::MedipackUsed { player_id: pid });
                }
            }

            if p.noclip && p.death_cam.is_none() {
                do_noclip = true;
            } else if let Some(cam) = &mut p.death_cam {
                let attack = cmd.is_active(CommandButtons::ATTACK);
                if cam.advance(dt, attack, cfg.force_respawn_delay) {
                    if !p.death_gibbed {
                        let is_robot = is_robotic_player_model(&p.player_model);
                        map.spawn_player_corpse_with_state(
                            p.feet_pos, p.velocity, p.on_ground, cmd.aim_yaw_deg,
                            cfg.sim_time_sec, cam.elapsed as f32, (p.deaths as usize % 6) as u8,
                            p.death_raw_health, is_robot, p.body_group_levels, p.active_weapon,
                        );
                    }
                    do_respawn = true;
                }
            }
        }

        if do_noclip {
            let speed = if cmd.is_active(CommandButtons::SPRINT) { 900.0 } else { 360.0 } * dt;
            let (fwd, right, _) = camera_axes(cmd.aim_yaw_deg, cmd.aim_pitch_deg);
            let p = match_state.players.get_mut(pid).unwrap();
            let mut eye = [p.feet_pos[0], p.feet_pos[1], p.feet_pos[2] + PLAYER_EYE_HEIGHT];
            for i in 0..3 {
                eye[i] += (fwd[i] * cmd.forward_move + right[i] * cmd.side_move) * speed;
            }
            eye[2] += cmd.up_move * speed;
            p.feet_pos = [eye[0], eye[1], eye[2] - PLAYER_EYE_HEIGHT];
            if player_ids.len() == 1 {
                events.push(GameplayEvent::StopDoorLoop);
            }
            continue;
        }

        if do_respawn {
            let occupied: Vec<[f32; 3]> = match_state
                .players
                .iter()
                .filter(|(id, other)| *id != pid && other.health > 0)
                .map(|(_, other)| other.feet_pos)
                .collect();
            let team = match_state.players.get(pid).and_then(|p| p.team);
            let (feet, yaw) = map.select_player_respawn_with_rng(
                team_game, team, &occupied, &mut match_state.gameplay_rng,
            );
            let telefrag_victims =
                apply_player_respawn_telefrags(map, match_state, pid, feet, team_game, &mut events);
            let p = match_state.players.get_mut(pid).unwrap();
            p.feet_pos = feet;
            p.velocity = [0.0; 3];
            p.on_ground = false;
            p.health = 100;
            p.armor = 0;
            p.reset_death_loadout(match_elapsed);
            events.push(GameplayEvent::PlayerRespawned {
                player_id: pid, feet, yaw_deg: yaw, telefrag_victims,
            });
            events.push(GameplayEvent::CameraSnap {
                player_id: pid,
                yaw_deg: yaw - 90.0,
                pitch_deg: Some(0.0),
                reset_origin_spring: false,
                clear_attack_input: false,
            });
            continue;
        }

        active_players.push((pid, cmd));
    }

    // 3. Advance world movers ONCE across all active players + bots.
    let mut mover_actors: Vec<([f32; 3], [f32; 3], bool)> = active_players
        .iter()
        .map(|(pid, _)| {
            let p = match_state.players.get(*pid).unwrap();
            (p.feet_pos, p.velocity, true)
        })
        .collect();
    let (door_sounds, lift_crush) =
        map.step_brush_frame_multi(&mut mover_actors, 1.1 + match_elapsed + dt, dt);
    let mut rot_actors: Vec<([f32; 3], bool)> = mover_actors
        .iter()
        .map(|&(feet, _, alive)| (feet, alive))
        .collect();
    let rot_crush = map.step_rotators_multi(&mut rot_actors, dt);
    map.step_breakables(dt);
    events.push(GameplayEvent::DoorAudio {
        started: door_sounds.started,
        moving: door_sounds.moving,
        stopped: door_sounds.stopped,
        one_shots: door_sounds.one_shots,
        active_loops: door_sounds.active_loops,
    });
    for (i, (pid, _)) in active_players.iter().enumerate() {
        let p = match_state.players.get_mut(*pid).unwrap();
        p.feet_pos = rot_actors[i].0;
        p.velocity = mover_actors[i].1;
    }

    // 4. Per-player physics, jumps, landing damage, water, footsteps, teleports, jumppads, crusher.
    for (i, &(pid, ref cmd)) in active_players.iter().enumerate() {
        let p = match_state.players.get_mut(pid).unwrap();
        let cam_yaw = cmd.aim_yaw_deg;
        let cam_pitch = cmd.aim_pitch_deg;
        let sprint = cmd.is_active(CommandButtons::SPRINT);
        let attack_active = cmd.is_active(CommandButtons::ATTACK);
        let jump_active = cmd.is_active(CommandButtons::JUMP);
        let crouch_input = p.health > 0
            && (cmd.is_active(CommandButtons::CROUCH) || cmd.up_move < 0.0);
        if p.health <= 0 || p.noclip || p.fly {
            p.crouching = false;
        }

        let mut wish = cmd.wish_xy();
        let has_wish_input = wish[0].abs() > 0.0 || wish[1].abs() > 0.0;
        if !jump_active && !attack_active {
            p.respawn_input_locked = false;
        }
        if p.death_cam.is_some() {
            wish = [0.0; 2];
        }
        let jump = jump_active && !p.respawn_input_locked && p.health > 0;

        let was_on_ground = p.on_ground;
        let pre_step_water_level = map.player_water_level_with_eye(p.feet_pos, p.eye_height());
        let pre_step_feet = p.feet_pos;
        let pre_step_vel = p.velocity;
        if map.movement.no_physics {
            // sv_NoPhysics skips player movement/gravity integration while preserving aim/buttons.
        } else if p.fly && p.health > 0 {
            let (forward, right, _) = camera_axes(cam_yaw, cam_pitch);
            let mut dir: [f32; 3] =
                std::array::from_fn(|k| cmd.forward_move * forward[k] + cmd.side_move * right[k]);
            dir[2] += cmd.up_move;
            let speed = if sprint { 900.0 } else { 360.0 };
            let scale = speed / dir[0].hypot(dir[1]).hypot(dir[2]).max(1.0);
            p.velocity = dir.map(|v| v * scale);
            p.on_ground = false;
            map.step_flying_player(&mut p.feet_pos, &mut p.velocity, dt);
        } else {
            map.step_player_full(
                &mut p.feet_pos,
                &mut p.velocity,
                &mut p.on_ground,
                wish,
                jump,
                sprint,
                cam_pitch,
                dt,
                &mut p.knockback_time,
                &mut p.landing_time,
                crouch_input,
                &mut p.crouching,
            );
        }
        let crouching = p.crouching;

        if !p.fly && jump && was_on_ground && !p.on_ground {
            if rules.tactical_mode && p.tactical_organ_damage[2] > 0 {
                p.velocity[2] = tactical_jump_speed(p.velocity[2], p.tactical_organ_damage[2], &rules);
            }
            if pre_step_water_level < 2 {
                events.push(GameplayEvent::PlayerJumped { player_id: pid, pos: p.feet_pos });
            }
        }

        if p.health > 0 && !was_on_ground && p.on_ground {
            let (ground_normal, ground_flags, ground_mat) = map.ground_surface_info(p.feet_pos);
            if let Some(fall_speed) = compute_fall_impact_speed(
                pre_step_feet[2], p.feet_pos[2], pre_step_vel, map.gravity(),
                crouching, p.water_level, ground_normal, ground_flags,
            ) {
                let tactical_kick = (rules.tactical_mode && fall_speed > 300.0).then(|| {
                    let k = ((fall_speed.min(1200.0) - 300.0) * 0.003 + 0.05) * 0.6;
                    let sign = if (pre_step_feet[0] + pre_step_feet[1]).sin() >= 0.0 { 1.0 } else { -1.0 };
                    (-3.2 * k * sign, k * sign)
                });
                let fall_dmg = calculate_fall_damage_from_speed(fall_speed, rules.tactical_mode);
                let ground_jump_sound = map
                    .ground_surface_sounds(p.feet_pos)
                    .map(|s| s.jump.clone())
                    .or_else(|| ground_mat.map(|m| m.jump_sound().to_string()));
                events.push(GameplayEvent::PlayerLanded {
                    player_id: pid,
                    pos: p.feet_pos,
                    fall_speed,
                    fall_damage: fall_dmg,
                    tactical_kick,
                    ground_jump_sound,
                });
                if cfg.falling_damage && fall_dmg > 1.0 && !p.god && !p.noclip && p.death_cam.is_none() {
                    let take = if rules.tactical_mode {
                        let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                        p.tactical_organ_damage[2] =
                            (f32::from(p.tactical_organ_damage[2]) + fall_dmg).min(max_dmg) as i16;
                        fall_dmg * 0.5
                    } else {
                        fall_dmg
                    };
                    let apply_dmg = take.round() as i32;
                    if apply_dmg > 0 {
                        apply_body_group_damage(
                            &mut p.body_group_damage, &mut p.body_group_levels, apply_dmg as f32, None,
                        );
                        p.health -= apply_dmg;
                        if p.health <= 0 {
                            p.frags = p.frags.saturating_sub(1);
                            p.hurt_cooldown = 0.5;
                            begin_player_death(
                                map, pid, p, cam_yaw, false, "MOD18", b"Fell to death.", None, &mut events,
                            );
                        } else if apply_dmg > 1 {
                            let is_robot = is_robotic_player_model(&p.player_model);
                            events.push(GameplayEvent::PlayerDamaged {
                                player_id: pid,
                                damage: apply_dmg,
                                remaining_health: p.health,
                                hit_pos: None,
                                hit_dir: None,
                                directional_kick: None,
                                screen_blood: None,
                                drowned: false,
                                is_robot,
                            });
                        }
                    }
                }
            }
        }

        p.hurt_cooldown = (p.hurt_cooldown - dt).max(0.0);
        p.teleport_cooldown = (p.teleport_cooldown - dt).max(0.0);
        p.jumppad_cooldown = (p.jumppad_cooldown - dt).max(0.0);

        let new_water_level = map.player_water_level_with_eye(p.feet_pos, p.eye_height());
        if p.water_level != new_water_level {
            events.push(GameplayEvent::WaterLevelChanged {
                player_id: pid, old_level: p.water_level, new_level: new_water_level,
            });
        }
        p.water_level = new_water_level;

        let stealth_quiet = rules.tactical_mode && crouching;
        if map.player_on_ladder_with_height(p.feet_pos, p.hull_height()) {
            if wish[0].abs() > 0.05 || wish[1].abs() > 0.05 || p.velocity[2].abs() > 40.0 {
                events.push(GameplayEvent::Footstep { player_id: pid, kind: FootstepKind::Ladder });
            }
        } else if p.on_ground {
            let speed = p.velocity[0].hypot(p.velocity[1]);
            if !has_wish_input {
                if speed < 5.0 { p.bob_cycle = 0.0; }
            } else {
                let prev_half = (p.bob_cycle * 2.0).floor() as u32 & 1;
                let rate = if crouching { 0.5 } else if sprint { 0.4 } else { 0.3 };
                p.bob_cycle = (p.bob_cycle + (dt * 1000. * rate).trunc() / 256.).fract();
                let new_half = (p.bob_cycle * 2.0).floor() as u32 & 1;
                let tactical_walk_quiet = rules.tactical_mode && speed < 190.0;
                if prev_half != new_half && speed >= 120.0 && !stealth_quiet && !tactical_walk_quiet {
                    if new_water_level >= 1 {
                        events.push(GameplayEvent::Footstep { player_id: pid, kind: FootstepKind::Wade });
                    } else if is_robotic_player_model(&p.player_model) {
                        events.push(GameplayEvent::Footstep { player_id: pid, kind: FootstepKind::RobotMetal });
                    } else if let Some(sounds) = map.ground_surface_sounds(p.feet_pos) {
                        events.push(GameplayEvent::Footstep {
                            player_id: pid,
                            kind: FootstepKind::Surface([sounds.footsteps[0].clone(), sounds.footsteps[1].clone()]),
                        });
                    } else if let Some(mat) = map.ground_surface_material(p.feet_pos) {
                        let _ = SurfaceMaterial::Metal;
                        events.push(GameplayEvent::Footstep {
                            player_id: pid, kind: FootstepKind::Material(mat.footstep_sounds()),
                        });
                    }
                }
            }
        }

        if p.health > 0 && p.teleport_cooldown <= 0.0 && let Some(tp) = map.check_teleport(p.feet_pos) {
            let old_pos = p.feet_pos;
            p.feet_pos = tp.dest_origin;
            p.on_ground = false;
            if let Some(max_spd) = tp.max_speed.filter(|&s| s > 0.0) {
                let cur_spd = (p.velocity[0] * p.velocity[0] + p.velocity[1] * p.velocity[1] + p.velocity[2] * p.velocity[2])
                    .sqrt()
                    .min(max_spd);
                let dyaw = tp.dest_yaw.to_radians();
                p.velocity = [dyaw.cos() * cur_spd, dyaw.sin() * cur_spd, 0.0];
            } else {
                p.velocity = [0.0; 3];
            }
            p.teleport_cooldown = 0.25;
            events.push(GameplayEvent::PlayerTeleported {
                player_id: pid, from: old_pos, to: tp.dest_origin, dest_yaw_deg: tp.dest_yaw,
            });
            events.push(GameplayEvent::CameraSnap {
                player_id: pid,
                yaw_deg: tp.dest_yaw - 90.0,
                pitch_deg: None,
                reset_origin_spring: true,
                clear_attack_input: false,
            });
        }

        if p.health > 0 && let Some(jp) = map.check_jumppad(p.feet_pos) {
            if jp.continuous_push {
                let blend = (dt * 6.0).min(1.0);
                for k in 0..3 {
                    p.velocity[k] += (jp.velocity[k] - p.velocity[k]) * blend;
                }
                p.on_ground = false;
            } else if p.jumppad_cooldown <= 0.0 {
                p.velocity = jp.velocity;
                p.on_ground = false;
                p.jumppad_cooldown = 0.15;
                events.push(GameplayEvent::JumppadLaunched { player_id: pid, pos: p.feet_pos });
            }
        }

        let crush = rot_crush[i].max(lift_crush[i]);
        if !p.god && p.health > 0 && crush > 0 {
            let absorbed = apply_armor_absorption(crush, &mut p.armor, rules.tactical_mode, 0);
            let take = (crush - absorbed).max(0);
            if take > 0 {
                apply_body_group_damage(
                    &mut p.body_group_damage, &mut p.body_group_levels, take as f32, None,
                );
            }
            if rules.tactical_mode && take > 0 {
                let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                p.tactical_organ_damage[0] =
                    (f32::from(p.tactical_organ_damage[0]) + take as f32).min(max_dmg) as i16;
            }
            p.health -= take;
            if p.health <= 0 {
                p.frags = p.frags.saturating_sub(1);
                begin_player_death(
                    map, pid, p, cam_yaw, false, "MOD12", b"Crushed by rotating machinery.", None, &mut events,
                );
            } else {
                let is_robot = is_robotic_player_model(&p.player_model);
                events.push(GameplayEvent::PlayerDamaged {
                    player_id: pid,
                    damage: take,
                    remaining_health: p.health,
                    hit_pos: None,
                    hit_dir: None,
                    directional_kick: None,
                    screen_blood: None,
                    drowned: false,
                    is_robot,
                });
            }
        }
    }

    // 5. Step bot AI ONCE across all connected humans (empty slice for 0-human matches).
    let human_targets: Vec<HumanBotTarget> = active_players
        .iter()
        .map(|&(pid, ref cmd)| {
            let p = match_state.players.get(pid).unwrap();
            let (aim, _, _) = camera_axes(cmd.aim_yaw_deg, cmd.aim_pitch_deg);
            let eye = [p.feet_pos[0], p.feet_pos[1], p.feet_pos[2] + p.eye_height()];
            let aimed_bot = (p.health > 0)
                .then(|| map.target_bot_under_crosshair(eye, aim, 1600.0))
                .flatten();
            HumanBotTarget {
                id: pid,
                feet: p.feet_pos,
                health: p.health.max(0) as f32,
                team: p.team,
                active_weapon: p.active_weapon,
                aimed_bot,
                notarget: p.notarget,
            }
        })
        .collect();
    let bot_attacks = map.step_bots_multi(
        &human_targets,
        team_game,
        match_state.bot_skill == 3,
        dt,
        match_state.ctf.as_ref(),
        &match_state.weapon_rules,
        &match_state.projectiles,
        match_elapsed + dt,
    );
    apply_bot_results_to_match(map, match_state, bot_attacks, &mut events);

    // Per-player bleed/hurt/liquid hazards.
    for &(pid, _) in &active_players {
        if let Some(p) = match_state.players.get_mut(pid) {
            step_player_hazards(map, pid, p, &rules, match_elapsed + dt, dt, &mut events);
        }
    }

    // 6. Step pickups ONCE across all living players + bots so contested pickups award at most once.
    let mut pickup_players: Vec<(PlayerId, [f32; 3], i32, i32, [i32; 9])> = active_players
        .iter()
        .filter_map(|&(pid, _)| {
            let p = match_state.players.get(pid)?;
            Some((pid, p.feet_pos, p.health, p.armor, p.ammo))
        })
        .collect();
    let collected = map.step_pickups_multi(&mut pickup_players, dt);
    if map.take_powerup_respawned() {
        events.push(GameplayEvent::PowerupRespawned);
    }
    for (pid, item) in collected {
        if let Some(p) = match_state.players.get_mut(pid) {
            apply_pickup_to_player(map, pid, p, item, &rules, cfg.auto_switch_weapon, &mut events);
        }
    }

    // 7. Snapshot bots, then step each active player's weapon state machine & firing once.
    let mut alive_bots_before_fire: Vec<bool> = map.bots.iter().map(|bot| bot.health > 0).collect();
    let mut single_shooter: Option<PlayerId> = None;
    for &(pid, ref cmd) in &active_players {
        if single_shooter.is_none() && active_players.len() == 1 {
            single_shooter = Some(pid);
        }
        super::weapons::step_player_weapon_and_fire(
            map, match_state, pid, cmd, dt, cfg, &mut events,
        );
    }

    // Credit bot deaths caused by direct hitscan fire.
    if active_players.len() == 1 && let Some(shooter_pid) = single_shooter {
        if let Some(shooter) = match_state.players.get_mut(shooter_pid) {
            for (bi, was_alive) in alive_bots_before_fire.iter_mut().enumerate() {
                if *was_alive && map.bots[bi].health <= 0 {
                    let delta = player_frag_delta(team_game, map.bots[bi].roster.option(b"t"));
                    shooter.frags = shooter.frags.saturating_add(delta);
                    let victim_name = map.bots[bi].roster.option(b"n").unwrap_or(&map.bots[bi].roster.logic).to_vec();
                    events.push(GameplayEvent::ScoreChanged {
                        actor: ActorId::Player(shooter_pid),
                        delta,
                        new_frags: shooter.frags,
                        reason: ScoreChangeReason::PlayerFrag { victim_name },
                    });
                    *was_alive = false;
                }
            }
        }
    } else if active_players.len() > 1 {
        // Multi-player hitscan attribution: credit the shooter whose HitscanHit struck near the dead bot.
        let hitscan_hits: Vec<(PlayerId, [f32; 3])> = events
            .iter()
            .filter_map(|ev| match ev {
                GameplayEvent::HitscanHit { shooter, hit_actor: true, hit_pos, .. } => {
                    Some((*shooter, *hit_pos))
                }
                _ => None,
            })
            .collect();
        for (bi, was_alive) in alive_bots_before_fire.iter_mut().enumerate() {
            if *was_alive && map.bots[bi].health <= 0 {
                let bfeet = map.bots[bi].feet;
                if let Some((shooter_pid, _)) = hitscan_hits.iter().find(|(_, hp)| {
                    (hp[0] - bfeet[0]).abs() <= 24.0
                        && (hp[1] - bfeet[1]).abs() <= 24.0
                        && hp[2] >= bfeet[2] - 4.0
                        && hp[2] <= bfeet[2] + 72.0
                }) && let Some(shooter) = match_state.players.get_mut(*shooter_pid)
                {
                    let delta = player_frag_delta(team_game, map.bots[bi].roster.option(b"t"));
                    shooter.frags = shooter.frags.saturating_add(delta);
                    let victim_name = map.bots[bi].roster.option(b"n").unwrap_or(&map.bots[bi].roster.logic).to_vec();
                    events.push(GameplayEvent::ScoreChanged {
                        actor: ActorId::Player(*shooter_pid),
                        delta,
                        new_frags: shooter.frags,
                        reason: ScoreChangeReason::PlayerFrag { victim_name },
                    });
                }
                *was_alive = false;
            }
        }
    }

    // 8. Step projectiles and sonic clouds ONCE against all living humans and bots.
    step_projectiles_and_explosions(
        map, match_state, dt, cfg, &mut alive_bots_before_fire, &mut events,
    );

    // 9. Advance match clock, CTF/Domination, announcers, bot gibs/voices, corpse gibs, win check.
    match_state.match_elapsed += dt;

    if let Some(ctf) = &mut match_state.ctf {
        let mut actors: Vec<Actor> = match_state
            .players
            .iter()
            .enumerate()
            .map(|(hi, (_, p))| Actor {
                id: if hi == 0 { 0 } else { map.bots.len() + 1 + hi },
                team: p.team.unwrap_or(Team::Blue),
                position: p.feet_pos,
                alive: p.health > 0,
                deaths: p.deaths,
            })
            .collect();
        actors.extend(map.bots.iter().enumerate().filter_map(|(index, bot)| {
            let team = match bot.roster.option(b"t") {
                Some(b"1") => Team::Blue,
                Some(b"2") => Team::Red,
                _ => return None,
            };
            Some(Actor {
                id: index + 1,
                team,
                position: bot.feet,
                alive: bot.health > 0,
                deaths: bot.deaths,
            })
        }));
        for event in ctf.step(&actors, dt) {
            events.push(GameplayEvent::CtfEvent(event));
        }
    }

    if match_state.task_type.eq_ignore_ascii_case("Domination") {
        let dom_players: Vec<([f32; 3], u8)> = match_state
            .players
            .iter()
            .filter(|(_, p)| p.health > 0 && p.death_cam.is_none() && !p.noclip)
            .map(|(_, p)| {
                let team = match p.team.unwrap_or(Team::Blue) {
                    Team::Blue => 1u8,
                    Team::Red => 2u8,
                };
                (p.feet_pos, team)
            })
            .collect();
        if map.step_domination_multi(&dom_players, dt) {
            events.push(GameplayEvent::DominationCaptured);
        }
        if let Some(event) = match_state.team_score_audio.delayed_lead.step(map.dom_scores, dt) {
            events.push(GameplayEvent::AnnouncerSound { path: event.sound(Team::Blue) });
        }
    } else if match_state.task_type.eq_ignore_ascii_case("Team") {
        let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
        let (blue, red) = team_scores(&match_state.players, &bots);
        for path in match_state.team_score_audio.step([blue, red], match_state.score_limit, false, dt) {
            events.push(GameplayEvent::AnnouncerSound { path });
        }
    } else if let Some(ctf) = &match_state.ctf {
        for path in match_state.team_score_audio.step(ctf.captures, match_state.score_limit, true, dt) {
            events.push(GameplayEvent::AnnouncerSound { path });
        }
    } else if is_dm_task_type(&match_state.task_type) {
        let lead_human = match_state.players.iter().map(|(_, p)| p.frags).max().unwrap_or(0);
        for path in match_state.deathmatch_score_audio.step(
            lead_human,
            map.bots.iter().map(|bot| bot.frags),
            match_state.score_limit,
            dt,
        ) {
            events.push(GameplayEvent::AnnouncerSound { path });
        }
    }

    for bot in &mut map.bots {
        let source = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_EYE_HEIGHT];
        if bot.take_gibbed() {
            map.entity_slots.gib_event();
            let is_robot = bot.is_robotic();
            let model = bot.roster.option(b"m").unwrap_or(&bot.roster.logic).to_vec();
            events.push(GameplayEvent::BotGibbed { pos: bot.feet, is_robot, model });
        }
        if let Some(voice) = bot.take_voice() {
            let model = bot.roster.option(b"m").unwrap_or(&bot.roster.logic).to_vec();
            let cue = match voice {
                BotVoice::Pain(hp) => BotVoiceCue::Pain(hp),
                BotVoice::Death => BotVoiceCue::Death,
                BotVoice::Drown => BotVoiceCue::Drown,
                BotVoice::Gurp => BotVoiceCue::Gurp,
            };
            events.push(GameplayEvent::BotVoice {
                bot_id: u32::from(bot.entity_id.slot_u16()),
                pos: source,
                model,
                voice: cue,
            });
        }
    }
    for (pos, is_robot) in map.take_gibbed_corpses() {
        map.entity_slots.gib_event();
        events.push(GameplayEvent::CorpseGibbed { pos, is_robot });
    }

    if let Some((winner, reason_key)) = match_state.evaluate_match_result(map) {
        events.push(GameplayEvent::MatchEnded { winner, reason_key });
    }

    events
}
