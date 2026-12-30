//! Display, advanced graphics, game options, player setup, audio, and control settings.

#[cfg(test)]
use std::path::{Path, PathBuf};
use crate::engine::startup::Config;
use super::super::ffi::*;
use super::super::session::normalize_player_model_name;
use super::*;

#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::sdl3_window) struct DisplaySettings {
    pub(in crate::frontend::sdl3_window) vsync: bool,
    pub(in crate::frontend::sdl3_window) linear_filter: bool,
    pub(in crate::frontend::sdl3_window) lightmaps: bool,
    pub(in crate::frontend::sdl3_window) fov: i32,
    pub(in crate::frontend::sdl3_window) brightness: i32,
    pub(in crate::frontend::sdl3_window) gl_backend: crate::frontend::gl_backend::GlBackendKind,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            vsync: true,
            linear_filter: true,
            lightmaps: true,
            fov: crate::renderer::projection::DEFAULT_HORIZONTAL_FOV as i32,
            brightness: 100,
            gl_backend: crate::frontend::gl_backend::GlBackendKind::default_for_platform(),
        }
    }
}

/// Convert the UI brightness percentage (`50..=150`) to an OG-equivalent
/// `vid_gamma` exponent (`0.5..=3.0`, where `100` -> `1.0` and `120` -> `1.8`).
pub(in crate::frontend::sdl3_window) fn brightness_to_gamma(brightness: i32) -> f32 {
    let b = brightness.clamp(50, 150);
    if b <= 100 {
        0.5 + (b - 50) as f32 / 100.0
    } else {
        1.0 + (b - 100) as f32 / 25.0
    }
}

