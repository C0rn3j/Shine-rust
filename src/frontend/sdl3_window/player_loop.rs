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
            let door_sounds = map.step_lifts(&mut sess.feet_pos, &mut sess.velocity, dt);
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
                map.step_player(
                    &mut sess.feet_pos, &mut sess.velocity, &mut sess.on_ground,
                    wish, jump, sprint, self.cam_pitch, dt,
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
                    sess.view_origin_spring.vel[2] += dip;
                    if sess.view_origin_spring.vel[2] < dip {
                        sess.view_origin_spring.vel[2] = dip;
                    }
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
                let speed = (sess.velocity[0] * sess.velocity[0]
                    + sess.velocity[1] * sess.velocity[1]
                    + sess.velocity[2] * sess.velocity[2])
                .sqrt();
                if speed < 5.0 {
                    sess.bob_cycle = 0.0;
                } else {
                    let prev_half = (sess.bob_cycle * 2.0).floor() as u32 & 1;
                    sess.bob_cycle = (sess.bob_cycle + speed * dt * 0.0055).fract();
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
            );
            sess.projectiles.extend(bot_attacks.projectiles);
            for ((source, weapon_idx), shot_yaw) in bot_attacks.shots.into_iter().zip(bot_attacks.shot_yaws) {
                play_weapon_fire_sound(&mut self.sfx, weapon_idx, Some(source));
                if self.game_options.shell_ejection && matches!(weapon_idx, 0 | 1 | 2 | 4) {
                    let (sy, cy) = shot_yaw.to_radians().sin_cos();
                    let fwd = [cy, sy, 0.0];
                    let right = [sy, -cy, 0.0];
                    let casing_origin = [source[0], source[1], source[2] - 6.0];
                    map.spawn_shell_casing(casing_origin, fwd, right, [0.0, 0.0, 1.0], weapon_idx == 2);
                }
            }
            for source in bot_attacks.spawns {
                self.sfx.play_at("misc/spawn.wav", source, 1.0);
                map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::PlayerSpawn, source, None, self.start_time.elapsed().as_secs_f32());
            }
            for target in bot_attacks.bot_env_deaths {
                let vname = map.bots[target].roster.option(b"n").unwrap_or(&map.bots[target].roster.logic);
                let mod_txt = self.sub_menu.localization.get_or("MOD1", b"died");
                let msg = concat_bytes(&[vname, b" ", mod_txt]);
                self.hud_feed.push((msg, self.scr_centertime));
                if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
            }
            for (attacker, target, weapon_idx) in bot_attacks.bot_kills {
                let kname = map.bots[attacker].roster.option(b"n").unwrap_or(&map.bots[attacker].roster.logic);
                let vname = map.bots[target].roster.option(b"n").unwrap_or(&map.bots[target].roster.logic);
                let mod_key = match weapon_idx {
                    1 => "MOD3",
                    2 => "MOD4",
                    3 => "MOD6",
                    4 => "MOD5",
                    5 => "MOD8",
                    6 => "MOD9",
                    7 => "MOD11",
                    8 => "MOD10",
                    _ => "MOD2",
                };
                let mod_txt = self.sub_menu.localization.get_or(mod_key, b"killed");
                let msg = concat_bytes(&[vname, b" ", mod_txt, b" ", kname]);
                self.hud_feed.push((msg, self.scr_centertime));
                if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
            }
            for (hit_idx, (attacker, bot_damage)) in bot_attacks.player_damage.into_iter().enumerate() {
                if sess.god || sess.health <= 0 { break; }
                let exact_hit = bot_attacks.player_damage_hits.get(hit_idx).copied();
                let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
                let dir_from_bot = [
                    sess.feet_pos[0] - map.bots[attacker].feet[0],
                    sess.feet_pos[1] - map.bots[attacker].feet[1],
                    sess.feet_pos[2] - map.bots[attacker].feet[2],
                ];
                let dlen = (dir_from_bot[0] * dir_from_bot[0] + dir_from_bot[1] * dir_from_bot[1]).sqrt().max(1e-4);
                let yaw_rad = self.cam_yaw.to_radians();
                let fwd_x = -yaw_rad.sin();
                let fwd_y = yaw_rad.cos();
                let rgt_x = yaw_rad.cos();
                let rgt_y = yaw_rad.sin();
                let nx = -dir_from_bot[0] / dlen;
                let ny = -dir_from_bot[1] / dlen;
                let fwd_dot = (nx * fwd_x + ny * fwd_y).max(0.1);
                let rgt_dot = nx * rgt_x + ny * rgt_y;
                let hp_scale = if sess.health < 40 { 1.0 } else { 40.0 / sess.health as f32 };
                let dmg_amt = (bot_damage as f32 * hp_scale).clamp(5.0, 10.0);
                if self.game_options.show_blood {
                    map.trigger_screen_blood_ex(
                        self.start_time.elapsed().as_secs_f32(),
                        dmg_amt,
                        [(-rgt_dot / fwd_dot).clamp(-1.0, 1.0), 0.0],
                    );
                }
                let scaled_bot_dmg = if sess.boomer_timer > 0.0 { bot_damage * 2 } else { bot_damage };
                let view_height = crate::frontend::map_view::PLAYER_EYE_HEIGHT;
                let (loc, mult) = if sess.weapon_rules.tactical_mode {
                    let hit_z = exact_hit.map(|p| p[2]).unwrap_or_else(|| {
                        (map.bots[attacker].feet[2] + view_height * 0.75)
                            .clamp(sess.feet_pos[2] + 4.0, sess.feet_pos[2] + view_height + 6.0)
                    });
                    crate::frontend::map_view::tactical_hit_location_and_multiplier(hit_z, sess.feet_pos[2], view_height)
                } else {
                    (0, 1.0)
                };
                let absorbed = crate::frontend::map_view::apply_armor_absorption(
                    scaled_bot_dmg,
                    &mut sess.armor,
                    sess.weapon_rules.tactical_mode,
                    loc,
                );
                let take = (scaled_bot_dmg - absorbed).max(0);
                let final_dmg = if sess.weapon_rules.tactical_mode && take > 0 {
                    ((take as f32) * mult).round().max(1.0) as i32
                } else {
                    take
                };
                if final_dmg > 0 {
                    let (pk, rk) = crate::frontend::map_view::compute_directional_damage_kick(
                        sess.health,
                        final_dmg,
                        Some(map.bots[attacker].feet),
                        sess.feet_pos,
                        self.cam_yaw,
                        self.cam_pitch,
                    );
                    sess.damage_view_kick = (pk, rk, 0.5);
                    sess.damage_indicator = Some((pk, rk, 0.75));
                }
                sess.health -= final_dmg;
                if final_dmg > 0 {
                    let hit_pos = exact_hit.unwrap_or([sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 32.0]);
                    let body_group = crate::frontend::map_view::hit_group_for_bot_hit(
                        hit_pos,
                        sess.feet_pos,
                        self.cam_yaw + 90.0,
                        view_height,
                    );
                    if take > 0 {
                        crate::frontend::map_view::apply_body_group_damage(
                            &mut sess.body_group_damage,
                            &mut sess.body_group_levels,
                            take as f32,
                            Some(body_group),
                        );
                    }
                    let dir_from_bot = [
                        sess.feet_pos[0] - map.bots[attacker].feet[0],
                        sess.feet_pos[1] - map.bots[attacker].feet[1],
                        sess.feet_pos[2] - map.bots[attacker].feet[2],
                    ];
                    if self.game_options.show_blood {
                        map.splatter_blood_nearby(hit_pos, dir_from_bot, is_robot);
                    }
                }
                if sess.weapon_rules.tactical_mode && take > 0 && loc < 4 {
                    let max_bleed = sess.weapon_rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                    let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    sess.tactical_bleed[loc] = (f32::from(sess.tactical_bleed[loc]) + take as f32).min(max_bleed) as i8;
                    sess.tactical_organ_damage[loc] = (f32::from(sess.tactical_organ_damage[loc]) + take as f32).min(max_dmg) as i16;
                }
                if sess.health <= 0 {
                    let kpos = map.bots[attacker].feet;
                    let killer_yaw = (kpos[1] - sess.feet_pos[1]).atan2(kpos[0] - sess.feet_pos[0]).to_degrees() - 90.0;
                    begin_player_death(map, sess, &mut self.sfx, &self.game_options, killer_yaw, false);
                    let kname = map.bots[attacker].roster.option(b"n").unwrap_or(&map.bots[attacker].roster.logic);
                    let mod_key = match map.bots[attacker].active_weapon {
                        1 => "MOD3",
                        2 => "MOD4",
                        3 => "MOD6",
                        4 => "MOD5",
                        5 => "MOD8",
                        6 => "MOD9",
                        7 => "MOD11",
                        8 => "MOD10",
                        _ => "MOD2",
                    };
                    let mod_txt = self.sub_menu.localization.get_or(mod_key, b"killed");
                    death_msg = Some(concat_bytes(&[mod_txt, b" ", kname]));
                    map.bots[attacker].frags = map.bots[attacker].frags.saturating_add(1);
                    break;
                } else {
                    play_player_pain_sound(&mut self.sfx, sess);
                }
            }
            if !sess.god && sess.weapon_rules.tactical_mode && sess.health > 0 {
                let bleed_dmg = crate::frontend::map_view::tactical_bleed_dps(&sess.tactical_bleed, &sess.weapon_rules) * dt;
                if bleed_dmg > 0.0 {
                    sess.tactical_bleed_drop_timer = (sess.tactical_bleed_drop_timer + bleed_dmg).min(sess.weapon_rules.tct_drop_of_blood);
                    if sess.on_ground && sess.tactical_bleed_drop_timer >= sess.weapon_rules.tct_drop_of_blood {
                        if self.game_options.show_blood {
                            let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
                            let kind = if is_robot {
                                crate::frontend::map_view::SurfaceMarkKind::Oil
                            } else {
                                crate::frontend::map_view::SurfaceMarkKind::Blood
                            };
                            map.project_surface_mark(
                                [sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 4.0],
                                [0.0, 0.0, 1.0],
                                10.0,
                                kind,
                                [1.0; 4],
                            );
                        }
                        sess.tactical_bleed_drop_timer = 0.0;
                    }
                    sess.tactical_bleed_accum += bleed_dmg;
                    let whole = sess.tactical_bleed_accum.floor() as i32;
                    if whole > 0 {
                        sess.tactical_bleed_accum -= whole as f32;
                        crate::frontend::map_view::apply_body_group_damage(
                            &mut sess.body_group_damage,
                            &mut sess.body_group_levels,
                            whole as f32,
                            None,
                        );
                        sess.health -= whole;
                        if sess.health <= 0 {
                            sess.frags = sess.frags.saturating_sub(1);
                            begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
                            death_msg = Some(self.sub_menu.localization.get_or("MOD1", b"Bled out.").to_vec());
                        }
                    }
                }
            }
            if sess.health > 0 && sess.hurt_cooldown <= 0.0 {
                if let Some((dmg, interval)) = map.check_hurt(sess.feet_pos) {
                    if dmg < 0 {
                        // ApplyEntityDamageAndKnockback (0x101131e0): negative dmg heals up to 2 * max_health
                        // and skips pain/hit events (e.g. Guards.slv stand-in healing beams).
                        sess.health = (sess.health - dmg).min(200);
                        sess.hurt_cooldown = interval;
                    } else if !sess.god {
                        if self.game_options.show_blood {
                            map.trigger_screen_blood(self.start_time.elapsed().as_secs_f32());
                        }
                        if sess.weapon_rules.tactical_mode && dmg > 0 {
                            let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                            sess.tactical_organ_damage[2] =
                                (f32::from(sess.tactical_organ_damage[2]) + dmg as f32).min(max_dmg) as i16;
                        }
                        if dmg > 0 {
                            crate::frontend::map_view::apply_body_group_damage(
                                &mut sess.body_group_damage,
                                &mut sess.body_group_levels,
                                dmg as f32,
                                None,
                            );
                        }
                        sess.health -= dmg;
                        sess.hurt_cooldown = interval;
                        if sess.health <= 0 {
                            sess.frags = sess.frags.saturating_sub(1);
                            sess.hurt_cooldown = 0.5;
                            begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
                            death_msg = Some(self.sub_menu.localization.get_or("MOD1", b"Died in hazard.").to_vec());
                        } else {
                            play_player_pain_sound(&mut self.sfx, sess);
                        }
                    }
                }
            }
            if !sess.god && sess.health > 0 && sess.water_level == 3 {
                sess.air_timer = (sess.air_timer - dt).max(0.0);
                if sess.air_timer <= 0.0 {
                    sess.drown_tick_timer -= dt;
                    if sess.drown_tick_timer <= 0.0 {
                        sess.drown_tick_timer = 1.0;
                        // UpdatePlayerWaterAndHazardDamage (0x10117f90): increments debounce damage
                        // by +2 (from 2.0, capped at 15.0) before applying: 4, 6, 8, 10, 12, 14, 15.
                        sess.drown_damage = (sess.drown_damage + 2).min(15);
                        let dmg = sess.drown_damage;
                        crate::frontend::map_view::apply_body_group_damage(
                            &mut sess.body_group_damage,
                            &mut sess.body_group_levels,
                            dmg as f32,
                            None,
                        );
                        sess.health -= dmg;
                        if sess.health <= 0 {
                            sess.frags = sess.frags.saturating_sub(1);
                            begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, true);
                            death_msg = Some(self.sub_menu.localization.get_or("MOD1", b"Drowned.").to_vec());
                        } else {
                            let gurp = if (dmg / 2) % 2 == 0 { "gurp2.wav" } else { "gurp1.wav" };
                            self.sfx.play_player_model_sound(&sess.player_model, gurp, 1.0);
                        }
                    }
                }
            } else {
                sess.air_timer = 20.0;
                sess.drown_tick_timer = 0.0;
                sess.drown_damage = 2;
            }

            if let Some(gain) = map.take_due_thunder(self.start_time.elapsed().as_secs_f32()) {
                self.sfx.play_variant_with_gain(
                    &["ambient/dsthund1.wav", "ambient/dsthund2.wav", "ambient/dsthund3.wav"],
                    gain,
                );
            }
            let collected = map.step_pickups_with_ammo(sess.feet_pos, sess.health, sess.armor, &sess.ammo, dt);
            if map.take_powerup_respawned() {
                self.sfx.play_variant(&["items/poweruprespawn.wav", "items/poweruprespawn1.wav"]);
            }
            for item in collected {
                match item {
                    crate::frontend::map_view::PickupKind::Health { amount, overheal } => {
                        if sess.weapon_rules.tactical_mode && !sess.weapon_rules.tct_healthitem_in_tactical {
                            continue;
                        }
                        let cap = if overheal { 200 } else { 100 };
                        sess.health = (sess.health + amount).min(cap);
                        if sess.weapon_rules.tactical_mode {
                            sess.tactical_bleed = [0; 4];
                            sess.tactical_bleed_accum = 0.0;
                            sess.tactical_bleed_drop_timer = 0.0;
                            sess.tactical_organ_damage = [0; 4];
                        }
                        let wav = if amount >= 100 {
                            "items/mega_pickup.wav"
                        } else if amount >= 25 {
                            "items/midh_pickup.wav"
                        } else {
                            "items/mh_pickup.wav"
                        };
                        self.sfx.play(wav);
                    }
                    crate::frontend::map_view::PickupKind::Armor { amount, max_armor } => {
                        sess.armor = (sess.armor + amount).min(max_armor);
                        self.sfx.play("items/ar_pickup.wav");
                    }
                    crate::frontend::map_view::PickupKind::Weapon { weapon_idx, ammo_amount } => {
                        if weapon_idx < 9 {
                            sess.owned_weapons[weapon_idx] = true;
                            let slot = weapon_ammo_slot(weapon_idx);
                            let cap = crate::frontend::map_view::PickupKind::max_ammo_for_weapon(weapon_idx);
                            let grant = if weapon_idx == 8 {
                                sess.weapon_rules.sonic_shot_size
                            } else {
                                ammo_amount
                            };
                            sess.ammo[slot] = (sess.ammo[slot] + grant).min(cap);
                            if self.game_options.auto_switch_weapon {
                                let ft = map.view_weapon_frame_time(sess.active_weapon);
                                if request_weapon_switch(sess, weapon_idx, ft) {
                                    sess.weapon_bar_highlight_timer = 1.5;
                                }
                            }
                            self.sfx.play("weapon/w_pickup.wav");
                        }
                    }
                    crate::frontend::map_view::PickupKind::Ammo { weapon_idx, amount } => {
                        if weapon_idx < 9 {
                            let slot = weapon_ammo_slot(weapon_idx);
                            let cap = crate::frontend::map_view::PickupKind::max_ammo_for_weapon(weapon_idx);
                            sess.ammo[slot] = (sess.ammo[slot] + amount).min(cap);
                            self.sfx.play("items/am_pickup.wav");
                        }
                    }
                    crate::frontend::map_view::PickupKind::Powerup(kind) => {
                        match kind {
                            crate::frontend::map_view::PowerupKind::Fatality => sess.fatality_timer = 20.0,
                            crate::frontend::map_view::PowerupKind::Protector => {
                                sess.protector_timer = 20.0;
                                sess.protector_regen_timer = 0.0;
                            }
                            crate::frontend::map_view::PowerupKind::Boomer => sess.boomer_timer = 20.0,
                            crate::frontend::map_view::PowerupKind::Pack => {
                                sess.medipacks += 1;
                                self.sfx.play("items/am_pickup.wav");
                            }
                        }
                    }
                    crate::frontend::map_view::PickupKind::Medipack => {
                        sess.medipacks += 1;
                        self.sfx.play("items/am_pickup.wav");
                    }
                }
                sess.last_pickup_hud = Some((item.simple_icon_name(), 0.0));
            }

            // Weapon cooldowns, firing, projectiles, and impact sparks
            let mut alive_before_player_fire: Vec<bool> = map.bots.iter().map(|bot| bot.health > 0).collect();
            sess.fire_cooldown = (sess.fire_cooldown - dt).max(0.0);
            sess.boomer_timer = (sess.boomer_timer - dt).max(0.0);
            sess.fatality_timer = (sess.fatality_timer - dt).max(0.0);
            if sess.protector_timer > 0.0 {
                sess.protector_timer = (sess.protector_timer - dt).max(0.0);
                sess.protector_regen_timer += dt;
                if sess.protector_regen_timer >= 1.0 && sess.health > 1 {
                    sess.protector_regen_timer -= 1.0;
                    sess.health = (sess.health + 5).min(200);
                    sess.armor = (sess.armor + 5).min(200);
                }
            }
            sess.recoil_kick = (sess.recoil_kick - dt * 6.0).max(0.0);
            if sess.weapon_bar_highlight_timer > 0.0 {
                sess.weapon_bar_highlight_timer = (sess.weapon_bar_highlight_timer - dt).max(0.0);
            }
            if let Some((_, ref mut elapsed)) = sess.last_pickup_hud {
                *elapsed += dt;
                if *elapsed >= 2.0 {
                    sess.last_pickup_hud = None;
                }
            }
            if let Some((_, _, ref mut rem)) = sess.damage_indicator {
                *rem = (*rem - dt).max(0.0);
                if *rem <= 0.0 {
                    sess.damage_indicator = None;
                }
            }
            if sess.damage_view_kick.2 > 0.0 {
                sess.damage_view_kick.2 = (sess.damage_view_kick.2 - dt).max(0.0);
            }
            sess.view_weapon_spring.step(
                self.cam_yaw,
                self.cam_pitch,
                sess.velocity[2],
                dt,
                sess.weapon_rules.tactical_mode,
                sess.tactical_organ_damage[2],
                sess.tactical_organ_damage[1],
                self.start_time.elapsed().as_secs_f32(),
            );
            if let Some(sw) = sess.weapon_switch {
                match sw {
                    WeaponSwitchState::Holster { target, mut elapsed } => {
                        elapsed += dt;
                        let ft = map.view_weapon_frame_time(sess.active_weapon);
                        let dur = crate::frontend::map_view::weapon_switch_duration(sess.active_weapon, false, ft);
                        if elapsed >= dur {
                            sess.active_weapon = target;
                            sess.fire_cooldown = 0.0;
                            sess.weapon_fire_animation = None;
                            sess.pending_weapon_switch = None;
                            sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
                            sess.weapon_bar_highlight_timer = 1.5;
                            self.sfx.play("weapon/change.wav");
                        } else {
                            sess.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed });
                        }
                    }
                    WeaponSwitchState::Draw { mut elapsed } => {
                        elapsed += dt;
                        let ft = map.view_weapon_frame_time(sess.active_weapon);
                        let dur = crate::frontend::map_view::weapon_switch_duration(sess.active_weapon, true, ft);
                        if elapsed >= dur {
                            sess.weapon_switch = None;
                        } else {
                            sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed });
                        }
                    }
                }
            }
            if let Some(target) = sess.pending_weapon_switch {
                let ft = map.view_weapon_frame_time(sess.active_weapon);
                if !is_weapon_busy(sess, ft) {
                    sess.pending_weapon_switch = None;
                    request_weapon_switch(sess, target, ft);
                }
            }
            let attack = self.mouse_left_held && sess.health > 0 && !sess.respawn_input_locked;
            advance_elektra_release(&mut sess.weapon_fire_animation, &mut sess.elektra_release_elapsed,
                sess.active_weapon, attack, sess.ammo[7], dt, map.view_weapon_frame_time(7));
            advance_machinegun_release(&mut sess.weapon_fire_animation, &mut sess.machinegun_release_elapsed,
                sess.active_weapon, attack, sess.ammo[1], dt, map.view_weapon_frame_time(1));
            if advance_hyperblaster_release(&mut sess.weapon_fire_animation, &mut sess.hyperblaster_release_elapsed,
                sess.active_weapon, attack, sess.ammo[6], dt, map.view_weapon_frame_time(6)) {
                self.sfx.play("weapon/hyperblaster/stop.wav");
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 6) {
                sess.hyperblaster_events = None;
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 1) {
                sess.machinegun_events = None;
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 7) {
                sess.elektra_events = None;
            }
            let mut single_shot_events = 0usize;
            if let Some((weapon, elapsed)) = &mut sess.weapon_fire_animation {
                let previous = *elapsed;
                *elapsed += dt;
                let ft = map.view_weapon_frame_time(*weapon);
                if *weapon == 2 && sess.active_weapon == 2 && sess.ammo[2] > 0
                    && shotgun_reload_event_crossed(previous, *elapsed, ft)
                {
                    self.sfx.play("weapon/shotgun/shotgun_reload.wav");
                }
                if *weapon == 3 && sess.active_weapon == 3 && sess.ammo[3] > 0
                    && grenade_reload_event_crossed(previous, *elapsed, ft)
                {
                    self.sfx.play("weapon/gl/reload.wav");
                }
                if *weapon == 8 && sess.active_weapon == 8 {
                    let (_, fly_event_t, _) = crate::frontend::map_view::sonic_cycle_times(ft);
                    if previous < fly_event_t && *elapsed >= fly_event_t {
                        self.sfx.play("weapon/supersonic/fly.wav");
                    }
                }
                if *weapon == sess.active_weapon {
                    let fire_event_t = match *weapon {
                        0 => Some(ft),                 // Pistol frame 51 (50..60)
                        2 => Some(2.0 * ft),           // Shotgun frame 22 (20..35)
                        3 => Some(ft),                 // Grenade Launcher frame 21 (20..30)
                        4 => Some(ft),                 // Rifle frame 21 (20..25)
                        5 => Some(ft),                 // Rocket Launcher frame 21 (20..75)
                        8 => Some(crate::frontend::map_view::sonic_cycle_times(ft).0), // Sonic frame 32 (23 * ft)
                        _ => None,
                    };
                    if let Some(ev_t) = fire_event_t
                        && previous < ev_t
                        && *elapsed >= ev_t
                    {
                        single_shot_events = 1;
                    }
                }
            }
            sess.muzzle_flash_timer = (sess.muzzle_flash_timer - dt).max(0.0);

            let eye_pos = [
                sess.feet_pos[0],
                sess.feet_pos[1],
                sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
            ];
            // OG ThinkWeapon* sets WEAPON_STATE_READY + flags 0x802 immediately on Draw,
            // so Draw animations are interruptible on the first tick; only Holster blocks firing.
            let not_holstering = !matches!(sess.weapon_switch, Some(WeaponSwitchState::Holster { .. }));
            if not_holstering && attack && sess.active_weapon == 6 && sess.fire_cooldown <= 0.0
                && sess.ammo[6] >= crate::frontend::map_view::WEAPONS[6].ammo_per_shot
                && hyperblaster_fire_gate(sess.weapon_fire_animation, map.view_weapon_frame_time(6))
                    == HyperblasterFireGate::Start
            {
                sess.weapon_switch = None;
                sess.weapon_fire_animation = Some((6, 0.0));
                sess.hyperblaster_events = Some(HyperblasterEvents::default());
                sess.hyperblaster_release_elapsed = None;
                self.sfx.play("weapon/hyperblaster/start_1.wav");
            }
            if not_holstering && attack && sess.active_weapon == 1 && sess.fire_cooldown <= 0.0
                && sess.machinegun_release_elapsed.is_none()
                && !sess.weapon_fire_animation.is_some_and(|(w, _)| w == 1)
            {
                if sess.ammo[1] >= crate::frontend::map_view::WEAPONS[1].ammo_per_shot {
                    sess.weapon_switch = None;
                    sess.weapon_fire_animation = Some((1, 0.0));
                    sess.machinegun_events = Some(MachinegunEvents::default());
                    sess.machinegun_release_elapsed = None;
                } else {
                    trigger_empty_weapon_switch(sess, &mut self.sfx, 1, map.view_weapon_frame_time(1));
                }
            }
            if not_holstering && attack && sess.active_weapon == 7 && sess.fire_cooldown <= 0.0
                && !sess.weapon_fire_animation.is_some_and(|(w, _)| w == 7)
            {
                if sess.ammo[7] >= crate::frontend::map_view::WEAPONS[7].ammo_per_shot {
                    let ft = map.view_weapon_frame_time(7);
                    sess.weapon_switch = None;
                    sess.weapon_fire_animation = Some((7, 0.0));
                    sess.elektra_events = Some(ElektraEvents::new(ft));
                    sess.elektra_release_elapsed = None;
                } else {
                    trigger_empty_weapon_switch(sess, &mut self.sfx, 7, map.view_weapon_frame_time(7));
                }
            }
            if not_holstering && attack && !matches!(sess.active_weapon, 1 | 6 | 7) && sess.fire_cooldown <= 0.0 {
                let widx = sess.active_weapon.min(crate::frontend::map_view::WEAPONS.len() - 1);
                let wdef = crate::frontend::map_view::WEAPONS[widx];
                let slot = weapon_ammo_slot(widx);
                let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
                let ft = map.view_weapon_frame_time(widx);
                if cost == 0 || sess.ammo[slot] >= cost {
                    sess.weapon_switch = None;
                    sess.weapon_fire_animation = Some((widx, 0.0));
                    sess.fire_cooldown = match widx {
                        2 => if sess.ammo[slot] > cost {
                            crate::frontend::map_view::shotgun_cycle_times(ft).1
                        } else {
                            crate::frontend::map_view::shotgun_cycle_times(ft).0
                        },
                        3 => crate::frontend::map_view::grenade_cycle_times(ft).1,
                        4 => crate::frontend::map_view::rifle_cycle_times_with_delay(ft, sess.weapon_rules.rifle_delay).2,
                        5 => 20.0 * ft, // frame 40 ready-again event
                        8 => crate::frontend::map_view::sonic_cycle_times(ft).2, // 79 * ft (20->21 @ 1x, 21..60 @ 2x)
                        _ => wdef.fire_interval,
                    };
                    if widx == 8 {
                        let now_sec = self.start_time.elapsed().as_secs_f32();
                        map.trigger_sonic_preshot(now_sec);
                        self.sfx.play("weapon/supersonic/shot.wav");
                    }
                } else {
                    trigger_empty_weapon_switch(sess, &mut self.sfx, widx, ft);
                }
            }
            let hyperblaster_shots = if sess.active_weapon == 6 {
                match (sess.weapon_fire_animation, &mut sess.hyperblaster_events) {
                    (Some((6, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(6)),
                    _ => 0,
                }
            } else { 0 };
            let machinegun_shots = if sess.active_weapon == 1 {
                match (sess.weapon_fire_animation, &mut sess.machinegun_events) {
                    (Some((1, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(1)),
                    _ => 0,
                }
            } else { 0 };
            let elektra_shots = if sess.active_weapon == 7 {
                match (sess.weapon_fire_animation, &mut sess.elektra_events) {
                    (Some((7, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(7)),
                    _ => 0,
                }
            } else { 0 };
            let shot_attempts = match sess.active_weapon {
                1 => machinegun_shots,
                6 => hyperblaster_shots,
                7 => elektra_shots,
                _ => single_shot_events,
            };
            for _ in 0..shot_attempts {
                let widx = sess.active_weapon.min(crate::frontend::map_view::WEAPONS.len() - 1);
                let wdef = crate::frontend::map_view::WEAPONS[widx];
                let slot = weapon_ammo_slot(widx);
                let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
                let base_dmg = sess.weapon_rules.damages[widx];
                let dmg = if sess.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
                if cost == 0 || sess.ammo[slot] >= cost {
                    if cost > 0 {
                        sess.ammo[slot] -= cost;
                    }
                    if widx == 7 { sess.elektra_release_elapsed = None; }
                    if widx == 1 { sess.machinegun_release_elapsed = None; }
                    if widx == 6 { sess.hyperblaster_release_elapsed = None; }
                    sess.recoil_kick = 1.0;
                    sess.muzzle_flash_timer = 0.06;

                    if widx != 8 {
                        play_weapon_fire_sound(&mut self.sfx, widx, None);
                    }
                    if self.game_options.shell_ejection && matches!(widx, 0 | 1 | 2 | 4) {
                        sess.brass_sound_timer = Some(0.32);
                    }

                    let (dir, right, up) = camera_axes(self.cam_yaw, self.cam_pitch);
                    let hand_sign = handed_right_sign(sess.weapon_hand);
                    if wdef.is_projectile {
                        let is_grenade = widx == 3;
                        let now_sec = self.start_time.elapsed().as_secs_f32();
                        let spawn_pos = if widx == 6 {
                            std::array::from_fn(|i| {
                                (eye_pos[i] + right[i] * (6.0 * hand_sign) - if i == 2 { 8.0 } else { 0.0 }).round()
                            })
                        } else if widx == 8 {
                            [
                                eye_pos[0] + right[0] * (7.0 * hand_sign),
                                eye_pos[1] + right[1] * (7.0 * hand_sign),
                                eye_pos[2] - 8.0,
                            ]
                        } else if widx == 3 {
                            [
                                eye_pos[0] + dir[0] * 2.0 + right[0] * (7.0 * hand_sign),
                                eye_pos[1] + dir[1] * 2.0 + right[1] * (7.0 * hand_sign),
                                eye_pos[2] - 15.0,
                            ]
                        } else {
                            // Rocket Launcher (5) spawns at `(0, 0, viewheight)` (`FireWeaponRocketLauncher`).
                            eye_pos
                        };
                        // InitializeGrenadeProjectile (0x1005e9e0): forward * w_grenade_speed + up * 100.
                        let loft = if is_grenade { 100.0 } else { 0.0 };
                        sess.projectiles.push(crate::frontend::map_view::Projectile {
                            weapon_idx: widx,
                            pos: if widx == 8 { spawn_pos.map(f32::round) } else { spawn_pos },
                            vel: if widx == 8 { dir.map(|x| (x * sess.weapon_rules.sonic_speed).round()) } else { [
                                dir[0] * wdef.projectile_speed + up[0] * loft,
                                dir[1] * wdef.projectile_speed + up[1] * loft,
                                dir[2] * wdef.projectile_speed + up[2] * loft,
                            ] },
                            gravity: wdef.projectile_gravity,
                            bounce: is_grenade,
                            color: wdef.color,
                            ttl: crate::frontend::map_view::Projectile::initial_lifetime(widx),
                            in_water: false,
                            spawn_time: now_sec,
                            next_trail_time: now_sec + 0.05,
                            owner_bot: None,
                        });
                    } else if widx == 2 {
                        // Shotgun: `w_shotgun_nlead` pellets with `w_shotgun_hspread` / `w_shotgun_vspread`.
                        let right = right.map(|v| v * hand_sign);
                        if self.game_options.shell_ejection {
                            map.spawn_shell_casing(eye_pos, dir, right, up, true);
                        }
                        let nlead = sess.weapon_rules.shotgun_pellets.max(1);
                        let h_amp = sess.weapon_rules.shotgun_hspread as f32 / 8192.0;
                        let v_amp = sess.weapon_rules.shotgun_vspread as f32 / 8192.0;
                        let pellet_kick = sess.weapon_rules.kicks[2];
                        let mut seed = (self.start_time.elapsed().as_nanos() as u32) ^ 0x9e37_79b9;
                        let max_dist = crate::frontend::map_view::hitscan_max_distance(widx, &sess.weapon_rules);
                        for _ in 0..nlead {
                            let rx = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * h_amp;
                            let ry = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * v_amp;
                            let raw_pdir = [
                                dir[0] + right[0] * rx + up[0] * ry,
                                dir[1] + right[1] * rx + up[1] * ry,
                                dir[2] + right[2] * rx + up[2] * ry,
                            ];
                            let plen = (raw_pdir[0] * raw_pdir[0] + raw_pdir[1] * raw_pdir[1] + raw_pdir[2] * raw_pdir[2]).sqrt().max(1e-6);
                            let pdir = [raw_pdir[0] / plen, raw_pdir[1] / plen, raw_pdir[2] / plen];
                            if let Some(res) = map.apply_hitscan_ray_weapon(eye_pos, pdir, max_dist, dmg.max(1), pellet_kick, widx, &sess.weapon_rules) {
                                let hit = res.pos;
                                let (blood, oil, hit_actor, broke_now, hit_unbroken_breakable) =
                                    (res.blood, res.oil, res.hit_actor, res.broke_now, res.hit_unbroken_breakable);
                                if broke_now {
                                    play_breakable_sound(&mut self.sfx, map, hit);
                                }
                                if !blood && !oil && !hit_actor {
                                    let now_sec = self.start_time.elapsed().as_secs_f32();
                                    if !hit_unbroken_breakable {
                                        map.trigger_surface_flare_at_point(hit, 8.0, now_sec);
                                    }
                                    let hit_n = map.surface_normal_at_hit(eye_pos, hit, [-pdir[0], -pdir[1], -pdir[2]]);
                                    map.project_surface_mark(hit, hit_n, 8.0, crate::frontend::map_view::SurfaceMarkKind::Bullet, [1.0; 4]);
                                    map.spawn_bullet_water_bubbles(eye_pos, hit, now_sec);
                                    if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                        map.spawn_bullet_sparks(pdir, hit, hit_n, now_sec);
                                        self.sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                                    }
                                } else if (blood || oil) && !broke_now && self.game_options.show_blood {
                                    map.splatter_blood_nearby(hit, pdir, oil);
                                }
                                sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                                    pos: hit,
                                    beam_start: None,
                                    color: wdef.color,
                                    ttl: if blood || oil { 1.0 } else { 0.35 },
                                    size: if blood || oil { 1.5 } else { 3.0 },
                                    blood,
                                    oil,
                                    weapon_idx: Some(widx),
                                });
                            }
                        }
                    } else {
                        let right = right.map(|v| v * hand_sign);
                        if self.game_options.shell_ejection && matches!(widx, 0 | 1 | 4) {
                            map.spawn_shell_casing(eye_pos, dir, right, up, false);
                        }
                        let dir = {
                            let (base_hs, base_vs) = if sess.weapon_rules.og_inaccuracy && widx == 0 {
                                (sess.weapon_rules.pistol_hspread, sess.weapon_rules.pistol_vspread)
                            } else if sess.weapon_rules.og_inaccuracy && widx == 1 {
                                (sess.weapon_rules.machinegun_hspread, sess.weapon_rules.machinegun_vspread)
                            } else if widx == 7 {
                                (100, 100)
                            } else {
                                (0, 0)
                            };
                            let (hs, vs) = crate::frontend::map_view::hitscan_tactical_spread(
                                widx,
                                base_hs,
                                base_vs,
                                sess.velocity,
                                sess.weapon_rules.max_speed,
                                &sess.weapon_rules,
                            );
                            if hs != 0 || vs != 0 {
                                let mut seed = (self.start_time.elapsed().as_nanos() as u32) ^ 0x9e37_79b9;
                                let rx = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * (hs as f32 / 8192.0);
                                let ry = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * (vs as f32 / 8192.0);
                                let raw = [
                                    dir[0] + right[0] * rx + up[0] * ry,
                                    dir[1] + right[1] * rx + up[1] * ry,
                                    dir[2] + right[2] * rx + up[2] * ry,
                                ];
                                let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt().max(1e-6);
                                [raw[0] / len, raw[1] / len, raw[2] / len]
                            } else {
                                dir
                            }
                        };
                        let max_dist = crate::frontend::map_view::hitscan_max_distance(widx, &sess.weapon_rules);
                        if let Some(res) = map.apply_hitscan_ray_weapon(eye_pos, dir, max_dist, dmg, sess.weapon_rules.kicks[widx], widx, &sess.weapon_rules) {
                            let hit = res.pos;
                            let (blood, oil, hit_actor, broke_now, hit_unbroken_breakable) =
                                (res.blood, res.oil, res.hit_actor, res.broke_now, res.hit_unbroken_breakable);
                            if broke_now {
                                play_breakable_sound(&mut self.sfx, map, hit);
                            }
                        if !blood && !oil && !hit_actor {
                            let now_sec = self.start_time.elapsed().as_secs_f32();
                            if !hit_unbroken_breakable {
                                map.trigger_surface_flare_at_point(hit, 8.0, now_sec);
                            }
                            let hit_n = map.surface_normal_at_hit(eye_pos, hit, [-dir[0], -dir[1], -dir[2]]);
                            map.project_surface_mark(hit, hit_n, 8.0, crate::frontend::map_view::SurfaceMarkKind::Bullet, [1.0; 4]);
                            if widx != 7 {
                                map.spawn_bullet_water_bubbles(eye_pos, hit, now_sec);
                            }
                            if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                map.spawn_bullet_sparks(dir, hit, hit_n, now_sec);
                                self.sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                            }
                        } else if (blood || oil) && !broke_now && self.game_options.show_blood {
                            map.splatter_blood_nearby(hit, dir, oil);
                        }
                        let beam_start = if matches!(widx, 1 | 7) {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            let fire_elapsed = sess.weapon_fire_animation
                                .and_then(|(weapon, elapsed)| (weapon == widx).then(|| {
                                    if weapon == 6 {
                                        sess.hyperblaster_events.as_ref()
                                            .map_or(elapsed, |events| events.pose_elapsed(elapsed, map.view_weapon_frame_time(6)))
                                    } else {
                                        elapsed
                                    }
                                }));
                            let release_elapsed = match widx {
                                1 => sess.machinegun_release_elapsed,
                                6 => sess.hyperblaster_release_elapsed,
                                7 => sess.elektra_release_elapsed,
                                _ => None,
                            };
                            Some(map.view_weapon_barrel_world_pos(
                                widx,
                                crate::frontend::map_view::CameraBasis {
                                    eye: eye_pos,
                                    fwd: dir,
                                    right,
                                    up,
                                    fov: 90.0,
                                    aspect: 4.0 / 3.0,
                                },
                                crate::frontend::map_view::ViewWeaponPose {
                                    fire_elapsed,
                                    release_elapsed,
                                    shotgun_reload: sess.ammo[2] > 0,
                                },
                            ))
                        } else {
                            None
                        };
                        if widx == 7 && let Some(start) = beam_start {
                            let hit_n = map.surface_normal_at_hit(eye_pos, hit, [-dir[0], -dir[1], -dir[2]]);
                            map.spawn_pulser_ribbon_and_mark(start, hit, hit_n, self.start_time.elapsed().as_secs_f32());
                        }
                        sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                            pos: hit,
                            beam_start: if widx == 7 { None } else { beam_start },
                            color: wdef.color,
                            ttl: if blood || oil { 1.0 } else { 0.35 },
                            size: if blood || oil { 1.5 } else { 3.5 },
                            blood,
                            oil,
                            weapon_idx: Some(widx),
                        });
                        } else if widx == 7 {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            let fire_elapsed = sess.weapon_fire_animation
                                .and_then(|(weapon, elapsed)| (weapon == 7).then_some(elapsed));
                            let barrel = map.view_weapon_barrel_world_pos(
                                7,
                                crate::frontend::map_view::CameraBasis {
                                    eye: eye_pos,
                                    fwd: dir,
                                    right,
                                    up,
                                    fov: 90.0,
                                    aspect: 4.0 / 3.0,
                                },
                                crate::frontend::map_view::ViewWeaponPose {
                                    fire_elapsed,
                                    release_elapsed: sess.elektra_release_elapsed,
                                    shotgun_reload: sess.ammo[2] > 0,
                                },
                            );
                            let sky_end = [
                                eye_pos[0] + dir[0] * 4096.0,
                                eye_pos[1] + dir[1] * 4096.0,
                                eye_pos[2] + dir[2] * 4096.0,
                            ];
                            map.spawn_world_effect(
                                crate::frontend::map_view::WorldEffectKind::PulserRibbon,
                                barrel,
                                Some(sky_end),
                                self.start_time.elapsed().as_secs_f32(),
                            );
                        }
                    }
                } else if cost > 0 && sess.ammo[slot] < cost {
                    if widx == 6 {
                        sess.weapon_fire_animation = None;
                        sess.hyperblaster_events = None;
                        sess.hyperblaster_release_elapsed = Some(0.0);
                        self.sfx.play("weapon/hyperblaster/stop.wav");
                        if let Some(next_w) = best_available_weapon_on_empty(
                            &sess.owned_weapons, &sess.ammo, widx, &sess.weapon_rules,
                        ) {
                            request_weapon_switch(sess, next_w, map.view_weapon_frame_time(6));
                        }
                    } else {
                        trigger_empty_weapon_switch(sess, &mut self.sfx, widx, map.view_weapon_frame_time(widx));
                    }
                    break;
                }
            }
            if !matches!(sess.weapon_switch, Some(WeaponSwitchState::Holster { .. }))
                && attack && sess.active_weapon == 6 && sess.weapon_fire_animation.is_none()
                && sess.ammo[6] < crate::frontend::map_view::WEAPONS[6].ammo_per_shot && sess.fire_cooldown <= 0.0
                && hyperblaster_shots == 0 {
                trigger_empty_weapon_switch(sess, &mut self.sfx, 6, map.view_weapon_frame_time(6));
            }

            let now_sec = self.start_time.elapsed().as_secs_f32();
            let mut next_projectiles = Vec::with_capacity(sess.projectiles.len());
            let mut explosions: Vec<(usize, [f32; 3], [f32; 3], Option<usize>)> = Vec::new();
            // Rocket (0x1005f5f0) and HyperBlaster (0x1005e680) apply direct damage to a struck
            // SOLID_BSP target AFTER detonation splash if it survived.
            let mut direct_bsp_hits: Vec<(usize, bool, usize, i32)> = Vec::new();
            let drained_projectiles = std::mem::take(&mut sess.projectiles);
            for mut proj in drained_projectiles {
                let (step_dt, blaster_expired) = if matches!(proj.weapon_idx, 6 | 8) {
                    proj.blaster_step_time(dt)
                } else {
                    proj.ttl -= dt;
                    (dt, false)
                };
                proj.in_water = (map.point_contents(proj.pos) & 0x38) != 0;
                if matches!(proj.weapon_idx, 3 | 5) && now_sec >= proj.next_trail_time {
                    if proj.in_water {
                        map.spawn_bubble_puff(proj.pos, now_sec);
                    } else if self.game_options.smoke_trails {
                        let (radius, life) = if proj.weapon_idx == 3 { (50.0, 1.5) } else { (64.0, 2.0) };
                        map.spawn_smoke_puff(proj.pos, radius, now_sec, life);
                    }
                    proj.next_trail_time = now_sec + 0.05;
                }
                let settled = proj.bounce
                    && proj.vel == [0.0; 3]
                    && matches!(
                        map.trace_world_box(
                            proj.pos,
                            [proj.pos[0], proj.pos[1], proj.pos[2] - 1.0],
                            [-4.0; 3],
                            [4.0; 3],
                        ),
                        Ok(hit) if hit.start_solid || hit.fraction < 1.0
                    );
                if !settled {
                    proj.vel[2] -= proj.gravity * step_dt;
                }
                if !matches!(proj.weapon_idx, 6 | 8) && proj.ttl <= 0.0 {
                    if proj.bounce {
                        map.trigger_surface_flare_at_point(proj.pos, 30.0, now_sec);
                        map.project_surface_mark(proj.pos, [0.0, 0.0, 1.0], 30.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                        map.spawn_explosion_sprays(proj.pos, [0.0, 0.0, 1.0], proj.weapon_idx, now_sec);
                        map.spawn_explosion_debris(proj.pos, [0.0, 0.0, 1.0], proj.weapon_idx);
                        explosions.push((proj.weapon_idx, proj.pos, proj.color, proj.owner_bot));
                    }
                    continue;
                }
                if settled {
                    next_projectiles.push(proj);
                    continue;
                }
                let next_pos = [
                    proj.pos[0] + proj.vel[0] * step_dt,
                    proj.pos[1] + proj.vel[1] * step_dt,
                    proj.pos[2] + proj.vel[2] * step_dt,
                ];
                // Projectiles enter `trigger_teleport` (`TeleportEntityToTarget` 0x1006b420):
                // non-player entities redirect velocity horizontally along dest_yaw clamped to
                // max_speed (or zero if max_speed <= 0) and play tele_in / tele_out sounds.
                if let Some(tp) = map.check_teleport_segment(proj.pos, next_pos, 4.0) {
                    let old_pos = proj.pos;
                    proj.pos = tp.dest_origin;
                    if let Some(max_spd) = tp.max_speed.filter(|&s| s > 0.0) {
                        let cur_spd = (proj.vel[0] * proj.vel[0]
                            + proj.vel[1] * proj.vel[1]
                            + proj.vel[2] * proj.vel[2])
                            .sqrt()
                            .min(max_spd);
                        let dyaw = tp.dest_yaw.to_radians();
                        proj.vel = [dyaw.cos() * cur_spd, dyaw.sin() * cur_spd, 0.0];
                    } else {
                        proj.vel = [0.0; 3];
                    }
                    self.sfx.play_at("misc/tele_in.wav", old_pos, 0.8);
                    self.sfx.play_at("misc/tele_out.wav", tp.dest_origin, 0.8);
                    map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::TeleOut, old_pos, None, now_sec);
                    map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::TeleOut, tp.dest_origin, None, now_sec);
                    next_projectiles.push(proj);
                    continue;
                }
                let delta = std::array::from_fn::<_, 3, _>(|i| next_pos[i] - proj.pos[i]);
                let distance = delta.iter().map(|v| v * v).sum::<f32>().sqrt();
                // Arcade w_missile_size is 8; the original blaster uses half
                // that value as each extent. Rules overrides are not yet loaded.
                let wall_hit = if proj.weapon_idx == 6 || proj.weapon_idx == 8 {
                    match map.trace_world_box(proj.pos, next_pos, [-4.0; 3], [4.0; 3]) {
                        Ok(hit) if hit.start_solid || hit.fraction < 1.0 => {
                            let fraction = if hit.start_solid { 0.0 } else { hit.fraction.clamp(0.0, 1.0) };
                            Some(std::array::from_fn(|i| proj.pos[i] + delta[i] * fraction))
                        }
                        Ok(_) => None,
                        Err(_) => map.trace_ray(proj.pos, delta.map(|v| v / distance.max(1e-6)), distance),
                    }
                } else { None };
                let bot_distance = wall_hit.map(|hit| {
                    (0..3).map(|i| (hit[i] - proj.pos[i]).powi(2)).sum::<f32>().sqrt()
                }).unwrap_or(distance);
                if proj.weapon_idx == 8 {
                    // Touch only creates the volume. No bullet hit, blood spray or blaster decal.
                    let limit = if wall_hit.is_some() { bot_distance / distance.max(1e-6) } else { 1.0 };
                    let player = (sess.health > 0 && proj.owner_bot.is_some()).then_some(sess.feet_pos);
                    let actor = map.sonic_actor_hit(proj.pos, next_pos, limit, proj.owner_bot, player);
                    let dir = delta.map(|v| v / distance.max(1e-6));
                    let range = actor.map_or(bot_distance, |p|
                        (0..3).map(|i| (p[i] - proj.pos[i]).powi(2)).sum::<f32>().sqrt());
                    let bsp_damage = sess.weapon_rules.damages[6];
                    let button = map.damage_button_ray(proj.pos, dir, range, bsp_damage);
                    let breakable = map.damage_breakable_ray(proj.pos, dir, range, bsp_damage);
                    if let Some((hit, true)) = breakable {
                        play_breakable_sound(&mut self.sfx, map, hit);
                    }
                    if let Some(hit) = breakable.map(|b| b.0).or(button).or(actor) {
                        explosions.push((8, hit, proj.color, proj.owner_bot));
                    } else if let Some(hit) = wall_hit {
                        if !map.sonic_sky(proj.pos, next_pos) {
                            explosions.push((8, hit, proj.color, proj.owner_bot));
                        }
                    } else if blaster_expired {
                        explosions.push((8, next_pos, proj.color, proj.owner_bot));
                    } else {
                        proj.pos = next_pos;
                        next_projectiles.push(proj);
                    }
                    continue;
                }
                let direct_damage = if matches!(proj.weapon_idx, 3 | 5) { 1 }
                    else { sess.weapon_rules.damages[proj.weapon_idx] };
                let bot_hit = if proj.weapon_idx == 6 {
                    let wall_fraction = if wall_hit.is_some() && distance > 1e-6 {
                        bot_distance / distance
                    } else if wall_hit.is_some() { 0.0 } else { 1.0 };
                    map.damage_bot_blaster_kind_ignoring(proj.pos, next_pos, wall_fraction, direct_damage, proj.owner_bot)
                } else {
                    map.damage_bot_ray_kind_ignoring(proj.pos, delta, bot_distance, direct_damage, proj.owner_bot)
                };
                let proj_dir = if distance > 1e-6 {
                    delta.map(|v| v / distance)
                } else {
                    [0.0, 0.0, 1.0]
                };
                if sess.health > 0 && proj.owner_bot.is_some()
                    && distance > 1e-4
                    && let Some(player_dist) = crate::frontend::map_view::player_ray_distance(proj.pos, proj_dir, sess.feet_pos, bot_distance)
                {
                    let hit = std::array::from_fn(|i| proj.pos[i] + proj_dir[i] * player_dist);
                    if !sess.god && !matches!(proj.weapon_idx, 3 | 5 | 8) {
                        let raw_dmg = (sess.weapon_rules.damages[proj.weapon_idx] / 3).max(6);
                        let dmg = if sess.boomer_timer > 0.0 { raw_dmg * 2 } else { raw_dmg };
                        let view_height = crate::frontend::map_view::PLAYER_EYE_HEIGHT;
                        let (loc, mult) = if sess.weapon_rules.tactical_mode {
                            crate::frontend::map_view::tactical_hit_location_and_multiplier(hit[2], sess.feet_pos[2], view_height)
                        } else {
                            (0, 1.0)
                        };
                        let absorbed = crate::frontend::map_view::apply_armor_absorption(
                            dmg,
                            &mut sess.armor,
                            sess.weapon_rules.tactical_mode,
                            loc,
                        );
                        let take = (dmg - absorbed).max(0);
                        if take > 0 {
                            let body_group = crate::frontend::map_view::hit_group_for_bot_hit(
                                proj.pos,
                                sess.feet_pos,
                                self.cam_yaw + 90.0,
                                view_height,
                            );
                            crate::frontend::map_view::apply_body_group_damage(
                                &mut sess.body_group_damage,
                                &mut sess.body_group_levels,
                                take as f32,
                                Some(body_group),
                            );
                        }
                        let final_dmg = if sess.weapon_rules.tactical_mode && take > 0 {
                            ((take as f32) * mult).round().max(1.0) as i32
                        } else {
                            take
                        };
                        sess.health -= final_dmg;
                        if final_dmg > 0 {
                            let (pk, rk) = crate::frontend::map_view::compute_directional_damage_kick(
                                sess.health,
                                final_dmg,
                                Some(proj.pos),
                                sess.feet_pos,
                                self.cam_yaw,
                                self.cam_pitch,
                            );
                            sess.damage_view_kick = (pk, rk, 0.5);
                    sess.damage_indicator = Some((pk, rk, 0.75));
                        }
                        if sess.weapon_rules.tactical_mode && take > 0 && loc < 4 {
                            let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                            let max_bleed = sess.weapon_rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                            sess.tactical_organ_damage[loc] = (f32::from(sess.tactical_organ_damage[loc]) + take as f32).min(max_dmg) as i16;
                            sess.tactical_bleed[loc] = (f32::from(sess.tactical_bleed[loc]) + take as f32).min(max_bleed) as i8;
                        }
                        if self.game_options.show_blood {
                            map.trigger_screen_blood(now_sec);
                        }
                        if sess.health <= 0 {
                            begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
                            let mod_key = match proj.weapon_idx {
                                1 => "MOD3",
                                2 => "MOD4",
                                3 => "MOD6",
                                4 => "MOD5",
                                5 => "MOD8",
                                6 => "MOD9",
                                7 => "MOD11",
                                8 => "MOD10",
                                _ => "MOD2",
                            };
                            let mod_txt = self.sub_menu.localization.get_or(mod_key, b"Killed by a bot.");
                            death_msg = Some(mod_txt.to_vec());
                        } else {
                            play_player_pain_sound(&mut self.sfx, sess);
                        }
                    }
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                    continue;
                }
                let (breakable_hit, button_hit) = if bot_hit.is_none() {
                    let brk = map.trace_breakable_ray(proj.pos, proj_dir, bot_distance);
                    let btn = map.trace_button_ray(proj.pos, proj_dir, bot_distance);
                    let brk_first = match (brk, btn) {
                        (Some((_, bd, _)), Some((_, td, _))) => bd <= td,
                        (Some(_), None) => true,
                        _ => false,
                    };
                    if brk_first {
                        (brk, None)
                    } else {
                        (None, btn)
                    }
                } else {
                    (None, None)
                };
                if let Some((hit, robotic)) = bot_hit {
                    sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                        pos: hit,
                        beam_start: None,
                        color: if robotic { [0.08, 0.07, 0.05] } else { [0.55, 0.015, 0.01] },
                        ttl: 1.0,
                        size: 1.5,
                        blood: !robotic,
                        oil: robotic,
                        weapon_idx: Some(proj.weapon_idx),
                    });
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if let Some((idx, _, hit)) = breakable_hit {
                    let normal = [-proj_dir[0], -proj_dir[1], -proj_dir[2]];
                    if proj.weapon_idx == 6 {
                        map.project_surface_mark(hit, normal, 16.0, crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                        map.spawn_hb_exp_wave(hit, normal, now_sec);
                    } else if proj.weapon_idx == 3 {
                        map.project_surface_mark(hit, normal, 30.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    } else if proj.weapon_idx == 5 {
                        map.project_surface_mark(hit, normal, 50.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    }
                    if matches!(proj.weapon_idx, 3 | 5 | 6) {
                        map.spawn_explosion_sprays(hit, normal, proj.weapon_idx, now_sec);
                        map.spawn_explosion_debris(hit, normal, proj.weapon_idx);
                    }
                    let exp_idx = explosions.len();
                    if matches!(proj.weapon_idx, 5 | 6) {
                        direct_bsp_hits.push((exp_idx, true, idx, sess.weapon_rules.damages[proj.weapon_idx]));
                    } else {
                        let _ = map.damage_breakable_ray(proj.pos, proj_dir, bot_distance, direct_damage);
                    }
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if let Some((idx, _, hit)) = button_hit {
                    let normal = [-proj_dir[0], -proj_dir[1], -proj_dir[2]];
                    if proj.weapon_idx == 6 {
                        map.project_surface_mark(hit, normal, 16.0, crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                        map.spawn_hb_exp_wave(hit, normal, now_sec);
                    } else if proj.weapon_idx == 3 {
                        map.project_surface_mark(hit, normal, 30.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    } else if proj.weapon_idx == 5 {
                        map.project_surface_mark(hit, normal, 50.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    }
                    if matches!(proj.weapon_idx, 3 | 5 | 6) {
                        map.spawn_explosion_sprays(hit, normal, proj.weapon_idx, now_sec);
                        map.spawn_explosion_debris(hit, normal, proj.weapon_idx);
                    }
                    let exp_idx = explosions.len();
                    if matches!(proj.weapon_idx, 5 | 6) {
                        direct_bsp_hits.push((exp_idx, false, idx, sess.weapon_rules.damages[proj.weapon_idx]));
                    } else {
                        let _ = map.damage_button_ray(proj.pos, proj_dir, bot_distance, direct_damage);
                    }
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if let Some(hit) = wall_hit {
                    let normal = map.surface_normal_at_hit(proj.pos, next_pos, [-proj_dir[0], -proj_dir[1], -proj_dir[2]]);
                    map.trigger_surface_flare_at_point(hit, 30.0, now_sec);
                    map.project_surface_mark(hit, normal, 16.0, crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                    map.spawn_hb_exp_wave(hit, normal, now_sec);
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if proj.bounce {
                    // Match EntityMoveTrajectoryWithCollision (0x1004bb30) & GrenadeBounceTouchCallback (0x1005ecd0).
                    let trace = map.trace_world_box(proj.pos, next_pos, [-4.0; 3], [4.0; 3]);
                    if let Ok(hit) = trace && hit.fraction < 1.0 {
                        let n = hit.normal;
                        if map.trace_world_sky_hit(proj.pos, next_pos) && n[2] != -1.0 {
                            continue;
                        }
                        let frac = hit.fraction.clamp(0.0, 1.0);
                        let hit_pos: [f32; 3] = std::array::from_fn(|i| proj.pos[i] + delta[i] * frac);
                        if crate::frontend::map_view::Projectile::bounce_grenade(&mut proj.vel, n) {
                            proj.pos = hit_pos;
                        } else {
                            proj.pos = std::array::from_fn(|i| hit_pos[i] + n[i]);
                            self.sfx.play_variant_at(&["weapon/gl/Hgrenb1a.wav", "weapon/gl/Hgrenb2a.wav"], proj.pos, 1.0);
                        }
                        next_projectiles.push(proj);
                    } else if map.point_solid(next_pos) {
                        let mut hit_floor = false;
                        for axis in 0..3 {
                            let mut probe = proj.pos;
                            probe[axis] = next_pos[axis];
                            if map.point_solid(probe) {
                                if axis == 2 && proj.vel[2] < 0.0 {
                                    hit_floor = true;
                                }
                                proj.vel[axis] = -proj.vel[axis] * 0.65;
                            } else {
                                proj.pos[axis] = next_pos[axis];
                            }
                        }
                        let speed = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2]).sqrt();
                        if hit_floor && speed < 40.0 {
                            proj.vel = [0.0; 3];
                        } else {
                            self.sfx.play_variant_at(&["weapon/gl/Hgrenb1a.wav", "weapon/gl/Hgrenb2a.wav"], proj.pos, 1.0);
                        }
                        next_projectiles.push(proj);
                    } else {
                        proj.pos = next_pos;
                        next_projectiles.push(proj);
                    }
                } else if map.point_solid(next_pos) {
                    if map.trace_world_sky_hit(proj.pos, next_pos) {
                        continue;
                    }
                    let (mark_kind, mark_rad) = match proj.weapon_idx {
                        3 => (crate::frontend::map_view::SurfaceMarkKind::Burn, 30.0),
                        5 => (crate::frontend::map_view::SurfaceMarkKind::Burn, 50.0),
                        6 => (crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, 16.0),
                        _ => (crate::frontend::map_view::SurfaceMarkKind::Bullet, 8.0),
                    };
                    let normal = map.surface_normal_at_hit(proj.pos, next_pos, [-proj_dir[0], -proj_dir[1], -proj_dir[2]]);
                    map.project_surface_mark(proj.pos, normal, mark_rad, mark_kind, [1.0; 4]);
                    if proj.weapon_idx == 6 {
                        map.spawn_hb_exp_wave(proj.pos, normal, now_sec);
                    }
                    map.spawn_explosion_sprays(proj.pos, normal, proj.weapon_idx, now_sec);
                    map.spawn_explosion_debris(proj.pos, normal, proj.weapon_idx);
                    explosions.push((proj.weapon_idx, proj.pos, proj.color, proj.owner_bot));
                } else if blaster_expired {
                    map.spawn_explosion_sprays(next_pos, [0.0, 0.0, 1.0], proj.weapon_idx, now_sec);
                    explosions.push((proj.weapon_idx, next_pos, proj.color, proj.owner_bot));
                } else {
                    proj.pos = next_pos;
                    next_projectiles.push(proj);
                }
            }
            sess.projectiles = next_projectiles;
            for pos in map.take_brass_sounds() {
                self.sfx.play_at("weapon/brass.wav", pos, 0.7);
            }
            for pos in map.take_gib_sounds() {
                self.sfx.play_at("misc/gib_sound.wav", pos, 1.0);
            }

            let mut existing_clouds = sess.sonic_clouds.len();
            for (exp_idx, (widx, exp_pos, color, owner_bot)) in explosions.into_iter().enumerate() {
                if widx == 8 {
                    map.spawn_sonic_cloud(exp_pos, sess.weapon_rules.sonic_life_time);
                    sess.sonic_clouds.push(crate::frontend::map_view::SonicCloud::new(
                        exp_pos, owner_bot, &sess.weapon_rules));
                    continue;
                } else if matches!(widx, 3 | 5 | 6) {
                    let owner_boomer = match owner_bot {
                        Some(b) => map.bots.get(b).is_some_and(|bot| bot.boomer_timer > 0.0),
                        None => sess.boomer_timer > 0.0,
                    };
                    let (splash_r, base_splash_dmg) = match widx {
                        3 => (sess.weapon_rules.grenade_radius, sess.weapon_rules.damages[widx]),
                        5 => (sess.weapon_rules.missile_radius, sess.weapon_rules.damages[widx]),
                        // `DetonateProjectileType28` (0x1005e770): 20u splash damage (MOD 9).
                        6 => (20.0, sess.weapon_rules.damages[widx]),
                        _ => unreachable!(),
                    };
                    // ApplyEntityDamageAndKnockback (0x101131e0, 0x10156898 = 4.0): Boomer 4x outgoing.
                    let splash_dmg = if owner_boomer { base_splash_dmg * 4 } else { base_splash_dmg };
                    let splash_kills = map.damage_bots_splash_with_rules(exp_pos, splash_r, splash_dmg, owner_bot, &sess.weapon_rules);
                    map.damage_player_corpses_splash(exp_pos, splash_r, splash_dmg);
                    for broken_pos in map.damage_breakables_splash(exp_pos, splash_r, splash_dmg) {
                        play_breakable_sound(&mut self.sfx, map, broken_pos);
                    }
                    map.damage_buttons_splash(exp_pos, splash_r, splash_dmg);
                    for &(_, is_brk, target_idx, base_direct_dmg) in direct_bsp_hits.iter().filter(|e| e.0 == exp_idx) {
                        let direct_dmg = if owner_boomer { base_direct_dmg * 4 } else { base_direct_dmg };
                        if is_brk {
                            if let Some(broken_pos) = map.damage_breakable_direct_if_alive(target_idx, exp_pos, direct_dmg) {
                                play_breakable_sound(&mut self.sfx, map, broken_pos);
                            }
                        } else {
                            map.damage_button_direct_if_alive(target_idx, direct_dmg);
                        }
                    }
                    for (attacker, target) in splash_kills {
                        let kname = map.bots[attacker].roster.option(b"n").unwrap_or(&map.bots[attacker].roster.logic);
                        let msg = if attacker == target {
                            let mod_txt = self.sub_menu.localization.get_or("MOD19", b"killed self");
                            concat_bytes(&[kname, b" ", mod_txt])
                        } else {
                            let vname = map.bots[target].roster.option(b"n").unwrap_or(&map.bots[target].roster.logic);
                            let mod_key = match widx {
                                3 => "MOD6",
                                5 => "MOD8",
                                6 => "MOD9",
                                _ => "MOD2",
                            };
                            let mod_txt = self.sub_menu.localization.get_or(mod_key, b"killed");
                            concat_bytes(&[vname, b" ", mod_txt, b" ", kname])
                        };
                        self.hud_feed.push((msg, self.scr_centertime));
                        if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
                    }
                }
                sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                    pos: exp_pos,
                    beam_start: None,
                    color,
                    ttl: 0.45,
                    size: if widx == 6 { 5.5 } else { 12.0 },
                    blood: false,
                    oil: false,
                    weapon_idx: Some(widx),
                });
                match widx {
                    3 => self.sfx.play_variant_at(&["weapon/gl/expl.wav", "weapon/gl/expl_1.wav"], exp_pos, 1.0),
                    5 => self.sfx.play_variant_at(&["weapon/rl/rl_expl_1.wav", "weapon/rl/rl_expl_2.wav"], exp_pos, 1.0),
                    6 => self.sfx.play_variant_at(&["weapon/hyperblaster/expl.wav", "weapon/hyperblaster/expl_2.wav"], exp_pos, 1.0),
                    _ => {}
                }

                // Splash knockback & damage for explosives matching ApplyRadiusDamageToEntities (0x10113e50).
                if sess.health > 0 && matches!(widx, 3 | 5 | 6) {
                    let is_self = owner_bot.is_none();
                    let owner_boomer = match owner_bot {
                        Some(b) => map.bots.get(b).is_some_and(|bot| bot.boomer_timer > 0.0),
                        None => sess.boomer_timer > 0.0,
                    };
                    let (splash_r, base_splash_dmg) = match widx {
                        3 => (sess.weapon_rules.grenade_radius, sess.weapon_rules.damages[widx]),
                        5 => (sess.weapon_rules.missile_radius, sess.weapon_rules.damages[widx]),
                        6 => (20.0, sess.weapon_rules.damages[widx]),
                        _ => unreachable!(),
                    };
                    let splash_dmg_in = if owner_boomer { base_splash_dmg * 4 } else { base_splash_dmg };
                    if let Some((raw_splash, vel_delta)) = map.player_splash_damage_and_knockback(
                        exp_pos,
                        splash_r,
                        splash_dmg_in,
                        sess.feet_pos,
                        is_self,
                        sess.boomer_timer > 0.0,
                        &sess.weapon_rules,
                    ) {
                        sess.velocity[0] += vel_delta[0];
                        sess.velocity[1] += vel_delta[1];
                        sess.velocity[2] += vel_delta[2];
                        if vel_delta[2] > 50.0 {
                            sess.on_ground = false;
                        }
                        let raw_splash = if sess.god { 0 } else { raw_splash };
                        let absorbed = crate::frontend::map_view::apply_armor_absorption(
                            raw_splash,
                            &mut sess.armor,
                            sess.weapon_rules.tactical_mode,
                            0,
                        );
                        let splash_dmg = (raw_splash - absorbed).max(0);
                        if splash_dmg > 0 {
                            if sess.weapon_rules.tactical_mode {
                                // `ApplyEntityDamageAndKnockback` (0x101131e0) height-based hitgroup selection
                                let (loc, _) = crate::frontend::map_view::tactical_hit_location_and_multiplier(
                                    exp_pos[2],
                                    sess.feet_pos[2],
                                    crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                                );
                                let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                                sess.tactical_organ_damage[loc] =
                                    (f32::from(sess.tactical_organ_damage[loc]) + splash_dmg as f32).min(max_dmg) as i16;
                            }
                            sess.health -= splash_dmg;
                            crate::frontend::map_view::apply_body_group_damage(
                                &mut sess.body_group_damage,
                                &mut sess.body_group_levels,
                                splash_dmg as f32,
                                None,
                            );
                            if sess.health <= 0 {
                                if is_self {
                                    sess.frags = sess.frags.saturating_sub(1);
                                    death_msg = Some(self.sub_menu.localization.get_or("MOD19", b"Killed by own explosion.").to_vec());
                                } else {
                                    let mod_key = match widx {
                                        3 => "MOD6",
                                        5 => "MOD8",
                                        6 => "MOD9",
                                        _ => "MOD2",
                                    };
                                    death_msg = Some(self.sub_menu.localization.get_or(mod_key, b"Killed by an explosion.").to_vec());
                                }
                                begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
                            } else {
                                play_player_pain_sound(&mut self.sfx, sess);
                            }
                        }
                    }
                }
            }

            // The visual cloud starts on impact; the volume's think clock starts there too.
            let mut active = std::mem::take(&mut sess.sonic_clouds);
            active.retain_mut(|cloud| {
                use crate::frontend::map_view::{SonicStage, WorldEffectKind};
                let elapsed = if existing_clouds > 0 {
                    existing_clouds -= 1;
                    dt
                } else { 0.0 };
                let Some(event) = cloud.advance(elapsed, sess.weapon_rules.sonic_life_time) else { return true };
                match event {
                    SonicStage::Damage => cloud.trace(map),
                    SonicStage::Burst => {
                        map.spawn_world_effect(WorldEffectKind::ShockWave, cloud.origin, None, now_sec);
                        self.sfx.play_at("weapon/supersonic/expl.wav", cloud.origin, 1.0);
                    }
                    SonicStage::Wait => return true,
                    SonicStage::Wind => {}
                    SonicStage::Remove => return false,
                }
                cloud.grenades(map, event, dt, &sess.weapon_rules, &mut sess.projectiles);
                for broken_pos in cloud.objects(map, event, &sess.weapon_rules) {
                    play_breakable_sound(&mut self.sfx, map, broken_pos);
                }
                cloud.bots(map, event, dt, &sess.weapon_rules, &mut alive_before_player_fire);
                if sess.health > 0 && !sess.noclip {
                    let (raw, quake) = cloud.affect(map, event, 0, sess.feet_pos, &mut sess.velocity,
                        &mut sess.on_ground, dt, &sess.weapon_rules);
                    if quake > 0.0 {
                        // Approximate conversion from player-state flQuakeKick to native view recoil.
                        sess.recoil_kick = sess.recoil_kick.max((quake / 400.0).min(8.0));
                    }
                    let raw = if sess.god { 0 } else { raw };
                    let take = raw - crate::frontend::map_view::apply_armor_absorption(
                        raw, &mut sess.armor, sess.weapon_rules.tactical_mode, 0);
                    if take > 0 {
                        sess.health -= take;
                        crate::frontend::map_view::apply_body_group_damage(
                            &mut sess.body_group_damage, &mut sess.body_group_levels, take as f32, None);
                        if sess.weapon_rules.tactical_mode {
                            let cap = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                            sess.tactical_organ_damage[0] = (sess.tactical_organ_damage[0] as f32 + take as f32).min(cap) as i16;
                        }
                        if sess.health <= 0 {
                            if let Some(owner) = cloud.owner {
                                if let Some(bot) = map.bots.get_mut(owner) {
                                    bot.frags = bot.frags.saturating_add(1);
                                }
                            } else {
                                sess.frags = sess.frags.saturating_sub(1);
                                death_msg = Some(self.sub_menu.localization.get_or("MOD19", b"Killed by own explosion.").to_vec());
                            }
                            begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
                        }
                    }
                }
                true
            });
            sess.sonic_clouds = active;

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
                sess.view_origin_spring.step(self.cam_pos, sess.velocity, dt)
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
            for (path, pos) in bot_attacks.surface_sounds {
                self.sfx.play_at(path, pos, 0.85);
            }
            if let Some(msg) = death_msg {
                self.push_console_line(msg);
            }
        }
    }
}
