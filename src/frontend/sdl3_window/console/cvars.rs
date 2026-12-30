//! Extended OG cvar handlers wired to live `ShineNative` renderer, OpenGL,
//! audio, video, physics, match, and weapon/tactical rules state.

use crate::engine::runtime::EngineFrameState;
use crate::frontend::map_view::WeaponRulesOverrides;

use super::super::ffi::*;
use super::super::settings::*;
use super::super::*;
use super::format_cvar_query;

type AdvBoolCvar = (
    &'static str,
    &'static str,
    &'static str,
    bool, // inverted relative to AdvancedGraphicsSettings field
    fn(&AdvancedGraphicsSettings) -> bool,
    fn(&mut AdvancedGraphicsSettings) -> &mut bool,
);

const ADV_BOOL_CVARS: &[AdvBoolCvar] = &[
    ("r_skyflat", "r_SkyFlat", "0", true, |s| s.sky_texture, |s| &mut s.sky_texture),
    ("r_sunflares", "r_SunFlares", "1", false, |s| s.lens_flares, |s| &mut s.lens_flares),
    ("r_coronas", "r_Coronas", "1", false, |s| s.coronas, |s| &mut s.coronas),
    ("r_usebumpmap", "r_UseBumpmap", "0", false, |s| s.bump_mapping, |s| &mut s.bump_mapping),
    ("r_noportals", "r_NoPortals", "0", true, |s| s.portals, |s| &mut s.portals),
    ("r_nolightstyles", "r_NoLightStyles", "0", true, |s| s.light_styles, |s| &mut s.light_styles),
    ("r_texprocedures", "r_TexProcedures", "1", false, |s| s.tex_procedures, |s| &mut s.tex_procedures),
    ("r_nofog", "r_NoFog", "0", true, |s| s.show_fog, |s| &mut s.show_fog),
    ("r_detailtextures", "r_DetailTextures", "0", false, |s| s.detail_textures, |s| &mut s.detail_textures),
    ("r_dynamiclights", "r_DynamicLights", "1", false, |s| s.dynamic_lights, |s| &mut s.dynamic_lights),
    ("r_nolightcalc", "r_NoLightCalc", "0", true, |s| s.model_lighting, |s| &mut s.model_lighting),
    ("r_compresstextures", "r_CompressTextures", "1", false, |s| s.compressed_textures, |s| &mut s.compressed_textures),
    ("r_shadows", "r_Shadows", "0", false, |s| s.enhanced_shadows, |s| &mut s.enhanced_shadows),
    (
        "r_texture_filter_anisotropic",
        "r_Texture_Filter_Anisotropic",
        "0",
        false,
        |s| s.anisotropic_filtering,
        |s| &mut s.anisotropic_filtering,
    ),
    ("r_noparticles", "r_NoParticles", "0", true, |s| s.particles, |s| &mut s.particles),
    ("r_trees", "r_Trees", "1", false, |s| s.trees, |s| &mut s.trees),
    ("r_hwlights", "r_HWLights", "1", false, |s| s.hw_lights, |s| &mut s.hw_lights),
    ("r_simplemipmaps", "r_SimpleMipmaps", "1", true, |s| s.mipmap_quality_high, |s| &mut s.mipmap_quality_high),
    ("r_texresolution", "r_TexResolution", "1", false, |s| s.texture_quality_high, |s| &mut s.texture_quality_high),
    ("r_fognotess", "r_FogNoTess", "1", true, |s| s.fog_quality_high, |s| &mut s.fog_quality_high),
    ("r_skyquality", "r_SkyQuality", "1", false, |s| s.sky_quality_high, |s| &mut s.sky_quality_high),
];

