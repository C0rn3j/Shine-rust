//! Sub-menu click dispatch, UI dragging, resolution switching, and display sliders.

use crate::engine::runtime::EngineFrameState;
use crate::engine::runtime::MainLoopState;
use super::super::ffi::*;
use super::super::gl_textures::*;
use super::super::settings::*;
use super::super::*;

impl Sdl3Window {
    pub(super) fn try_start_ui_drag(&mut self, vx: f32, vy: f32) -> bool {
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
            let idx = active.min(SUB_WINDOW_COUNT - 1);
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

    pub(super) fn handle_quit_confirm_click(&mut self, vx: f32, vy: f32, loop_state: &mut MainLoopState) {
        let (qx, qy, _, _) = self.quit_confirm_rect(self.width.max(1) as f32, self.height.max(1) as f32);
        if vx >= qx + 96.0 && vx <= qx + 196.0 && vy >= qy + 58.0 && vy <= qy + 80.0 {
            loop_state.quit_requested = true;
        } else if vx >= qx + 244.0 && vx <= qx + 344.0 && vy >= qy + 58.0 && vy <= qy + 80.0 {
            self.quit_confirm_open = false;
        }
    }

    pub(in crate::frontend::sdl3_window) fn refresh_mission_preview(&mut self) {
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

    pub(in crate::frontend::sdl3_window) fn update_dimensions(&mut self, (width, height): (i32, i32), engine_state: &mut EngineFrameState) {
        self.width = width;
        self.height = height;
        engine_state.display_mode.width = width;
        engine_state.display_mode.height = height;
        self.layout.console_button.y = (height - 51).max(0) as f32;
    }

    pub(in crate::frontend::sdl3_window) fn apply_resolution(&mut self, width: i32, height: i32, engine_state: &mut EngineFrameState) {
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

    pub(in crate::frontend::sdl3_window) fn update_display_slider_from_x(&mut self, slider: ActiveSlider, mouse_x: f32) {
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

    pub(in crate::frontend::sdl3_window) fn refresh_save_slots(&mut self, prefer_slot: Option<&str>) {
        let include_empty = self.sub_menu.save_load_mode == SaveLoadMode::Save;
        let slots = match self.savegame_user_dir(None) {
            Ok(dir) => scan_save_slots(&dir, include_empty),
            Err(e) => {
                self.sub_menu.status_line = e;
                Vec::new()
            }
        };
        let preferred = prefer_slot.or(self.last_save_slot.as_deref());
        let selected = preferred
            .and_then(|want| slots.iter().position(|s| s.slot_name == want))
            .or_else(|| {
                if include_empty {
                    slots.iter().position(|s| !s.occupied)
                } else {
                    None
                }
            })
            .unwrap_or(0)
            .min(slots.len().saturating_sub(1));
        let max_scroll = slots.len().saturating_sub(SAVE_LOAD_VISIBLE_ROWS);
        let mut scroll = self.sub_menu.save_slot_scroll.min(max_scroll);
        if selected < scroll {
            scroll = selected;
        } else if selected >= scroll + SAVE_LOAD_VISIBLE_ROWS {
            scroll = (selected + 1 - SAVE_LOAD_VISIBLE_ROWS).min(max_scroll);
        }
        self.sub_menu.save_slots = slots;
        self.sub_menu.selected_save_slot = selected;
        self.sub_menu.save_slot_scroll = scroll;
    }

    pub(in crate::frontend::sdl3_window) fn open_save_load_menu(&mut self, mode: SaveLoadMode) {
        self.sub_menu.save_load_mode = mode;
        self.selected_button = Some(SUB_WINDOW_SAVE_LOAD);
        self.settings_sub = None;
        self.active_slider = None;
        self.resolution_dropdown_open = false;
        self.bindings_open = false;
        self.sub_menu.status_line.clear();
        self.refresh_save_slots(None);
    }

    pub(in crate::frontend::sdl3_window) fn handle_sub_menu_click(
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
                    } else if cat == 0 && self.bindings_open && let Some((row, _)) = display_row(vx - px, vy - py) && row < BIND_NAMES.len() {
                        self.binding_wait = Some(row);
                        self.sub_menu.status_line = "Press A-Z, Space, or Ctrl; Esc cancels".into();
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
            SUB_WINDOW_SAVE_LOAD => {
                let visible = SAVE_LOAD_VISIBLE_ROWS;
                let total = self.sub_menu.save_slots.len();
                let max_scroll = total.saturating_sub(visible);
                let scroll = self.sub_menu.save_slot_scroll.min(max_scroll);
                let list_top = py + SAVE_LOAD_LIST_TOP;
                if total > visible {
                    let sb_x = px + pw - 32.0;
                    if vx >= sb_x && vx <= px + pw - 12.0 {
                        if vy >= list_top && vy <= list_top + 20.0 {
                            self.sub_menu.save_slot_scroll = scroll.saturating_sub(1);
                            return;
                        }
                        let dn_y = list_top + (visible as f32 - 1.0) * SAVE_LOAD_ROW_PITCH;
                        if vy >= dn_y && vy <= dn_y + 20.0 {
                            self.sub_menu.save_slot_scroll = (scroll + 1).min(max_scroll);
                            return;
                        }
                    }
                }
                let list_right = if total > visible { px + pw - 36.0 } else { px + pw - 12.0 };
                for row in 0..visible {
                    let i = scroll + row;
                    if i >= total { break; }
                    let ry = list_top + row as f32 * SAVE_LOAD_ROW_PITCH;
                    if vx >= px + 12.0 && vx <= list_right && vy >= ry && vy <= ry + SAVE_LOAD_ROW_H {
                        self.sub_menu.selected_save_slot = i;
                        self.sub_menu.status_line.clear();
                        return;
                    }
                }
                let btn_y = py + panel_h - SAVE_LOAD_BTN_OFFSET_FROM_BOTTOM;
                if vy >= btn_y && vy <= btn_y + SAVE_LOAD_BTN_H {
                    if vx >= px + 14.0 && vx <= px + 14.0 + SAVE_LOAD_BTN_W {
                        let Some(entry) = self.sub_menu.save_slots.get(self.sub_menu.selected_save_slot).cloned() else {
                            return;
                        };
                        match self.sub_menu.save_load_mode {
                            SaveLoadMode::Save => {
                                match self.save_game_to_slot(&entry.slot_name, None) {
                                    Ok(msg) => {
                                        self.push_console_line(msg);
                                        self.refresh_save_slots(Some(&entry.slot_name));
                                        self.sub_menu.status_line = format!("Saved to {}", entry.slot_name);
                                    }
                                    Err(e) => {
                                        self.sub_menu.status_line = e;
                                    }
                                }
                            }
                            SaveLoadMode::Load => {
                                if !entry.occupied {
                                    return;
                                }
                                match self.load_game_from_slot(&entry.slot_name, None, engine_state) {
                                    Ok(msg) => {
                                        self.push_console_line(msg);
                                    }
                                    Err(e) => {
                                        self.sub_menu.status_line = e;
                                    }
                                }
                            }
                        }
                    } else if vx >= px + 124.0 && vx <= px + 124.0 + SAVE_LOAD_BTN_W {
                        let Some(entry) = self.sub_menu.save_slots.get(self.sub_menu.selected_save_slot).cloned() else {
                            return;
                        };
                        if !entry.occupied {
                            return;
                        }
                        match self.delete_save_slot(&entry.slot_name, None) {
                            Ok(()) => {
                                self.refresh_save_slots(None);
                                self.sub_menu.status_line = format!("Deleted {}", entry.slot_name);
                            }
                            Err(e) => {
                                self.sub_menu.status_line = e;
                            }
                        }
                    } else if vx >= px + pw - 114.0 && vx <= px + pw - 114.0 + SAVE_LOAD_BTN_W {
                        self.selected_button = None;
                        self.sub_menu.status_line.clear();
                    }
                }
            }
            _ => {}
        }
    }

}
