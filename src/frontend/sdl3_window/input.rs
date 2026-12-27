use crate::engine::runtime::{EngineFrameState, MainLoopState};

use super::ffi::*;
use super::gl_textures::*;
use super::settings::*;
use super::*;

impl Sdl3Window {
    pub(super) fn toggle_match_menu(&mut self, menu: &str) {
        let Some(session) = self.game_session.as_ref() else { return };
        if menu == "botcommand" && !is_team_game(&session.task_type) {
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
        self.pause_menu_open = matches!(menu, "pause" | "togglemenu") && !self.pause_menu_open;
        self.selected_button = None;
        self.settings_sub = None;
        self.active_slider = None;
        self.resolution_dropdown_open = false;
        self.bindings_open = false;
        self.sub_menu.status_line.clear();
        self.keys_held.clear();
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
                if self.game_session.as_ref().is_some_and(|s| s.match_result.is_some())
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
                    } else if self.active_map.is_some() && !self.console_open && !self.pause_menu_open {
                        let (dx, dy) = if self.relative_mouse {
                            (raw.motion.xrel, raw.motion.yrel)
                        } else if self.mouse_look_dragging {
                            (raw.motion.x - self.last_mouse_x, raw.motion.y - self.last_mouse_y)
                        } else {
                            (0.0, 0.0)
                        };
                        if dx != 0.0 || dy != 0.0 {
                            let scale = self.game_session.as_ref().filter(|s| s.zoom.enabled)
                                .map_or(1.0, |s| s.zoom.vertical_fov(
                                    self.display_settings.fov as f32, self.zoom_fov, self.width, self.height,
                                ) / 75.0);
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
                    self.keys_held.remove(&raw.key.key);
                } else if raw.r#type == SDL_EVENT_KEY_DOWN {
                    let key = raw.key.key;
                    if let Some(action) = self.binding_wait {
                        if self.quit_confirm_open {
                        if key == SDLK_ESCAPE {
                            self.quit_confirm_open = false;
                        } else if key == SDLK_RETURN {
                            loop_state.quit_requested = true;
                        }
                        continue;
                    }
                    if key == SDLK_ESCAPE {
                            self.binding_wait = None;
                            self.sub_menu.status_line.clear();
                        } else if bindable_key(key) {
                            self.controls_settings.rebind(action, key);
                            self.binding_wait = None;
                            let result = self.persist_config();
                            self.sub_menu.status_line = if result.is_err() { "Could not save controls".into() } else { String::new() };
                        } else {
                            self.sub_menu.status_line = "Use A-Z or Space; Esc cancels".into();
                        }
                        continue;
                    }
                    if key == SDLK_GRAVE || key == SDLK_F1 {
                        if self.chat_prompt.take().is_some() {
                            self.console_input.clear();
                            self.console_cursor = 0;
                        }
                        self.console_open = !self.console_open;
                        self.resolution_dropdown_open = false;
                        self.res_scrollbar_drag = None;
                        self.active_slider = None;
                        self.keys_held.clear();
                        self.mouse_look_dragging = false;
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
                        sess.third_person = !sess.third_person;
                        continue;
                    }
                    if key == SDLK_G && !self.console_open && !self.pause_menu_open
                        && self.game_session.as_ref().is_some_and(|s| s.health > 0)
                    {
                        let msg = self.drop_weapon_command(None);
                        self.push_console_line(msg);
                        continue;
                    }
                    if self.quit_confirm_open {
                        if key == SDLK_ESCAPE {
                            self.quit_confirm_open = false;
                        } else if key == SDLK_RETURN {
                            loop_state.quit_requested = true;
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
                        if key == b't' as u32 && self.game_session.is_some() {
                            self.toggle_match_menu("taunt");
                            continue;
                        }
                        if key == b'r' as u32 && self.game_session.is_some() {
                            self.toggle_match_menu("botcommand");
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
                                        self.sfx.play_player_model_sound(&sess.player_model, "pain100.wav", 0.9);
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
                                let orders = match self.game_session.as_ref().map(|s| s.task_type.as_str()) {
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
                        if let Some(ref mut sess) = self.game_session {
                            if (b'1' as u32..=b'9' as u32).contains(&key) {
                                let idx = (key - b'1' as u32) as usize;
                                let ft = self.active_map.as_ref()
                                    .map_or(0.033, |m| m.view_weapon_frame_time(sess.active_weapon));
                                if request_weapon_switch(sess, idx, ft) {
                                    sess.weapon_bar_highlight_timer = 1.5;
                                }
                            } else if key == b'h' as u32 && sess.medipacks > 0 && sess.health > 0 {
                                sess.medipacks -= 1;
                                crate::frontend::map_view::apply_medipack_tactical_healing(
                                    &mut sess.health,
                                    100,
                                    &mut sess.tactical_organ_damage,
                                    &mut sess.tactical_bleed,
                                    &sess.weapon_rules,
                                );
                                self.sfx.play("items/m_use.wav");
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
                        if key == SDLK_BACKSPACE {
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
                        } else if (0x20..=0x7e).contains(&key) {
                            let shift = (raw.key.r#mod & 0x0003) != 0;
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
                    if let Some(ref mut sess) = self.game_session {
                        if raw.wheel.y != 0.0 {
                            if let Some(cand) = cycle_owned_weapon_with_ammo(
                                &sess.owned_weapons,
                                &sess.ammo,
                                sess.active_weapon,
                                raw.wheel.y > 0.0,
                                &sess.weapon_rules,
                            ) {
                                let ft = self.active_map.as_ref()
                                    .map_or(0.033, |m| m.view_weapon_frame_time(sess.active_weapon));
                                if request_weapon_switch(sess, cand, ft) {
                                    sess.weapon_bar_highlight_timer = 1.5;
                                }
                            }
                        }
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
                        self.mouse_look_dragging = false;
                        if raw.button.button == 1 {
                            self.mouse_left_held = false;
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
                                self.exit_to_menu();
                                engine_state.server_active = false;
                            }
                            2 => {
                                self.selected_button = Some(2);
                                self.settings_sub = None;
                                self.active_slider = None;
                                self.resolution_dropdown_open = false;
                                self.bindings_open = false;
                                self.sub_menu.status_line.clear();
                            }
                            3 => {
                                self.quit_confirm_open = true;
                            }
                            _ => {}
                        }
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_DOWN && self.active_map.is_some() && !self.console_open && !self.pause_menu_open {
                    self.mouse_look_dragging = true;
                    if raw.button.button == 1 {
                        self.mouse_left_held = true;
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
                                unsafe { shine_web_set_welcome(i32::from(self.welcome_show_next)); }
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
                        } else {
                            self.selected_button = Some(idx);
                            self.settings_sub = None;
                            self.active_slider = None;
                            self.sub_menu.status_line.clear();
                            if idx == 0 {
                                self.refresh_mission_preview();
                            }
                        }
                    }
                }
                apply_sdl3_event(&raw, loop_state, &mut engine_state.input_queue);
            }
        }
    }

    fn try_start_ui_drag(&mut self, vx: f32, vy: f32) -> bool {
        let start = |target, x: f32, y: f32| UiDragState {
            target,
            offset_x: x - vx,
            offset_y: y - vy,
        };
        if self.quit_confirm_open {
            let (qx, qy, qw, _) = self.quit_confirm_rect(self.width.max(1) as f32, self.height.max(1) as f32);
            if hit_test_title_bar(vx, vy, qx, qy, qw) {
                self.ui_drag = Some(start(UiDragTarget::QuitConfirm, qx, qy));
                return true;
            }
            return false;
        }
        if self.welcome_open && self.active_map.is_none() {
            let wel = &self.layout.welcome;
            if hit_test_title_bar(vx, vy, wel.x, wel.y, wel.w) {
                self.ui_drag = Some(start(UiDragTarget::Welcome, wel.x, wel.y));
                return true;
            }
            if point_in_rect_inclusive(vx, vy, wel.x, wel.y, wel.w, wel.h) {
                return false;
            }
        }
        if let Some(active) = self.selected_button {
            let idx = active.min(4);
            let (px, py, pw, _) = self.active_sub_window_rect(idx);
            let on_close_x = point_in_rect_inclusive(vx, vy, px + pw - 22.0, py + 2.0, 20.0, 16.0);
            if !on_close_x && hit_test_title_bar(vx, vy, px, py, pw) {
                self.ui_drag = Some(start(UiDragTarget::SubWindow(idx), px, py));
                return true;
            }
            return false;
        }
        if self.active_map.is_some() && self.pause_menu_open {
            let pm = &self.layout.pause_menu;
            if hit_test_title_bar(vx, vy, pm.x, pm.y, pm.w) {
                self.ui_drag = Some(start(UiDragTarget::PauseMenu, pm.x, pm.y));
                return true;
            }
            return false;
        }
        // MainWnd is NOT draggable in OG: UIBuildMainMenu (0x100378f0) calls SetFlags(1),
        // clearing the draggable bit (0x04) at +0x134.
        false
    }

    fn handle_quit_confirm_click(&mut self, vx: f32, vy: f32, loop_state: &mut MainLoopState) {
        let (qx, qy, _, _) = self.quit_confirm_rect(self.width.max(1) as f32, self.height.max(1) as f32);
        if vx >= qx + 96.0 && vx <= qx + 196.0 && vy >= qy + 58.0 && vy <= qy + 80.0 {
            loop_state.quit_requested = true;
        } else if vx >= qx + 244.0 && vx <= qx + 344.0 && vy >= qy + 58.0 && vy <= qy + 80.0 {
            self.quit_confirm_open = false;
        }
    }

    pub(super) fn refresh_mission_preview(&mut self) {
        if let Some(old) = self.mission_preview.take() {
            unsafe {
                glDeleteTextures(1, &old.id);
            }
        }
        if self.sub_menu.single_player_custom_tab && !self.sub_menu.custom_maps.is_empty() {
            let idx = self.sub_menu.selected_custom_map.min(self.sub_menu.custom_maps.len() - 1);
            let pack = &self.sub_menu.custom_maps[idx];
            if let Some(preview_path) = pack.preview_png.as_deref()
                && let Some(tex) = upload_png_file_texture(preview_path)
            {
                self.mission_preview = Some(tex);
                return;
            }
            if let Some(tex_dir) = self.textures_dir.as_deref() {
                let lower_map = pack.map_name.to_ascii_lowercase();
                for cand in [format!("interface/lev{lower_map}"), "interface/nomap".to_string()] {
                    if let Some(tex) = upload_rgba_texture(tex_dir, cand.as_bytes(), false) {
                        self.mission_preview = Some(tex);
                        return;
                    }
                }
            }
            return;
        }
        let Some(tex_dir) = self.textures_dir.as_deref() else { return };
        let Some(mission) = self.sub_menu.missions.get(self.sub_menu.selected_mission) else { return };
        let mut candidates = Vec::new();
        let lower_map = String::from_utf8_lossy(&mission.map).to_ascii_lowercase();
        candidates.push(format!("interface/lev{lower_map}"));
        if lower_map == "dem_dom" {
            candidates.push("interface/levdem".to_string());
        } else if lower_map == "tmm_ctf" || lower_map == "tmm_dom" {
            candidates.push("interface/levtmm".to_string());
        } else if lower_map == "run_ctf" {
            candidates.push("interface/levblade".to_string());
        }
        candidates.push("interface/nomap".to_string());
        for cand in candidates {
            if let Some(tex) = upload_rgba_texture(tex_dir, cand.as_bytes(), false) {
                self.mission_preview = Some(tex);
                return;
            }
        }
    }

    pub(super) fn update_dimensions(&mut self, (width, height): (i32, i32), engine_state: &mut EngineFrameState) {
        self.width = width;
        self.height = height;
        engine_state.display_mode.width = width;
        engine_state.display_mode.height = height;
        self.layout.console_button.y = (height - 51).max(0) as f32;
    }

    pub(super) fn apply_resolution(&mut self, width: i32, height: i32, engine_state: &mut EngineFrameState) {
        let auto = (width, height) == (0, 0);
        let ok = unsafe {
            if self.sub_menu.fullscreen {
                if auto {
                    SDL_SetWindowFullscreenMode(self.window, std::ptr::null())
                } else {
                    apply_fullscreen_display_mode(self.window, width, height);
                    true
                }
            } else if auto {
                SDL_SetWindowResizable(self.window, true);
                #[cfg(not(target_os = "emscripten"))]
                {
                    SDL_MaximizeWindow(self.window)
                }
                #[cfg(target_os = "emscripten")]
                {
                    unsafe extern "C" { fn shine_web_resize(); }
                    shine_web_resize();
                    true
                }
            } else {
                #[cfg(not(target_os = "emscripten"))]
                if self.auto_resolution {
                    SDL_RestoreWindow(self.window);
                    SDL_SyncWindow(self.window);
                }
                SDL_SetWindowSize(self.window, width, height)
            }
        };
        if !ok {
            self.sub_menu.status_line = "Could not change resolution".into();
            return;
        }
        unsafe { SDL_SetWindowResizable(self.window, auto); }
        self.auto_resolution = auto;
        let size = if auto { auto_size(self.window, (self.width, self.height)) } else { (width, height) };
        self.update_dimensions(size, engine_state);
        let _ = self.persist_config();
    }

    pub(super) fn update_display_slider_from_x(&mut self, slider: ActiveSlider, mouse_x: f32) {
        let (px, _, _, _) = self.active_sub_window_rect(2);
        let (track_x, track_w) = if slider == ActiveSlider::Crosshair {
            (
                px + PLAYER_CROSSHAIR_SLIDER_RECT.0 + PLAYER_CROSSHAIR_TRACK_OFFSET_X,
                PLAYER_CROSSHAIR_TRACK_W,
            )
        } else {
            (
                px + DISPLAY_SLIDER_ROW_X + DISPLAY_SLIDER_TRACK_OFFSET_X,
                DISPLAY_SLIDER_TRACK_W,
            )
        };
        let (min, max) = slider.range();
        let value = slider_value_from_x(mouse_x, track_x, track_w, min, max);
        match slider {
            ActiveSlider::Fov => self.display_settings.fov = value,
            ActiveSlider::Brightness => self.display_settings.brightness = value,
            ActiveSlider::Music => {
                self.audio_settings.music = value as u8;
                self.music.set_volume(self.audio_settings.effective_music());
            }
            ActiveSlider::Effects => {
                self.audio_settings.effects = value as u8;
                self.sfx.set_volume(self.audio_settings.effective(self.audio_settings.effects));
            }
            ActiveSlider::Crosshair => {
                self.player_setup.crosshair_type = value as u8;
            }
        }
    }

    pub(super) fn handle_sub_menu_click(
        &mut self,
        active: usize,
        vx: f32,
        vy: f32,
        engine_state: &mut EngineFrameState,
    ) {
        let (px, py, pw, panel_h) = self.active_sub_window_rect(active);
        // Close [X] button in top-right of sub-menu title bar
        if vx >= px + pw - 22.0 && vx <= px + pw - 2.0 && vy >= py + 2.0 && vy <= py + 18.0 {
            if active == 2 && self.settings_sub.is_some() {
                if self.bindings_open {
                    self.bindings_open = false;
                    self.binding_wait = None;
                } else {
                    self.settings_sub = None;
                }
                self.active_slider = None;
            } else {
                self.selected_button = None;
            }
            self.sub_menu.status_line.clear();
            return;
        }
        match active {
            0 => {
                // Single Player ([SGWnd]): Previous, Next, Tabs, Custom List, Bot Skill ([GLRB]), Start ([SGSB]), Close
                let sp = &self.layout.single_player;
                let hit = |b: &MenuButton| vx >= b.x && vx <= b.x + b.w && vy >= b.y && vy <= b.y + b.h;
                let has_custom = !self.sub_menu.custom_maps.is_empty();
                let custom_tab = has_custom && self.sub_menu.single_player_custom_tab;

                if has_custom {
                    let tab_y = sp.prev_btn.y;
                    let camp_x = sp.prev_btn.x + 325.0;
                    let cust_x = camp_x + 125.0;
                    let camp_w = 120.0;
                    let cust_w = (sp.desc_x + sp.desc_w - cust_x).max(110.0);
                    if vy >= tab_y && vy <= tab_y + 21.0 {
                        if vx >= camp_x && vx <= camp_x + camp_w {
                            if self.sub_menu.single_player_custom_tab {
                                self.sub_menu.single_player_custom_tab = false;
                                self.refresh_mission_preview();
                                self.sub_menu.status_line.clear();
                            }
                            return;
                        }
                        if vx >= cust_x && vx <= cust_x + cust_w {
                            if !self.sub_menu.single_player_custom_tab {
                                self.sub_menu.single_player_custom_tab = true;
                                self.refresh_mission_preview();
                                self.sub_menu.status_line.clear();
                            }
                            return;
                        }
                    }
                }

                if custom_tab {
                    let count = self.sub_menu.custom_maps.len();
                    let desc_h = ((sp.prev_btn.y - 10.0) - sp.desc_y).max(185.0);
                    let row_h = 20.0f32;
                    let visible = ((desc_h - 8.0) / row_h).floor().max(1.0) as usize;
                    let has_scroll = count > visible;
                    let max_scroll = count.saturating_sub(visible);
                    let keep_visible = |sel: usize, scroll: &mut usize| {
                        if sel < *scroll {
                            *scroll = sel;
                        } else if sel >= *scroll + visible {
                            *scroll = (sel + 1 - visible).min(max_scroll);
                        }
                    };
                    if hit(&sp.prev_btn) && count > 0 {
                        self.sub_menu.selected_custom_map = (self.sub_menu.selected_custom_map + count - 1) % count;
                        keep_visible(self.sub_menu.selected_custom_map, &mut self.sub_menu.custom_map_scroll);
                        self.refresh_mission_preview();
                        self.sub_menu.status_line.clear();
                    } else if hit(&sp.next_btn) && count > 0 {
                        self.sub_menu.selected_custom_map = (self.sub_menu.selected_custom_map + 1) % count;
                        keep_visible(self.sub_menu.selected_custom_map, &mut self.sub_menu.custom_map_scroll);
                        self.refresh_mission_preview();
                        self.sub_menu.status_line.clear();
                    } else if hit(&sp.close_btn) {
                        self.selected_button = None;
                        self.sub_menu.status_line.clear();
                    } else if hit(&sp.start_btn) && count > 0 {
                        let sel = self.sub_menu.selected_custom_map.min(count - 1);
                        let map_id = self.sub_menu.custom_maps[sel].id.clone();
                        let cmd = format!("map {map_id}\n");
                        engine_state.command_buffer.extend_from_slice(cmd.as_bytes());
                        self.load_custom_map(sel, engine_state);
                    } else if has_scroll
                        && vx >= sp.desc_x + sp.desc_w - 22.0
                        && vx <= sp.desc_x + sp.desc_w - 4.0
                        && vy >= sp.desc_y + 4.0
                        && vy <= sp.desc_y + desc_h - 4.0
                    {
                        if vy <= sp.desc_y + 22.0 {
                            self.sub_menu.custom_map_scroll = self.sub_menu.custom_map_scroll.saturating_sub(1);
                        } else if vy >= sp.desc_y + desc_h - 24.0 {
                            self.sub_menu.custom_map_scroll = (self.sub_menu.custom_map_scroll + 1).min(max_scroll);
                        }
                    } else if vx >= sp.desc_x + 6.0
                        && vx <= sp.desc_x + sp.desc_w - if has_scroll { 24.0 } else { 6.0 }
                        && vy >= sp.desc_y + 4.0
                        && vy <= sp.desc_y + 4.0 + visible as f32 * row_h
                    {
                        let row = ((vy - (sp.desc_y + 4.0)) / row_h) as usize;
                        let target = self.sub_menu.custom_map_scroll.min(max_scroll) + row;
                        if target < count {
                            self.sub_menu.selected_custom_map = target;
                            self.refresh_mission_preview();
                            self.sub_menu.status_line.clear();
                        }
                    } else {
                        for skill_idx in 0..4usize {
                            let ry = sp.skill_y + skill_idx as f32 * 18.0;
                            if vx >= sp.skill_x && vx <= sp.skill_x + sp.skill_w && vy >= ry && vy <= ry + 16.0 {
                                self.sub_menu.bot_skill = skill_idx;
                                break;
                            }
                        }
                    }
                    return;
                }

                let count = self.sub_menu.missions.len();
                if hit(&sp.prev_btn) && count > 0 {
                    self.sub_menu.selected_mission = (self.sub_menu.selected_mission + count - 1) % count;
                    self.refresh_mission_preview();
                    self.sub_menu.status_line.clear();
                } else if hit(&sp.next_btn) && count > 0 {
                    self.sub_menu.selected_mission = (self.sub_menu.selected_mission + 1) % count;
                    self.refresh_mission_preview();
                    self.sub_menu.status_line.clear();
                } else if hit(&sp.close_btn) {
                    self.selected_button = None;
                    self.sub_menu.status_line.clear();
                } else if hit(&sp.start_btn) {
                    if let Some(m) = self.sub_menu.missions.get(self.sub_menu.selected_mission) {
                        let map_name = String::from_utf8_lossy(&m.map).into_owned();
                        let cmd = format!("map {map_name}\n");
                        engine_state.command_buffer.extend_from_slice(cmd.as_bytes());
                        self.load_map(&map_name, Some(self.sub_menu.selected_mission), engine_state);
                    }
                } else {
                    for skill_idx in 0..4usize {
                        let ry = sp.skill_y + skill_idx as f32 * 18.0;
                        if vx >= sp.skill_x && vx <= sp.skill_x + sp.skill_w && vy >= ry && vy <= ry + 16.0 {
                            self.sub_menu.bot_skill = skill_idx;
                            break;
                        }
                    }
                }
            }
            1 => {
                // Multiplayer Host / Join buttons ([MGWnd])
                if vx >= px + 12.0 && vx <= px + 180.0 && vy >= py + 100.0 && vy <= py + 124.0 {
                    engine_state.command_buffer.extend_from_slice(b"listen 1\n");
                    self.sub_menu.status_line = "Queued: listen 1 (Host)".to_string();
                } else if vx >= px + 196.0 && vx <= px + 364.0 && vy >= py + 100.0 && vy <= py + 124.0 {
                    self.sub_menu.status_line = "LAN/Master browser ready".to_string();
                }
            }
            2 => {
                // Settings ([SetWnd]): 7 OG category buttons or active category panel
                if let Some(cat) = self.settings_sub {
                    if cat == 2 && self.resolution_dropdown_open {
                        let total = self.available_resolutions.len();
                        let visible = total.min(RES_DROPDOWN_MAX_VISIBLE);
                        let max_scroll = total.saturating_sub(visible);
                        let scroll = self.resolution_dropdown_scroll.min(max_scroll);
                        if let Some((sb_x, sb_y, sb_w, sb_h, thumb_y, thumb_h)) =
                            resolution_dropdown_scrollbar_rect(px, py, total, scroll)
                            && vx >= sb_x && vx <= sb_x + sb_w
                            && vy >= sb_y && vy <= sb_y + sb_h
                        {
                            if vy >= thumb_y && vy <= thumb_y + thumb_h {
                                self.res_scrollbar_drag = Some(vy - thumb_y);
                            } else {
                                let grab = thumb_h * 0.5;
                                self.resolution_dropdown_scroll = resolution_dropdown_scroll_from_y(
                                    vy - grab,
                                    sb_y,
                                    sb_h,
                                    thumb_h,
                                    total,
                                    visible,
                                );
                                self.res_scrollbar_drag = Some(grab);
                            }
                            return;
                        }
                        if let Some(idx) = resolution_dropdown_hit(vx, vy, px, py, total, scroll) {
                            let (width, height) = self.available_resolutions[idx];
                            self.sub_menu.status_line.clear();
                            self.apply_resolution(width, height, engine_state);
                        }
                        self.resolution_dropdown_open = false;
                        self.res_scrollbar_drag = None;
                        return;
                    }
                    if cat == 2 {
                        // Right pane: advanced graphics toggles & quality choices (always visible)
                        let adv_layout = self.adv_graphics_layout();
                        let rx = vx - (px + DISPLAY_ADV_X);
                        let ry = vy - py;
                        if (42.0..222.0).contains(&ry) {
                            let row = ((ry - 42.0) / 20.0) as usize;
                            let row_y = ry - (42.0 + row as f32 * 20.0);
                            if row < 9 && row_y <= 16.0 {
                                let left_yes = (adv_layout.left_yes_x..=adv_layout.left_yes_x + adv_layout.yes_hit_w).contains(&rx);
                                let left_no = (adv_layout.left_no_x..=adv_layout.left_no_x + adv_layout.no_hit_w).contains(&rx);
                                let right_yes = (adv_layout.right_yes_x..=adv_layout.right_yes_x + adv_layout.yes_hit_w).contains(&rx);
                                let right_no = (adv_layout.right_no_x..=adv_layout.right_no_x + adv_layout.no_hit_w).contains(&rx);
                                let mut changed = false;
                                if left_yes || left_no {
                                    let val = left_yes;
                                    match row {
                                        0 => { self.advanced_graphics.sky_texture = val; changed = true; }
                                        1 => { self.advanced_graphics.coronas = val; changed = true; }
                                        2 => { self.advanced_graphics.portals = val; changed = true; }
                                        3 => { self.advanced_graphics.tex_procedures = val; changed = true; }
                                        4 => { self.advanced_graphics.detail_textures = val; changed = true; }
                                        5 => { self.advanced_graphics.model_lighting = val; changed = true; }
                                        6 => {
                                            self.advanced_graphics.compressed_textures = val;
                                            self.reload_active_map_textures(true, true);
                                            changed = true;
                                        }
                                        7 => {
                                            self.advanced_graphics.anisotropic_filtering = val;
                                            if let Some(map) = &self.active_map {
                                                map.set_texture_filter_options(
                                                    self.display_settings.linear_filter,
                                                    self.advanced_graphics.mip_mapping,
                                                    self.advanced_graphics.trilinear_filter,
                                                    val,
                                                );
                                            }
                                            changed = true;
                                        }
                                        8 => { self.advanced_graphics.trees = val; changed = true; }
                                        _ => {}
                                    }
                                } else if right_yes || right_no {
                                    let val = right_yes;
                                    match row {
                                        0 => { self.advanced_graphics.lens_flares = val; changed = true; }
                                        1 => { self.advanced_graphics.bump_mapping = val; changed = true; }
                                        2 => { self.advanced_graphics.light_styles = val; changed = true; }
                                        3 => { self.advanced_graphics.show_fog = val; changed = true; }
                                        4 => { self.advanced_graphics.dynamic_lights = val; changed = true; }
                                        5 => {
                                            self.advanced_graphics.mip_mapping = val;
                                            if let Some(map) = &self.active_map {
                                                map.set_texture_filter_options(
                                                    self.display_settings.linear_filter,
                                                    val,
                                                    self.advanced_graphics.trilinear_filter,
                                                    self.advanced_graphics.anisotropic_filtering,
                                                );
                                            }
                                            changed = true;
                                        }
                                        6 => { self.advanced_graphics.enhanced_shadows = val; changed = true; }
                                        7 => { self.advanced_graphics.particles = val; changed = true; }
                                        8 => { self.advanced_graphics.hw_lights = val; changed = true; }
                                        _ => {}
                                    }
                                }
                                if changed {
                                    self.sub_menu.status_line.clear();
                                    let result = self.persist_config();
                                    if result.is_err() {
                                        self.sub_menu.status_line = "Could not save advanced graphics".into();
                                    }
                                    return;
                                }
                            }
                        } else if (230.0..350.0).contains(&ry) {
                            let row = ((ry - 230.0) / 20.0) as usize;
                            let row_y = ry - (230.0 + row as f32 * 20.0);
                            if row < 6 && row_y <= 16.0 {
                                let qx = adv_layout.quality_opt_x;
                                let qs = adv_layout.quality_opt_step;
                                let hit_w = (qs - 4.0).max(40.0);
                                let high = (qx..=qx + hit_w).contains(&rx);
                                let low = (qx + qs..=qx + qs + hit_w).contains(&rx);
                                let third = (qx + 2.0 * qs..=qx + 2.0 * qs + hit_w).contains(&rx);
                                let fourth = (qx + 3.0 * qs..=qx + 3.0 * qs + hit_w).contains(&rx);
                                let mut saved = false;
                                match row {
                                    0 if high || low => {
                                        self.advanced_graphics.mipmap_quality_high = high;
                                        self.reload_active_map_textures(true, true);
                                        saved = true;
                                    }
                                    1 if high || low => {
                                        self.advanced_graphics.texture_quality_high = high;
                                        self.reload_active_map_textures(true, false);
                                        saved = true;
                                    }
                                    2 if high || low => {
                                        self.advanced_graphics.trilinear_filter = high;
                                        if let Some(map) = &self.active_map {
                                            map.set_texture_filter_options(
                                                self.display_settings.linear_filter,
                                                self.advanced_graphics.mip_mapping,
                                                high,
                                                self.advanced_graphics.anisotropic_filtering,
                                            );
                                        }
                                        saved = true;
                                    }
                                    3 if high || low || third || fourth => {
                                        let detail = if high { 3 } else if low { 0 } else if third { 1 } else { 2 };
                                        self.advanced_graphics.world_detail = detail;
                                        if let Some(map) = &mut self.active_map {
                                            map.set_world_detail(detail);
                                        }
                                        saved = true;
                                    }
                                    4 if high || low => {
                                        self.advanced_graphics.fog_quality_high = high;
                                        saved = true;
                                    }
                                    5 if high || low => {
                                        self.advanced_graphics.sky_quality_high = high;
                                        self.reload_active_map_textures(false, true);
                                        saved = true;
                                    }
                                    _ => {}
                                }
                                if saved {
                                    self.sub_menu.status_line.clear();
                                    let result = self.persist_config();
                                    if result.is_err() {
                                        self.sub_menu.status_line = "Could not save advanced graphics".into();
                                    }
                                    return;
                                }
                            }
                        }
                    }
                    if cat == 3 {
                        let rx = vx - px;
                        let ry = vy - py;
                        if (28.0..288.0).contains(&ry) {
                            let row = ((ry - 28.0) / 20.0) as usize;
                            let row_y = ry - (28.0 + row as f32 * 20.0);
                            let yes = (232.0..=284.0).contains(&rx);
                            let no = (292.0..=344.0).contains(&rx);
                            if row < 13 && row_y <= 16.0 && (yes || no) {
                                let val = yes;
                                let changed = match row {
                                    0 => { self.game_options.target_id = val; true }
                                    1 => { self.game_options.bullet_marks = val; true }
                                    2 => { self.game_options.show_fps = val; true }
                                    3 => { self.game_options.always_run = val; true }
                                    4 => { self.game_options.show_blood = val; true }
                                    5 => { self.game_options.simple_items = val; true }
                                    6 => { self.game_options.show_weapon = val; true }
                                    7 => { self.game_options.shell_ejection = val; true }
                                    8 => { self.game_options.gibs = val; true }
                                    9 => { self.game_options.water_splashes = val; true }
                                    10 => { self.game_options.show_shadows = val; true }
                                    11 => { self.game_options.smoke_trails = val; true }
                                    12 => { self.game_options.auto_switch_weapon = val; true }
                                    _ => false,
                                };
                                if changed {
                                    self.sub_menu.status_line.clear();
                                    let result = self.persist_config();
                                    if result.is_err() {
                                        self.sub_menu.status_line = "Could not save game options".into();
                                    }
                                    return;
                                }
                            }
                        }
                    }
                    if cat == 4 {
                        let rx = vx - px;
                        let ry = vy - py;
                        let in_rect = |r: (f32, f32, f32, f32)| -> bool {
                            rx >= r.0 && rx <= r.0 + r.2 && ry >= r.1 && ry <= r.1 + r.3
                        };
                        if in_rect(PLAYER_LANG_RECT) {
                            let langs = &self.sub_menu.available_languages;
                            if !langs.is_empty() {
                                let cur = langs.iter().position(|l| l.eq_ignore_ascii_case(&self.sub_menu.language)).unwrap_or(0);
                                let next = (cur + 1) % langs.len();
                                self.sub_menu.language = langs[next].clone();
                                let _ = self.persist_config();
                                self.sub_menu.localization = super::settings::LocalizationTable::load(&self.sub_menu.language);
                                self.sub_menu.credits = super::settings::parse_credits_ini(
                                    &super::settings::read_localized_bin_file("credits.ini", &self.sub_menu.language),
                                );
                                self.sfx.set_language(&self.sub_menu.language);
                                self.layout = super::settings::load_menu_layout_for_language(
                                    self.height,
                                    &self.sub_menu.language,
                                    &self.sub_menu.localization,
                                );
                            }
                            self.sub_menu.status_line = format!("Language: {}", self.sub_menu.language);
                            return;
                        }
                        if in_rect(PLAYER_NAME_RECT) {
                            self.player_name_editing = !self.player_name_editing;
                            if !self.player_name_editing {
                                if self.player_setup.name.trim().is_empty() {
                                    self.player_setup.name = "Player".to_string();
                                }
                                self.persist_player_setup();
                            }
                            self.sub_menu.status_line.clear();
                            return;
                        }
                        if in_rect(PLAYER_MODEL_RECT) && !self.skins.is_empty() {
                            let models = unique_player_models(&self.skins);
                            if !models.is_empty() {
                                let next = rx >= PLAYER_MODEL_RECT.0 + PLAYER_MODEL_RECT.2 * 0.5;
                                let cur = models
                                    .iter()
                                    .position(|m| m.eq_ignore_ascii_case(&self.player_setup.model))
                                    .unwrap_or(0);
                                let idx = if next {
                                    (cur + 1) % models.len()
                                } else {
                                    (cur + models.len() - 1) % models.len()
                                };
                                let model = models[idx].clone();
                                let colors = skin_colors_for_model(&self.skins, &model);
                                let color = colors.first().copied().unwrap_or(0);
                                self.apply_player_skin(model, color);
                            }
                            self.sub_menu.status_line.clear();
                            return;
                        }
                        if in_rect(PLAYER_COLOR_RECT) && !self.skins.is_empty() {
                            let colors = skin_colors_for_model(&self.skins, &self.player_setup.model);
                            if !colors.is_empty() {
                                let gap = 4.0;
                                let btn_w = ((PLAYER_COLOR_RECT.2 - gap * (colors.len() as f32 - 1.0)) / colors.len() as f32).max(16.0);
                                for (ci, &col_val) in colors.iter().enumerate() {
                                    let bx = PLAYER_COLOR_RECT.0 + ci as f32 * (btn_w + gap);
                                    if rx >= bx && rx <= bx + btn_w {
                                        let model = self.player_setup.model.clone();
                                        self.apply_player_skin(model, col_val);
                                        self.sub_menu.status_line.clear();
                                        return;
                                    }
                                }
                            }
                            return;
                        }
                        if in_rect(PLAYER_CROSSHAIR_SLIDER_RECT) {
                            self.active_slider = Some(ActiveSlider::Crosshair);
                            self.update_display_slider_from_x(ActiveSlider::Crosshair, vx);
                            self.sub_menu.status_line.clear();
                            return;
                        }
                        if in_rect(PLAYER_OK_BTN_RECT) {
                            if self.player_name_editing {
                                self.player_name_editing = false;
                            }
                            if self.player_setup.name.trim().is_empty() {
                                self.player_setup.name = "Player".to_string();
                            }
                            self.persist_player_setup();
                            self.settings_sub = None;
                            self.active_slider = None;
                            self.sub_menu.status_line.clear();
                            return;
                        }
                    }
                    if cat == 2 && let Some((row, _next)) = display_row(vx - px, vy - py) {
                        self.sub_menu.status_line.clear();
                        match row {
                            0 => {
                                let fullscreen = !self.sub_menu.fullscreen;
                                if fullscreen && !self.auto_resolution {
                                    unsafe { apply_fullscreen_display_mode(self.window, self.width, self.height) };
                                }
                                if unsafe { SDL_SetWindowFullscreen(self.window, fullscreen) } {
                                    unsafe { let _ = SDL_SyncWindow(self.window); }
                                    if !fullscreen && !self.auto_resolution {
                                        unsafe { let _ = SDL_SetWindowSize(self.window, self.width, self.height); }
                                    }
                                    self.sub_menu.fullscreen = fullscreen;
                                    engine_state.display_mode.fullscreen = fullscreen;
                                    if self.auto_resolution {
                                        self.apply_resolution(0, 0, engine_state);
                                    }
                                    let _ = self.persist_config();
                                } else {
                                    self.sub_menu.status_line = "Could not change fullscreen".into();
                                }
                            }
                            1 => {
                                self.resolution_dropdown_open = !self.resolution_dropdown_open;
                                if self.resolution_dropdown_open {
                                    let total = self.available_resolutions.len();
                                    let visible = total.min(RES_DROPDOWN_MAX_VISIBLE);
                                    let max_scroll = total.saturating_sub(visible);
                                    let cur = self.available_resolutions.iter().position(|&m| m == self.resolution_preference()).unwrap_or(0);
                                    self.resolution_dropdown_scroll = cur.saturating_sub(visible / 2).min(max_scroll);
                                }
                            }
                            2 => {
                                let enabled = !self.display_settings.vsync;
                                if unsafe { SDL_GL_SetSwapInterval(i32::from(enabled)) } {
                                    self.display_settings.vsync = enabled;
                                } else {
                                    self.sub_menu.status_line = "VSync change not supported".into();
                                }
                            }
                            3 => {
                                self.display_settings.linear_filter = !self.display_settings.linear_filter;
                                if let Some(map) = &self.active_map {
                                    map.set_texture_filter_options(
                                        self.display_settings.linear_filter,
                                        self.advanced_graphics.mip_mapping,
                                        self.advanced_graphics.trilinear_filter,
                                        self.advanced_graphics.anisotropic_filtering,
                                    );
                                }
                            }
                            4 => self.display_settings.lightmaps = !self.display_settings.lightmaps,
                            5 => {
                                self.active_slider = Some(ActiveSlider::Fov);
                                self.update_display_slider_from_x(ActiveSlider::Fov, vx);
                            }
                            6 => {
                                self.active_slider = Some(ActiveSlider::Brightness);
                                self.update_display_slider_from_x(ActiveSlider::Brightness, vx);
                            }
                            7 => {
                                #[cfg(target_os = "emscripten")]
                                {
                                    self.sub_menu.status_line = "WebGL 2.0 is required in browser".into();
                                }
                                #[cfg(not(target_os = "emscripten"))]
                                {
                                    use crate::frontend::gl_backend::GlBackendKind;
                                    self.display_settings.gl_backend = match self.display_settings.gl_backend {
                                        GlBackendKind::Legacy => GlBackendKind::Modern,
                                        GlBackendKind::Modern => GlBackendKind::Legacy,
                                    };
                                    let save_result = self.persist_config();
                                    if save_result.is_err() {
                                        self.sub_menu.status_line = "Could not save display settings".into();
                                    } else if self.display_settings.gl_backend != crate::frontend::gl_backend::active_backend() {
                                        self.sub_menu.status_line = "Restart required to apply renderer".into();
                                    } else {
                                        self.sub_menu.status_line = "Matches active renderer".into();
                                    }
                                }
                            }
                            _ => unreachable!(),
                        }
                        if (2..=4).contains(&row) && self.sub_menu.status_line.is_empty() {
                            if self.persist_config().is_err() {
                                self.sub_menu.status_line = "Could not save display settings".into();
                            }
                        }
                    } else if cat == 0 && self.bindings_open && let Some((row, _)) = display_row(vx - px, vy - py) && row < 6 {
                        self.binding_wait = Some(row);
                        self.sub_menu.status_line = "Press A-Z or Space; Esc cancels".into();
                    } else if cat == 0 && !self.bindings_open && vx >= px + 12.0 && vx <= px + 248.0
                        && vy >= py + 144.0 && vy <= py + 168.0 {
                        self.bindings_open = true;
                        self.sub_menu.status_line.clear();
                    } else if cat == 0 && !self.bindings_open && let Some((row, next)) = audio_row(vx - px, vy - py) {
                        match row {
                            0 => self.controls_settings.sensitivity = if next {
                                self.controls_settings.sensitivity.saturating_add(25).min(300)
                            } else { self.controls_settings.sensitivity.saturating_sub(25).max(25) },
                            1 => self.controls_settings.invert_y = !self.controls_settings.invert_y,
                            2 => self.controls_settings.capture_mouse = !self.controls_settings.capture_mouse,
                            _ => unreachable!(),
                        }
                        self.sub_menu.status_line.clear();
                        let result = self.persist_config();
                        if result.is_err() { self.sub_menu.status_line = "Could not save controls".into(); }
                    } else if cat == 1 && let Some((row, _next)) = sound_settings_row(vx - px, vy - py) {
                        self.sub_menu.status_line.clear();
                        match row {
                            0 => {
                                self.active_slider = Some(ActiveSlider::Music);
                                self.update_display_slider_from_x(ActiveSlider::Music, vx);
                            }
                            1 => {
                                self.active_slider = Some(ActiveSlider::Effects);
                                self.update_display_slider_from_x(ActiveSlider::Effects, vx);
                            }
                            2 => self.audio_settings.muted = !self.audio_settings.muted,
                            3 => self.audio_settings.sound_3d = !self.audio_settings.sound_3d,
                            4 => self.audio_settings.reverse_stereo = !self.audio_settings.reverse_stereo,
                            5 => self.audio_settings.cd_audio = !self.audio_settings.cd_audio,
                            _ => unreachable!(),
                        }
                        self.music.set_volume(self.audio_settings.effective_music());
                        self.sfx.set_volume(self.audio_settings.effective(self.audio_settings.effects));
                        self.sfx.sound_3d = self.audio_settings.sound_3d;
                        self.sfx.reverse_stereo = self.audio_settings.reverse_stereo;
                        if row >= 2 {
                            if self.persist_config().is_err() { self.sub_menu.status_line = "Could not save audio settings".into(); }
                        }
                    } else if vx >= px + SETTINGS_BACK_BTN_X && vx <= px + SETTINGS_BACK_BTN_X + SETTINGS_BACK_BTN_W && vy >= py + panel_h - SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM && vy <= py + panel_h - SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM + SETTINGS_BACK_BTN_H {
                        if cat == 0 && self.bindings_open {
                            self.bindings_open = false;
                            self.binding_wait = None;
                        } else {
                            self.settings_sub = None;
                        }
                        self.active_slider = None;
                        self.resolution_dropdown_open = false;
                        self.sub_menu.status_line.clear();
                    }
                } else if let Some((cat_idx, _)) = self
                    .layout
                    .settings_buttons
                    .iter()
                    .enumerate()
                    .find(|(_, b)| vx >= b.x && vx <= b.x + b.w && vy >= b.y && vy <= b.y + b.h)
                {
                    self.settings_sub = Some(cat_idx);
                    self.active_slider = None;
                    self.resolution_dropdown_open = false;
                    self.res_scrollbar_drag = None;
                    if cat_idx == 4 {
                        self.refresh_player_preview();
                    }
                    self.sub_menu.status_line.clear();
                }
            }
            3 => {
                // Demos ([DMWnd]: UIBuildDemoWindow 0x10030cb0, UIOnDemoPlayClicked 0x10030be0, UIOnDemoDeleteClicked 0x10030c60)
                let visible = 9usize;
                let max_scroll = self.sub_menu.demos.len().saturating_sub(visible);
                let scroll = self.sub_menu.demo_scroll.min(max_scroll);
                if self.sub_menu.demos.len() > visible {
                    let sb_x = px + pw - 32.0;
                    if vx >= sb_x && vx <= px + pw - 12.0 {
                        if vy >= py + 32.0 && vy <= py + 52.0 {
                            self.sub_menu.demo_scroll = scroll.saturating_sub(1);
                            return;
                        }
                        if vy >= py + 32.0 + (visible as f32 - 1.0) * 22.0 && vy <= py + 32.0 + visible as f32 * 22.0 {
                            self.sub_menu.demo_scroll = (scroll + 1).min(max_scroll);
                            return;
                        }
                    }
                }
                let list_right = if self.sub_menu.demos.len() > visible { px + pw - 36.0 } else { px + pw - 12.0 };
                for row in 0..visible {
                    let i = scroll + row;
                    if i >= self.sub_menu.demos.len() { break; }
                    let ry = py + 32.0 + row as f32 * 22.0;
                    if vx >= px + 12.0 && vx <= list_right && vy >= ry && vy <= ry + 20.0 {
                        self.sub_menu.selected_demo = i;
                        self.sub_menu.status_line.clear();
                        return;
                    }
                }
                let ph = panel_h;
                let td_y = py + ph - 52.0;
                if vx >= px + 14.0 && vx <= px + 140.0 && vy >= td_y && vy <= td_y + 18.0 {
                    self.sub_menu.demo_timedemo = !self.sub_menu.demo_timedemo;
                    return;
                }
                let btn_y = py + ph - 28.0;
                if vy >= btn_y && vy <= btn_y + 22.0 {
                    if vx >= px + 14.0 && vx <= px + 104.0 {
                        if let Some(d) = self.sub_menu.demos.get(self.sub_menu.selected_demo).cloned() {
                            if let Some(demos_dir) = find_data_subdir("Demos") {
                                let path = demos_dir.join(&d);
                                self.start_demo(&path);
                                if self.sub_menu.demo_timedemo && self.demo_player.is_some() {
                                    self.demo_timedemo = Some((Instant::now(), 0));
                                }
                            } else {
                                self.sub_menu.status_line = "Data/Demos directory not found".into();
                            }
                        }
                    } else if vx >= px + 114.0 && vx <= px + 204.0
                        && let Some(d) = self.sub_menu.demos.get(self.sub_menu.selected_demo).cloned()
                    {
                        if let Some(demos_dir) = find_data_subdir("Demos") {
                            let path = demos_dir.join(&d);
                            match std::fs::remove_file(&path) {
                                Ok(()) => {
                                    self.sub_menu.demos = scan_extension(Some(demos_dir), ".sdm");
                                    if !self.sub_menu.demos.is_empty() {
                                        self.sub_menu.selected_demo = self.sub_menu.selected_demo.min(self.sub_menu.demos.len() - 1);
                                    } else {
                                        self.sub_menu.selected_demo = 0;
                                    }
                                    self.sub_menu.status_line = format!("Deleted {d}");
                                }
                                Err(e) => self.sub_menu.status_line = format!("Delete failed: {e}"),
                            }
                        } else {
                            self.sub_menu.status_line = "Data/Demos directory not found".into();
                        }
                    }
                }
            }
            4 => {
                // Profiles / About ([AboutWnd])
                for (i, prof) in self.sub_menu.profiles.iter().enumerate().take(4) {
                    let ry = py + 32.0 + i as f32 * 22.0;
                    if vx >= px + 12.0 && vx <= px + pw - 12.0 && vy >= ry && vy <= ry + 20.0 {
                        self.sub_menu.active_profile = prof.clone();
                        self.sub_menu.status_line = format!("Active profile: {prof}");
                        break;
                    }
                }
            }
            _ => {}
        }
    }

}
