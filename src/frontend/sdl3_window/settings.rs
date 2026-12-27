use std::path::{Path, PathBuf};
use crate::engine::runtime::load_bot_definitions;
use crate::engine::startup::Config;
use crate::renderer::formats::font::FontGlyph32;
use super::ffi::*;
use super::session::normalize_player_model_name;

#[derive(Clone, Copy)]
pub(super) struct GlTexture {
    pub(super) id: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

#[derive(Clone)]
pub(super) struct BitmapFont {
    pub(super) texture: GlTexture,
    pub(super) glyphs: Vec<FontGlyph32>,
}

#[derive(Clone)]
pub(super) struct MenuButton {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) label: Vec<u8>,
    pub(super) is_quit: bool,
}

#[derive(Clone)]
pub(super) struct SubWindowRect {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) title: Vec<u8>,
}

pub(super) struct SingleMission {
    pub(super) map: Vec<u8>,
    pub(super) desc_map: Vec<u8>,
    pub(super) task_type: Vec<u8>,
    pub(super) profile: Vec<u8>,
    pub(super) mod_game: Vec<u8>,
    pub(super) score_limit: Option<i32>,
    pub(super) time_limit_minutes: Option<i32>,
    pub(super) description: Vec<u8>,
    pub(super) bots: [Vec<Vec<u8>>; 4],
}

pub(super) fn mission_progress_key(mission: &SingleMission) -> &[u8] {
    if mission.profile.is_empty() { &mission.map } else { &mission.profile }
}

pub(super) fn native_progress_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME").filter(|p| Path::new(p).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    base.map(|p| p.join("ShineNative").join("mission-unlocks"))
}

pub(super) fn mission_unlock_path(dir: &Path, key: &[u8]) -> PathBuf {
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    dir.join(format!("{hex}.unlocked"))
}

pub(super) fn persist_mission_unlock(dir: &Path, key: &[u8]) -> std::io::Result<()> {
    use std::io::ErrorKind;
    std::fs::create_dir_all(dir)?;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(mission_unlock_path(dir, key)) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

// ShineEng 0x1002c9c4 dispatches index 3 to the Hard roster and sets
// bot_damage_factor to 1.5. See RuleTaskParse for the three source lists.
pub(super) fn mission_bot_roster(mission: &SingleMission, skill: usize) -> &[Vec<u8>] {
    &mission.bots[skill.min(2)]
}

pub(super) struct SinglePlayerLayout {
    pub(super) mission_label_x: f32,
    pub(super) mission_label_y: f32,
    pub(super) mission_label: Vec<u8>,
    pub(super) preview_x: f32,
    pub(super) preview_y: f32,
    pub(super) name_x: f32,
    pub(super) name_y: f32,
    pub(super) type_x: f32,
    pub(super) type_y: f32,
    pub(super) skill_label_x: f32,
    pub(super) skill_label_y: f32,
    pub(super) skill_label: Vec<u8>,
    pub(super) skill_x: f32,
    pub(super) skill_y: f32,
    pub(super) skill_w: f32,
    pub(super) desc_x: f32,
    pub(super) desc_y: f32,
    pub(super) desc_w: f32,
    pub(super) prev_btn: MenuButton,
    pub(super) next_btn: MenuButton,
    pub(super) start_btn: MenuButton,
    pub(super) close_btn: MenuButton,
}

pub(super) struct WelcomeLayout {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) title: Vec<u8>,
    pub(super) heading_x: f32,
    pub(super) heading_y: f32,
    pub(super) heading: Vec<u8>,
    pub(super) text1_x: f32,
    pub(super) text1_y: f32,
    pub(super) text1_w: f32,
    pub(super) text1: Vec<u8>,
    pub(super) text2_x: f32,
    pub(super) text2_y: f32,
    pub(super) text2_w: f32,
    pub(super) text2: Vec<u8>,
    pub(super) cb_x: f32,
    pub(super) cb_y: f32,
    pub(super) cb_w: f32,
    pub(super) cb_h: f32,
    pub(super) cb_label: Vec<u8>,
    pub(super) ok_btn: MenuButton,
}

pub(super) struct PauseMenuLayout {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) title: Vec<u8>,
    pub(super) buttons: [MenuButton; 4], // 0: Resume, 1: To Menu, 2: Settings, 3: Quit
}

