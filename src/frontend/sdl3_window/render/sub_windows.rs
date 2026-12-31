//! Sub-window UI rendering and modal quit confirmation dialog.

use super::pulses::Control;
use super::super::ffi::*;
use super::super::gl_textures::*;
use super::super::session::*;
use super::super::settings::*;
use super::super::*;

impl Sdl3Window {
    pub(super) unsafe fn draw_sub_window_ui(&self, idx: usize, now: f64) { unsafe {
        let win = &self.layout.sub_windows[idx.min(SUB_WINDOW_COUNT - 1)];
        let (px, py, pw, ph) = self.active_sub_window_rect(idx);
        let title: &[u8] = if idx == 2 && self.settings_sub == Some(2) {
            self.sub_menu.localization.get_or("Dispset", b"Display Settings")
        } else if idx == 2 && self.settings_sub == Some(3) {
            self.sub_menu.localization.get_or("GameOpt", b"Game Options")
        } else if idx == 2 && self.settings_sub == Some(4) {
            self.sub_menu.localization.get_or("PlSet", b"Player Setup")
        } else if idx == SUB_WINDOW_SAVE_LOAD {
            if self.sub_menu.save_load_mode == SaveLoadMode::Save {
                b"Save Game"
            } else {
                b"Load Game"
            }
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
                                            draw_og_button(px + 12.0, py + 144.0, 236.0, 24.0, b"Key bindings", keys, Some(font));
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
                                            glBlendFunc(GL_ONE, GL_ONE);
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
                        SUB_WINDOW_SAVE_LOAD => {
                            let visible = SAVE_LOAD_VISIBLE_ROWS;
                            let total = self.sub_menu.save_slots.len();
                            if total == 0 {
                                draw_bitmap_text_colored(
                                    font,
                                    b"No saved games found",
                                    px + 14.0,
                                    py + 38.0,
                                    1.0,
                                    1.0,
                                    black,
                                );
                            } else {
                                let has_scroll = total > visible;
                                let max_scroll = total.saturating_sub(visible);
                                let scroll = self.sub_menu.save_slot_scroll.min(max_scroll);
                                let row_w = if has_scroll { pw - 48.0 } else { pw - 24.0 };
                                let list_top = py + SAVE_LOAD_LIST_TOP;
                                for row in 0..visible {
                                    let i = scroll + row;
                                    let Some(entry) = self.sub_menu.save_slots.get(i) else { break };
                                    let ry = list_top + row as f32 * SAVE_LOAD_ROW_PITCH;
                                    let selected = i == self.sub_menu.selected_save_slot;
                                    let hovered = enabled
                                        && over(px + 12.0, ry, row_w, SAVE_LOAD_ROW_H);
                                    let fill = if selected {
                                        [0.24, 0.42, 0.70, 0.95]
                                    } else if hovered {
                                        [0.38, 0.54, 0.76, 0.95]
                                    } else {
                                        [0.82, 0.84, 0.87, 0.90]
                                    };
                                    draw_bevel_box(px + 12.0, ry, row_w, SAVE_LOAD_ROW_H, fill, selected || hovered);
                                    let alpha = pulse(Control::SaveSlotList, hovered && !selected).unwrap_or(1.0);
                                    let tc = if selected || hovered {
                                        [0.96, 0.98, 1.0, alpha]
                                    } else if !entry.occupied {
                                        [0.32, 0.34, 0.38, 1.0]
                                    } else {
                                        black
                                    };
                                    let label = entry.display_label();
                                    let avail_w = (row_w - 12.0).max(1.0);
                                    let text_w = measure_bitmap_text_width(font, label.as_bytes(), 1.0).max(1.0);
                                    let scale = (avail_w / text_w).min(1.0);
                                    draw_bitmap_text_colored(font, label.as_bytes(), px + 18.0, ry + 4.0, scale, 1.0, tc);
                                }
                                if has_scroll {
                                    let sb_x = px + pw - 32.0;
                                    let up_y = list_top;
                                    let dn_y = list_top + (visible as f32 - 1.0) * SAVE_LOAD_ROW_PITCH;
                                    draw_bevel_box(sb_x, up_y, 20.0, 20.0, [0.76, 0.78, 0.82, 0.95], scroll > 0);
                                    draw_bitmap_text_colored(font, b"^", sb_x + 6.0, up_y + 3.0, 1.0, 1.0, black);
                                    draw_bevel_box(sb_x, dn_y, 20.0, 20.0, [0.76, 0.78, 0.82, 0.95], scroll < max_scroll);
                                    draw_bitmap_text_colored(font, b"v", sb_x + 6.0, dn_y + 3.0, 1.0, 1.0, black);
                                }
                            }
                            let primary_lbl: &[u8] = if self.sub_menu.save_load_mode == SaveLoadMode::Save {
                                b"Save"
                            } else {
                                b"Load"
                            };
                            let btn_y = py + ph - SAVE_LOAD_BTN_OFFSET_FROM_BOTTOM;
                            for (i, (bx, label)) in [
                                (px + 14.0, primary_lbl),
                                (px + 124.0, b"Delete".as_slice()),
                                (px + pw - 114.0, b"Back".as_slice()),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let hov = over(bx, btn_y, SAVE_LOAD_BTN_W, SAVE_LOAD_BTN_H);
                                draw_og_button(
                                    bx,
                                    btn_y,
                                    SAVE_LOAD_BTN_W,
                                    SAVE_LOAD_BTN_H,
                                    label,
                                    pulse(Control::SaveLoadAction(i), hov),
                                    Some(font),
                                );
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
                        } else if idx == SUB_WINDOW_SAVE_LOAD {
                            (px + 14.0, py + ph - SAVE_LOAD_STATUS_OFFSET_FROM_BOTTOM)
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
    pub(super) unsafe fn draw_quit_confirm_dialog(&self, w: f32, h: f32, now: f64) { unsafe {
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
