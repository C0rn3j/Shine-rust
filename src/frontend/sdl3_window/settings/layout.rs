//! Menu layout structs, drag/hit-test state, localization table, and credits.

use std::path::{Path, PathBuf};
use crate::engine::startup::Config;
use crate::renderer::formats::font::FontGlyph32;
use super::*;

#[derive(Clone, Copy)]
pub(in crate::frontend::sdl3_window) struct GlTexture {
    pub(in crate::frontend::sdl3_window) id: u32,
    pub(in crate::frontend::sdl3_window) width: u32,
    pub(in crate::frontend::sdl3_window) height: u32,
}

#[derive(Clone)]
pub(in crate::frontend::sdl3_window) struct BitmapFont {
    pub(in crate::frontend::sdl3_window) texture: GlTexture,
    pub(in crate::frontend::sdl3_window) glyphs: Vec<FontGlyph32>,
}

#[derive(Clone)]
pub(in crate::frontend::sdl3_window) struct MenuButton {
    pub(in crate::frontend::sdl3_window) x: f32,
    pub(in crate::frontend::sdl3_window) y: f32,
    pub(in crate::frontend::sdl3_window) w: f32,
    pub(in crate::frontend::sdl3_window) h: f32,
    pub(in crate::frontend::sdl3_window) label: Vec<u8>,
    pub(in crate::frontend::sdl3_window) is_quit: bool,
}

#[derive(Clone)]
pub(in crate::frontend::sdl3_window) struct SubWindowRect {
    pub(in crate::frontend::sdl3_window) x: f32,
    pub(in crate::frontend::sdl3_window) y: f32,
    pub(in crate::frontend::sdl3_window) w: f32,
    pub(in crate::frontend::sdl3_window) h: f32,
    pub(in crate::frontend::sdl3_window) title: Vec<u8>,
}

pub(in crate::frontend::sdl3_window) struct SingleMission {
    pub(in crate::frontend::sdl3_window) map: Vec<u8>,
    pub(in crate::frontend::sdl3_window) desc_map: Vec<u8>,
    pub(in crate::frontend::sdl3_window) task_type: Vec<u8>,
    pub(in crate::frontend::sdl3_window) profile: Vec<u8>,
    pub(in crate::frontend::sdl3_window) mod_game: Vec<u8>,
    pub(in crate::frontend::sdl3_window) score_limit: Option<i32>,
    pub(in crate::frontend::sdl3_window) time_limit_minutes: Option<i32>,
    pub(in crate::frontend::sdl3_window) description: Vec<u8>,
    pub(in crate::frontend::sdl3_window) bots: [Vec<Vec<u8>>; 4],
}

pub(in crate::frontend::sdl3_window) fn mission_progress_key(mission: &SingleMission) -> &[u8] {
    if mission.profile.is_empty() { &mission.map } else { &mission.profile }
}

/// Flushes Emscripten's `/persistent` `IDBFS` mount to IndexedDB on web builds.
pub(in crate::frontend::sdl3_window) fn sync_web_storage() {
    #[cfg(target_os = "emscripten")]
    {
        unsafe extern "C" {
            fn shine_web_sync_fs();
        }
        unsafe { shine_web_sync_fs(); }
    }
}

pub(in crate::frontend::sdl3_window) fn native_progress_dir() -> Option<PathBuf> {
    #[cfg(target_os = "emscripten")]
    {
        return Some(PathBuf::from("/persistent/mission-unlocks"));
    }
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(any(target_os = "windows", target_os = "emscripten")))]
    let base = std::env::var_os("XDG_DATA_HOME").filter(|p| Path::new(p).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    #[cfg(not(target_os = "emscripten"))]
    {
        base.map(|p| p.join("ShineNative").join("mission-unlocks"))
    }
}

pub(in crate::frontend::sdl3_window) fn mission_unlock_path(dir: &Path, key: &[u8]) -> PathBuf {
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    dir.join(format!("{hex}.unlocked"))
}

