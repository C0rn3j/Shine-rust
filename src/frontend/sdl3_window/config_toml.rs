//! Unified `Shine.toml` configuration parser, serializer, and persistence for `ShineNative`.
//!
//! `ShineNative` stores all user settings in a single `Shine.toml` file under the user's
//! app-data directory (`$XDG_DATA_HOME/ShineNative/Shine.toml` on Linux/macOS,
//! `%LOCALAPPDATA%/ShineNative/Shine.toml` on Windows) and ignores legacy `Shine.ini`
//! and per-category `.ini` files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::frontend::gl_backend::GlBackendKind;

use super::session::normalize_player_model_name;
use super::settings::{
    AdvancedGraphicsSettings, AudioSettings, ControlsSettings, DisplaySettings,
    GameOptionsSettings, PlayerSetupSettings, bindable_key, native_progress_dir,
};

#[derive(Clone, Debug, PartialEq)]
enum TomlValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    IntArray(Vec<i64>),
}

/// All `ShineNative` user settings unified in `Shine.toml`.
#[derive(Clone, Debug)]
pub(super) struct ShineConfig {
    /// `0` keeps Auto enabled across launches and display changes.
    pub(super) width: i32,
    /// `0` keeps Auto enabled across launches and display changes.
    pub(super) height: i32,
    pub(super) fullscreen: bool,
    pub(super) display: DisplaySettings,
    pub(super) advanced_graphics: AdvancedGraphicsSettings,
    pub(super) game_options: GameOptionsSettings,
    pub(super) audio: AudioSettings,
    pub(super) controls: ControlsSettings,
    pub(super) player: PlayerSetupSettings,
    pub(super) language: String,
    pub(super) custom_maps_dir: Option<String>,
    pub(super) welcome_win: bool,
    pub(super) intro_played: bool,
    pub(super) render_flags: BTreeMap<String, bool>,
    pub(super) render_floats: BTreeMap<String, f32>,
    pub(super) render_ints: BTreeMap<String, i32>,
}

impl Default for ShineConfig {
    fn default() -> Self {
        #[cfg(target_os = "emscripten")]
        let adv = AdvancedGraphicsSettings::high_preset();
        #[cfg(not(target_os = "emscripten"))]
        let adv = AdvancedGraphicsSettings::default();
        Self {
            width: 0,
            height: 0,
            fullscreen: false,
            display: DisplaySettings::default(),
            advanced_graphics: adv,
            game_options: GameOptionsSettings::default(),
            audio: AudioSettings {
                music: 100,
                effects: 65,
                muted: false,
                sound_3d: true,
                reverse_stereo: false,
                cd_audio: true,
            },
            controls: ControlsSettings::default(),
            player: PlayerSetupSettings {
                name: "Player".to_string(),
                model: b"baster".to_vec(),
                color: 0,
                crosshair_type: 3,
            },
            language: "English".to_string(),
            custom_maps_dir: None,
            welcome_win: true,
            intro_played: false,
            render_flags: BTreeMap::new(),
            render_floats: BTreeMap::new(),
            render_ints: BTreeMap::new(),
        }
    }
}

pub(super) fn native_shine_toml_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("Shine.toml"))
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn parse_toml_string(raw: &str) -> Option<String> {
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn escape_toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn parse_toml_value(raw: &str) -> Option<TomlValue> {
    let v = raw.trim();
    if v == "true" {
        return Some(TomlValue::Bool(true));
    }
    if v == "false" {
        return Some(TomlValue::Bool(false));
    }
    if v.starts_with('"') && v.ends_with('"') && v.len() >= 2 {
        return parse_toml_string(v).map(TomlValue::Str);
    }
    if let Some(inner) = v.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let mut nums = Vec::new();
        for part in inner.split(',') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            nums.push(p.replace('_', "").parse::<i64>().ok()?);
        }
        return Some(TomlValue::IntArray(nums));
    }
    let clean = v.replace('_', "");
    if let Ok(i) = clean.parse::<i64>() {
        return Some(TomlValue::Int(i));
    }
    if let Ok(f) = clean.parse::<f64>() && f.is_finite() {
        return Some(TomlValue::Float(f));
    }
    None
}

