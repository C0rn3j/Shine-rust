use std::time::Instant;

use super::ffi::*;
use super::gl_textures::*;
use super::session::*;
use super::settings::*;
use super::*;

// Keep the clock with the logical widget as windows move and labels change.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Control {
    Main(usize), Pause(usize), Welcome, Quit(bool), Console, Close(usize),
    Mission(usize), Skill, Category(usize), Back, Setting(usize, usize),
    Binding(usize), ResolutionList, Scrollbar, Skin, DemoList,
    GraphicsLeft(usize), GraphicsRight(usize), Quality(usize), GameOption(usize),
}

#[derive(Default)]
pub(super) struct MenuPulses {
    starts: std::cell::RefCell<std::collections::HashMap<Control, f64>>,
}

impl MenuPulses {
    // ShineEng 10039b50: sample only when drawn focused; refocusing within
    // the same cycle keeps its phase. A late frame starts a fresh cycle.
    fn sample(&self, control: Control, focused: bool, now: f64) -> Option<f32> {
        if !focused { return None; }
        let mut starts = self.starts.borrow_mut();
        let start = starts.entry(control).or_insert(now);
        let elapsed = now - *start;
        if elapsed > 314.0 / 100.0 {
            *start = now;
            return Some(0.0);
        }
        Some(elapsed.sin() as f32)
    }
}

#[test]
fn menu_pulse_is_per_control_and_restarts_on_first_late_frame() {
    let pulses = MenuPulses::default();
    let a = Control::Main(0);
    let b = Control::Main(1);
    assert_eq!(pulses.sample(a, false, 0.), None);
    assert_eq!(pulses.sample(a, true, 10.), Some(0.));
    assert_eq!(pulses.sample(a, false, 11.), None);
    assert_eq!(pulses.sample(b, true, 11.), Some(0.));
    assert_eq!(pulses.sample(a, true, 10. + std::f64::consts::FRAC_PI_2), Some(1.));
    assert_eq!(pulses.sample(b, true, 12.), Some(1f32.sin()));
    assert!(pulses.sample(a, true, 13.139).unwrap() < 0.003);
    assert_eq!(pulses.sample(a, true, 14.5), Some(0.));
    assert_eq!(pulses.sample(a, true, 15.5), Some(1f32.sin()));
}

#[test]
#[ignore = "requires staged menu assets and an SDL display"]
fn staged_menu_shimmer() {
    let mut window = Sdl3Window::open("Menu shimmer", 800, 600, false, 24, 8).unwrap();
    window.welcome_open = false;
    window.selected_button = Some(2);
    let button = &window.layout.settings_buttons[0];
    window.mouse_vx = button.x + button.w * 0.5;
    window.mouse_vy = button.y + button.h * 0.5;
    assert!(window.font.is_some());
    unsafe { window.window_background.as_mut().unwrap().update(1.); }
    let capture = |window: &Sdl3Window, seconds| unsafe {
        glViewport(0, 0, 800, 600);
        glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        glMatrixMode(GL_PROJECTION);
        glLoadIdentity();
        glOrtho(0., 800., 600., 0., -1., 1.);
        glMatrixMode(GL_MODELVIEW);
        glLoadIdentity();
        glDisable(GL_TEXTURE_2D);
        glDisable(GL_DEPTH_TEST);
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        window.draw_sub_window_ui(2, seconds);
        crate::frontend::gl_backend::flush_frame();
        let mut pixels = vec![0u8; 800 * 600 * 4];
        glReadPixels(0, 0, 800, 600, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_mut_ptr().cast());
        assert_eq!(crate::frontend::gl_backend::glGetError(), 0);
        pixels
    };
    let start = capture(&window, 0.);
    let peak = capture(&window, std::f64::consts::FRAC_PI_2);
    let reset = capture(&window, 3.2);
    assert_eq!(start.iter().zip(&reset).filter(|(a, b)| a != b).count(), 0);
    let button = &window.layout.settings_buttons[0];
    let mut changed = 0;
    for (i, (a, b)) in start.chunks_exact(4).zip(peak.chunks_exact(4)).enumerate() {
        if a[..3] == b[..3] { continue; }
        let (x, y) = ((i % 800) as f32 + 0.5, 599.5 - (i / 800) as f32);
        assert!((button.x..=button.x + button.w).contains(&x));
        assert!((button.y..=button.y + button.h).contains(&y));
        if y < button.y + button.h - 5. { changed += 1; }
    }
    assert!(changed > 0);

    // A stationary menu must still shimmer without any focused controls.
    window.mouse_vx = -1.;
    window.mouse_vy = -1.;
    let idle = capture(&window, 1.);
    unsafe { window.window_background.as_mut().unwrap().update(1.02); }
    assert!(idle == capture(&window, 1.02));
    unsafe { window.window_background.as_mut().unwrap().update(1.6); }
    let later = capture(&window, 1.6);
    let (x, y, w, h) = window.active_sub_window_rect(2);
    let mut shimmer = 0;
    for (i, (a, b)) in idle.chunks_exact(4).zip(later.chunks_exact(4)).enumerate() {
        if a[..3] == b[..3] { continue; }
        let (u, v) = ((i % 800) as f32 + 0.5, 599.5 - (i / 800) as f32);
        assert!((x + 2. ..=x + w - 2.).contains(&u));
        assert!((y + 21. ..=y + h - 2.).contains(&v));
        if a[0].abs_diff(b[0]) >= 3 { shimmer += 1; }
    }
    eprintln!("{shimmer} idle pixels changed by at least 3 shades");
    assert!(shimmer > 100);
}

fn world_viewport((x, y, w, h): (i32, i32, i32, i32), percent: i32) -> (i32, i32, i32, i32) {
    if percent >= 100 { return (x, y, w, h); }
    let scale = |v: i32| (v * percent.clamp(30, 100) / 100 & !1).max(1);
    let (width, height) = (scale(w), scale(h));
    (x + (w - width) / 2, y + (h - height) / 2, width, height)
}

