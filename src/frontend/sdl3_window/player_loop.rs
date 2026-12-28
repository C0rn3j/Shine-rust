mod bot_events;
mod combat_weapons;
mod projectiles_explosions;

use super::session::*;
use super::*;
use crate::frontend::map_view::camera_axes;

pub(super) fn begin_player_death(
    map: &mut crate::frontend::map_view::LoadedMap,
    sess: &mut ActiveGameSession,
    sfx: &mut SfxPlayer,
    options: &GameOptionsSettings,
    yaw: f32,
    drowned: bool,
) {
    let robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
    sess.deaths = sess.deaths.saturating_add(1);
    map.drop_weapon_at(sess.feet_pos, sess.active_weapon, sess.ammo[sess.active_weapon]);
    sess.death_gibbed = sess.health <= -50;
    if sess.death_gibbed { map.entity_slots.gib_event(); }
    if options.show_blood && sess.death_gibbed && options.gibs {
        map.spawn_player_gibs_ex(sess.feet_pos, robot);
        let [x, y, z] = sess.feet_pos;
        map.splatter_blood_nearby([x, y, z + 24.0], [0.0, 0.0, -1.0], robot);
    } else if options.show_blood && !drowned {
        map.spawn_blood_flow(sess.feet_pos, robot);
    }
    if drowned {
        sfx.play_player_model_sound(&sess.player_model, "drown.wav", 1.0);
    } else {
        play_player_death_sound(sfx, sess);
    }
    sess.death_raw_health = sess.health;
    sess.health = 0;
    sess.velocity = [0.0; 3];
    sess.weapon_fire_animation = None;
    sess.death_cam = Some(DeathCamera { elapsed: 0.0, yaw });
}

/// Applies respawn telefrag kills and emits localized `MOD16` HUD feed entries.
fn apply_player_respawn_telefrags(
    map: &mut crate::frontend::map_view::LoadedMap,
    sess: &mut ActiveGameSession,
    loc: &LocalizationTable,
    hud_feed: &mut Vec<(Vec<u8>, f32)>,
    centertime: f32,
    feet: [f32; 3],
) {
    map.spawn_player_burst(feet);
    let telefrags = map.telefrag_bots_at(feet);
    if !telefrags.is_empty() {
        sess.frags = sess.frags.saturating_add(telefrags.len() as i32);
        let mod_txt = loc.get_or("MOD16", b"was telefragged");
        for idx in telefrags {
            let bname = map.bots[idx].roster.option(b"n").unwrap_or(&map.bots[idx].roster.logic);
            hud_feed.push((concat_bytes(&[bname, b" ", mod_txt]), centertime));
            if hud_feed.len() > 4 {
                hud_feed.remove(0);
            }
        }
    }
}

/// Plays `weapon/noammo.wav` and holsters to the highest-priority usable weapon.
fn trigger_empty_weapon_switch(
    sess: &mut ActiveGameSession,
    sfx: &mut SfxPlayer,
    widx: usize,
    frame_time: f32,
) {
    if matches!(sess.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
        return;
    }
    sfx.play("weapon/noammo.wav");
    if let Some(next_w) = best_available_weapon_on_empty(
        &sess.owned_weapons,
        &sess.ammo,
        widx,
        &sess.weapon_rules,
    ) {
        if !request_weapon_switch(sess, next_w, frame_time) {
            sess.fire_cooldown = 0.25;
        }
    } else {
        sess.fire_cooldown = 0.25;
    }
}