fn parse_toml_map(text: &str) -> BTreeMap<(String, String), TomlValue> {
    let mut map = BTreeMap::new();
    let mut section = String::new();
    for raw_line in text.lines() {
        let line = strip_inline_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = sec.trim().to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_string();
            if !key.is_empty() && let Some(val) = parse_toml_value(v) {
                map.insert((section.clone(), key), val);
            }
        }
    }
    map
}

impl ShineConfig {
    pub(super) fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        let map = parse_toml_map(text);
        let get_bool = |sec: &str, key: &str, cur: bool| match map.get(&(sec.into(), key.into())) {
            Some(TomlValue::Bool(b)) => *b,
            _ => cur,
        };
        let get_i64 = |sec: &str, key: &str| match map.get(&(sec.into(), key.into())) {
            Some(TomlValue::Int(i)) => Some(*i),
            Some(TomlValue::Float(f)) => Some(f.round() as i64),
            _ => None,
        };
        let get_str = |sec: &str, key: &str| match map.get(&(sec.into(), key.into())) {
            Some(TomlValue::Str(s)) => Some(s.as_str()),
            _ => None,
        };

        // [engine]
        if let Some(lang) = get_str("engine", "language").map(str::trim).filter(|s| !s.is_empty()) {
            cfg.language = lang.to_string();
        }
        if let Some(dir) = get_str("engine", "custom_maps_dir").map(str::trim).filter(|s| !s.is_empty()) {
            cfg.custom_maps_dir = Some(dir.to_string());
        }
        cfg.intro_played = get_bool("engine", "intro_played", cfg.intro_played);

        // [display]
        if let Some(w) = get_i64("display", "width") {
            cfg.width = if w <= 0 { 0 } else { (w as i32).max(512) };
        }
        if let Some(h) = get_i64("display", "height") {
            cfg.height = if h <= 0 { 0 } else { (h as i32).max(384) };
        }
        cfg.fullscreen = get_bool("display", "fullscreen", cfg.fullscreen);
        cfg.display.vsync = get_bool("display", "vsync", cfg.display.vsync);
        cfg.display.linear_filter = get_bool("display", "linear_filter", cfg.display.linear_filter);
        cfg.display.lightmaps = get_bool("display", "lightmaps", cfg.display.lightmaps);
        if let Some(fov) = get_i64("display", "fov").filter(|&v| (50..=120).contains(&v)) {
            cfg.display.fov = fov as i32;
        }
        if let Some(br) = get_i64("display", "brightness").filter(|&v| (50..=150).contains(&v)) {
            cfg.display.brightness = br as i32;
        }
        if let Some(r) = get_str("display", "renderer").and_then(GlBackendKind::parse_config) {
            cfg.display.gl_backend = r;
        }

        // [advanced_graphics]
        let ag = &mut cfg.advanced_graphics;
        ag.sky_texture = get_bool("advanced_graphics", "sky_texture", ag.sky_texture);
        ag.lens_flares = get_bool("advanced_graphics", "lens_flares", ag.lens_flares);
        ag.coronas = get_bool("advanced_graphics", "coronas", ag.coronas);
        ag.bump_mapping = get_bool("advanced_graphics", "bump_mapping", ag.bump_mapping);
        ag.portals = get_bool("advanced_graphics", "portals", ag.portals);
        ag.light_styles = get_bool("advanced_graphics", "light_styles", ag.light_styles);
        ag.tex_procedures = get_bool("advanced_graphics", "tex_procedures", ag.tex_procedures);
        ag.show_fog = get_bool("advanced_graphics", "show_fog", ag.show_fog);
        ag.detail_textures = get_bool("advanced_graphics", "detail_textures", ag.detail_textures);
        ag.dynamic_lights = get_bool("advanced_graphics", "dynamic_lights", ag.dynamic_lights);
        ag.model_lighting = get_bool("advanced_graphics", "model_lighting", ag.model_lighting);
        ag.mip_mapping = get_bool("advanced_graphics", "mip_mapping", ag.mip_mapping);
        ag.compressed_textures = get_bool("advanced_graphics", "compressed_textures", ag.compressed_textures);
        ag.enhanced_shadows = get_bool("advanced_graphics", "enhanced_shadows", ag.enhanced_shadows);
        ag.anisotropic_filtering = get_bool("advanced_graphics", "anisotropic_filtering", ag.anisotropic_filtering);
        ag.particles = get_bool("advanced_graphics", "particles", ag.particles);
        ag.trees = get_bool("advanced_graphics", "trees", ag.trees);
        ag.hw_lights = get_bool("advanced_graphics", "hw_lights", ag.hw_lights);
        ag.mipmap_quality_high = get_bool("advanced_graphics", "mipmap_quality_high", ag.mipmap_quality_high);
        ag.texture_quality_high = get_bool("advanced_graphics", "texture_quality_high", ag.texture_quality_high);
        ag.trilinear_filter = get_bool("advanced_graphics", "trilinear_filter", ag.trilinear_filter);
        if let Some(wd) = get_i64("advanced_graphics", "world_detail").filter(|&v| (0..=3).contains(&v)) {
            ag.world_detail = wd as u8;
        }
        ag.fog_quality_high = get_bool("advanced_graphics", "fog_quality_high", ag.fog_quality_high);
        ag.sky_quality_high = get_bool("advanced_graphics", "sky_quality_high", ag.sky_quality_high);

