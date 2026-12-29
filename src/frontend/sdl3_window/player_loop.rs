mod bot_events;
mod combat_weapons;
mod presentation;
mod projectiles_explosions;
#[cfg(test)]
mod tests;

use crate::engine::ctf::{Actor, Team};
use crate::engine::sim::{
    ActorId, BotVoiceCue, CommandButtons, FootstepKind, GameplayEvent, PlayerCommand, PlayerId,
    ScoreChangeReason, WeaponSelect,
};
use crate::frontend::map_view::{
    apply_armor_absorption, apply_body_group_damage, apply_medipack_tactical_healing,
    calculate_fall_damage_from_speed, camera_axes, compute_fall_impact_speed,
    is_robotic_player_model, tactical_jump_speed, BotVoice, LoadedMap, SurfaceMaterial,
    PLAYER_EYE_HEIGHT,
};

use super::session::*;
use super::*;

/// Non-input configuration passed into a single headless [`step_gameplay`] call.
#[derive(Clone, Copy, Debug)]
pub(super) struct GameplayStepConfig {
    pub force_respawn_delay: f32,
    pub auto_switch_weapon: bool,
    pub sim_time_sec: f32,
}

/// Transitions a player into the dead state and emits [`GameplayEvent::PlayerDied`].
#[allow(clippy::too_many_arguments)]
pub(super) fn begin_player_death(
    map: &mut LoadedMap,
    player_id: PlayerId,
    player: &mut PlayerState,
    yaw: f32,
    drowned: bool,
    mod_key: &'static str,
    fallback_msg: &'static [u8],
    attacker_name: Option<Vec<u8>>,
    events: &mut Vec<GameplayEvent>,
) {
    let is_robot = is_robotic_player_model(&player.player_model);
    player.deaths = player.deaths.saturating_add(1);
    map.drop_weapon_at(
        player.feet_pos,
        player.active_weapon,
        player.ammo[player.active_weapon],
    );
    player.death_gibbed = player.health <= -50;
    if player.death_gibbed {
        map.entity_slots.gib_event();
    }
    player.death_raw_health = player.health;
    player.health = 0;
    player.velocity = [0.0; 3];
    player.weapon_fire_animation = None;
    player.death_cam = Some(DeathCamera { elapsed: 0.0, yaw });
    events.push(GameplayEvent::PlayerDied {
        player_id,
        pos: player.feet_pos,
        yaw_deg: yaw,
        gibbed: player.death_gibbed,
        drowned,
        is_robot,
        deaths: player.deaths,
        mod_key,
        fallback_msg,
        attacker_name,
    });
}

/// Applies respawn telefrag kills, updates frags, and returns the victim names.
fn apply_player_respawn_telefrags(
    map: &mut LoadedMap,
    player_id: PlayerId,
    player: &mut PlayerState,
    feet: [f32; 3],
    events: &mut Vec<GameplayEvent>,
) -> Vec<Vec<u8>> {
    let telefrags = map.telefrag_bots_at(feet);
    let mut victims = Vec::with_capacity(telefrags.len());
    if !telefrags.is_empty() {
        let count = telefrags.len();
        player.frags = player.frags.saturating_add(count as i32);
        for idx in telefrags {
            let bname = map.bots[idx]
                .roster
                .option(b"n")
                .unwrap_or(&map.bots[idx].roster.logic)
                .to_vec();
            victims.push(bname);
        }
        events.push(GameplayEvent::ScoreChanged {
            actor: ActorId::Player(player_id),
            delta: count as i32,
            new_frags: player.frags,
            reason: ScoreChangeReason::Telefrag { count },
        });
    }
    victims
}

