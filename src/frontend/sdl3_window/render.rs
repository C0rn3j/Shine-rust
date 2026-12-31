mod pulses;
mod sub_windows;

use std::time::Instant;

pub(super) use pulses::world_viewport;
use pulses::Control;
pub(super) use pulses::MenuPulses;
use super::ffi::*;
use super::gl_textures::*;
use super::session::*;
use super::settings::*;
use super::*;

const HUD_AMBER: [f32; 4] = [205.0 / 255.0, 50.0 / 255.0, 0.0, 0.85];
const HUD_OVER_MAX: [f32; 4] = [1.0, 82.0 / 255.0, 27.0 / 255.0, 0.85];
const HUD_LOW: [f32; 4] = [1.0, 12.0 / 255.0, 0.0, 1.0];
const HUD_LOW_AMMO_ARMOR: [f32; 4] = [1.0, 12.0 / 255.0, 0.0, 0.85];
const HUD_UNOWNED_WEAPON: [f32; 4] = [50.0 / 255.0, 13.0 / 255.0, 0.0, 0.2];
const HUD_BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const HUD_RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const HUD_GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StatusHudScores {
    game_type: u8,
    team: u16,
    frags: i32,
    leader_frags: i32,
    blue: i32,
    red: i32,
    limit: i32,
}

#[derive(Clone, Copy, Debug)]
struct StatusHudInput {
    health: i32,
    armor: i32,
    active_weapon: i32,
    ammo: i32,
    owned_weapons_mask: u16,
    blink_on: bool,
    scores: Option<StatusHudScores>,
    fps: Option<f32>,
    organ_state: Option<(u32, bool)>,
}

fn step_hud_fps(hud_fps: &mut f32, fps_frames: &mut i32, fps_last_time: &mut Option<f64>, tick: f64) {
    if *fps_frames <= 0 {
        if let Some(last) = *fps_last_time && tick != last {
            let avg_dt = (tick - last) * 0.1;
            if avg_dt > 0.0 {
                *hud_fps = (1.0 / avg_dt) as f32;
            }
        }
        *fps_last_time = Some(tick);
        *fps_frames = 10;
    }
    *fps_frames -= 1;
}

fn format_hud_fps(fps: f32) -> Option<String> {
    if (fps as i32) == 0 {
        return None;
    }
    Some(if fps > 100.0 {
        format!("{fps:3.0}")
    } else {
        format!("{fps:2.0}")
    })
}

fn hud_top_center_timer_text(time_limit_secs: Option<f32>, match_elapsed: f32, legacy: bool) -> Option<String> {
    if let Some(limit_secs) = time_limit_secs.filter(|&t| t > 0.0) {
        let left = (limit_secs as i32) - (match_elapsed as i32);
        if left > 0 {
            return Some(format!("{}:{:02}", left / 60, left % 60));
        }
        return (!legacy).then(|| "0:00".to_string());
    }
    if legacy {
        None
    } else {
        let elapsed = match_elapsed.max(0.0) as u32;
        Some(format!("{}:{:02}", elapsed / 60, elapsed % 60))
    }
}

fn status_hud_score_slots(sc: &StatusHudScores) -> Vec<(i32, [f32; 4])> {
    let mut slots = Vec::with_capacity(4);
    let push_team_totals = |out: &mut Vec<(i32, [f32; 4])>| {
        if sc.team == 1 {
            out.push((sc.blue, HUD_BLUE));
            out.push((sc.red, HUD_RED));
        } else if sc.team == 2 {
            out.push((sc.red, HUD_RED));
            out.push((sc.blue, HUD_BLUE));
        }
    };
    match sc.game_type {
        // Deathmatch reuses sv_DomPoints for the leading frag count.
        2 => {
            slots.push((sc.frags, HUD_AMBER));
            slots.push((sc.leader_frags, HUD_AMBER));
            if sc.limit != 0 {
                slots.push((sc.limit, HUD_GREEN));
            }
        }
        // Team deathmatch
        4 => {
            if sc.team == 1 {
                slots.push((sc.frags, HUD_BLUE));
            } else if sc.team == 2 {
                slots.push((sc.frags, HUD_RED));
            }
            push_team_totals(&mut slots);
            if sc.limit != 0 {
                slots.push((sc.limit, HUD_GREEN));
            }
        }
        // Capture the flag, Domination, Assault
        3 | 5 | 6 => {
            push_team_totals(&mut slots);
            if sc.limit != 0 {
                slots.push((sc.limit, HUD_GREEN));
            }
        }
        _ => {}
    }
    slots
}

