mod bot_events;
mod combat_weapons;
mod presentation;
mod projectiles_explosions;
#[cfg(test)]
mod tests;

use crate::engine::ctf::{Actor, Team};
use crate::engine::sim::{
    BotVoiceCue, CommandButtons, FootstepKind, GameplayEvent, PlayerCommand, ScoreChangeReason,
    WeaponSelect,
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

/// Transitions the player into the dead state and emits [`GameplayEvent::PlayerDied`].
#[allow(clippy::too_many_arguments)]
pub(super) fn begin_player_death(
    map: &mut LoadedMap,
    sess: &mut ActiveGameSession,
    yaw: f32,
    drowned: bool,
    mod_key: &'static str,
    fallback_msg: &'static [u8],
    attacker_name: Option<Vec<u8>>,
    events: &mut Vec<GameplayEvent>,
) {
    let is_robot = is_robotic_player_model(&sess.player_model);
    sess.deaths = sess.deaths.saturating_add(1);
    map.drop_weapon_at(sess.feet_pos, sess.active_weapon, sess.ammo[sess.active_weapon]);
    sess.death_gibbed = sess.health <= -50;
    if sess.death_gibbed {
        map.entity_slots.gib_event();
    }
    sess.death_raw_health = sess.health;
    sess.health = 0;
    sess.velocity = [0.0; 3];
    sess.weapon_fire_animation = None;
    sess.death_cam = Some(DeathCamera { elapsed: 0.0, yaw });
    events.push(GameplayEvent::PlayerDied {
        pos: sess.feet_pos,
        yaw_deg: yaw,
        gibbed: sess.death_gibbed,
        drowned,
        is_robot,
        deaths: sess.deaths,
        mod_key,
        fallback_msg,
        attacker_name,
    });
}

/// Applies respawn telefrag kills, updates frags, and returns the victim names.
fn apply_player_respawn_telefrags(
    map: &mut LoadedMap,
    sess: &mut ActiveGameSession,
    feet: [f32; 3],
    events: &mut Vec<GameplayEvent>,
) -> Vec<Vec<u8>> {
    let telefrags = map.telefrag_bots_at(feet);
    let mut victims = Vec::with_capacity(telefrags.len());
    if !telefrags.is_empty() {
        let count = telefrags.len();
        sess.frags = sess.frags.saturating_add(count as i32);
        for idx in telefrags {
            let bname = map.bots[idx]
                .roster
                .option(b"n")
                .unwrap_or(&map.bots[idx].roster.logic)
                .to_vec();
            victims.push(bname);
        }
        events.push(GameplayEvent::ScoreChanged {
            delta: count as i32,
            new_frags: sess.frags,
            reason: ScoreChangeReason::Telefrag { count },
        });
    }
    victims
}

/// Emits [`GameplayEvent::WeaponEmpty`] and holsters to the highest-priority usable weapon.
fn trigger_empty_weapon_switch(
    sess: &mut ActiveGameSession,
    widx: usize,
    frame_time: f32,
    events: &mut Vec<GameplayEvent>,
) {
    if matches!(sess.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
        return;
    }
    events.push(GameplayEvent::WeaponEmpty { weapon_idx: widx });
    if let Some(next_w) = best_available_weapon_on_empty(
        &sess.owned_weapons,
        &sess.ammo,
        widx,
        &sess.weapon_rules,
    ) {
        if request_weapon_switch(sess, next_w, frame_time) {
            events.push(GameplayEvent::WeaponSwitchStarted { target: next_w });
        } else {
            sess.fire_cooldown = 0.25;
        }
    } else {
        sess.fire_cooldown = 0.25;
    }
}

/// Pure, command-driven gameplay simulation step. Never reads `Sdl3Window`, `SfxPlayer`,
/// OpenGL, or wall-clock timers. Gameplay consequences always apply even if the caller
/// discards the returned events.
pub(super) fn step_gameplay(
    map: &mut LoadedMap,
    sess: &mut ActiveGameSession,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: GameplayStepConfig,
) -> Vec<GameplayEvent> {
    let mut events = Vec::new();
    step_player_and_bots_core(map, sess, cmd, dt, cfg, &mut events);

    // A death camera or noclip can finish the movement step early. The
    // match clock and the team's scheduled think must still advance.
    sess.match_elapsed += dt;
    if sess.health <= 0 {
        sess.zoom = Default::default();
    } else {
        sess.zoom.advance(dt);
    }
    if sess.task_type.eq_ignore_ascii_case("Domination") {
        let can_touch = sess.health > 0 && sess.death_cam.is_none() && !sess.noclip;
        if map.step_domination(sess.feet_pos, can_touch, dt) {
            events.push(GameplayEvent::DominationCaptured);
        }
        if let Some(event) = sess.team_score_audio.delayed_lead.step(map.dom_scores, dt) {
            events.push(GameplayEvent::AnnouncerSound { path: event.sound(Team::Blue) });
        }
    }
    events
}

fn step_player_and_bots_core(
    map: &mut LoadedMap,
    sess: &mut ActiveGameSession,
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

    // Apply discrete command actions (weapon selection and medipack use) once per tick.
    if sess.briefing_text.is_none() && sess.death_cam.is_none() {
        if let Some(sel) = cmd.weapon_select {
            let ft = map.view_weapon_frame_time(sess.active_weapon);
            let target = match sel {
                WeaponSelect::Slot(slot) => Some(usize::from(slot)),
                WeaponSelect::Cycle(delta) => {
                    let forward = delta > 0;
                    let steps = delta.unsigned_abs() as usize;
                    let mut cur = sess.active_weapon;
                    let mut picked = None;
                    for _ in 0..steps {
                        if let Some(next) = cycle_owned_weapon_with_ammo(
                            &sess.owned_weapons,
                            &sess.ammo,
                            cur,
                            forward,
                            &sess.weapon_rules,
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
            if let Some(target) = target && request_weapon_switch(sess, target, ft) {
                events.push(GameplayEvent::WeaponSwitchStarted { target });
            }
        }
        if cmd.was_pressed(CommandButtons::USE_MEDIPACK) && sess.medipacks > 0 && sess.health > 0 {
            sess.medipacks -= 1;
            apply_medipack_tactical_healing(
                &mut sess.health,
                100,
                &mut sess.tactical_organ_damage,
                &mut sess.tactical_bleed,
                &sess.weapon_rules,
            );
            events.push(GameplayEvent::MedipackUsed);
        }
    }

    if sess.briefing_text.is_some() {
        events.push(GameplayEvent::StopDoorLoop);
        // OG `PlayerThink` (0x10118760): while `g_nLevel_freeze_players != 0`,
        // `BUTTON_ATTACK | BUTTON_JUMP` toggles `nIntermission_ready`, which
        // `GameRulesUpdateMatchStateAndLimits` (0x100516a0) turns into
        // `PM_NORMAL`, msg `0x16` ("", 0), respawn reset, and `coment/fight.wav`.
        let dismiss = cmd.is_active(CommandButtons::DISMISS_BRIEFING) || attack_active || jump_active;
        if dismiss {
            sess.briefing_text = None;
            sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
            let feet = map.spawn_pos;
            sess.feet_pos = feet;
            sess.velocity = [0.0; 3];
            sess.on_ground = false;
            sess.fire_cooldown = 0.2;
            events.push(GameplayEvent::BriefingDismissed { spawn_pos: feet });
            events.push(GameplayEvent::CameraSnap {
                yaw_deg: map.spawn_yaw - 90.0,
                pitch_deg: Some(0.0),
                reset_origin_spring: false,
                clear_attack_input: true,
            });
            return;
        }
        // `PM_SPECTATOR` free-fly (`PlayerSpectatorOrNoclipMove` 0x10120ac0).
        let speed = if sprint { 900.0 } else { 360.0 } * dt;
        let (fwd, right, _) = camera_axes(cam_yaw, cam_pitch);
        let mut eye = [
            sess.feet_pos[0],
            sess.feet_pos[1],
            sess.feet_pos[2] + PLAYER_EYE_HEIGHT,
        ];
        for i in 0..3 {
            eye[i] += (fwd[i] * cmd.forward_move + right[i] * cmd.side_move) * speed;
        }
        eye[2] += cmd.up_move * speed;
        sess.feet_pos = [eye[0], eye[1], eye[2] - PLAYER_EYE_HEIGHT];
        return;
    }

    if sess.noclip && sess.death_cam.is_none() {
        events.push(GameplayEvent::StopDoorLoop);
        let speed = if sprint { 900.0 } else { 360.0 } * dt;
        let (fwd, right, _) = camera_axes(cam_yaw, cam_pitch);
        let mut eye = [
            sess.feet_pos[0],
            sess.feet_pos[1],
            sess.feet_pos[2] + PLAYER_EYE_HEIGHT,
        ];
        for i in 0..3 {
            eye[i] += (fwd[i] * cmd.forward_move + right[i] * cmd.side_move) * speed;
        }
        eye[2] += cmd.up_move * speed;
        sess.feet_pos = [eye[0], eye[1], eye[2] - PLAYER_EYE_HEIGHT];
        return;
    }

    if let Some(cam) = &mut sess.death_cam {
        if cam.advance(dt, attack_active, cfg.force_respawn_delay) {
            if !sess.death_gibbed {
                let is_robot = is_robotic_player_model(&sess.player_model);
                map.spawn_player_corpse_with_state(
                    sess.feet_pos,
                    sess.velocity,
                    sess.on_ground,
                    cam_yaw,
                    cfg.sim_time_sec,
                    cam.elapsed as f32,
                    (sess.deaths as usize % 6) as u8,
                    sess.death_raw_health,
                    is_robot,
                    sess.body_group_levels,
                    sess.active_weapon,
                );
            }
            let (feet, yaw) = map.select_player_respawn(is_team_game(&sess.task_type));
            let telefrag_victims = apply_player_respawn_telefrags(map, sess, feet, events);
            sess.feet_pos = feet;
            sess.velocity = [0.0; 3];
            sess.on_ground = false;
            sess.health = 100;
            sess.armor = 0;
            sess.reset_death_loadout();
            events.push(GameplayEvent::PlayerRespawned { feet, yaw_deg: yaw, telefrag_victims });
            events.push(GameplayEvent::CameraSnap {
                yaw_deg: yaw - 90.0,
                pitch_deg: Some(0.0),
                reset_origin_spring: false,
                clear_attack_input: false,
            });
            return;
        }
    }

    let mut wish = cmd.wish_xy();
    let has_wish_input = wish[0].abs() > 0.0 || wish[1].abs() > 0.0;

    // PMF_RESPAWNED (101225d0) clears only after both buttons are up.
    if !jump_active && !attack_active {
        sess.respawn_input_locked = false;
    }
    if sess.death_cam.is_some() {
        wish = [0.0; 2];
    }
    let jump = jump_active && !sess.respawn_input_locked && sess.health > 0;

    let door_sounds = map.step_brush_frame(
        &mut sess.feet_pos,
        &mut sess.velocity,
        1.1 + sess.match_elapsed + dt,
        dt,
    );
    let rotator_damage = map.step_rotators(&mut sess.feet_pos, dt).max(door_sounds.crush_damage);
    map.step_breakables(dt);
    events.push(GameplayEvent::DoorAudio {
        started: door_sounds.started,
        moving: door_sounds.moving,
        stopped: door_sounds.stopped,
        one_shots: door_sounds.one_shots,
        active_loops: door_sounds.active_loops,
    });

    let was_on_ground = sess.on_ground;
    let pre_step_water_level = map.player_water_level(sess.feet_pos);
    let pre_step_feet = sess.feet_pos;
    let pre_step_vel = sess.velocity;
    if sess.fly && sess.health > 0 {
        let (forward, right, _) = camera_axes(cam_yaw, cam_pitch);
        let mut dir: [f32; 3] = std::array::from_fn(|i| {
            cmd.forward_move * forward[i] + cmd.side_move * right[i]
        });
        dir[2] += cmd.up_move;
        let speed = if sprint { 900.0 } else { 360.0 };
        let scale = speed / dir[0].hypot(dir[1]).hypot(dir[2]).max(1.0);
        sess.velocity = dir.map(|v| v * scale);
        sess.on_ground = false;
        map.step_flying_player(&mut sess.feet_pos, &mut sess.velocity, dt);
    } else {
        map.step_player_timed(
            &mut sess.feet_pos,
            &mut sess.velocity,
            &mut sess.on_ground,
            wish,
            jump,
            sprint,
            cam_pitch,
            dt,
            &mut sess.knockback_time,
            &mut sess.landing_time,
        );
    }

    if !sess.fly && jump && was_on_ground && !sess.on_ground {
        if sess.weapon_rules.tactical_mode && sess.tactical_organ_damage[2] > 0 {
            sess.velocity[2] = tactical_jump_speed(
                sess.velocity[2],
                sess.tactical_organ_damage[2],
                &sess.weapon_rules,
            );
        }
        // OG CheckPlayerJumpInput (0x10120580) handles waterlevel >= 2 and does not
        // emit move event 0x44 (jump.wav), unlike PlayerTryGroundJump (0x101204d0).
        if pre_step_water_level < 2 {
            events.push(GameplayEvent::PlayerJumped { pos: sess.feet_pos });
        }
    }

    if sess.health > 0 && !was_on_ground && sess.on_ground {
        let (ground_normal, ground_flags, ground_mat) = map.ground_surface_info(sess.feet_pos);
        // ComputePlayerCrashLandDamage (0x10121b00) -> event 0x35
        if let Some(fall_speed) = compute_fall_impact_speed(
            pre_step_feet[2],
            sess.feet_pos[2],
            pre_step_vel,
            map.gravity(),
            crouching,
            sess.water_level,
            ground_normal,
            ground_flags,
        ) {
            let tactical_kick = (sess.weapon_rules.tactical_mode && fall_speed > 300.0).then(|| {
                let k = ((fall_speed.min(1200.0) - 300.0) * 0.003 + 0.05) * 0.6;
                let sign = if (pre_step_feet[0] + pre_step_feet[1]).sin() >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                (-3.2 * k * sign, k * sign)
            });
            let fall_dmg =
                calculate_fall_damage_from_speed(fall_speed, sess.weapon_rules.tactical_mode);
            let ground_jump_sound = map
                .ground_surface_sounds(sess.feet_pos)
                .map(|s| s.jump.clone())
                .or_else(|| ground_mat.map(|m| m.jump_sound().to_string()));
            events.push(GameplayEvent::PlayerLanded {
                pos: sess.feet_pos,
                fall_speed,
                fall_damage: fall_dmg,
                tactical_kick,
                ground_jump_sound,
            });
            if fall_dmg > 1.0 && !sess.god && !sess.noclip && sess.death_cam.is_none() {
                // Armor is bypassed (DAMAGE_NO_ARMOR = 0x02).
                // In Tactical mode, hit_location == 2 (legs) halves health damage and logs pre-halved organ damage.
                let take = if sess.weapon_rules.tactical_mode {
                    let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    sess.tactical_organ_damage[2] =
                        (f32::from(sess.tactical_organ_damage[2]) + fall_dmg).min(max_dmg) as i16;
                    fall_dmg * 0.5
                } else {
                    fall_dmg
                };
                let apply_dmg = take.round() as i32;
                if apply_dmg > 0 {
                    apply_body_group_damage(
                        &mut sess.body_group_damage,
                        &mut sess.body_group_levels,
                        apply_dmg as f32,
                        None,
                    );
                    sess.health -= apply_dmg;
                    if sess.health <= 0 {
                        sess.frags = sess.frags.saturating_sub(1);
                        sess.hurt_cooldown = 0.5;
                        begin_player_death(
                            map,
                            sess,
                            cam_yaw,
                            false,
                            "MOD18",
                            b"Fell to death.",
                            None,
                            events,
                        );
                    } else if apply_dmg > 1 {
                        let is_robot = is_robotic_player_model(&sess.player_model);
                        events.push(GameplayEvent::PlayerDamaged {
                            damage: apply_dmg,
                            remaining_health: sess.health,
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

    sess.hurt_cooldown = (sess.hurt_cooldown - dt).max(0.0);
    sess.teleport_cooldown = (sess.teleport_cooldown - dt).max(0.0);
    sess.jumppad_cooldown = (sess.jumppad_cooldown - dt).max(0.0);

    let new_water_level = map.player_water_level(sess.feet_pos);
    let old_water_level = sess.water_level;
    if old_water_level != new_water_level {
        events.push(GameplayEvent::WaterLevelChanged {
            old_level: old_water_level,
            new_level: new_water_level,
        });
    }
    sess.water_level = new_water_level;

    let stealth_quiet = sess.weapon_rules.tactical_mode && crouching;
    if map.player_on_ladder(sess.feet_pos) {
        if wish[0].abs() > 0.05 || wish[1].abs() > 0.05 || sess.velocity[2].abs() > 40.0 {
            events.push(GameplayEvent::Footstep { kind: FootstepKind::Ladder });
        }
    } else if sess.on_ground {
        let speed = sess.velocity[0].hypot(sess.velocity[1]);
        if !has_wish_input {
            if speed < 5.0 {
                sess.bob_cycle = 0.0;
            }
        } else {
            let prev_half = (sess.bob_cycle * 2.0).floor() as u32 & 1;
            // UpdatePlayerSpeedAndBobCycle (10122380), in cycle units/ms.
            let rate = if crouching { 0.5 } else if sprint { 0.4 } else { 0.3 };
            sess.bob_cycle = (sess.bob_cycle + (dt * 1000. * rate).trunc() / 256.).fract();
            let new_half = (sess.bob_cycle * 2.0).floor() as u32 & 1;
            let tactical_walk_quiet = sess.weapon_rules.tactical_mode && speed < 190.0;
            if prev_half != new_half && speed >= 120.0 && !stealth_quiet && !tactical_walk_quiet {
                if new_water_level >= 1 {
                    events.push(GameplayEvent::Footstep { kind: FootstepKind::Wade });
                } else if is_robotic_player_model(&sess.player_model) {
                    events.push(GameplayEvent::Footstep { kind: FootstepKind::RobotMetal });
                } else if let Some(sounds) = map.ground_surface_sounds(sess.feet_pos) {
                    events.push(GameplayEvent::Footstep {
                        kind: FootstepKind::Surface([
                            sounds.footsteps[0].clone(),
                            sounds.footsteps[1].clone(),
                        ]),
                    });
                } else if let Some(mat) = map.ground_surface_material(sess.feet_pos) {
                    let _ = SurfaceMaterial::Metal;
                    events.push(GameplayEvent::Footstep {
                        kind: FootstepKind::Material(mat.footstep_sounds()),
                    });
                }
            }
        }
    }

    if sess.health > 0 && sess.teleport_cooldown <= 0.0 {
        if let Some(tp) = map.check_teleport(sess.feet_pos) {
            let old_pos = sess.feet_pos;
            sess.feet_pos = tp.dest_origin;
            sess.on_ground = false;
            if let Some(max_spd) = tp.max_speed.filter(|&s| s > 0.0) {
                let cur_spd = (sess.velocity[0] * sess.velocity[0]
                    + sess.velocity[1] * sess.velocity[1]
                    + sess.velocity[2] * sess.velocity[2])
                    .sqrt()
                    .min(max_spd);
                let dyaw = tp.dest_yaw.to_radians();
                sess.velocity = [dyaw.cos() * cur_spd, dyaw.sin() * cur_spd, 0.0];
            } else {
                sess.velocity = [0.0; 3];
            }
            sess.teleport_cooldown = 0.25;
            events.push(GameplayEvent::PlayerTeleported {
                from: old_pos,
                to: tp.dest_origin,
                dest_yaw_deg: tp.dest_yaw,
            });
            events.push(GameplayEvent::CameraSnap {
                yaw_deg: tp.dest_yaw - 90.0,
                pitch_deg: None,
                reset_origin_spring: true,
                clear_attack_input: false,
            });
        }
    }

    if sess.health > 0 && let Some(jp) = map.check_jumppad(sess.feet_pos) {
        if jp.continuous_push {
            let blend = (dt * 6.0).min(1.0);
            for i in 0..3 {
                sess.velocity[i] += (jp.velocity[i] - sess.velocity[i]) * blend;
            }
            sess.on_ground = false;
        } else if sess.jumppad_cooldown <= 0.0 {
            sess.velocity = jp.velocity;
            sess.on_ground = false;
            sess.jumppad_cooldown = 0.15;
            events.push(GameplayEvent::JumppadLaunched { pos: sess.feet_pos });
        }
    }

    let team_game = is_team_game(&sess.task_type);
    if !sess.god && sess.health > 0 && rotator_damage > 0 {
        let absorbed = apply_armor_absorption(
            rotator_damage,
            &mut sess.armor,
            sess.weapon_rules.tactical_mode,
            0,
        );
        let take = (rotator_damage - absorbed).max(0);
        if take > 0 {
            apply_body_group_damage(
                &mut sess.body_group_damage,
                &mut sess.body_group_levels,
                take as f32,
                None,
            );
        }
        if sess.weapon_rules.tactical_mode && take > 0 {
            let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
            sess.tactical_organ_damage[0] =
                (f32::from(sess.tactical_organ_damage[0]) + take as f32).min(max_dmg) as i16;
        }
        sess.health -= take;
        if sess.health <= 0 {
            sess.frags = sess.frags.saturating_sub(1);
            begin_player_death(
                map,
                sess,
                cam_yaw,
                false,
                "MOD12",
                b"Crushed by rotating machinery.",
                None,
                events,
            );
        } else {
            let is_robot = is_robotic_player_model(&sess.player_model);
            events.push(GameplayEvent::PlayerDamaged {
                damage: take,
                remaining_health: sess.health,
                hit_pos: None,
                hit_dir: None,
                directional_kick: None,
                screen_blood: None,
                drowned: false,
                is_robot,
            });
        }
    }

    let (aim, _, _) = camera_axes(cam_yaw, cam_pitch);
    let mut eye = sess.feet_pos;
    eye[2] += PLAYER_EYE_HEIGHT;
    let aimed_bot = map.target_bot_under_crosshair(eye, aim, 1600.0);
    let bot_attacks = map.step_bots_with_player_aim(
        sess.feet_pos,
        sess.health.max(0) as f32,
        team_game,
        sess.bot_skill == 3,
        dt,
        sess.ctf.as_ref(),
        &sess.weapon_rules,
        &sess.projectiles,
        (sess.health > 0).then_some((sess.active_weapon, aimed_bot)),
        sess.notarget,
        sess.match_elapsed + dt,
    );
    bot_events::process_bot_attacks_and_pickups(map, sess, bot_attacks, cmd, dt, cfg, events);
    let mut alive_before_player_fire =
        combat_weapons::step_combat_and_player_fire(map, sess, cmd, dt, cfg, events);
    projectiles_explosions::step_projectiles_and_explosions(
        map,
        sess,
        cmd,
        dt,
        cfg,
        &mut alive_before_player_fire,
        events,
    );

    for (was_alive, bot) in alive_before_player_fire.into_iter().zip(&map.bots) {
        if was_alive && bot.health <= 0 {
            let delta = player_frag_delta(team_game, bot.roster.option(b"t"));
            sess.frags = sess.frags.saturating_add(delta);
            let victim_name = bot.roster.option(b"n").unwrap_or(&bot.roster.logic).to_vec();
            events.push(GameplayEvent::ScoreChanged {
                delta,
                new_frags: sess.frags,
                reason: ScoreChangeReason::PlayerFrag { victim_name },
            });
        }
    }

    if let Some(ctf) = &mut sess.ctf {
        let mut actors = vec![Actor {
            id: 0,
            team: Team::Blue,
            position: sess.feet_pos,
            alive: sess.health > 0,
            deaths: sess.deaths,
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
    if sess.task_type.eq_ignore_ascii_case("Team") {
        let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
        let (blue, red) = preview_team_scores(sess.frags, &bots);
        for path in sess.team_score_audio.step([blue, red], sess.score_limit, false, dt) {
            events.push(GameplayEvent::AnnouncerSound { path });
        }
    } else if let Some(ctf) = &sess.ctf {
        for path in sess.team_score_audio.step(ctf.captures, sess.score_limit, true, dt) {
            events.push(GameplayEvent::AnnouncerSound { path });
        }
    } else if sess.task_type.eq_ignore_ascii_case("Deathmatch")
        || sess.task_type.eq_ignore_ascii_case("DM")
    {
        for path in sess.deathmatch_score_audio.step(
            sess.frags,
            map.bots.iter().map(|bot| bot.frags),
            sess.score_limit,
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
                if sess.weapon_fire_animation.is_some_and(|(weapon, _)| matches!(weapon, 1 | 6 | 7))
                {
                    sess.weapon_fire_animation = None;
                }
                sess.elektra_release_elapsed = None;
                sess.machinegun_release_elapsed = None;
                sess.hyperblaster_release_elapsed = None;
                sess.hyperblaster_events = None;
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
            step_gameplay(map, sess, &cmd, dt, cfg)
        } else {
            return;
        };
        self.consume_gameplay_events(events, dt, &cmd);
    }
}