#[test]
fn view_size_centers_even_world_pixels() {
    assert_eq!(world_viewport((0, 0, 800, 600), 90), (40, 30, 720, 540));
    assert_eq!(world_viewport((0, 0, 801, 601), 10), (280, 210, 240, 180));
}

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
            sess.announcement_remaining = (sess.announcement_remaining - dt).max(0.0);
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
        let demo_flash = demo_shot.is_some_and(|(shot, now)| shot.age(now) < 0.06);
        let elektra_ft = self.active_map.as_ref().map_or(0.033, |m| m.view_weapon_frame_time(7));
        let elektra_firing = self.game_session.as_ref().is_some_and(|s| {
            elektra_loop_should_play(self.active_map.is_some(), self.mouse_left_held,
                self.console_open, s.match_result.is_some(), s.noclip, s.active_weapon, s.ammo[7],
                s.weapon_fire_animation, elektra_ft)
        });
        if let Some(map) = self.active_map.as_mut() {
            map.set_rotator_time(demo_time.unwrap_or_else(|| self.start_time.elapsed().as_secs_f32()));
        }
        if demo_time.is_none() && !self.pause_menu_open && !self.game_session.as_ref().is_some_and(|s| s.match_result.is_some()) {
            self.update_player_movement(dt);
        }
        // Effects spawned during update_player_movement() timestamp with a newer elapsed clock.
        let time_sec = self.start_time.elapsed().as_secs_f32();
        let finished = if let (Some(sess), Some(map)) = (&self.game_session, &self.active_map) {
            if sess.match_result.is_none()
                && (sess.mission_index.is_some() || sess.task_type.eq_ignore_ascii_case("Domination"))
            {
                let mission_index = sess.mission_index;
                let timed_out = sess.time_limit_secs.is_some_and(|tl| tl > 0.0 && sess.match_elapsed >= tl);
                let points = if sess.task_type.eq_ignore_ascii_case("Domination") {
                    Some(map.dom_scores)
                } else if sess.task_type.eq_ignore_ascii_case("Assault") {
                    Some(sess.ctf.as_ref().map_or([0, 0], |game| game.captures))
                } else { None };
                let limit_result = if is_tdm_task_type(&sess.task_type) {
                    let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                    let (blue, red) = preview_team_scores(sess.frags, &bots);
                    team_match_result(sess.score_limit, blue, red)
                } else if is_dm_task_type(&sess.task_type) {
                    deathmatch_result(sess.score_limit, sess.frags, map.bots.iter().map(|bot| bot.frags))
                } else if sess.task_type.eq_ignore_ascii_case("CTF") {
                    sess.ctf.as_ref().and_then(|ctf| team_match_result(sess.score_limit, ctf.captures[0], ctf.captures[1]))
                } else { None };
                if let Some(scores) = points {
                    point_match_result(sess.score_limit, scores, timed_out)
                        .map(|(result, key)| (result, key, mission_index))
                } else if let Some(res) = limit_result {
                    Some((res, "FragLimitHit", mission_index))
                } else if timed_out {
                    let res = if is_tdm_task_type(&sess.task_type) {
                        let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                        let (blue, red) = preview_team_scores(sess.frags, &bots);
                        match blue.cmp(&red) {
                            std::cmp::Ordering::Greater => MatchResult::Win,
                            std::cmp::Ordering::Less => MatchResult::Loss,
                            std::cmp::Ordering::Equal => MatchResult::Draw,
                        }
                    } else if sess.task_type.eq_ignore_ascii_case("CTF") {
                        sess.ctf.as_ref().map_or(MatchResult::Draw, |ctf| match ctf.captures[0].cmp(&ctf.captures[1]) {
                            std::cmp::Ordering::Greater => MatchResult::Win,
                            std::cmp::Ordering::Less => MatchResult::Loss,
                            std::cmp::Ordering::Equal => MatchResult::Draw,
                        })
                    } else {
                        let best_bot = map.bots.iter().map(|bot| bot.frags).max().unwrap_or(i32::MIN);
                        match sess.frags.cmp(&best_bot) {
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
            sess.match_result = Some(result);
            sess.match_end_reason = Some(reason_key);
            if sess.task_type.eq_ignore_ascii_case("Domination") {
                sess.announcement_remaining = 1.0;
            }
            self.keys_held.clear();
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
            .is_some_and(|s| s.match_result.is_none() && s.active_weapon == 7));
        let hyperblaster_firing = self.game_session.as_ref().is_some_and(|s| {
            hyperblaster_loop_should_play(self.active_map.is_some(), self.console_open,
                s.match_result.is_some(), s.noclip, s.active_weapon, s.weapon_fire_animation,
                s.hyperblaster_events.as_ref())
        });
        self.sfx.update_hyperblaster_loop(hyperblaster_firing);
        self.sfx.set_listener(self.cam_pos, self.cam_yaw);
        let (rocket_pos, supersonic_pos) = self.game_session.as_ref()
            .filter(|s| self.active_map.is_some() && !self.console_open && s.match_result.is_none())
            .map(|s| {
                let listener = self.cam_pos;
                let dist_sq = |p: [f32; 3]| -> f32 {
                    (p[0] - listener[0]).powi(2) + (p[1] - listener[1]).powi(2) + (p[2] - listener[2]).powi(2)
                };
                let mut best_rocket: Option<(f32, [f32; 3])> = None;
                let mut best_supersonic: Option<(f32, [f32; 3])> = None;
                for p in &s.projectiles {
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
            .filter(|s| self.active_map.is_some() && !self.console_open && s.match_result.is_none() && s.health > 0)
            .and_then(|s| {
                if s.protector_timer > 0.0 { Some("items/protector.wav") }
                else if s.boomer_timer > 0.0 { Some("items/boomer.wav") }
                else if s.fatality_timer > 0.0 { Some("items/fatality.wav") }
                else { None }
            });
        self.sfx.update_powerup_loop(powerup_wav);
        let player_powerup_bits = self.game_session.as_ref().map_or(0, |s| {
            (if s.fatality_timer > 0.0 { 0x40 } else { 0 })
                | (if s.boomer_timer > 0.0 { 0x80 } else { 0 })
                | (if s.protector_timer > 0.0 { 0x100 } else { 0 })
        });
        if let Some(ref sess) = self.game_session
            && sess.weapon_rules.tactical_mode
            && sess.health > 0
            && sess.tactical_organ_damage[3] >= 15
        {
            // `ClientUpdateViewBobAndAngles` (`0x1001cd60`): head damage causes occasional view jitter.
            let tick = (time_sec * 60.0) as u32;
            let hash = tick.wrapping_mul(2654435761);
            if (hash & 0xff) < 8 {
                let amp = if sess.tactical_organ_damage[3] >= 50 { 0.8 } else { 0.35 };
                let jx = (((hash >> 8) & 0xff) as f32 / 127.5 - 1.0) * amp;
                let jy = (((hash >> 16) & 0xff) as f32 / 127.5 - 1.0) * amp;
                self.cam_yaw += jx;
                self.cam_pitch = (self.cam_pitch + jy).clamp(-89.0, 89.0);
            }
        }

        if let Some(ref mut sess) = self.game_session {
            let now_hud = self.start_time.elapsed().as_secs_f32();
            if self.game_options.target_id && let Some(ref map) = self.active_map && sess.health > 0 {
                let (cam_fwd, _, _) = crate::frontend::map_view::camera_axes(self.cam_yaw, self.cam_pitch);
                if let Some((_, name_bytes, team, health)) = map.aimed_bot_index(self.cam_pos, cam_fwd) {
                    let name = String::from_utf8_lossy(name_bytes).into_owned();
                    sess.target_player_hint = Some((format!("{health} | {name}"), team, now_hud));
                }
            } else if !self.game_options.target_id {
                sess.target_player_hint = None;
            }
            if let Some((_, _, seen_at)) = &sess.target_player_hint
                && now_hud >= *seen_at + 1.0
            {
                sess.target_player_hint = None;
            }
        }
        if let Some((ref mut rec, rec_start)) = self.demo_recorder
            && let Some(ref sess) = self.game_session
        {
            let vh = (self.cam_pos[2] - sess.feet_pos[2]).round() as i32;
            let _ = rec.record_snapshot(
                rec_start.elapsed().as_secs_f32(),
                sess.feet_pos,
                [self.cam_pitch, self.cam_yaw + 90.0, 0.0],
                vh,
            );
        }
        let w = self.width as f32;
        let h = self.height as f32;
        if let Some(ref map) = self.active_map {
            let (widx, recoil, dmg_pitch, dmg_roll, origin_spring, bob_pru, run_pr, tp_player, projs, imps) = if let Some(sess) = &self.game_session {
                let factor = if sess.damage_view_kick.2 > 0.0 {
                    let elapsed = (0.5 - sess.damage_view_kick.2).max(0.0);
                    if elapsed < 0.1 { elapsed * 10.0 } else { (1.0 - (elapsed - 0.1) * 2.5).max(0.0) }
                } else {
                    0.0
                };
                let dp = sess.damage_view_kick.0 * factor * 0.35;
                let dr = sess.damage_view_kick.1 * factor * 0.35;
                let stride = sess.signed_stride();
                let bob_sin = stride.abs();
                let bob_speed = sess.bob_xy_speed.max(200.0);
                let crouch_scale = if self.keys_held.contains(&SDLK_C) { 3.0 } else { 1.0 };
                let bob_pru = [
                    0.002 * bob_sin * bob_speed * crouch_scale,
                    0.002 * stride * bob_speed * crouch_scale,
                    (0.005 * bob_sin * sess.bob_xy_speed).min(6.0),
                ];
                let (sy, cy) = self.cam_yaw.to_radians().sin_cos();
                let fwd_spd = -sy * sess.velocity[0] + cy * sess.velocity[1];
                let right_spd = cy * sess.velocity[0] + sy * sess.velocity[1];
                let rpr = [0.002 * fwd_spd, -0.005 * right_spd];
                let tp = if let Some(cam) = sess.death_cam {
                    Some((sess.feet_pos, cam.yaw, [0.0; 3], sess.active_weapon))
                } else if sess.third_person {
                    Some((sess.feet_pos, self.cam_yaw, sess.velocity, sess.active_weapon))
                } else {
                    None
                };
                (sess.active_weapon, sess.recoil_kick, dp, dr, sess.view_origin_spring_offset, bob_pru, rpr, tp, sess.projectiles.as_slice(), sess.impacts.as_slice())
            } else if let Some(snap) = &self.demo_last_snapshot {
                let demo_widx = (snap.player.active_weapon().max(0) as usize).min(HUD_WEAPONS.len() - 1);
                (demo_widx, 0.0, 0.0, 0.0, [0.0; 3], [0.0; 3], [0.0, 0.0], None, &[][..], self.demo_impacts.as_slice())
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
                let tp_pitch = if self.game_session.as_ref().is_some_and(|s| s.death_cam.is_some()) { 20.0 } else { base_pitch };
                map.calculate_third_person_camera(base_eye, tp_yaw, tp_pitch, 50.0, 0.0)
            } else {
                (base_eye, self.cam_yaw, base_pitch)
            };
            let gamma = brightness_to_gamma(self.display_settings.brightness);
            let render_fov = self.display_settings.fov as f32;
            let render_fov = self.game_session.as_ref().map_or(render_fov, |s| {
                s.zoom.vertical_fov(render_fov, self.zoom_fov, self.width, self.height)
            });
            #[cfg(test)]
            let (render_fov, dmg_roll) = demo_capture::projection(render_fov, dmg_roll);
            let vp = unsafe { self.game_viewport_pixels() };
            let gamma_fbo_active = (gamma - 1.0).abs() > 1e-3 && unsafe { self.gamma_post.begin_scene(vp) };
            let reduced = self.view_size < 100 && !self.game_session.as_ref().is_some_and(|s| s.match_result.is_some());
            if reduced {
                let (x, y, width, height) = world_viewport(vp, self.view_size);
                unsafe { glViewport(x, y, width, height); }
            }
            let map = self.active_map.as_mut().unwrap();
            let (mut preview_projs, mut preview_imps) = self.gallery.as_mut()
                .map(|gallery| gallery.begin_draw(map, self.cam_pos, time_sec))
                .unwrap_or_default();
            let projs = if preview_projs.is_empty() { projs } else {
                preview_projs.extend_from_slice(projs);
                &preview_projs
            };
            let imps = if preview_imps.is_empty() { imps } else {
                preview_imps.extend_from_slice(imps);
                &preview_imps
            };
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
                    active_weapon: widx,
                    recoil_kick: recoil,
                    fire_elapsed: self.game_session.as_ref().and_then(|s| s.weapon_fire_animation)
                        .and_then(|(weapon, elapsed)| (weapon == widx).then(|| {
                            if weapon == 6 {
                                self.game_session.as_ref().and_then(|s| s.hyperblaster_events.as_ref())
                                    .map_or(elapsed, |events| events.pose_elapsed(elapsed, map.view_weapon_frame_time(6)))
                            } else { elapsed }
                        })).or_else(|| demo_shot.and_then(|(shot, now)| shot.view_elapsed(now))),
                    release_elapsed: self.game_session.as_ref().and_then(|s| match widx {
                        1 => s.machinegun_release_elapsed,
                        6 => s.hyperblaster_release_elapsed,
                        7 => s.elektra_release_elapsed,
                        _ => None,
                    }),
                    switch: self.game_session.as_ref().and_then(|s| s.weapon_switch.map(|sw| match sw {
                        WeaponSwitchState::Holster { elapsed, .. } => (false, elapsed),
                        WeaponSwitchState::Draw { elapsed } => (true, elapsed),
                    })),
                    hand: self.game_session.as_ref().map_or(0, |s| s.weapon_hand),
                    gun_offset: self.game_session.as_ref().map_or([0.0; 3], |s| [
                        s.v_gun_offset[0] + s.view_weapon_spring.offset[0],
                        s.v_gun_offset[1] + s.view_weapon_spring.offset[1],
                        s.v_gun_offset[2] + s.view_weapon_spring.offset[2],
                    ]),
                    shotgun_reload: self.game_session.as_ref().is_some_and(|s| s.ammo[2] > 0)
                        || self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.weapon_ammo(2) > 0),
                    horizontal_speed: self.game_session.as_ref().map_or(0.0, |s| s.bob_xy_speed),
                    signed_stride: self.game_session.as_ref().filter(|s| s.on_ground && !s.noclip)
                        .map_or(0.0, |s| s.signed_stride()),
                    muzzle_flash: demo_flash || self.game_session.as_ref().is_some_and(|s| s.muzzle_flash_timer > 0.0),
                },
                projs,
                imps,
                self.game_session.as_ref().and_then(|s| s.ctf.as_ref()),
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
                    material_time: None,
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
                        && !self.game_session.as_ref().is_some_and(|s| s.briefing_text.is_some()),
                    bullet_marks: self.game_options.bullet_marks,
                    simple_items: self.game_options.simple_items,
                    brass_trail: true,
                    water_splashes: self.game_options.water_splashes,
                    show_shadows: self.game_options.show_shadows,
                    enhanced_shadows: self.advanced_graphics.enhanced_shadows,
                    compressed_textures: self.advanced_graphics.compressed_textures,
                    hw_lights: self.advanced_graphics.hw_lights,
                    smoke_trails: self.game_options.smoke_trails,
                    player_powerup_bits,
                    team_game: self.game_session.as_ref().is_some_and(|s| is_team_game(&s.task_type)),
                    domination_active: self.game_session.as_ref().is_some_and(|s| s.task_type.eq_ignore_ascii_case("Domination")),
                    damage_roll_deg: dmg_roll,
                    view_bob_pitch_roll_up: bob_pru,
                    view_run_pitch_roll: run_pr,
                    third_person_player: tp_player,
                    third_person_player_death: self.game_session.as_ref().and_then(|s| {
                        s.death_cam.map(|cam| (cam.elapsed as f32, (s.deaths as usize) % 6, s.death_gibbed))
                    }),
                    third_person_player_damage_levels: self.game_session.as_ref().map_or([0; 8], |s| s.body_group_levels),
                    mirror_player: self.game_session.as_ref().map(|s| {
                        if let Some(cam) = s.death_cam {
                            (s.feet_pos, cam.yaw, [0.0; 3], s.active_weapon)
                        } else {
                            (s.feet_pos, self.cam_yaw, s.velocity, s.active_weapon)
                        }
                    }),
                    mirror_player_fire_age: self.game_session.as_ref()
                        .and_then(|s| s.weapon_fire_animation.filter(|(w, _)| *w == s.active_weapon).map(|(_, e)| e)),
                    local_player_on_ground: self.game_session.as_ref().map_or(true, |s| s.on_ground),
                    local_player_crouching: self.keys_held.contains(&SDLK_C),
                    local_player_aim_pitch: base_pitch,
                    local_player_switch_progress: self.game_session.as_ref().and_then(|s| {
                        s.weapon_switch.map(|sw| sw.upper_progress(s.active_weapon,
                            map.view_weapon_frame_time(s.active_weapon)))
                    }),
                },
            );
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

                let briefing_active = self.game_session.as_ref().is_some_and(|s| s.briefing_text.is_some());
                let cx = w * 0.5;
                let cy = h * 0.5;
                // Crosshair (`ClientDrawCrosshair` 0x10021da0, `crosshairs.ses` Blend ONE ONE)
                // Suppressed during task briefing (`CMF_HIDE_HUD` 0x4 in `ClientDrawHudAndHandleMenus`).
                if !briefing_active {
                glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                if self.game_session.as_ref().is_some_and(|s| s.active_weapon == 4)
                    && let Some(ring) = self.crosshair_ring_tex
                {
                    let on_cd = self.game_session.as_ref().is_some_and(|s| s.fire_cooldown > 0.0);
                    let col = if on_cd { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0, 0.75] };
                    draw_tinted_textured_rect(ring, cx - 16.0, cy - 16.0, 32.0, 32.0, 0.0, 0.0, 1.0, 1.0, col);
                }
                let ch_type = self.player_setup.crosshair_type;
                if (1..=12).contains(&ch_type) {
                    if let Some(tex) = self.crosshair_tex {
                        let tile_w = 32.0 / tex.width.max(1) as f32;
                        let u0 = f32::from(ch_type - 1) * tile_w;
                        let u1 = f32::from(ch_type) * tile_w;
                        draw_tinted_textured_rect(tex, cx - 16.0, cy - 16.0, 32.0, 32.0, u0, 0.0, u1, 1.0, [1.0, 1.0, 1.0, 1.0]);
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
                    self.game_session.as_ref().and_then(|s| s.briefing_text.as_deref()),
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

                let domination = self.game_session.as_ref().is_some_and(|s| s.task_type.eq_ignore_ascii_case("Domination"));
                if !briefing_active && let Some(font) = &self.font {
                    let (title, mode, skill, bots_n, noclip, health, armor, weapon_idx, ammo_cnt, flash) = if let Some(ref sess) = self.game_session {
                        let widx = sess.active_weapon.min(HUD_WEAPONS.len() - 1);
                        (
                            sess.mission_title.as_str(),
                            sess.task_type.as_str(),
                            sess.bot_skill,
                            map.bots.len(),
                            sess.noclip,
                            sess.health,
                            sess.armor,
                            widx,
                            sess.ammo[weapon_ammo_slot(widx)],
                            sess.muzzle_flash_timer > 0.0,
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
                            snap.player.weapon_ammo(widx) as i32,
                            demo_flash,
                        )
                    } else {
                        (map.name.as_str(), "Free", 1, 0, false, 100, 0, 0, 999, false)
                    };
                    if flash {
                        draw_solid_rect(cx - 10.0, cy - 10.0, 20.0, 20.0, 1.0, 0.85, 0.35, 0.25);
                    }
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
                        let dom = domination;
                        let assault = sess.task_type.eq_ignore_ascii_case("Assault");
                        let ctf = sess.task_type.eq_ignore_ascii_case("CTF");
                        let tdm = is_tdm_task_type(&sess.task_type);
                        let flag_mode = ctf || assault;
                        let team_game = tdm || flag_mode || dom;
                        let (red, blue) = if flag_mode {
                            sess.ctf.as_ref().map(|c| (c.captures[1].to_string(), c.captures[0].to_string()))
                                .unwrap_or_else(|| ("--".to_string(), "--".to_string()))
                        } else if dom {
                            (map.dom_scores[1].to_string(), map.dom_scores[0].to_string())
                        } else if team_game {
                            let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                            let (one, two) = preview_team_scores(sess.frags, &bots);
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
                        if let Some((ref target_name, target_team, seen_at)) = sess.target_player_hint {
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
                        let personal = sess.frags.to_string();
                        let target_opt = sess.score_limit.filter(|&n| n > 0).map(|n| n.to_string());
                        let mut hud_slots: Vec<(String, [f32; 4])> = if !team_game {
                            // Mode 2 (DM): own frags (amber), leader frags / sv_DomPoints (amber), FragLimit (green).
                            let leader = map.bots.iter().map(|b| b.frags).fold(sess.frags, i32::max).to_string();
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
                        if let Some(game) = sess.ctf.as_ref() {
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
                    let speed_ups = self.game_session.as_ref().map_or(0.0, |s| s.velocity[0].hypot(s.velocity[1]));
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
                    if !self.console_open && !(domination && self.game_session.as_ref().is_some_and(|s| s.match_result.is_some())) {
                        if self.game_options.target_id && self.game_session.as_ref().is_some_and(|s| s.health > 0) {
                            let (fwd, _, _) = crate::frontend::map_view::camera_axes(self.cam_yaw, self.cam_pitch);
                            if let Some(tid) = map.target_bot_under_crosshair(self.cam_pos, fwd, 2048.0) {
                                let bot = &map.bots[tid];
                                let bname = bot.roster.option(b"n").unwrap_or(&bot.roster.logic);
                                let is_team = self.game_session.as_ref().is_some_and(|s| is_team_game(&s.task_type));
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
                        }
                        let notify_font = self.fonts[0].as_ref().unwrap_or(font);
                        let mut row = 0usize;
                        for (line, ts) in &self.console_notify {
                            if time_sec < *ts + 3.0 {
                                let top = if self.show_map_info { INFO_Y + INFO_HEIGHT + 6.0 } else if domination { 84.0 } else { 5.0 };
                                draw_bitmap_text(notify_font, line, 12.0, top + row as f32 * 18.0, 1.0, 1.0);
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
                            let orders: Vec<Vec<u8>> = match self.game_session.as_ref().map(|s| s.task_type.as_str()) {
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
                        && let Some(ref name) = self.demo_playing_name
                    {
                        let play_lbl = self.sub_menu.localization.get_or("DemoPlay", b"Playback demo file");
                        let line1 = concat_bytes(&[play_lbl, b" \"", name.as_bytes(), b"\"..."]);
                        let w1 = measure_bitmap_text_width(font, &line1, 1.0);
                        draw_bitmap_text_colored(font, &line1, (w - w1) * 0.5, 20.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                        if let Some((start, frames)) = self.demo_timedemo {
                            let secs = start.elapsed().as_secs_f32().max(0.001);
                            let frm_lbl = self.sub_menu.localization.get_or("DemoFrame", b"Current frame:");
                            let frm_sfx = format!(" {frames}  Avg. FPS: {:.2}", frames as f32 / secs);
                            let line2 = concat_bytes(&[frm_lbl, frm_sfx.as_bytes()]);
                            let w2 = measure_bitmap_text_width(font, &line2, 1.0);
                            draw_bitmap_text_colored(font, &line2, (w - w2) * 0.5, 34.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                        }
                    }

                    // Bottom-left Health / Armor HUD (+ Tactical body diagram & medipack icon)
                    if let Some(ref sess) = self.game_session {
                        if let Some(iface) = self.iface_tex {
                            let organ_bits = crate::frontend::map_view::tactical_organ_state_bits(
                                sess.tactical_organ_damage,
                                sess.tactical_bleed,
                                sess.weapon_rules.tct_critical_piersing,
                                sess.medipacks > 0,
                            );
                            let blink_on = ((time_sec / 0.3) as u64).is_multiple_of(2);
                            draw_tactical_body_diagram_hud(iface, w, h, organ_bits, sess.weapon_rules.tactical_mode, blink_on);
                        }
                    }
                    let blink_on = ((time_sec / 0.3) as u64).is_multiple_of(2);
                    let hp_col = if health < 25 {
                        if blink_on { [1.0, 0.25, 0.0, 1.0] } else { [1.0, 0.25, 0.0, 0.15] }
                    } else if health <= 100 {
                        [0.804, 0.196, 0.0, 0.85]
                    } else {
                        [1.0, 0.64, 0.24, 0.85]
                    };
                    let ar_col = if armor > 0 && armor < 25 {
                        if blink_on { [1.0, 0.25, 0.0, 1.0] } else { [1.0, 0.25, 0.0, 0.15] }
                    } else if armor <= 100 {
                        [0.804, 0.196, 0.0, 0.85]
                    } else {
                        [1.0, 0.64, 0.24, 0.85]
                    };
                    if let Some(iface) = self.iface_tex {
                        // Bottom-left status HUD background (`ClientDrawStatusHud` 0x10022430: (1,144,155,110) at (0, h-110))
                        let demo = self.demo_last_snapshot.as_ref();
                        if demo.is_some() {
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE);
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
                        if health > 25 || blink_on {
                            draw_iface_hud_number(iface, 7.0, h - 95.0, &format!("{health:3}"), true, false, hp_col);
                        }
                        let weapons = self.game_session.as_ref().map(|s| s.owned_weapons)
                            .or_else(|| demo.map(|s| std::array::from_fn(|i| s.player.owned_weapons_mask() & (1 << i) != 0)));
                        if let Some(weapons) = weapons {
                            for (idx, &owned) in weapons.iter().enumerate() {
                                let col = if owned {
                                    [0.804, 0.196, 0.0, 0.85]
                                } else {
                                    [0.196, 0.082, 0.0, if demo.is_some() { 0.85 } else { 0.2 }]
                                };
                                draw_iface_hud_number(iface, 12.0 + idx as f32 * 16.0, h - 22.0, &format!("{}", idx + 1), false, false, col);
                            }
                            if demo.is_some() || (weapon_idx > 0 && (ammo_cnt >= 10 || blink_on)) {
                                let ammo_col = if ammo_cnt < 10 {
                                    [1.0, 0.08, 0.0, 1.0]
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
                        let mut py = h * 0.5 + 20.0;
                        for (label, timer, col) in [
                            ("FATALITY", sess.fatality_timer, [1.0, 0.35, 0.25, 1.0]),
                            ("BOOMER", sess.boomer_timer, [0.35, 0.75, 1.0, 1.0]),
                            ("PROTECT", sess.protector_timer, [0.35, 0.95, 0.45, 1.0]),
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
                    if let Some(ref sess) = self.game_session {
                        let model_lc = String::from_utf8_lossy(&sess.player_model).to_ascii_lowercase();
                        let portrait = self.player_portraits.iter()
                            .find(|(k, _)| model_lc.contains(k))
                            .or_else(|| self.player_portraits.first())
                            .map(|(_, t)| *t);
                        if let Some(ptex) = portrait {
                            let px = (w * 0.5 - 220.0).max(240.0);
                            let py = h - 70.0;
                            let team_game = is_team_game(&sess.task_type);
                            if team_game {
                                draw_solid_rect(px - 2.0, py - 2.0, 68.0, 68.0, 0.15, 0.40, 1.0, 0.90);
                            }
                            draw_tinted_textured_rect(ptex, px, py, 64.0, 64.0, 0.0, 0.0, 1.0, 1.0, [0.988_235, 0.988_235, 0.988_235, 1.0]);
                        }
                    }

                    // Bottom-right Weapon & Ammo HUD + 85x64 Weapon HUD Icon (`ClientDrawCurrentWeaponHudIcon` 0x10023a70)
                    if self.demo_last_snapshot.is_none() || self.iface_tex.is_none() {
                        let wep = HUD_WEAPONS[weapon_idx.min(HUD_WEAPONS.len() - 1)];
                        let has_wep_icon = self.game_session.is_some()
                            && self.weapon_hud_icons.get(weapon_idx).and_then(|o| *o).is_some();
                        let box_right = if has_wep_icon { w - 92.0 } else { w - 12.0 };
                        draw_solid_rect((box_right - 270.0).max(0.0), h - 54.0, 270.0, 42.0, 0.03, 0.05, 0.09, 0.72);
                        let ammo_str = if weapon_idx == 0 && self.demo_last_snapshot.is_none() { "INF".to_string() } else { format!("{ammo_cnt:3}") };
                        let wep_text = format!("[{}] {}  ({})", weapon_idx + 1, wep, ammo_str);
                        let ammo_col = if weapon_idx > 0 && ammo_cnt < 10 {
                            if blink_on { [1.0, 0.25, 0.0, 1.0] } else { [1.0, 0.25, 0.0, 0.15] }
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
                    // x = 160, y = h - 48, 48x48, additive `ONE ONE`, 2.0s fade in/out.
                    if let Some((icon_name, elapsed)) = self.game_session.as_ref().and_then(|s| s.last_pickup_hud)
                        && let Some(&tex) = self.simple_item_icons.get(icon_name)
                    {
                        let fade = if elapsed < 1.0 { elapsed } else { 2.0 - elapsed }.clamp(0.0, 1.0);
                        if fade > 0.01 {
                            glBlendFunc(GL_ONE, GL_ONE);
                            draw_tinted_textured_rect(tex, 160.0, h - 48.0, 48.0, 48.0, 0.0, 0.0, 1.0, 1.0, [fade, fade, fade, fade]);
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        }
                    }

                    // Directional damage indicator flash
                    if let Some((pk, rk, rem)) = self.game_session.as_ref().and_then(|s| s.damage_indicator) {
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
                        let highlight_t = (sess.weapon_bar_highlight_timer / 1.5).clamp(0.0, 1.0);
                        if highlight_t > 0.01 {
                            let label = HUD_WEAPONS[weapon_idx.min(HUD_WEAPONS.len() - 1)];
                            let lw = measure_bitmap_text_width(font, label.as_bytes(), 1.0);
                            draw_bitmap_text_colored(font, label.as_bytes(), (w - lw) * 0.5, bar_y - 18.0, 1.0, 1.0, [1.0, 0.92, 0.40, highlight_t]);
                        }
                        for (idx, &owned) in sess.owned_weapons.iter().enumerate() {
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
                        || self.game_session.as_ref().is_some_and(|s| s.match_result.is_some() && s.announcement_remaining == 0.0);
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
                            let team_game = is_team_game(&sess.task_type);
                            let x = (w * 0.1).max(0.0);
                            let y = 64.0;
                            let width = w * 0.8;
                            let rows = ((h - y - 70.0).max(0.0) / 20.0) as usize;
                            draw_solid_rect(x, y, width, (h - y - 58.0).max(0.0), 0.03, 0.05, 0.09, 0.90);
                            let mins = (sess.match_elapsed as u32) / 60;
                            let secs = (sess.match_elapsed as u32) % 60;
                            let loc = &self.sub_menu.localization;
                            let mut header = Vec::with_capacity(72);
                            let is_intermission = sess.match_result.is_some();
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
                            let mut scores = vec![(sess.frags, sess.deaths)];
                            scores.extend(map.bots.iter().map(|bot| (bot.frags, bot.deaths)));
                            let order = preview_standings(&scores);
                            if let Some(result) = sess.match_result {
                                let rkey = sess.match_end_reason.unwrap_or("FragLimitHit");
                                let reason = loc.get_or(rkey, match_reason_fallback(rkey));
                                let outcome = match result {
                                    MatchResult::Win => "VICTORY",
                                    MatchResult::Loss => "DEFEAT",
                                    MatchResult::Draw => "DRAW",
                                };
                                let banner = concat_bytes(&[reason, format!(" - {outcome} (ENTER / ESC: MENU)").as_bytes()]);
                                draw_bitmap_text_colored(font, &banner, x + 12.0, y + 26.0, 1.0, 1.0, [0.30, 0.95, 0.45, 1.0]);
                            } else if team_game {
                                let (blue_s, red_s) = if let Some(ctf) = &sess.ctf {
                                    (ctf.captures[0], ctf.captures[1])
                                } else if sess.task_type.eq_ignore_ascii_case("Domination") {
                                    (map.dom_scores[0], map.dom_scores[1])
                                } else {
                                    let mut b = sess.frags;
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
                                    line.extend_from_slice(format!("{:<8} {:<6} {:02}:{:02}    ", sess.frags, 0, mins, secs).as_bytes());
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
                                if let Some(game) = sess.ctf.as_ref() {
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
                if let Some(sess) = &self.game_session && sess.announcement_remaining > 0.0 {
                    if let (Some(font), Some(key)) = (&self.font, sess.match_end_reason) {
                        let message = self.sub_menu.localization.get_or(key, match_reason_fallback(key));
                        let x = (w - measure_bitmap_text_width(font, message, 1.0)) * 0.5;
                        draw_bitmap_text_colored(font, message, x, h * 0.3, 1.0, 1.0, [1.0, 0.95, 0.65, 1.0]);
                    }
                } else if let Some(result) = self.game_session.as_ref().and_then(|s| s.match_result) {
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
                            let rkey = self.game_session.as_ref().and_then(|s| s.match_end_reason).unwrap_or("FragLimitHit");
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

    unsafe fn draw_sub_window_ui(&self, idx: usize, now: f64) { unsafe {
        let win = &self.layout.sub_windows[idx.min(4)];
        let (px, py, pw, ph) = self.active_sub_window_rect(idx);
        let title: &[u8] = if idx == 2 && self.settings_sub == Some(2) {
            self.sub_menu.localization.get_or("Dispset", b"Display Settings")
        } else if idx == 2 && self.settings_sub == Some(3) {
            self.sub_menu.localization.get_or("GameOpt", b"Game Options")
        } else if idx == 2 && self.settings_sub == Some(4) {
            self.sub_menu.localization.get_or("PlSet", b"Player Setup")
        } else {
            &win.title
        };
        draw_og_window(px, py, pw, ph, title, self.font.as_ref(), self.window_background.as_ref());
        let enabled = !self.console_open && !self.quit_confirm_open && !self.welcome_open;
        let pulse = |id, focused: bool| self.menu_pulses.sample(id, enabled && focused, now);
        let over = |x: f32, y: f32, w: f32, h: f32| {
            (x..=x + w).contains(&self.mouse_vx) && (y..=y + h).contains(&self.mouse_vy)
        };
        let close = pulse(Control::Close(idx), over(px + pw - 20., py + 3., 16., 16.));
        draw_og_button(px + pw - 20.0, py + 3.0, 16.0, 16.0, b"X", close, self.font.as_ref());
                if let Some(font) = &self.font {
                    let black = [0.05, 0.05, 0.06, 1.0];
                    match idx {
                        0 => {
                            // Single Player ([SGWnd]): OG mission card + optional Custom Maps tab
                            let sp = &self.layout.single_player;
                            let has_custom = !self.sub_menu.custom_maps.is_empty();
                            let custom_tab = has_custom && self.sub_menu.single_player_custom_tab;
                            let card_label: &[u8] = if custom_tab { b"Custom Map" } else { &sp.mission_label };
                            draw_bitmap_text_colored(font, card_label, sp.mission_label_x, sp.mission_label_y, 1.0, 1.0, black);
                            draw_bitmap_text_colored(font, &sp.skill_label, sp.skill_label_x, sp.skill_label_y, 1.0, 1.0, black);

                            if let Some(tex) = self.mission_preview {
                                draw_textured_rect(tex, sp.preview_x, sp.preview_y, 96.0, 96.0, 0.0, 0.0, 1.0, 1.0, 1.0);
                            } else {
                                draw_bevel_box(sp.preview_x, sp.preview_y, 96.0, 96.0, [0.12, 0.14, 0.18, 0.90], true);
                            }

                            let desc_h = ((sp.prev_btn.y - 10.0) - sp.desc_y).max(185.0);
                            if custom_tab {
                                let total = self.sub_menu.custom_maps.len();
                                let sel = self.sub_menu.selected_custom_map.min(total - 1);
                                let pack = &self.sub_menu.custom_maps[sel];
                                let max_info_w = (sp.skill_x - 10.0 - sp.name_x).max(100.0);
                                let header = format!("{} ({}/{})", pack.title, sel + 1, total);
                                let map_line = format!("Map: {} [Custom]", pack.map_name);
                                let game_type_line = match pack.short_mode() {
                                    "CTF" => "Capture the Flag",
                                    "DOM" => "Domination",
                                    "TDM" => "Team Deathmatch",
                                    "AS" => "Assault",
                                    _ => "Deathmatch",
                                };
                                let bots_line = if pack.has_botmap {
                                    "Bots: Ready (rmp)"
                                } else {
                                    "Bots: Free roam (no navmap)"
                                };
                                let mut info_y = sp.name_y;
                                let info_max_y = sp.desc_y - 16.0;
                                for raw_line in [header.as_bytes(), map_line.as_bytes(), game_type_line.as_bytes(), bots_line.as_bytes()] {
                                    for wrapped in measure_and_wrap_font_text(font, raw_line, max_info_w) {
                                        if info_y > info_max_y {
                                            break;
                                        }
                                        draw_bitmap_text_colored(font, &wrapped, sp.name_x, info_y, 1.0, 1.0, black);
                                        info_y += 18.0;
                                    }
                                }

                                // Scrollable custom-map list inside the description box.
                                draw_bevel_box(sp.desc_x, sp.desc_y, sp.desc_w, desc_h, [0.88, 0.90, 0.92, 0.92], true);
                                let row_h = 20.0f32;
                                let visible = ((desc_h - 8.0) / row_h).floor().max(1.0) as usize;
                                let has_scroll = total > visible;
                                let max_scroll = total.saturating_sub(visible);
                                let scroll = self.sub_menu.custom_map_scroll.min(max_scroll);
                                let row_w = if has_scroll { sp.desc_w - 30.0 } else { sp.desc_w - 12.0 };
                                for row in 0..visible {
                                    let idx_m = scroll + row;
                                    let Some(entry) = self.sub_menu.custom_maps.get(idx_m) else { break };
                                    let rx = sp.desc_x + 6.0;
                                    let ry = sp.desc_y + 4.0 + row as f32 * row_h;
                                    let selected = idx_m == sel;
                                    let hovered = !self.console_open && over(rx, ry, row_w, row_h - 1.0);
                                    let fill = if selected {
                                        [0.24, 0.42, 0.70, 0.95]
                                    } else if hovered {
                                        [0.38, 0.54, 0.76, 0.95]
                                    } else if row % 2 == 0 {
                                        [0.82, 0.84, 0.87, 0.90]
                                    } else {
                                        [0.78, 0.80, 0.84, 0.90]
                                    };
                                    draw_bevel_box(rx, ry, row_w, row_h - 1.0, fill, selected || hovered);
                                    let bot_tag = if entry.has_botmap { " [Bots]" } else { "" };
                                    let label = if entry.title.eq_ignore_ascii_case(&entry.id)
                                        || entry.title.eq_ignore_ascii_case(&entry.map_name)
                                    {
                                        format!("{} [{}]{bot_tag}", entry.id, entry.short_mode())
                                    } else {
                                        format!("{} - {} [{}]{bot_tag}", entry.id, entry.title, entry.short_mode())
                                    };
                                    let tc = if selected || hovered { [0.96, 0.98, 1.0, 1.0] } else { black };
                                    let clipped = measure_and_wrap_font_text(font, label.as_bytes(), (row_w - 10.0).max(40.0));
                                    if let Some(first) = clipped.first() {
                                        draw_bitmap_text_colored(font, first, rx + 5.0, ry + 2.0, 1.0, 1.0, tc);
                                    }
                                }
                                if has_scroll {
                                    let sb_x = sp.desc_x + sp.desc_w - 22.0;
                                    let up_y = sp.desc_y + 4.0;
                                    let dn_y = sp.desc_y + desc_h - 24.0;
                                    draw_bevel_box(sb_x, up_y, 18.0, 18.0, [0.76, 0.78, 0.82, 0.95], scroll > 0);
                                    draw_bitmap_text_colored(font, b"^", sb_x + 5.0, up_y + 2.0, 1.0, 1.0, black);
                                    draw_bevel_box(sb_x, dn_y, 18.0, 18.0, [0.76, 0.78, 0.82, 0.95], scroll < max_scroll);
                                    draw_bitmap_text_colored(font, b"v", sb_x + 5.0, dn_y + 2.0, 1.0, 1.0, black);
                                }
                            } else if let Some(m) = self.sub_menu.missions.get(self.sub_menu.selected_mission) {
                                let max_info_w = (sp.skill_x - 10.0 - sp.name_x).max(100.0);
                                let mut header = m.desc_map.clone();
                                header.extend_from_slice(
                                    format!(
                                        " ({}/{})",
                                        self.sub_menu.selected_mission + 1,
                                        self.sub_menu.missions.len()
                                    )
                                    .as_bytes(),
                                );
                                header.extend_from_slice(if self.sub_menu.unlocked_missions.contains(mission_progress_key(m)) {
                                    b" [UNLOCKED]"
                                } else {
                                    b" [TEST ACCESS]"
                                });

                                let loc = &self.sub_menu.localization;
                                let mut map_line = loc.get_or("Map", b"Map").to_vec();
                                map_line.extend_from_slice(b": ");
                                map_line.extend_from_slice(&m.map);

                                let task_str = String::from_utf8_lossy(&m.task_type);
                                let gt_key = if is_dm_task_type(&task_str) {
                                    "GameType_Deathmatch"
                                } else if is_tdm_task_type(&task_str) {
                                    "GameType_TeamDeathmatch"
                                } else if m.task_type.eq_ignore_ascii_case(b"CTF") {
                                    "GameType_CTF"
                                } else if m.task_type.eq_ignore_ascii_case(b"Domination") {
                                    "GameType_Domination"
                                } else if m.task_type.eq_ignore_ascii_case(b"Assault") {
                                    "GameType_Assault"
                                } else {
                                    "GameType_Single"
                                };
                                let game_type_line = loc.get_or(gt_key, &m.task_type).to_vec();

                                let is_tactical = if !m.mod_game.is_empty() {
                                    m.mod_game.eq_ignore_ascii_case(b"Tactical")
                                } else {
                                    self.sub_menu.active_profile.eq_ignore_ascii_case("Tactical")
                                };
                                let (mg_key, mg_fallback): (&str, &[u8]) = if is_tactical {
                                    ("GameMode_Tactical", b"Tactical")
                                } else if m.mod_game.is_empty() || m.mod_game.eq_ignore_ascii_case(b"Arcade") {
                                    ("GameMode_Arcade", b"Arcade")
                                } else {
                                    ("GameMode_Unknown", &m.mod_game)
                                };
                                let mut mode_line = loc.get_or("GameMode", b"Mode:").to_vec();
                                mode_line.push(b' ');
                                mode_line.extend_from_slice(loc.get_or(mg_key, mg_fallback));

                                let mut info_y = sp.name_y;
                                let info_max_y = sp.desc_y - 16.0;
                                for raw_line in [header, map_line, game_type_line, mode_line] {
                                    for wrapped in measure_and_wrap_font_text(font, &raw_line, max_info_w) {
                                        if info_y > info_max_y {
                                            break;
                                        }
                                        draw_bitmap_text_colored(font, &wrapped, sp.name_x, info_y, 1.0, 1.0, black);
                                        info_y += 18.0;
                                    }
                                }

                                draw_bevel_box(sp.desc_x, sp.desc_y, sp.desc_w, desc_h, [0.88, 0.90, 0.92, 0.92], true);
                                let mut lines = measure_and_wrap_font_text(font, &m.description, (sp.desc_w - 12.0).max(64.0));
                                let bots = mission_bot_roster(m, self.sub_menu.bot_skill);
                                if !bots.is_empty() {
                                    lines.push(Vec::new());
                                    lines.push(format!("Bots ({}): {}", bots.len(), self.sub_menu.bot_names.len()).into_bytes());
                                }
                                let max_desc_rows = ((desc_h - 12.0) / 19.0).floor().max(1.0) as usize;
                                for (row, line) in lines.iter().take(max_desc_rows).enumerate() {
                                    draw_bitmap_text_colored(
                                        font,
                                        line,
                                        sp.desc_x + 6.0,
                                        sp.desc_y + 6.0 + row as f32 * 19.0,
                                        1.0,
                                        1.0,
                                        black,
                                    );
                                }
                            }

                            let skills = [
                                self.sub_menu.localization.get_or("EASY", b"Easy"),
                                self.sub_menu.localization.get_or("MEDIUM", b"Medium"),
                                self.sub_menu.localization.get_or("HARD", b"Hard"),
                                self.sub_menu.localization.get_or("Impossible", b"Impossible"),
                            ];
                            for (i, label) in skills.iter().enumerate() {
                                let ry = sp.skill_y + i as f32 * 18.0;
                                let selected = self.sub_menu.bot_skill == i;
                                let fill = if selected {
                                    [0.32, 0.48, 0.72, 0.95]
                                } else {
                                    [0.82, 0.84, 0.87, 0.90]
                                };
                                draw_bevel_box(sp.skill_x, ry, sp.skill_w, 16.0, fill, selected);
                                let alpha = pulse(Control::Skill, !selected && over(sp.skill_x, ry, sp.skill_w, 16.));
                                let tc = if selected { [0.96, 0.98, 1.0, 1.0] } else { [0.05, 0.05, 0.06, alpha.unwrap_or(1.)] };
                                draw_bitmap_text_colored(font, label, sp.skill_x + 8.0, ry + 1.0, 1.0, 1.0, tc);
                            }

                            for (i, btn) in [&sp.prev_btn, &sp.next_btn, &sp.start_btn, &sp.close_btn].into_iter().enumerate() {
                                let hovered = !self.console_open
                                    && self.mouse_vx >= btn.x
                                    && self.mouse_vx <= btn.x + btn.w
                                    && self.mouse_vy >= btn.y
                                    && self.mouse_vy <= btn.y + btn.h;
                                draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, pulse(Control::Mission(i), hovered), Some(font));
                            }

                            if has_custom {
                                let tab_y = sp.prev_btn.y;
                                let camp_x = sp.prev_btn.x + 325.0;
                                let cust_x = camp_x + 125.0;
                                let camp_w = 120.0;
                                let cust_w = (sp.desc_x + sp.desc_w - cust_x).max(110.0);
                                let custom_label = format!("Custom ({})", self.sub_menu.custom_maps.len());
                                for (active_tab, tx, tw, label) in [
                                    (!custom_tab, camp_x, camp_w, b"Campaign".as_slice()),
                                    (custom_tab, cust_x, cust_w, custom_label.as_bytes()),
                                ] {
                                    let hovered = !self.console_open && over(tx, tab_y, tw, 21.0);
                                    let fill = if active_tab {
                                        [0.32, 0.48, 0.72, 0.96]
                                    } else if hovered {
                                        [0.88, 0.90, 0.94, 0.96]
                                    } else {
                                        [0.80, 0.82, 0.85, 0.92]
                                    };
                                    draw_bevel_box(tx, tab_y, tw, 21.0, fill, active_tab);
                                    let text_w = measure_bitmap_text_width(font, label, 1.0);
                                    let tc = if active_tab { [0.96, 0.98, 1.0, 1.0] } else { black };
                                    draw_bitmap_text_colored(font, label, tx + ((tw - text_w) * 0.5).max(4.0), tab_y + 3.0, 1.0, 1.0, tc);
                                }
                            }
                        }
                        1 => {
                            // Multiplayer ([MGWnd])
                            draw_bitmap_text_colored(font, b"Network: UDP port 27960", px + 14.0, py + 38.0, 1.0, 1.0, black);
                            draw_bitmap_text_colored(font, b"Modes: Deathmatch, TeamDM, CTF", px + 14.0, py + 62.0, 1.0, 1.0, black);
                            draw_og_button(px + 12.0, py + 100.0, 168.0, 24.0, b"Host Server", None, Some(font));
                            draw_og_button(px + 196.0, py + 100.0, 168.0, 24.0, b"Find Servers", None, Some(font));
                        }
                        2 => {
                            // Settings ([SetWnd]): 7 OG category buttons or active category
                            if let Some(cat) = self.settings_sub {
                                // 10041d30: the entire choice group shares one clock.
                                // The selected item stays opaque even under the pointer.
                                let choice = |id, x, y, width, selected: bool, enabled: bool, label: &[u8]| {
                                    let focused = enabled && !selected && !self.resolution_dropdown_open
                                        && self.active_slider.is_none() && over(x, y, width, 16.);
                                    draw_og_checkbox_state(x, y, selected, enabled, label, pulse(id, focused), Some(font));
                                };
                                let cat_name = self.layout.settings_buttons.get(cat).map(|b| b.label.as_slice()).unwrap_or(b"Settings");
                                if cat != 1 && cat != 2 && cat != 3 && cat != 4 && !(cat == 0 && self.bindings_open) {
                                    draw_bitmap_text_colored(font, cat_name, px + 14.0, py + 32.0, 1.0, 1.0, black);
                                }
                                match cat {
                                    0 => {
                                        if self.bindings_open {
                                            for (i, name) in BIND_NAMES.iter().enumerate() {
                                                let label = format!("{name}: {}", binding_label(self.controls_settings.keys[i]));
                                                let y = py + 32.0 + i as f32 * 28.0;
                                                let hovered = !self.console_open && display_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == i);
                                                let active = self.binding_wait.map_or(hovered, |key| key == i);
                                                draw_og_button(px + 12.0, y, 236.0, 24.0, label.as_bytes(), pulse(Control::Binding(i), active), Some(font));
                                            }
                                        } else {
                                            let rows = [
                                                format!("Sensitivity: <  {}%  >", self.controls_settings.sensitivity),
                                                format!("Invert Y: {}", if self.controls_settings.invert_y { "On" } else { "Off" }),
                                                format!("Mouse: {}", if self.controls_settings.capture_mouse { "Captured" } else { "Drag to look" }),
                                            ];
                                            for (i, label) in rows.iter().enumerate() {
                                                let y = py + 60.0 + i as f32 * 28.0;
                                                let hovered = !self.console_open && audio_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == i);
                                                draw_og_button(px + 12.0, y, 236.0, 24.0, label.as_bytes(), pulse(Control::Setting(cat, i), hovered), Some(font));
                                            }
                                            let keys = pulse(Control::Setting(cat, 3), over(px + 12., py + 144., 236., 24.));
                                            draw_og_button(px + 12.0, py + 144.0, 236.0, 24.0, b"Movement keys", keys, Some(font));
                                        }
                                    }
                                    1 => {
                                        let aud: &[u8] = if self.music.enabled { b"System default output" } else { b"Music disabled by startup" };
                                        draw_bitmap_text_colored(font, aud, px + 14.0, py + 32.0, 1.0, 1.0, black);

                                        let (mx, my, mw, mh) = sound_settings_row_rect(0);
                                        let music_active = self.active_slider == Some(ActiveSlider::Music)
                                            || (!self.console_open
                                                && self.active_slider.is_none()
                                                && sound_settings_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == 0));
                                        let music_val = format!("{}%", self.audio_settings.music);
                                        draw_og_slider(
                                            px + mx,
                                            py + my,
                                            mw,
                                            mh,
                                            b"Music",
                                            music_val.as_bytes(),
                                            slider_fraction(i32::from(self.audio_settings.music), 0, 100),
                                            DISPLAY_SLIDER_TRACK_OFFSET_X,
                                            DISPLAY_SLIDER_TRACK_W,
                                            pulse(Control::Setting(cat, 0), music_active),
                                            Some(font),
                                        );

                                        let (ex, ey, ew, eh) = sound_settings_row_rect(1);
                                        let fx_active = self.active_slider == Some(ActiveSlider::Effects)
                                            || (!self.console_open
                                                && self.active_slider.is_none()
                                                && sound_settings_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == 1));
                                        let fx_val = format!("{}%", self.audio_settings.effects);
                                        draw_og_slider(
                                            px + ex,
                                            py + ey,
                                            ew,
                                            eh,
                                            b"Effects",
                                            fx_val.as_bytes(),
                                            slider_fraction(i32::from(self.audio_settings.effects), 0, 100),
                                            DISPLAY_SLIDER_TRACK_OFFSET_X,
                                            DISPLAY_SLIDER_TRACK_W,
                                            pulse(Control::Setting(cat, 1), fx_active),
                                            Some(font),
                                        );

                                        let toggles = [
                                            (2usize, format!("Mute: {}", if self.audio_settings.muted { "On" } else { "Off" })),
                                            (3usize, format!("3D Sound: {}", if self.audio_settings.sound_3d { "On" } else { "Off" })),
                                            (4usize, format!("Reverse Stereo: {}", if self.audio_settings.reverse_stereo { "On" } else { "Off" })),
                                            (5usize, format!("CD Audio: {}", if self.audio_settings.cd_audio { "On" } else { "Off" })),
                                        ];
                                        for (i, label) in toggles {
                                            let (rx, ry, rw, rh) = sound_settings_row_rect(i);
                                            let hovered = !self.console_open
                                                && self.active_slider.is_none()
                                                && sound_settings_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == i);
                                            draw_og_button(px + rx, py + ry, rw, rh, label.as_bytes(), pulse(Control::Setting(cat, i), hovered), Some(font));
                                        }
                                    }
                                    2 => {
                                        // Left pane: core display controls + FOV / Brightness sliders
                                        let on_off = |value| if value { "On" } else { "Off" };
                                        let renderer_label = {
                                            #[cfg(target_os = "emscripten")]
                                            {
                                                "Renderer: WebGL 2.0".to_string()
                                            }
                                            #[cfg(not(target_os = "emscripten"))]
                                            {
                                                let name = match self.display_settings.gl_backend {
                                                    crate::frontend::gl_backend::GlBackendKind::Legacy => "OpenGL 1.1",
                                                    crate::frontend::gl_backend::GlBackendKind::Modern => "OpenGL 3.3 Core",
                                                };
                                                format!("Renderer: {name}")
                                            }
                                        };
                                        let left_buttons: [(usize, String); 5] = [
                                            (0, format!("Fullscreen: {}", on_off(self.sub_menu.fullscreen))),
                                            (2, format!("VSync: {}", on_off(self.display_settings.vsync))),
                                            (3, format!("Map filter: {}", if self.display_settings.linear_filter { "Linear" } else { "Nearest" })),
                                            (4, format!("Lightmaps: {}", on_off(self.display_settings.lightmaps))),
                                            (7, renderer_label),
                                        ];
                                        for (i, label) in &left_buttons {
                                            let y = py + 32.0 + *i as f32 * 28.0;
                                            let hovered = !self.console_open
                                                && !self.resolution_dropdown_open
                                                && self.active_slider.is_none()
                                                && display_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == *i);
                                            draw_og_button(px + 12.0, y, 236.0, 24.0, label.as_bytes(), pulse(Control::Setting(cat, *i), hovered), Some(font));
                                        }

                                        let res_label = format!(
                                            "{}{}x{} ({})",
                                            if self.auto_resolution { "Auto: " } else { "" },
                                            self.width,
                                            self.height,
                                            format_aspect_ratio(self.width, self.height),
                                        );
                                        let res_hovered = !self.console_open
                                            && self.active_slider.is_none()
                                            && display_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == 1);
                                        draw_og_dropdown_button(
                                            px + 12.0,
                                            py + 32.0 + 28.0,
                                            236.0,
                                            24.0,
                                            res_label.as_bytes(),
                                            self.resolution_dropdown_open,
                                            pulse(Control::Setting(cat, 1), res_hovered && !self.resolution_dropdown_open),
                                            Some(font),
                                        );

                                        let fov_y = py + 32.0 + 5.0 * 28.0;
                                        let fov_active = self.active_slider == Some(ActiveSlider::Fov)
                                            || (!self.console_open
                                                && !self.resolution_dropdown_open
                                                && self.active_slider.is_none()
                                                && display_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == 5));
                                        let fov_val = format!("{}", self.display_settings.fov);
                                        draw_og_slider(
                                            px + DISPLAY_SLIDER_ROW_X,
                                            fov_y,
                                            DISPLAY_SLIDER_ROW_W,
                                            24.0,
                                            b"FOV",
                                            fov_val.as_bytes(),
                                            slider_fraction(self.display_settings.fov, FOV_MIN, FOV_MAX),
                                            DISPLAY_SLIDER_TRACK_OFFSET_X,
                                            DISPLAY_SLIDER_TRACK_W,
                                            pulse(Control::Setting(cat, 5), fov_active),
                                            Some(font),
                                        );

                                        let br_y = py + 32.0 + 6.0 * 28.0;
                                        let br_active = self.active_slider == Some(ActiveSlider::Brightness)
                                            || (!self.console_open
                                                && !self.resolution_dropdown_open
                                                && self.active_slider.is_none()
                                                && display_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == 6));
                                        let br_val = format!("{}%", self.display_settings.brightness);
                                        draw_og_slider(
                                            px + DISPLAY_SLIDER_ROW_X,
                                            br_y,
                                            DISPLAY_SLIDER_ROW_W,
                                            24.0,
                                            b"Brightness",
                                            br_val.as_bytes(),
                                            slider_fraction(self.display_settings.brightness, BRIGHTNESS_MIN, BRIGHTNESS_MAX),
                                            DISPLAY_SLIDER_TRACK_OFFSET_X,
                                            DISPLAY_SLIDER_TRACK_W,
                                            pulse(Control::Setting(cat, 6), br_active),
                                            Some(font),
                                        );

                                        // Vertical divider between basic and advanced settings
                                        let div_x = px + DISPLAY_DIVIDER_X;
                                        draw_solid_rect(div_x, py + 26.0, 1.0, ph - 66.0, 0.34, 0.36, 0.40, 0.85);
                                        draw_solid_rect(div_x + 1.0, py + 26.0, 1.0, ph - 66.0, 0.92, 0.93, 0.96, 0.85);

                                        // Right pane: advanced graphics (always shown side-by-side)
                                        let adv_x = px + DISPLAY_ADV_X;
                                        let adv_layout = self.adv_graphics_layout();
                                        let adv_title = self.sub_menu.localization.get_or("VCustom", b"Advanced");
                                        draw_bitmap_text_colored(font, adv_title, adv_x, py + 24.0, 1.0, 1.0, [0.16, 0.22, 0.32, 1.0]);

                                        let adv = &self.advanced_graphics;
                                        let left_vals: [bool; 9] = [
                                            adv.sky_texture,
                                            adv.coronas,
                                            adv.portals,
                                            adv.tex_procedures,
                                            adv.detail_textures,
                                            adv.model_lighting,
                                            adv.compressed_textures,
                                            adv.anisotropic_filtering,
                                            adv.trees,
                                        ];
                                        let right_vals: [bool; 9] = [
                                            adv.lens_flares,
                                            adv.bump_mapping,
                                            adv.light_styles,
                                            adv.show_fog,
                                            adv.dynamic_lights,
                                            adv.mip_mapping,
                                            adv.enhanced_shadows,
                                            adv.particles,
                                            adv.hw_lights,
                                        ];
                                        let yes_lbl = self.sub_menu.localization.get_or("Yes", b"Yes");
                                        let no_lbl = self.sub_menu.localization.get_or("No", b"No");
                                        for row in 0..9 {
                                            let y = py + 42.0 + row as f32 * 20.0;
                                            draw_bitmap_text_colored(font, ADV_LEFT_LABELS[row], adv_x, y + 1.0, 1.0, 1.0, black);
                                            choice(Control::GraphicsLeft(row), adv_x + adv_layout.left_yes_x, y, adv_layout.yes_hit_w, left_vals[row], true, yes_lbl);
                                            choice(Control::GraphicsLeft(row), adv_x + adv_layout.left_no_x, y, adv_layout.no_hit_w, !left_vals[row], true, no_lbl);

                                            draw_bitmap_text_colored(font, ADV_RIGHT_LABELS[row], adv_x + adv_layout.right_label_x, y + 1.0, 1.0, 1.0, black);
                                            choice(Control::GraphicsRight(row), adv_x + adv_layout.right_yes_x, y, adv_layout.yes_hit_w, right_vals[row], true, yes_lbl);
                                            choice(Control::GraphicsRight(row), adv_x + adv_layout.right_no_x, y, adv_layout.no_hit_w, !right_vals[row], true, no_lbl);
                                        }

                                        let hdiv_w = (pw - DISPLAY_ADV_X - 12.0).max(0.0);
                                        draw_solid_rect(adv_x, py + 222.0, hdiv_w, 1.0, 0.34, 0.36, 0.40, 0.70);
                                        draw_solid_rect(adv_x, py + 223.0, hdiv_w, 1.0, 0.92, 0.93, 0.96, 0.75);

                                        let low_lbl = self.sub_menu.localization.get_or("VSmall", b"Low");
                                        let med_lbl = self.sub_menu.localization.get_or("VMed", b"Medium");
                                        let high_lbl = self.sub_menu.localization.get_or("VHigh", b"High");
                                        let bottom_opts: [&[(&[u8], bool)]; 6] = [
                                            &[
                                                (high_lbl, adv.mipmap_quality_high),
                                                (low_lbl, !adv.mipmap_quality_high),
                                            ],
                                            &[
                                                (high_lbl, adv.texture_quality_high),
                                                (low_lbl, !adv.texture_quality_high),
                                            ],
                                            &[
                                                (b"Trilinear", adv.trilinear_filter),
                                                (b"Bilinear", !adv.trilinear_filter),
                                            ],
                                            &[
                                                (b"Ultra", adv.world_detail == 3),
                                                (high_lbl, adv.world_detail == 0),
                                                (med_lbl, adv.world_detail == 1),
                                                (low_lbl, adv.world_detail == 2),
                                            ],
                                            &[
                                                (high_lbl, adv.fog_quality_high),
                                                (low_lbl, !adv.fog_quality_high),
                                            ],
                                            &[
                                                (high_lbl, adv.sky_quality_high),
                                                (low_lbl, !adv.sky_quality_high),
                                            ],
                                        ];
                                        for (i, opts) in bottom_opts.iter().enumerate() {
                                            let y = py + 230.0 + i as f32 * 20.0;
                                            draw_bitmap_text_colored(font, ADV_BOTTOM_LABELS[i], adv_x, y + 1.0, 1.0, 1.0, black);
                                            for (j, (opt_label, selected)) in opts.iter().enumerate() {
                                                choice(
                                                    Control::Quality(i),
                                                    adv_x + adv_layout.quality_opt_x + j as f32 * adv_layout.quality_opt_step,
                                                    y,
                                                    (adv_layout.quality_opt_step - 4.).max(40.),
                                                    *selected,
                                                    true,
                                                    opt_label,
                                                );
                                            }
                                        }

                                        if self.resolution_dropdown_open {
                                            let total = self.available_resolutions.len();
                                            let (dx, dy, dw, dh, visible) = resolution_dropdown_rect(px, py, total);
                                            let max_scroll = total.saturating_sub(visible);
                                            let scroll = self.resolution_dropdown_scroll.min(max_scroll);
                                            draw_bevel_box(dx, dy, dw, dh, [0.88, 0.90, 0.93, 0.99], false);
                                            let hovered_idx = if !self.console_open {
                                                resolution_dropdown_hit(self.mouse_vx, self.mouse_vy, px, py, total, scroll)
                                            } else {
                                                None
                                            };
                                            let item_w = if total > visible {
                                                dw - RES_DROPDOWN_SCROLLBAR_W - 1.0
                                            } else {
                                                dw - 2.0
                                            };
                                            for row in 0..visible {
                                                let idx = scroll + row;
                                                let Some(&(rw, rh)) = self.available_resolutions.get(idx) else { break };
                                                let iy = dy + row as f32 * RES_DROPDOWN_ITEM_H;
                                                let selected = (rw, rh) == self.resolution_preference();
                                                let hovered = hovered_idx == Some(idx);
                                                if selected {
                                                    draw_solid_rect(dx + 1.0, iy + 1.0, item_w, RES_DROPDOWN_ITEM_H - 1.0, 0.32, 0.48, 0.72, 0.98);
                                                } else if hovered {
                                                    draw_solid_rect(dx + 1.0, iy + 1.0, item_w, RES_DROPDOWN_ITEM_H - 1.0, 0.74, 0.80, 0.90, 0.98);
                                                }
                                                let (label, ratio_label) = if (rw, rh) == (0, 0) {
                                                    ("Auto".to_string(), String::new())
                                                } else {
                                                    (format!("{rw}x{rh}"), format!("({})", format_aspect_ratio(rw, rh)))
                                                };
                                                let alpha = pulse(Control::ResolutionList, hovered && !selected).unwrap_or(1.);
                                                let tc = if selected { [0.97, 0.98, 1.0, 1.0] } else { [0.05, 0.05, 0.06, alpha] };
                                                let rc = if selected { [0.85, 0.90, 0.98, 1.0] } else { [0.34, 0.37, 0.42, alpha] };
                                                draw_bitmap_text_colored(font, label.as_bytes(), dx + 8.0, iy + 3.0, 1.0, 1.0, tc);
                                                let rw_px = measure_bitmap_text_width(font, ratio_label.as_bytes(), 1.0);
                                                draw_bitmap_text_colored(
                                                    font,
                                                    ratio_label.as_bytes(),
                                                    dx + item_w - 6.0 - rw_px,
                                                    iy + 3.0,
                                                    1.0,
                                                    1.0,
                                                    rc,
                                                );
                                            }
                                            if let Some((sb_x, sb_y, sb_w, sb_h, thumb_y, thumb_h)) =
                                                resolution_dropdown_scrollbar_rect(px, py, total, scroll)
                                            {
                                                draw_bevel_box(sb_x, sb_y, sb_w, sb_h, [0.70, 0.72, 0.76, 0.98], true);
                                                let thumb_hovered = self.res_scrollbar_drag.is_some()
                                                    || (self.mouse_vx >= sb_x && self.mouse_vx <= sb_x + sb_w
                                                        && self.mouse_vy >= thumb_y && self.mouse_vy <= thumb_y + thumb_h);
                                                let thumb_fill = if let Some(alpha) = pulse(Control::Scrollbar, thumb_hovered) {
                                                    [0.64, 0.68, 0.75, alpha]
                                                } else {
                                                    [0.52, 0.56, 0.62, 1.0]
                                                };
                                                draw_bevel_box(sb_x + 1.0, thumb_y, (sb_w - 2.0).max(2.0), thumb_h, thumb_fill, false);
                                            }
                                        }
                                    }
                                    3 => {
                                        let disabled_col = [0.45, 0.46, 0.48, 1.0];
                                        let go = &self.game_options;
                                        let rows: [(&[u8], bool, bool); 13] = [
                                            (b"Target ID", go.target_id, true),
                                            (b"Bullet Marks", go.bullet_marks, true),
                                            (b"Show FPS", go.show_fps, true),
                                            (b"Always Run", go.always_run, true),
                                            (b"Show Blood", go.show_blood, true),
                                            (b"Simple Items", go.simple_items, true),
                                            (b"Show Weapon", go.show_weapon, true),
                                            (b"Shell Ejection", go.shell_ejection, true),
                                            (b"Gibs", go.gibs, true),
                                            (b"Water Splashes", go.water_splashes, true),
                                            (b"Show Shadows", go.show_shadows, true),
                                            (b"Smoke Trails", go.smoke_trails, true),
                                            (b"Auto Switch Weapon", go.auto_switch_weapon, true),
                                        ];
                                        let yes_lbl = self.sub_menu.localization.get_or("Yes", b"Yes");
                                        let no_lbl = self.sub_menu.localization.get_or("No", b"No");
                                        for (row, (label, val, enabled)) in rows.iter().enumerate() {
                                            let y = py + 28.0 + row as f32 * 20.0;
                                            let lc = if *enabled { black } else { disabled_col };
                                            draw_bitmap_text_colored(font, label, px + 12.0, y + 1.0, 1.0, 1.0, lc);
                                            choice(Control::GameOption(row), px + 232.0, y, 52., *val, *enabled, yes_lbl);
                                            choice(Control::GameOption(row), px + 292.0, y, 52., !*val, *enabled, no_lbl);
                                        }
                                    }
                                    4 => {
                                        let in_rect = |r: (f32, f32, f32, f32)| -> bool {
                                            self.mouse_vx >= px + r.0 && self.mouse_vx <= px + r.0 + r.2
                                                && self.mouse_vy >= py + r.1 && self.mouse_vy <= py + r.1 + r.3
                                        };
                                        // Profile + Language
                                        let prof = format!("Profile: {}", self.sub_menu.active_profile);
                                        draw_bitmap_text_colored(font, prof.as_bytes(), px + PLAYER_LEFT_X, py + PLAYER_PROFILE_Y, 1.0, 1.0, black);
                                        let lang = format!("Language: {}", self.sub_menu.language);
                                        let lang_hov = !self.console_open && in_rect(PLAYER_LANG_RECT);
                                        draw_og_button(
                                            px + PLAYER_LANG_RECT.0,
                                            py + PLAYER_LANG_RECT.1,
                                            PLAYER_LANG_RECT.2,
                                            PLAYER_LANG_RECT.3,
                                            lang.as_bytes(),
                                            pulse(Control::Setting(cat, 0), lang_hov),
                                            Some(font),
                                        );

                                        // Player Name (sunken white editable box matching OG)
                                        let name_lbl = self.sub_menu.localization.get_or("PlName", b"Player Name");
                                        draw_bitmap_text_colored(font, name_lbl, px + PLAYER_LEFT_X, py + PLAYER_NAME_LABEL_Y, 1.0, 1.0, black);
                                        let name_bg = if self.player_name_editing {
                                            [1.0, 1.0, 0.96, 1.0]
                                        } else {
                                            [0.97, 0.97, 0.98, 1.0]
                                        };
                                        draw_bevel_box(
                                            px + PLAYER_NAME_RECT.0,
                                            py + PLAYER_NAME_RECT.1,
                                            PLAYER_NAME_RECT.2,
                                            PLAYER_NAME_RECT.3,
                                            name_bg,
                                            true,
                                        );
                                        let pname = if self.player_name_editing {
                                            format!("{}_", self.player_setup.name)
                                        } else {
                                            self.player_setup.name.clone()
                                        };
                                        draw_bitmap_text_colored(
                                            font,
                                            pname.as_bytes(),
                                            px + PLAYER_NAME_RECT.0 + 6.0,
                                            py + PLAYER_NAME_RECT.1 + 4.0,
                                            1.0,
                                            1.0,
                                            black,
                                        );

                                        // Model picker (< model >)
                                        let model_lbl = self.sub_menu.localization.get_or("PlModel", b"Player Model");
                                        draw_bitmap_text_colored(font, model_lbl, px + PLAYER_LEFT_X, py + PLAYER_MODEL_LABEL_Y, 1.0, 1.0, black);
                                        let model_label = format!("<  {}  >", String::from_utf8_lossy(&self.player_setup.model));
                                        let model_hov = !self.console_open && in_rect(PLAYER_MODEL_RECT);
                                        draw_og_button(
                                            px + PLAYER_MODEL_RECT.0,
                                            py + PLAYER_MODEL_RECT.1,
                                            PLAYER_MODEL_RECT.2,
                                            PLAYER_MODEL_RECT.3,
                                            model_label.as_bytes(),
                                            pulse(Control::Setting(cat, 1), model_hov),
                                            Some(font),
                                        );

                                        // Skin color selector buttons (all colors for the current model)
                                        let colors = skin_colors_for_model(&self.skins, &self.player_setup.model);
                                        draw_bitmap_text_colored(font, b"Skin Color", px + PLAYER_LEFT_X, py + PLAYER_COLOR_LABEL_Y, 1.0, 1.0, black);
                                        let color_count = colors.len().max(1);
                                        let gap = 4.0;
                                        let btn_w = ((PLAYER_COLOR_RECT.2 - gap * (color_count as f32 - 1.0)) / color_count as f32).max(16.0);
                                        for (ci, &col_val) in colors.iter().enumerate() {
                                            let bx = px + PLAYER_COLOR_RECT.0 + ci as f32 * (btn_w + gap);
                                            let by = py + PLAYER_COLOR_RECT.1;
                                            let selected = col_val == self.player_setup.color;
                                            let hovered = !self.console_open
                                                && self.mouse_vx >= bx && self.mouse_vx <= bx + btn_w
                                                && self.mouse_vy >= by && self.mouse_vy <= by + PLAYER_COLOR_RECT.3;
                                            let fill = if selected {
                                                [0.32, 0.48, 0.72, 0.96]
                                            } else if hovered {
                                                [0.88, 0.90, 0.94, 0.96]
                                            } else {
                                                [0.80, 0.82, 0.85, 0.92]
                                            };
                                            draw_bevel_box(bx, by, btn_w, PLAYER_COLOR_RECT.3, fill, selected);
                                            let lbl = format!("{}", col_val + 1);
                                            let tw = measure_bitmap_text_width(font, lbl.as_bytes(), 1.0);
                                            let alpha = pulse(Control::Skin, hovered && !selected).unwrap_or(1.);
                                            let tc = if selected { [0.97, 0.98, 1.0, 1.0] } else { [0.05, 0.05, 0.06, alpha] };
                                            draw_bitmap_text_colored(
                                                font,
                                                lbl.as_bytes(),
                                                bx + ((btn_w - tw) * 0.5).max(2.0),
                                                by + 5.0,
                                                1.0,
                                                1.0,
                                                tc,
                                            );
                                        }

                                        // Crosshair preview (strictly INSIDE the window!) + slider
                                        let ch_lbl = self.sub_menu.localization.get_or("Cross", b"Crosshair");
                                        draw_bitmap_text_colored(font, ch_lbl, px + PLAYER_LEFT_X, py + PLAYER_CROSSHAIR_LABEL_Y, 1.0, 1.0, black);
                                        let (cx_b, cy_b, cw_b, ch_b) = PLAYER_CROSSHAIR_PREVIEW_RECT;
                                        draw_bevel_box(px + cx_b, py + cy_b, cw_b, ch_b, [0.02, 0.02, 0.03, 0.98], true);
                                        let ch_type = self.player_setup.crosshair_type;
                                        if (1..=12).contains(&ch_type)
                                            && let Some(tex) = self.crosshair_tex
                                        {
                                            let tile_w = 32.0 / tex.width.max(1) as f32;
                                            let u0 = f32::from(ch_type - 1) * tile_w;
                                            let u1 = f32::from(ch_type) * tile_w;
                                            let icon_sz = 32.0;
                                            let ix = px + cx_b + (cw_b - icon_sz) * 0.5;
                                            let iy = py + cy_b + (ch_b - icon_sz) * 0.5;
                                            glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                                            draw_tinted_textured_rect(tex, ix, iy, icon_sz, icon_sz, u0, 0.0, u1, 1.0, [1.0, 1.0, 1.0, 1.0]);
                                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                                        }
                                        let ch_val = if ch_type == 0 {
                                            "Off".to_string()
                                        } else {
                                            format!("{ch_type}")
                                        };
                                        let ch_active = self.active_slider == Some(ActiveSlider::Crosshair)
                                            || (!self.console_open && self.active_slider.is_none() && in_rect(PLAYER_CROSSHAIR_SLIDER_RECT));
                                        draw_og_slider(
                                            px + PLAYER_CROSSHAIR_SLIDER_RECT.0,
                                            py + PLAYER_CROSSHAIR_SLIDER_RECT.1,
                                            PLAYER_CROSSHAIR_SLIDER_RECT.2,
                                            PLAYER_CROSSHAIR_SLIDER_RECT.3,
                                            b"",
                                            ch_val.as_bytes(),
                                            slider_fraction(i32::from(ch_type), 0, 12),
                                            PLAYER_CROSSHAIR_TRACK_OFFSET_X,
                                            PLAYER_CROSSHAIR_TRACK_W,
                                            pulse(Control::Setting(cat, 2), ch_active),
                                            Some(font),
                                        );

                                        // 3D Player Model Preview box (black bevel frame matching OG)
                                        let (mx_b, my_b, mw_b, mh_b) = PLAYER_PREVIEW_RECT;
                                        draw_bevel_box(px + mx_b, py + my_b, mw_b, mh_b, [0.02, 0.02, 0.03, 0.99], true);
                                        if let Some(preview) = &self.player_preview_3d {
                                            let (_, _, fb_w, fb_h) = self.game_viewport_pixels();
                                            let game_w = self.width.max(1) as f32;
                                            let game_h = self.height.max(1) as f32;
                                            let sx = fb_w as f32 / game_w;
                                            let sy = fb_h as f32 / game_h;
                                            let inner_x = px + mx_b + 2.0;
                                            let inner_y = py + my_b + 2.0;
                                            let inner_w = (mw_b - 4.0).max(1.0);
                                            let inner_h = (mh_b - 4.0).max(1.0);
                                            let vp_x = (inner_x * sx).round() as i32;
                                            let vp_w = (inner_w * sx).round().max(1.0) as i32;
                                            let vp_h = (inner_h * sy).round().max(1.0) as i32;
                                            let vp_y = fb_h - ((inner_y + inner_h) * sy).round() as i32;
                                            let t = self.start_time.elapsed().as_secs_f32();
                                            draw_player_preview_3d(preview, (vp_x, vp_y, vp_w, vp_h), t);
                                            // Restore full viewport & 2D ortho projection
                                            self.set_game_viewport();
                                            glMatrixMode(GL_PROJECTION);
                                            glLoadIdentity();
                                            glOrtho(0.0, f64::from(game_w), f64::from(game_h), 0.0, -1.0, 1.0);
                                            glMatrixMode(GL_MODELVIEW);
                                            glLoadIdentity();
                                            glEnable(GL_BLEND);
                                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                                        }
                                        let color_idx = colors.iter().position(|&c| c == self.player_setup.color).map_or(1, |i| i + 1);
                                        let caption = format!(
                                            "{} ({}/{})",
                                            String::from_utf8_lossy(&self.player_setup.model),
                                            color_idx,
                                            colors.len().max(1)
                                        );
                                        let cap_w = measure_bitmap_text_width(font, caption.as_bytes(), 1.0);
                                        draw_bitmap_text_colored(
                                            font,
                                            caption.as_bytes(),
                                            px + mx_b + ((mw_b - cap_w) * 0.5).max(4.0),
                                            py + PLAYER_PREVIEW_CAPTION_Y,
                                            1.0,
                                            1.0,
                                            black,
                                        );

                                        // OK button
                                        let ok_hov = !self.console_open && in_rect(PLAYER_OK_BTN_RECT);
                                        draw_og_button(
                                            px + PLAYER_OK_BTN_RECT.0,
                                            py + PLAYER_OK_BTN_RECT.1,
                                            PLAYER_OK_BTN_RECT.2,
                                            PLAYER_OK_BTN_RECT.3,
                                            self.sub_menu.localization.get_or("OK", b"OK"),
                                            pulse(Control::Setting(cat, 3), ok_hov),
                                            Some(font),
                                        );
                                    }
                                    _ => {
                                        draw_bitmap_text_colored(font, b"Not implemented yet", px + 14.0, py + 60.0, 1.0, 1.0, black);
                                    }
                                }
                                let back = pulse(Control::Back, over(px + 12., py + ph - 32., 100., 22.));
                                draw_og_button(px + 12.0, py + ph - 32.0, 100.0, 22.0, self.sub_menu.localization.get_or("Cancel", b"Back"), back, Some(font));
                            } else {
                                for (i, btn) in self.layout.settings_buttons.iter().enumerate() {
                                    let hovered = !self.console_open
                                        && self.mouse_vx >= btn.x
                                        && self.mouse_vx <= btn.x + btn.w
                                        && self.mouse_vy >= btn.y
                                        && self.mouse_vy <= btn.y + btn.h;
                                    draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, pulse(Control::Category(i), hovered), Some(font));
                                }
                            }
                        }
                        3 => {
                            // Demos ([DMWnd]: UIBuildDemoWindow 0x10030cb0)
                            if self.sub_menu.demos.is_empty() {
                                draw_bitmap_text_colored(font, b"No .sdm files in Data/Demos", px + 14.0, py + 38.0, 1.0, 1.0, black);
                            } else {
                                let visible = 9usize;
                                let has_scroll = self.sub_menu.demos.len() > visible;
                                let max_scroll = self.sub_menu.demos.len().saturating_sub(visible);
                                let scroll = self.sub_menu.demo_scroll.min(max_scroll);
                                let row_w = if has_scroll { pw - 48.0 } else { pw - 24.0 };
                                for row in 0..visible {
                                    let i = scroll + row;
                                    let Some(d) = self.sub_menu.demos.get(i) else { break };
                                    let ry = py + 32.0 + row as f32 * 22.0;
                                    let selected = i == self.sub_menu.selected_demo;
                                    let hovered = !self.console_open
                                        && self.mouse_vx >= px + 12.0 && self.mouse_vx <= px + 12.0 + row_w
                                        && self.mouse_vy >= ry && self.mouse_vy <= ry + 20.0;
                                    let fill = if selected {
                                        [0.24, 0.42, 0.70, 0.95]
                                    } else if hovered {
                                        [0.38, 0.54, 0.76, 0.95]
                                    } else {
                                        [0.82, 0.84, 0.87, 0.90]
                                    };
                                    draw_bevel_box(px + 12.0, ry, row_w, 20.0, fill, selected || hovered);
                                    let alpha = pulse(Control::DemoList, hovered && !selected).unwrap_or(1.);
                                    let tc = if selected || hovered { [0.96, 0.98, 1.0, alpha] } else { black };
                                    draw_bitmap_text_colored(font, d.as_bytes(), px + 18.0, ry + 3.0, 1.0, 1.0, tc);
                                }
                                if has_scroll {
                                    let sb_x = px + pw - 32.0;
                                    let up_y = py + 32.0;
                                    let dn_y = py + 32.0 + (visible as f32 - 1.0) * 22.0;
                                    draw_bevel_box(sb_x, up_y, 20.0, 20.0, [0.76, 0.78, 0.82, 0.95], scroll > 0);
                                    draw_bitmap_text_colored(font, b"^", sb_x + 6.0, up_y + 3.0, 1.0, 1.0, black);
                                    draw_bevel_box(sb_x, dn_y, 20.0, 20.0, [0.76, 0.78, 0.82, 0.95], scroll < max_scroll);
                                    draw_bitmap_text_colored(font, b"v", sb_x + 6.0, dn_y + 3.0, 1.0, 1.0, black);
                                }
                            }
                            draw_og_checkbox(px + 14.0, py + ph - 52.0, self.sub_menu.demo_timedemo, b"Timedemo", Some(font));
                            let play_lbl = self.sub_menu.localization.get_or("Ok", b"Play");
                            let del_lbl = self.sub_menu.localization.get_or("DelP", b"Delete");
                            let btn_y = py + ph - 28.0;
                            for (bx, label) in [(px + 14.0, play_lbl), (px + 114.0, del_lbl)] {
                                let hov = !self.console_open
                                    && self.mouse_vx >= bx && self.mouse_vx <= bx + 90.0
                                    && self.mouse_vy >= btn_y && self.mouse_vy <= btn_y + 22.0;
                                let fill = if hov { [0.32, 0.48, 0.72, 0.95] } else { [0.82, 0.84, 0.87, 0.95] };
                                draw_bevel_box(bx, btn_y, 90.0, 22.0, fill, hov);
                                let tc = if hov { [0.96, 0.98, 1.0, 1.0] } else { black };
                                draw_bitmap_text_colored(font, label, bx + 20.0, btn_y + 4.0, 1.0, 1.0, tc);
                            }
                        }
                        4 => {
                            // Profiles / About ([AboutWnd], UIBuildCreditsWindow 0x10037390)
                            for (i, prof) in self.sub_menu.profiles.iter().enumerate().take(2) {
                                let ry = py + 30.0 + i as f32 * 20.0;
                                let is_act = *prof == self.sub_menu.active_profile;
                                let fill = if is_act {
                                    [0.32, 0.48, 0.72, 0.95]
                                } else {
                                    [0.82, 0.84, 0.87, 0.90]
                                };
                                draw_bevel_box(px + 12.0, ry, pw - 24.0, 18.0, fill, is_act);
                                let tc = if is_act { [0.96, 0.98, 1.0, 1.0] } else { black };
                                draw_bitmap_text_colored(font, prof.as_bytes(), px + 18.0, ry + 2.0, 1.0, 1.0, tc);
                            }
                            if !self.sub_menu.credits.is_empty() {
                                let t = self.start_time.elapsed().as_secs_f32();
                                let idx = (t / 3.5) as usize % self.sub_menu.credits.len();
                                let entry = &self.sub_menu.credits[idx];
                                let cy = py + 76.0;
                                for (row, line) in [&entry.name, &entry.j1, &entry.j2].iter().enumerate() {
                                    if !line.is_empty() {
                                        let lw = measure_bitmap_text_width(font, line, 1.0);
                                        draw_bitmap_text_colored(
                                            font,
                                            line,
                                            px + ((pw - lw) * 0.5).max(12.0),
                                            cy + row as f32 * 16.0,
                                            1.0,
                                            1.0,
                                            black,
                                        );
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    if !self.sub_menu.status_line.is_empty() {
                        let (sx, sy) = if idx == 2 && self.settings_sub == Some(2) {
                            (px + 126.0, py + ph - 28.0)
                        } else if idx == 2 && self.settings_sub == Some(4) {
                            (px + PLAYER_STATUS_POS.0, py + PLAYER_STATUS_POS.1)
                        } else if idx == 2 && self.bindings_open {
                            (px + 14.0, py + ph - 50.0)
                        } else if idx == 2 && matches!(self.settings_sub, Some(0 | 1)) {
                            (px + 14.0, py + ph - SOUND_STATUS_OFFSET_FROM_BOTTOM)
                        } else {
                            (px + 14.0, py + ph - 18.0)
                        };
                        draw_bitmap_text_colored(
                            font,
                            self.sub_menu.status_line.as_bytes(),
                            sx,
                            sy,
                            1.0,
                            1.0,
                            black,
                        );
                    }
                }
            }}

    /// Modal quit confirmation matching `UIShowQuitConfirmation` (`0x10028af0`, 440x90).
    unsafe fn draw_quit_confirm_dialog(&self, w: f32, h: f32, now: f64) { unsafe {
        let (qx, qy, _, _) = self.quit_confirm_rect(w, h);
        let loc = &self.sub_menu.localization;
        let title = loc.get_or("QuitC", b"Quit");
        let msg = loc.get_or("QuitMes", b"Are you sure you want to quit?");
        let yes_lbl = loc.get_or("Yes", b"Yes");
        let no_lbl = loc.get_or("No", b"No");
        let font = self.font.as_ref();
        draw_og_window(qx, qy, 440.0, 90.0, title, font, self.window_background.as_ref());
        if let Some(f) = font {
            let mw = measure_bitmap_text_width(f, msg, 1.0);
            draw_bitmap_text_colored(
                f,
                msg,
                qx + ((440.0 - mw) * 0.5).max(12.0),
                qy + 30.0,
                1.0,
                1.0,
                [0.05, 0.05, 0.05, 1.0],
            );
        }
        let yes_hov = self.mouse_vx >= qx + 96.0 && self.mouse_vx <= qx + 196.0
            && self.mouse_vy >= qy + 58.0 && self.mouse_vy <= qy + 80.0;
        let no_hov = self.mouse_vx >= qx + 244.0 && self.mouse_vx <= qx + 344.0
            && self.mouse_vy >= qy + 58.0 && self.mouse_vy <= qy + 80.0;
        let yes = self.menu_pulses.sample(Control::Quit(true), yes_hov && !self.console_open, now);
        let no = self.menu_pulses.sample(Control::Quit(false), no_hov && !self.console_open, now);
        draw_og_button(qx + 96.0, qy + 58.0, 100.0, 22.0, yes_lbl, yes, font);
        draw_og_button(qx + 244.0, qy + 58.0, 100.0, 22.0, no_lbl, no, font);
    }}
}
