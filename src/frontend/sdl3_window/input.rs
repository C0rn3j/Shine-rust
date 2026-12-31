mod menu_actions;

use crate::engine::runtime::{EngineFrameState, MainLoopState};

use super::ffi::*;
use super::settings::*;
use super::*;

fn is_crouch_key(key: u32, keys: &[u32; 7]) -> bool {
    key == keys[5] || (key == SDLK_LCTRL && !keys.contains(&SDLK_LCTRL))
}

impl Sdl3Window {
    pub(super) fn toggle_match_menu(&mut self, menu: &str) {
        let Some(session) = self.game_session.as_ref() else { return };
        if menu == "botcommand" && !is_team_game(&session.match_state.task_type) {
            self.push_console_line("Bot commands require a team match.");
            return;
        }
        let was_console = self.console_open;
        self.console_open = false;
        self.taunt_menu_open = menu == "taunt" && !self.taunt_menu_open;
        self.radio_menu_stage = (menu == "botcommand" && self.radio_menu_stage.is_none()).then_some(1);
        self.radio_target_name.clear();
        if matches!(menu, "taunt" | "botcommand") && !self.pause_menu_open {
            if was_console {
                self.set_relative_mouse(self.controls_settings.capture_mouse);
            }
            return;
        }
        if menu == "pause" && !self.pause_menu_open && !self.pausable {
            self.push_console_line("Pause not allowed.");
            return;
        }
        self.pause_menu_open = matches!(menu, "pause" | "togglemenu") && !self.pause_menu_open;
        if self.pause_menu_open
            && let Some(sess) = self.game_session.as_mut()
        {
            sess.presentation.zoom.enabled = false;
        }
        self.selected_button = None;
        self.settings_sub = None;
        self.active_slider = None;
        self.resolution_dropdown_open = false;
        self.bindings_open = false;
        self.sub_menu.status_line.clear();
        self.keys_held.clear();
        self.input_accumulator.clear();
        self.mouse_look_dragging = false;
        self.mouse_left_held = false;
        self.ui_drag = None;
        self.set_relative_mouse(!self.pause_menu_open && self.controls_settings.capture_mouse);
    }