impl DisplaySettings {
    pub(in crate::frontend::sdl3_window) fn from_shine_ini(cfg: &Config) -> Self {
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
    pub(in crate::frontend::sdl3_window) fn parse(bytes: &[u8]) -> Self {
        Self::parse_with_default(bytes, Self::default())
    }

    pub(in crate::frontend::sdl3_window) fn parse_with_default(bytes: &[u8], mut settings: Self) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn serialize(self) -> String {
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

pub(in crate::frontend::sdl3_window) fn parse_ini_flag(bytes: &[u8], default: bool) -> bool {
    let Ok(s) = std::str::from_utf8(bytes) else { return default };
    let trimmed = s.trim();
    if let Ok(v) = trimmed.parse::<f32>() && v.is_finite() {
        return v != 0.0;
    }
    default
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) struct AdvancedGraphicsSettings {
    // Top 9 rows x 2 columns (Yes/No) matching RendWnd / Interface.ini RWL1..RWL24
    pub(in crate::frontend::sdl3_window) sky_texture: bool,          // [Render] SkyFlat (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) lens_flares: bool,          // [Render] SunFlares (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) coronas: bool,              // [Render] Coronas (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) bump_mapping: bool,         // [Render] UseBumpmap (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) portals: bool,              // [Render] NoPortals (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) light_styles: bool,         // [Render] nolightstyles (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) tex_procedures: bool,       // [Render] texprocedures (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) show_fog: bool,             // [Render] NoFog (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) detail_textures: bool,      // [Render] DetailTextures (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) dynamic_lights: bool,       // [Render] DynamicLights (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) model_lighting: bool,       // [Render] nolightcalc (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) mip_mapping: bool,          // [Direct3D] usemipmapping / [OpenGL] texturefilter
    pub(in crate::frontend::sdl3_window) compressed_textures: bool,  // [Render] CompressTextures (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) enhanced_shadows: bool,     // [Render] Shadows (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) anisotropic_filtering: bool,// [Render] Texture_Filter_Anisotropic (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) particles: bool,            // [Render] NoParticles (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) trees: bool,                // [Render] Trees (1=Yes, 0=No)
    pub(in crate::frontend::sdl3_window) hw_lights: bool,            // [Render] HWLights (1=Yes, 0=No)
    // Bottom 6 rows (multi-choice)
    pub(in crate::frontend::sdl3_window) mipmap_quality_high: bool,  // [Render] SimpleMipmaps (0=High, 1=Low)
    pub(in crate::frontend::sdl3_window) texture_quality_high: bool, // [Render] texresolution (1=High, 0=Low)
    pub(in crate::frontend::sdl3_window) trilinear_filter: bool,     // [OpenGL] texturefilter == GL_LINEAR_MIPMAP_LINEAR
    pub(in crate::frontend::sdl3_window) world_detail: u8,           // [Render] CurveSubdivisions (2=High/0, 4=Medium/1, 6=Low/2)
    pub(in crate::frontend::sdl3_window) fog_quality_high: bool,     // [Render] FogNoTess (0=High, 1=Low)
    pub(in crate::frontend::sdl3_window) sky_quality_high: bool,     // [Render] SkyQuality (1=High, 0=Low)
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
    pub(in crate::frontend::sdl3_window) fn high_preset() -> Self {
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

    pub(in crate::frontend::sdl3_window) fn from_shine_ini(cfg: &Config) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn parse_with_default(bytes: &[u8], mut s: Self) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn serialize(self) -> String {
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
pub(in crate::frontend::sdl3_window) fn native_advanced_graphics_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("advanced_graphics.ini"))
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn save_advanced_graphics_settings(path: &Path, settings: AdvancedGraphicsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) struct GameOptionsSettings {
    pub(in crate::frontend::sdl3_window) target_id: bool,          // [Client] Identitytarget
    pub(in crate::frontend::sdl3_window) bullet_marks: bool,       // [ClientGame] NoMarks (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) show_fps: bool,           // [Screen] drawfps
    pub(in crate::frontend::sdl3_window) always_run: bool,         // [Client] AlwaysRun
    pub(in crate::frontend::sdl3_window) show_blood: bool,         // [ClientGame] Blood
    pub(in crate::frontend::sdl3_window) simple_items: bool,       // [ClientGame] IconItems
    pub(in crate::frontend::sdl3_window) show_weapon: bool,        // [View] DrawGun
    pub(in crate::frontend::sdl3_window) shell_ejection: bool,     // [ClientGame] cartridgeCaseTime (!=0 = Yes)
    pub(in crate::frontend::sdl3_window) gibs: bool,               // [ClientGame] Gibs
    pub(in crate::frontend::sdl3_window) water_splashes: bool,     // [ClientGame] nosplash (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) show_shadows: bool,       // [ClientGame] noshadows (0=Yes, 1=No)
    pub(in crate::frontend::sdl3_window) smoke_trails: bool,       // [ClientGame] smoketrail (!=0 = Yes)
    pub(in crate::frontend::sdl3_window) auto_switch_weapon: bool, // [Client] autoswitch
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
    pub(in crate::frontend::sdl3_window) fn from_shine_ini(cfg: &Config) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn parse_with_default(bytes: &[u8], mut s: Self) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn serialize(self) -> String {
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
pub(in crate::frontend::sdl3_window) fn native_game_options_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("game_options.ini"))
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn save_game_options_settings(path: &Path, settings: GameOptionsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn native_display_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("display.ini"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) struct SkinDefinition {
    pub(in crate::frontend::sdl3_window) model: Vec<u8>,
    pub(in crate::frontend::sdl3_window) color: i32,
    pub(in crate::frontend::sdl3_window) effector: Vec<u8>,
}

pub(in crate::frontend::sdl3_window) fn parse_skins_ini(bytes: &[u8]) -> Vec<SkinDefinition> {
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

pub(in crate::frontend::sdl3_window) fn unique_player_models(skins: &[SkinDefinition]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for s in skins {
        if !out.iter().any(|m| m.eq_ignore_ascii_case(&s.model)) {
            out.push(s.model.clone());
        }
    }
    out
}

pub(in crate::frontend::sdl3_window) fn skin_colors_for_model(skins: &[SkinDefinition], model: &[u8]) -> Vec<i32> {
    let mut colors: Vec<i32> = skins
        .iter()
        .filter(|s| s.model.eq_ignore_ascii_case(model))
        .map(|s| s.color)
        .collect();
    colors.sort_unstable();
    colors.dedup();
    colors
}

pub(in crate::frontend::sdl3_window) fn find_skin_effector(skins: &[SkinDefinition], model: &[u8], color: i32) -> Option<Vec<u8>> {
    skins
        .iter()
        .find(|s| s.model.eq_ignore_ascii_case(model) && s.color == color)
        .or_else(|| skins.iter().find(|s| s.model.eq_ignore_ascii_case(model)))
        .map(|s| s.effector.clone())
}

#[derive(Clone, Debug)]
pub(in crate::frontend::sdl3_window) struct PlayerSetupSettings {
    pub(in crate::frontend::sdl3_window) name: String,
    pub(in crate::frontend::sdl3_window) model: Vec<u8>,
    pub(in crate::frontend::sdl3_window) color: i32,
    pub(in crate::frontend::sdl3_window) crosshair_type: u8,
}

impl PlayerSetupSettings {
    pub(in crate::frontend::sdl3_window) fn from_shine_ini(cfg: &Config) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn parse_with_default(bytes: &[u8], defaults: Self) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn serialize(&self) -> String {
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
pub(in crate::frontend::sdl3_window) fn native_player_setup_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("player.ini"))
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn save_player_setup_settings(path: &Path, settings: &PlayerSetupSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn save_display_settings(path: &Path, settings: DisplaySettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::sdl3_window) struct AudioSettings {
    pub(in crate::frontend::sdl3_window) music: u8,
    pub(in crate::frontend::sdl3_window) effects: u8,
    pub(in crate::frontend::sdl3_window) muted: bool,
    pub(in crate::frontend::sdl3_window) sound_3d: bool,
    pub(in crate::frontend::sdl3_window) reverse_stereo: bool,
    pub(in crate::frontend::sdl3_window) cd_audio: bool,
}

impl AudioSettings {
    pub(in crate::frontend::sdl3_window) fn parse(bytes: &[u8], defaults: Self) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn serialize(self) -> String {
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

    pub(in crate::frontend::sdl3_window) fn effective(self, volume: u8) -> f32 {
        if self.muted { 0.0 } else { f32::from(volume) / 100.0 }
    }

    pub(in crate::frontend::sdl3_window) fn effective_music(self) -> f32 {
        if self.muted || !self.cd_audio { 0.0 } else { f32::from(self.music) / 100.0 }
    }
}

pub(in crate::frontend::sdl3_window) const SOUND_PANEL_H: f32 = 296.0;
pub(in crate::frontend::sdl3_window) const SOUND_ROW_X: f32 = 12.0;
pub(in crate::frontend::sdl3_window) const SOUND_ROW_W: f32 = 236.0;
pub(in crate::frontend::sdl3_window) const SOUND_ROW_H: f32 = 24.0;
pub(in crate::frontend::sdl3_window) const SOUND_ROW_START_Y: f32 = 60.0;
pub(in crate::frontend::sdl3_window) const SOUND_ROW_STEP_Y: f32 = 28.0;
pub(in crate::frontend::sdl3_window) const SOUND_ROW_COUNT: usize = 6;
pub(in crate::frontend::sdl3_window) const SOUND_STATUS_OFFSET_FROM_BOTTOM: f32 = 52.0;
pub(in crate::frontend::sdl3_window) const SETTINGS_BACK_BTN_X: f32 = 12.0;
pub(in crate::frontend::sdl3_window) const SETTINGS_BACK_BTN_W: f32 = 100.0;
pub(in crate::frontend::sdl3_window) const SETTINGS_BACK_BTN_H: f32 = 22.0;
pub(in crate::frontend::sdl3_window) const SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM: f32 = 32.0;

pub(in crate::frontend::sdl3_window) fn sound_settings_row_rect(row: usize) -> (f32, f32, f32, f32) {
    (
        SOUND_ROW_X,
        SOUND_ROW_START_Y + row as f32 * SOUND_ROW_STEP_Y,
        SOUND_ROW_W,
        SOUND_ROW_H,
    )
}

pub(in crate::frontend::sdl3_window) fn sound_settings_row(x: f32, y: f32) -> Option<(usize, bool)> {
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
pub(in crate::frontend::sdl3_window) fn native_audio_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("audio.ini"))
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn save_audio_settings(path: &Path, settings: AudioSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

pub(in crate::frontend::sdl3_window) fn audio_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(12.0..=248.0).contains(&x) || y < 60.0 { return None; }
    let row = ((y - 60.0) / 28.0) as usize;
    if row >= 3 || (y - 60.0) % 28.0 > 24.0 { return None; }
    Some((row, x >= 130.0))
}

#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::sdl3_window) struct ControlsSettings {
    pub(in crate::frontend::sdl3_window) sensitivity: u16,
    pub(in crate::frontend::sdl3_window) invert_y: bool,
    pub(in crate::frontend::sdl3_window) capture_mouse: bool,
    pub(in crate::frontend::sdl3_window) keys: [u32; 7],
}

pub(in crate::frontend::sdl3_window) const ZOOM_BIND_INDEX: usize = 6;
pub(in crate::frontend::sdl3_window) const BIND_NAMES: [&str; 7] = ["Forward", "Backward", "Left", "Right", "Jump", "Crouch / Down", "Zoom"];
pub(in crate::frontend::sdl3_window) const BIND_KEYS: [&[u8]; 7] = [b"Forward", b"Backward", b"Left", b"Right", b"Jump", b"FlyDown", b"Zoom"];
pub(in crate::frontend::sdl3_window) const DEFAULT_BINDINGS: [u32; 7] = [SDLK_W, SDLK_S, SDLK_A, SDLK_D, SDLK_SPACE, SDLK_C, SDLK_V];

pub(in crate::frontend::sdl3_window) fn bindable_key(key: u32) -> bool {
    (u32::from(b'a')..=u32::from(b'z')).contains(&key)
        || matches!(key, SDLK_SPACE | SDLK_LCTRL | SDLK_RCTRL)
}

pub(in crate::frontend::sdl3_window) fn binding_label(key: u32) -> String {
    match key {
        SDLK_SPACE => "Space".into(),
        SDLK_LCTRL => "LCtrl".into(),
        SDLK_RCTRL => "RCtrl".into(),
        _ => (key as u8 as char).to_ascii_uppercase().to_string(),
    }
}

impl Default for ControlsSettings {
    fn default() -> Self {
        Self { sensitivity: 100, invert_y: false, capture_mouse: true, keys: DEFAULT_BINDINGS }
    }
}

impl ControlsSettings {
    pub(in crate::frontend::sdl3_window) fn parse(bytes: &[u8]) -> Self {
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

    pub(in crate::frontend::sdl3_window) fn serialize(self) -> String {
        let mut text = format!("[Controls]\nSensitivity={}\nInvertY={}\nCaptureMouse={}\n",
            self.sensitivity, u8::from(self.invert_y), u8::from(self.capture_mouse));
        for (name, key) in BIND_KEYS.iter().zip(self.keys) {
            text.push_str(&format!("{}={key}\n", std::str::from_utf8(name).unwrap()));
        }
        text
    }

    pub(in crate::frontend::sdl3_window) fn rebind(&mut self, action: usize, key: u32) {
        if let Some(other) = self.keys.iter().position(|&old| old == key) {
            self.keys.swap(action, other);
        } else {
            self.keys[action] = key;
        }
    }

    pub(in crate::frontend::sdl3_window) fn look(self, yaw: f32, pitch: f32, dx: f32, dy: f32) -> (f32, f32) {
        let scale = 0.22 * f32::from(self.sensitivity) / 100.0;
        let vertical = if self.invert_y { -dy } else { dy };
        ((yaw - dx * scale) % 360.0, (pitch + vertical * scale).clamp(-89.0, 89.0))
    }
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn native_controls_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("controls.ini"))
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn save_controls_settings(path: &Path, settings: ControlsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