        // [game_options]
        let go = &mut cfg.game_options;
        go.target_id = get_bool("game_options", "target_id", go.target_id);
        go.bullet_marks = get_bool("game_options", "bullet_marks", go.bullet_marks);
        go.show_fps = get_bool("game_options", "show_fps", go.show_fps);
        go.always_run = get_bool("game_options", "always_run", go.always_run);
        go.show_blood = get_bool("game_options", "show_blood", go.show_blood);
        go.simple_items = get_bool("game_options", "simple_items", go.simple_items);
        go.show_weapon = get_bool("game_options", "show_weapon", go.show_weapon);
        go.shell_ejection = get_bool("game_options", "shell_ejection", go.shell_ejection);
        go.gibs = get_bool("game_options", "gibs", go.gibs);
        go.water_splashes = get_bool("game_options", "water_splashes", go.water_splashes);
        go.show_shadows = get_bool("game_options", "show_shadows", go.show_shadows);
        go.smoke_trails = get_bool("game_options", "smoke_trails", go.smoke_trails);
        go.auto_switch_weapon = get_bool("game_options", "auto_switch_weapon", go.auto_switch_weapon);

        // [audio]
        let au = &mut cfg.audio;
        if let Some(m) = get_i64("audio", "music").filter(|&v| (0..=100).contains(&v)) {
            au.music = m as u8;
        }
        if let Some(e) = get_i64("audio", "effects").filter(|&v| (0..=100).contains(&v)) {
            au.effects = e as u8;
        }
        au.muted = get_bool("audio", "muted", au.muted);
        au.sound_3d = get_bool("audio", "sound_3d", au.sound_3d);
        au.reverse_stereo = get_bool("audio", "reverse_stereo", au.reverse_stereo);
        au.cd_audio = get_bool("audio", "cd_audio", au.cd_audio);