    pub fn poll_events(
        &mut self,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        self.resume_console_commands(loop_state, engine_state);
        if loop_state.quit_requested {
            return;
        }
        let mut raw = RawSdlEvent { padding: [0; 128] };
        unsafe {
            while SDL_PollEvent(&mut raw) {
                let display_changed = matches!(raw.r#type,
                    SDL_EVENT_WINDOW_DISPLAY_CHANGED | SDL_EVENT_DISPLAY_DESKTOP_MODE_CHANGED);
                if display_changed {
                    self.available_resolutions = query_available_resolutions(self.window);
                    self.resolution_dropdown_scroll = 0;
                }
                if self.auto_resolution && (display_changed || matches!(raw.r#type,
                    SDL_EVENT_WINDOW_RESIZED | SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED)) {
                    self.update_dimensions(auto_size(self.window, (self.width, self.height)), engine_state);
                }
                if raw.r#type == SDL_EVENT_WINDOW_FOCUS_GAINED && self.show_activate {
                    self.push_console_line("Window focus gained (ShowActivate).");
                }
                if raw.r#type == SDL_EVENT_WINDOW_FOCUS_LOST {
                    if self.show_activate {
                        self.push_console_line("Window focus lost (ShowActivate).");
                    }
                    self.keys_held.clear();
                    self.input_accumulator.clear();
                    self.mouse_look_dragging = false;
                    self.mouse_left_held = false;
                    self.ui_drag = None;
                    self.res_scrollbar_drag = None;
                    self.active_slider = None;
                    if let Some(sess) = self.game_session.as_mut() {
                        sess.presentation.zoom.enabled = false;
                    }
                }
                if self.demo_player.is_some() && !self.console_open
                    && !(raw.r#type == SDL_EVENT_KEY_DOWN && matches!(raw.key.key, SDLK_GRAVE | SDLK_F1))
                    && matches!(raw.r#type, SDL_EVENT_KEY_DOWN | SDL_EVENT_KEY_UP | SDL_EVENT_MOUSE_MOTION | SDL_EVENT_MOUSE_BUTTON_DOWN | SDL_EVENT_MOUSE_BUTTON_UP | SDL_EVENT_MOUSE_WHEEL) {
                    if raw.r#type == SDL_EVENT_KEY_DOWN && raw.key.key == SDLK_ESCAPE {
                        self.exit_to_menu();
                        engine_state.server_active = false;
                    } else if matches!(raw.r#type, SDL_EVENT_KEY_DOWN | SDL_EVENT_KEY_UP) && raw.key.key == SDLK_TAB {
                        if raw.r#type == SDL_EVENT_KEY_DOWN {
                            self.keys_held.insert(SDLK_TAB);
                        } else {
                            self.keys_held.remove(&SDLK_TAB);
                        }
                    }
                    continue;
                }
                if self.game_session.as_ref().is_some_and(|s| s.match_result().is_some())
                    && matches!(raw.r#type, SDL_EVENT_KEY_DOWN | SDL_EVENT_KEY_UP | SDL_EVENT_MOUSE_MOTION | SDL_EVENT_MOUSE_BUTTON_DOWN | SDL_EVENT_MOUSE_BUTTON_UP | SDL_EVENT_MOUSE_WHEEL)
                {
                    if raw.r#type == SDL_EVENT_KEY_DOWN && matches!(raw.key.key, SDLK_RETURN | SDLK_ESCAPE) {
                        self.exit_to_menu();
                        engine_state.server_active = false;
                        self.selected_button = Some(0);
                        self.refresh_mission_preview();
                    }
                    continue;
                }
                if raw.r#type == SDL_EVENT_MOUSE_MOTION {
                    let (gx, gy) = self.window_to_game(raw.motion.x, raw.motion.y);
                    if let Some(drag) = self.ui_drag {
                        let new_x = drag.offset_x + gx;
                        let new_y = drag.offset_y + gy;
                        match drag.target {
                            UiDragTarget::SubWindow(idx) => self.layout.move_sub_window_to(idx, new_x, new_y),
                            UiDragTarget::Welcome => self.layout.move_welcome_to(new_x, new_y),
                            UiDragTarget::PauseMenu => self.layout.move_pause_menu_to(new_x, new_y),
                            UiDragTarget::QuitConfirm => self.quit_confirm_pos = Some((new_x, new_y)),
                        }
                    } else if let Some(grab_offset) = self.res_scrollbar_drag {
                        let (px, py, _, _) = self.active_sub_window_rect(2);
                        let total = self.available_resolutions.len();
                        let (_, _, _, _, visible) = resolution_dropdown_rect(px, py, total);
                        if let Some((_, sb_y, _, sb_h, _, thumb_h)) =
                            resolution_dropdown_scrollbar_rect(px, py, total, self.resolution_dropdown_scroll)
                        {
                            self.resolution_dropdown_scroll = resolution_dropdown_scroll_from_y(
                                gy - grab_offset,
                                sb_y,
                                sb_h,
                                thumb_h,
                                total,
                                visible,
                            );
                        }
                    } else if let Some(slider) = self.active_slider {
                        self.update_display_slider_from_x(slider, gx);
                    } else if self.in_init_mouse && self.active_map.is_some() && !self.console_open && !self.pause_menu_open {
                        let (raw_dx, raw_dy) = if self.relative_mouse {
                            (raw.motion.xrel, raw.motion.yrel)
                        } else if self.mouse_look_dragging {
                            (raw.motion.x - self.last_mouse_x, raw.motion.y - self.last_mouse_y)
                        } else {
                            (0.0, 0.0)
                        };
                        let (dx, dy) = if self.mouse_filter {
                            let avg = (
                                (raw_dx + self.prev_mouse_delta.0) * 0.5,
                                (raw_dy + self.prev_mouse_delta.1) * 0.5,
                            );
                            self.prev_mouse_delta = (raw_dx, raw_dy);
                            avg
                        } else {
                            self.prev_mouse_delta = (raw_dx, raw_dy);
                            (raw_dx, raw_dy)
                        };
                        if dx != 0.0 || dy != 0.0 {
                            let scale = self.game_session.as_ref().filter(|s| s.presentation.zoom.enabled)
                                .map_or(1.0, |s| {
                                    let vp = self.game_viewport_pixels();
                                    let intermission = s.match_result().is_some();
                                    let (_, _, view_w, view_h) = if self.view_size < 100 && !intermission {
                                        render::world_viewport(vp, self.view_size)
                                    } else {
                                        vp
                                    };
                                    let submerged = self.active_map.as_ref().is_some_and(|m| m.point_in_liquid(self.cam_pos));
                                    let time_sec = self.start_time.elapsed().as_secs_f64();
                                    s.presentation.zoom.view_fov(
                                        self.display_settings.fov as f32,
                                        self.zoom_fov,
                                        view_w,
                                        view_h,
                                        submerged,
                                        intermission,
                                        time_sec,
                                    ).y / 75.0
                                });
                            (self.cam_yaw, self.cam_pitch) = self.controls_settings.look(
                                self.cam_yaw, self.cam_pitch, dx * scale, dy * scale,
                            );
                        }
                    }
                    self.last_mouse_x = raw.motion.x;
                    self.last_mouse_y = raw.motion.y;
                    self.mouse_vx = gx;
                    self.mouse_vy = gy;
                } else if raw.r#type == SDL_EVENT_KEY_UP {
                    let key = raw.key.key;
                    self.keys_held.remove(&key);
                    if key == self.controls_settings.keys[4] {
                        self.input_accumulator.release(crate::engine::sim::CommandButtons::JUMP);
                    }
                    if key == SDLK_SPACE || key == self.controls_settings.keys[4] {
                        if !self.mouse_left_held
                            && !self.keys_held.contains(&SDLK_SPACE)
                            && !self.keys_held.contains(&self.controls_settings.keys[4])
                        {
                            self.input_accumulator.release(crate::engine::sim::CommandButtons::DISMISS_BRIEFING);
                        }
                    }
                    if is_crouch_key(key, &self.controls_settings.keys)
                        && !self.keys_held.contains(&self.controls_settings.keys[5])
                        && (self.controls_settings.keys.contains(&SDLK_LCTRL)
                            || !self.keys_held.contains(&SDLK_LCTRL))
                    {
                        self.input_accumulator.release(crate::engine::sim::CommandButtons::CROUCH);
                    }
                    if key == self.controls_settings.keys[ZOOM_BIND_INDEX]
                        && !self.has_key_binding(key)
                        && let Some(sess) = self.game_session.as_mut()
                    {
                        sess.presentation.zoom.enabled = false;
                    }
                } else if raw.r#type == SDL_EVENT_KEY_DOWN {
                    let key = raw.key.key;
                    if self.quit_confirm_open {
                        if key == SDLK_ESCAPE {
                            self.quit_confirm_open = false;
                        } else if key == SDLK_RETURN {
                            loop_state.quit_requested = true;
                        }
                        continue;
                    }
                    if let Some(action) = self.binding_wait {
                        if key == SDLK_ESCAPE {
                            self.binding_wait = None;
                            self.sub_menu.status_line.clear();
                        } else if bindable_key(key) {
                            self.controls_settings.rebind(action, key);
                            self.binding_wait = None;
                            let result = self.persist_config();
                            self.sub_menu.status_line = if result.is_err() { "Could not save controls".into() } else { String::new() };
                        } else {
                            self.sub_menu.status_line = "Use A-Z, Space, or Ctrl; Esc cancels".into();
                        }
                        continue;
                    }
                    if key == SDLK_GRAVE || key == SDLK_F1 {
                        if !self.con_enable && !self.console_open {
                            continue;
                        }
                        if self.chat_prompt.take().is_some() {
                            self.console_input.clear();
                            self.console_cursor = 0;
                        }
                        self.console_open = !self.console_open;
                        if self.console_open
                            && let Some(sess) = self.game_session.as_mut()
                        {
                            sess.presentation.zoom.enabled = false;
                        }
                        self.resolution_dropdown_open = false;
                        self.res_scrollbar_drag = None;
                        self.active_slider = None;
                        self.keys_held.clear();
                        self.input_accumulator.clear();
                        self.mouse_look_dragging = false;
                        self.mouse_left_held = false;
                        self.ui_drag = None;
                        if self.active_map.is_some() {
                            self.set_relative_mouse(!self.console_open && !self.pause_menu_open && self.controls_settings.capture_mouse);
                        }
                        continue;
                    }
                    if self.game_session.is_some() && !self.console_open && !self.pause_menu_open
                        && !self.quit_confirm_open && !self.taunt_menu_open && self.radio_menu_stage.is_none()
                        && self.run_key_binding(key, raw.key.repeat, loop_state, engine_state)
                    {
                        continue;
                    }
                    if key == SDLK_F3 && self.active_map.is_some() && !self.console_open && !self.pause_menu_open {
                        if !raw.key.repeat {
                            self.show_map_info = !self.show_map_info;
                        }
                        continue;
                    }
                    if key == SDLK_F6 && !self.console_open && !self.pause_menu_open
                        && let Some(sess) = &mut self.game_session
                    {
                        if !raw.key.repeat {
                            sess.presentation.third_person = !sess.presentation.third_person;
                            let val = i32::from(sess.presentation.third_person).to_string();
                            self.cvar_store.insert("v_thirdperson".into(), val);
                        }
                        continue;
                    }
                    if key == SDLK_G && !self.console_open && !self.pause_menu_open
                        && !self.controls_settings.keys.contains(&key)
                        && self.game_session.as_ref().is_some_and(|s| s.local_player().health > 0)
                    {
                        if !raw.key.repeat {
                            let msg = self.drop_weapon_command(None);
                            self.push_console_line(msg);
                        }
                        continue;
                    }
                    if key == SDLK_ESCAPE {
                        if self.console_open {
                            if self.chat_prompt.take().is_some() {
                                self.console_input.clear();
                                self.console_cursor = 0;
                            }
                            if !self.console_ac_dismissed
                                && !super::console::console_autocomplete_matches(&self.console_input).is_empty()
                            {
                                self.console_ac_dismissed = true;
                                self.console_ac_index = None;
                                continue;
                            }
                            self.console_open = false;
                            if self.active_map.is_some() {
                                self.set_relative_mouse(!self.pause_menu_open && self.controls_settings.capture_mouse);
                            }
                            continue;
                        }
                        if self.active_map.is_some() {
                            if self.pause_menu_open {
                                if self.selected_button.is_some() {
                                    if self.settings_sub.is_some() {
                                        if self.resolution_dropdown_open {
                                            self.resolution_dropdown_open = false;
                                            self.res_scrollbar_drag = None;
                                        } else if self.bindings_open {
                                            self.bindings_open = false;
                                        } else {
                                            self.settings_sub = None;
                                        }
                                        self.active_slider = None;
                                        self.sub_menu.status_line.clear();
                                    } else {
                                        self.selected_button = None;
                                        self.sub_menu.status_line.clear();
                                    }
                                } else {
                                    self.toggle_match_menu("togglemenu");
                                    self.hud_feed.clear();
                                }
                            } else {
                                self.toggle_match_menu("togglemenu");
                            }
                            continue;
                        }
                        if self.welcome_open {
                            self.welcome_open = false;
                            continue;
                        }
                        if self.settings_sub.is_some() {
                            if self.resolution_dropdown_open {
                                self.resolution_dropdown_open = false;
                                self.res_scrollbar_drag = None;
                            } else if self.bindings_open {
                                self.bindings_open = false;
                            } else {
                                self.settings_sub = None;
                            }
                            self.active_slider = None;
                            self.sub_menu.status_line.clear();
                            continue;
                        }
                        if self.selected_button.is_some() {
                            self.selected_button = None;
                            self.sub_menu.status_line.clear();
                            continue;
                        }
                    }
                    if !self.console_open && self.active_map.is_some() && !self.pause_menu_open {
                        if key == b't' as u32 && self.game_session.is_some()
                            && !self.controls_settings.keys.contains(&key)
                        {
                            if !raw.key.repeat {
                                self.toggle_match_menu("taunt");
                            }
                            continue;
                        }
                        if key == b'r' as u32 && self.game_session.is_some()
                            && !self.controls_settings.keys.contains(&key)
                        {
                            if !raw.key.repeat {
                                self.toggle_match_menu("botcommand");
                            }
                            continue;
                        }
                        if self.taunt_menu_open && (key == b'0' as u32 || (b'1' as u32..=b'5' as u32).contains(&key)) {
                            self.taunt_menu_open = false;
                            if key != b'0' as u32 {
                                const TAUNT_KEYS: [&str; 5] = ["TAU_STR1", "TAU_STR2", "TAU_STR3", "TAU_STR4", "TAU_STR5"];
                                const TAUNT_FALLBACKS: [&[u8]; 5] = [
                                    b"Nice shot!",
                                    b"You're dead!",
                                    b"Come get some!",
                                    b"Too slow!",
                                    b"Good game!",
                                ];
                                let idx = (key - b'1' as u32) as usize;
                                let taunt = self.sub_menu.localization.get_or(TAUNT_KEYS[idx], TAUNT_FALLBACKS[idx]);
                                let msg = concat_bytes(&[self.player_setup.name.as_bytes(), b": ", taunt]);
                                self.push_console_line(msg.clone());
                                self.hud_feed.push((msg, self.scr_centertime));
                                if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
                                if let Some(ref sess) = self.game_session {
                                    let taunt_wav = format!("taunts/taunt{}.wav", idx + 1);
                                    if self.sfx.has_sound(&taunt_wav) {
                                        self.sfx.play_with_gain(&taunt_wav, 0.9);
                                    } else {
                                        self.sfx.play_player_model_sound(&sess.local_player().player_model, "pain100.wav", 0.9);
                                    }
                                }
                            }
                            continue;
                        }
                        if let Some(stage) = self.radio_menu_stage && (key == b'0' as u32 || (b'1' as u32..=b'9' as u32).contains(&key)) {
                            if key == b'0' as u32 {
                                self.radio_menu_stage = None;
                                continue;
                            }
                            let num = (key - b'1' as u32) as usize;
                            if stage == 1 {
                                let mut targets = vec!["Everyone".to_string()];
                                if let Some(ref map) = self.active_map {
                                    for bot in &map.bots {
                                        if bot.roster.option(b"t") != Some(b"2") {
                                            let bname = String::from_utf8_lossy(bot.roster.option(b"n").unwrap_or(&bot.roster.logic)).into_owned();
                                            targets.push(bname);
                                        }
                                    }
                                }
                                if let Some(t) = targets.get(num) {
                                    self.radio_target_name = t.clone();
                                    self.radio_menu_stage = Some(2);
                                }
                            } else {
                                let orders = match self.game_session.as_ref().map(|s| s.match_state.task_type.as_str()) {
                                    Some(t) if t.eq_ignore_ascii_case("CTF") => [
                                        "Defend the flag!",
                                        "Attack enemy flag!",
                                        "Get their flag!",
                                        "Cover me!",
                                        "Return our flag!",
                                    ],
                                    Some(t) if t.eq_ignore_ascii_case("Domination") => [
                                        "Defend the point!",
                                        "Capture the point!",
                                        "Hold position!",
                                        "Cover me!",
                                        "Regroup!",
                                    ],
                                    _ => [
                                        "Guard the base!",
                                        "Attack!",
                                        "Follow me!",
                                        "Cover me!",
                                        "Regroup!",
                                    ],
                                };
                                if let Some(order) = orders.get(num) {
                                    let msg = format!("{} -> {}: {}", self.player_setup.name, self.radio_target_name, order);
                                    self.push_console_line(msg.clone());
                                    self.hud_feed.push((msg.into_bytes(), self.scr_centertime));
                                    if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
                                }
                                self.radio_menu_stage = None;
                            }
                            continue;
                        }
                        if self.game_session.is_some() {
                            if (b'1' as u32..=b'9' as u32).contains(&key) {
                                let idx = (key - b'1' as u32) as u8;
                                self.input_accumulator.request_weapon(crate::engine::sim::WeaponSelect::Slot(idx));
                            } else if key == b'h' as u32 && !raw.key.repeat
                                && !self.controls_settings.keys.contains(&key)
                            {
                                self.input_accumulator.tap(crate::engine::sim::CommandButtons::USE_MEDIPACK);
                            }
                        }
                        if !raw.key.repeat {
                            if key == self.controls_settings.keys[4] {
                                self.input_accumulator.press(crate::engine::sim::CommandButtons::JUMP);
                            }
                            if key == SDLK_SPACE || key == self.controls_settings.keys[4] {
                                self.input_accumulator.press(crate::engine::sim::CommandButtons::DISMISS_BRIEFING);
                            }
                            if is_crouch_key(key, &self.controls_settings.keys) {
                                self.input_accumulator.press(crate::engine::sim::CommandButtons::CROUCH);
                            }
                            if key == self.controls_settings.keys[ZOOM_BIND_INDEX]
                                && let Some(sess) = self.game_session.as_mut().filter(|s| s.local_player().health > 0)
                            {
                                sess.presentation.zoom.enabled = true;
                            }
                        }
                        self.keys_held.insert(key);
                        continue;
                    }
                    if self.player_name_editing && !self.console_open && self.settings_sub == Some(4) {
                        if key == SDLK_BACKSPACE {
                            self.player_setup.name.pop();
                        } else if key == SDLK_RETURN || key == SDLK_ESCAPE {
                            if self.player_setup.name.trim().is_empty() {
                                self.player_setup.name = "Player".to_string();
                            }
                            self.player_name_editing = false;
                            self.persist_player_setup();
                        } else if (0x20..=0x7e).contains(&key) {
                            let shift = (raw.key.r#mod & 0x0003) != 0;
                            let ch = (key as u8) as char;
                            let out = if shift && ch.is_ascii_lowercase() {
                                ch.to_ascii_uppercase()
                            } else if shift && ch == '-' {
                                '_'
                            } else {
                                ch
                            };
                            if self.player_setup.name.len() < 24 {
                                self.player_setup.name.push(out);
                            }
                        }
                        continue;
                    }
                    if self.console_open {
                        let ctrl = (raw.key.r#mod & (SDL_KMOD_CTRL | SDL_KMOD_GUI)) != 0;
                        let shift = (raw.key.r#mod & SDL_KMOD_SHIFT) != 0;
                        if (ctrl && key == SDLK_V) || (shift && key == SDLK_INSERT) {
                            self.console_paste();
                        } else if (ctrl && key == SDLK_C) || (ctrl && key == SDLK_INSERT) {
                            let _ = self.console_copy(shift);
                        } else if ctrl && key == SDLK_X {
                            let _ = self.console_cut();
                        } else if key == SDLK_BACKSPACE {
                            self.console_backspace();
                        } else if key == SDLK_DELETE {
                            self.console_delete();
                        } else if key == SDLK_LEFT {
                            self.console_move_cursor_left();
                        } else if key == SDLK_RIGHT {
                            self.console_move_cursor_right();
                        } else if key == SDLK_HOME {
                            self.console_move_cursor_home();
                        } else if key == SDLK_END {
                            self.console_move_cursor_end();
                        } else if key == SDLK_TAB {
                            self.complete_console_input();
                        } else if key == SDLK_UP {
                            self.console_history_prev();
                        } else if key == SDLK_DOWN {
                            self.console_history_next();
                        } else if key == SDLK_PAGEUP {
                            self.console_scroll_up(3);
                        } else if key == SDLK_PAGEDOWN {
                            self.console_scroll_down(3);
                        } else if key == SDLK_RETURN {
                            self.console_ac_index = None;
                            self.execute_console_line(loop_state, engine_state);
                        } else if !ctrl && (0x20..=0x7e).contains(&key) {
                            let ch = (key as u8) as char;
                            let out = if shift && ch.is_ascii_lowercase() {
                                ch.to_ascii_uppercase()
                            } else if shift && ch == '-' {
                                '_'
                            } else if shift && ch == '=' {
                                '+'
                            } else if shift && ch == '\'' {
                                '"'
                            } else {
                                ch
                            };
                            self.console_insert_char(out);
                        }
                        continue;
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_WHEEL && !self.console_open && self.active_map.is_some() && !self.pause_menu_open {
                    if self.game_session.is_some() && raw.wheel.y != 0.0 {
                        let delta = if raw.wheel.y > 0.0 { 1 } else { -1 };
                        self.input_accumulator.request_weapon(crate::engine::sim::WeaponSelect::Cycle(delta));
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_WHEEL && !self.console_open && self.selected_button == Some(2) && self.settings_sub == Some(2) && self.resolution_dropdown_open {
                    let total = self.available_resolutions.len();
                    let visible = total.min(RES_DROPDOWN_MAX_VISIBLE);
                    let max_scroll = total.saturating_sub(visible);
                    if raw.wheel.y < 0.0 {
                        self.resolution_dropdown_scroll = (self.resolution_dropdown_scroll + 1).min(max_scroll);
                    } else if raw.wheel.y > 0.0 {
                        self.resolution_dropdown_scroll = self.resolution_dropdown_scroll.saturating_sub(1);
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_WHEEL && !self.console_open && self.selected_button == Some(SUB_WINDOW_SAVE_LOAD) {
                    let max_scroll = self.sub_menu.save_slots.len().saturating_sub(SAVE_LOAD_VISIBLE_ROWS);
                    if raw.wheel.y < 0.0 {
                        self.sub_menu.save_slot_scroll = (self.sub_menu.save_slot_scroll + 1).min(max_scroll);
                    } else if raw.wheel.y > 0.0 {
                        self.sub_menu.save_slot_scroll = self.sub_menu.save_slot_scroll.saturating_sub(1);
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_WHEEL && !self.console_open && self.selected_button == Some(0) {
                    if self.sub_menu.single_player_custom_tab && !self.sub_menu.custom_maps.is_empty() {
                        let sp = &self.layout.single_player;
                        let desc_h = ((sp.prev_btn.y - 10.0) - sp.desc_y).max(185.0);
                        let visible = ((desc_h - 8.0) / 20.0).floor().max(1.0) as usize;
                        let count = self.sub_menu.custom_maps.len();
                        let max_scroll = count.saturating_sub(visible);
                        if raw.wheel.y < 0.0 {
                            self.sub_menu.selected_custom_map = (self.sub_menu.selected_custom_map + 1).min(count - 1);
                        } else if raw.wheel.y > 0.0 {
                            self.sub_menu.selected_custom_map = self.sub_menu.selected_custom_map.saturating_sub(1);
                        }
                        if self.sub_menu.selected_custom_map < self.sub_menu.custom_map_scroll {
                            self.sub_menu.custom_map_scroll = self.sub_menu.selected_custom_map;
                        } else if self.sub_menu.selected_custom_map >= self.sub_menu.custom_map_scroll + visible {
                            self.sub_menu.custom_map_scroll = (self.sub_menu.selected_custom_map + 1 - visible).min(max_scroll);
                        }
                        self.refresh_mission_preview();
                    } else {
                        let count = self.sub_menu.missions.len();
                        if count > 0 {
                            if raw.wheel.y < 0.0 {
                                self.sub_menu.selected_mission = (self.sub_menu.selected_mission + 1) % count;
                            } else if raw.wheel.y > 0.0 {
                                self.sub_menu.selected_mission = (self.sub_menu.selected_mission + count - 1) % count;
                            }
                            self.refresh_mission_preview();
                        }
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_UP {
                    if raw.button.button == 1 {
                        self.ui_drag = None;
                        self.res_scrollbar_drag = None;
                        if let Some(slider) = self.active_slider.take() {
                            let result = self.persist_config();
                            if result.is_err() {
                                self.sub_menu.status_line = if slider.is_display() {
                                    "Could not save display settings".into()
                                } else if slider.is_audio() {
                                    "Could not save audio settings".into()
                                } else {
                                    "Could not save player settings".into()
                                };
                            }
                        }
                    }
                    if self.active_map.is_some() && !self.pause_menu_open {
                        if raw.button.button == 1 {
                            self.mouse_left_held = false;
                            self.input_accumulator.release(crate::engine::sim::CommandButtons::ATTACK);
                            if !self.keys_held.contains(&SDLK_SPACE)
                                && !self.keys_held.contains(&self.controls_settings.keys[4])
                            {
                                self.input_accumulator.release(crate::engine::sim::CommandButtons::DISMISS_BRIEFING);
                            }
                        }
                        if !self.mouse_left_held {
                            self.mouse_look_dragging = false;
                        }
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_DOWN && self.active_map.is_some() && self.pause_menu_open && !self.console_open && raw.button.button == 1 {
                    let (vx, vy) = self.window_to_game(raw.button.x, raw.button.y);
                    if self.try_start_ui_drag(vx, vy) {
                        continue;
                    }
                    if self.quit_confirm_open {
                        self.handle_quit_confirm_click(vx, vy, loop_state);
                        continue;
                    }
                    if let Some(active) = self.selected_button {
                        self.handle_sub_menu_click(active, vx, vy, engine_state);
                    } else if let Some((idx, _)) = self.layout.pause_menu.buttons.iter().enumerate().find(|(_, b)| {
                        vx >= b.x && vx <= b.x + b.w && vy >= b.y && vy <= b.y + b.h
                    }) {
                        match idx {
                            0 => {
                                self.pause_menu_open = false;
                                self.taunt_menu_open = false;
                                self.radio_menu_stage = None;
                                self.hud_feed.clear();
                                self.set_relative_mouse(self.controls_settings.capture_mouse);
                            }
                            1 => {
                                self.open_save_load_menu(SaveLoadMode::Save);
                            }
                            2 => {
                                self.open_save_load_menu(SaveLoadMode::Load);
                            }
                            3 => {
                                self.selected_button = Some(2);
                                self.settings_sub = None;
                                self.active_slider = None;
                                self.resolution_dropdown_open = false;
                                self.bindings_open = false;
                                self.sub_menu.status_line.clear();
                            }
                            4 => {
                                self.exit_to_menu();
                                engine_state.server_active = false;
                            }
                            5 => {
                                self.quit_confirm_open = true;
                            }
                            _ => {}
                        }
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_DOWN && self.active_map.is_some() && !self.console_open && !self.pause_menu_open {
                    self.mouse_look_dragging = true;
                    if raw.button.button == 1 {
                        self.mouse_left_held = true;
                        self.input_accumulator.press(crate::engine::sim::CommandButtons::ATTACK);
                        self.input_accumulator.press(crate::engine::sim::CommandButtons::DISMISS_BRIEFING);
                    }
                    self.last_mouse_x = raw.button.x;
                    self.last_mouse_y = raw.button.y;
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_DOWN && raw.button.button == 1 {
                    let (vx, vy) = self.window_to_game(raw.button.x, raw.button.y);
                    if self.layout.console_button_hit(vx, vy, self.welcome_open) {
                        self.binding_wait = None;
                        self.ui_drag = None;
                        self.sub_menu.status_line.clear();
                        self.console_open = !self.console_open;
                        if self.console_open
                            && let Some(sess) = self.game_session.as_mut()
                        {
                            sess.presentation.zoom.enabled = false;
                        }
                        continue;
                    }
                    if self.console_open {
                        continue;
                    }
                    if self.try_start_ui_drag(vx, vy) {
                        continue;
                    }
                    if self.quit_confirm_open {
                        self.handle_quit_confirm_click(vx, vy, loop_state);
                        continue;
                    }
                    if self.welcome_open {
                        let wel = &self.layout.welcome;
                        if vx >= wel.cb_x && vx <= wel.cb_x + wel.cb_w && vy >= wel.cb_y && vy <= wel.cb_y + wel.cb_h {
                            self.welcome_show_next = !self.welcome_show_next;
                            #[cfg(target_os = "emscripten")]
                            {
                                unsafe extern "C" { fn shine_web_set_welcome(show: i32); }
                                shine_web_set_welcome(i32::from(self.welcome_show_next));
                            }
                            if let Err(err) = self.persist_config() {
                                crate::frontend::log_line(&format!(
                                    "ShineNative: failed to save Shine.toml: {err}"
                                ));
                            }
                            continue;
                        }
                        let ok = &wel.ok_btn;
                        if vx >= ok.x && vx <= ok.x + ok.w && vy >= ok.y && vy <= ok.y + ok.h {
                            self.welcome_open = false;
                            continue;
                        }
                        if vx >= wel.x && vx <= wel.x + wel.w && vy >= wel.y && vy <= wel.y + wel.h {
                            continue;
                        }
                    }
                    if let Some(active) = self.selected_button {
                        self.handle_sub_menu_click(active, vx, vy, engine_state);
                    } else if let Some((idx, btn)) = self.layout.buttons.iter().enumerate().find(|(_, b)| {
                        vx >= b.x && vx <= b.x + b.w && vy >= b.y && vy <= b.y + b.h
                    }) {
                        if btn.is_quit {
                            self.quit_confirm_open = true;
                        } else if let Some(target) = self.layout.main_button_targets.get(idx).copied().flatten() {
                            if target == SUB_WINDOW_SAVE_LOAD {
                                self.open_save_load_menu(SaveLoadMode::Load);
                            } else {
                                self.selected_button = Some(target);
                                self.settings_sub = None;
                                self.active_slider = None;
                                self.sub_menu.status_line.clear();
                                if target == 0 {
                                    self.refresh_mission_preview();
                                }
                            }
                        }
                    }
                }
                apply_sdl3_event(&raw, loop_state, &mut engine_state.input_queue);
            }
        }
    }

    /// Converts live SDL key/mouse state and latched event taps into a sequenced
    /// [`crate::engine::sim::PlayerCommand`], keeping client-side arrow turning in the client.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sample_local_command_from_state(
        keys_held: &std::collections::HashSet<u32>,
        controls_settings: &ControlsSettings,
        game_options: &GameOptionsSettings,
        cam_yaw: &mut f32,
        cam_pitch: &mut f32,
        mouse_left_held: bool,
        zoom_enabled: bool,
        input_accumulator: &mut crate::engine::sim::PlayerInputAccumulator,
        dt: f32,
    ) -> crate::engine::sim::PlayerCommand {
        use crate::engine::sim::CommandButtons;

        let turn_speed = 90.0f32 * dt;
        if keys_held.contains(&SDLK_LEFT) {
            *cam_yaw = (*cam_yaw + turn_speed) % 360.0;
        }
        if keys_held.contains(&SDLK_RIGHT) {
            *cam_yaw = (*cam_yaw - turn_speed) % 360.0;
        }
        if keys_held.contains(&SDLK_UP) {
            *cam_pitch = (*cam_pitch - turn_speed).clamp(-89.0, 89.0);
        }
        if keys_held.contains(&SDLK_DOWN) {
            *cam_pitch = (*cam_pitch + turn_speed).clamp(-89.0, 89.0);
        }

        let held_axis = |pos_idx: usize, neg_idx: usize| -> f32 {
            let pos = i32::from(keys_held.contains(&controls_settings.keys[pos_idx]));
            let neg = i32::from(keys_held.contains(&controls_settings.keys[neg_idx]));
            (pos - neg) as f32
        };
        let forward = held_axis(0, 1);
        let side = held_axis(3, 2);
        let jump_held = keys_held.contains(&controls_settings.keys[4]);
        let crouch_held = keys_held.contains(&controls_settings.keys[5])
            || (!controls_settings.keys.contains(&SDLK_LCTRL) && keys_held.contains(&SDLK_LCTRL));
        let up = (i32::from(jump_held) - i32::from(crouch_held)) as f32;

        let shift_held = keys_held.contains(&SDLK_LSHIFT) || keys_held.contains(&SDLK_RSHIFT);
        let sprint = game_options.always_run ^ shift_held;
        let dismiss_held = mouse_left_held
            || keys_held.contains(&SDLK_SPACE)
            || jump_held;
        let mut live_held = CommandButtons::empty();
        if mouse_left_held {
            live_held.insert(CommandButtons::ATTACK);
        }
        if jump_held {
            live_held.insert(CommandButtons::JUMP);
        }
        if crouch_held {
            live_held.insert(CommandButtons::CROUCH);
        }
        if sprint {
            live_held.insert(CommandButtons::SPRINT);
        }
        if dismiss_held {
            live_held.insert(CommandButtons::DISMISS_BRIEFING);
        }
        if zoom_enabled {
            live_held.insert(CommandButtons::ZOOM);
        }

        input_accumulator.sync_held(live_held);
        input_accumulator.set_axes(forward, side, up);
        input_accumulator.set_aim(*cam_yaw, *cam_pitch);
        input_accumulator.consume_tick()
    }
}