pub(in crate::frontend::sdl3_window) fn persist_mission_unlock(dir: &Path, key: &[u8]) -> std::io::Result<()> {
    use std::io::ErrorKind;
    std::fs::create_dir_all(dir)?;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(mission_unlock_path(dir, key)) {
        Ok(_) => {
            sync_web_storage();
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

// ShineEng 0x1002c9c4 dispatches index 3 to the Hard roster and sets
// bot_damage_factor to 1.5. See RuleTaskParse for the three source lists.
pub(in crate::frontend::sdl3_window) fn mission_bot_roster(mission: &SingleMission, skill: usize) -> &[Vec<u8>] {
    &mission.bots[skill.min(2)]
}

pub(in crate::frontend::sdl3_window) struct SinglePlayerLayout {
    pub(in crate::frontend::sdl3_window) mission_label_x: f32,
    pub(in crate::frontend::sdl3_window) mission_label_y: f32,
    pub(in crate::frontend::sdl3_window) mission_label: Vec<u8>,
    pub(in crate::frontend::sdl3_window) preview_x: f32,
    pub(in crate::frontend::sdl3_window) preview_y: f32,
    pub(in crate::frontend::sdl3_window) name_x: f32,
    pub(in crate::frontend::sdl3_window) name_y: f32,
    pub(in crate::frontend::sdl3_window) type_x: f32,
    pub(in crate::frontend::sdl3_window) type_y: f32,
    pub(in crate::frontend::sdl3_window) skill_label_x: f32,
    pub(in crate::frontend::sdl3_window) skill_label_y: f32,
    pub(in crate::frontend::sdl3_window) skill_label: Vec<u8>,
    pub(in crate::frontend::sdl3_window) skill_x: f32,
    pub(in crate::frontend::sdl3_window) skill_y: f32,
    pub(in crate::frontend::sdl3_window) skill_w: f32,
    pub(in crate::frontend::sdl3_window) desc_x: f32,
    pub(in crate::frontend::sdl3_window) desc_y: f32,
    pub(in crate::frontend::sdl3_window) desc_w: f32,
    pub(in crate::frontend::sdl3_window) prev_btn: MenuButton,
    pub(in crate::frontend::sdl3_window) next_btn: MenuButton,
    pub(in crate::frontend::sdl3_window) start_btn: MenuButton,
    pub(in crate::frontend::sdl3_window) close_btn: MenuButton,
}

pub(in crate::frontend::sdl3_window) struct WelcomeLayout {
    pub(in crate::frontend::sdl3_window) x: f32,
    pub(in crate::frontend::sdl3_window) y: f32,
    pub(in crate::frontend::sdl3_window) w: f32,
    pub(in crate::frontend::sdl3_window) h: f32,
    pub(in crate::frontend::sdl3_window) title: Vec<u8>,
    pub(in crate::frontend::sdl3_window) heading_x: f32,
    pub(in crate::frontend::sdl3_window) heading_y: f32,
    pub(in crate::frontend::sdl3_window) heading: Vec<u8>,
    pub(in crate::frontend::sdl3_window) text1_x: f32,
    pub(in crate::frontend::sdl3_window) text1_y: f32,
    pub(in crate::frontend::sdl3_window) text1_w: f32,
    pub(in crate::frontend::sdl3_window) text1: Vec<u8>,
    pub(in crate::frontend::sdl3_window) text2_x: f32,
    pub(in crate::frontend::sdl3_window) text2_y: f32,
    pub(in crate::frontend::sdl3_window) text2_w: f32,
    pub(in crate::frontend::sdl3_window) text2: Vec<u8>,
    pub(in crate::frontend::sdl3_window) cb_x: f32,
    pub(in crate::frontend::sdl3_window) cb_y: f32,
    pub(in crate::frontend::sdl3_window) cb_w: f32,
    pub(in crate::frontend::sdl3_window) cb_h: f32,
    pub(in crate::frontend::sdl3_window) cb_label: Vec<u8>,
    pub(in crate::frontend::sdl3_window) ok_btn: MenuButton,
}

pub(in crate::frontend::sdl3_window) const SUB_WINDOW_SAVE_LOAD: usize = 5;
pub(in crate::frontend::sdl3_window) const SUB_WINDOW_COUNT: usize = 6;

pub(in crate::frontend::sdl3_window) const SAVE_LOAD_VISIBLE_ROWS: usize = 8;
pub(in crate::frontend::sdl3_window) const SAVE_LOAD_LIST_TOP: f32 = 30.0;
pub(in crate::frontend::sdl3_window) const SAVE_LOAD_ROW_PITCH: f32 = 24.0;
pub(in crate::frontend::sdl3_window) const SAVE_LOAD_ROW_H: f32 = 22.0;
pub(in crate::frontend::sdl3_window) const SAVE_LOAD_BTN_W: f32 = 100.0;
pub(in crate::frontend::sdl3_window) const SAVE_LOAD_BTN_H: f32 = 22.0;
pub(in crate::frontend::sdl3_window) const SAVE_LOAD_BTN_OFFSET_FROM_BOTTOM: f32 = 30.0;
pub(in crate::frontend::sdl3_window) const SAVE_LOAD_STATUS_OFFSET_FROM_BOTTOM: f32 = 52.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) enum SaveLoadMode {
    Load,
    Save,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) struct SaveSlotEntry {
    pub(in crate::frontend::sdl3_window) slot_name: String,
    pub(in crate::frontend::sdl3_window) occupied: bool,
    pub(in crate::frontend::sdl3_window) map_name: String,
    pub(in crate::frontend::sdl3_window) task_type: String,
    pub(in crate::frontend::sdl3_window) elapsed_secs: Option<u32>,
    pub(in crate::frontend::sdl3_window) legacy: bool,
}

impl SaveSlotEntry {
    pub(in crate::frontend::sdl3_window) fn display_label(&self) -> String {
        if !self.occupied {
            format!("{:<10} <Empty>", self.slot_name)
        } else if self.legacy {
            format!("{:<10} {} (Legacy)", self.slot_name, self.map_name)
        } else if let Some(secs) = self.elapsed_secs {
            format!(
                "{:<10} {} ({}, {:02}:{:02})",
                self.slot_name,
                self.map_name,
                self.task_type,
                secs / 60,
                secs % 60
            )
        } else {
            format!("{:<10} {}", self.slot_name, self.map_name)
        }
    }
}

pub(in crate::frontend::sdl3_window) struct PauseMenuLayout {
    pub(in crate::frontend::sdl3_window) x: f32,
    pub(in crate::frontend::sdl3_window) y: f32,
    pub(in crate::frontend::sdl3_window) w: f32,
    pub(in crate::frontend::sdl3_window) h: f32,
    pub(in crate::frontend::sdl3_window) title: Vec<u8>,
    pub(in crate::frontend::sdl3_window) buttons: [MenuButton; 6], // 0: Resume, 1: Save Game, 2: Load Game, 3: Settings, 4: To Menu, 5: Quit
}

/// Height of a `UIWindow` draggable title bar in `ShineEng.dll` (`UIWindowSetSizeAndLayout`,
/// `0x1003e810`: extra hit-test rects at `+0x138` and `+0x14c` get height `0x14`).
pub(in crate::frontend::sdl3_window) const UI_TITLE_BAR_HEIGHT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) enum UiDragTarget {
    SubWindow(usize),
    Welcome,
    PauseMenu,
    QuitConfirm,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::sdl3_window) struct UiDragState {
    pub(in crate::frontend::sdl3_window) target: UiDragTarget,
    /// Window origin minus pointer position when the drag started
    /// (`DAT_1029e2d8` / `DAT_1029e2d4` in `UiComponentContainerPointerPress`, `0x1003b390`).
    pub(in crate::frontend::sdl3_window) offset_x: f32,
    pub(in crate::frontend::sdl3_window) offset_y: f32,
}

/// Inclusive point-in-rectangle check matching `UIPointInRectangleInclusive` (`0x10039af0`).
pub(in crate::frontend::sdl3_window) fn point_in_rect_inclusive(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Hit-tests a window's 20px title bar (matching `UIWindowHitTestExtraRectangles`, `0x1003a600`).
pub(in crate::frontend::sdl3_window) fn hit_test_title_bar(px: f32, py: f32, x: f32, y: f32, w: f32) -> bool {
    point_in_rect_inclusive(px, py, x, y, w, UI_TITLE_BAR_HEIGHT)
}

pub(in crate::frontend::sdl3_window) struct MenuLayout {
    pub(in crate::frontend::sdl3_window) win_x: f32,
    pub(in crate::frontend::sdl3_window) win_y: f32,
    pub(in crate::frontend::sdl3_window) win_w: f32,
    pub(in crate::frontend::sdl3_window) win_h: f32,
    pub(in crate::frontend::sdl3_window) win_title: Vec<u8>,
    pub(in crate::frontend::sdl3_window) buttons: Vec<MenuButton>,
    pub(in crate::frontend::sdl3_window) main_button_targets: Vec<Option<usize>>,
    pub(in crate::frontend::sdl3_window) console_button: MenuButton,
    pub(in crate::frontend::sdl3_window) sub_windows: [SubWindowRect; SUB_WINDOW_COUNT],
    pub(in crate::frontend::sdl3_window) settings_buttons: Vec<MenuButton>,
    pub(in crate::frontend::sdl3_window) single_player: SinglePlayerLayout,
    pub(in crate::frontend::sdl3_window) welcome: WelcomeLayout,
    pub(in crate::frontend::sdl3_window) pause_menu: PauseMenuLayout,
}

impl MenuLayout {
    pub(in crate::frontend::sdl3_window) fn console_button_hit(&self, x: f32, y: f32, welcome_open: bool) -> bool {
        let cb = &self.console_button;
        let wel = &self.welcome;
        point_in_rect_inclusive(x, y, cb.x, cb.y, cb.w, cb.h)
            && !(welcome_open && point_in_rect_inclusive(x, y, wel.x, wel.y, wel.w, wel.h))
    }

    pub(in crate::frontend::sdl3_window) fn sub_window_size(
        &self,
        idx: usize,
        settings_sub: Option<usize>,
        bindings_open: bool,
    ) -> (f32, f32) {
        let win = &self.sub_windows[idx.min(SUB_WINDOW_COUNT - 1)];
        let pw = if idx == 2 && settings_sub == Some(2) {
            DISPLAY_PANEL_W
        } else if idx == 2 && settings_sub == Some(4) {
            PLAYER_PANEL_W
        } else if idx == 2 && settings_sub == Some(3) {
            360.0
        } else {
            win.w
        };
        let ph = if idx == 2 && settings_sub == Some(2) {
            DISPLAY_PANEL_H
        } else if idx == 2 && settings_sub == Some(1) {
            SOUND_PANEL_H
        } else if idx == 2 && settings_sub == Some(4) {
            PLAYER_PANEL_H
        } else if idx == 2 && settings_sub == Some(3) {
            332.0
        } else if idx == 2 && settings_sub == Some(0) {
            if bindings_open { 288.0 } else { 240.0 }
        } else {
            win.h
        };
        (pw, ph)
    }

    /// Returns `(x, y, w, h)` for a sub-window, clamping the origin so wider panels
    /// (such as the combined Display + Advanced Graphics panel) stay visible on screen.
    pub(in crate::frontend::sdl3_window) fn sub_window_rect(
        &self,
        idx: usize,
        settings_sub: Option<usize>,
        bindings_open: bool,
        screen_w: f32,
        screen_h: f32,
    ) -> (f32, f32, f32, f32) {
        let win = &self.sub_windows[idx.min(SUB_WINDOW_COUNT - 1)];
        let (pw, ph) = self.sub_window_size(idx, settings_sub, bindings_open);
        let px = win.x.min((screen_w - pw - 4.0).max(0.0)).max(0.0);
        let py = win.y.min((screen_h - ph - 4.0).max(0.0)).max(0.0);
        (px, py, pw, ph)
    }

    pub(in crate::frontend::sdl3_window) fn move_sub_window_to(&mut self, idx: usize, new_x: f32, new_y: f32) {
        let idx = idx.min(SUB_WINDOW_COUNT - 1);
        let dx = new_x - self.sub_windows[idx].x;
        let dy = new_y - self.sub_windows[idx].y;
        self.sub_windows[idx].x = new_x;
        self.sub_windows[idx].y = new_y;
        match idx {
            0 => {
                let sp = &mut self.single_player;
                sp.mission_label_x += dx;
                sp.mission_label_y += dy;
                sp.preview_x += dx;
                sp.preview_y += dy;
                sp.name_x += dx;
                sp.name_y += dy;
                sp.type_x += dx;
                sp.type_y += dy;
                sp.skill_label_x += dx;
                sp.skill_label_y += dy;
                sp.skill_x += dx;
                sp.skill_y += dy;
                sp.desc_x += dx;
                sp.desc_y += dy;
                for btn in [&mut sp.prev_btn, &mut sp.next_btn, &mut sp.start_btn, &mut sp.close_btn] {
                    btn.x += dx;
                    btn.y += dy;
                }
            }
            2 => {
                for btn in &mut self.settings_buttons {
                    btn.x += dx;
                    btn.y += dy;
                }
            }
            _ => {}
        }
    }

    pub(in crate::frontend::sdl3_window) fn move_welcome_to(&mut self, new_x: f32, new_y: f32) {
        let wel = &mut self.welcome;
        let dx = new_x - wel.x;
        let dy = new_y - wel.y;
        wel.x = new_x;
        wel.y = new_y;
        wel.heading_x += dx;
        wel.heading_y += dy;
        wel.text1_x += dx;
        wel.text1_y += dy;
        wel.text2_x += dx;
        wel.text2_y += dy;
        wel.cb_x += dx;
        wel.cb_y += dy;
        wel.ok_btn.x += dx;
        wel.ok_btn.y += dy;
    }

    pub(in crate::frontend::sdl3_window) fn move_pause_menu_to(&mut self, new_x: f32, new_y: f32) {
        let pm = &mut self.pause_menu;
        let dx = new_x - pm.x;
        let dy = new_y - pm.y;
        pm.x = new_x;
        pm.y = new_y;
        for btn in &mut pm.buttons {
            btn.x += dx;
            btn.y += dy;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(in crate::frontend::sdl3_window) struct LocalizationTable {
    entries: std::collections::HashMap<String, Vec<u8>>,
}

impl LocalizationTable {
    /// Opcode 04 uses single-pass $name$ expansion in the bitmap font's byte encoding.
    pub(in crate::frontend::sdl3_window) fn demo_text(&self, bytes: &[u8]) -> Vec<u8> {
        let text = bytes.split(|&b| b == 0xfe).next().unwrap_or_default();
        let mut out = Vec::new();
        let mut pieces = text.split(|&b| b == b'$').enumerate().peekable();
        while let Some((i, piece)) = pieces.next() {
            // An unmatched opening '$' leaves the trailing bytes untranslated.
            let value = if i % 2 == 1 && pieces.peek().is_some() && piece.is_ascii() {
                self.get_or(&String::from_utf8_lossy(piece), piece)
            } else { piece };
            // Bound expanded text even for a long sequence of repeated tokens.
            out.extend_from_slice(&value[..value.len().min(2047 - out.len())]);
            if out.len() == 2047 { break; }
        }
        out
    }

    pub(in crate::frontend::sdl3_window) fn parse_section(bytes: &[u8], language: &str) -> Self {
        let mut selected = std::collections::HashMap::new();
        let mut english = std::collections::HashMap::new();
        let mut current_section = String::new();
        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            let trimmed = trim_ascii_bytes(line);
            if trimmed.is_empty() || trimmed.starts_with(b";") || trimmed.starts_with(b"//") {
                continue;
            }
            if trimmed.starts_with(b"[") && trimmed.ends_with(b"]") {
                current_section = String::from_utf8_lossy(&trimmed[1..trimmed.len() - 1]).trim().to_string();
                continue;
            }
            let Some(eq) = trimmed.iter().position(|&b| b == b'=') else {
                continue;
            };
            let key = String::from_utf8_lossy(trim_ascii_bytes(&trimmed[..eq])).trim().to_ascii_lowercase();
            if key.is_empty() {
                continue;
            }
            let val = trim_ascii_bytes(&trimmed[eq + 1..]).to_vec();
            if current_section.eq_ignore_ascii_case(language) {
                selected.insert(key, val);
            } else if current_section.eq_ignore_ascii_case("English") {
                english.insert(key, val);
            }
        }
        Self {
            entries: if selected.is_empty() { english } else { selected },
        }
    }

    pub(in crate::frontend::sdl3_window) fn load(language: &str) -> Self {
        let loc_rel = format!("Localization/{language}/Strings.ini");
        if let Some(loc_path) = resolve_localized_data_subpath(&loc_rel, language) {
            if let Ok(bytes) = std::fs::read(loc_path) {
                let tbl = Self::parse_section(&bytes, language);
                if !tbl.entries.is_empty() {
                    return tbl;
                }
            }
        }
        let bytes = read_bin_file("Strings.ini");
        if bytes.is_empty() {
            return Self::default();
        }
        Self::parse_section(&bytes, language)
    }

    pub(in crate::frontend::sdl3_window) fn get_or<'a>(&'a self, key: &str, fallback: &'a [u8]) -> &'a [u8] {
        self.entries
            .get(&key.to_ascii_lowercase())
            .map(|v| v.as_slice())
            .unwrap_or(fallback)
    }
}

/// Resolves a data-relative path checking `Data/Localization/<language>/<rel_path>` first,
/// then falling back to `Data/<rel_path>`.
#[allow(dead_code)]
pub(in crate::frontend::sdl3_window) fn resolve_localized_data_subpath(rel_path: &str, language: &str) -> Option<PathBuf> {
    let data_dir = find_data_subdir(".")?;
    let loc_dir = data_dir.join("Localization").join(language);
    let loc_candidate = loc_dir.join(rel_path);
    if loc_candidate.is_file() {
        return Some(loc_candidate);
    }
    let direct = data_dir.join(rel_path);
    if direct.is_file() {
        return Some(direct);
    }
    None
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) struct CreditEntry {
    pub(in crate::frontend::sdl3_window) name: Vec<u8>,
    pub(in crate::frontend::sdl3_window) j1: Vec<u8>,
    pub(in crate::frontend::sdl3_window) j2: Vec<u8>,
}

pub(in crate::frontend::sdl3_window) fn parse_credits_ini(bytes: &[u8]) -> Vec<CreditEntry> {
    let cfg = Config::parse_text_lenient(bytes);
    let total = parse_ini_i32(&cfg, b"Total", b"Nums", 0).max(0) as usize;
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let sec = i.to_string();
        let sec_b = sec.as_bytes();
        let name = cfg.get(sec_b, b"Name").unwrap_or(b"").to_vec();
        let j1 = cfg.get(sec_b, b"J1").unwrap_or(b"").to_vec();
        let j2 = cfg.get(sec_b, b"J2").unwrap_or(b"").to_vec();
        if !name.is_empty() || !j1.is_empty() || !j2.is_empty() {
            out.push(CreditEntry { name, j1, j2 });
        }
    }
    out
}

pub(in crate::frontend::sdl3_window) struct SubMenuData {
    pub(in crate::frontend::sdl3_window) maps: Vec<String>,
    pub(in crate::frontend::sdl3_window) custom_maps: Vec<crate::engine::custom_maps::CustomMapPack>,
    pub(in crate::frontend::sdl3_window) selected_custom_map: usize,
    pub(in crate::frontend::sdl3_window) custom_map_scroll: usize,
    pub(in crate::frontend::sdl3_window) single_player_custom_tab: bool,
    pub(in crate::frontend::sdl3_window) missions: Vec<SingleMission>,
    pub(in crate::frontend::sdl3_window) selected_mission: usize,
    pub(in crate::frontend::sdl3_window) unlocked_missions: std::collections::HashSet<Vec<u8>>,
    pub(in crate::frontend::sdl3_window) bot_skill: usize,
    pub(in crate::frontend::sdl3_window) bot_names: Vec<String>,
    pub(in crate::frontend::sdl3_window) demos: Vec<String>,
    pub(in crate::frontend::sdl3_window) selected_demo: usize,
    pub(in crate::frontend::sdl3_window) demo_scroll: usize,
    pub(in crate::frontend::sdl3_window) demo_timedemo: bool,
    pub(in crate::frontend::sdl3_window) save_load_mode: SaveLoadMode,
    pub(in crate::frontend::sdl3_window) save_slots: Vec<SaveSlotEntry>,
    pub(in crate::frontend::sdl3_window) selected_save_slot: usize,
    pub(in crate::frontend::sdl3_window) save_slot_scroll: usize,
    pub(in crate::frontend::sdl3_window) profiles: Vec<String>,
    pub(in crate::frontend::sdl3_window) active_profile: String,
    pub(in crate::frontend::sdl3_window) language: String,
    pub(in crate::frontend::sdl3_window) available_languages: Vec<String>,
    pub(in crate::frontend::sdl3_window) localization: LocalizationTable,
    pub(in crate::frontend::sdl3_window) credits: Vec<CreditEntry>,
    pub(in crate::frontend::sdl3_window) fullscreen: bool,
    pub(in crate::frontend::sdl3_window) status_line: String,
}

