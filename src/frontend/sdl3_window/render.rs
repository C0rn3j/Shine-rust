mod pulses;
mod sub_windows;

use std::time::Instant;

use pulses::{Control, world_viewport};
pub(super) use pulses::MenuPulses;
use super::ffi::*;
use super::gl_textures::*;
use super::session::*;
use super::settings::*;
use super::*;

impl Sdl3Window {
    pub fn clear_and_swap(&mut self) {
        unsafe { self.set_game_viewport(); }
        let dt = self.last_frame_time.elapsed().as_secs_f32().min(0.1);
        self.last_frame_time = Instant::now();
        let menu_time = self.start_time.elapsed().as_secs_f64();
        if (self.active_map.is_none() || self.pause_menu_open || self.quit_confirm_open)
            && let Some(bg) = &mut self.window_background
        {
            unsafe { bg.update(menu_time); }
        }
        if let Some(sess) = &mut self.game_session {
            sess.presentation.announcement_remaining = (sess.presentation.announcement_remaining - dt).max(0.0);
        }
        if dt > 0.0001 {
            let inst_fps = 1.0 / dt;
            self.fps_smoothed = if self.fps_smoothed <= 0.0 {
                inst_fps
            } else {
                self.fps_smoothed * 0.9 + inst_fps * 0.1
            };
        }
        // Keep menu/notification timers on wall time. Map effects and moving
        // geometry share the demo timeline, including fixed-step timedemos.
        let demo_time = self.demo_player.as_ref().map(|player| {
            self.demo_last_snapshot.as_ref().map_or(0.0, |snap| player.scene_time(snap))
        });
        let demo_shot = self.demo_player.as_ref().and_then(|player| {
            let snap = self.demo_last_snapshot.as_ref()?;
            let shot = player.local_shot()?;
            (snap.player.active_weapon() == i16::from(shot.weapon) && shot.weapon < 9)
                .then(|| (shot, player.presentation_time(snap)))
        });
        let demo_flash = if self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.active_weapon() == 1) {
            self.demo_view.mg_flash_remaining > 0.0
        } else {
            demo_shot.is_some_and(|(shot, now)| shot.age(now) < 0.06)
        };
        let elektra_ft = self.active_map.as_ref().map_or(0.033, |m| m.view_weapon_frame_time(7));
        let elektra_firing = self.game_session.as_ref().is_some_and(|s| {
            let p = s.local_player();
            elektra_loop_should_play(self.active_map.is_some(), self.mouse_left_held,
                self.console_open, s.match_result().is_some(), p.noclip, p.active_weapon, p.ammo[7],
                p.weapon_fire_animation, elektra_ft)
        });
        if let Some(map) = self.active_map.as_mut() {
            map.set_rotator_time(demo_time.unwrap_or_else(|| self.start_time.elapsed().as_secs_f32()));
        }
        if demo_time.is_none() && !self.pause_menu_open && !self.game_session.as_ref().is_some_and(|s| s.match_result().is_some()) {
            self.update_player_movement(dt);
        }
        // Effects spawned during update_player_movement() timestamp with a newer elapsed clock.
        let time_sec = self.start_time.elapsed().as_secs_f32();
        #[cfg(test)]
        let time_sec = demo_capture::HUD_TIME.get().unwrap_or(time_sec);
        let finished = if let (Some(sess), Some(map)) = (&self.game_session, &self.active_map) {
            let ms = &sess.match_state;
            let p = sess.local_player();
            if ms.match_outcome.is_none()
                && (ms.mission_index.is_some() || ms.task_type.eq_ignore_ascii_case("Domination"))
            {
                let mission_index = ms.mission_index;
                let timed_out = ms.time_limit_secs.is_some_and(|tl| tl > 0.0 && ms.match_elapsed >= tl);
                let points = if ms.task_type.eq_ignore_ascii_case("Domination") {
                    Some(map.dom_scores)
                } else if ms.task_type.eq_ignore_ascii_case("Assault") {
                    Some(ms.ctf.as_ref().map_or([0, 0], |game| game.captures))
                } else { None };
                let limit_result = if is_tdm_task_type(&ms.task_type) {
                    let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                    let (blue, red) = preview_team_scores(p.frags, &bots);
                    team_match_result(ms.score_limit, blue, red)
                } else if is_dm_task_type(&ms.task_type) {
                    deathmatch_result(ms.score_limit, p.frags, map.bots.iter().map(|bot| bot.frags))
                } else if ms.task_type.eq_ignore_ascii_case("CTF") {
                    ms.ctf.as_ref().and_then(|ctf| team_match_result(ms.score_limit, ctf.captures[0], ctf.captures[1]))
                } else { None };
                if let Some(scores) = points {
                    point_match_result(ms.score_limit, scores, timed_out)
                        .map(|(result, key)| (result, key, mission_index))
                } else if let Some(res) = limit_result {
                    Some((res, "FragLimitHit", mission_index))
                } else if timed_out {
                    let res = if is_tdm_task_type(&ms.task_type) {
                        let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                        let (blue, red) = preview_team_scores(p.frags, &bots);
                        match blue.cmp(&red) {
                            std::cmp::Ordering::Greater => MatchResult::Win,
                            std::cmp::Ordering::Less => MatchResult::Loss,
                            std::cmp::Ordering::Equal => MatchResult::Draw,
                        }
                    } else if ms.task_type.eq_ignore_ascii_case("CTF") {
                        ms.ctf.as_ref().map_or(MatchResult::Draw, |ctf| match ctf.captures[0].cmp(&ctf.captures[1]) {
                            std::cmp::Ordering::Greater => MatchResult::Win,
                            std::cmp::Ordering::Less => MatchResult::Loss,
                            std::cmp::Ordering::Equal => MatchResult::Draw,
                        })
                    } else {
                        let best_bot = map.bots.iter().map(|bot| bot.frags).max().unwrap_or(i32::MIN);
                        match p.frags.cmp(&best_bot) {
                            std::cmp::Ordering::Greater => MatchResult::Win,
                            std::cmp::Ordering::Less => MatchResult::Loss,
                            std::cmp::Ordering::Equal => MatchResult::Draw,
                        }
                    };
                    Some((res, "TimeLimitHit", mission_index))
                } else {
                    None
                }
            } else { None }
        } else { None };
        if let Some((result, reason_key, mission)) = finished {
            let sess = self.game_session.as_mut().unwrap();
            sess.set_local_match_result(result, reason_key);
            if sess.match_state.task_type.eq_ignore_ascii_case("Domination") {
                sess.presentation.announcement_remaining = 1.0;
            }
            self.keys_held.clear();
            self.input_accumulator.clear();
            self.mouse_left_held = false;
            self.mouse_look_dragging = false;
            self.console_open = false;
            self.set_relative_mouse(false);
            self.sfx.stop_all_loops();
            if result == MatchResult::Win && let Some(mission) = mission {
                if let Some(next) = self.sub_menu.missions.get(mission + 1) {
                    let key = mission_progress_key(next).to_vec();
                    self.sub_menu.unlocked_missions.insert(key.clone());
                    self.sub_menu.selected_mission = mission + 1;
                    let saved = native_progress_dir().ok_or_else(|| std::io::Error::other("no user data directory"))
                        .and_then(|dir| persist_mission_unlock(&dir, &key));
                    self.sub_menu.status_line = match saved {
                        Ok(()) => "Next mission unlocked.".to_string(),
                        Err(e) => format!("Next mission unlocked for this session; saving failed: {e}"),
                    };
                } else if let Some(sdir) = find_data_subdir("Scripts") {
                    if let Some(win_bytes) = read_script_file_ci_for_language(&sdir, "winMission1.txt", &self.sub_menu.language)
                        .or_else(|| read_script_file_ci_for_language(&sdir, "winMission2.txt", &self.sub_menu.language))
                    {
                        let txt = String::from_utf8_lossy(&win_bytes).trim().replace('\r', "");
                        if !txt.is_empty() {
                            self.sub_menu.status_line = txt;
                        }
                    }
                }
            }
        }
        self.sfx.update_elektra_loop(elektra_firing && self.game_session.as_ref()
            .is_some_and(|s| s.match_result().is_none() && s.local_player().active_weapon == 7));
        let hyperblaster_firing = self.game_session.as_ref().is_some_and(|s| {
            let p = s.local_player();
            hyperblaster_loop_should_play(self.active_map.is_some(), self.console_open,
                s.match_result().is_some(), p.noclip, p.active_weapon, p.weapon_fire_animation,
                p.hyperblaster_events.as_ref())
        });
        self.sfx.update_hyperblaster_loop(hyperblaster_firing);
        self.sfx.set_listener(self.cam_pos, self.cam_yaw);
        let (rocket_pos, supersonic_pos) = self.game_session.as_ref()
            .filter(|s| self.active_map.is_some() && !self.console_open && s.match_result().is_none())
            .map(|s| {
                let listener = self.cam_pos;
                let dist_sq = |p: [f32; 3]| -> f32 {
                    (p[0] - listener[0]).powi(2) + (p[1] - listener[1]).powi(2) + (p[2] - listener[2]).powi(2)
                };
                let mut best_rocket: Option<(f32, [f32; 3])> = None;
                let mut best_supersonic: Option<(f32, [f32; 3])> = None;
                for p in &s.match_state.projectiles {
                    let d2 = dist_sq(p.pos);
                    if p.weapon_idx == 5 && best_rocket.is_none_or(|(bd, _)| d2 < bd) {
                        best_rocket = Some((d2, p.pos));
                    } else if p.weapon_idx == 8 && best_supersonic.is_none_or(|(bd, _)| d2 < bd) {
                        best_supersonic = Some((d2, p.pos));
                    }
                }
                (best_rocket.map(|(_, p)| p), best_supersonic.map(|(_, p)| p))
            })
            .unwrap_or((None, None));
        self.sfx.update_projectile_fly_loops(rocket_pos, supersonic_pos);
        let powerup_wav = self.game_session.as_ref()
            .filter(|s| self.active_map.is_some() && !self.console_open && s.match_result().is_none() && s.local_player().health > 0)
            .and_then(|s| {
                let p = s.local_player();
                if p.protector_timer > 0.0 { Some("items/protector.wav") }
                else if p.boomer_timer > 0.0 { Some("items/boomer.wav") }
                else if p.fatality_timer > 0.0 { Some("items/fatality.wav") }
                else { None }
            });
        self.sfx.update_powerup_loop(powerup_wav);
        let player_powerup_bits = self.game_session.as_ref().map_or(0, |s| {
            let p = s.local_player();
            (if p.fatality_timer > 0.0 { 0x40 } else { 0 })
                | (if p.boomer_timer > 0.0 { 0x80 } else { 0 })
                | (if p.protector_timer > 0.0 { 0x100 } else { 0 })
        });
        if let Some(ref sess) = self.game_session
            && sess.match_state.weapon_rules.tactical_mode
            && sess.local_player().health > 0
            && sess.local_player().tactical_organ_damage[3] >= 15
        {
            // `ClientUpdateViewBobAndAngles` (`0x1001cd60`): head damage causes occasional view jitter.
            let tick = (time_sec * 60.0) as u32;
            let hash = tick.wrapping_mul(2654435761);
            if (hash & 0xff) < 8 {
                let amp = if sess.local_player().tactical_organ_damage[3] >= 50 { 0.8 } else { 0.35 };
                let jx = (((hash >> 8) & 0xff) as f32 / 127.5 - 1.0) * amp;
                let jy = (((hash >> 16) & 0xff) as f32 / 127.5 - 1.0) * amp;
                self.cam_yaw += jx;
                self.cam_pitch = (self.cam_pitch + jy).clamp(-89.0, 89.0);
            }
        }