impl Sdl3Window {
    pub(super) fn try_handle_extended_cvar(
        &mut self,
        cmd: &str,
        engine_state: &mut EngineFrameState,
    ) -> bool {
        let trimmed = cmd.trim();
        let (name, arg) = match trimmed.split_once(char::is_whitespace) {
            Some((n, rest)) => {
                let val = rest.trim().trim_matches('"');
                (n, (!val.is_empty()).then_some(val))
            }
            None => (trimmed, None),
        };
        let lower = name.to_ascii_lowercase();

        // 1. Direct Sdl3Window renderer cvars.
        match lower.as_str() {
            "r_novis" => {
                self.handle_bool_cvar("r_NoVis", "0", arg, |s| s.no_vis, |s, v| s.no_vis = v, false);
                return true;
            }
            "r_detailnums" => {
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let clamped = v.clamp(0, 8) as u32;
                        self.detail_nums = clamped;
                        self.push_console_line(format!("\"r_DetailNums\" is \"{clamped}\""));
                    } else {
                        self.push_console_line("Usage: r_DetailNums <0-8>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_DetailNums", self.detail_nums, "2"));
                }
                return true;
            }
            "r_skyrendtype" => {
                self.handle_bool_cvar("r_SkyRendType", "1", arg, |s| s.sky_rend_type, |s, v| s.sky_rend_type = v, false);
                return true;
            }
            "r_mapoverbrightbits" => {
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let clamped = v.clamp(0, 15) as u32;
                        self.lightmap_shift = clamped;
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"r_MapOverbrightBits\" is \"{clamped}\""));
                    } else {
                        self.push_console_line("Usage: r_MapOverbrightBits <0-15>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_MapOverbrightBits", self.lightmap_shift, "2"));
                }
                return true;
            }
            "r_hand" => {
                self.handle_bool_cvar(
                    "r_Hand",
                    "1",
                    arg,
                    |s| s.game_options.show_weapon,
                    |s, v| s.game_options.show_weapon = v,
                    true,
                );
                return true;
            }
            "r_curvesubdivisions" => {
                let cur = match self.advanced_graphics.world_detail {
                    3 => 1,
                    0 => 2,
                    1 => 4,
                    _ => 6,
                };
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        self.advanced_graphics.world_detail = match v {
                            ..=1 => 3,
                            2 => 0,
                            3..=4 => 1,
                            _ => 2,
                        };
                        let mapped = match self.advanced_graphics.world_detail {
                            3 => 1,
                            0 => 2,
                            1 => 4,
                            _ => 6,
                        };
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"r_CurveSubdivisions\" is \"{mapped}\""));
                    } else {
                        self.push_console_line("Usage: r_CurveSubdivisions <1|2|4|6>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_CurveSubdivisions", cur, "4"));
                }
                return true;
            }
            _ => {}
        }

        // 2. Advanced graphics renderer cvars.
        if let Some(&(key, canonical, default, inverted, get, get_mut)) =
            ADV_BOOL_CVARS.iter().find(|&&(k, _, _, _, _, _)| k == lower)
        {
            if let Some(raw) = arg {
                if let Ok(v) = raw.parse::<i32>() {
                    let on = v != 0;
                    *get_mut(&mut self.advanced_graphics) = if inverted { !on } else { on };
                    if key == "r_texture_filter_anisotropic"
                        && let Some(map) = &self.active_map
                    {
                        map.set_texture_filter_options(
                            self.display_settings.linear_filter,
                            self.advanced_graphics.mip_mapping,
                            self.advanced_graphics.trilinear_filter,
                            self.advanced_graphics.anisotropic_filtering,
                        );
                    }
                    let _ = self.persist_config();
                    self.push_console_line(format!("\"{canonical}\" is \"{}\"", i32::from(on)));
                } else {
                    self.push_console_line(format!("Usage: {canonical} <0|1>"));
                }
            } else {
                let raw_val = get(&self.advanced_graphics);
                let cur = i32::from(if inverted { !raw_val } else { raw_val });
                self.push_console_line(format_cvar_query(canonical, cur, default));
            }
            return true;
        }

        // 3. OpenGL VSync cvars.
        match lower.as_str() {
            "gl_swapinterval" | "gl_ext_swapcontrol" => {
                let (canonical, default) = if lower == "gl_swapinterval" {
                    ("gl_SwapInterval", "0")
                } else {
                    ("GL_EXT_swapcontrol", "1")
                };
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let on = v != 0;
                        if unsafe { SDL_GL_SetSwapInterval(i32::from(on)) } {
                            self.display_settings.vsync = on;
                            let _ = self.persist_config();
                            self.push_console_line(format!("\"{canonical}\" is \"{}\"", i32::from(on)));
                        } else {
                            self.push_console_line("VSync change not supported.");
                        }
                    } else {
                        self.push_console_line(format!("Usage: {canonical} <0|1>"));
                    }
                } else {
                    self.push_console_line(format_cvar_query(canonical, i32::from(self.display_settings.vsync), default));
                }
                return true;
            }
            // 4. Audio cvars.
            "s_nosound" => {
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let muted = v != 0;
                        self.audio_settings.muted = muted;
                        self.music.set_volume(self.audio_settings.effective_music());
                        self.sfx.set_volume(self.audio_settings.effective(self.audio_settings.effects));
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"s_NoSound\" is \"{}\"", i32::from(muted)));
                    } else {
                        self.push_console_line("Usage: s_NoSound <0|1>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("s_NoSound", i32::from(self.audio_settings.muted), "0"));
                }
                return true;
            }
            "s_nomusic" => {
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let no_music = v != 0;
                        self.audio_settings.cd_audio = !no_music;
                        if no_music {
                            self.music.stop();
                        }
                        self.music.set_volume(self.audio_settings.effective_music());
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"s_NoMusic\" is \"{}\"", i32::from(no_music)));
                    } else {
                        self.push_console_line("Usage: s_NoMusic <0|1>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("s_NoMusic", i32::from(!self.audio_settings.cd_audio), "0"));
                }
                return true;
            }
            "s_sfxvolume" => {
                if let Some(raw) = arg {
                    if let Some(vol) = raw.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        let clamped = vol.clamp(0.0, 1.0);
                        self.audio_settings.effects = (clamped * 100.0).round() as u8;
                        self.sfx.set_volume(self.audio_settings.effective(self.audio_settings.effects));
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"s_SfxVolume\" is \"{:.2}\"", self.audio_settings.effects as f32 / 100.0));
                    } else {
                        self.push_console_line("Usage: s_SfxVolume <0.0-1.0>");
                    }
                } else {
                    let cur = format!("{:.2}", self.audio_settings.effects as f32 / 100.0);
                    self.push_console_line(format_cvar_query("s_SfxVolume", cur, "0.8"));
                }
                return true;
            }
            "s_musvolume" | "s_cdvolume" => {
                let (canonical, default) = if lower == "s_musvolume" {
                    ("s_MusVolume", "0.8")
                } else {
                    ("s_CDVolume", "1")
                };
                if let Some(raw) = arg {
                    if let Some(vol) = raw.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        let clamped = vol.clamp(0.0, 1.0);
                        self.audio_settings.music = (clamped * 100.0).round() as u8;
                        self.music.set_volume(self.audio_settings.effective_music());
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"{canonical}\" is \"{:.2}\"", self.audio_settings.music as f32 / 100.0));
                    } else {
                        self.push_console_line(format!("Usage: {canonical} <0.0-1.0>"));
                    }
                } else {
                    let cur = format!("{:.2}", self.audio_settings.music as f32 / 100.0);
                    self.push_console_line(format_cvar_query(canonical, cur, default));
                }
                return true;
            }
            // 5. Video cvars.
            "vid_gamma" => {
                if let Some(raw) = arg {
                    if let Some(gamma) = raw.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        let clamped = gamma.clamp(0.5, 3.0);
                        self.display_settings.brightness = gamma_to_brightness(clamped);
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"vid_Gamma\" is \"{:.2}\"", brightness_to_gamma(self.display_settings.brightness)));
                    } else {
                        self.push_console_line("Usage: vid_Gamma <0.5-3.0>");
                    }
                } else {
                    let cur = format!("{:.2}", brightness_to_gamma(self.display_settings.brightness));
                    self.push_console_line(format_cvar_query("vid_Gamma", cur, "1.2"));
                }
                return true;
            }
            "vid_fullscreen" => {
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let fullscreen = v != 0;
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
                            self.push_console_line(format!("\"vid_FullScreen\" is \"{}\"", i32::from(fullscreen)));
                        } else {
                            self.push_console_line("Could not change fullscreen.");
                        }
                    } else {
                        self.push_console_line("Usage: vid_FullScreen <0|1>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("vid_FullScreen", i32::from(self.sub_menu.fullscreen), "0"));
                }
                return true;
            }
            "vid_width" => {
                if let Some(raw) = arg {
                    if let Some(w) = raw.parse::<i32>().ok().filter(|&v| (640..=7680).contains(&v)) {
                        self.apply_resolution(w, self.height, engine_state);
                        self.push_console_line(format!("\"vid_Width\" is \"{}\"", self.width));
                    } else {
                        self.push_console_line("Usage: vid_Width <640-7680>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("vid_Width", self.width, "640"));
                }
                return true;
            }
            "vid_height" => {
                if let Some(raw) = arg {
                    if let Some(h) = raw.parse::<i32>().ok().filter(|&v| (480..=4320).contains(&v)) {
                        self.apply_resolution(self.width, h, engine_state);
                        self.push_console_line(format!("\"vid_Height\" is \"{}\"", self.height));
                    } else {
                        self.push_console_line("Usage: vid_Height <480-4320>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("vid_Height", self.height, "480"));
                }
                return true;
            }
            // 6. Physics & match cvars.
            "sv_gravity" => {
                if let Some(raw) = arg {
                    if let Some(g) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                        if let Some(map) = self.active_map.as_mut() {
                            map.gravity = g;
                            self.push_console_line(format!("\"sv_gravity\" is \"{g}\""));
                        } else {
                            self.push_console_line("Not in a map.");
                        }
                    } else {
                        self.push_console_line("Usage: sv_gravity <float >= 0>");
                    }
                } else {
                    let cur = self.active_map.as_ref().map_or(800.0, |m| m.gravity);
                    self.push_console_line(format_cvar_query("sv_gravity", cur, "800"));
                }
                return true;
            }
            "skill" => {
                if let Some(raw) = arg {
                    if let Some(s) = raw.parse::<usize>().ok().filter(|&v| v <= 3) {
                        self.sub_menu.bot_skill = s;
                        if let Some(sess) = self.game_session.as_mut() {
                            sess.match_state.bot_skill = s;
                        }
                        self.push_console_line(format!("\"Skill\" is \"{s}\""));
                    } else {
                        self.push_console_line("Usage: Skill <0-3>");
                    }
                } else {
                    let cur = self.game_session.as_ref().map_or(self.sub_menu.bot_skill, |s| s.match_state.bot_skill);
                    self.push_console_line(format_cvar_query("Skill", cur, "1"));
                }
                return true;
            }
            "intro_played" => {
                self.handle_bool_cvar(
                    "Intro_played",
                    "0",
                    arg,
                    |s| s.intro_played,
                    |s, v| s.intro_played = v,
                    true,
                );
                return true;
            }
            _ => {}
        }

        // 7. Weapon / sonic / tactical / speed cvars (56 cvars).
        if let Some(raw) = arg {
            if WeaponRulesOverrides::default().query_cvar(&lower).is_some() {
                if let Some(sess) = self.game_session.as_mut() {
                    if let Some(res) = sess.match_state.weapon_rules.set_cvar(&lower, raw) {
                        match res {
                            Ok((canonical, val)) => {
                                self.push_console_line(format!("\"{canonical}\" is \"{val}\""));
                            }
                            Err(usage) => self.push_console_line(usage),
                        }
                    }
                } else {
                    self.push_console_line("Not in a map.");
                }
                return true;
            }
        } else {
            let defaults = WeaponRulesOverrides::default();
            let rules = self
                .game_session
                .as_ref()
                .map_or(&defaults, |s| &s.match_state.weapon_rules);
            if let Some((canonical, cur, default)) = rules.query_cvar(&lower) {
                self.push_console_line(format_cvar_query(canonical, cur, default));
                return true;
            }
        }

        false
    }

    fn handle_bool_cvar(
        &mut self,
        canonical: &str,
        default: &str,
        arg: Option<&str>,
        get: fn(&Self) -> bool,
        set: fn(&mut Self, bool),
        persist: bool,
    ) {
        if let Some(raw) = arg {
            if let Ok(v) = raw.parse::<i32>() {
                let on = v != 0;
                set(self, on);
                if persist {
                    let _ = self.persist_config();
                }
                self.push_console_line(format!("\"{canonical}\" is \"{}\"", i32::from(on)));
            } else {
                self.push_console_line(format!("Usage: {canonical} <0|1>"));
            }
        } else {
            self.push_console_line(format_cvar_query(canonical, i32::from(get(self)), default));
        }
    }
}