/// Height of a `UIWindow` draggable title bar in `ShineEng.dll` (`UIWindowSetSizeAndLayout`,
/// `0x1003e810`: extra hit-test rects at `+0x138` and `+0x14c` get height `0x14`).
pub(super) const UI_TITLE_BAR_HEIGHT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UiDragTarget {
    SubWindow(usize),
    Welcome,
    PauseMenu,
    QuitConfirm,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UiDragState {
    pub(super) target: UiDragTarget,
    /// Window origin minus pointer position when the drag started
    /// (`DAT_1029e2d8` / `DAT_1029e2d4` in `UiComponentContainerPointerPress`, `0x1003b390`).
    pub(super) offset_x: f32,
    pub(super) offset_y: f32,
}

/// Inclusive point-in-rectangle check matching `UIPointInRectangleInclusive` (`0x10039af0`).
pub(super) fn point_in_rect_inclusive(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Hit-tests a window's 20px title bar (matching `UIWindowHitTestExtraRectangles`, `0x1003a600`).
pub(super) fn hit_test_title_bar(px: f32, py: f32, x: f32, y: f32, w: f32) -> bool {
    point_in_rect_inclusive(px, py, x, y, w, UI_TITLE_BAR_HEIGHT)
}

pub(super) struct MenuLayout {
    pub(super) win_x: f32,
    pub(super) win_y: f32,
    pub(super) win_w: f32,
    pub(super) win_h: f32,
    pub(super) win_title: Vec<u8>,
    pub(super) buttons: Vec<MenuButton>,
    pub(super) console_button: MenuButton,
    pub(super) sub_windows: [SubWindowRect; 5],
    pub(super) settings_buttons: Vec<MenuButton>,
    pub(super) single_player: SinglePlayerLayout,
    pub(super) welcome: WelcomeLayout,
    pub(super) pause_menu: PauseMenuLayout,
}

impl MenuLayout {
    pub(super) fn console_button_hit(&self, x: f32, y: f32, welcome_open: bool) -> bool {
        let cb = &self.console_button;
        let wel = &self.welcome;
        point_in_rect_inclusive(x, y, cb.x, cb.y, cb.w, cb.h)
            && !(welcome_open && point_in_rect_inclusive(x, y, wel.x, wel.y, wel.w, wel.h))
    }

    pub(super) fn sub_window_size(
        &self,
        idx: usize,
        settings_sub: Option<usize>,
        bindings_open: bool,
    ) -> (f32, f32) {
        let win = &self.sub_windows[idx.min(4)];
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
            if bindings_open { 260.0 } else { 240.0 }
        } else {
            win.h
        };
        (pw, ph)
    }

    /// Returns `(x, y, w, h)` for a sub-window, clamping the origin so wider panels
    /// (such as the combined Display + Advanced Graphics panel) stay visible on screen.
    pub(super) fn sub_window_rect(
        &self,
        idx: usize,
        settings_sub: Option<usize>,
        bindings_open: bool,
        screen_w: f32,
        screen_h: f32,
    ) -> (f32, f32, f32, f32) {
        let win = &self.sub_windows[idx.min(4)];
        let (pw, ph) = self.sub_window_size(idx, settings_sub, bindings_open);
        let px = win.x.min((screen_w - pw - 4.0).max(0.0)).max(0.0);
        let py = win.y.min((screen_h - ph - 4.0).max(0.0)).max(0.0);
        (px, py, pw, ph)
    }

    pub(super) fn move_sub_window_to(&mut self, idx: usize, new_x: f32, new_y: f32) {
        let idx = idx.min(4);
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

    pub(super) fn move_welcome_to(&mut self, new_x: f32, new_y: f32) {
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

    pub(super) fn move_pause_menu_to(&mut self, new_x: f32, new_y: f32) {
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
pub(super) struct LocalizationTable {
    entries: std::collections::HashMap<String, Vec<u8>>,
}

impl LocalizationTable {
    /// Opcode 04 uses single-pass $name$ expansion in the bitmap font's byte encoding.
    pub(super) fn demo_text(&self, bytes: &[u8]) -> Vec<u8> {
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

    pub(super) fn parse_section(bytes: &[u8], language: &str) -> Self {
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

    pub(super) fn load(language: &str) -> Self {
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

    pub(super) fn get_or<'a>(&'a self, key: &str, fallback: &'a [u8]) -> &'a [u8] {
        self.entries
            .get(&key.to_ascii_lowercase())
            .map(|v| v.as_slice())
            .unwrap_or(fallback)
    }
}

/// Resolves a data-relative path checking `Data/Localization/<language>/<rel_path>` first,
/// then falling back to `Data/<rel_path>`.
#[allow(dead_code)]
pub(super) fn resolve_localized_data_subpath(rel_path: &str, language: &str) -> Option<PathBuf> {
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
pub(super) struct CreditEntry {
    pub(super) name: Vec<u8>,
    pub(super) j1: Vec<u8>,
    pub(super) j2: Vec<u8>,
}

pub(super) fn parse_credits_ini(bytes: &[u8]) -> Vec<CreditEntry> {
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

pub(super) struct SubMenuData {
    pub(super) maps: Vec<String>,
    pub(super) custom_maps: Vec<crate::engine::custom_maps::CustomMapPack>,
    pub(super) selected_custom_map: usize,
    pub(super) custom_map_scroll: usize,
    pub(super) single_player_custom_tab: bool,
    pub(super) missions: Vec<SingleMission>,
    pub(super) selected_mission: usize,
    pub(super) unlocked_missions: std::collections::HashSet<Vec<u8>>,
    pub(super) bot_skill: usize,
    pub(super) bot_names: Vec<String>,
    pub(super) demos: Vec<String>,
    pub(super) selected_demo: usize,
    pub(super) demo_scroll: usize,
    pub(super) demo_timedemo: bool,
    pub(super) profiles: Vec<String>,
    pub(super) active_profile: String,
    pub(super) language: String,
    pub(super) available_languages: Vec<String>,
    pub(super) localization: LocalizationTable,
    pub(super) credits: Vec<CreditEntry>,
    pub(super) fullscreen: bool,
    pub(super) status_line: String,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct DisplaySettings {
    pub(super) vsync: bool,
    pub(super) linear_filter: bool,
    pub(super) lightmaps: bool,
    pub(super) fov: i32,
    pub(super) brightness: i32,
    pub(super) gl_backend: crate::frontend::gl_backend::GlBackendKind,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            vsync: true,
            linear_filter: true,
            lightmaps: true,
            fov: 75,
            brightness: 100,
            gl_backend: crate::frontend::gl_backend::GlBackendKind::default_for_platform(),
        }
    }
}

/// Convert the UI brightness percentage (`50..=150`) to an OG-equivalent
/// `vid_gamma` exponent (`0.5..=3.0`, where `100` -> `1.0` and `120` -> `1.8`).
pub(super) fn brightness_to_gamma(brightness: i32) -> f32 {
    let b = brightness.clamp(50, 150);
    if b <= 100 {
        0.5 + (b - 50) as f32 / 100.0
    } else {
        1.0 + (b - 100) as f32 / 25.0
    }
}

impl DisplaySettings {
    pub(super) fn from_shine_ini(cfg: &Config) -> Self {
        let mut settings = Self::default();
        if let Some(swap) = cfg.get(b"OpenGL", b"EXT_swapcontrol") {
            settings.vsync = parse_ini_flag(swap, settings.vsync);
        }
        if let Some(filter) = cfg.get(b"OpenGL", b"texturefilter")
            && let Ok(s) = std::str::from_utf8(filter)
        {
            let lower = s.trim().to_ascii_lowercase();
            if lower.contains("nearest") && !lower.starts_with("gl_linear") {
                settings.linear_filter = false;
            } else if lower.contains("linear") {
                settings.linear_filter = true;
            }
        }
        if let Some(gamma) = cfg.get(b"Video", b"gamma")
            && let Ok(s) = std::str::from_utf8(gamma)
            && let Ok(g) = s.trim().parse::<f32>()
            && g.is_finite()
        {
            // Exact inverse of brightness_to_gamma: 0.5..1.0 -> 50..100%, 1.0..3.0 -> 100..150%.
            let pct = if g < 1.0 {
                (50.0 + (g - 0.5) * 100.0).round() as i32
            } else {
                (100.0 + (g - 1.0) * 25.0).round() as i32
            };
            settings.brightness = pct.clamp(50, 150);
        }
        settings
    }

    #[cfg(test)]
    pub(super) fn parse(bytes: &[u8]) -> Self {
        Self::parse_with_default(bytes, Self::default())
    }

    pub(super) fn parse_with_default(bytes: &[u8], mut settings: Self) -> Self {
        let Ok(cfg) = Config::parse_text(bytes) else { return settings };
        let bool_value = |key: &[u8], default| match cfg.get(b"Display", key) {
            Some(b"0") => false,
            Some(b"1") => true,
            _ => default,
        };
        let bounded = |key: &[u8], default, min, max| {
            cfg.get(b"Display", key)
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|v| v.parse::<i32>().ok())
                .filter(|&v| (min..=max).contains(&v))
                .unwrap_or(default)
        };
        settings.vsync = bool_value(b"VSync", settings.vsync);
        settings.linear_filter = bool_value(b"LinearFilter", settings.linear_filter);
        settings.lightmaps = bool_value(b"Lightmaps", settings.lightmaps);
        settings.fov = bounded(b"FOV", settings.fov, 50, 120);
        settings.brightness = bounded(b"Brightness", settings.brightness, 50, 150);
        if let Some(renderer) = cfg.get(b"Display", b"Renderer")
            && let Ok(s) = std::str::from_utf8(renderer)
            && let Some(kind) = crate::frontend::gl_backend::GlBackendKind::parse_config(s)
        {
            settings.gl_backend = kind;
        }
        settings
    }

    pub(super) fn serialize(self) -> String {
        format!(
            "[Display]\nVSync={}\nLinearFilter={}\nLightmaps={}\nFOV={}\nBrightness={}\nRenderer={}\n",
            u8::from(self.vsync),
            u8::from(self.linear_filter),
            u8::from(self.lightmaps),
            self.fov,
            self.brightness,
            self.gl_backend.as_config_str(),
        )
    }
}

pub(super) fn parse_ini_flag(bytes: &[u8], default: bool) -> bool {
    let Ok(s) = std::str::from_utf8(bytes) else { return default };
    let trimmed = s.trim();
    if let Ok(v) = trimmed.parse::<f32>() && v.is_finite() {
        return v != 0.0;
    }
    default
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AdvancedGraphicsSettings {
    // Top 9 rows x 2 columns (Yes/No) matching RendWnd / Interface.ini RWL1..RWL24
    pub(super) sky_texture: bool,          // [Render] SkyFlat (0=Yes, 1=No)
    pub(super) lens_flares: bool,          // [Render] SunFlares (1=Yes, 0=No)
    pub(super) coronas: bool,              // [Render] Coronas (1=Yes, 0=No)
    pub(super) bump_mapping: bool,         // [Render] UseBumpmap (1=Yes, 0=No)
    pub(super) portals: bool,              // [Render] NoPortals (0=Yes, 1=No)
    pub(super) light_styles: bool,         // [Render] nolightstyles (0=Yes, 1=No)
    pub(super) tex_procedures: bool,       // [Render] texprocedures (1=Yes, 0=No)
    pub(super) show_fog: bool,             // [Render] NoFog (0=Yes, 1=No)
    pub(super) detail_textures: bool,      // [Render] DetailTextures (1=Yes, 0=No)
    pub(super) dynamic_lights: bool,       // [Render] DynamicLights (1=Yes, 0=No)
    pub(super) model_lighting: bool,       // [Render] nolightcalc (0=Yes, 1=No)
    pub(super) mip_mapping: bool,          // [Direct3D] usemipmapping / [OpenGL] texturefilter
    pub(super) compressed_textures: bool,  // [Render] CompressTextures (1=Yes, 0=No)
    pub(super) enhanced_shadows: bool,     // [Render] Shadows (1=Yes, 0=No)
    pub(super) anisotropic_filtering: bool,// [Render] Texture_Filter_Anisotropic (1=Yes, 0=No)
    pub(super) particles: bool,            // [Render] NoParticles (0=Yes, 1=No)
    pub(super) trees: bool,                // [Render] Trees (1=Yes, 0=No)
    pub(super) hw_lights: bool,            // [Render] HWLights (1=Yes, 0=No)
    // Bottom 6 rows (multi-choice)
    pub(super) mipmap_quality_high: bool,  // [Render] SimpleMipmaps (0=High, 1=Low)
    pub(super) texture_quality_high: bool, // [Render] texresolution (1=High, 0=Low)
    pub(super) trilinear_filter: bool,     // [OpenGL] texturefilter == GL_LINEAR_MIPMAP_LINEAR
    pub(super) world_detail: u8,           // [Render] CurveSubdivisions (2=High/0, 4=Medium/1, 6=Low/2)
    pub(super) fog_quality_high: bool,     // [Render] FogNoTess (0=High, 1=Low)
    pub(super) sky_quality_high: bool,     // [Render] SkyQuality (1=High, 0=Low)
}

impl Default for AdvancedGraphicsSettings {
    fn default() -> Self {
        Self {
            sky_texture: true,
            lens_flares: true,
            coronas: true,
            bump_mapping: false,
            portals: true,
            light_styles: true,
            tex_procedures: true,
            show_fog: true,
            detail_textures: true,
            dynamic_lights: true,
            model_lighting: true,
            mip_mapping: true,
            compressed_textures: false,
            enhanced_shadows: false,
            anisotropic_filtering: false,
            particles: true,
            trees: false,
            hw_lights: false,
            mipmap_quality_high: true,
            texture_quality_high: true,
            trilinear_filter: false,
            world_detail: 0,
            fog_quality_high: false,
            sky_quality_high: false,
        }
    }
}

impl AdvancedGraphicsSettings {
    /// High-quality graphics preset used as the default for WebGL 2.0 (`ShineWeb`) instead
    /// of inheriting low-spec 2001 defaults from a preloaded `Shine.ini`.
    #[cfg(any(target_os = "emscripten", test))]
    pub(super) fn high_preset() -> Self {
        Self {
            sky_texture: true,
            lens_flares: true,
            coronas: true,
            bump_mapping: true,
            portals: true,
            light_styles: true,
            tex_procedures: true,
            show_fog: true,
            detail_textures: true,
            dynamic_lights: true,
            model_lighting: true,
            mip_mapping: true,
            compressed_textures: false,
            enhanced_shadows: false,
            anisotropic_filtering: true,
            particles: true,
            trees: true,
            hw_lights: true,
            mipmap_quality_high: true,
            texture_quality_high: true,
            trilinear_filter: true,
            world_detail: 0, // High (CurveSubdivisions = 2)
            fog_quality_high: true,
            sky_quality_high: true,
        }
    }

    pub(super) fn from_shine_ini(cfg: &Config) -> Self {
        let mut s = Self::default();
        let flag = |sec: &[u8], key: &[u8], cur: bool| cfg.get(sec, key).map_or(cur, |v| parse_ini_flag(v, cur));
        s.sky_texture = !flag(b"Render", b"SkyFlat", !s.sky_texture);
        s.lens_flares = flag(b"Render", b"SunFlares", s.lens_flares);
        s.coronas = flag(b"Render", b"Coronas", s.coronas);
        s.bump_mapping = flag(b"Render", b"UseBumpmap", s.bump_mapping);
        s.portals = !flag(b"Render", b"NoPortals", !s.portals);
        s.light_styles = !flag(b"Render", b"nolightstyles", !s.light_styles);
        s.tex_procedures = flag(b"Render", b"texprocedures", s.tex_procedures);
        s.show_fog = !flag(b"Render", b"NoFog", !s.show_fog);
        s.detail_textures = flag(b"Render", b"DetailTextures", s.detail_textures);
        s.dynamic_lights = flag(b"Render", b"DynamicLights", s.dynamic_lights);
        s.model_lighting = !flag(b"Render", b"nolightcalc", !s.model_lighting);
        s.mip_mapping = flag(b"Direct3D", b"usemipmapping", s.mip_mapping);
        s.compressed_textures = flag(b"Render", b"CompressTextures", s.compressed_textures);
        s.enhanced_shadows = flag(b"Render", b"Shadows", s.enhanced_shadows);
        s.anisotropic_filtering = flag(b"Render", b"Texture_Filter_Anisotropic", s.anisotropic_filtering);
        s.particles = !flag(b"Render", b"NoParticles", !s.particles);
        s.trees = flag(b"Render", b"Trees", s.trees);
        s.hw_lights = flag(b"Render", b"HWLights", s.hw_lights);
        s.mipmap_quality_high = !flag(b"Render", b"SimpleMipmaps", !s.mipmap_quality_high);
        s.texture_quality_high = flag(b"Render", b"texresolution", s.texture_quality_high);
        if let Some(tf) = cfg.get(b"OpenGL", b"texturefilter").and_then(|v| std::str::from_utf8(v).ok()) {
            s.trilinear_filter = tf.trim().eq_ignore_ascii_case("GL_LINEAR_MIPMAP_LINEAR");
        }
        let subdiv = parse_ini_f32(cfg, b"Render", b"CurveSubdivisions", 4.0).round() as i32;
        s.world_detail = match subdiv {
            1 => 3,
            2 => 0,
            4 => 1,
            _ => 2,
        };
        s.fog_quality_high = !flag(b"Render", b"FogNoTess", !s.fog_quality_high);
        s.sky_quality_high = flag(b"Render", b"SkyQuality", s.sky_quality_high);
        s
    }

    pub(super) fn parse_with_default(bytes: &[u8], mut s: Self) -> Self {
        let Ok(cfg) = Config::parse_text(bytes) else { return s };
        let b = |key: &[u8], cur: bool| match cfg.get(b"AdvancedGraphics", key) {
            Some(b"0") => false,
            Some(b"1") => true,
            _ => cur,
        };
        s.sky_texture = b(b"SkyTexture", s.sky_texture);
        s.lens_flares = b(b"LensFlares", s.lens_flares);
        s.coronas = b(b"Coronas", s.coronas);
        s.bump_mapping = b(b"BumpMapping", s.bump_mapping);
        s.portals = b(b"Portals", s.portals);
        s.light_styles = b(b"LightStyles", s.light_styles);
        s.tex_procedures = b(b"TexProcedures", s.tex_procedures);
        s.show_fog = b(b"ShowFog", s.show_fog);
        s.detail_textures = b(b"DetailTextures", s.detail_textures);
        s.dynamic_lights = b(b"DynamicLights", s.dynamic_lights);
        s.model_lighting = b(b"ModelLighting", s.model_lighting);
        s.mip_mapping = b(b"MipMapping", s.mip_mapping);
        s.compressed_textures = b(b"CompressedTextures", s.compressed_textures);
        s.enhanced_shadows = b(b"EnhancedShadows", s.enhanced_shadows);
        s.anisotropic_filtering = b(b"AnisotropicFiltering", s.anisotropic_filtering);
        s.particles = b(b"Particles", s.particles);
        s.trees = b(b"Trees", s.trees);
        s.hw_lights = b(b"HWLights", s.hw_lights);
        s.mipmap_quality_high = b(b"MipmapQualityHigh", s.mipmap_quality_high);
        s.texture_quality_high = b(b"TextureQualityHigh", s.texture_quality_high);
        s.trilinear_filter = b(b"TrilinearFilter", s.trilinear_filter);
        if let Some(wd) = cfg.get(b"AdvancedGraphics", b"WorldDetail").and_then(|v| std::str::from_utf8(v).ok())
            && let Ok(v) = wd.trim().parse::<u8>()
            && v <= 3
        {
            s.world_detail = v;
        }
        s.fog_quality_high = b(b"FogQualityHigh", s.fog_quality_high);
        s.sky_quality_high = b(b"SkyQualityHigh", s.sky_quality_high);
        s
    }

    pub(super) fn serialize(self) -> String {
        format!(
            "[AdvancedGraphics]\nSkyTexture={}\nLensFlares={}\nCoronas={}\nBumpMapping={}\nPortals={}\nLightStyles={}\nTexProcedures={}\nShowFog={}\nDetailTextures={}\nDynamicLights={}\nModelLighting={}\nMipMapping={}\nCompressedTextures={}\nEnhancedShadows={}\nAnisotropicFiltering={}\nParticles={}\nTrees={}\nHWLights={}\nMipmapQualityHigh={}\nTextureQualityHigh={}\nTrilinearFilter={}\nWorldDetail={}\nFogQualityHigh={}\nSkyQualityHigh={}\n",
            u8::from(self.sky_texture),
            u8::from(self.lens_flares),
            u8::from(self.coronas),
            u8::from(self.bump_mapping),
            u8::from(self.portals),
            u8::from(self.light_styles),
            u8::from(self.tex_procedures),
            u8::from(self.show_fog),
            u8::from(self.detail_textures),
            u8::from(self.dynamic_lights),
            u8::from(self.model_lighting),
            u8::from(self.mip_mapping),
            u8::from(self.compressed_textures),
            u8::from(self.enhanced_shadows),
            u8::from(self.anisotropic_filtering),
            u8::from(self.particles),
            u8::from(self.trees),
            u8::from(self.hw_lights),
            u8::from(self.mipmap_quality_high),
            u8::from(self.texture_quality_high),
            u8::from(self.trilinear_filter),
            self.world_detail,
            u8::from(self.fog_quality_high),
            u8::from(self.sky_quality_high),
        )
    }
}

#[cfg(test)]
pub(super) fn native_advanced_graphics_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("advanced_graphics.ini"))
}

#[cfg(test)]
pub(super) fn save_advanced_graphics_settings(path: &Path, settings: AdvancedGraphicsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GameOptionsSettings {
    pub(super) target_id: bool,          // [Client] Identitytarget
    pub(super) bullet_marks: bool,       // [ClientGame] NoMarks (0=Yes, 1=No)
    pub(super) show_fps: bool,           // [Screen] drawfps
    pub(super) always_run: bool,         // [Client] AlwaysRun
    pub(super) show_blood: bool,         // [ClientGame] Blood
    pub(super) simple_items: bool,       // [ClientGame] IconItems
    pub(super) show_weapon: bool,        // [View] DrawGun
    pub(super) shell_ejection: bool,     // [ClientGame] cartridgeCaseTime (!=0 = Yes)
    pub(super) gibs: bool,               // [ClientGame] Gibs
    pub(super) water_splashes: bool,     // [ClientGame] nosplash (0=Yes, 1=No)
    pub(super) show_shadows: bool,       // [ClientGame] noshadows (0=Yes, 1=No)
    pub(super) smoke_trails: bool,       // [ClientGame] smoketrail (!=0 = Yes)
    pub(super) auto_switch_weapon: bool, // [Client] autoswitch
}

impl Default for GameOptionsSettings {
    fn default() -> Self {
        Self {
            target_id: true,
            bullet_marks: true,
            show_fps: false,
            always_run: true,
            show_blood: true,
            simple_items: false,
            show_weapon: true,
            shell_ejection: true,
            gibs: true,
            water_splashes: true,
            show_shadows: true,
            smoke_trails: false,
            auto_switch_weapon: false,
        }
    }
}

impl GameOptionsSettings {
    pub(super) fn from_shine_ini(cfg: &Config) -> Self {
        let mut s = Self::default();
        let flag = |sec: &[u8], key: &[u8], cur: bool| cfg.get(sec, key).map_or(cur, |v| parse_ini_flag(v, cur));
        s.target_id = flag(b"Client", b"Identitytarget", s.target_id);
        s.bullet_marks = !flag(b"ClientGame", b"NoMarks", !s.bullet_marks);
        s.show_fps = flag(b"Screen", b"drawfps", s.show_fps);
        s.always_run = flag(b"Client", b"AlwaysRun", s.always_run);
        s.show_blood = flag(b"ClientGame", b"Blood", s.show_blood);
        s.simple_items = flag(b"ClientGame", b"IconItems", s.simple_items);
        s.show_weapon = flag(b"View", b"DrawGun", s.show_weapon);
        s.shell_ejection = flag(b"ClientGame", b"cartridgeCaseTime", s.shell_ejection);
        s.gibs = flag(b"ClientGame", b"Gibs", s.gibs);
        s.water_splashes = !flag(b"ClientGame", b"nosplash", !s.water_splashes);
        s.show_shadows = !flag(b"ClientGame", b"noshadows", !s.show_shadows);
        s.smoke_trails = flag(b"ClientGame", b"smoketrail", s.smoke_trails);
        s.auto_switch_weapon = flag(b"Client", b"autoswitch", s.auto_switch_weapon);
        s
    }

    pub(super) fn parse_with_default(bytes: &[u8], mut s: Self) -> Self {
        let Ok(cfg) = Config::parse_text(bytes) else { return s };
        let b = |key: &[u8], cur: bool| match cfg.get(b"GameOptions", key) {
            Some(b"0") => false,
            Some(b"1") => true,
            _ => cur,
        };
        s.target_id = b(b"TargetId", s.target_id);
        s.bullet_marks = b(b"BulletMarks", s.bullet_marks);
        s.show_fps = b(b"ShowFps", s.show_fps);
        s.always_run = b(b"AlwaysRun", s.always_run);
        s.show_blood = b(b"ShowBlood", s.show_blood);
        s.simple_items = b(b"SimpleItems", s.simple_items);
        s.show_weapon = b(b"ShowWeapon", s.show_weapon);
        s.shell_ejection = b(b"ShellEjection", s.shell_ejection);
        s.gibs = b(b"Gibs", s.gibs);
        s.water_splashes = b(b"WaterSplashes", s.water_splashes);
        s.show_shadows = b(b"ShowShadows", s.show_shadows);
        s.smoke_trails = b(b"SmokeTrails", s.smoke_trails);
        s.auto_switch_weapon = b(b"AutoSwitchWeapon", s.auto_switch_weapon);
        s
    }

    pub(super) fn serialize(self) -> String {
        format!(
            "[GameOptions]\nTargetId={}\nBulletMarks={}\nShowFps={}\nAlwaysRun={}\nShowBlood={}\nSimpleItems={}\nShowWeapon={}\nShellEjection={}\nGibs={}\nWaterSplashes={}\nShowShadows={}\nSmokeTrails={}\nAutoSwitchWeapon={}\n",
            u8::from(self.target_id),
            u8::from(self.bullet_marks),
            u8::from(self.show_fps),
            u8::from(self.always_run),
            u8::from(self.show_blood),
            u8::from(self.simple_items),
            u8::from(self.show_weapon),
            u8::from(self.shell_ejection),
            u8::from(self.gibs),
            u8::from(self.water_splashes),
            u8::from(self.show_shadows),
            u8::from(self.smoke_trails),
            u8::from(self.auto_switch_weapon),
        )
    }
}

#[cfg(test)]
pub(super) fn native_game_options_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("game_options.ini"))
}

#[cfg(test)]
pub(super) fn save_game_options_settings(path: &Path, settings: GameOptionsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[cfg(test)]
pub(super) fn native_display_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("display.ini"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SkinDefinition {
    pub(super) model: Vec<u8>,
    pub(super) color: i32,
    pub(super) effector: Vec<u8>,
}

pub(super) fn parse_skins_ini(bytes: &[u8]) -> Vec<SkinDefinition> {
    let cfg = Config::parse_text_lenient(bytes);
    let total = cfg.get(b"TotalSkins", b"Num")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0)
        .min(128);
    let mut skins = Vec::new();
    for i in 0..total {
        let sec = format!("Skin{i}");
        let Some(raw_model) = cfg.get(sec.as_bytes(), b"Model") else { continue };
        let model = normalize_player_model_name(Some(raw_model));
        let color = cfg.get(sec.as_bytes(), b"Color")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        let effector = cfg.get(sec.as_bytes(), b"Effector")
            .map(|v| v.trim_ascii().to_vec())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| format!("{}Skin{color}", String::from_utf8_lossy(&model)).into_bytes());
        skins.push(SkinDefinition { model, color, effector });
    }
    skins
}

pub(super) fn unique_player_models(skins: &[SkinDefinition]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for s in skins {
        if !out.iter().any(|m| m.eq_ignore_ascii_case(&s.model)) {
            out.push(s.model.clone());
        }
    }
    out
}

pub(super) fn skin_colors_for_model(skins: &[SkinDefinition], model: &[u8]) -> Vec<i32> {
    let mut colors: Vec<i32> = skins
        .iter()
        .filter(|s| s.model.eq_ignore_ascii_case(model))
        .map(|s| s.color)
        .collect();
    colors.sort_unstable();
    colors.dedup();
    colors
}

pub(super) fn find_skin_effector(skins: &[SkinDefinition], model: &[u8], color: i32) -> Option<Vec<u8>> {
    skins
        .iter()
        .find(|s| s.model.eq_ignore_ascii_case(model) && s.color == color)
        .or_else(|| skins.iter().find(|s| s.model.eq_ignore_ascii_case(model)))
        .map(|s| s.effector.clone())
}

#[derive(Clone, Debug)]
pub(super) struct PlayerSetupSettings {
    pub(super) name: String,
    pub(super) model: Vec<u8>,
    pub(super) color: i32,
    pub(super) crosshair_type: u8,
}

impl PlayerSetupSettings {
    pub(super) fn from_shine_ini(cfg: &Config) -> Self {
        let name = cfg.get(b"Client", b"name")
            .and_then(|v| std::str::from_utf8(v).ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Player")
            .to_string();
        let model = normalize_player_model_name(cfg.get(b"Client", b"model"));
        let color = cfg.get(b"Client", b"color")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        let crosshair_type = cfg.get(b"Client", b"crosshairetype")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.trim().parse::<u8>().ok())
            .unwrap_or(3)
            .min(12);
        Self { name, model, color, crosshair_type }
    }

    pub(super) fn parse_with_default(bytes: &[u8], defaults: Self) -> Self {
        let Ok(cfg) = Config::parse_text(bytes) else { return defaults };
        let name = cfg.get(b"Client", b"name")
            .and_then(|v| std::str::from_utf8(v).ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(defaults.name);
        let model = cfg.get(b"Client", b"model")
            .map(|v| normalize_player_model_name(Some(v)))
            .unwrap_or(defaults.model);
        let color = cfg.get(b"Client", b"color")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(defaults.color);
        let crosshair_type = cfg.get(b"Client", b"crosshairetype")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.trim().parse::<u8>().ok())
            .unwrap_or(defaults.crosshair_type)
            .min(12);
        Self { name, model, color, crosshair_type }
    }

    pub(super) fn serialize(&self) -> String {
        format!(
            "[Client]\nname={}\nmodel={}\ncolor={}\ncrosshairetype={}\n",
            self.name,
            String::from_utf8_lossy(&self.model),
            self.color,
            self.crosshair_type
        )
    }
}

#[cfg(test)]
pub(super) fn native_player_setup_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("player.ini"))
}

#[cfg(test)]
pub(super) fn save_player_setup_settings(path: &Path, settings: &PlayerSetupSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[cfg(test)]
pub(super) fn save_display_settings(path: &Path, settings: DisplaySettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[derive(Clone, Copy, Debug)]
pub(super) struct AudioSettings {
    pub(super) music: u8,
    pub(super) effects: u8,
    pub(super) muted: bool,
    pub(super) sound_3d: bool,
    pub(super) reverse_stereo: bool,
    pub(super) cd_audio: bool,
}

impl AudioSettings {
    pub(super) fn parse(bytes: &[u8], defaults: Self) -> Self {
        let Ok(cfg) = Config::parse_text(bytes) else { return defaults };
        let volume = |key: &[u8], default| cfg.get(b"Audio", key)
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|&v| v <= 100)
            .unwrap_or(default);
        let flag = |key: &[u8], default| match cfg.get(b"Audio", key) {
            Some(b"0") => false,
            Some(b"1") => true,
            _ => default,
        };
        Self {
            music: volume(b"Music", defaults.music),
            effects: volume(b"Effects", defaults.effects),
            muted: flag(b"Mute", defaults.muted),
            sound_3d: flag(b"Sound3D", defaults.sound_3d),
            reverse_stereo: flag(b"ReverseStereo", defaults.reverse_stereo),
            cd_audio: flag(b"CDAudio", defaults.cd_audio),
        }
    }

    pub(super) fn serialize(self) -> String {
        format!(
            "[Audio]\nMusic={}\nEffects={}\nMute={}\nSound3D={}\nReverseStereo={}\nCDAudio={}\n",
            self.music,
            self.effects,
            u8::from(self.muted),
            u8::from(self.sound_3d),
            u8::from(self.reverse_stereo),
            u8::from(self.cd_audio),
        )
    }

    pub(super) fn effective(self, volume: u8) -> f32 {
        if self.muted { 0.0 } else { f32::from(volume) / 100.0 }
    }

    pub(super) fn effective_music(self) -> f32 {
        if self.muted || !self.cd_audio { 0.0 } else { f32::from(self.music) / 100.0 }
    }
}

pub(super) const SOUND_PANEL_H: f32 = 296.0;
pub(super) const SOUND_ROW_X: f32 = 12.0;
pub(super) const SOUND_ROW_W: f32 = 236.0;
pub(super) const SOUND_ROW_H: f32 = 24.0;
pub(super) const SOUND_ROW_START_Y: f32 = 60.0;
pub(super) const SOUND_ROW_STEP_Y: f32 = 28.0;
pub(super) const SOUND_ROW_COUNT: usize = 6;
pub(super) const SOUND_STATUS_OFFSET_FROM_BOTTOM: f32 = 52.0;
pub(super) const SETTINGS_BACK_BTN_X: f32 = 12.0;
pub(super) const SETTINGS_BACK_BTN_W: f32 = 100.0;
pub(super) const SETTINGS_BACK_BTN_H: f32 = 22.0;
pub(super) const SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM: f32 = 32.0;

pub(super) fn sound_settings_row_rect(row: usize) -> (f32, f32, f32, f32) {
    (
        SOUND_ROW_X,
        SOUND_ROW_START_Y + row as f32 * SOUND_ROW_STEP_Y,
        SOUND_ROW_W,
        SOUND_ROW_H,
    )
}

pub(super) fn sound_settings_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(SOUND_ROW_X..=SOUND_ROW_X + SOUND_ROW_W).contains(&x) || y < SOUND_ROW_START_Y {
        return None;
    }
    let row = ((y - SOUND_ROW_START_Y) / SOUND_ROW_STEP_Y) as usize;
    if row >= SOUND_ROW_COUNT || (y - SOUND_ROW_START_Y) % SOUND_ROW_STEP_Y > SOUND_ROW_H {
        return None;
    }
    Some((row, x >= SOUND_ROW_X + SOUND_ROW_W * 0.5))
}

#[cfg(test)]
pub(super) fn native_audio_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("audio.ini"))
}

#[cfg(test)]
pub(super) fn save_audio_settings(path: &Path, settings: AudioSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

pub(super) fn audio_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(12.0..=248.0).contains(&x) || y < 60.0 { return None; }
    let row = ((y - 60.0) / 28.0) as usize;
    if row >= 3 || (y - 60.0) % 28.0 > 24.0 { return None; }
    Some((row, x >= 130.0))
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ControlsSettings {
    pub(super) sensitivity: u16,
    pub(super) invert_y: bool,
    pub(super) capture_mouse: bool,
    pub(super) keys: [u32; 6],
}

pub(super) const BIND_NAMES: [&str; 6] = ["Forward", "Backward", "Left", "Right", "Jump", "Fly down"];
pub(super) const BIND_KEYS: [&[u8]; 6] = [b"Forward", b"Backward", b"Left", b"Right", b"Jump", b"FlyDown"];
pub(super) const DEFAULT_BINDINGS: [u32; 6] = [SDLK_W, SDLK_S, SDLK_A, SDLK_D, SDLK_SPACE, SDLK_C];

pub(super) fn bindable_key(key: u32) -> bool {
    (u32::from(b'a')..=u32::from(b'z')).contains(&key) || key == SDLK_SPACE
}

pub(super) fn binding_label(key: u32) -> String {
    if key == SDLK_SPACE { "Space".into() } else { (key as u8 as char).to_ascii_uppercase().to_string() }
}

impl Default for ControlsSettings {
    fn default() -> Self {
        Self { sensitivity: 100, invert_y: false, capture_mouse: true, keys: DEFAULT_BINDINGS }
    }
}

impl ControlsSettings {
    pub(super) fn parse(bytes: &[u8]) -> Self {
        let defaults = Self::default();
        let Ok(cfg) = Config::parse_text(bytes) else { return defaults };
        let sensitivity = cfg.get(b"Controls", b"Sensitivity")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|&v| (25..=300).contains(&v))
            .unwrap_or(defaults.sensitivity);
        let boolean = |key: &[u8], default| match cfg.get(b"Controls", key) {
            Some(b"0") => false,
            Some(b"1") => true,
            _ => default,
        };
        let mut keys = defaults.keys;
        for (i, key) in BIND_KEYS.iter().enumerate() {
            if let Some(value) = cfg.get(b"Controls", key) {
                keys[i] = std::str::from_utf8(value).ok()
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|&v| bindable_key(v))
                    .unwrap_or(defaults.keys[i]);
            }
        }
        if keys.iter().enumerate().any(|(i, key)| keys[..i].contains(key)) { keys = defaults.keys; }
        Self {
            sensitivity,
            invert_y: boolean(b"InvertY", defaults.invert_y),
            capture_mouse: boolean(b"CaptureMouse", defaults.capture_mouse),
            keys,
        }
    }

    pub(super) fn serialize(self) -> String {
        let mut text = format!("[Controls]\nSensitivity={}\nInvertY={}\nCaptureMouse={}\n",
            self.sensitivity, u8::from(self.invert_y), u8::from(self.capture_mouse));
        for (name, key) in BIND_KEYS.iter().zip(self.keys) {
            text.push_str(&format!("{}={key}\n", std::str::from_utf8(name).unwrap()));
        }
        text
    }

    pub(super) fn rebind(&mut self, action: usize, key: u32) {
        if let Some(other) = self.keys.iter().position(|&old| old == key) {
            self.keys.swap(action, other);
        } else {
            self.keys[action] = key;
        }
    }

    pub(super) fn look(self, yaw: f32, pitch: f32, dx: f32, dy: f32) -> (f32, f32) {
        let scale = 0.22 * f32::from(self.sensitivity) / 100.0;
        let vertical = if self.invert_y { -dy } else { dy };
        ((yaw - dx * scale) % 360.0, (pitch + vertical * scale).clamp(-89.0, 89.0))
    }
}

#[cfg(test)]
pub(super) fn native_controls_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("controls.ini"))
}