        if let Some(ref mut sess) = self.game_session {
            let now_hud = self.start_time.elapsed().as_secs_f32();
            if self.game_options.target_id && let Some(ref map) = self.active_map && sess.local_player().health > 0 {
                let (cam_fwd, _, _) = crate::frontend::map_view::camera_axes(self.cam_yaw, self.cam_pitch);
                if let Some((_, name_bytes, team, health)) = map.aimed_bot_index(self.cam_pos, cam_fwd) {
                    let name = String::from_utf8_lossy(name_bytes).into_owned();
                    sess.presentation.target_player_hint = Some((format!("{health} | {name}"), team, now_hud));
                }
            } else if !self.game_options.target_id {
                sess.presentation.target_player_hint = None;
            }
            if let Some((_, _, seen_at)) = &sess.presentation.target_player_hint
                && now_hud >= *seen_at + 1.0
            {
                sess.presentation.target_player_hint = None;
            }
        }
        if let Some((ref mut rec, rec_start)) = self.demo_recorder
            && let Some(ref sess) = self.game_session
        {
            let p = sess.local_player();
            let vh = (self.cam_pos[2] - p.feet_pos[2]).round() as i32;
            let _ = rec.record_snapshot(
                rec_start.elapsed().as_secs_f32(),
                p.feet_pos,
                [self.cam_pitch, self.cam_yaw + 90.0, 0.0],
                vh,
            );
        }
        let w = self.width as f32;
        let h = self.height as f32;
        if let Some(ref map) = self.active_map {
            let (widx, recoil, dmg_pitch, dmg_roll, origin_spring, bob_pru, run_pr, tp_player, projs, imps) = if let Some(sess) = &self.game_session {
                let p = sess.local_player();
                let pres = &sess.presentation;
                let factor = kick_factor(0.5 - pres.damage_view_kick.2);
                let dp = pres.damage_view_kick.0 * factor;
                let dr = pres.damage_view_kick.1 * factor;
                let (bob_pru, rpr) = pres.previous_view.motion(
                    p.velocity, pres.bob_xy_speed, p.signed_stride(), self.keys_held.contains(&SDLK_C),
                );
                let tp = if let Some(cam) = p.death_cam {
                    Some((p.feet_pos, cam.yaw, [0.0; 3], p.active_weapon))
                } else if pres.third_person {
                    Some((p.feet_pos, self.cam_yaw, p.velocity, p.active_weapon))
                } else {
                    None
                };
                (p.active_weapon, pres.recoil_kick, dp, dr, pres.view_origin_spring_offset, bob_pru, rpr, tp, sess.match_state.projectiles.as_slice(), pres.impacts.as_slice())
            } else if let Some(snap) = &self.demo_last_snapshot {
                let demo_widx = (snap.player.active_weapon().max(0) as usize).min(HUD_WEAPONS.len() - 1);
                (demo_widx, 0.0, 0.0, self.demo_view.roll, [0.0; 3], [0.0; 3], [0.0, 0.0], None, &[][..], self.demo_impacts.as_slice())
            } else {
                (0, 0.0, 0.0, 0.0, [0.0; 3], [0.0; 3], [0.0, 0.0], None, &[][..], &[][..])
            };
            let base_pitch = (self.cam_pitch - recoil * 0.4 + dmg_pitch).clamp(-89.0, 89.0);
            let base_eye = [
                self.cam_pos[0] + origin_spring[0],
                self.cam_pos[1] + origin_spring[1],
                self.cam_pos[2] + origin_spring[2],
            ];
            let (render_cam_pos, render_cam_yaw, render_cam_pitch) = if let Some((_, tp_yaw, _, _)) = tp_player {
                let tp_pitch = if self.game_session.as_ref().is_some_and(|s| s.local_player().death_cam.is_some()) { 20.0 } else { base_pitch };
                map.calculate_third_person_camera(base_eye, tp_yaw, tp_pitch, 50.0, 0.0)
            } else {
                (base_eye, self.cam_yaw, base_pitch)
            };
            let gamma = brightness_to_gamma(self.display_settings.brightness);
            let render_fov = self.display_settings.fov as f32;
            let render_fov = self.game_session.as_ref().map_or(render_fov, |s| {
                s.presentation.zoom.vertical_fov(render_fov, self.zoom_fov, self.width, self.height)
            });
            #[cfg(test)]
            let (render_fov, dmg_roll) = demo_capture::projection(render_fov, dmg_roll);
            let vp = unsafe { self.game_viewport_pixels() };
            let gamma_fbo_active = (gamma - 1.0).abs() > 1e-3 && unsafe { self.gamma_post.begin_scene(vp) };
            let reduced = self.view_size < 100 && !self.game_session.as_ref().is_some_and(|s| s.match_result().is_some());
            if reduced {
                let (x, y, width, height) = world_viewport(vp, self.view_size);
                unsafe { glViewport(x, y, width, height); }
            }
            let map = self.active_map.as_mut().unwrap();
            let (mut preview_projs, mut preview_imps) = self.gallery.as_mut()
                .map(|gallery| gallery.begin_draw(map, self.cam_pos, time_sec, self.game_options.smoke_trails))
                .unwrap_or_default();
            let projs = if preview_projs.is_empty() { projs } else {
                preview_projs.extend_from_slice(projs);
                &preview_projs
            };
            let imps = if preview_imps.is_empty() { imps } else {
                preview_imps.extend_from_slice(imps);
                &preview_imps
            };
            // ShadowMark media selection happens once per presented view,
            // independently of the number of delivered snapshots.
            if let Some((player, snap)) = self.demo_player.as_ref().zip(self.demo_last_snapshot.as_ref())
                && snap.player.fields[1] == 0 && self.game_options.show_shadows && !self.advanced_graphics.enhanced_shadows
            {
                let eye = player.frame(snap).camera().0;
                let mut feet = eye;
                feet[2] -= snap.player.pose().view_height as f32;
                map.demo_shadow_roll(feet, eye);
            }
            map.render(
                crate::frontend::map_view::RenderCamera {
                    pos: render_cam_pos,
                    yaw_deg: render_cam_yaw,
                    pitch_deg: render_cam_pitch,
                    width: self.width,
                    height: self.height,
                    fov: render_fov,
                },
                demo_time.unwrap_or(time_sec),
                crate::frontend::map_view::ViewWeaponFrame {
                    demo_time: self.demo_player.as_ref().zip(self.demo_last_snapshot.as_ref())
                        .map(|(player, snap)| player.presentation_time(snap) as f32),
                    active_weapon: widx,
                    view_axes: None,
                    recoil_kick: recoil,
                    fire_elapsed: self.game_session.as_ref().and_then(|s| s.local_player().weapon_fire_animation)
                        .and_then(|(weapon, elapsed)| (weapon == widx).then(|| {
                            if weapon == 6 {
                                self.game_session.as_ref().and_then(|s| s.local_player().hyperblaster_events.as_ref())
                                    .map_or(elapsed, |events| events.pose_elapsed(elapsed, map.view_weapon_frame_time(6)))
                            } else { elapsed }
                        })).or_else(|| {
                            if self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.active_weapon() == 1) {
                                self.demo_view.mg_fire.map(|(_, e)| e)
                            } else {
                                demo_shot.and_then(|(shot, now)| shot.view_elapsed(now))
                            }
                        }),
                    release_elapsed: self.game_session.as_ref().and_then(|s| match widx {
                        1 => s.local_player().machinegun_release_elapsed,
                        6 => s.local_player().hyperblaster_release_elapsed,
                        7 => s.local_player().elektra_release_elapsed,
                        _ => None,
                    }).or_else(|| {
                        (self.demo_last_snapshot.is_some() && widx == 1)
                            .then_some(self.demo_view.mg_release)
                            .flatten()
                    }),
                    switch: self.game_session.as_ref().and_then(|s| s.local_player().weapon_switch.map(|sw| match sw {
                        WeaponSwitchState::Holster { elapsed, .. } => (false, elapsed),
                        WeaponSwitchState::Draw { elapsed } => (true, elapsed),
                    })),
                    hand: self.game_session.as_ref().map_or(0, |s| s.local_player().weapon_hand),
                    gun_offset: self.game_session.as_ref().map_or_else(|| self.demo_view.weapon_offset(render_cam_pitch), |s| [
                        s.presentation.v_gun_offset[0] + s.presentation.view_weapon_spring.offset[0],
                        s.presentation.v_gun_offset[1] + s.presentation.view_weapon_spring.offset[1],
                        s.presentation.v_gun_offset[2] + s.presentation.view_weapon_spring.offset[2],
                    ]),
                    shotgun_reload: self.game_session.as_ref().is_some_and(|s| s.local_player().ammo[2] > 0)
                        || self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.weapon_ammo(2) > 0),
                    horizontal_speed: self.game_session.as_ref().map_or(self.demo_view.speed, |s| s.presentation.bob_xy_speed),
                    signed_stride: self.game_session.as_ref().map_or(self.demo_view.stride, |s| {
                        let p = s.local_player();
                        if p.on_ground && !p.noclip { p.signed_stride() } else { 0. }
                    }),
                    muzzle_flash: demo_flash || self.game_session.as_ref().is_some_and(|s| s.presentation.muzzle_flash_timer > 0.0),
                    demo_muzzle_dlight: if self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.active_weapon() == 1) {
                        self.demo_view.mg_dlight_active
                    } else {
                        demo_shot.is_some_and(|(shot, now)| shot.age(now) <= 0.02)
                    },
                },
                projs,
                imps,
                self.game_session.as_ref().and_then(|s| s.match_state.ctf.as_ref()),
                crate::frontend::map_view::RenderOptions {
                    lightmaps: self.display_settings.lightmaps,
                    full_bright: self.full_bright,
                    sky_texture: self.advanced_graphics.sky_texture,
                    sky_rend_type: self.sky_rend_type,
                    sky_color: self.sky_color,
                    sky_always: self.sky_always,
                    lens_flares: self.advanced_graphics.lens_flares,
                    coronas: self.advanced_graphics.coronas,
                    corona_fade: self.corona_fade,
                    z_near: self.z_near,
                    z_far: self.z_far,
                    light_styles: self.advanced_graphics.light_styles,
                    flare_light_styles: !self.no_light_styles_flare,
                    tex_procedures: self.advanced_graphics.tex_procedures,
                    no_bind_textures: self.no_bind_textures,
                    show_lines: self.show_lines,
                    show_normals: self.show_normals,
                    no_vis: self.no_vis,
                    lock_pvs: self.lock_pvs,
                    mesh_model_lod_bias: self.mesh_model_lod_bias,
                    no_mesh_model: self.no_mesh_model,
                    no_cull: self.no_cull,
                    draw_world: self.draw_world,
                    no_draw: self.no_draw,
                    wave_scale: self.wave_scale,
                    material_time: self.demo_player.as_ref().zip(self.demo_last_snapshot.as_ref())
                        .map(|(player, snap)| player.material_time(snap, self.demo_timedemo.map(|(_, ticks)| ticks))),
                    projection_aspect: None,
                    detail_textures: self.advanced_graphics.detail_textures,
                    detail_distance: self.detail_distance,
                    detail_scale: self.detail_scale,
                    detail_nums: self.detail_nums,
                    portals: self.advanced_graphics.portals,
                    portals_recursive: self.portals_recursive,
                    trees: self.advanced_graphics.trees,
                    show_fog: self.advanced_graphics.show_fog,
                    fog_quality_high: self.advanced_graphics.fog_quality_high,
                    two_part_fog: self.two_part_fog,
                    dynamic_lights: self.advanced_graphics.dynamic_lights,
                    smooth_dlights: self.smooth_dlights,
                    model_lighting: self.advanced_graphics.model_lighting,
                    ambient_light_scale: self.ambient_light_scale,
                    direct_light_scale: self.direct_light_scale,
                    particles: self.advanced_graphics.particles,
                    show_blood: self.game_options.show_blood,
                    show_weapon: self.game_options.show_weapon
                        && !self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.is_dead())
                        && tp_player.is_none()
                        && !self.game_session.as_ref().is_some_and(|s| s.match_state.briefing_text.is_some()),
                    bullet_marks: self.game_options.bullet_marks,
                    simple_items: self.game_options.simple_items,
                    brass_trail: self.brass_trail,
                    water_splashes: self.game_options.water_splashes,
                    show_shadows: self.game_options.show_shadows,
                    enhanced_shadows: self.advanced_graphics.enhanced_shadows,
                    compressed_textures: self.advanced_graphics.compressed_textures,
                    hw_lights: self.advanced_graphics.hw_lights,
                    smoke_trails: self.game_options.smoke_trails,
                    player_powerup_bits,
                    team_game: self.game_session.as_ref().is_some_and(|s| is_team_game(&s.match_state.task_type)),
                    domination_active: self.game_session.as_ref().is_some_and(|s| s.match_state.task_type.eq_ignore_ascii_case("Domination")),
                    damage_roll_deg: dmg_roll,
                    view_bob_pitch_roll_up: bob_pru,
                    view_run_pitch_roll: run_pr,
                    third_person_player: tp_player,
                    third_person_player_death: self.game_session.as_ref().and_then(|s| {
                        let p = s.local_player();
                        p.death_cam.map(|cam| (cam.elapsed as f32, (p.deaths as usize) % 6, p.death_gibbed))
                    }),
                    third_person_player_damage_levels: self.demo_last_snapshot.as_ref().map_or_else(
                        || self.game_session.as_ref().map_or([0; 8], |s| s.local_player().body_group_levels),
                        |s| std::array::from_fn(|i| s.player.fields[36+i].min(2) as u8)),
                    mirror_player: self.game_session.as_ref().map(|s| {
                        let p = s.local_player();
                        if let Some(cam) = p.death_cam {
                            (p.feet_pos, cam.yaw, [0.0; 3], p.active_weapon)
                        } else {
                            (p.feet_pos, self.cam_yaw, p.velocity, p.active_weapon)
                        }
                    }).or_else(|| {
                        let snap = self.demo_last_snapshot.as_ref()?;
                        let frame = self.demo_player.as_ref()?.frame(snap);
                        let (mut feet, angles) = frame.camera();
                        feet[2] -= snap.player.pose().view_height as f32;
                        Some((feet, angles[1]-90., frame.camera_motion().0, snap.player.active_weapon().max(0) as usize))
                    }),
                    mirror_player_fire_age: self.game_session.as_ref()
                        .and_then(|s| {
                            let p = s.local_player();
                            p.weapon_fire_animation.filter(|(w, _)| *w == p.active_weapon).map(|(_, e)| e)
                        }),
                    local_player_on_ground: self.game_session.as_ref().map_or(true, |s| s.local_player().on_ground),
                    local_player_crouching: self.keys_held.contains(&SDLK_C),
                    local_player_aim_pitch: if self.demo_player.is_some() { -base_pitch } else { base_pitch },
                    local_player_switch_progress: self.game_session.as_ref().and_then(|s| {
                        let p = s.local_player();
                        p.weapon_switch.map(|sw| sw.upper_progress(p.active_weapon,
                            map.view_weapon_frame_time(p.active_weapon)))
                    }),
                },
            );
            if let Some(sess) = &mut self.game_session {
                sess.presentation.previous_view = view_motion::ViewAxes::new(render_cam_yaw,
                    render_cam_pitch + bob_pru[0] + run_pr[0], dmg_roll + bob_pru[1] + run_pr[1]);
            }
            if let Some(gallery) = &mut self.gallery {
                gallery.end_draw(map);
            }
            let map = self.active_map.as_ref().unwrap();
            unsafe {
                glDisable(GL_DEPTH_TEST);
                glDisable(GL_TEXTURE_2D);
                glMatrixMode(GL_PROJECTION);
                glLoadIdentity();
                glOrtho(0.0, f64::from(w), f64::from(h), 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

                if reduced {
                    glViewport(vp.0, vp.1, vp.2, vp.3);
                }
                if gamma_fbo_active {
                    self.gamma_post.end_scene_and_apply(vp, w, h, gamma);
                } else if (gamma - 1.0).abs() > 1e-3 {
                    if !self.gamma_post.apply(vp, w, h, gamma) {
                        // Fallback if GLSL shaders are unavailable.
                        let brightness = (self.display_settings.brightness - 100) as f32 / 100.0;
                        let color = if brightness > 0.0 { 1.0 } else { 0.0 };
                        draw_solid_rect(0.0, 0.0, w, h, color, color, color, brightness.abs());
                    }
                }

                let briefing_active = self.game_session.as_ref().is_some_and(|s| s.match_state.briefing_text.is_some());
                let cx = w * 0.5;
                let cy = h * 0.5;
                let target_bot = if !briefing_active && self.game_options.target_id
                    && self.game_session.as_ref().is_some_and(|s| s.local_player().health > 0)
                {
                    let (fwd, _, _) = crate::frontend::map_view::camera_axes(self.cam_yaw, self.cam_pitch);
                    map.target_bot_under_crosshair(self.cam_pos, fwd, 2048.0)
                } else { None };
                // Crosshair (`ClientDrawCrosshair` 0x10021da0, `crosshairs.ses` Blend ONE ONE)
                // Suppressed during task briefing (`CMF_HIDE_HUD` 0x4 in `ClientDrawHudAndHandleMenus`).
                if !briefing_active {
                glBlendFunc(GL_ONE, GL_ONE);
                let (rifle, shot, rifle_delay) = if let Some(s) = &self.game_session {
                    (s.local_player().active_weapon == 4, s.presentation.last_hud_shot, s.match_state.weapon_rules.rifle_delay)
                } else {
                    let shot = self.demo_player.as_ref().zip(self.demo_last_snapshot.as_ref())
                        .and_then(|(p, snap)| p.local_shot().map(|s| (usize::from(s.weapon), s.age(p.presentation_time(snap)))));
                    (self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.active_weapon() == 4), shot, 2.12)
                };
                let delayed = shot.is_some_and(|(weapon, age)| age < match weapon {
                    2 => 1.5, 3 => 0.8, 4 => rifle_delay, 5 => 0.5, 8 => 2.8, _ => 0.0,
                });
                if rifle && !delayed
                    && let Some(ring) = self.crosshair_ring_tex
                {
                    draw_tinted_textured_rect(ring, cx.floor() - 16.0, cy.floor() - 16.0, 32.0, 32.0, 0.0, 0.0, 1.0, 1.0, [0.0, 1.0, 0.0, 0.75]);
                }
                let ch_type = self.player_setup.crosshair_type;
                if (1..=12).contains(&ch_type) {
                    if let Some(tex) = self.crosshair_tex {
                        let tile_w = 32.0 / tex.width.max(1) as f32;
                        let u0 = f32::from(ch_type - 1) * tile_w;
                        let u1 = f32::from(ch_type) * tile_w;
                        let demo_target = self.game_options.target_id
                            && self.demo_last_snapshot.as_ref().is_some_and(|s| !s.player.is_dead())
                            && map.demo_target_under_crosshair(self.cam_pos,
                                crate::frontend::map_view::camera_axes(self.cam_yaw, self.cam_pitch).0);
                        let target = if target_bot.is_some() || demo_target { 1.0 } else { 0.5 };
                        let step = 6.0 * demo_time.map_or(dt, |_| self.demo_view.frame_delta);
                        // ClientDrawCrosshair tests both directions in sequence.
                        if self.crosshair_scale < target { self.crosshair_scale += step; }
                        if self.crosshair_scale > target { self.crosshair_scale -= step; }
                        self.crosshair_scale = self.crosshair_scale.clamp(0.5, 1.0);
                        let size = (32.0 * self.crosshair_scale).trunc();
                        let color = if delayed { [1., 0., 0., 1.] } else { [1.; 4] };
                        draw_tinted_textured_rect(tex, (cx - size * 0.5).floor(), (cy - size * 0.5).floor(), size, size, u0, 0.0, u1, 1.0, color);
                    } else {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        draw_solid_rect(cx - 7.0, cy - 1.0, 14.0, 2.0, 0.25, 0.95, 0.45, 0.85);
                        draw_solid_rect(cx - 1.0, cy - 7.0, 2.0, 14.0, 0.25, 0.95, 0.45, 0.85);
                    }
                }
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                }

                // Mission briefing overlay (`ClientDrawCenterStatusString` 0x1001fad0).
                if let (Some(font), Some(text)) = (
                    &self.font,
                    self.game_session.as_ref().and_then(|s| s.match_state.briefing_text.as_deref()),
                ) {
                    let max_w = (w * 0.72).clamp(240.0, (w - 48.0).max(240.0));
                    let mut lines = Vec::new();
                    for raw_line in text.split(|&b| b == b'\n') {
                        if raw_line.is_empty() {
                            lines.push(Vec::new());
                        } else {
                            lines.extend(measure_and_wrap_font_text(font, raw_line, max_w));
                        }
                    }
                    let line_h = 16.0;
                    let pad_x = 24.0;
                    let pad_y = 18.0;
                    let max_line_w = lines
                        .iter()
                        .map(|l| measure_bitmap_text_width(font, l, 1.0))
                        .fold(0.0f32, f32::max);
                    let box_w = (max_line_w + pad_x * 2.0).min(w - 24.0);
                    let box_h = (lines.len() as f32 * line_h + pad_y * 2.0).min(h - 24.0);
                    let box_x = (w - box_w) * 0.5;
                    let box_y = (h - box_h) * 0.5;
                    draw_solid_rect(box_x, box_y, box_w, box_h, 0.02, 0.04, 0.07, 0.72);
                    for (row, line) in lines.iter().enumerate() {
                        let y = box_y + pad_y + row as f32 * line_h;
                        if y + line_h > box_y + box_h - 4.0 {
                            break;
                        }
                        if !line.is_empty() {
                            let lw = measure_bitmap_text_width(font, line, 1.0);
                            let x = (w - lw) * 0.5;
                            draw_bitmap_text_colored(font, line, x, y, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                        }
                    }
                }

                let domination = self.game_session.as_ref().is_some_and(|s| s.match_state.task_type.eq_ignore_ascii_case("Domination"));
                if !briefing_active && let Some(font) = &self.font {
                    let (title, mode, skill, bots_n, noclip, health, armor, weapon_idx, ammo_cnt) = if let Some(ref sess) = self.game_session {
                        let p = sess.local_player();
                        let widx = p.active_weapon.min(HUD_WEAPONS.len() - 1);
                        (
                            sess.match_state.mission_title.as_str(),
                            sess.match_state.task_type.as_str(),
                            sess.match_state.bot_skill,
                            map.bots.len(),
                            p.noclip,
                            p.health,
                            p.armor,
                            widx,
                            // Weapon IDs 0 and 1 share HUD ammo tag 3 (machinegun rounds).
                            p.ammo[weapon_ammo_slot(widx.max(1))],
                        )
                    } else if let Some(ref snap) = self.demo_last_snapshot {
                        let widx = (snap.player.active_weapon().max(0) as usize).min(HUD_WEAPONS.len() - 1);
                        (
                            self.demo_playing_name.as_deref().unwrap_or(map.name.as_str()),
                            "Demo",
                            0,
                            snap.objects.len(),
                            false,
                            snap.player.health() as i32,
                            snap.player.armor() as i32,
                            widx,
                            i32::from(snap.player.weapon_ammo(widx) as i16),
                        )
                    } else {
                        (map.name.as_str(), "Free", 1, 0, false, 100, 0, 0, 999)
                    };
                    // Leave room for the FPS counter, score row and debug speed readout.
                    const INFO_Y: f32 = 96.0;
                    const INFO_HEIGHT: f32 = 60.0;
                    if self.show_map_info {
                        draw_solid_rect(8.0, INFO_Y, (w - 16.0).min(640.0), INFO_HEIGHT, 0.03, 0.05, 0.09, 0.68);
                        let line1 = format!(
                            "{title} [{mode}]  |  Skill {skill}  Bots {bots_n}  |  {}  |  {}x{}  vFOV {render_fov:.2}",
                            if noclip { "NOCLIP" } else { "WALK" },
                            self.width, self.height,
                        );
                        // Match the eye and angles used by the world view, including bob.
                        let mut eye = render_cam_pos;
                        let mut pitch = render_cam_pitch;
                        if tp_player.is_none() {
                            eye[2] += bob_pru[2];
                            pitch += bob_pru[0] + run_pr[0];
                        }
                        let (forward, _, _) = crate::frontend::map_view::camera_axes(render_cam_yaw, pitch);
                        let hit = map.trace_ray(eye, forward, self.z_far).map_or_else(
                            || "none".to_owned(),
                            |[x, y, z]| format!("({x:.1}, {y:.1}, {z:.1})"),
                        );
                        let pose = format!(
                            "Pos ({:.2}, {:.2}, {:.2})  Yaw {render_cam_yaw:.2}  Pitch {pitch:.2}  Hit {hit}",
                            eye[0], eye[1], eye[2]
                        );
                        let line2 = "WASD + Space: Move/Jump  |  LMB: Fire  |  Tab: Roster  |  ~/F1: Console  |  ESC: Menu";
                        draw_bitmap_text(font, line1.as_bytes(), 16.0, INFO_Y + 6.0, 1.0, 1.0);
                        draw_bitmap_text(font, pose.as_bytes(), 16.0, INFO_Y + 24.0, 1.0, 1.0);
                        draw_bitmap_text(font, line2.as_bytes(), 16.0, INFO_Y + 42.0, 1.0, 1.0);
                    }
                    if self.game_options.show_fps {
                        let fps_val = self.fps_smoothed.round();
                        if let Some(iface) = self.iface_tex {
                            let fps_txt = if fps_val <= 100.0 {
                                format!("{fps_val:2.0}")
                            } else {
                                format!("{fps_val:3.0}")
                            };
                            draw_iface_hud_number(iface, 2.0, 2.0, &fps_txt, false, false, [0.804, 0.196, 0.0, 0.85]);
                        } else {
                            let fps_txt = format!("FPS: {fps_val:.0}");
                            draw_bitmap_text_colored(font, fps_txt.as_bytes(), 2.0, 2.0, 1.0, 1.0, [0.95, 0.95, 0.35, 1.0]);
                        }
                    }

                    if let Some(sess) = &self.game_session {
                        let ms = &sess.match_state;
                        let p = sess.local_player();
                        let dom = domination;
                        let assault = ms.task_type.eq_ignore_ascii_case("Assault");
                        let ctf = ms.task_type.eq_ignore_ascii_case("CTF");
                        let tdm = is_tdm_task_type(&ms.task_type);
                        let flag_mode = ctf || assault;
                        let team_game = tdm || flag_mode || dom;
                        let (red, blue) = if flag_mode {
                            ms.ctf.as_ref().map(|c| (c.captures[1].to_string(), c.captures[0].to_string()))
                                .unwrap_or_else(|| ("--".to_string(), "--".to_string()))
                        } else if dom {
                            (map.dom_scores[1].to_string(), map.dom_scores[0].to_string())
                        } else if team_game {
                            let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                            let (one, two) = preview_team_scores(p.frags, &bots);
                            (two.to_string(), one.to_string())
                        } else {
                            ("--".to_string(), "--".to_string())
                        };
                        if dom && let Some(iface) = self.iface_tex {
                            for (idx, pt) in map.dom_points.iter().rev().enumerate() {
                                let col = match pt.owner_team {
                                    1 => [0.0, 0.0, 1.0, 1.0],
                                    2 => [1.0, 0.0, 0.0, 1.0],
                                    _ => [0.988_235, 0.988_235, 0.988_235, 1.0],
                                };
                                draw_domination_hud_point_icon(iface, (w - 40.0 - idx as f32 * 30.0).max(0.0), 48.0, col);
                            }
                        }
                        if let Some((ref target_name, target_team, seen_at)) = sess.presentation.target_player_hint {
                            let now_hud = self.start_time.elapsed().as_secs_f32();
                            let alpha = (1.0 - (now_hud - seen_at).max(0.0)).clamp(0.0, 1.0);
                            if alpha > 0.01 {
                                let col = if team_game {
                                    if target_team == 1 { [0.35, 0.65, 1.0, alpha] } else { [1.0, 0.35, 0.35, alpha] }
                                } else {
                                    [1.0, 1.0, 1.0, alpha]
                                };
                                let tw = measure_bitmap_text_width(font, target_name.as_bytes(), 1.0);
                                draw_bitmap_text_colored(font, target_name.as_bytes(), (w - tw) * 0.5, (h - 120.0).max(40.0), 1.0, 1.0, col);
                            }
                        }
                        // Top-right HUD scores matching `ClientDrawStatusHud` (`0x10022430`):
                        // right-aligned from `width - 12`, stepping left by 88 px per slot.
                        let amber = [0.804, 0.196, 0.0, 0.85];
                        let blue_col = [0.20, 0.45, 1.0, 1.0];
                        let red_col = [1.0, 0.20, 0.20, 1.0];
                        let green_col = [0.0, 1.0, 0.0, 1.0];
                        let personal = p.frags.to_string();
                        let target_opt = ms.score_limit.filter(|&n| n > 0).map(|n| n.to_string());
                        let mut hud_slots: Vec<(String, [f32; 4])> = if !team_game {
                            // Mode 2 (DM): own frags (amber), leader frags / sv_DomPoints (amber), FragLimit (green).
                            let leader = map.bots.iter().map(|b| b.frags).fold(p.frags, i32::max).to_string();
                            let mut v = vec![(personal, amber), (leader, amber)];
                            if let Some(t) = target_opt { v.push((t, green_col)); }
                            v
                        } else if tdm {
                            // Mode 4 (Team DM): own frags (own team), own team (Blue), enemy team (Red), FragLimit (green).
                            let mut v = vec![(personal, blue_col), (blue, blue_col), (red, red_col)];
                            if let Some(t) = target_opt { v.push((t, green_col)); }
                            v
                        } else {
                            // Mode 3 (CTF): own team (Blue), enemy team (Red), CaptureLimit (green).
                            // Mode 5 (Domination) & Mode 6 (Assault): own team (Blue), enemy team (Red), PointsOfVictory (green).
                            let mut v = vec![(blue, blue_col), (red, red_col)];
                            if let Some(t) = target_opt { v.push((t, green_col)); }
                            v
                        };
                        let right_x = (w - 12.0).max(16.0);
                        let slot_step = 88.0;
                        let score_y = 8.0;
                        for (idx, (text, color)) in hud_slots.drain(..).enumerate() {
                            let scale = 2.0;
                            let tw = measure_bitmap_text_width(font, text.as_bytes(), scale);
                            let sx = (right_x - idx as f32 * slot_step - tw).max(4.0);
                            draw_bitmap_text_colored(font, text.as_bytes(), sx, score_y, scale, scale, color);
                        }
                        let clock = sess.hud_clock();
                        let (mins, secs) = (clock / 60, clock % 60);
                        let timer_str = format!("{mins}:{secs:02}");
                        let tw = measure_bitmap_text_width(font, timer_str.as_bytes(), 1.0);
                        draw_bitmap_text_colored(font, timer_str.as_bytes(), ((w - tw) * 0.5).max(8.0), 16.0, 1.0, 1.0, green_col);
                        if let Some(game) = ms.ctf.as_ref() {
                            if let Some(iface) = self.iface_tex {
                                let blink_on = time_sec.fract() < 0.5;
                                if let crate::engine::ctf::FlagState::Carried { actor, .. } = game.flags[1] {
                                    if actor == 0 || blink_on {
                                        draw_ctf_hud_flag_icon(iface, (w - 128.0).max(0.0), 30.0, 1.0, [1.0, 0.0, 0.0, 1.0]);
                                    }
                                }
                                if let crate::engine::ctf::FlagState::Carried { actor, .. } = game.flags[0] {
                                    if actor == 0 || blink_on {
                                        draw_ctf_hud_flag_icon(iface, (w - 40.0).max(0.0), 30.0, 1.0, [0.0, 0.0, 1.0, 1.0]);
                                    }
                                }
                            }
                        }
                    }

                    // Update debug telemetry ring buffers & timed HUD feed
                    if self.frame_time_samples.len() >= 256 {
                        self.frame_time_samples.remove(0);
                    }
                    self.frame_time_samples.push(dt * 1000.0);
                    let speed_ups = self.game_session.as_ref().map_or(0.0, |s| s.local_player().velocity[0].hypot(s.local_player().velocity[1]));
                    if self.velocity_samples.len() >= 256 {
                        self.velocity_samples.remove(0);
                    }
                    self.velocity_samples.push(speed_ups);
                    for (_, rem) in &mut self.hud_feed {
                        *rem -= dt;
                    }
                    self.hud_feed.retain(|(_, rem)| *rem > 0.0);

                    if self.scr_drawfps || self.scr_printspeed {
                        let mut y_dbg = 56.0;
                        if self.scr_drawfps {
                            let fps_line = format!("FPS: {:.0}", self.fps_smoothed);
                            draw_bitmap_text_colored(font, fps_line.as_bytes(), 12.0, y_dbg, 1.0, 1.0, [0.804, 0.196, 0.0, 0.90]);
                            y_dbg += 16.0;
                        }
                        if self.scr_printspeed {
                            let spd_line = format!("SPEED: {:.0} ups", speed_ups);
                            draw_bitmap_text_colored(font, spd_line.as_bytes(), 12.0, y_dbg, 1.0, 1.0, [0.35, 0.90, 0.45, 0.90]);
                        }
                    }

                    // Timed center-print / kill-feed / taunt-radio HUD (`ClientDrawTimedOverlayText` 0x10045ea0)
                    for (i, (msg, rem)) in self.hud_feed.iter().enumerate() {
                        let alpha = (*rem).min(1.0).clamp(0.0, 1.0);
                        let mw = measure_bitmap_text_width(font, msg, 1.0);
                        draw_bitmap_text_colored(font, msg, (w - mw) * 0.5, 60.0 + i as f32 * 16.0, 1.0, 1.0, [1.0, 0.95, 0.65, alpha]);
                    }
                    if let Some((text, until)) = &self.demo_center_print
                        && !self.console_open && !self.pause_menu_open
                        && let (Some(player), Some(snap)) = (&self.demo_player, &self.demo_last_snapshot)
                        && player.presentation_time(snap) < *until
                    {
                        for (row, line) in text.split(|&b| b == b'\n').enumerate() {
                            let y = row as f32 * 18.0;
                            if y >= h { break; }
                            let line = line.trim_ascii_end();
                            let x = (w - measure_bitmap_text_width(font, line, 1.0)) * 0.5;
                            draw_bitmap_text(font, line, x, y, 1.0, 1.0);
                        }
                    }
                    // Closed-console timed notify lines (`RenderConsoleOverlay` 0x101466b0)
                    if !self.console_open && !(domination && self.game_session.as_ref().is_some_and(|s| s.match_result().is_some())) {
                        if let Some(tid) = target_bot {
                                let bot = &map.bots[tid];
                                let bname = bot.roster.option(b"n").unwrap_or(&bot.roster.logic);
                                let is_team = self.game_session.as_ref().is_some_and(|s| is_team_game(&s.match_state.task_type));
                                let friendly = is_team && bot.roster.option(b"t") != Some(b"2");
                                let label = if friendly {
                                    let hp_sfx = format!(" [{} HP]", bot.health);
                                    concat_bytes(&[bname, hp_sfx.as_bytes()])
                                } else {
                                    bname.to_vec()
                                };
                                let col = if bot.roster.option(b"t") == Some(b"2") {
                                    [1.0, 0.45, 0.45, 1.0]
                                } else if bot.roster.option(b"t") == Some(b"1") {
                                    [0.45, 0.72, 1.0, 1.0]
                                } else {
                                    [0.96, 0.96, 0.96, 1.0]
                                };
                                let tw = measure_bitmap_text_width(font, &label, 1.0);
                                draw_bitmap_text_colored(font, &label, (w - tw) * 0.5, h * 0.5 + 24.0, 1.0, 1.0, col);
                        }
                        let notify_font = self.fonts[0].as_ref().unwrap_or(font);
                        let mut row = 0usize;
                        for (line, ts) in &self.console_notify {
                            if time_sec < *ts + 3.0 {
                                let top = if self.show_map_info { INFO_Y + INFO_HEIGHT + 6.0 } else if domination { 84.0 } else { 5.0 };
                                draw_bitmap_text_colored(notify_font, line, 4.0, top + row as f32 * 15.0, 1.0, 1.0, [1.; 4]);
                                row += 1;
                            }
                        }
                    }

                    // Frametime & Velocity Debug Graphs (`ClientDrawFrameTimeGraph` 0x10021860 / `ClientDrawVelocityGraphs` 0x10021610)
                    if self.scr_graph_frametime {
                        let gx = (w - 270.0).max(12.0);
                        let gy = h - 180.0;
                        draw_solid_rect(gx, gy, 256.0, 64.0, 0.03, 0.05, 0.09, 0.72);
                        draw_bitmap_text_colored(font, b"Frame Time", gx + 6.0, gy + 4.0, 1.0, 1.0, [0.98, 0.98, 0.98, 1.0]);
                        for (i, &ms) in self.frame_time_samples.iter().enumerate() {
                            let bh = (ms * 1.5).clamp(1.0, 56.0);
                            draw_solid_rect(gx + i as f32, gy + 62.0 - bh, 1.0, bh, 0.0, 1.0, 0.0, 0.85);
                        }
                    }
                    if self.scr_graph_velocity {
                        let gx = (w - 270.0).max(12.0);
                        let gy = if self.scr_graph_frametime { h - 252.0 } else { h - 180.0 };
                        draw_solid_rect(gx, gy, 256.0, 64.0, 0.03, 0.05, 0.09, 0.72);
                        draw_bitmap_text_colored(font, b"Client Velocity", gx + 6.0, gy + 4.0, 1.0, 1.0, [0.98, 0.98, 0.98, 1.0]);
                        for (i, &vel) in self.velocity_samples.iter().enumerate() {
                            let bh = (vel / 10.0).clamp(1.0, 56.0);
                            draw_solid_rect(gx + i as f32, gy + 62.0 - bh, 1.0, bh, 1.0, 0.0, 0.0, 0.85);
                        }
                    }

                    // In-game Taunt & Team Radio Command Menus (`ClientDrawAndHandleTauntMenu` 0x10025980 / `CommandMenuDrawAndHandleSelection` 0x10024ff0)
                    if self.taunt_menu_open {
                        let mx = (w * 0.5 - 120.0).max(12.0);
                        let my = 100.0;
                        draw_solid_rect(mx, my, 240.0, 128.0, 0.03, 0.05, 0.09, 0.88);
                        draw_bitmap_text_colored(font, b"TAUNT MENU", mx + 12.0, my + 8.0, 1.0, 1.0, [1.0, 0.9, 0.3, 1.0]);
                        let loc = &self.sub_menu.localization;
                        let taunts = [
                            [b"1. ".as_slice(), loc.get_or("TAU_STR1", b"Nice shot!")].concat(),
                            [b"2. ".as_slice(), loc.get_or("TAU_STR2", b"You're dead!")].concat(),
                            [b"3. ".as_slice(), loc.get_or("TAU_STR3", b"Come get some!")].concat(),
                            [b"4. ".as_slice(), loc.get_or("TAU_STR4", b"Too slow!")].concat(),
                            [b"5. ".as_slice(), loc.get_or("TAU_STR5", b"Good game!")].concat(),
                            [b"0. ".as_slice(), loc.get_or("COM_Cancel", b"Cancel")].concat(),
                        ];
                        for (i, line) in taunts.iter().enumerate() {
                            draw_bitmap_text(font, line, mx + 12.0, my + 26.0 + i as f32 * 16.0, 1.0, 1.0);
                        }
                    } else if let Some(stage) = self.radio_menu_stage {
                        let mx = (w * 0.5 - 130.0).max(12.0);
                        let my = 100.0;
                        draw_solid_rect(mx, my, 260.0, 148.0, 0.03, 0.05, 0.09, 0.88);
                        if stage == 1 {
                            draw_bitmap_text_colored(font, b"SELECT TEAMMATE", mx + 12.0, my + 8.0, 1.0, 1.0, [0.4, 0.8, 1.0, 1.0]);
                            draw_bitmap_text(font, b"1. Everyone", mx + 12.0, my + 28.0, 1.0, 1.0);
                            let mut row = 2usize;
                            for bot in &map.bots {
                                if bot.roster.option(b"t") != Some(b"2") && row <= 8 {
                                    let bname = String::from_utf8_lossy(bot.roster.option(b"n").unwrap_or(&bot.roster.logic));
                                    let line = format!("{row}. {bname}");
                                    draw_bitmap_text(font, line.as_bytes(), mx + 12.0, my + 28.0 + (row - 1) as f32 * 16.0, 1.0, 1.0);
                                    row += 1;
                                }
                            }
                            draw_bitmap_text(font, b"0. Cancel", mx + 12.0, my + 126.0, 1.0, 1.0);
                        } else {
                            let title = format!("ORDER -> {}", self.radio_target_name);
                            draw_bitmap_text_colored(font, title.as_bytes(), mx + 12.0, my + 8.0, 1.0, 1.0, [0.4, 0.8, 1.0, 1.0]);
                            let loc = &self.sub_menu.localization;
                            let orders: Vec<Vec<u8>> = match self.game_session.as_ref().map(|s| s.match_state.task_type.as_str()) {
                                Some(t) if t.eq_ignore_ascii_case("CTF") => vec![
                                    [b"1. ".as_slice(), loc.get_or("CTF_COM_DefendFlag", b"Defend the flag!")].concat(),
                                    [b"2. ".as_slice(), loc.get_or("CTF_COM_GetFlag", b"Get enemy flag!")].concat(),
                                    [b"3. ".as_slice(), loc.get_or("CTF_COM_ReturnFlag", b"Return our flag!")].concat(),
                                    [b"4. ".as_slice(), loc.get_or("CTF_COM_CoverMyButt", b"Cover me!")].concat(),
                                    [b"5. ".as_slice(), loc.get_or("CTF_COM_DefendCarrier", b"Defend flag carrier!")].concat(),
                                ],
                                Some(t) if t.eq_ignore_ascii_case("Domination") => vec![
                                    [b"1. ".as_slice(), loc.get_or("DOM_COM_DefendPoint", b"Defend the point!")].concat(),
                                    [b"2. ".as_slice(), loc.get_or("DOM_COM_AttackPoints", b"Capture the points!")].concat(),
                                    [b"3. ".as_slice(), loc.get_or("DOM_COM_FreeHunt", b"Free hunt!")].concat(),
                                    [b"4. ".as_slice(), loc.get_or("DOM_COM_CoverMyButt", b"Cover me!")].concat(),
                                    b"5. Regroup!".to_vec(),
                                ],
                                _ => vec![
                                    [b"1. ".as_slice(), loc.get_or("ASS_COM_GuardBase", b"Guard the base!")].concat(),
                                    [b"2. ".as_slice(), loc.get_or("ASS_COM_GetFlag", b"Attack!")].concat(),
                                    [b"3. ".as_slice(), loc.get_or("ASS_COM_FollowMe", b"Follow me!")].concat(),
                                    [b"4. ".as_slice(), loc.get_or("ASS_COM_FreeHunt", b"Free hunt!")].concat(),
                                    b"5. Regroup!".to_vec(),
                                ],
                            };
                            for (i, line) in orders.iter().enumerate() {
                                draw_bitmap_text(font, line, mx + 12.0, my + 28.0 + i as f32 * 16.0, 1.0, 1.0);
                            }
                            let cancel_line = [b"0. ".as_slice(), loc.get_or("COM_Cancel", b"Cancel")].concat();
                            draw_bitmap_text(font, &cancel_line, mx + 12.0, my + 118.0, 1.0, 1.0);
                        }
                    }

                    // Demo recording / playback HUD (`ClientDrawDemoAndConnectionStatus` 0x10021080)
                    if let Some((ref name, ref path)) = self.demo_recording_info {
                        let rec_lbl = self.sub_menu.localization.get_or("DemoRec", b"Recording demo file");
                        let size_lbl = self.sub_menu.localization.get_or("DemoSize", b"File size:");
                        let line1 = concat_bytes(&[rec_lbl, b" \"", name.as_bytes(), b"\"..."]);
                        let kb = std::fs::metadata(path).map(|m| m.len() / 1024).unwrap_or(0);
                        let kb_sfx = format!(" {kb} kb");
                        let line2 = concat_bytes(&[size_lbl, kb_sfx.as_bytes()]);
                        let w1 = measure_bitmap_text_width(font, &line1, 1.0);
                        let w2 = measure_bitmap_text_width(font, &line2, 1.0);
                        draw_bitmap_text_colored(font, &line1, (w - w1) * 0.5, 20.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                        draw_bitmap_text_colored(font, &line2, (w - w2) * 0.5, 34.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                    } else if self.demo_player.is_some()
                        && let Some((start, frames)) = self.demo_timedemo
                        && let Some(ref name) = self.demo_playing_name
                    {
                        let name = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name);
                        let secs = start.elapsed().as_secs_f32();
                        #[cfg(test)]
                        let secs = demo_capture::HUD_TIME.get().map_or(secs, |_| frames.saturating_sub(1) as f32 * 0.05);
                        let fps = frames as f32 / secs.max(0.001);
                        let line1 = format!("Playback demo file \"{name}\"...");
                        let line2 = format!("Current frame: {frames}, Avg. FPS: {fps:.2}");
                        // The cursor marks the left edge and bottom of the 15px font.
                        for (line, baseline) in [(line1, 20.), (line2, 30.)] {
                            draw_bitmap_text_colored(font, line.as_bytes(), (w * 0.5).floor(),
                                baseline - 15., 1., 1., [1.; 4]);
                        }
                    }

                    // Bottom-left Health / Armor HUD (+ Tactical body diagram & medipack icon)
                    // ClientDrawStatusHud toggles once per elapsed interval, even after a stall.
                    let last = self.hud_blink_last.get_or_insert(time_sec);
                    if time_sec < *last {
                        *last = time_sec;
                        self.hud_blink_on = false;
                    } else if time_sec - *last > 0.3 {
                        *last = time_sec;
                        self.hud_blink_on = !self.hud_blink_on;
                    }
                    let blink_on = self.hud_blink_on;
                    if let Some(ref sess) = self.game_session {
                        if let Some(iface) = self.iface_tex {
                            let p = sess.local_player();
                            let organ_bits = crate::frontend::map_view::tactical_organ_state_bits(
                                p.tactical_organ_damage,
                                p.tactical_bleed,
                                sess.match_state.weapon_rules.tct_critical_piersing,
                                p.medipacks > 0,
                            );
                            draw_tactical_body_diagram_hud(iface, w, h, organ_bits, sess.match_state.weapon_rules.tactical_mode, blink_on);
                        }
                    }
                    let status_color = |value| {
                        if value < 25 {
                            [1.0, 12.0 / 255.0, 0.0, if blink_on { 1.0 } else { 0.0 }]
                        } else if value <= 100 {
                            [205.0 / 255.0, 50.0 / 255.0, 0.0, 0.85]
                        } else {
                            [1.0, 82.0 / 255.0, 27.0 / 255.0, 0.85]
                        }
                    };
                    let hp_col = status_color(health);
                    let ar_col = status_color(armor);
                    if let Some(iface) = self.iface_tex {
                        // Bottom-left status HUD background (`ClientDrawStatusHud` 0x10022430: (1,144,155,110) at (0, h-110))
                        let demo = self.demo_last_snapshot.as_ref();
                        if demo.is_some() {
                            glBlendFunc(GL_ONE, GL_ONE);
                            if let (Some(player), Some(snap)) = (&self.demo_player, demo) {
                                let hud = player.hud;
                                let team = snap.player.hud_team();
                                let blue = [0.,0.,1.,1.];
                                let red = [1.,0.,0.,1.];
                                let own = if team == 1 { blue } else { red };
                                let mut x = w - 12.;
                                let mut score = |value: i32, color| {
                                    draw_iface_hud_number(iface,x,7.,&value.to_string(),true,true,color);
                                    x -= 88.;
                                };
                                let frags = i32::from(snap.player.hud_frags());
                                if hud.game_type == 2 {
                                    let orange = [205./255.,50./255.,0.,0.85];
                                    score(frags,orange);
                                    score(hud.dom_points,orange);
                                }
                                if hud.game_type == 4 {
                                    score(frags,own);
                                }
                                if matches!(hud.game_type,3..=6) && matches!(team,1|2) {
                                    if team == 1 {
                                        score(hud.blue,blue);
                                        score(hud.red,red);
                                    } else {
                                        score(hud.red,red);
                                        score(hud.blue,blue);
                                    }
                                }
                                let limit = match hud.game_type {
                                    2 | 4 => hud.frag_limit,
                                    3 => hud.capture_limit,
                                    5 | 6 => hud.victory_limit,
                                    _ => 0,
                                };
                                if limit != 0 { score(limit,[0.,1.,0.,1.]); }
                            }
                        }
                        let tw = iface.width.max(1) as f32;
                        let th = iface.height.max(1) as f32;
                        draw_tinted_textured_rect(
                            iface,
                            0.0,
                            h - 110.0,
                            155.0,
                            110.0,
                            1.0 / tw,
                            144.0 / th,
                            156.0 / tw,
                            254.0 / th,
                            [1.0, 1.0, 1.0, 1.0],
                        );
                        if health >= 25 || blink_on {
                            draw_iface_hud_number(iface, 7.0, h - 95.0, &format!("{health:3}"), true, false, hp_col);
                        }
                        let weapons = self.game_session.as_ref().map(|s| s.local_player().owned_weapons)
                            .or_else(|| demo.filter(|s| s.player.active_weapon() >= 0)
                                .map(|s| std::array::from_fn(|i| s.player.owned_weapons_mask() & (1 << i) != 0)));
                        if let Some(weapons) = weapons {
                            for (idx, &owned) in weapons.iter().enumerate() {
                                let col = if owned {
                                    [0.804, 0.196, 0.0, 0.85]
                                } else {
                                    [50./255., 13./255., 0.0, 0.2]
                                };
                                draw_iface_hud_number(iface, 10.0 + idx as f32 * 16.0, h - 22.0, &format!("{}", idx + 1), false, false, col);
                            }
                            if ammo_cnt >= 10 || blink_on {
                                let ammo_col = if ammo_cnt < 10 {
                                    [1.0, 12./255., 0.0, 0.85]
                                } else {
                                    [0.804, 0.196, 0.0, 0.85]
                                };
                                draw_iface_hud_number(iface, 20.0, h - 57.0, &format!("{ammo_cnt:3}"), false, false, ammo_col);
                            }
                        }
                        if armor > 0 && (armor >= 25 || blink_on) {
                            draw_iface_hud_number(iface, 83.0, h - 60.0, &format!("{armor:3}"), true, false, ar_col);
                        }
                        if demo.is_some() {
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        }
                    } else {
                        draw_solid_rect(12.0, h - 54.0, 220.0, 42.0, 0.03, 0.05, 0.09, 0.72);
                        let hp_str = format!("HP: {health:3}");
                        let ar_str = format!("ARMOR: {armor:3}");
                        draw_bitmap_text_colored(font, hp_str.as_bytes(), 22.0, h - 40.0, 1.0, 1.0, hp_col);
                        draw_bitmap_text_colored(font, ar_str.as_bytes(), 106.0, h - 40.0, 1.0, 1.0, ar_col);
                    }

                    // Right-side active powerup timers (`ClientDrawTimedHudAndTeamIndicators`)
                    if let Some(ref sess) = self.game_session {
                        let p = sess.local_player();
                        let mut py = h * 0.5 + 20.0;
                        for (label, timer, col) in [
                            ("FATALITY", p.fatality_timer, [1.0, 0.35, 0.25, 1.0]),
                            ("BOOMER", p.boomer_timer, [0.35, 0.75, 1.0, 1.0]),
                            ("PROTECT", p.protector_timer, [0.35, 0.95, 0.45, 1.0]),
                        ] {
                            if timer > 0.0 {
                                draw_solid_rect(w - 132.0, py, 120.0, 24.0, 0.03, 0.05, 0.09, 0.75);
                                let txt = format!("{label}: {:2.0}s", timer.ceil());
                                draw_bitmap_text_colored(font, txt.as_bytes(), w - 124.0, py + 6.0, 1.0, 1.0, col);
                                py += 30.0;
                            }
                        }
                    }

                    // In-game Player Portrait & Team Frame (`ClientDrawTimedHudAndTeamIndicators` 0x10023e20)
                    if self.game_session.is_some() || self.demo_last_snapshot.is_some() {
                        let demo = self.demo_last_snapshot.as_ref();
                        let model_lc = self.game_session.as_ref().map(|s|String::from_utf8_lossy(&s.local_player().player_model).to_ascii_lowercase())
                            .or_else(|| self.demo_player.as_ref()?.model_name(demo?.player.model_index()).map(str::to_ascii_lowercase))
                            .unwrap_or_default();
                        let portrait = self.player_portraits.iter()
                            .find(|(k, _)| model_lc.contains(k))
                            .or_else(|| self.player_portraits.first().filter(|_|demo.is_none()))
                            .map(|(_, t)| *t);
                        if let Some(ptex) = portrait {
                            let px = if demo.is_some() { w * 0.5 - 98. } else { (w * 0.5 - 220.0).max(240.0) };
                            let py = h - 70.0;
                            if let (Some(snap),Some(iface)) = (demo,self.iface_tex)
                                && self.demo_player.as_ref().is_some_and(|p|matches!(p.hud.game_type,3..=6)) {
                                let tint = if snap.player.hud_team()==1 { [0.,0.,1.,1.] } else { [1.,0.,0.,1.] };
                                glBlendFunc(GL_ONE,GL_ONE);
                                draw_tinted_textured_rect(iface,px-2.,py-2.,68.,68.,66./256.,70./256.,134./256.,138./256.,tint);
                                glBlendFunc(GL_SRC_ALPHA,GL_ONE_MINUS_SRC_ALPHA);
                            } else if self.game_session.as_ref().is_some_and(|s|is_team_game(&s.match_state.task_type)) {
                                draw_solid_rect(px - 2.0, py - 2.0, 68.0, 68.0, 0.15, 0.40, 1.0, 0.90);
                            }
                            draw_tinted_textured_rect(ptex, px, py, 64.0, 64.0, 0.0, 0.0, 1.0, 1.0, [0.988_235, 0.988_235, 0.988_235, 1.0]);
                        }
                    }

                    // Bottom-right Weapon & Ammo HUD + 85x64 Weapon HUD Icon (`ClientDrawCurrentWeaponHudIcon` 0x10023a70)
                    if self.iface_tex.is_none() {
                        let wep = HUD_WEAPONS[weapon_idx.min(HUD_WEAPONS.len() - 1)];
                        let has_wep_icon = self.game_session.is_some()
                            && self.weapon_hud_icons.get(weapon_idx).and_then(|o| *o).is_some();
                        let box_right = if has_wep_icon { w - 92.0 } else { w - 12.0 };
                        draw_solid_rect((box_right - 270.0).max(0.0), h - 54.0, 270.0, 42.0, 0.03, 0.05, 0.09, 0.72);
                        let ammo_str = if ammo_cnt < 10 && !blink_on { "   ".to_string() } else { format!("{ammo_cnt:3}") };
                        let wep_text = format!("[{}] {}  ({})", weapon_idx + 1, wep, ammo_str);
                        let ammo_col = if ammo_cnt < 10 {
                            [1.0, 12.0 / 255.0, 0.0, 0.85]
                        } else {
                            [0.95, 0.85, 0.35, 1.0]
                        };
                        draw_bitmap_text_colored(font, wep_text.as_bytes(), (box_right - 258.0).max(0.0), h - 40.0, 1.0, 1.0, ammo_col);
                    }
                    if self.game_session.is_some()
                        && let Some(Some(wtex)) = self.weapon_hud_icons.get(weapon_idx)
                    {
                        draw_tinted_textured_rect(*wtex, w - 85.0, h - 64.0, 85.0, 64.0, 0.0, 0.0, 1.0, 1.0, [0.753, 0.753, 0.753, 1.0]);
                    }

                    // Recently picked-up item simple icon (`ClientDrawTimedHudAndTeamIndicators` 0x10023e20):
                    let pickup_state = if let Some(sess) = self.game_session.as_mut() {
                        Some((&mut sess.presentation.pickup_hud, sess.match_state.match_elapsed))
                    } else {
                        self.demo_player.as_ref().zip(self.demo_last_snapshot.as_ref())
                            .map(|(player, snap)| (&mut self.demo_view.pickup_hud, player.presentation_time(snap) as f32))
                    };
                    let pickup = pickup_state.and_then(|(hud, now)| {
                        if !self.console_open && !self.pause_menu_open {
                            let notify_font = self.fonts[0].as_ref().unwrap_or(font);
                            // Console time advances before the timedemo HUD draw.
                            let console_time = now + if self.demo_timedemo.is_some() { 0.05 } else { 0. };
                            let occupied = self.console_notify.iter().filter(|(_, ts)| time_sec < *ts + 3.).count();
                            let top = if self.show_map_info { INFO_Y + INFO_HEIGHT + 6. } else if domination { 84. } else { 5. };
                            for (row, notice) in hud.messages(console_time).enumerate() {
                                use super::pickup_hud::{Notice, PickupHud};
                                let warning;
                                let (text, color) = match notice {
                                    Notice::Item(icon) => {
                                        let Some((key, fallback)) = PickupHud::label(icon) else { continue };
                                        (self.sub_menu.localization.get_or(key, fallback), [1.; 4])
                                    }
                                    Notice::Backlog(latest, processed) => {
                                        warning = format!("WARNING: LatestSnapshotNum > ProcessedSnapshotNum ({latest} > {processed})");
                                        (warning.as_bytes(), [1., 1., 0., 1.])
                                    }
                                };
                                draw_bitmap_text_colored(notify_font, text, 4., top + (occupied + row) as f32 * 15., 1., 1., color);
                            }
                        }
                        hud.sample(now)
                    });
                    if let Some((icon_name, fade)) = pickup
                        && let Some(&tex) = self.simple_item_icons.get(icon_name)
                    {
                        glBlendFunc(GL_ONE, GL_ONE);
                        draw_tinted_textured_rect(tex, 160.0, h - 48.0, 48.0, 48.0, 0.0, 0.0, 1.0, 1.0, [fade; 4]);
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    }

                    // Directional damage indicator flash
                    if let Some((pk, rk, rem)) = self.game_session.as_ref().and_then(|s| s.presentation.damage_indicator) {
                        let alpha = (rem / 0.75).clamp(0.0, 1.0) * 0.45;
                        if rk < -0.5 {
                            draw_solid_rect(0.0, h * 0.2, 18.0, h * 0.6, 0.95, 0.08, 0.08, alpha);
                        } else if rk > 0.5 {
                            draw_solid_rect(w - 18.0, h * 0.2, 18.0, h * 0.6, 0.95, 0.08, 0.08, alpha);
                        }
                        if pk > 0.5 {
                            draw_solid_rect(w * 0.2, 0.0, w * 0.6, 18.0, 0.95, 0.08, 0.08, alpha);
                        } else if pk < -0.5 {
                            draw_solid_rect(w * 0.2, h - 18.0, w * 0.6, 18.0, 0.95, 0.08, 0.08, alpha);
                        }
                    }

                    // Bottom-center 1-9 Weapon Slots Bar (`ClientDrawStatusHud` 0x10022430)
                    if let Some(ref sess) = self.game_session {
                        let slot_w = 24.0f32;
                        let gap = 4.0f32;
                        let bar_w = 9.0 * slot_w + 8.0 * gap;
                        let bar_x = (w - bar_w) * 0.5;
                        let bar_y = h - 42.0;
                        let highlight_t = (sess.presentation.weapon_bar_highlight_timer / 1.5).clamp(0.0, 1.0);
                        if highlight_t > 0.01 {
                            let label = HUD_WEAPONS[weapon_idx.min(HUD_WEAPONS.len() - 1)];
                            let lw = measure_bitmap_text_width(font, label.as_bytes(), 1.0);
                            draw_bitmap_text_colored(font, label.as_bytes(), (w - lw) * 0.5, bar_y - 18.0, 1.0, 1.0, [1.0, 0.92, 0.40, highlight_t]);
                        }
                        for (idx, &owned) in sess.local_player().owned_weapons.iter().enumerate() {
                            let sx = bar_x + idx as f32 * (slot_w + gap);
                            let active = idx == weapon_idx;
                            let (bg, fg) = if active {
                                let boost = highlight_t * 0.25;
                                ([0.22 + boost, 0.42 + boost, 0.68, 0.92], [1.0, 0.92, 0.40, 1.0])
                            } else if owned {
                                ([0.05, 0.10, 0.16, 0.75], [0.804, 0.196, 0.0, 0.85])
                            } else {
                                ([0.03, 0.04, 0.06, 0.50], [0.196, 0.082, 0.0, 0.45])
                            };
                            if active && highlight_t > 0.01 {
                                draw_solid_rect(sx - 2.0, bar_y - 2.0, slot_w + 4.0, 30.0, 1.0, 0.85, 0.25, highlight_t * 0.65);
                            }
                            draw_solid_rect(sx, bar_y, slot_w, 26.0, bg[0], bg[1], bg[2], bg[3]);
                            let num = format!("{}", idx + 1);
                            draw_bitmap_text_colored(font, num.as_bytes(), sx + 7.0, bar_y + 6.0, 1.0, 1.0, fg);
                        }
                    }
                    let show_scoreboard = (self.keys_held.contains(&SDLK_TAB) && !self.console_open)
                        || self.demo_match_flags & 1 != 0
                        || self.game_session.as_ref().is_some_and(|s| s.match_result().is_some() && s.presentation.announcement_remaining == 0.0);
                    if show_scoreboard {
                        if let (Some(snap), Some(player)) = (&self.demo_last_snapshot, &self.demo_player) {
                            let now = player.presentation_time(snap);
                            let rows = self.demo_standings();
                            let count = rows.len().min(((h - 128.0) / 20.0) as usize);
                            if count > 0 {
                                let width = (w * 0.8).min(700.0);
                                let x = (w - width) * 0.5;
                                let loc = &self.sub_menu.localization;
                                draw_solid_rect(x, 64.0, width, 36.0 + count as f32 * 20.0, 0.03, 0.05, 0.09, 0.90);
                                let columns = [0.02, 0.20, 0.36, 0.55].map(|f| x + width * f);
                                for (cx, label) in columns.into_iter().zip([
                                    loc.get_or("SB_Score", b"SCORE"), loc.get_or("SB_Ping", b"PING"),
                                    loc.get_or("SB_Time", b"TIME"), loc.get_or("SB_Name", b"NAME"),
                                ]) {
                                    draw_bitmap_text_colored(font, label, cx, 72.0, 1.0, 1.0, [1.0, 1.0, 0.25, 1.0]);
                                }
                                for (i, row) in rows.iter().take(count).enumerate() {
                                    let color = match row.team {
                                        _ if row.client == Some(snap.player.client_entity_index() as i16) => [1.0, 0.95, 0.5, 1.0],
                                        1 => [0.4, 0.7, 1.0, 1.0],
                                        2 => [1.0, 0.45, 0.4, 1.0],
                                        _ => [1.0; 4],
                                    };
                                    let score = row.score.to_string();
                                    let ping = row.ping_ms.to_string();
                                    let seconds = row.elapsed_seconds(now);
                                    let time = format!("{:02}:{:02}", seconds / 60, seconds % 60);
                                    let name = &row.name[..row.name.len().min(255)];
                                    let cells = [score.as_bytes(), ping.as_bytes(), time.as_bytes(), name];
                                    for (col, text) in cells.into_iter().enumerate() {
                                        let right = columns.get(col + 1).copied().unwrap_or(x + width);
                                        let available = (right - columns[col] - 6.0).max(1.0);
                                        let scale = (available / measure_bitmap_text_width(font, text, 1.0).max(1.0)).min(1.0);
                                        draw_bitmap_text_colored(font, text, columns[col], 92.0 + i as f32 * 20.0, scale, 1.0, color);
                                    }
                                }
                            }
                        }
                        if let Some(sess) = &self.game_session {
                            let ms = &sess.match_state;
                            let p = sess.local_player();
                            let team_game = is_team_game(&ms.task_type);
                            let x = (w * 0.1).max(0.0);
                            let y = 64.0;
                            let width = w * 0.8;
                            let rows = ((h - y - 70.0).max(0.0) / 20.0) as usize;
                            draw_solid_rect(x, y, width, (h - y - 58.0).max(0.0), 0.03, 0.05, 0.09, 0.90);
                            let mins = (ms.match_elapsed as u32) / 60;
                            let secs = (ms.match_elapsed as u32) % 60;
                            let loc = &self.sub_menu.localization;
                            let mut header = Vec::with_capacity(72);
                            let is_intermission = sess.match_result().is_some();
                            let last_col = if is_intermission {
                                loc.get_or("SB_Status", b"STATUS")
                            } else {
                                loc.get_or("SB_AI", b"AI/TYPE")
                            };
                            for (col, pad) in [
                                (loc.get_or("SB_Score", b"SCORE"), 9usize),
                                (loc.get_or("SB_Ping", b"PING"), 7),
                                (loc.get_or("SB_Time", b"TIME"), 9),
                                (loc.get_or("SB_Name", b"NAME"), 30),
                                (last_col, 10),
                            ] {
                                header.extend_from_slice(col);
                                if col.len() < pad {
                                    header.resize(header.len() + (pad - col.len()), b' ');
                                } else {
                                    header.push(b' ');
                                }
                            }
                            let clock = sess.hud_clock();
                            header.extend_from_slice(format!("({:02}:{:02})", clock / 60, clock % 60).as_bytes());
                            draw_bitmap_text_colored(font, &header, x + 12.0, y + 8.0, 1.0, 1.0, [1.0, 1.0, 0.25, 1.0]);
                            let mut scores = vec![(p.frags, p.deaths)];
                            scores.extend(map.bots.iter().map(|bot| (bot.frags, bot.deaths)));
                            let order = preview_standings(&scores);
                            if let Some(result) = sess.match_result() {
                                let rkey = sess.match_end_reason().unwrap_or("FragLimitHit");
                                let reason = loc.get_or(rkey, match_reason_fallback(rkey));
                                let outcome = match result {
                                    MatchResult::Win => "VICTORY",
                                    MatchResult::Loss => "DEFEAT",
                                    MatchResult::Draw => "DRAW",
                                };
                                let banner = concat_bytes(&[reason, format!(" - {outcome} (ENTER / ESC: MENU)").as_bytes()]);
                                draw_bitmap_text_colored(font, &banner, x + 12.0, y + 26.0, 1.0, 1.0, [0.30, 0.95, 0.45, 1.0]);
                            } else if team_game {
                                let (blue_s, red_s) = if let Some(ctf) = &ms.ctf {
                                    (ctf.captures[0], ctf.captures[1])
                                } else if ms.task_type.eq_ignore_ascii_case("Domination") {
                                    (map.dom_scores[0], map.dom_scores[1])
                                } else {
                                    let mut b = p.frags;
                                    let mut r = 0;
                                    for bot in &map.bots {
                                        if bot.roster.option(b"t") == Some(b"2") { r += bot.frags; } else { b += bot.frags; }
                                    }
                                    (b, r)
                                };
                                let lead = if blue_s > red_s {
                                    concat_bytes(&[
                                        loc.get_or("SB_Blue", b"BLUE"),
                                        b" ",
                                        loc.get_or("SB_Lead", b"LEAD"),
                                        format!(": {blue_s} - {red_s}").as_bytes(),
                                    ])
                                } else if red_s > blue_s {
                                    concat_bytes(&[
                                        loc.get_or("SB_Red", b"RED"),
                                        b" ",
                                        loc.get_or("SB_Lead", b"LEAD"),
                                        format!(": {red_s} - {blue_s}").as_bytes(),
                                    ])
                                } else {
                                    concat_bytes(&[
                                        loc.get_or("SB_Deuce", b"DEUCE"),
                                        format!(": {blue_s} - {red_s}").as_bytes(),
                                    ])
                                };
                                draw_bitmap_text_colored(font, &lead, x + 12.0, y + 26.0, 1.0, 1.0, [0.65, 0.85, 1.0, 1.0]);
                            }
                            let (shown, omitted) = visible_standings(order.len(), rows.saturating_sub(2));
                            for (row, &index) in order.iter().take(shown).enumerate() {
                                let row_y = y + 46.0 + row as f32 * 20.0;
                                let (is_local, team_num) = if index == 0 {
                                    (true, 1u8)
                                } else {
                                    let t = if map.bots[index - 1].roster.option(b"t") == Some(b"2") { 2 } else { 1 };
                                    (false, t)
                                };
                                let bar_col = if team_game {
                                    if team_num == 1 {
                                        [0.0, 0.0, 1.0, if is_local { 0.50 } else { 0.25 }]
                                    } else {
                                        [1.0, 0.0, 0.0, if is_local { 0.50 } else { 0.25 }]
                                    }
                                } else if is_local {
                                    [0.64, 0.64, 0.64, 0.45]
                                } else {
                                    [0.30, 0.30, 0.30, 0.35]
                                };
                                draw_solid_rect(x + 8.0, row_y - 2.0, width - 16.0, 18.0, bar_col[0], bar_col[1], bar_col[2], bar_col[3]);
                                let mut line = Vec::new();
                                if index == 0 {
                                    line.extend_from_slice(format!("{:<8} {:<6} {:02}:{:02}    ", p.frags, 0, mins, secs).as_bytes());
                                    line.extend_from_slice(self.player_setup.name.as_bytes());
                                    line.extend_from_slice(b"  | ");
                                    if is_intermission {
                                        line.extend_from_slice(loc.get_or("Ready", b"Ready"));
                                    } else {
                                        line.extend_from_slice(loc.get_or("IAmHuman", b"Human"));
                                    }
                                } else {
                                    let bot = &map.bots[index - 1];
                                    line.extend_from_slice(format!("{:<8} {:<6} {:02}:{:02}    ", bot.frags, 0, mins, secs).as_bytes());
                                    line.extend_from_slice(bot.roster.option(b"n").unwrap_or(&bot.roster.logic));
                                    line.extend_from_slice(b"  | ");
                                    line.extend_from_slice(loc.get_or("IAmBot", b"Bot"));
                                    if bot.health <= 0 {
                                        line.extend_from_slice(b" (Dead)");
                                    }
                                }
                                if let Some(game) = ms.ctf.as_ref() {
                                    let carrying_red = matches!(game.flags[1], crate::engine::ctf::FlagState::Carried { actor, .. } if actor == index);
                                    let carrying_blue = matches!(game.flags[0], crate::engine::ctf::FlagState::Carried { actor, .. } if actor == index);
                                    if carrying_red || carrying_blue {
                                        let color = if carrying_red { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0, 1.0] };
                                        if let Some(iface) = self.iface_tex {
                                            draw_ctf_hud_flag_icon(iface, (x - 22.0).max(2.0), row_y - 2.0, 0.65, color);
                                        } else {
                                            line.extend_from_slice(if carrying_red { b" [RED FLAG]" } else { b" [BLUE FLAG]" });
                                        }
                                    }
                                }
                                draw_bitmap_text(font, &line, x + 12.0, row_y, 1.0, 1.0);
                            }
                            if omitted > 0 && rows > 2 {
                                let line = format!("... {omitted} more");
                                draw_bitmap_text(font, line.as_bytes(), x + 12.0, y + 46.0 + shown as f32 * 20.0, 1.0, 1.0);
                            }
                        }
                    }
                }
                if let Some(sess) = &self.game_session && sess.presentation.announcement_remaining > 0.0 {
                    if let (Some(font), Some(key)) = (&self.font, sess.match_end_reason()) {
                        let message = self.sub_menu.localization.get_or(key, match_reason_fallback(key));
                        let x = (w - measure_bitmap_text_width(font, message, 1.0)) * 0.5;
                        draw_bitmap_text_colored(font, message, x, h * 0.3, 1.0, 1.0, [1.0, 0.95, 0.65, 1.0]);
                    }
                } else if let Some(result) = self.game_session.as_ref().and_then(|s| s.match_result()) {
                    let x = w * 0.2;
                    let y = if domination { h - 152.0 } else { h * 0.3 };
                    draw_solid_rect(x, y, w * 0.6, 125.0, 0.03, 0.05, 0.09, 0.96);
                    if let Some(font) = &self.font {
                        let (label, color): (&[u8], [f32; 4]) = match result {
                            MatchResult::Win => (b"VICTORY", [0.3, 0.95, 0.45, 1.0]),
                            MatchResult::Loss => (b"DEFEAT", [1.0, 0.3, 0.3, 1.0]),
                            MatchResult::Draw => (b"DRAW", [1.0, 0.9, 0.4, 1.0]),
                        };
                        draw_bitmap_text_colored(font, label, x + 20.0, y + 20.0, 1.0, 1.0, color);
                        if result == MatchResult::Win && !self.sub_menu.status_line.is_empty() {
                            draw_bitmap_text(font, self.sub_menu.status_line.as_bytes(), x + 20.0, y + 48.0, 1.0, 1.0);
                        } else {
                            let rkey = self.game_session.as_ref().and_then(|s| s.match_end_reason()).unwrap_or("FragLimitHit");
                            let reason = self.sub_menu.localization.get_or(rkey, match_reason_fallback(rkey));
                            draw_bitmap_text(font, reason, x + 20.0, y + 48.0, 1.0, 1.0);
                        }
                        draw_bitmap_text(font, b"ENTER / ESC: SINGLE PLAYER MENU", x + 20.0, y + 78.0, 1.0, 1.0);
                    }
                }
                if self.pause_menu_open {
                    if let Some(idx) = self.selected_button {
                        self.draw_sub_window_ui(idx, menu_time);
                    } else {
                        let pm = &self.layout.pause_menu;
                        draw_og_window(pm.x, pm.y, pm.w, pm.h, &pm.title, self.font.as_ref(), self.window_background.as_ref());
                        for (i, btn) in pm.buttons.iter().enumerate() {
                            let hovered = !self.console_open
                                && self.mouse_vx >= btn.x
                                && self.mouse_vx <= btn.x + btn.w
                                && self.mouse_vy >= btn.y
                                && self.mouse_vy <= btn.y + btn.h;
                            let pulse = self.menu_pulses.sample(Control::Pause(i), hovered && !self.quit_confirm_open, menu_time);
                            draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, pulse, self.font.as_ref());
                        }
                    }
                }
                if self.quit_confirm_open {
                    self.draw_quit_confirm_dialog(w, h, menu_time);
                }
                self.capture_pending_screenshot();
                self.draw_console_overlay(w);
                glDisable(GL_BLEND);
                crate::frontend::gl_backend::flush_frame();
                #[cfg(test)]
                demo_capture::readback(self.width, self.height);
                SDL_GL_SwapWindow(self.window);
            }
            return;
        }

        let t = self.start_time.elapsed().as_secs_f32();
        unsafe {
            glClearColor(0.02, 0.03, 0.05, 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            glOrtho(0.0, f64::from(w), f64::from(h), 0.0, -1.0, 1.0);
            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();

            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

            if let Some(sky) = self.sky {
                draw_textured_rect(sky, 0.0, 0.0, w, h, 0.0, 0.0, 1.0, 1.0, 1.0);
            }
            if let Some(clouds) = self.clouds {
                draw_textured_rect(clouds, 0.0, 0.0, w, h, t * 0.01, t * 0.03, t * 0.01 + 2.5, t * 0.03 + 2.5, 0.24);
                draw_textured_rect(clouds, 0.0, 0.0, w, h, t * 0.04, t * 0.01, t * 0.04 + 2.0, t * 0.01 + 2.0, 0.18);
            }
            if let Some(tex) = self.backdrop {
                draw_textured_rect(tex, 0.0, 0.0, w, h, 0.0, 0.0, 1.0, 1.0, 1.0);
            }
            if let Some(logo) = &mut self.desk_logo_3d {
                draw_desk_logo_3d(logo, self.width, self.height, t);
                glMatrixMode(GL_PROJECTION);
                glLoadIdentity();
                glOrtho(0.0, f64::from(w), f64::from(h), 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
            }

            if self.selected_button.is_none() {
                let title_font = self.fonts[3].as_ref().or(self.font.as_ref());
                draw_og_window(
                    self.layout.win_x,
                    self.layout.win_y,
                    self.layout.win_w,
                    self.layout.win_h,
                    &self.layout.win_title,
                    title_font,
                    self.window_background.as_ref(),
                );

                for (i, btn) in self.layout.buttons.iter().enumerate() {
                    let hovered = !self.console_open
                        && !self.welcome_open
                        && self.mouse_vx >= btn.x
                        && self.mouse_vx <= btn.x + btn.w
                        && self.mouse_vy >= btn.y
                        && self.mouse_vy <= btn.y + btn.h;
                    let pulse = self.menu_pulses.sample(Control::Main(i), hovered && !self.quit_confirm_open, menu_time);
                    draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, pulse, self.font.as_ref());
                }
            } else if let Some(idx) = self.selected_button {
                self.draw_sub_window_ui(idx, menu_time);
            }

            // The desktop button overlaps the welcome checkbox at 640x480.
            // Draw it underneath the dialogs, in the same order as hit testing.
            {
                let cb = &self.layout.console_button;
                let hovered = self.layout.console_button_hit(self.mouse_vx, self.mouse_vy, self.welcome_open);
                let pulse = self.menu_pulses.sample(Control::Console, hovered && !self.console_open && !self.welcome_open && !self.quit_confirm_open, menu_time);
                draw_desk_button(cb.x, cb.y, cb.w, cb.h, &cb.label, self.console_open, pulse, self.font.as_ref());
            }

            if self.welcome_open {
                let wel = &self.layout.welcome;
                draw_og_window(wel.x, wel.y, wel.w, wel.h, &wel.title, self.font.as_ref(), self.window_background.as_ref());
                if let Some(font) = &self.font {
                    let black = [0.05, 0.05, 0.06, 1.0];
                    draw_bitmap_text_colored(font, &wel.heading, wel.heading_x, wel.heading_y, 1.0, 1.0, black);
                    for (row, line) in measure_and_wrap_font_text(font, &wel.text1, wel.text1_w).iter().enumerate() {
                        draw_bitmap_text_colored(font, line, wel.text1_x, wel.text1_y + row as f32 * 16.0, 1.0, 1.0, black);
                    }
                    for (row, line) in measure_and_wrap_font_text(font, &wel.text2, wel.text2_w).iter().enumerate() {
                        draw_bitmap_text_colored(font, line, wel.text2_x, wel.text2_y + row as f32 * 16.0, 1.0, 1.0, black);
                    }
                    draw_og_checkbox(wel.cb_x, wel.cb_y, self.welcome_show_next, &wel.cb_label, Some(font));
                    let ok = &wel.ok_btn;
                    let hovered = !self.console_open
                        && self.mouse_vx >= ok.x
                        && self.mouse_vx <= ok.x + ok.w
                        && self.mouse_vy >= ok.y
                        && self.mouse_vy <= ok.y + ok.h;
                    let pulse = self.menu_pulses.sample(Control::Welcome, hovered && !self.quit_confirm_open, menu_time);
                    draw_og_button(ok.x, ok.y, ok.w, ok.h, &ok.label, pulse, Some(font));
                }
            }

            if self.quit_confirm_open {
                self.draw_quit_confirm_dialog(w, h, menu_time);
            }

            // Bottom-right keyboard/language indicator & clock (UIBuildMainMenu: w-100, w-60, h-20)
            if let Some(font) = &self.font {
                let lang_code = if self.sub_menu.language.eq_ignore_ascii_case("czech") {
                    b"CZ"
                } else {
                    b"EN"
                };
                draw_bitmap_text(font, lang_code, w - 100.0, h - 20.0, 1.0, 1.0);
                let clock = format_local_hhmmss();
                draw_bitmap_text(font, clock.as_bytes(), w - 60.0, h - 20.0, 1.0, 1.0);
            }

            self.capture_pending_screenshot();
            self.draw_console_overlay(w);

            glDisable(GL_BLEND);
            crate::frontend::gl_backend::flush_frame();
            SDL_GL_SwapWindow(self.window);
        }
    }
}