impl Sdl3Window {
    unsafe fn draw_status_hud(&self, w: f32, h: f32, input: &StatusHudInput) { unsafe {
        if let Some(iface) = self.iface_tex {
            // `ClientDrawStatusHud` (`0x10022430`) draws the entire atlas status HUD,
            // scores, FPS readout, and body diagram with packed state `0x10022` (GL_ONE, GL_ONE).
            glBlendFunc(GL_ONE, GL_ONE);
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
            if input.active_weapon >= 0 {
                for idx in 0..9usize {
                    let col = if (input.owned_weapons_mask & (1 << idx)) != 0 {
                        HUD_AMBER
                    } else {
                        HUD_UNOWNED_WEAPON
                    };
                    draw_iface_hud_number(iface, 10.0 + idx as f32 * 16.0, h - 22.0, &format!("{}", idx + 1), false, false, col);
                }
            }
            if input.health > 100 {
                draw_iface_hud_number(iface, 7.0, h - 95.0, &format!("{:3}", input.health), true, false, HUD_OVER_MAX);
            } else if input.health < 25 {
                if input.blink_on {
                    draw_iface_hud_number(iface, 7.0, h - 95.0, &format!("{:3}", input.health), true, false, HUD_LOW);
                }
            } else {
                draw_iface_hud_number(iface, 7.0, h - 95.0, &format!("{:3}", input.health), true, false, HUD_AMBER);
            }
            if input.active_weapon >= 0 {
                if input.ammo < 10 {
                    if input.blink_on {
                        draw_iface_hud_number(iface, 20.0, h - 57.0, &format!("{:3}", input.ammo), false, false, HUD_LOW_AMMO_ARMOR);
                    }
                } else {
                    draw_iface_hud_number(iface, 20.0, h - 57.0, &format!("{:3}", input.ammo), false, false, HUD_AMBER);
                }
            }
            if input.armor > 100 {
                draw_iface_hud_number(iface, 83.0, h - 60.0, &format!("{:3}", input.armor), true, false, HUD_OVER_MAX);
            } else if input.armor < 25 {
                if input.blink_on && input.armor > 0 {
                    draw_iface_hud_number(iface, 83.0, h - 60.0, &format!("{:3}", input.armor), true, false, HUD_LOW_AMMO_ARMOR);
                }
            } else {
                draw_iface_hud_number(iface, 83.0, h - 60.0, &format!("{:3}", input.armor), true, false, HUD_AMBER);
            }
            if let Some(sc) = &input.scores {
                let mut x = w - 12.0;
                for (value, color) in status_hud_score_slots(sc) {
                    draw_iface_hud_number(iface, x, 7.0, &value.to_string(), true, true, color);
                    x -= 88.0;
                }
            }
            if let Some(fps_txt) = input.fps.and_then(format_hud_fps) {
                draw_iface_hud_number(iface, 2.0, 2.0, &fps_txt, false, false, HUD_AMBER);
            }
            if let Some((organ_bits, tactical_mode)) = input.organ_state {
                draw_tactical_body_diagram_hud(iface, w, h, organ_bits, tactical_mode, input.blink_on);
            }
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        } else if let Some(font) = &self.font {
            let status_col = |value: i32| {
                if value < 25 {
                    [1.0, 12.0 / 255.0, 0.0, if input.blink_on { 1.0 } else { 0.0 }]
                } else if value <= 100 {
                    HUD_AMBER
                } else {
                    HUD_OVER_MAX
                }
            };
            draw_solid_rect(12.0, h - 54.0, 220.0, 42.0, 0.03, 0.05, 0.09, 0.72);
            let hp_str = format!("HP: {:3}", input.health);
            let ar_str = format!("ARMOR: {:3}", input.armor);
            draw_bitmap_text_colored(font, hp_str.as_bytes(), 22.0, h - 40.0, 1.0, 1.0, status_col(input.health));
            draw_bitmap_text_colored(font, ar_str.as_bytes(), 106.0, h - 40.0, 1.0, 1.0, status_col(input.armor));
            if let Some(fps_txt) = input.fps.and_then(format_hud_fps) {
                let line = format!("FPS: {fps_txt}");
                draw_bitmap_text_colored(font, line.as_bytes(), 2.0, 2.0, 1.0, 1.0, [0.95, 0.95, 0.35, 1.0]);
            }
        }
    }}