#[cfg(test)]
pub(super) fn save_controls_settings(path: &Path, settings: ControlsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

// Unified Display + Advanced Graphics panel layout constants.
pub(super) const DISPLAY_PANEL_W: f32 = 816.0;
pub(super) const DISPLAY_PANEL_H: f32 = 384.0;
pub(super) const DISPLAY_DIVIDER_X: f32 = 260.0;
pub(super) const DISPLAY_ADV_X: f32 = 274.0;
pub(super) const DISPLAY_SLIDER_ROW_X: f32 = 12.0;
pub(super) const DISPLAY_SLIDER_ROW_W: f32 = 236.0;
// Leave 5 px between the fallback font's 70 px "Brightness" label and the thumb.
pub(super) const DISPLAY_SLIDER_TRACK_OFFSET_X: f32 = 86.0;
pub(super) const DISPLAY_SLIDER_TRACK_W: f32 = 96.0;
pub(super) const DISPLAY_SLIDER_THUMB_W: f32 = 10.0;
pub(super) const ADV_CHECKBOX_TEXT_OFFSET: f32 = 18.0; // 12px box + 6px gap
pub(super) const ADV_LEFT_LABELS: [&[u8]; 9] = [
    b"Sky Texture",
    b"Coronas",
    b"Portals",
    b"Texture Procedures",
    b"Detail Textures",
    b"Model Lighting",
    b"Compressed Textures",
    b"Anisotropic Filter",
    b"Trees",
];
pub(super) const ADV_RIGHT_LABELS: [&[u8]; 9] = [
    b"Lens Flares",
    b"Bump-mapping",
    b"Light Styles",
    b"Show Fog",
    b"Dynamic Lights",
    b"Mip-mapping",
    b"Enhanced Shadows",
    b"Particles",
    b"Hardware Lights",
];
pub(super) const ADV_BOTTOM_LABELS: [&[u8]; 6] = [
    b"Mip-Map Quality",
    b"Texture Quality",
    b"Texture Filtering",
    b"World Detail",
    b"Fog Quality",
    b"Sky Quality",
];

/// Computed column offsets (relative to `adv_x`) for the Advanced Graphics pane,
/// sized dynamically from bitmap font metrics so localized labels never overlap checkboxes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AdvancedGraphicsLayout {
    pub(super) left_yes_x: f32,
    pub(super) left_no_x: f32,
    pub(super) right_label_x: f32,
    pub(super) right_yes_x: f32,
    pub(super) right_no_x: f32,
    pub(super) yes_hit_w: f32,
    pub(super) no_hit_w: f32,
    pub(super) quality_opt_x: f32,
    pub(super) quality_opt_step: f32,
    pub(super) panel_w: f32,
}