/// Emits [`GameplayEvent::WeaponEmpty`] and holsters to the highest-priority usable weapon.
fn trigger_empty_weapon_switch(
    player_id: PlayerId,
    player: &mut PlayerState,
    rules: &crate::frontend::map_view::WeaponRulesOverrides,
    widx: usize,
    frame_time: f32,
    events: &mut Vec<GameplayEvent>,
) {
    if matches!(player.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
        return;
    }
    events.push(GameplayEvent::WeaponEmpty { player_id, weapon_idx: widx });
    if let Some(next_w) =
        best_available_weapon_on_empty(&player.owned_weapons, &player.ammo, widx, rules)
    {
        if request_weapon_switch(player, next_w, frame_time) {
            events.push(GameplayEvent::WeaponSwitchStarted { player_id, target: next_w });
        } else {
            player.fire_cooldown = 0.25;
        }
    } else {
        player.fire_cooldown = 0.25;
    }
}

/// Pure, command-driven gameplay simulation step. Never reads `Sdl3Window`, `LocalPresentationState`,
/// `SfxPlayer`, OpenGL, or wall-clock timers.
pub(super) fn step_gameplay(
    map: &mut LoadedMap,
    match_state: &mut MatchState,
    player_id: PlayerId,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: GameplayStepConfig,
) -> Vec<GameplayEvent> {
    let mut events = Vec::new();
    if match_state.players.get(player_id).is_none() {
        return events;
    }
    step_player_and_bots_core(map, match_state, player_id, cmd, dt, cfg, &mut events);

    // A death camera or noclip can finish the movement step early. The
    // match clock and the team's scheduled think must still advance.
    match_state.match_elapsed += dt;
    if match_state.task_type.eq_ignore_ascii_case("Domination") {
        let can_touch = match_state
            .players
            .get(player_id)
            .is_some_and(|p| p.health > 0 && p.death_cam.is_none() && !p.noclip);
        let feet = match_state
            .players
            .get(player_id)
            .map_or([0.0; 3], |p| p.feet_pos);
        if map.step_domination(feet, can_touch, dt) {
            events.push(GameplayEvent::DominationCaptured);
        }
        if let Some(event) = match_state.team_score_audio.delayed_lead.step(map.dom_scores, dt) {
            events.push(GameplayEvent::AnnouncerSound { path: event.sound(Team::Blue) });
        }
    }
    events
}