    pub fn clear_and_swap(&mut self) {
        unsafe { self.set_game_viewport(); }
        let raw_dt = self.last_frame_time.elapsed().as_secs_f32().min(0.1);
        let dt = if self.filter_time {
            (raw_dt + self.prev_frame_dt) * 0.5
        } else {
            raw_dt
        };
        self.prev_frame_dt = raw_dt;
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
        if self.game_options.show_fps {
            let tick = self.start_time.elapsed().as_secs_f64();
            step_hud_fps(&mut self.hud_fps, &mut self.fps_frames, &mut self.fps_last_time, tick);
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
        if let Some(sess) = &mut self.game_session {
            sess.match_state.offline_paused = self.pause_menu_open;
        }
        if let Some(map) = self.active_map.as_mut()
            && (self.game_session.is_none() || demo_time.is_some())
        {
            map.set_rotator_time(demo_time.unwrap_or_else(|| self.start_time.elapsed().as_secs_f32()));
        }
        let was_finished = self.game_session.as_ref().is_some_and(|s| s.match_state.match_outcome.is_some());
        if demo_time.is_none() && !self.pause_menu_open && !was_finished {
            self.update_player_movement(dt);
        }
        // Effects spawned during update_player_movement() timestamp with a newer elapsed clock.
        let time_sec = self.start_time.elapsed().as_secs_f32();
        #[cfg(test)]
        let time_sec = demo_capture::HUD_TIME.get().unwrap_or(time_sec);
        let finished = if !was_finished
            && let (Some(sess), Some(map)) = (&mut self.game_session, &self.active_map)
        {
            if sess.match_state.match_outcome.is_none() {
                let _ = sess.match_state.evaluate_match_result(map);
            }
            sess.match_result()
                .map(|result| (result, sess.match_state.mission_index))
        } else {
            None
        };
        if let Some((result, mission)) = finished {
            let sess = self.game_session.as_mut().unwrap();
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
            let (widx, recoil, dmg_pitch, dmg_roll, origin_spring, eye_height_offset, bob_pru, run_pr, tp_player, projs, imps) = if let Some(sess) = &self.game_session {
                let p = sess.local_player();
                let pres = &sess.presentation;
                let factor = kick_factor(0.5 - pres.damage_view_kick.2);
                let dp = pres.damage_view_kick.0 * factor;
                let dr = pres.damage_view_kick.1 * factor;
                let (bob_pru, rpr) = pres.previous_view.motion_with_cvars(
                    p.velocity,
                    pres.bob_xy_speed,
                    stride_wave(p.bob_phase_byte()),
                    p.crouching,
                    self.cvar_f32("v_runpitch", 0.002_f32),
                    self.cvar_f32("v_runroll", 0.0050000004_f32),
                    self.cvar_f32("v_bobpitch", 0.002_f32),
                    self.cvar_f32("v_bobroll", 0.002_f32),
                    self.cvar_f32("v_bobup", 0.0050000004_f32),
                );
                let tp = if let Some(cam) = p.death_cam {
                    Some((p.feet_pos, cam.yaw, [0.0; 3], p.active_weapon))
                } else if pres.third_person {
                    Some((p.feet_pos, self.cam_yaw, p.velocity, p.active_weapon))
                } else {
                    None
                };
                (p.active_weapon, pres.recoil_kick, dp, dr, pres.view_origin_spring_offset, pres.eye_height_offset, bob_pru, rpr, tp, sess.match_state.projectiles.as_slice(), pres.impacts.as_slice())
            } else if let Some(snap) = &self.demo_last_snapshot {
                let demo_widx = (snap.player.active_weapon().max(0) as usize).min(HUD_WEAPONS.len() - 1);
                (demo_widx, 0.0, 0.0, self.demo_view.roll, [0.0; 3], 0.0, [0.0; 3], [0.0, 0.0], None, &[][..], self.demo_impacts.as_slice())
            } else {
                (0, 0.0, 0.0, 0.0, [0.0; 3], 0.0, [0.0; 3], [0.0, 0.0], None, &[][..], &[][..])
            };
            let base_pitch = (self.cam_pitch - recoil * 0.4 + dmg_pitch).clamp(-89.0, 89.0);
            let base_eye = [
                self.cam_pos[0] + origin_spring[0],
                self.cam_pos[1] + origin_spring[1],
                self.cam_pos[2] + origin_spring[2] + eye_height_offset,
            ];
            let (render_cam_pos, render_cam_yaw, render_cam_pitch) = if let Some((_, tp_yaw, _, _)) = tp_player {
                let is_death_cam = self.game_session.as_ref().is_some_and(|s| s.local_player().death_cam.is_some());
                let tp_pitch = if is_death_cam { 20.0 } else { base_pitch };
                let (tp_range, tp_angle) = if is_death_cam {
                    (50.0, 0.0)
                } else {
                    let range = self
                        .cvar_store
                        .get("v_thirdpersonrange")
                        .and_then(|s| s.parse::<f32>().ok())
                        .filter(|v| v.is_finite())
                        .map_or(50.0, |v| v.clamp(10.0, 500.0));
                    let angle = self
                        .cvar_store
                        .get("v_thirdpersonangle")
                        .and_then(|s| s.parse::<f32>().ok())
                        .filter(|v| v.is_finite())
                        .unwrap_or(0.0);
                    (range, angle)
                };
                map.calculate_third_person_camera(base_eye, tp_yaw, tp_pitch, tp_range, tp_angle)
            } else {
                (base_eye, self.cam_yaw, base_pitch)
            };
            let gamma = if (self.r_intensity - 1.0).abs() > 1e-6 {
                (brightness_to_gamma(self.display_settings.brightness) * self.r_intensity).clamp(0.5, 4.0)
            } else {
                brightness_to_gamma(self.display_settings.brightness)
            };
            let vp = unsafe { self.game_viewport_pixels() };
            let intermission = self.game_session.as_ref().is_some_and(|s| s.match_result().is_some())
                || self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.is_intermission());
            let reduced = self.view_size < 100 && !intermission;
            let (world_x, world_y, view_w, view_h) = if reduced { world_viewport(vp, self.view_size) } else { vp };
            let eff_eye = [
                render_cam_pos[0],
                render_cam_pos[1],
                render_cam_pos[2] + if tp_player.is_none() { bob_pru[2] } else { 0.0 },
            ];
            let submerged = map.point_in_liquid(eff_eye);
            let fov_time = self.demo_player.as_ref().zip(self.demo_last_snapshot.as_ref())
                .map_or_else(|| f64::from(demo_time.unwrap_or(time_sec)), |(player, snap)| player.presentation_time(snap));
            let zoom_fraction = self.game_session.as_ref().map_or(0.0, |s| s.presentation.zoom.fraction);
            let render_fov = crate::renderer::projection::calculate_view_fov(
                self.display_settings.fov as f32,
                self.zoom_fov,
                zoom_fraction,
                view_w,
                view_h,
                submerged,
                intermission,
                fov_time,
            );
            #[cfg(test)]
            let (render_fov, dmg_roll) = demo_capture::projection(render_fov, dmg_roll);
            let gamma_fbo_active = (gamma - 1.0).abs() > 1e-3 && unsafe { self.gamma_post.begin_scene(vp) };
            if reduced {
                unsafe { glViewport(world_x, world_y, view_w, view_h); }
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
                    width: view_w,
                    height: view_h,
                    fov: render_fov,
                },
                demo_time.unwrap_or(time_sec),
                crate::frontend::map_view::ViewWeaponFrame {
                    demo_time: self.demo_player.as_ref().zip(self.demo_last_snapshot.as_ref())
                        .map(|(player, snap)| player.presentation_time(snap) as f32),
                    active_weapon: widx,
                    view_axes: None,
                    base_fov_x: Some(self.display_settings.fov as f32),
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
                    gun_offset: self.game_session.as_ref().map_or_else(
                        || self.demo_view.weapon_offset(render_cam_pitch),
                        |s| {
                            let spring = s.presentation.view_weapon_spring.local_offset(
                                render_cam_pitch + bob_pru[0] + run_pr[0],
                                dmg_roll + bob_pru[1] + run_pr[1],
                            );
                            [
                                s.presentation.v_gun_offset[0] + spring[0],
                                s.presentation.v_gun_offset[1] + spring[1],
                                s.presentation.v_gun_offset[2] + spring[2],
                            ]
                        },
                    ),
                    shotgun_reload: self.game_session.as_ref().is_some_and(|s| s.local_player().ammo[2] > 0)
                        || self.demo_last_snapshot.as_ref().is_some_and(|s| s.player.weapon_ammo(2) > 0),
                    horizontal_speed: self.game_session.as_ref().map_or(self.demo_view.speed, |s| s.presentation.bob_xy_speed),
                    signed_stride: self.game_session.as_ref().map_or(self.demo_view.stride, |s| {
                        let p = s.local_player();
                        if !p.noclip { stride_wave(p.bob_phase_byte()) } else { 0. }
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
                    sky_cull: self.sky_cull,
                    vertex_light: self.vertex_light,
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
                    normals_length: self.normals_length,
                    no_vis: self.no_vis,
                    lock_pvs: self.lock_pvs,
                    mesh_model_lod_bias: self.mesh_model_lod_bias,
                    mot_model_lod_bias: self.mot_model_lod_bias,
                    mot_model_no_deform: self.mot_model_no_deform,
                    shininess: self.r_shininess,
                    custom_offs_viewmodel: self.custom_offs_viewmodel,
                    terrains: self.r_terrains,
                    bump_mode: self.gl_bump_mode,
                    bump_shadowing: self.gl_bump_shadowing,
                    no_mesh_model: self.no_mesh_model,
                    no_mot_model: self.no_mot_model,
                    no_cull: self.no_cull,
                    face_plane_cull: self.face_plane_cull,
                    draw_world: self.draw_world,
                    draw_objects: self.draw_objects,
                    draw_curves: self.draw_curves,
                    curve_lod_bias_override: self.curve_lod_bias_override,
                    no_draw: self.no_draw,
                    lightmap_only: self.lightmap_only,
                    gl_clear: self.gl_clear,
                    polygon_offset_factor: self.polygon_offset_factor,
                    polygon_offset_units: self.polygon_offset_units,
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
                    show_fog: self.advanced_graphics.show_fog && !self.gl_no_hw_fog,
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
                    local_player_crouching: self.game_session.as_ref().is_some_and(|s| s.local_player().crouching),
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

                let draw_interface = self.cvar_bool("scr_drawinterface", true);
                let briefing_active = self.game_session.as_ref().is_some_and(|s| s.match_state.briefing_text.is_some());
                let cx = w * 0.5;
                let cy = h * 0.5;
                let target_bot = if !briefing_active && draw_interface && self.game_options.target_id
                    && self.game_session.as_ref().is_some_and(|s| s.local_player().health > 0)
                {
                    let (fwd, _, _) = crate::frontend::map_view::camera_axes(self.cam_yaw, self.cam_pitch);
                    map.target_bot_under_crosshair(self.cam_pos, fwd, 2048.0)
                } else { None };
                // Crosshair (`ClientDrawCrosshair` 0x10021da0, `crosshairs.ses` Blend ONE ONE)
                // Suppressed during task briefing (`CMF_HIDE_HUD` 0x4 in `ClientDrawHudAndHandleMenus`).
                if !briefing_active && draw_interface {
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
                        let ch_override = self.cvar_f32("cl_crosshairesize", 0.0);
                        let size = if ch_override > 0.0 {
                            ch_override.clamp(4.0, 128.0)
                        } else {
                            (32.0 * self.crosshair_scale).trunc()
                        };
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
                if !briefing_active && draw_interface && let Some(font) = &self.font {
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
                            "{title} [{mode}]  |  Skill {skill}  Bots {bots_n}  |  {}  |  {}x{}  FOV {:.1}x{:.2}",
                            if noclip { "NOCLIP" } else { "WALK" },
                            view_w, view_h, render_fov.x, render_fov.y,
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

                    if let Some(sess) = &self.game_session {
                        let ms = &sess.match_state;
                        let dom = domination;
                        let assault = ms.task_type.eq_ignore_ascii_case("Assault");
                        let ctf = ms.task_type.eq_ignore_ascii_case("CTF");
                        let tdm = is_tdm_task_type(&ms.task_type);
                        let team_game = tdm || ctf || assault || dom;
                        if dom && let Some(iface) = self.iface_tex {
                            glBlendFunc(GL_ONE, GL_ONE);
                            for (idx, pt) in map.dom_points.iter().rev().enumerate() {
                                let col = match pt.owner_team {
                                    1 => HUD_BLUE,
                                    2 => HUD_RED,
                                    _ => [0.988_235, 0.988_235, 0.988_235, 1.0],
                                };
                                draw_domination_hud_point_icon(iface, (w - 40.0 - idx as f32 * 30.0).max(0.0), 48.0, col);
                            }
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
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
                        // Top-center match timer: always shown (counting up when no `TimeLimit`)
                        // by default; restricted to OG `TimeLimit > 0 && left > 0` under `--legacy`.
                        if let Some(timer_str) = hud_top_center_timer_text(
                            ms.time_limit_secs,
                            ms.match_elapsed,
                            crate::legacy_mode_enabled(),
                        ) {
                            let timer_font = self.fonts[1].as_ref().unwrap_or(font);
                            let tw = measure_bitmap_text_width(timer_font, timer_str.as_bytes(), 1.0);
                            draw_bitmap_text_colored(timer_font, timer_str.as_bytes(), ((w - tw) * 0.5).floor(), 23.0, 1.0, 1.0, HUD_GREEN);
                        }
                        if let Some(game) = ms.ctf.as_ref() {
                            if let Some(iface) = self.iface_tex {
                                let blink_on = time_sec.fract() < 0.5;
                                glBlendFunc(GL_ONE, GL_ONE);
                                if let crate::engine::ctf::FlagState::Carried { actor, .. } = game.flags[1] {
                                    if actor == 0 || blink_on {
                                        draw_ctf_hud_flag_icon(iface, (w - 128.0).max(0.0), 48.0, 1.0, HUD_RED);
                                    }
                                }
                                if let crate::engine::ctf::FlagState::Carried { actor, .. } = game.flags[0] {
                                    if actor == 0 || blink_on {
                                        draw_ctf_hud_flag_icon(iface, (w - 40.0).max(0.0), 48.0, 1.0, HUD_BLUE);
                                    }
                                }
                                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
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

                    let stat_font = self.fonts[self.con_screen_stat_font.min(3)].as_ref().unwrap_or(font);
                    if self.scr_printspeed {
                        let spd_line = format!("SPEED: {:.0} ups", speed_ups);
                        draw_bitmap_text_colored(stat_font, spd_line.as_bytes(), 12.0, 56.0, 1.0, 1.0, [0.35, 0.90, 0.45, 0.90]);
                    }
                    if self.scr_print_render_status {
                        let rline = format!(
                            "R: {}x{} bots={} tex={}",
                            self.width,
                            self.height,
                            map.bots.len(),
                            self.active_map_textures.len(),
                        );
                        draw_bitmap_text_colored(stat_font, rline.as_bytes(), 12.0, 72.0, 1.0, 1.0, [0.75, 0.90, 1.0, 0.95]);
                    }
                    if self.r_show_light_info {
                        let (amb, dir, _) = map.sample_light_info_at(self.cam_pos, self.ambient_light_scale, self.direct_light_scale);
                        let lline = format!(
                            "LIGHT amb=({:.2},{:.2},{:.2}) dir=({:.2},{:.2},{:.2})",
                            amb[0], amb[1], amb[2], dir[0], dir[1], dir[2],
                        );
                        draw_bitmap_text_colored(stat_font, lline.as_bytes(), 12.0, 88.0, 1.0, 1.0, [1.0, 0.85, 0.45, 0.95]);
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

                    // Unified status HUD (`ClientDrawStatusHud` `0x10022430`):
                    // bottom-left status box, 1..9 weapons, health/ammo/armor, top-right scores,
                    // top-left FPS, and tactical body diagram / medipack icon.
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
                    let (hud_active_weapon, owned_weapons_mask, hud_scores, organ_state) = if let Some(ref sess) = self.game_session {
                        let ms = &sess.match_state;
                        let p = sess.local_player();
                        let tdm = is_tdm_task_type(&ms.task_type);
                        let ctf = ms.task_type.eq_ignore_ascii_case("CTF");
                        let assault = ms.task_type.eq_ignore_ascii_case("Assault");
                        let game_type = if tdm {
                            4
                        } else if ctf {
                            3
                        } else if domination {
                            5
                        } else if assault {
                            6
                        } else if is_dm_task_type(&ms.task_type) {
                            2
                        } else {
                            0
                        };
                        let team = match p.team {
                            Some(crate::engine::ctf::Team::Blue) => 1,
                            Some(crate::engine::ctf::Team::Red) => 2,
                            None => if is_team_game(&ms.task_type) { 1 } else { 0 },
                        };
                        let (blue, red) = if ctf || assault {
                            ms.ctf.as_ref().map_or((0, 0), |c| (c.captures[0], c.captures[1]))
                        } else if domination {
                            (map.dom_scores[0], map.dom_scores[1])
                        } else if tdm {
                            let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                            preview_team_scores(p.frags, &bots)
                        } else {
                            (0, 0)
                        };
                        let leader_frags = map.bots.iter().map(|b| b.frags).fold(p.frags, i32::max);
                        let mask = p.owned_weapons.iter().enumerate().fold(0u16, |acc, (i, &owned)| {
                            if owned { acc | (1 << i) } else { acc }
                        });
                        let organ_bits = crate::frontend::map_view::tactical_organ_state_bits(
                            p.tactical_organ_damage,
                            p.tactical_bleed,
                            ms.weapon_rules.tct_critical_piersing,
                            p.medipacks > 0,
                        );
                        (
                            weapon_idx as i32,
                            mask,
                            Some(StatusHudScores {
                                game_type,
                                team,
                                frags: p.frags,
                                leader_frags,
                                blue,
                                red,
                                limit: ms.score_limit.unwrap_or(0).max(0),
                            }),
                            Some((organ_bits, ms.weapon_rules.tactical_mode)),
                        )
                    } else if let (Some(player), Some(snap)) = (&self.demo_player, &self.demo_last_snapshot) {
                        let hud = player.hud;
                        let limit = match hud.game_type {
                            2 | 4 => hud.frag_limit,
                            3 => hud.capture_limit,
                            5 | 6 => hud.victory_limit,
                            _ => 0,
                        };
                        (
                            i32::from(snap.player.active_weapon()),
                            snap.player.owned_weapons_mask(),
                            Some(StatusHudScores {
                                game_type: hud.game_type,
                                team: snap.player.hud_team(),
                                frags: i32::from(snap.player.hud_frags()),
                                leader_frags: hud.dom_points,
                                blue: hud.blue,
                                red: hud.red,
                                limit,
                            }),
                            None,
                        )
                    } else {
                        (-1, 0, None, None)
                    };
                    self.draw_status_hud(
                        w,
                        h,
                        &StatusHudInput {
                            health,
                            armor,
                            active_weapon: hud_active_weapon,
                            ammo: ammo_cnt,
                            owned_weapons_mask,
                            blink_on,
                            scores: hud_scores,
                            fps: self.game_options.show_fps.then_some(self.hud_fps),
                            organ_state,
                        },
                    );

                    // Right-side active powerup timers (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`)
                    if let Some(ref sess) = self.game_session {
                        let p = sess.local_player();
                        for (icon_name, timer, y_off) in [
                            ("si_fatality", p.fatality_timer, 20.0),
                            ("si_boomerang", p.boomer_timer, 95.0),
                            ("si_protector", p.protector_timer, 170.0),
                        ] {
                            if timer > 0.0 {
                                let x = w - 64.0;
                                let y = (h * 0.5).floor() + y_off;
                                glBlendFunc(GL_ONE, GL_ONE);
                                if let Some(&tex) = self.simple_item_icons.get(icon_name) {
                                    draw_tinted_textured_rect(tex, x, y, 64.0, 64.0, 0.0, 0.0, 1.0, 1.0, [1.0; 4]);
                                }
                                if let Some(iface) = self.iface_tex {
                                    let secs_txt = format!("{:3.0}", timer.ceil().max(1.0));
                                    draw_iface_hud_number(iface, x - 20.0, y + 16.0, &secs_txt, true, true, [1.0; 4]);
                                }
                                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                            }
                        }
                    }

                    // In-game Player Portrait & Team Frame (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`)
                    if self.game_session.is_some() || self.demo_last_snapshot.is_some() {
                        let demo = self.demo_last_snapshot.as_ref();
                        let model_lc = self.game_session.as_ref().map(|s| String::from_utf8_lossy(&s.local_player().player_model).to_ascii_lowercase())
                            .or_else(|| self.demo_player.as_ref()?.model_name(demo?.player.model_index()).map(str::to_ascii_lowercase))
                            .unwrap_or_default();
                        let portrait = self.player_portraits.iter()
                            .find(|(k, _)| model_lc.contains(k))
                            .or_else(|| self.player_portraits.first().filter(|_| demo.is_none()))
                            .map(|(_, t)| *t);
                        if let Some(ptex) = portrait {
                            let px = (w * 0.5).floor() - 98.0;
                            let py = h - 70.0;
                            glBlendFunc(GL_ONE, GL_ZERO);
                            draw_tinted_textured_rect(ptex, px, py, 64.0, 64.0, 0.0, 0.0, 1.0, 1.0, [0.988_235, 0.988_235, 0.988_235, 1.0]);
                            let team_frame = if let Some(ref sess) = self.game_session {
                                is_team_game(&sess.match_state.task_type).then(|| match sess.local_player().team {
                                    Some(crate::engine::ctf::Team::Red) => 2u16,
                                    _ => 1u16,
                                })
                            } else if let Some(snap) = demo
                                && self.demo_player.as_ref().is_some_and(|p| matches!(p.hud.game_type, 3..=6))
                            {
                                Some(snap.player.hud_team())
                            } else {
                                None
                            };
                            if let (Some(team), Some(iface)) = (team_frame, self.iface_tex)
                                && matches!(team, 1 | 2)
                            {
                                let tw = iface.width.max(1) as f32;
                                let th = iface.height.max(1) as f32;
                                let tint = if team == 1 { HUD_BLUE } else { HUD_RED };
                                glBlendFunc(GL_ONE, GL_ONE);
                                draw_tinted_textured_rect(iface, px - 2.0, py - 2.0, 68.0, 68.0, 66.0 / tw, 70.0 / th, 134.0 / tw, 138.0 / th, tint);
                            }
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        }
                    }

                    // Bottom-right 85x64 Weapon HUD Icon (`ClientDrawCurrentWeaponHudIcon` `0x10023a70`):
                    // only drawn when `v_DrawGun == 0` (`!game_options.show_weapon`).
                    let has_wep_icon = !self.game_options.show_weapon
                        && hud_active_weapon >= 0
                        && self.weapon_hud_icons.get(hud_active_weapon as usize).and_then(|o| *o).is_some();
                    if self.iface_tex.is_none() {
                        let wep = HUD_WEAPONS[weapon_idx.min(HUD_WEAPONS.len() - 1)];
                        let box_right = if has_wep_icon { w - 92.0 } else { w - 12.0 };
                        draw_solid_rect((box_right - 270.0).max(0.0), h - 54.0, 270.0, 42.0, 0.03, 0.05, 0.09, 0.72);
                        let ammo_str = if ammo_cnt < 10 && !blink_on { "   ".to_string() } else { format!("{ammo_cnt:3}") };
                        let wep_text = format!("[{}] {}  ({})", weapon_idx + 1, wep, ammo_str);
                        let ammo_col = if ammo_cnt < 10 {
                            HUD_LOW_AMMO_ARMOR
                        } else {
                            [0.95, 0.85, 0.35, 1.0]
                        };
                        draw_bitmap_text_colored(font, wep_text.as_bytes(), (box_right - 258.0).max(0.0), h - 40.0, 1.0, 1.0, ammo_col);
                    }
                    if has_wep_icon
                        && let Some(Some(wtex)) = self.weapon_hud_icons.get(hud_active_weapon as usize)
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
                if self.gl_finish {
                    crate::frontend::gl_backend::glFinish();
                }
                if self.gl_log > 0 && !self.gl_ignore_errors {
                    let err = glGetError();
                    if err != 0 {
                        self.push_console_line(format!("GL error: 0x{err:04x}"));
                    }
                }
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

#[cfg(test)]
mod hud_tests {
    use super::*;

    #[test]
    fn status_hud_score_slots_match_og_mode_order_and_colors() {
        let dm = StatusHudScores { game_type: 2, team: 0, frags: 7, leader_frags: 12, blue: 99, red: 88, limit: 20 };
        assert_eq!(status_hud_score_slots(&dm), vec![(7, HUD_AMBER), (12, HUD_AMBER), (20, HUD_GREEN)]);

        let dm_no_limit = StatusHudScores { limit: 0, ..dm };
        assert_eq!(status_hud_score_slots(&dm_no_limit), vec![(7, HUD_AMBER), (12, HUD_AMBER)]);

        let tdm_blue = StatusHudScores { game_type: 4, team: 1, frags: 3, leader_frags: 0, blue: 15, red: 11, limit: 50 };
        assert_eq!(
            status_hud_score_slots(&tdm_blue),
            vec![(3, HUD_BLUE), (15, HUD_BLUE), (11, HUD_RED), (50, HUD_GREEN)]
        );

        let tdm_red = StatusHudScores { team: 2, ..tdm_blue };
        assert_eq!(
            status_hud_score_slots(&tdm_red),
            vec![(3, HUD_RED), (11, HUD_RED), (15, HUD_BLUE), (50, HUD_GREEN)]
        );

        for mode in [3u8, 5, 6] {
            let team1 = StatusHudScores { game_type: mode, team: 1, frags: 4, leader_frags: 0, blue: 2, red: 1, limit: 5 };
            assert_eq!(status_hud_score_slots(&team1), vec![(2, HUD_BLUE), (1, HUD_RED), (5, HUD_GREEN)]);
            let team2 = StatusHudScores { team: 2, ..team1 };
            assert_eq!(status_hud_score_slots(&team2), vec![(1, HUD_RED), (2, HUD_BLUE), (5, HUD_GREEN)]);
            let no_limit = StatusHudScores { limit: 0, ..team1 };
            assert_eq!(status_hud_score_slots(&no_limit), vec![(2, HUD_BLUE), (1, HUD_RED)]);
        }
    }

    #[test]
    fn hud_fps_uses_ten_frame_average_and_og_formatting() {
        let mut fps = 0.0f32;
        let mut frames = 1i32;
        let mut last = None;

        // First call decrements initial frame count without sampling.
        step_hud_fps(&mut fps, &mut frames, &mut last, 0.0);
        assert_eq!((fps, frames, last), (0.0, 0, None));
        assert_eq!(format_hud_fps(fps), None);

        // Next call records initial timestamp and schedules 10 frames.
        step_hud_fps(&mut fps, &mut frames, &mut last, 1.0);
        assert_eq!((fps, frames, last), (0.0, 9, Some(1.0)));

        // Intermediate 9 frames keep fps unchanged.
        for i in 1..=9 {
            step_hud_fps(&mut fps, &mut frames, &mut last, 1.0 + i as f64 * 0.02);
        }
        assert_eq!((fps, frames, last), (0.0, 0, Some(1.0)));

        // Frame after 0.2s elapsed over 10 frames => 50 FPS.
        step_hud_fps(&mut fps, &mut frames, &mut last, 1.2);
        assert!((fps - 50.0).abs() < 0.01);
        assert_eq!(format_hud_fps(fps).as_deref(), Some("50"));
        assert_eq!(format_hud_fps(0.9), None);
        assert_eq!(format_hud_fps(120.4).as_deref(), Some("120"));
        assert_eq!(format_hud_fps(9.2).as_deref(), Some(" 9"));
    }

    #[test]
    fn scr_drawfps_cvar_syncs_single_show_fps_flag() {
        let mut win_fps = false;
        let apply = |flag: &mut bool, val: &str| {
            if let Ok(v) = val.trim().parse::<i32>() {
                *flag = v != 0;
            }
        };
        apply(&mut win_fps, "1");
        assert!(win_fps);
        apply(&mut win_fps, "0");
        assert!(!win_fps);
    }

    #[test]
    fn hud_top_center_timer_counts_up_unless_legacy_mode_enabled() {
        assert_eq!(hud_top_center_timer_text(None, 0.0, false).as_deref(), Some("0:00"));
        assert_eq!(hud_top_center_timer_text(None, 65.8, false).as_deref(), Some("1:05"));
        assert_eq!(hud_top_center_timer_text(None, 65.8, true), None);
        assert_eq!(hud_top_center_timer_text(Some(0.0), 12.0, true), None);
        assert_eq!(hud_top_center_timer_text(Some(600.0), 65.2, false).as_deref(), Some("8:55"));
        assert_eq!(hud_top_center_timer_text(Some(600.0), 65.2, true).as_deref(), Some("8:55"));
        assert_eq!(hud_top_center_timer_text(Some(60.0), 61.0, false).as_deref(), Some("0:00"));
        assert_eq!(hud_top_center_timer_text(Some(60.0), 61.0, true), None);
    }
}