impl AdvancedGraphicsLayout {
    pub(super) fn compute(
        measure: impl Fn(&[u8]) -> f32,
        yes_lbl: &[u8],
        no_lbl: &[u8],
        low_lbl: &[u8],
        med_lbl: &[u8],
        high_lbl: &[u8],
    ) -> Self {
        let label_pad = 14.0;
        let opt_gap = 10.0;
        let col_gap = 18.0;

        let max_left_lbl = ADV_LEFT_LABELS.iter().map(|l| measure(l)).fold(0.0f32, f32::max);
        let max_right_lbl = ADV_RIGHT_LABELS.iter().map(|l| measure(l)).fold(0.0f32, f32::max);
        let max_bottom_lbl = ADV_BOTTOM_LABELS.iter().map(|l| measure(l)).fold(0.0f32, f32::max);

        let left_yes_x = (max_left_lbl + label_pad).max(158.0);
        let yes_total_w = ADV_CHECKBOX_TEXT_OFFSET + measure(yes_lbl).max(24.0);
        let no_total_w = ADV_CHECKBOX_TEXT_OFFSET + measure(no_lbl).max(20.0);
        let left_no_x = left_yes_x + yes_total_w + opt_gap;
        let right_label_x = (left_no_x + no_total_w + col_gap).max(268.0);
        let right_yes_x = (right_label_x + max_right_lbl + label_pad).max(right_label_x + 150.0);
        let right_no_x = right_yes_x + yes_total_w + opt_gap;

        let quality_opt_x = left_yes_x.max(max_bottom_lbl + label_pad);
        let max_opt_text = [b"Trilinear".as_slice(), b"Bilinear".as_slice(), b"Ultra".as_slice(), low_lbl, med_lbl, high_lbl]
            .iter()
            .map(|l| measure(l))
            .fold(0.0f32, f32::max);
        let quality_opt_step = (ADV_CHECKBOX_TEXT_OFFSET + max_opt_text + opt_gap).max(88.0);

        let right_end = right_no_x + no_total_w;
        let quality_end = quality_opt_x + 3.0 * quality_opt_step + ADV_CHECKBOX_TEXT_OFFSET + max_opt_text;
        let content_w = right_end.max(quality_end);
        let panel_w = (DISPLAY_ADV_X + content_w + 16.0).max(DISPLAY_PANEL_W);

        Self {
            left_yes_x,
            left_no_x,
            right_label_x,
            right_yes_x,
            right_no_x,
            yes_hit_w: yes_total_w.max(46.0),
            no_hit_w: no_total_w.max(46.0),
            quality_opt_x,
            quality_opt_step,
            panel_w,
        }
    }