impl Sdl3Window {
    pub(super) fn update_player_movement(&mut self, dt: f32) {
        if self.active_map.is_none() || self.console_open {
            self.sfx.stop_door_loop();
            if let Some(sess) = &mut self.game_session {
                if sess.weapon_fire_animation.is_some_and(|(weapon, _)| matches!(weapon, 1 | 6 | 7)) {
                    sess.weapon_fire_animation = None;
                }
                sess.elektra_release_elapsed = None;
                sess.machinegun_release_elapsed = None;
                sess.hyperblaster_release_elapsed = None;
                sess.hyperblaster_events = None;
            }
            return;
        }
        self.step_player_and_bots(dt);
        // A death camera or noclip can finish the movement step early. The
        // match clock and the team's scheduled think must still advance.
        if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
            sess.match_elapsed += dt;
            if sess.health <= 0 {
                sess.zoom = Default::default();
            } else {
                sess.zoom.advance(dt);
            }
            if sess.task_type.eq_ignore_ascii_case("Domination") {
                let can_touch = sess.health > 0 && sess.death_cam.is_none() && !sess.noclip;
                if map.step_domination(sess.feet_pos, can_touch, dt) {
                    self.sfx.play_with_gain("teamplay/flagcapture.wav", 0.8);
                }
                if let Some(event) = sess.team_score_audio.delayed_lead.step(map.dom_scores, dt) {
                    self.sfx.play(event.sound(crate::engine::ctf::Team::Blue));
                }
            }
        }
    }

    fn step_player_and_bots(&mut self, dt: f32) {
        let turn_speed = 90.0f32 * dt;
        if self.keys_held.contains(&SDLK_LEFT) {
            self.cam_yaw = (self.cam_yaw + turn_speed) % 360.0;
        }
        if self.keys_held.contains(&SDLK_RIGHT) {
            self.cam_yaw = (self.cam_yaw - turn_speed) % 360.0;
        }
        if self.keys_held.contains(&SDLK_UP) {
            self.cam_pitch = (self.cam_pitch - turn_speed).clamp(-89.0, 89.0);
        }
        if self.keys_held.contains(&SDLK_DOWN) {
            self.cam_pitch = (self.cam_pitch + turn_speed).clamp(-89.0, 89.0);
        }

        let shift_held = self.keys_held.contains(&SDLK_LSHIFT) || self.keys_held.contains(&SDLK_RSHIFT);
        let sprint = self.game_options.always_run ^ shift_held;
        let yaw_rad = self.cam_yaw.to_radians();

        if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
            if sess.briefing_text.is_some() {
                self.sfx.stop_door_loop();
                // OG `PlayerThink` (0x10118760): while `g_nLevel_freeze_players != 0`,
                // `BUTTON_ATTACK | BUTTON_JUMP` toggles `nIntermission_ready`, which
                // `GameRulesUpdateMatchStateAndLimits` (0x100516a0) turns into
                // `PM_NORMAL`, msg `0x16` ("", 0), respawn reset, and `coment/fight.wav`.
                let dismiss = self.mouse_left_held
                    || self.keys_held.contains(&SDLK_SPACE)
                    || self.keys_held.contains(&self.controls_settings.keys[4]);
                if dismiss {
                    sess.briefing_text = None;
                    sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
                    self.mouse_left_held = false;
                    let feet = map.spawn_pos;
                    map.spawn_player_burst(feet);
                    sess.feet_pos = feet;
                    sess.velocity = [0.0; 3];
                    sess.on_ground = false;
                    sess.fire_cooldown = 0.2;
                    self.cam_pos = [
                        feet[0],
                        feet[1],
                        feet[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                    ];
                    self.cam_yaw = map.spawn_yaw - 90.0;
                    self.cam_pitch = 0.0;
                    self.sfx.play_variant(&["coment/fight.wav", "coment/start.wav", "coment/gamebegin.wav"]);
                    return;
                }
                // `PM_SPECTATOR` free-fly (`PlayerSpectatorOrNoclipMove` 0x10120ac0).
                let speed = if sprint { 900.0 } else { 360.0 } * dt;
                let (fwd, right, _) = camera_axes(self.cam_yaw, self.cam_pitch);
                if self.keys_held.contains(&self.controls_settings.keys[0]) {
                    for i in 0..3 { self.cam_pos[i] += fwd[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[1]) {
                    for i in 0..3 { self.cam_pos[i] -= fwd[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[3]) {
                    for i in 0..3 { self.cam_pos[i] += right[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[2]) {
                    for i in 0..3 { self.cam_pos[i] -= right[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[4]) {
                    self.cam_pos[2] += speed;
                }
                if self.keys_held.contains(&self.controls_settings.keys[5]) {
                    self.cam_pos[2] -= speed;
                }
                sess.feet_pos = [
                    self.cam_pos[0],
                    self.cam_pos[1],
                    self.cam_pos[2] - crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                ];
                return;
            }
            if sess.noclip && sess.death_cam.is_none() {
                self.sfx.stop_door_loop();
                let speed = if sprint { 900.0 } else { 360.0 } * dt;
                let (fwd, right, _) = camera_axes(self.cam_yaw, self.cam_pitch);
                if self.keys_held.contains(&self.controls_settings.keys[0]) {
                    for i in 0..3 { self.cam_pos[i] += fwd[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[1]) {
                    for i in 0..3 { self.cam_pos[i] -= fwd[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[3]) {
                    for i in 0..3 { self.cam_pos[i] += right[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[2]) {
                    for i in 0..3 { self.cam_pos[i] -= right[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[4]) {
                    self.cam_pos[2] += speed;
                }
                if self.keys_held.contains(&self.controls_settings.keys[5]) {
                    self.cam_pos[2] -= speed;
                }
                sess.feet_pos = [
                    self.cam_pos[0],
                    self.cam_pos[1],
                    self.cam_pos[2] - crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                ];
                return;
            }

            if let Some(cam) = &mut sess.death_cam {
                if cam.advance(dt, self.mouse_left_held, self.force_respawn_delay) {
                    if !sess.death_gibbed {
                        let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
                        map.spawn_player_corpse_with_state(
                            sess.feet_pos,
                            sess.velocity,
                            sess.on_ground,
                            self.cam_yaw,
                            self.start_time.elapsed().as_secs_f32(),
                            cam.elapsed as f32,
                            (sess.deaths as usize % 6) as u8,
                            sess.death_raw_health,
                            is_robot,
                            sess.body_group_levels,
                            sess.active_weapon,
                        );
                    }
                    let (feet, yaw) = map.select_player_respawn(is_team_game(&sess.task_type));
                    apply_player_respawn_telefrags(map, sess, &self.sub_menu.localization, &mut self.hud_feed, self.scr_centertime, feet);
                    sess.feet_pos = feet;
                    sess.velocity = [0.0; 3];
                    sess.on_ground = false;
                    sess.health = 100;
                    sess.armor = 0;
                    sess.reset_death_loadout();
                    self.cam_yaw = yaw - 90.0;
                    self.cam_pitch = 0.0;
                    self.cam_pos = [feet[0], feet[1], feet[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT];
                    self.sfx.play("misc/spawn.wav");
                    return;
                }
            }
            let fwd_xy = [-yaw_rad.sin(), yaw_rad.cos()];
            let right_xy = [yaw_rad.cos(), yaw_rad.sin()];
            let mut wish = [0.0f32, 0.0f32];
            if self.keys_held.contains(&self.controls_settings.keys[0]) {
                wish[0] += fwd_xy[0];
                wish[1] += fwd_xy[1];
            }
            if self.keys_held.contains(&self.controls_settings.keys[1]) {
                wish[0] -= fwd_xy[0];
                wish[1] -= fwd_xy[1];
            }
            if self.keys_held.contains(&self.controls_settings.keys[3]) {
                wish[0] += right_xy[0];
                wish[1] += right_xy[1];
            }
            if self.keys_held.contains(&self.controls_settings.keys[2]) {
                wish[0] -= right_xy[0];
                wish[1] -= right_xy[1];
            }
            let len = (wish[0] * wish[0] + wish[1] * wish[1]).sqrt();
            if len > 1e-4 {
                wish[0] /= len;
                wish[1] /= len;
            }
            // PMF_RESPAWNED (101225d0) clears only after both buttons are up.
            let jump_held = self.keys_held.contains(&self.controls_settings.keys[4]);
            if !jump_held && !self.mouse_left_held {
                sess.respawn_input_locked = false;
            }
            if sess.death_cam.is_some() {
                wish = [0.0; 2];
            }
            let jump = jump_held && !sess.respawn_input_locked && sess.health > 0;
            let door_sounds = map.step_brush_frame(&mut sess.feet_pos, &mut sess.velocity,
                1.1 + sess.match_elapsed + dt, dt);
            let rotator_damage = map.step_rotators(&mut sess.feet_pos, dt).max(door_sounds.crush_damage);
            map.step_breakables(dt);
            map.step_surface_flares(self.start_time.elapsed().as_secs_f32());
            self.sfx.update_door_sounds(door_sounds);
            let was_on_ground = sess.on_ground;
            let pre_step_water_level = map.player_water_level(sess.feet_pos);
            let pre_step_feet = sess.feet_pos;
            let pre_step_vel = sess.velocity;
            let mut fall_death_msg: Option<Vec<u8>> = None;
            if sess.fly && sess.health > 0 {
                let (forward, right, _) = camera_axes(self.cam_yaw, self.cam_pitch);
                let held = |i: usize| i32::from(self.keys_held.contains(&self.controls_settings.keys[i])) as f32;
                let mut dir: [f32; 3] = std::array::from_fn(|i|
                    (held(0) - held(1)) * forward[i] + (held(3) - held(2)) * right[i]);
                dir[2] += held(4) - held(5);
                let speed = if sprint { 900.0 } else { 360.0 };
                let scale = speed / dir[0].hypot(dir[1]).hypot(dir[2]).max(1.0);
                sess.velocity = dir.map(|v| v * scale);
                sess.on_ground = false;
                map.step_flying_player(&mut sess.feet_pos, &mut sess.velocity, dt);
            } else {
                map.step_player_timed(
                    &mut sess.feet_pos, &mut sess.velocity, &mut sess.on_ground,
                    wish, jump, sprint, self.cam_pitch, dt, &mut sess.knockback_time,
                    &mut sess.landing_time,
                );
            }
            if !sess.fly && jump && was_on_ground && !sess.on_ground {
                if sess.weapon_rules.tactical_mode && sess.tactical_organ_damage[2] > 0 {
                    sess.velocity[2] = crate::frontend::map_view::tactical_jump_speed(
                        sess.velocity[2],
                        sess.tactical_organ_damage[2],
                        &sess.weapon_rules,
                    );
                }
                // OG CheckPlayerJumpInput (0x10120580) handles waterlevel >= 2 and does not
                // emit move event 0x44 (jump.wav), unlike PlayerTryGroundJump (0x101204d0).
                if pre_step_water_level < 2 {
                    self.sfx.play_player_model_sound(&sess.player_model, "jump.wav", 1.0);
                }
            }
            let mut pending_fall = None;
            if sess.health > 0 && !was_on_ground && sess.on_ground {
                let ducked = self.keys_held.contains(&SDLK_C);
                let (ground_normal, ground_flags, ground_mat) = map.ground_surface_info(sess.feet_pos);
                // ComputePlayerCrashLandDamage (0x10121b00) -> event 0x35 -> ServerProcessRecentPlayerEvents (0x1004d5e0)
                // + ClientDispatchSnapshotEvent case 0x35 + ClientApplyInputRecoilJitter (0x1001c770).
                if let Some(fall_speed) = crate::frontend::map_view::compute_fall_impact_speed(
                    pre_step_feet[2],
                    sess.feet_pos[2],
                    pre_step_vel,
                    map.gravity(),
                    ducked,
                    sess.water_level,
                    ground_normal,
                    ground_flags,
                ) {
                    let dip = (fall_speed * -0.01).max(-7.0);
                    pending_fall = Some(fall_speed);
                    let dip_abs = dip.abs();
                    let w_dip = if dip_abs >= 4.5 {
                        (dip - 3.0) * 0.25
                    } else if dip_abs > 1.5 {
                        (dip - 1.5) * 0.125
                    } else {
                        0.0
                    };
                    sess.view_weapon_spring.vel[2] += w_dip;
                    if sess.view_weapon_spring.vel[2] < w_dip {
                        sess.view_weapon_spring.vel[2] = w_dip;
                    }
                    if sess.weapon_rules.tactical_mode && fall_speed > 300.0 {
                        let k = ((fall_speed.min(1200.0) - 300.0) * 0.003 + 0.05) * 0.6;
                        let sign = if (pre_step_feet[0] + pre_step_feet[1]).sin() >= 0.0 { 1.0 } else { -1.0 };
                        sess.damage_view_kick = (-3.2 * k * sign, k * sign, 0.5);
                    }
                    let fall_dmg = crate::frontend::map_view::calculate_fall_damage_from_speed(
                        fall_speed,
                        sess.weapon_rules.tactical_mode,
                    );
                    if fall_dmg > 10.0 {
                        self.sfx.play_player_model_sound(&sess.player_model, "pain_2.wav", 1.0);
                    } else if fall_dmg > 7.0 {
                        self.sfx.play_player_model_sound(&sess.player_model, "pain_1.wav", 1.0);
                    }
                    if let Some(sounds) = map.ground_surface_sounds(sess.feet_pos) {
                        self.sfx.play(&sounds.jump);
                    } else if let Some(mat) = ground_mat {
                        self.sfx.play(mat.jump_sound());
                    }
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
                            crate::frontend::map_view::apply_body_group_damage(
                                &mut sess.body_group_damage,
                                &mut sess.body_group_levels,
                                apply_dmg as f32,
                                None,
                            );
                            if self.game_options.show_blood {
                                map.trigger_screen_blood(self.start_time.elapsed().as_secs_f32());
                            }
                            sess.health -= apply_dmg;
                            if sess.health <= 0 {
                                sess.frags = sess.frags.saturating_sub(1);
                                sess.hurt_cooldown = 0.5;
                                begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
                                fall_death_msg = Some(self.sub_menu.localization.get_or("MOD18", b"Fell to death.").to_vec());
                            } else if apply_dmg > 1 {
                                // ClientPlayPainOnStateDecrease (0x10012b30) -> ClientPlayThresholdedPainSound (0x100117c0):
                                // plays player/<model>/pain{25,50,75,100}.wav whenever health drops by > 1 while alive.
                                play_player_pain_sound(&mut self.sfx, sess);
                            }
                        }
                    }
                }
            }

            sess.hurt_cooldown = (sess.hurt_cooldown - dt).max(0.0);
            sess.teleport_cooldown = (sess.teleport_cooldown - dt).max(0.0);
            sess.jumppad_cooldown = (sess.jumppad_cooldown - dt).max(0.0);
            sess.step_sound_cooldown = (sess.step_sound_cooldown - dt).max(0.0);
            sess.pain_sound_cooldown = (sess.pain_sound_cooldown - dt).max(0.0);
            if let Some(t) = &mut sess.brass_sound_timer {
                *t -= dt;
                if *t <= 0.0 {
                    sess.brass_sound_timer = None;
                    self.sfx.play_with_gain("weapon/brass.wav", 0.25);
                }
            }

            let new_water_level = map.player_water_level(sess.feet_pos);
            let old_water_level = sess.water_level;
            if old_water_level == 0 && new_water_level > 0 {
                self.sfx.play("player/water_in.wav");
            } else if old_water_level > 0 && new_water_level == 0 {
                self.sfx.play("player/water_out.wav");
            }
            if old_water_level < 3 && new_water_level == 3 {
                self.sfx.play("player/water_in.wav");
            } else if old_water_level == 3 && new_water_level < 3 {
                self.sfx.play("player/water_out.wav");
            }
            sess.water_level = new_water_level;

            if map.player_eyes_in_water(sess.feet_pos) {
                sess.underwater_sound_timer -= dt;
                if sess.underwater_sound_timer <= 0.0 {
                    self.sfx.play("player/player_underwater.wav");
                    sess.underwater_sound_timer = 12.0;
                }
            } else {
                sess.underwater_sound_timer = 0.0;
            }

            let crouching = self.keys_held.contains(&SDLK_C);
            let stealth_quiet = sess.weapon_rules.tactical_mode && crouching;
            if map.player_on_ladder(sess.feet_pos) {
                if sess.step_sound_cooldown <= 0.0
                    && (wish[0].abs() > 0.05 || wish[1].abs() > 0.05 || sess.velocity[2].abs() > 40.0)
                {
                    self.sfx.play("Player/StepLadder.wav");
                    sess.step_sound_cooldown = 0.35;
                }
            } else if sess.on_ground {
                let speed = sess.velocity[0].hypot(sess.velocity[1]);
                if len == 0.0 {
                    if speed < 5.0 { sess.bob_cycle = 0.0; }
                } else {
                    let prev_half = (sess.bob_cycle * 2.0).floor() as u32 & 1;
                    // UpdatePlayerSpeedAndBobCycle (10122380), in cycle units/ms.
                    let rate = if crouching { 0.5 } else if sprint { 0.4 } else { 0.3 };
                    sess.bob_cycle = (sess.bob_cycle + (dt * 1000. * rate).trunc() / 256.).fract();
                    let new_half = (sess.bob_cycle * 2.0).floor() as u32 & 1;
                    let tactical_walk_quiet = sess.weapon_rules.tactical_mode && speed < 190.0;
                    if prev_half != new_half && speed >= 120.0 && !stealth_quiet && !tactical_walk_quiet {
                        if new_water_level >= 1 {
                            self.sfx.play("player/stepwade.wav");
                        } else {
                            if crate::frontend::map_view::is_robotic_player_model(&sess.player_model) {
                                self.sfx.play_variant(crate::frontend::map_view::SurfaceMaterial::Metal.footstep_sounds());
                            } else if let Some(sounds) = map.ground_surface_sounds(sess.feet_pos) {
                                let refs = [sounds.footsteps[0].as_str(), sounds.footsteps[1].as_str()];
                                self.sfx.play_variant(&refs);
                            } else if let Some(mat) = map.ground_surface_material(sess.feet_pos) {
                                self.sfx.play_variant(mat.footstep_sounds());
                            }
                        }
                    }
                }
            }

            if sess.health > 0 && sess.teleport_cooldown <= 0.0 {
                if let Some(tp) = map.check_teleport(sess.feet_pos) {
                    let old_pos = sess.feet_pos;
                    sess.feet_pos = tp.dest_origin;
                    sess.on_ground = false;
                    sess.view_origin_spring.reset();
                    sess.view_origin_spring_offset = [0.0; 3];
                    self.cam_yaw = tp.dest_yaw - 90.0;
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
                    self.sfx.play("misc/tele_in.wav");
                    self.sfx.play("misc/tele_out.wav");
                    for pos in [
                        [old_pos[0], old_pos[1], old_pos[2] + 28.0],
                        [tp.dest_origin[0], tp.dest_origin[1], tp.dest_origin[2] + 28.0],
                    ] {
                        map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::TeleOut, pos, None, self.start_time.elapsed().as_secs_f32());
                        sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                            smoke_variant: None,
                            sprite: Default::default(),
                            pos,
                            beam_start: None,
                            color: [0.45, 0.85, 1.0],
                            ttl: 0.45,
                            size: 16.0,
                            blood: false,
                            oil: false,
                            weapon_idx: None,
                        });
                    }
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
                    self.sfx.play("misc/jumppad_1.wav");
                }
            }

            let team_game = is_team_game(&sess.task_type);
            let mut death_msg: Option<Vec<u8>> = fall_death_msg;
            if !sess.god && sess.health > 0 && rotator_damage > 0 {
                let absorbed = crate::frontend::map_view::apply_armor_absorption(
                    rotator_damage,
                    &mut sess.armor,
                    sess.weapon_rules.tactical_mode,
                    0,
                );
                let take = (rotator_damage - absorbed).max(0);
                if take > 0 {
                    crate::frontend::map_view::apply_body_group_damage(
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
                if self.game_options.show_blood && take > 0 {
                    map.trigger_screen_blood(self.start_time.elapsed().as_secs_f32());
                }
                if sess.health <= 0 {
                    sess.frags = sess.frags.saturating_sub(1);
                    begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
                    death_msg = Some(self.sub_menu.localization.get_or("MOD12", b"Crushed by rotating machinery.").to_vec());
                } else {
                    play_player_pain_sound(&mut self.sfx, sess);
                }
            }
            let (aim, _, _) = camera_axes(self.cam_yaw, self.cam_pitch);
            let mut eye = sess.feet_pos;
            eye[2] += crate::frontend::map_view::PLAYER_EYE_HEIGHT;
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
            let bot_surface_sounds = bot_events::process_bot_attacks_and_pickups(
                map,
                sess,
                bot_attacks,
                dt,
                &mut death_msg,
                self.cam_yaw,
                self.cam_pitch,
                &self.game_options,
                &mut self.hud_feed,
                self.scr_centertime,
                &mut self.sfx,
                self.start_time,
                &self.sub_menu,
            );
            let (mut alive_before_player_fire, now_sec) = combat_weapons::step_combat_and_player_fire(
                map,
                sess,
                dt,
                self.cam_yaw,
                self.cam_pitch,
                &self.game_options,
                self.mouse_left_held,
                &mut self.sfx,
                self.start_time,
            );
            projectiles_explosions::step_projectiles_and_explosions(
                map,
                sess,
                dt,
                &mut alive_before_player_fire,
                &mut death_msg,
                self.cam_yaw,
                &self.game_options,
                &mut self.hud_feed,
                self.scr_centertime,
                &mut self.sfx,
                now_sec,
                &self.sub_menu,
            );

            for (was_alive, bot) in alive_before_player_fire.into_iter().zip(&map.bots) {
                if was_alive && bot.health <= 0 {
                    sess.frags = sess.frags.saturating_add(player_frag_delta(team_game, bot.roster.option(b"t")));
                    let bname = bot.roster.option(b"n").unwrap_or(&bot.roster.logic);
                    self.hud_feed.push((concat_bytes(&[b"You fragged ", bname]), self.scr_centertime));
                    if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
                }
            }

            if let Some(ctf) = &mut sess.ctf {
                use crate::engine::ctf::{Actor, Team};
                let mut actors = vec![Actor { id: 0, team: Team::Blue, position: sess.feet_pos, alive: sess.health > 0, deaths: sess.deaths }];
                actors.extend(map.bots.iter().enumerate().filter_map(|(index, bot)| {
                    let team = match bot.roster.option(b"t") { Some(b"1") => Team::Blue, Some(b"2") => Team::Red, _ => return None };
                    Some(Actor { id: index + 1, team, position: bot.feet, alive: bot.health > 0, deaths: bot.deaths })
                }));
                for event in ctf.step(&actors, dt) {
                    let gain = if matches!(event, crate::engine::ctf::CtfAudioEvent::FlagTaken) { 0.8 } else { 1.0 };
                    let sound = match event.sound(Team::Blue) {
                        "coment/blueretflag.wav" => "coment/blueret.wav",
                        "coment/redretflag.wav" => "coment/redret.wav",
                        other => other,
                    };
                    self.sfx.play_with_gain(sound, gain);
                }
            }
            if sess.task_type.eq_ignore_ascii_case("Team") {
                let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                let (blue, red) = preview_team_scores(sess.frags, &bots);
                for sound in sess.team_score_audio.step([blue, red], sess.score_limit, false, dt) {
                    self.sfx.play(sound);
                }
            } else if let Some(ctf) = &sess.ctf {
                for sound in sess.team_score_audio.step(ctf.captures, sess.score_limit, true, dt) {
                    self.sfx.play(sound);
                }
            } else if sess.task_type.eq_ignore_ascii_case("Deathmatch") || sess.task_type.eq_ignore_ascii_case("DM") {
                for sound in sess.deathmatch_score_audio.step(
                    sess.frags, map.bots.iter().map(|bot| bot.frags), sess.score_limit, dt,
                ) {
                    self.sfx.play(sound);
                }
            }

            sess.impacts.retain_mut(|imp| {
                imp.ttl -= dt;
                imp.ttl > 0.0
            });

            self.cam_pos = [
                sess.feet_pos[0],
                sess.feet_pos[1],
                sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
            ];
            let xy_speed = sess.velocity[0].hypot(sess.velocity[1]);
            sess.bob_xy_speed = (xy_speed + sess.bob_xy_speed) * 0.5;
            sess.view_origin_spring_offset = if sess.noclip || sess.death_cam.is_some() {
                sess.view_origin_spring.reset();
                [0.0; 3]
            } else {
                let offset = sess.view_origin_spring.step(sess.feet_pos, sess.velocity, dt);
                if let Some(speed) = pending_fall {
                    sess.view_origin_spring.land(speed);
                }
                offset
            };
            self.sfx.set_listener(self.cam_pos, self.cam_yaw);
            let listener = self.cam_pos;
            let (ambient_one_shots, mut ambient_loops) = map.step_target_speakers(listener, dt);
            for (path, gain, pos) in ambient_one_shots {
                let pan = pos.map(|p| self.sfx.spatial_pan(p));
                self.sfx.play_with_gain_panned(&path, gain, pan);
            }
            let (rot_one_shots, rot_loops) = map.take_rotator_sounds();
            for (path, pos) in rot_one_shots {
                self.sfx.play_at(&path, pos, 1.0);
            }
            for (path, pos) in rot_loops {
                let (l, r) = self.sfx.spatial_gains(pos, 1000.0);
                let gain = l.max(r);
                if gain > 0.01 {
                    ambient_loops.push((path, gain, Some(pos)));
                }
            }
            self.sfx.update_ambient_loops(&ambient_loops);
            let mut gib_positions = Vec::new();
            for bot in &mut map.bots {
                let source = [bot.feet[0], bot.feet[1], bot.feet[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT];
                if bot.take_gibbed() {
                    map.entity_slots.gib_event();
                    let is_robot = bot.is_robotic();
                    let model = bot.roster.option(b"m").unwrap_or(&bot.roster.logic);
                    let sound = if is_robot { "gurp1.wav" } else { "drown.wav" };
                    let (l, r) = self.sfx.spatial_gains(source, 1000.0);
                    let max_lr = l.max(r);
                    if max_lr > 0.001 {
                        let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
                        self.sfx.play_player_model_sound_panned(model, sound, max_lr, pan);
                    }
                    if self.game_options.gibs && self.game_options.show_blood {
                        gib_positions.push((bot.feet, is_robot));
                    }
                }
                if let Some(voice) = bot.take_voice() {
                    let model = bot.roster.option(b"m").unwrap_or(&bot.roster.logic);
                    self.sfx.play_bot_voice_at(model, voice, source);
                }
            }
            for (pos, is_robot) in map.take_gibbed_corpses() {
                map.entity_slots.gib_event();
                let source = [pos[0], pos[1], pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT];
                let (model, sound): (&[u8], &str) = if is_robot { (b"lr300", "gurp1.wav") } else { (b"default", "drown.wav") };
                let (l, r) = self.sfx.spatial_gains(source, 1000.0);
                let max_lr = l.max(r);
                if max_lr > 0.001 {
                    let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
                    self.sfx.play_player_model_sound_panned(model, sound, max_lr, pan);
                }
                if self.game_options.gibs && self.game_options.show_blood {
                    gib_positions.push((pos, is_robot));
                }
            }
            map.emit_corpse_flows(self.game_options.show_blood && self.game_options.bullet_marks);
            for (pos, is_robot) in gib_positions {
                map.spawn_player_gibs_ex(pos, is_robot);
            }
            for (path, pos) in bot_surface_sounds {
                self.sfx.play_at(path, pos, 0.85);
            }
            if let Some(msg) = death_msg {
                self.push_console_line(msg);
            }
        }
    }
}