        // [controls]
        let ct = &mut cfg.controls;
        if let Some(sens) = get_i64("controls", "sensitivity").filter(|&v| (25..=300).contains(&v)) {
            ct.sensitivity = sens as u16;
        }
        ct.invert_y = get_bool("controls", "invert_y", ct.invert_y);
        ct.capture_mouse = get_bool("controls", "capture_mouse", ct.capture_mouse);
        if let Some(TomlValue::IntArray(arr)) = map.get(&("controls".into(), "keys".into()))
            && matches!(arr.len(), 6 | 7)
        {
            let mut parsed = ControlsSettings::default().keys;
            let mut ok = true;
            for (i, &k) in arr.iter().enumerate() {
                if k >= 0 && u32::try_from(k).ok().is_some_and(bindable_key) {
                    parsed[i] = k as u32;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && arr.len() == 6 && parsed[..6].contains(&parsed[6]) {
                let fallbacks = [
                    super::ffi::SDLK_V,
                    b'z' as u32,
                    b'f' as u32,
                    b'q' as u32,
                    b'e' as u32,
                    b'x' as u32,
                ];
                if let Some(&fallback) = fallbacks.iter().find(|k| !parsed[..6].contains(k)) {
                    parsed[6] = fallback;
                }
            }
            if ok && !parsed.iter().enumerate().any(|(i, key)| parsed[..i].contains(key)) {
                ct.keys = parsed;
            }
        }

        // [player]
        if let Some(name) = get_str("player", "name").map(str::trim).filter(|s| !s.is_empty()) {
            cfg.player.name = name.to_string();
        }
        if let Some(model) = get_str("player", "model") {
            cfg.player.model = normalize_player_model_name(Some(model.as_bytes()));
        }
        if let Some(color) = get_i64("player", "color") {
            cfg.player.color = color as i32;
        }
        if let Some(ch) = get_i64("player", "crosshair_type").filter(|&v| (0..=12).contains(&v)) {
            cfg.player.crosshair_type = ch as u8;
        }
        cfg.welcome_win = get_bool("player", "welcome_win", cfg.welcome_win);

        // [render] (optional console cvar overrides)
        for ((sec, key), val) in &map {
            if sec == "render" {
                match val {
                    TomlValue::Bool(b) => {
                        cfg.render_flags.insert(key.clone(), *b);
                    }
                    TomlValue::Float(f) if f.is_finite() => {
                        cfg.render_floats.insert(key.clone(), *f as f32);
                    }
                    TomlValue::Int(i) => {
                        if let Ok(v) = i32::try_from(*i) {
                            cfg.render_ints.insert(key.clone(), v);
                        }
                        cfg.render_floats.insert(key.clone(), *i as f32);
                    }
                    _ => {}
                }
            }
        }

        cfg
    }

    pub(super) fn serialize(&self) -> String {
        let d = &self.display;
        let ag = &self.advanced_graphics;
        let go = &self.game_options;
        let au = &self.audio;
        let ct = &self.controls;
        let pl = &self.player;
        let custom_maps_line = self
            .custom_maps_dir
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|dir| format!("custom_maps_dir = \"{}\"\n", escape_toml_string(dir)))
            .unwrap_or_default();
        let mut out = format!(
            "# ShineNative unified configuration\n\
\n\
[engine]\n\
language = \"{lang}\"\n\
intro_played = {intro_played}\n\
{custom_maps_line}\n\
[display]\n\
width = {width}\n\
height = {height}\n\
fullscreen = {fullscreen}\n\
vsync = {vsync}\n\
linear_filter = {linear_filter}\n\
lightmaps = {lightmaps}\n\
fov = {fov}\n\
brightness = {brightness}\n\
renderer = \"{renderer}\"\n\
\n\
[advanced_graphics]\n\
sky_texture = {sky_texture}\n\
lens_flares = {lens_flares}\n\
coronas = {coronas}\n\
bump_mapping = {bump_mapping}\n\
portals = {portals}\n\
light_styles = {light_styles}\n\
tex_procedures = {tex_procedures}\n\
show_fog = {show_fog}\n\
detail_textures = {detail_textures}\n\
dynamic_lights = {dynamic_lights}\n\
model_lighting = {model_lighting}\n\
mip_mapping = {mip_mapping}\n\
compressed_textures = {compressed_textures}\n\
enhanced_shadows = {enhanced_shadows}\n\
anisotropic_filtering = {anisotropic_filtering}\n\
particles = {particles}\n\
trees = {trees}\n\
hw_lights = {hw_lights}\n\
mipmap_quality_high = {mipmap_quality_high}\n\
texture_quality_high = {texture_quality_high}\n\
trilinear_filter = {trilinear_filter}\n\
world_detail = {world_detail}\n\
fog_quality_high = {fog_quality_high}\n\
sky_quality_high = {sky_quality_high}\n\
\n\
[game_options]\n\
target_id = {target_id}\n\
bullet_marks = {bullet_marks}\n\
show_fps = {show_fps}\n\
always_run = {always_run}\n\
show_blood = {show_blood}\n\
simple_items = {simple_items}\n\
show_weapon = {show_weapon}\n\
shell_ejection = {shell_ejection}\n\
gibs = {gibs}\n\
water_splashes = {water_splashes}\n\
show_shadows = {show_shadows}\n\
smoke_trails = {smoke_trails}\n\
auto_switch_weapon = {auto_switch_weapon}\n\
\n\
[audio]\n\
music = {music}\n\
effects = {effects}\n\
muted = {muted}\n\
sound_3d = {sound_3d}\n\
reverse_stereo = {reverse_stereo}\n\
cd_audio = {cd_audio}\n\
\n\
[controls]\n\
sensitivity = {sensitivity}\n\
invert_y = {invert_y}\n\
capture_mouse = {capture_mouse}\n\
keys = [{k0}, {k1}, {k2}, {k3}, {k4}, {k5}, {k6}]\n\
\n\
[player]\n\
name = \"{pname}\"\n\
model = \"{pmodel}\"\n\
color = {pcolor}\n\
crosshair_type = {pch}\n\
welcome_win = {welcome_win}\n",
            lang = escape_toml_string(&self.language),
            intro_played = self.intro_played,
            width = self.width,
            height = self.height,
            fullscreen = self.fullscreen,
            vsync = d.vsync,
            linear_filter = d.linear_filter,
            lightmaps = d.lightmaps,
            fov = d.fov,
            brightness = d.brightness,
            renderer = d.gl_backend.as_config_str(),
            sky_texture = ag.sky_texture,
            lens_flares = ag.lens_flares,
            coronas = ag.coronas,
            bump_mapping = ag.bump_mapping,
            portals = ag.portals,
            light_styles = ag.light_styles,
            tex_procedures = ag.tex_procedures,
            show_fog = ag.show_fog,
            detail_textures = ag.detail_textures,
            dynamic_lights = ag.dynamic_lights,
            model_lighting = ag.model_lighting,
            mip_mapping = ag.mip_mapping,
            compressed_textures = ag.compressed_textures,
            enhanced_shadows = ag.enhanced_shadows,
            anisotropic_filtering = ag.anisotropic_filtering,
            particles = ag.particles,
            trees = ag.trees,
            hw_lights = ag.hw_lights,
            mipmap_quality_high = ag.mipmap_quality_high,
            texture_quality_high = ag.texture_quality_high,
            trilinear_filter = ag.trilinear_filter,
            world_detail = ag.world_detail,
            fog_quality_high = ag.fog_quality_high,
            sky_quality_high = ag.sky_quality_high,
            target_id = go.target_id,
            bullet_marks = go.bullet_marks,
            show_fps = go.show_fps,
            always_run = go.always_run,
            show_blood = go.show_blood,
            simple_items = go.simple_items,
            show_weapon = go.show_weapon,
            shell_ejection = go.shell_ejection,
            gibs = go.gibs,
            water_splashes = go.water_splashes,
            show_shadows = go.show_shadows,
            smoke_trails = go.smoke_trails,
            auto_switch_weapon = go.auto_switch_weapon,
            music = au.music,
            effects = au.effects,
            muted = au.muted,
            sound_3d = au.sound_3d,
            reverse_stereo = au.reverse_stereo,
            cd_audio = au.cd_audio,
            sensitivity = ct.sensitivity,
            invert_y = ct.invert_y,
            capture_mouse = ct.capture_mouse,
            k0 = ct.keys[0],
            k1 = ct.keys[1],
            k2 = ct.keys[2],
            k3 = ct.keys[3],
            k4 = ct.keys[4],
            k5 = ct.keys[5],
            k6 = ct.keys[6],
            pname = escape_toml_string(&pl.name),
            pmodel = escape_toml_string(&String::from_utf8_lossy(&pl.model)),
            pcolor = pl.color,
            pch = pl.crosshair_type,
            welcome_win = self.welcome_win,
        );

        if !self.render_flags.is_empty() || !self.render_ints.is_empty() || !self.render_floats.is_empty() {
            out.push_str("\n[render]\n");
            for (k, v) in &self.render_flags {
                out.push_str(&format!("{k} = {v}\n"));
            }
            for (k, v) in &self.render_ints {
                out.push_str(&format!("{k} = {v}\n"));
            }
            for (k, v) in &self.render_floats {
                if !self.render_ints.contains_key(k) {
                    out.push_str(&format!("{k} = {v}\n"));
                }
            }
        }
        out
    }
}

pub(super) fn load_shine_toml(path: &Path) -> ShineConfig {
    std::fs::read_to_string(path)
        .map(|text| ShineConfig::parse(&text))
        .unwrap_or_default()
}

pub(super) fn save_shine_toml(path: &Path, cfg: &ShineConfig) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("toml.tmp");
    let contents = cfg.serialize();
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)?;
    super::settings::sync_web_storage();
    Ok(())
}