    pub(super) fn from_font_and_loc(
        font: Option<&BitmapFont>,
        loc: &LocalizationTable,
    ) -> Self {
        let yes_lbl = loc.get_or("Yes", b"Yes");
        let no_lbl = loc.get_or("No", b"No");
        let low_lbl = loc.get_or("VSmall", b"Low");
        let med_lbl = loc.get_or("VMed", b"Medium");
        let high_lbl = loc.get_or("VHigh", b"High");
        Self::compute(
            |text| {
                font.map_or(text.len() as f32 * 6.5, |f| {
                    super::gl_textures::measure_bitmap_text_width(f, text, 1.0)
                })
            },
            yes_lbl,
            no_lbl,
            low_lbl,
            med_lbl,
            high_lbl,
        )
    }
}

/// Computes slider track `(offset_x, track_w)` so the label, thumb, and value readout
/// never overlap even with longer localized labels.
#[cfg(test)]
pub(super) fn slider_track_layout(row_w: f32, label_w: f32, value_w: f32) -> (f32, f32) {
    let half_thumb = DISPLAY_SLIDER_THUMB_W * 0.5;
    let min_offset = (6.0 + label_w + 8.0 + half_thumb).max(DISPLAY_SLIDER_TRACK_OFFSET_X);
    let max_track_end = (row_w - 6.0 - value_w - 8.0 - half_thumb).min(DISPLAY_SLIDER_TRACK_OFFSET_X + DISPLAY_SLIDER_TRACK_W);
    let track_w = (max_track_end - min_offset).max(32.0);
    (min_offset, track_w)
}
pub(super) const FOV_MIN: i32 = 50;
pub(super) const FOV_MAX: i32 = 120;
pub(super) const BRIGHTNESS_MIN: i32 = 50;
pub(super) const BRIGHTNESS_MAX: i32 = 150;

pub(super) const RES_DROPDOWN_X: f32 = 12.0;
pub(super) const RES_DROPDOWN_Y: f32 = 60.0 + 24.0; // directly beneath display row 1
pub(super) const RES_DROPDOWN_W: f32 = 236.0;
pub(super) const RES_DROPDOWN_ITEM_H: f32 = 20.0;
pub(super) const RES_DROPDOWN_MAX_VISIBLE: usize = 10;
pub(super) const RES_DROPDOWN_SCROLLBAR_W: f32 = 12.0;

pub(super) fn resolution_dropdown_rect(px: f32, py: f32, total_items: usize) -> (f32, f32, f32, f32, usize) {
    let visible = total_items.min(RES_DROPDOWN_MAX_VISIBLE).max(1);
    (
        px + RES_DROPDOWN_X,
        py + RES_DROPDOWN_Y,
        RES_DROPDOWN_W,
        visible as f32 * RES_DROPDOWN_ITEM_H,
        visible,
    )
}

/// Returns `(sb_x, sb_y, sb_w, sb_h, thumb_y, thumb_h)` when the dropdown is scrollable.
pub(super) fn resolution_dropdown_scrollbar_rect(
    px: f32,
    py: f32,
    total_items: usize,
    scroll: usize,
) -> Option<(f32, f32, f32, f32, f32, f32)> {
    let (dx, dy, dw, dh, visible) = resolution_dropdown_rect(px, py, total_items);
    if total_items <= visible {
        return None;
    }
    let sb_x = dx + dw - RES_DROPDOWN_SCROLLBAR_W;
    let sb_y = dy + 1.0;
    let sb_w = RES_DROPDOWN_SCROLLBAR_W - 1.0;
    let sb_h = (dh - 2.0).max(1.0);
    let track_h = (sb_h - 2.0).max(1.0);
    let thumb_h = ((visible as f32 / total_items as f32) * track_h).max(16.0).min(track_h);
    let travel = (track_h - thumb_h).max(0.0);
    let max_scroll = total_items - visible;
    let frac = if max_scroll > 0 {
        scroll.min(max_scroll) as f32 / max_scroll as f32
    } else {
        0.0
    };
    let thumb_y = sb_y + 1.0 + travel * frac;
    Some((sb_x, sb_y, sb_w, sb_h, thumb_y, thumb_h))
}

pub(super) fn resolution_dropdown_scroll_from_y(
    thumb_top_y: f32,
    sb_y: f32,
    sb_h: f32,
    thumb_h: f32,
    total_items: usize,
    visible: usize,
) -> usize {
    if total_items <= visible {
        return 0;
    }
    let track_h = (sb_h - 2.0).max(1.0);
    let travel = (track_h - thumb_h).max(0.0);
    if travel <= 0.0 {
        return 0;
    }
    let max_scroll = total_items - visible;
    let frac = ((thumb_top_y - (sb_y + 1.0)) / travel).clamp(0.0, 1.0);
    (frac * max_scroll as f32).round() as usize
}

pub(super) fn resolution_dropdown_hit(
    vx: f32,
    vy: f32,
    px: f32,
    py: f32,
    total_items: usize,
    scroll: usize,
) -> Option<usize> {
    if total_items == 0 {
        return None;
    }
    let (dx, dy, dw, dh, visible) = resolution_dropdown_rect(px, py, total_items);
    let item_right = if total_items > visible {
        dx + dw - RES_DROPDOWN_SCROLLBAR_W
    } else {
        dx + dw
    };
    if vx < dx || vx >= item_right || vy < dy || vy >= dy + dh {
        return None;
    }
    let max_scroll = total_items.saturating_sub(visible);
    let clamped_scroll = scroll.min(max_scroll);
    let row = ((vy - dy) / RES_DROPDOWN_ITEM_H) as usize;
    let idx = clamped_scroll + row;
    (idx < total_items).then_some(idx)
}

// Player Setup panel layout constants (matching & extending OG `UI_PlayerSettings_OG.jpg`).
pub(super) const PLAYER_PANEL_W: f32 = 460.0;
pub(super) const PLAYER_PANEL_H: f32 = 336.0;
pub(super) const PLAYER_LEFT_X: f32 = 12.0;
pub(super) const PLAYER_LEFT_W: f32 = 184.0;
pub(super) const PLAYER_PROFILE_Y: f32 = 28.0;
pub(super) const PLAYER_LANG_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 46.0, PLAYER_LEFT_W, 22.0);
pub(super) const PLAYER_NAME_LABEL_Y: f32 = 76.0;
pub(super) const PLAYER_NAME_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 92.0, PLAYER_LEFT_W, 22.0);
pub(super) const PLAYER_MODEL_LABEL_Y: f32 = 122.0;
pub(super) const PLAYER_MODEL_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 138.0, PLAYER_LEFT_W, 24.0);
pub(super) const PLAYER_COLOR_LABEL_Y: f32 = 170.0;
pub(super) const PLAYER_COLOR_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 186.0, PLAYER_LEFT_W, 24.0);
pub(super) const PLAYER_CROSSHAIR_LABEL_Y: f32 = 220.0;
pub(super) const PLAYER_CROSSHAIR_PREVIEW_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 238.0, 44.0, 44.0);
pub(super) const PLAYER_CROSSHAIR_SLIDER_RECT: (f32, f32, f32, f32) = (64.0, 248.0, 132.0, 24.0);
pub(super) const PLAYER_CROSSHAIR_TRACK_OFFSET_X: f32 = 8.0;
pub(super) const PLAYER_CROSSHAIR_TRACK_W: f32 = 84.0;
pub(super) const PLAYER_PREVIEW_RECT: (f32, f32, f32, f32) = (212.0, 30.0, 236.0, 228.0);
pub(super) const PLAYER_PREVIEW_CAPTION_Y: f32 = 264.0;
pub(super) const PLAYER_OK_BTN_RECT: (f32, f32, f32, f32) = (PLAYER_PANEL_W - 112.0, PLAYER_PANEL_H - SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM, 100.0, SETTINGS_BACK_BTN_H);
pub(super) const PLAYER_STATUS_POS: (f32, f32) = (122.0, PLAYER_PANEL_H - 28.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ActiveSlider {
    Fov,
    Brightness,
    Music,
    Effects,
    Crosshair,
}

impl ActiveSlider {
    pub(super) fn range(self) -> (i32, i32) {
        match self {
            Self::Fov => (FOV_MIN, FOV_MAX),
            Self::Brightness => (BRIGHTNESS_MIN, BRIGHTNESS_MAX),
            Self::Music | Self::Effects => (0, 100),
            Self::Crosshair => (0, 12),
        }
    }

    pub(super) fn is_display(self) -> bool {
        matches!(self, Self::Fov | Self::Brightness)
    }

    pub(super) fn is_audio(self) -> bool {
        matches!(self, Self::Music | Self::Effects)
    }
}

pub(super) fn slider_fraction(value: i32, min: i32, max: i32) -> f32 {
    if max <= min {
        return 0.0;
    }
    ((value.clamp(min, max) - min) as f32 / (max - min) as f32).clamp(0.0, 1.0)
}

pub(super) fn slider_value_from_x(mouse_x: f32, track_x: f32, track_w: f32, min: i32, max: i32) -> i32 {
    if track_w <= 0.0 || max <= min {
        return min;
    }
    let t = ((mouse_x - track_x) / track_w).clamp(0.0, 1.0);
    (min as f32 + t * (max - min) as f32).round() as i32
}

// The display panel has eight 24-pixel rows, each with a small gap.
pub(super) fn display_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(12.0..=248.0).contains(&x) || y < 32.0 { return None; }
    let row = ((y - 32.0) / 28.0) as usize;
    if row >= 8 || (y - 32.0) % 28.0 > 24.0 { return None; }
    Some((row, x >= 130.0))
}