fn step_player_and_bots_core(
    map: &mut LoadedMap,
    match_state: &mut MatchState,
    player_id: PlayerId,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: GameplayStepConfig,
    events: &mut Vec<GameplayEvent>,
) {
    let cam_yaw = cmd.aim_yaw_deg;
    let cam_pitch = cmd.aim_pitch_deg;
    let sprint = cmd.is_active(CommandButtons::SPRINT);
    let attack_active = cmd.is_active(CommandButtons::ATTACK);
    let jump_active = cmd.is_active(CommandButtons::JUMP);
    let crouching = cmd.is_active(CommandButtons::CROUCH);

    let active_weapon_ft = match_state
        .players
        .get(player_id)
        .map_or(0.033, |p| map.view_weapon_frame_time(p.active_weapon));
    let rules = match_state.weapon_rules.clone();
    let task_type = match_state.task_type.clone();
    let team_game = is_team_game(&task_type);
    let match_elapsed = match_state.match_elapsed;

    // Apply discrete command actions (weapon selection and medipack use) once per tick.
    if match_state.briefing_text.is_none() {
        let p = match_state.players.get_mut(player_id).unwrap();
        p.aim_yaw_deg = cam_yaw;
        p.aim_pitch_deg = cam_pitch;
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
                                &p.owned_weapons,
                                &p.ammo,
                                cur,
                                forward,
                                &rules,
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
                if let Some(target) = target && request_weapon_switch(p, target, active_weapon_ft) {
                    events.push(GameplayEvent::WeaponSwitchStarted { player_id, target });
                }
            }
            if cmd.was_pressed(CommandButtons::USE_MEDIPACK) && p.medipacks > 0 && p.health > 0 {
                p.medipacks -= 1;
                apply_medipack_tactical_healing(
                    &mut p.health,
                    100,
                    &mut p.tactical_organ_damage,
                    &mut p.tactical_bleed,
                    &rules,
                );
                events.push(GameplayEvent::MedipackUsed { player_id });
            }
        }
    }

    if match_state.briefing_text.is_some() {
        events.push(GameplayEvent::StopDoorLoop);
        let dismiss = cmd.is_active(CommandButtons::DISMISS_BRIEFING) || attack_active || jump_active;
        if dismiss {
            match_state.briefing_text = None;
            let feet = map.spawn_pos;
            let p = match_state.players.get_mut(player_id).unwrap();
            p.aim_yaw_deg = map.spawn_yaw - 90.0;
            p.aim_pitch_deg = 0.0;
            p.last_cmd_seq = cmd.seq;
            p.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
            p.feet_pos = feet;
            p.velocity = [0.0; 3];
            p.on_ground = false;
            p.fire_cooldown = 0.2;
            events.push(GameplayEvent::BriefingDismissed { spawn_pos: feet });
            events.push(GameplayEvent::CameraSnap {
                player_id,
                yaw_deg: map.spawn_yaw - 90.0,
                pitch_deg: Some(0.0),
                reset_origin_spring: false,
                clear_attack_input: true,
            });
            return;
        }
        let speed = if sprint { 900.0 } else { 360.0 } * dt;
        let (fwd, right, _) = camera_axes(cam_yaw, cam_pitch);
        let p = match_state.players.get_mut(player_id).unwrap();
        p.aim_yaw_deg = cam_yaw;
        p.aim_pitch_deg = cam_pitch;
        p.last_cmd_seq = cmd.seq;
        let mut eye = [
            p.feet_pos[0],
            p.feet_pos[1],
            p.feet_pos[2] + PLAYER_EYE_HEIGHT,
        ];
        for i in 0..3 {
            eye[i] += (fwd[i] * cmd.forward_move + right[i] * cmd.side_move) * speed;
        }
        eye[2] += cmd.up_move * speed;
        p.feet_pos = [eye[0], eye[1], eye[2] - PLAYER_EYE_HEIGHT];
        return;
    }

    if match_state
        .players
        .get(player_id)
        .is_some_and(|p| p.noclip && p.death_cam.is_none())
    {
        events.push(GameplayEvent::StopDoorLoop);
        let speed = if sprint { 900.0 } else { 360.0 } * dt;
        let (fwd, right, _) = camera_axes(cam_yaw, cam_pitch);
        let p = match_state.players.get_mut(player_id).unwrap();
        let mut eye = [
            p.feet_pos[0],
            p.feet_pos[1],
            p.feet_pos[2] + PLAYER_EYE_HEIGHT,
        ];
        for i in 0..3 {
            eye[i] += (fwd[i] * cmd.forward_move + right[i] * cmd.side_move) * speed;
        }
        eye[2] += cmd.up_move * speed;
        p.feet_pos = [eye[0], eye[1], eye[2] - PLAYER_EYE_HEIGHT];
        return;
    }

    let respawned = {
        let p = match_state.players.get_mut(player_id).unwrap();
        if let Some(cam) = &mut p.death_cam {
            if cam.advance(dt, attack_active, cfg.force_respawn_delay) {
                if !p.death_gibbed {
                    let is_robot = is_robotic_player_model(&p.player_model);
                    map.spawn_player_corpse_with_state(
                        p.feet_pos,
                        p.velocity,
                        p.on_ground,
                        cam_yaw,
                        cfg.sim_time_sec,
                        cam.elapsed as f32,
                        (p.deaths as usize % 6) as u8,
                        p.death_raw_health,
                        is_robot,
                        p.body_group_levels,
                        p.active_weapon,
                    );
                }
                true
            } else {
                false
            }
        } else {
            false
        }
    };
    if respawned {
        let occupied: Vec<[f32; 3]> = match_state
            .players
            .iter()
            .filter(|(id, other)| *id != player_id && other.health > 0)
            .map(|(_, other)| other.feet_pos)
            .collect();
        let team = match_state.players.get(player_id).and_then(|p| p.team);
        let (feet, yaw) = map.select_player_respawn_with_rng(
            team_game,
            team,
            &occupied,
            &mut match_state.gameplay_rng,
        );
        let p = match_state.players.get_mut(player_id).unwrap();
        let telefrag_victims = apply_player_respawn_telefrags(map, player_id, p, feet, events);
        p.feet_pos = feet;
        p.velocity = [0.0; 3];
        p.on_ground = false;
        p.health = 100;
        p.armor = 0;
        p.reset_death_loadout(match_elapsed);
        events.push(GameplayEvent::PlayerRespawned {
            player_id,
            feet,
            yaw_deg: yaw,
            telefrag_victims,
        });
        events.push(GameplayEvent::CameraSnap {
            player_id,
            yaw_deg: yaw - 90.0,
            pitch_deg: Some(0.0),
            reset_origin_spring: false,
            clear_attack_input: false,
        });
        return;
    }

    let mut wish = cmd.wish_xy();
    let has_wish_input = wish[0].abs() > 0.0 || wish[1].abs() > 0.0;

    let (door_sounds, rotator_damage) = {
        let p = match_state.players.get_mut(player_id).unwrap();
        if !jump_active && !attack_active {
            p.respawn_input_locked = false;
        }
        if p.death_cam.is_some() {
            wish = [0.0; 2];
        }
        let jump = jump_active && !p.respawn_input_locked && p.health > 0;

        let door_sounds = map.step_brush_frame(
            &mut p.feet_pos,
            &mut p.velocity,
            1.1 + match_elapsed + dt,
            dt,
        );
        let rotator_damage = map.step_rotators(&mut p.feet_pos, dt).max(door_sounds.crush_damage);
        map.step_breakables(dt);
        events.push(GameplayEvent::DoorAudio {
            started: door_sounds.started,
            moving: door_sounds.moving,
            stopped: door_sounds.stopped,
            one_shots: door_sounds.one_shots,
            active_loops: door_sounds.active_loops,
        });

        let was_on_ground = p.on_ground;
        let pre_step_water_level = map.player_water_level(p.feet_pos);
        let pre_step_feet = p.feet_pos;
        let pre_step_vel = p.velocity;
        if p.fly && p.health > 0 {
            let (forward, right, _) = camera_axes(cam_yaw, cam_pitch);
            let mut dir: [f32; 3] = std::array::from_fn(|i| {
                cmd.forward_move * forward[i] + cmd.side_move * right[i]
            });
            dir[2] += cmd.up_move;
            let speed = if sprint { 900.0 } else { 360.0 };
            let scale = speed / dir[0].hypot(dir[1]).hypot(dir[2]).max(1.0);
            p.velocity = dir.map(|v| v * scale);
            p.on_ground = false;
            map.step_flying_player(&mut p.feet_pos, &mut p.velocity, dt);
        } else {
            map.step_player_timed(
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
            );
        }

        if !p.fly && jump && was_on_ground && !p.on_ground {
            if rules.tactical_mode && p.tactical_organ_damage[2] > 0 {
                p.velocity[2] =
                    tactical_jump_speed(p.velocity[2], p.tactical_organ_damage[2], &rules);
            }
            if pre_step_water_level < 2 {
                events.push(GameplayEvent::PlayerJumped { player_id, pos: p.feet_pos });
            }
        }

        if p.health > 0 && !was_on_ground && p.on_ground {
            let (ground_normal, ground_flags, ground_mat) = map.ground_surface_info(p.feet_pos);
            if let Some(fall_speed) = compute_fall_impact_speed(
                pre_step_feet[2],
                p.feet_pos[2],
                pre_step_vel,
                map.gravity(),
                crouching,
                p.water_level,
                ground_normal,
                ground_flags,
            ) {
                let tactical_kick = (rules.tactical_mode && fall_speed > 300.0).then(|| {
                    let k = ((fall_speed.min(1200.0) - 300.0) * 0.003 + 0.05) * 0.6;
                    let sign = if (pre_step_feet[0] + pre_step_feet[1]).sin() >= 0.0 {
                        1.0
                    } else {
                        -1.0
                    };
                    (-3.2 * k * sign, k * sign)
                });
                let fall_dmg = calculate_fall_damage_from_speed(fall_speed, rules.tactical_mode);
                let ground_jump_sound = map
                    .ground_surface_sounds(p.feet_pos)
                    .map(|s| s.jump.clone())
                    .or_else(|| ground_mat.map(|m| m.jump_sound().to_string()));
                events.push(GameplayEvent::PlayerLanded {
                    player_id,
                    pos: p.feet_pos,
                    fall_speed,
                    fall_damage: fall_dmg,
                    tactical_kick,
                    ground_jump_sound,
                });
                if fall_dmg > 1.0 && !p.god && !p.noclip && p.death_cam.is_none() {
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
                            &mut p.body_group_damage,
                            &mut p.body_group_levels,
                            apply_dmg as f32,
                            None,
                        );
                        p.health -= apply_dmg;
                        if p.health <= 0 {
                            p.frags = p.frags.saturating_sub(1);
                            p.hurt_cooldown = 0.5;
                            begin_player_death(
                                map,
                                player_id,
                                p,
                                cam_yaw,
                                false,
                                "MOD18",
                                b"Fell to death.",
                                None,
                                events,
                            );
                        } else if apply_dmg > 1 {
                            let is_robot = is_robotic_player_model(&p.player_model);
                            events.push(GameplayEvent::PlayerDamaged {
                                player_id,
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

        let new_water_level = map.player_water_level(p.feet_pos);
        let old_water_level = p.water_level;
        if old_water_level != new_water_level {
            events.push(GameplayEvent::WaterLevelChanged {
                player_id,
                old_level: old_water_level,
                new_level: new_water_level,
            });
        }
        p.water_level = new_water_level;

        let stealth_quiet = rules.tactical_mode && crouching;
        if map.player_on_ladder(p.feet_pos) {
            if wish[0].abs() > 0.05 || wish[1].abs() > 0.05 || p.velocity[2].abs() > 40.0 {
                events.push(GameplayEvent::Footstep {
                    player_id,
                    kind: FootstepKind::Ladder,
                });
            }
        } else if p.on_ground {
            let speed = p.velocity[0].hypot(p.velocity[1]);
            if !has_wish_input {
                if speed < 5.0 {
                    p.bob_cycle = 0.0;
                }
            } else {
                let prev_half = (p.bob_cycle * 2.0).floor() as u32 & 1;
                let rate = if crouching { 0.5 } else if sprint { 0.4 } else { 0.3 };
                p.bob_cycle = (p.bob_cycle + (dt * 1000. * rate).trunc() / 256.).fract();
                let new_half = (p.bob_cycle * 2.0).floor() as u32 & 1;
                let tactical_walk_quiet = rules.tactical_mode && speed < 190.0;
                if prev_half != new_half
                    && speed >= 120.0
                    && !stealth_quiet
                    && !tactical_walk_quiet
                {
                    if new_water_level >= 1 {
                        events.push(GameplayEvent::Footstep {
                            player_id,
                            kind: FootstepKind::Wade,
                        });
                    } else if is_robotic_player_model(&p.player_model) {
                        events.push(GameplayEvent::Footstep {
                            player_id,
                            kind: FootstepKind::RobotMetal,
                        });
                    } else if let Some(sounds) = map.ground_surface_sounds(p.feet_pos) {
                        events.push(GameplayEvent::Footstep {
                            player_id,
                            kind: FootstepKind::Surface([
                                sounds.footsteps[0].clone(),
                                sounds.footsteps[1].clone(),
                            ]),
                        });
                    } else if let Some(mat) = map.ground_surface_material(p.feet_pos) {
                        let _ = SurfaceMaterial::Metal;
                        events.push(GameplayEvent::Footstep {
                            player_id,
                            kind: FootstepKind::Material(mat.footstep_sounds()),
                        });
                    }
                }
            }
        }

        if p.health > 0 && p.teleport_cooldown <= 0.0 {
            if let Some(tp) = map.check_teleport(p.feet_pos) {
                let old_pos = p.feet_pos;
                p.feet_pos = tp.dest_origin;
                p.on_ground = false;
                if let Some(max_spd) = tp.max_speed.filter(|&s| s > 0.0) {
                    let cur_spd = (p.velocity[0] * p.velocity[0]
                        + p.velocity[1] * p.velocity[1]
                        + p.velocity[2] * p.velocity[2])
                        .sqrt()
                        .min(max_spd);
                    let dyaw = tp.dest_yaw.to_radians();
                    p.velocity = [dyaw.cos() * cur_spd, dyaw.sin() * cur_spd, 0.0];
                } else {
                    p.velocity = [0.0; 3];
                }
                p.teleport_cooldown = 0.25;
                events.push(GameplayEvent::PlayerTeleported {
                    player_id,
                    from: old_pos,
                    to: tp.dest_origin,
                    dest_yaw_deg: tp.dest_yaw,
                });
                events.push(GameplayEvent::CameraSnap {
                    player_id,
                    yaw_deg: tp.dest_yaw - 90.0,
                    pitch_deg: None,
                    reset_origin_spring: true,
                    clear_attack_input: false,
                });
            }
        }

        if p.health > 0 && let Some(jp) = map.check_jumppad(p.feet_pos) {
            if jp.continuous_push {
                let blend = (dt * 6.0).min(1.0);
                for i in 0..3 {
                    p.velocity[i] += (jp.velocity[i] - p.velocity[i]) * blend;
                }
                p.on_ground = false;
            } else if p.jumppad_cooldown <= 0.0 {
                p.velocity = jp.velocity;
                p.on_ground = false;
                p.jumppad_cooldown = 0.15;
                events.push(GameplayEvent::JumppadLaunched {
                    player_id,
                    pos: p.feet_pos,
                });
            }
        }

        if !p.god && p.health > 0 && rotator_damage > 0 {
            let absorbed =
                apply_armor_absorption(rotator_damage, &mut p.armor, rules.tactical_mode, 0);
            let take = (rotator_damage - absorbed).max(0);
            if take > 0 {
                apply_body_group_damage(
                    &mut p.body_group_damage,
                    &mut p.body_group_levels,
                    take as f32,
                    None,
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
                    map,
                    player_id,
                    p,
                    cam_yaw,
                    false,
                    "MOD12",
                    b"Crushed by rotating machinery.",
                    None,
                    events,
                );
            } else {
                let is_robot = is_robotic_player_model(&p.player_model);
                events.push(GameplayEvent::PlayerDamaged {
                    player_id,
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
        (p.feet_pos, rotator_damage)
    };
    let _ = rotator_damage;

    let (aim, _, _) = camera_axes(cam_yaw, cam_pitch);
    let (feet, health, active_weapon, notarget) = {
        let p = match_state.players.get(player_id).unwrap();
        (p.feet_pos, p.health, p.active_weapon, p.notarget)
    };
    let _ = door_sounds;
    let mut eye = feet;
    eye[2] += PLAYER_EYE_HEIGHT;
    let aimed_bot = map.target_bot_under_crosshair(eye, aim, 1600.0);
    let bot_attacks = map.step_bots_with_player_aim(
        feet,
        health.max(0) as f32,
        team_game,
        match_state.bot_skill == 3,
        dt,
        match_state.ctf.as_ref(),
        &match_state.weapon_rules,
        &match_state.projectiles,
        (health > 0).then_some((active_weapon, aimed_bot)),
        notarget,
        match_elapsed + dt,
    );
    bot_events::process_bot_attacks_and_pickups(
        map,
        match_state,
        player_id,
        bot_attacks,
        cmd,
        dt,
        cfg,
        events,
    );
    let mut alive_before_player_fire = combat_weapons::step_combat_and_player_fire(
        map,
        match_state,
        player_id,
        cmd,
        dt,
        cfg,
        events,
    );
    projectiles_explosions::step_projectiles_and_explosions(
        map,
        match_state,
        player_id,
        cmd,
        dt,
        cfg,
        &mut alive_before_player_fire,
        events,
    );

    let p = match_state.players.get_mut(player_id).unwrap();
    for (was_alive, bot) in alive_before_player_fire.into_iter().zip(&map.bots) {
        if was_alive && bot.health <= 0 {
            let delta = player_frag_delta(team_game, bot.roster.option(b"t"));
            p.frags = p.frags.saturating_add(delta);
            let victim_name = bot.roster.option(b"n").unwrap_or(&bot.roster.logic).to_vec();
            events.push(GameplayEvent::ScoreChanged {
                actor: ActorId::Player(player_id),
                delta,
                new_frags: p.frags,
                reason: ScoreChangeReason::PlayerFrag { victim_name },
            });
        }
    }
    let player_feet = p.feet_pos;
    let player_alive = p.health > 0;
    let player_deaths = p.deaths;
    let player_frags = p.frags;

    if let Some(ctf) = &mut match_state.ctf {
        let mut actors = vec![Actor {
            id: 0,
            team: Team::Blue,
            position: player_feet,
            alive: player_alive,
            deaths: player_deaths,
        }];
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
    if match_state.task_type.eq_ignore_ascii_case("Team") {
        let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
        let (blue, red) = preview_team_scores(player_frags, &bots);
        for path in match_state
            .team_score_audio
            .step([blue, red], match_state.score_limit, false, dt)
        {
            events.push(GameplayEvent::AnnouncerSound { path });
        }
    } else if let Some(ctf) = &match_state.ctf {
        for path in match_state
            .team_score_audio
            .step(ctf.captures, match_state.score_limit, true, dt)
        {
            events.push(GameplayEvent::AnnouncerSound { path });
        }
    } else if match_state.task_type.eq_ignore_ascii_case("Deathmatch")
        || match_state.task_type.eq_ignore_ascii_case("DM")
    {
        for path in match_state.deathmatch_score_audio.step(
            player_frags,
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
            events.push(GameplayEvent::BotVoice { pos: source, model, voice: cue });
        }
    }
    for (pos, is_robot) in map.take_gibbed_corpses() {
        map.entity_slots.gib_event();
        events.push(GameplayEvent::CorpseGibbed { pos, is_robot });
    }
}

impl Sdl3Window {
    pub(super) fn update_player_movement(&mut self, dt: f32) {
        if self.active_map.is_none() || self.console_open {
            self.sfx.stop_door_loop();
            if let Some(sess) = &mut self.game_session {
                let p = sess.local_player_mut();
                if p.weapon_fire_animation.is_some_and(|(weapon, _)| matches!(weapon, 1 | 6 | 7))
                {
                    p.weapon_fire_animation = None;
                }
                p.elektra_release_elapsed = None;
                p.machinegun_release_elapsed = None;
                p.hyperblaster_release_elapsed = None;
                p.hyperblaster_events = None;
            }
            return;
        }
        let cmd = self.sample_local_command(dt);
        let cfg = GameplayStepConfig {
            force_respawn_delay: self.force_respawn_delay,
            auto_switch_weapon: self.game_options.auto_switch_weapon,
            sim_time_sec: self.start_time.elapsed().as_secs_f32(),
        };
        let events = if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session)
        {
            step_gameplay(map, &mut sess.match_state, sess.local_player_id, &cmd, dt, cfg)
        } else {
            return;
        };
        self.consume_gameplay_events(events, dt, &cmd);
    }
}