pub(super) fn scan_extension(dir: Option<PathBuf>, ext: &str) -> Vec<String> {
    let Some(dir) = dir else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut items: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.to_ascii_lowercase().ends_with(ext) {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    items.sort_by_key(|a| a.to_ascii_lowercase());
    items
}

pub(super) fn load_sub_menu_data(fullscreen: bool, language: &str, custom_maps_config: Option<&str>) -> SubMenuData {
    let maps = scan_extension(find_data_subdir("Maps"), ".slv");
    let base_data = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf));
    let custom_roots = crate::engine::custom_maps::discover_custom_map_roots(
        base_data.as_deref(),
        custom_maps_config,
    );
    let custom_maps = crate::engine::custom_maps::discover_custom_maps(&custom_roots);
    if !custom_maps.is_empty() {
        crate::frontend::log_line(&format!(
            "Shine: discovered {} custom map(s) across {} root(s)",
            custom_maps.len(),
            custom_roots.len()
        ));
    }
    let demos = scan_extension(find_data_subdir("Demos"), ".sdm");
    let bots_bytes = std::fs::read("bots.ini").ok();
    let (_, bots) = load_bot_definitions(bots_bytes.as_deref());
    let bot_names = bots
        .into_iter()
        .map(|b| String::from_utf8_lossy(&b.name).into_owned())
        .collect();

    let profiles_bytes = std::fs::read("Profiles.ini").unwrap_or_default();
    let profiles_cfg = Config::parse_text(&profiles_bytes).unwrap_or_else(|_| Config::parse_text(b"").unwrap());
    let active_profile = profiles_cfg
        .get(b"CurProfile", b"Profile")
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_else(|| "Shine".to_string());
    let mut profiles: Vec<String> = profiles_cfg
        .entries(b"Users")
        .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
        .collect();
    if profiles.is_empty() {
        profiles.push(active_profile.clone());
    }

    let mut language = if language.trim().is_empty() {
        "English".to_string()
    } else {
        language.trim().to_string()
    };
    let mut available_languages: Vec<String> = Vec::new();
    for path in ["Strings.ini", "Bin/Strings.ini", "../Bin/Strings.ini"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let t = line.trim();
                if let Some(sec) = t.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    let s = sec.trim().to_string();
                    if !s.is_empty() && !available_languages.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                        available_languages.push(s);
                    }
                }
            }
            break;
        }
    }
    if available_languages.is_empty() {
        available_languages.push("English".to_string());
    }
    if !available_languages.iter().any(|x| x.eq_ignore_ascii_case(&language)) {
        available_languages.push(language.clone());
    }
    if let Some(canon) = available_languages.iter().find(|x| x.eq_ignore_ascii_case(&language)) {
        language = canon.clone();
    }

    let scripts_dir = find_data_subdir("Scripts");
    let mut missions = parse_single_missions_for_language(scripts_dir.as_deref(), &language);
    if missions.is_empty() {
        for map_file in &maps {
            let map = map_file
                .strip_suffix(".slv")
                .or_else(|| map_file.strip_suffix(".SLV"))
                .unwrap_or(map_file)
                .as_bytes()
                .to_vec();
            missions.push(SingleMission {
                map: map.clone(),
                desc_map: map,
                task_type: b"Deathmatch".to_vec(),
                profile: Vec::new(),
                mod_game: Vec::new(),
                score_limit: None,
                time_limit_minutes: None,
                description: Vec::new(),
                bots: Default::default(),
            });
        }
    }

    let mut unlocked_missions = std::collections::HashSet::new();
    if let Some(first) = missions.first() { unlocked_missions.insert(mission_progress_key(first).to_vec()); }
    if let Some(dir) = native_progress_dir() {
        for mission in &missions {
            if mission_unlock_path(&dir, mission_progress_key(mission)).is_file() {
                unlocked_missions.insert(mission_progress_key(mission).to_vec());
            }
        }
    }

    let localization = LocalizationTable::load(&language);
    let credits = parse_credits_ini(&read_localized_bin_file("credits.ini", &language));
    SubMenuData {
        maps,
        custom_maps,
        selected_custom_map: 0,
        custom_map_scroll: 0,
        single_player_custom_tab: false,
        missions,
        selected_mission: 0,
        unlocked_missions,
        bot_skill: 0,
        bot_names,
        demos,
        selected_demo: 0,
        demo_scroll: 0,
        demo_timedemo: false,
        profiles,
        active_profile,
        language,
        available_languages,
        localization,
        credits,
        fullscreen,
        status_line: String::new(),
    }
}

pub(super) fn read_script_file_ci(scripts_dir: &Path, filename: &str) -> Option<Vec<u8>> {
    let direct = scripts_dir.join(filename);
    if let Ok(bytes) = std::fs::read(&direct) {
        return Some(bytes);
    }
    let target = filename.trim();
    let Ok(entries) = std::fs::read_dir(scripts_dir) else { return None };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case(target) {
            return std::fs::read(entry.path()).ok();
        }
    }
    None
}

pub(super) fn trim_ascii_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some(&b) = bytes.first() {
        if b.is_ascii_whitespace() {
            bytes = &bytes[1..];
        } else {
            break;
        }
    }
    while let Some(&b) = bytes.last() {
        if b.is_ascii_whitespace() {
            bytes = &bytes[..bytes.len() - 1];
        } else {
            break;
        }
    }
    bytes
}

pub(super) fn extract_quoted_or_eq_bytes(line: &[u8]) -> Option<&[u8]> {
    if let Some(q1) = line.iter().position(|&b| b == b'\'') {
        let rest = &line[q1 + 1..];
        if let Some(q2) = rest.iter().position(|&b| b == b'\'') {
            return Some(&rest[..q2]);
        }
    }
    if let Some(eq) = line.iter().position(|&b| b == b'=') {
        return Some(trim_ascii_bytes(&line[eq + 1..]));
    }
    None
}

pub(super) fn strip_comment_bytes(line: &[u8]) -> &[u8] {
    for i in 0..line.len().saturating_sub(1) {
        if line[i] == b'/' && line[i + 1] == b'/' {
            return trim_ascii_bytes(&line[..i]);
        }
    }
    trim_ascii_bytes(line)
}

pub(super) fn read_script_file_ci_for_language(scripts_dir: &Path, filename: &str, language: &str) -> Option<Vec<u8>> {
    if let Some(data_dir) = scripts_dir.parent() {
        let loc_scripts = data_dir.join("Localization").join(language).join("Scripts");
        if loc_scripts.is_dir() {
            if let Some(bytes) = read_script_file_ci(&loc_scripts, filename) {
                return Some(bytes);
            }
        }
    }
    read_script_file_ci(scripts_dir, filename)
}

#[allow(dead_code)]
pub(super) fn parse_single_missions(scripts_dir: Option<&Path>) -> Vec<SingleMission> {
    parse_single_missions_for_language(scripts_dir, "English")
}

pub(super) fn parse_single_missions_for_language(scripts_dir: Option<&Path>, language: &str) -> Vec<SingleMission> {
    let Some(dir) = scripts_dir else { return Vec::new() };
    let Some(bytes) = read_script_file_ci_for_language(dir, "SingleRules.scr", language) else { return Vec::new() };
    let profiles = parse_mission_limits(&bytes);
    let mut missions = Vec::new();
    let mut current: Option<SingleMission> = None;

    for raw_line in bytes.split(|&b| b == b'\n') {
        let line = strip_comment_bytes(raw_line);
        if line.is_empty() {
            continue;
        }
        if line.starts_with(b".Task") {
            current = Some(SingleMission {
                map: Vec::new(),
                desc_map: Vec::new(),
                task_type: b"Deathmatch".to_vec(),
                profile: Vec::new(),
                mod_game: Vec::new(),
                score_limit: None,
                time_limit_minutes: None,
                description: Vec::new(),
                bots: Default::default(),
            });
            continue;
        }
        if let Some(m) = &mut current {
            if line == b"}" {
                if !m.map.is_empty() {
                    if m.desc_map.is_empty() {
                        m.desc_map = m.map.clone();
                    }
                    let limits = profiles.iter().find(|p| p.name.eq_ignore_ascii_case(&m.profile));
                    m.score_limit = mission_score_limit(&m.task_type, limits);
                    m.time_limit_minutes = limits.and_then(|p| p.time_limit);
                    m.mod_game = limits.map(|p| p.mod_game.clone()).unwrap_or_default();
                    missions.push(current.take().unwrap());
                } else {
                    current = None;
                }
                continue;
            }
            let field_val = |prefix: &[u8]| line.strip_prefix(prefix).and_then(extract_quoted_or_eq_bytes);
            if let Some(file) = field_val(b"Description") {
                let file_str = String::from_utf8_lossy(file);
                if let Some(desc_bytes) = read_script_file_ci_for_language(dir, &file_str, language) {
                    let cleaned: Vec<u8> = desc_bytes.into_iter().filter(|&b| b != b'\r').collect();
                    m.description = trim_ascii_bytes(&cleaned).to_vec();
                }
            } else if let Some(tt) = field_val(b"TaskType") {
                m.task_type = tt.to_vec();
            } else if let Some(profile) = field_val(b"Profile") {
                m.profile = profile.to_vec();
            } else if let Some(map) = field_val(b"Map") {
                m.map = map.to_vec();
            } else if let Some(dm) = field_val(b"DescMap") {
                m.desc_map = dm.to_vec();
            } else if let Some(b) = field_val(b"BotEasy") {
                m.bots[0].push(b.to_vec());
            } else if let Some(b) = field_val(b"BotMedium") {
                m.bots[1].push(b.to_vec());
            } else if let Some(b) = field_val(b"BotHard") {
                m.bots[2].push(b.to_vec());
            } else if let Some(b) = field_val(b"BotImpossible") {
                m.bots[3].push(b.to_vec());
            }
        }
    }
    missions
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MissionLimits {
    pub(super) name: Vec<u8>,
    pub(super) frag_limit: Option<i32>,
    pub(super) capture_limit: Option<i32>,
    pub(super) points_of_victory: Option<i32>,
    pub(super) time_limit: Option<i32>,
    pub(super) mod_game: Vec<u8>,
}

pub(super) fn mission_score_limit(task: &[u8], profile: Option<&MissionLimits>) -> Option<i32> {
    if task.eq_ignore_ascii_case(b"Domination") || task.eq_ignore_ascii_case(b"Assault") {
        // A missing cvar inherits the engine default; an explicit zero disables it.
        profile.and_then(|p| p.points_of_victory)
            .or_else(|| crate::engine::runtime::game_variable_default_i32(b"PointsOfVictory"))
            .filter(|&n| n > 0)
    } else if task.eq_ignore_ascii_case(b"CTF") {
        profile?.capture_limit
    } else {
        profile?.frag_limit
    }
}

// Profile sections use both inline and multiline Vars (...) forms.
pub(super) fn parse_mission_limits(bytes: &[u8]) -> Vec<MissionLimits> {
    let mut profiles: Vec<MissionLimits> = Vec::new();
    let mut current: Option<usize> = None;
    for raw in bytes.split(|&b| b == b'\n') {
        let line = strip_comment_bytes(raw);
        if let Some(rest) = line.strip_prefix(b".Profile") {
            current = extract_quoted_or_eq_bytes(rest).map(|name| {
                profiles.push(MissionLimits {
                    name: name.to_vec(),
                    frag_limit: None,
                    capture_limit: None,
                    points_of_victory: None,
                    time_limit: None,
                    mod_game: Vec::new(),
                });
                profiles.len() - 1
            });
        } else if line.starts_with(b".Task") {
            current = None;
        } else if let Some(index) = current {
            let words: Vec<_> = line.split(|b: &u8| b.is_ascii_whitespace() || matches!(b, b'(' | b')' | b'='))
                .filter(|s| !s.is_empty()).collect();
            for pair in words.windows(2) {
                let value = std::str::from_utf8(pair[1]).ok().and_then(|s| s.parse::<i32>().ok());
                if pair[0].eq_ignore_ascii_case(b"PointsOfVictory") { profiles[index].points_of_victory = value; }
                let value = value.filter(|v| *v > 0);
                if pair[0].eq_ignore_ascii_case(b"FragLimit") { profiles[index].frag_limit = value; }
                if pair[0].eq_ignore_ascii_case(b"CaptureLimit") { profiles[index].capture_limit = value; }
                if pair[0].eq_ignore_ascii_case(b"TimeLimit") { profiles[index].time_limit = value; }
                if pair[0].eq_ignore_ascii_case(b"ModGame") {
                    let mut v = pair[1];
                    while let Some(&first) = v.first() {
                        if first == b'\'' || first == b'"' { v = &v[1..]; } else { break; }
                    }
                    while let Some(&last) = v.last() {
                        if last == b'\'' || last == b'"' { v = &v[..v.len() - 1]; } else { break; }
                    }
                    profiles[index].mod_game = v.to_vec();
                }
            }
        }
    }
    profiles
}

#[cfg(test)]
pub(super) fn wrap_text_lines(text: &[u8], max_chars: usize) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    for para in text.split(|&b| b == b'\n') {
        let trimmed = trim_ascii_bytes(para);
        if trimmed.is_empty() {
            lines.push(Vec::new());
            continue;
        }
        let mut cur: Vec<u8> = Vec::new();
        for word in trimmed.split(|&b| b.is_ascii_whitespace()).filter(|w| !w.is_empty()) {
            if cur.is_empty() {
                cur.extend_from_slice(word);
            } else if cur.len() + 1 + word.len() <= max_chars {
                cur.push(b' ');
                cur.extend_from_slice(word);
            } else {
                lines.push(cur);
                cur = word.to_vec();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    lines
}

pub(super) fn find_data_subdir(sub: &str) -> Option<PathBuf> {
    for root in ["Data", "../Data"] {
        let path = Path::new(root).join(sub);
        if path.is_dir() {
            return Some(path);
        }
    }
    None
}

pub(super) fn parse_ini_i32(cfg: &Config, section: &[u8], key: &[u8], default: i32) -> i32 {
    cfg.get(section, key)
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(default)
}

pub(super) fn parse_ini_f32(cfg: &Config, section: &[u8], key: &[u8], default: f32) -> f32 {
    cfg.get(section, key)
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

pub(super) fn read_bin_file(name: &str) -> Vec<u8> {
    for candidate in [
        PathBuf::from(name),
        PathBuf::from("Bin").join(name),
        PathBuf::from("../Bin").join(name),
    ] {
        if let Ok(bytes) = std::fs::read(&candidate) {
            return bytes;
        }
    }
    Vec::new()
}

#[cfg(test)]
pub(super) fn resolve_shine_ini_path() -> PathBuf {
    for candidate in [
        PathBuf::from("Shine.ini"),
        PathBuf::from("Bin/Shine.ini"),
        PathBuf::from("../Bin/Shine.ini"),
    ] {
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("Shine.ini")
}

/// Updates or inserts `key = value` inside `[section]` (case-insensitive) while preserving
/// existing line endings and unrelated bytes.
pub(super) fn update_ini_section_key(
    bytes: &[u8],
    section: &[u8],
    key: &[u8],
    value: &[u8],
) -> Vec<u8> {
    let eol: &[u8] = if bytes.windows(2).any(|w| w == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut lines: Vec<Vec<u8>> = if bytes.is_empty() {
        Vec::new()
    } else {
        bytes
            .split(|&b| b == b'\n')
            .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw).to_vec())
            .collect()
    };
    let had_trailing_newline = bytes.ends_with(b"\n");
    if had_trailing_newline && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }

    let mut target_section_range: Option<(usize, usize)> = None;
    let mut in_section = false;
    let mut section_start = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = trim_ascii_bytes(line);
        if trimmed.starts_with(b"[") && trimmed.ends_with(b"]") {
            if in_section {
                target_section_range = Some((section_start, idx));
                break;
            }
            let name = trim_ascii_bytes(&trimmed[1..trimmed.len() - 1]);
            if name.eq_ignore_ascii_case(section) {
                in_section = true;
                section_start = idx + 1;
            }
        }
    }
    if in_section && target_section_range.is_none() {
        target_section_range = Some((section_start, lines.len()));
    }

    let mut new_line = Vec::with_capacity(key.len() + 3 + value.len());
    new_line.extend_from_slice(key);
    new_line.extend_from_slice(b" = ");
    new_line.extend_from_slice(value);

    if let Some((start, end)) = target_section_range {
        if let Some(pos) = (start..end).find(|&idx| {
            let trimmed = trim_ascii_bytes(&lines[idx]);
            if trimmed.starts_with(b";") || trimmed.starts_with(b"//") {
                return false;
            }
            trimmed
                .iter()
                .position(|&b| b == b'=')
                .is_some_and(|eq| trim_ascii_bytes(&trimmed[..eq]).eq_ignore_ascii_case(key))
        }) {
            lines[pos] = new_line;
        } else {
            lines.insert(end, new_line);
        }
    } else {
        if !lines.is_empty() && !lines.last().is_some_and(|l| trim_ascii_bytes(l).is_empty()) {
            lines.push(Vec::new());
        }
        let mut header = Vec::with_capacity(section.len() + 2);
        header.push(b'[');
        header.extend_from_slice(section);
        header.push(b']');
        lines.push(header);
        lines.push(new_line);
    }

    let mut out = Vec::with_capacity(bytes.len() + key.len() + value.len() + section.len() + 16);
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            out.extend_from_slice(eol);
        }
        out.extend_from_slice(line);
    }
    if had_trailing_newline || !out.is_empty() {
        out.extend_from_slice(eol);
    }
    out
}

/// Writes `[Player] WelcomeWin = 0|1` to `Shine.ini`, matching
/// `UIWriteWelcomeWindowPreference` (`0x100383b0`).
pub(super) fn save_welcome_win_preference(path: &Path, show_next: bool) -> std::io::Result<()> {
    let existing = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(err) => return Err(err),
    };
    let val = if show_next { b"1".as_slice() } else { b"0".as_slice() };
    let updated = update_ini_section_key(&existing, b"Player", b"WelcomeWin", val);
    std::fs::write(path, updated)
}

pub(super) fn read_localized_bin_file(name: &str, language: &str) -> Vec<u8> {
    if let Some(loc_path) = resolve_localized_data_subpath(name, language) {
        if let Ok(bytes) = std::fs::read(loc_path) {
            return bytes;
        }
    }
    read_bin_file(name)
}
pub(super) fn load_menu_layout_for_language(
    win_h_px: i32,
    language: &str,
    loc: &LocalizationTable,
) -> MenuLayout {
    let bytes = read_localized_bin_file("Interface.ini", language);
    let cfg = Config::parse_text_lenient(&bytes);
    let strings_bytes = read_localized_bin_file("Strings.ini", language);
    let strings_cfg = Config::parse_text_lenient(&strings_bytes);

    let win_x = parse_ini_i32(&cfg, b"MainWnd", b"X", 22) as f32;
    let win_y = parse_ini_i32(&cfg, b"MainWnd", b"Y", 22) as f32;
    let win_w = parse_ini_i32(&cfg, b"MainWnd", b"W", 167) as f32;
    let win_h = parse_ini_i32(&cfg, b"MainWnd", b"H", 181) as f32;
    let win_title = cfg
        .get(b"MainWnd", b"Text")
        .unwrap_or_else(|| loc.get_or("Desktop", b"Hired Team OS v1.0g"))
        .to_vec();

    struct MenuButtonDef<'a> {
        section: &'a [u8],
        loc_key: &'a str,
        fallback: &'a [u8],
        dx: i32,
        dy: i32,
        is_quit: bool,
    }
    let defs = [
        MenuButtonDef { section: b"MBSingle", loc_key: "Single", fallback: b"Single Player", dx: 10, dy: 0, is_quit: false },
        MenuButtonDef { section: b"MBMulti", loc_key: "Multi", fallback: b"Multiplayer", dx: 10, dy: 25, is_quit: false },
        MenuButtonDef { section: b"MBSet", loc_key: "Setup", fallback: b"Settings", dx: 10, dy: 50, is_quit: false },
        MenuButtonDef { section: b"MBDemos", loc_key: "Demos", fallback: b"Demos", dx: 10, dy: 75, is_quit: false },
        MenuButtonDef { section: b"MBUsers", loc_key: "Prof", fallback: b"Profile", dx: 10, dy: 100, is_quit: false },
        MenuButtonDef { section: b"MBQuit", loc_key: "Quit", fallback: b"Quit", dx: 10, dy: 125, is_quit: true },
    ];
    let buttons = defs
        .iter()
        .map(|d| {
            let rel_x = parse_ini_i32(&cfg, d.section, b"X", d.dx) as f32;
            let x = win_x + rel_x;
            let y = win_y + 20.0 + parse_ini_i32(&cfg, d.section, b"Y", d.dy) as f32;
            let raw_w = parse_ini_i32(&cfg, d.section, b"W", 172) as f32;
            let w = raw_w.min((win_w - rel_x * 2.0).max(40.0));
            let h = parse_ini_i32(&cfg, d.section, b"H", 21) as f32;
            let label = cfg
                .get(d.section, b"Text")
                .unwrap_or_else(|| loc.get_or(d.loc_key, d.fallback))
                .to_vec();
            MenuButton { x, y, w, h, label, is_quit: d.is_quit }
        })
        .collect();

    let load_win = |sec: &[u8], fx: i32, fy: i32, fw: i32, fh: i32, ftitle: &[u8]| SubWindowRect {
        x: parse_ini_i32(&cfg, sec, b"X", fx) as f32,
        y: parse_ini_i32(&cfg, sec, b"Y", fy) as f32,
        w: parse_ini_i32(&cfg, sec, b"W", fw) as f32,
        h: parse_ini_i32(&cfg, sec, b"H", fh) as f32,
        title: cfg.get(sec, b"Text").unwrap_or(ftitle).to_vec(),
    };
    let mut sub_windows = [
        load_win(b"SGWnd", 62, 32, 490, 420, b"Single Player"),
        load_win(b"MGWnd", 20, 20, 600, 440, b"Multiplayer"),
        load_win(b"SetWnd", 62, 32, 270, 200, b"Settings"),
        load_win(b"DMWnd", 32, 62, 310, 310, b"Demos"),
        load_win(b"AboutWnd", 100, 100, 300, 140, b"About / Profile"),
    ];
    // Enlarge SGWnd beyond the 640x480-era 490x420 layout so mission title,
    // map, game type, game mode, and bot skill buttons do not collide.
    {
        let sg = &mut sub_windows[0];
        let new_w = sg.w.max(600.0);
        let new_h = sg.h.max(440.0);
        sg.x = (sg.x - (new_w - sg.w) * 0.5).max(8.0);
        sg.y = (sg.y - (new_h - sg.h) * 0.5).max(8.0);
        sg.w = new_w;
        sg.h = new_h;
    }
    let set_win = &sub_windows[2];
    struct SettingsButtonDef<'a> {
        section: &'a [u8],
        loc_key: Option<&'a str>,
        fallback: &'a [u8],
        dy: i32,
    }
    let set_defs = [
        SettingsButtonDef { section: b"SBCont", loc_key: Some("Controls"), fallback: b"Controls", dy: 0 },
        SettingsButtonDef { section: b"SBSound", loc_key: Some("SoundSet"), fallback: b"Sound", dy: 25 },
        SettingsButtonDef { section: b"SBDisp", loc_key: Some("Dispset"), fallback: b"Display", dy: 50 },
        SettingsButtonDef { section: b"SBGameOpt", loc_key: Some("GameOpt"), fallback: b"Game Options", dy: 75 },
        SettingsButtonDef { section: b"SBPlSet", loc_key: Some("PlSet"), fallback: b"Player Setup", dy: 100 },
        SettingsButtonDef { section: b"NetworkSetup", loc_key: None, fallback: b"Network", dy: 125 },
        SettingsButtonDef { section: b"CGSB", loc_key: None, fallback: b"GS Calibration", dy: 150 },
    ];
    let settings_buttons = set_defs
        .iter()
        .map(|d| MenuButton {
            x: set_win.x + parse_ini_i32(&cfg, d.section, b"X", 10) as f32,
            y: set_win.y + 24.0 + parse_ini_i32(&cfg, d.section, b"Y", d.dy) as f32,
            w: parse_ini_i32(&cfg, d.section, b"W", 250) as f32,
            h: parse_ini_i32(&cfg, d.section, b"H", 21) as f32,
            label: cfg
                .get(d.section, b"Text")
                .unwrap_or_else(|| d.loc_key.map_or(d.fallback, |k| loc.get_or(k, d.fallback)))
                .to_vec(),
            is_quit: false,
        })
        .collect();

    // UIInitializeMenuSystem (0x10038a80): bottom-left Console button at (20, win_h - 51, 100, 21)
    let console_label = cfg.get(b"P41", b"Name").unwrap_or(b"Console").to_vec();
    let console_button = MenuButton {
        x: 20.0,
        y: (win_h_px - 51).max(0) as f32,
        w: 100.0,
        h: 21.0,
        label: console_label,
        is_quit: false,
    };

    let sg_win = &sub_windows[0];
    let sg_btn_label = |sec: &[u8], fallback: &[u8]| cfg.get(sec, b"Text").unwrap_or(fallback).to_vec();
    let close_w = (parse_ini_i32(&cfg, b"Standart", b"CloseW", 60) as f32).max(70.0);
    let skill_w = (parse_ini_i32(&cfg, b"GLRB", b"W", 100) as f32).max(120.0);
    let skill_x = sg_win.x + sg_win.w - skill_w - 10.0;
    let name_x = sg_win.x + 120.0;
    let name_y = sg_win.y + 44.0;
    let single_player = SinglePlayerLayout {
        mission_label_x: sg_win.x + 10.0,
        mission_label_y: sg_win.y + 24.0,
        mission_label: cfg.get(b"MM", b"Text").unwrap_or(b"Mission").to_vec(),
        preview_x: sg_win.x + 10.0,
        preview_y: sg_win.y + 44.0,
        name_x,
        name_y,
        type_x: name_x,
        type_y: name_y + 20.0,
        skill_label_x: skill_x,
        skill_label_y: sg_win.y + 24.0,
        skill_label: cfg.get(b"GL", b"Text").unwrap_or(b"Bot Skill").to_vec(),
        skill_x,
        skill_y: sg_win.y + 40.0,
        skill_w,
        desc_x: sg_win.x + 10.0,
        desc_y: sg_win.y + 148.0,
        desc_w: sg_win.w - 20.0,
        prev_btn: MenuButton {
            x: sg_win.x + 10.0,
            y: sg_win.y + sg_win.h - 68.0,
            w: 150.0,
            h: 21.0,
            label: sg_btn_label(b"PM", loc.get_or("Prev", b"Previous")),
            is_quit: false,
        },
        next_btn: MenuButton {
            x: sg_win.x + 170.0,
            y: sg_win.y + sg_win.h - 68.0,
            w: 150.0,
            h: 21.0,
            label: sg_btn_label(b"NM", loc.get_or("Next", b"Next")),
            is_quit: false,
        },
        start_btn: MenuButton {
            x: sg_win.x + 10.0,
            y: sg_win.y + sg_win.h - 33.0,
            w: (sg_win.w - close_w - 30.0).max(120.0),
            h: 21.0,
            label: sg_btn_label(b"SGSB", loc.get_or("Start", b"Start")),
            is_quit: false,
        },
        close_btn: MenuButton {
            x: sg_win.x + sg_win.w - close_w - 10.0,
            y: sg_win.y + sg_win.h - 33.0,
            w: close_w,
            h: 21.0,
            label: loc.get_or("Quit", b"Close").to_vec(),
            is_quit: false,
        },
    };

    let wel_x = parse_ini_i32(&cfg, b"WelWindow", b"X", 100) as f32;
    let wel_y = parse_ini_i32(&cfg, b"WelWindow", b"Y", 120) as f32;
    let wel_w = parse_ini_i32(&cfg, b"WelWindow", b"W", 480) as f32;
    let wel_h = parse_ini_i32(&cfg, b"WelWindow", b"H", 360) as f32;
    let ok_label = strings_cfg.get(b"English", b"Ok").unwrap_or(b"Ok").to_vec();
    let os_w = parse_ini_i32(&cfg, b"Standart", b"OS", 60) as f32;
    let co_x_off = parse_ini_i32(&cfg, b"Standart", b"CO", 71) as f32;
    let welcome = WelcomeLayout {
        x: wel_x,
        y: wel_y,
        w: wel_w,
        h: wel_h,
        title: cfg.get(b"WelWindow", b"Text").unwrap_or(b"Welcome!").to_vec(),
        heading_x: wel_x + parse_ini_i32(&cfg, b"WelWel", b"X", 160) as f32,
        heading_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WelWel", b"Y", 0) as f32,
        heading: cfg.get(b"WelWel", b"Text").unwrap_or(b"Congratulations!").to_vec(),
        text1_x: wel_x + parse_ini_i32(&cfg, b"WelText1", b"X", 10) as f32,
        text1_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WelText1", b"Y", 20) as f32,
        text1_w: parse_ini_i32(&cfg, b"WelText1", b"W", 450) as f32,
        text1: cfg.get(b"WelText1", b"Text").unwrap_or_default().to_vec(),
        text2_x: wel_x + parse_ini_i32(&cfg, b"WelText2", b"X", 10) as f32,
        text2_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WelText2", b"Y", 110) as f32,
        text2_w: parse_ini_i32(&cfg, b"WelText2", b"W", 450) as f32,
        text2: cfg.get(b"WelText2", b"Text").unwrap_or_default().to_vec(),
        cb_x: wel_x + parse_ini_i32(&cfg, b"WWCB", b"X", 10) as f32,
        cb_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WWCB", b"Y", 280) as f32,
        cb_w: parse_ini_i32(&cfg, b"WWCB", b"W", 280) as f32,
        cb_h: parse_ini_i32(&cfg, b"WWCB", b"H", 16) as f32,
        cb_label: cfg.get(b"WWCB", b"Text").unwrap_or(b"Show this window next time").to_vec(),
        ok_btn: MenuButton {
            x: wel_x + wel_w - co_x_off,
            y: wel_y + wel_h - 51.0,
            w: os_w,
            h: 21.0,
            label: ok_label,
            is_quit: false,
        },
    };

    let ig_x = parse_ini_i32(&cfg, b"IGWnd", b"X", 100) as f32;
    let ig_y = parse_ini_i32(&cfg, b"IGWnd", b"Y", 100) as f32;
    let ig_w = parse_ini_i32(&cfg, b"IGWnd", b"W", 200).max(200) as f32;
    let ig_h = 152.0f32;
    let ig_title = cfg
        .get(b"IGWnd", b"Text")
        .unwrap_or_else(|| loc.get_or("GameMenu", b"Game Menu"))
        .to_vec();
    let ig_btn = |sec: &[u8], fallback: &[u8], row: usize, is_quit: bool| {
        let bx = ig_x + 16.0;
        let bw = (ig_w - 32.0).max(160.0);
        let by = ig_y + 28.0 + row as f32 * 28.0;
        MenuButton {
            x: bx,
            y: by,
            w: bw,
            h: 22.0,
            label: cfg.get(sec, b"Text").unwrap_or(fallback).to_vec(),
            is_quit,
        }
    };
    let pause_menu = PauseMenuLayout {
        x: ig_x,
        y: ig_y,
        w: ig_w,
        h: ig_h,
        title: ig_title,
        buttons: [
            ig_btn(b"IGRB", loc.get_or("Resume", b"Resume"), 0, false),
            ig_btn(b"IGRL", loc.get_or("ToMenu", b"To Menu"), 1, false),
            ig_btn(b"IGRC", loc.get_or("Setup", b"Settings"), 2, false),
            ig_btn(b"IGRQ", loc.get_or("Quit", b"Quit"), 3, true),
        ],
    };

    MenuLayout {
        win_x,
        win_y,
        win_w,
        win_h,
        win_title,
        buttons,
        console_button,
        sub_windows,
        settings_buttons,
        single_player,
        welcome,
        pause_menu,
    }
}
