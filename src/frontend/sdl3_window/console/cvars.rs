//! Extended OG cvar handlers wired to live `ShineNative` renderer, OpenGL,
//! audio, video, physics, match, and weapon/tactical rules state.

use crate::engine::runtime::EngineFrameState;
use crate::frontend::map_view::{DoorSoundDefaults, ItemRespawnSettings, MovementSettings, WeaponRulesOverrides};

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
            "r_drawobjects" => {
                self.handle_bool_cvar("r_DrawObjects", "1", arg, |s| s.draw_objects, |s, v| s.draw_objects = v, false);
                return true;
            }
            "r_curves" => {
                self.handle_bool_cvar("r_Curves", "1", arg, |s| s.draw_curves, |s, v| s.draw_curves = v, false);
                return true;
            }
            "r_curvelodbias" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0) {
                        self.curve_lod_bias_override = Some(v);
                        self.push_console_line(format!("\"r_CurveLodBias\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: r_CurveLodBias <float > 0>");
                    }
                } else {
                    let cur = self.curve_lod_bias_override.unwrap_or(150.0);
                    self.push_console_line(format_cvar_query("r_CurveLodBias", cur, "150"));
                }
                return true;
            }
            "r_nomotmodel" => {
                self.handle_bool_cvar("r_NoMotModel", "0", arg, |s| s.no_mot_model, |s, v| s.no_mot_model = v, false);
                return true;
            }
            "r_normalslength" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                        self.normals_length = v;
                        self.push_console_line(format!("\"r_NormalsLength\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: r_NormalsLength <float >= 0>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_NormalsLength", self.normals_length, "10"));
                }
                return true;
            }
            "r_skycull" => {
                self.handle_bool_cvar("r_SkyCull", "1", arg, |s| s.sky_cull, |s, v| s.sky_cull = v, false);
                return true;
            }
            "r_skycolor" => {
                if let Some(raw) = arg {
                    if let Some(rgb) = parse_sky_color(raw) {
                        self.sky_color = rgb;
                        self.sky_color_name = raw.trim().to_string();
                        self.push_console_line(format!("\"r_SkyColor\" is \"{}\"", self.sky_color_name));
                    } else {
                        self.push_console_line("Usage: r_SkyColor <Black|White|Red|Green|Blue|Yellow|Cyan|Magenta|Gray|#RRGGBB|r g b>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_SkyColor", &self.sky_color_name, "Black"));
                }
                return true;
            }
            "r_lightmap" => {
                self.handle_bool_cvar("r_LightMap", "0", arg, |s| s.lightmap_only, |s, v| s.lightmap_only = v, false);
                return true;
            }
            "r_faceplanecull" => {
                self.handle_bool_cvar("r_FacePlaneCull", "1", arg, |s| s.face_plane_cull, |s, v| s.face_plane_cull = v, false);
                return true;
            }
            "con_enable" => {
                self.handle_bool_cvar("con_Enable", "0", arg, |s| s.con_enable, |s, v| s.con_enable = v, false);
                return true;
            }
            "con_predict" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<u8>().ok().filter(|&v| v <= 2) {
                        self.con_predict = v;
                        self.push_console_line(format!("\"con_predict\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: con_predict <0-2>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("con_predict", self.con_predict, "2"));
                }
                return true;
            }
            "con_screenstatfont" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<usize>().ok().filter(|&v| v <= 3) {
                        self.con_screen_stat_font = v;
                        self.push_console_line(format!("\"con_ScreenStatFont\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: con_ScreenStatFont <0-3>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("con_ScreenStatFont", self.con_screen_stat_font, "0"));
                }
                return true;
            }
            "scr_printrenderstatus" => {
                self.handle_bool_cvar("scr_printrenderstatus", "0", arg, |s| s.scr_print_render_status, |s, v| s.scr_print_render_status = v, false);
                return true;
            }
            "cg_showevents" => {
                self.handle_bool_cvar("cg_ShowEvents", "0", arg, |s| s.cg_show_events, |s, v| s.cg_show_events = v, false);
                return true;
            }
            "showactivate" => {
                self.handle_bool_cvar("ShowActivate", "0", arg, |s| s.show_activate, |s, v| s.show_activate = v, false);
                return true;
            }
            "in_initmouse" => {
                self.handle_bool_cvar("in_initmouse", "1", arg, |s| s.in_init_mouse, |s, v| s.in_init_mouse = v, false);
                return true;
            }
            "hostname" => {
                if let Some(raw) = arg {
                    self.hostname = raw.trim().to_string();
                    self.push_console_line(format!("\"hostname\" is \"{}\"", self.hostname));
                } else {
                    self.push_console_line(format_cvar_query("hostname", &self.hostname, "UNNAMED"));
                }
                return true;
            }
            "noexit" => {
                self.handle_bool_cvar("NoExit", "0", arg, |s| s.no_exit, |s, v| s.no_exit = v, false);
                return true;
            }
            "teamplay" => {
                self.handle_bool_cvar("TeamPlay", "0", arg, |s| s.team_play, |s, v| s.team_play = v, false);
                return true;
            }
            "filtertime" => {
                self.handle_bool_cvar("FilterTime", "0", arg, |s| s.filter_time, |s, v| s.filter_time = v, false);
                return true;
            }
            "temp1" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        self.temp1 = v;
                        self.push_console_line(format!("\"temp1\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: temp1 <float>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("temp1", self.temp1, "0"));
                }
                return true;
            }
            "vid_xpos" | "vid_ypos" => {
                let is_x = lower == "vid_xpos";
                let canonical = if is_x { "vid_XPos" } else { "vid_YPos" };
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        if is_x { self.vid_x_pos = v; } else { self.vid_y_pos = v; }
                        unsafe {
                            let _ = SDL_SetWindowPosition(self.window, self.vid_x_pos, self.vid_y_pos);
                        }
                        self.push_console_line(format!("\"{canonical}\" is \"{v}\""));
                    } else {
                        self.push_console_line(format!("Usage: {canonical} <int>"));
                    }
                } else {
                    let mut x = self.vid_x_pos;
                    let mut y = self.vid_y_pos;
                    unsafe {
                        let _ = SDL_GetWindowPosition(self.window, &mut x, &mut y);
                    }
                    let cur = if is_x { x } else { y };
                    self.push_console_line(format_cvar_query(canonical, cur, "0"));
                }
                return true;
            }
            "r_vertexlight" => {
                self.handle_bool_cvar("r_VertexLight", "0", arg, |s| s.vertex_light, |s, v| s.vertex_light = v, false);
                return true;
            }
            "r_intensity" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0) {
                        self.r_intensity = v.clamp(0.5, 4.0);
                        self.push_console_line(format!("\"r_Intensity\" is \"{}\"", self.r_intensity));
                    } else {
                        self.push_console_line("Usage: r_Intensity <0.5-4.0>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_Intensity", self.r_intensity, "1"));
                }
                return true;
            }
            "r_overbrightbits" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<u32>().ok().filter(|&v| v <= 4) {
                        self.r_overbright_bits = v;
                        self.push_console_line(format!("\"r_OverbrightBits\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: r_OverbrightBits <0-4>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_OverbrightBits", self.r_overbright_bits, "1"));
                }
                return true;
            }
            "r_showlightinfo" => {
                self.handle_bool_cvar("r_ShowLightInfo", "0", arg, |s| s.r_show_light_info, |s, v| s.r_show_light_info = v, false);
                return true;
            }
            "r_logusedtextures" => {
                self.handle_bool_cvar("r_LogUsedTextures", "0", arg, |s| s.r_log_used_textures, |s, v| s.r_log_used_textures = v, false);
                if self.r_log_used_textures && arg.is_some() {
                    let total = self.active_map_textures.len();
                    let sample: Vec<String> = self
                        .active_map_textures
                        .iter()
                        .take(20)
                        .map(|(_, name, _)| String::from_utf8_lossy(name).into_owned())
                        .collect();
                    self.push_console_line(format!("Textures ({total}): {}", sample.join(", ")));
                }
                return true;
            }
            "r_motmodellodbias" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 1.0) {
                        self.mot_model_lod_bias = v;
                        self.push_console_line(format!("\"r_MotModelLodBias\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: r_MotModelLodBias <float >= 1>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_MotModelLodBias", self.mot_model_lod_bias, "250"));
                }
                return true;
            }
            "r_motmodelnodeform" => {
                self.handle_bool_cvar("r_MotModelNoDeform", "0", arg, |s| s.mot_model_no_deform, |s, v| s.mot_model_no_deform = v, false);
                return true;
            }
            "r_shininess" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                        self.r_shininess = v;
                        self.push_console_line(format!("\"r_Shininess\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: r_Shininess <float >= 0>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("r_Shininess", self.r_shininess, "15"));
                }
                return true;
            }
            "r_detaildefault" => {
                if let Some(raw) = arg {
                    self.r_detail_default = raw.trim().to_string();
                    self.push_console_line(format!("\"r_DetailDefault\" is \"{}\"", self.r_detail_default));
                } else {
                    self.push_console_line(format_cvar_query("r_DetailDefault", &self.r_detail_default, "Detail/dirty"));
                }
                return true;
            }
            "r_bordertexture" => {
                if let Some(raw) = arg {
                    self.r_border_texture = raw.trim().to_string();
                    self.push_console_line(format!("\"r_BorderTexture\" is \"{}\"", self.r_border_texture));
                } else {
                    self.push_console_line(format_cvar_query("r_BorderTexture", &self.r_border_texture, "Detail/darkgrn"));
                }
                return true;
            }
            "r_custom_offs_viewmodel" => {
                self.handle_bool_cvar("r_Custom_Offs_Viewmodel", "0", arg, |s| s.custom_offs_viewmodel, |s, v| s.custom_offs_viewmodel = v, false);
                return true;
            }
            "r_terrains" => {
                self.handle_bool_cvar("r_Terrains", "1", arg, |s| s.r_terrains, |s, v| s.r_terrains = v, false);
                return true;
            }
            "gl_nohwfog" => {
                self.handle_bool_cvar("gl_NoHWfog", "0", arg, |s| s.gl_no_hw_fog, |s, v| s.gl_no_hw_fog = v, false);
                return true;
            }
            "gl_ignore_errors" => {
                self.handle_bool_cvar("gl_Ignore_Errors", "0", arg, |s| s.gl_ignore_errors, |s, v| s.gl_ignore_errors = v, false);
                return true;
            }
            "gl_log" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<u8>().ok().filter(|&v| v <= 2) {
                        self.gl_log = v;
                        self.push_console_line(format!("\"gl_Log\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: gl_Log <0-2>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("gl_Log", self.gl_log, "0"));
                }
                return true;
            }
            "gl_bumpmode" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<u8>().ok().filter(|&v| v <= 2) {
                        self.gl_bump_mode = v;
                        self.push_console_line(format!("\"gl_BumpMode\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: gl_BumpMode <0-2>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("gl_BumpMode", self.gl_bump_mode, "1"));
                }
                return true;
            }
            "gl_bumpshadowing" => {
                self.handle_bool_cvar("gl_BumpShadowing", "0", arg, |s| s.gl_bump_shadowing, |s, v| s.gl_bump_shadowing = v, false);
                return true;
            }
            "gl_maxtexturesize" => {
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<u32>() {
                        self.gl_max_texture_size = v;
                        self.push_console_line(format!("\"gl_MaxTextureSize\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: gl_MaxTextureSize <uint>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("gl_MaxTextureSize", self.gl_max_texture_size, "0"));
                }
                return true;
            }
            "gl_ext_texture_filter_anisotropic" => {
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let on = v != 0;
                        self.advanced_graphics.anisotropic_filtering = on;
                        if let Some(map) = &self.active_map {
                            map.set_texture_filter_options(
                                self.display_settings.linear_filter,
                                self.advanced_graphics.mip_mapping,
                                self.advanced_graphics.trilinear_filter,
                                on,
                            );
                        }
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"GL_EXT_texture_filter_anisotropic\" is \"{}\"", i32::from(on)));
                    } else {
                        self.push_console_line("Usage: GL_EXT_texture_filter_anisotropic <0|1>");
                    }
                } else {
                    self.push_console_line(format_cvar_query(
                        "GL_EXT_texture_filter_anisotropic",
                        i32::from(self.advanced_graphics.anisotropic_filtering),
                        "0",
                    ));
                }
                return true;
            }
            "gl_clear" => {
                self.handle_bool_cvar("gl_Clear", "0", arg, |s| s.gl_clear, |s, v| s.gl_clear = v, false);
                return true;
            }
            "gl_finish" => {
                self.handle_bool_cvar("gl_Finish", "1", arg, |s| s.gl_finish, |s, v| s.gl_finish = v, false);
                return true;
            }
            "gl_offsetfactor" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        self.polygon_offset_factor = v;
                        self.push_console_line(format!("\"gl_OffsetFactor\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: gl_OffsetFactor <float>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("gl_OffsetFactor", self.polygon_offset_factor, "-1"));
                }
                return true;
            }
            "gl_offsetunits" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        self.polygon_offset_units = v;
                        self.push_console_line(format!("\"gl_OffsetUnits\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: gl_OffsetUnits <float>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("gl_OffsetUnits", self.polygon_offset_units, "-2"));
                }
                return true;
            }
            "gl_texturefilter" => {
                let current_name = match (
                    self.display_settings.linear_filter,
                    self.advanced_graphics.mip_mapping,
                    self.advanced_graphics.trilinear_filter,
                ) {
                    (false, false, _) => "GL_NEAREST",
                    (true, false, false) => "GL_LINEAR",
                    (false, true, false) => "GL_NEAREST_MIPMAP_NEAREST",
                    (true, true, false) => "GL_LINEAR_MIPMAP_NEAREST",
                    (false, true, true) => "GL_NEAREST_MIPMAP_LINEAR",
                    (_, _, true) => "GL_LINEAR_MIPMAP_LINEAR",
                };
                if let Some(raw) = arg {
                    let upper = raw.trim().to_ascii_uppercase();
                    let parsed = match upper.as_str() {
                        "GL_NEAREST" => Some((false, false, false, "GL_NEAREST")),
                        "GL_LINEAR" => Some((true, false, false, "GL_LINEAR")),
                        "GL_NEAREST_MIPMAP_NEAREST" => Some((false, true, false, "GL_NEAREST_MIPMAP_NEAREST")),
                        "GL_LINEAR_MIPMAP_NEAREST" => Some((true, true, false, "GL_LINEAR_MIPMAP_NEAREST")),
                        "GL_NEAREST_MIPMAP_LINEAR" => Some((false, true, true, "GL_NEAREST_MIPMAP_LINEAR")),
                        "GL_LINEAR_MIPMAP_LINEAR" => Some((true, true, true, "GL_LINEAR_MIPMAP_LINEAR")),
                        _ => None,
                    };
                    if let Some((linear, mip, trilinear, canonical)) = parsed {
                        self.display_settings.linear_filter = linear;
                        self.advanced_graphics.mip_mapping = mip;
                        self.advanced_graphics.trilinear_filter = trilinear;
                        if let Some(map) = &self.active_map {
                            map.set_texture_filter_options(
                                linear,
                                mip,
                                trilinear,
                                self.advanced_graphics.anisotropic_filtering,
                            );
                        }
                        let _ = self.persist_config();
                        self.push_console_line(format!("\"gl_TextureFilter\" is \"{canonical}\""));
                    } else {
                        self.push_console_line(format!("Bad texture filter name <{raw}>"));
                    }
                } else {
                    self.push_console_line(format_cvar_query("gl_TextureFilter", current_name, "GL_LINEAR_MIPMAP_NEAREST"));
                }
                return true;
            }
            "bodyque_time" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                        if let Some(map) = self.active_map.as_mut() {
                            map.bodyque_time = v;
                            self.push_console_line(format!("\"bodyque_time\" is \"{v}\""));
                        } else {
                            self.push_console_line("Not in a map.");
                        }
                    } else {
                        self.push_console_line("Usage: bodyque_time <float >= 0>");
                    }
                } else {
                    let cur = self.active_map.as_ref().map_or(10.0, |m| m.bodyque_time);
                    self.push_console_line(format_cvar_query("bodyque_time", cur, "10"));
                }
                return true;
            }
            "pausable" => {
                self.handle_bool_cvar("Pausable", "1", arg, |s| s.pausable, |s, v| s.pausable = v, false);
                return true;
            }
            "maxfps" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                        self.max_fps = v;
                        self.push_console_line(format!("\"maxFPS\" is \"{v}\""));
                    } else {
                        self.push_console_line("Usage: maxFPS <float >= 0>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("maxFPS", self.max_fps, "90"));
                }
                return true;
            }
            "m_filter" => {
                self.handle_bool_cvar("m_filter", "0", arg, |s| s.mouse_filter, |s, v| s.mouse_filter = v, false);
                return true;
            }
            "cg_marktime" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                        if let Some(map) = self.active_map.as_mut() {
                            map.mark_time = v;
                            self.push_console_line(format!("\"cg_MarkTime\" is \"{v}\""));
                        } else {
                            self.push_console_line("Not in a map.");
                        }
                    } else {
                        self.push_console_line("Usage: cg_MarkTime <float >= 0>");
                    }
                } else {
                    let cur = self.active_map.as_ref().map_or(200.0, |m| m.mark_time);
                    self.push_console_line(format_cvar_query("cg_MarkTime", cur, "200"));
                }
                return true;
            }
            "cg_nofootsteps" | "cg_nosound" | "sv_weaponstay" => {
                let canonical = match lower.as_str() {
                    "cg_nofootsteps" => "cg_NoFootSteps",
                    "cg_nosound" => "cg_NoSound",
                    _ => "sv_weaponstay",
                };
                if let Some(raw) = arg {
                    if let Ok(v) = raw.parse::<i32>() {
                        let normalized = i32::from(v != 0).to_string();
                        self.cvar_store.insert(lower, normalized.clone());
                        self.push_console_line(format!("\"{canonical}\" is \"{normalized}\""));
                    } else {
                        self.push_console_line(format!("Usage: {canonical} <0|1>"));
                    }
                } else {
                    let cur = i32::from(self.cvar_bool(&lower, false));
                    self.push_console_line(format_cvar_query(canonical, cur, "0"));
                }
                return true;
            }
            "sv_ambient_volume" => {
                if let Some(raw) = arg {
                    if let Some(v) = raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                        self.sfx.ambient_volume = v.clamp(0.0, 2.0);
                        self.push_console_line(format!("\"sv_ambient_volume\" is \"{}\"", self.sfx.ambient_volume));
                    } else {
                        self.push_console_line("Usage: sv_ambient_volume <0.0-2.0>");
                    }
                } else {
                    self.push_console_line(format_cvar_query("sv_ambient_volume", self.sfx.ambient_volume, "0.5"));
                }
                return true;
            }
            "sv_rulemodgame" => {
                if let Some(raw) = arg {
                    let mode = if raw.eq_ignore_ascii_case("Tactical") {
                        Some("Tactical")
                    } else if raw.eq_ignore_ascii_case("Arcade") {
                        Some("Arcade")
                    } else {
                        None
                    };
                    if let Some(canonical) = mode {
                        self.cvar_store.insert("sv_rulemodgame".into(), canonical.to_string());
                        if let Some(sess) = self.game_session.as_mut() {
                            sess.match_state.weapon_rules.tactical_mode = canonical == "Tactical";
                        }
                        self.push_console_line(format!("\"sv_RuleModGame\" is \"{canonical}\""));
                    } else {
                        self.push_console_line("Usage: sv_RuleModGame <Arcade|Tactical>");
                    }
                } else {
                    let cur = self
                        .game_session
                        .as_ref()
                        .map(|s| if s.match_state.weapon_rules.tactical_mode { "Tactical" } else { "Arcade" })
                        .or_else(|| self.cvar_store.get("sv_rulemodgame").map(String::as_str))
                        .unwrap_or("Arcade");
                    self.push_console_line(format_cvar_query("sv_RuleModGame", cur, "Arcade"));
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
                            sess.match_state.weapon_rules.bot_damage_factor = if s >= 3 { 1.5 } else { 1.0 };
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

        // 6b. Default door/mover sound cvars (6 cvars).
        if DoorSoundDefaults::default().query_cvar(&lower).is_some() {
            if let Some(raw) = arg {
                if let Some(res) = self.door_sound_defaults.set_cvar(&lower, raw) {
                    match res {
                        Ok((canonical, val)) => {
                            if let Some(map) = self.active_map.as_mut() {
                                map.door_sound_defaults = self.door_sound_defaults.clone();
                            }
                            self.push_console_line(format!("\"{canonical}\" is \"{val}\""));
                        }
                        Err(usage) => self.push_console_line(usage),
                    }
                }
            } else {
                let cfg = self
                    .active_map
                    .as_ref()
                    .map_or(&self.door_sound_defaults, |m| &m.door_sound_defaults);
                if let Some((canonical, cur, default)) = cfg.query_cvar(&lower) {
                    self.push_console_line(format_cvar_query(canonical, cur, default));
                }
            }
            return true;
        }

        // 7. Item respawn cvars (11 cvars).
        if let Some(raw) = arg {
            if ItemRespawnSettings::default().query_cvar(&lower).is_some() {
                if let Some(map) = self.active_map.as_mut() {
                    if let Some(res) = map.item_respawn.set_cvar(&lower, raw) {
                        match res {
                            Ok((canonical, val)) => self.push_console_line(format!("\"{canonical}\" is \"{val}\"")),
                            Err(usage) => self.push_console_line(usage),
                        }
                    }
                } else {
                    self.push_console_line("Not in a map.");
                }
                return true;
            }
        } else {
            let defaults = ItemRespawnSettings::default();
            let cfg = self.active_map.as_ref().map_or(&defaults, |m| &m.item_respawn);
            if let Some((canonical, cur, default)) = cfg.query_cvar(&lower) {
                self.push_console_line(format_cvar_query(canonical, cur, default));
                return true;
            }
        }

        // 8. Movement / server physics cvars (20 cvars).
        if let Some(raw) = arg {
            if MovementSettings::default().query_cvar(&lower).is_some() {
                if let Some(map) = self.active_map.as_mut() {
                    if let Some(res) = map.movement.set_cvar(&lower, raw) {
                        match res {
                            Ok((canonical, val)) => self.push_console_line(format!("\"{canonical}\" is \"{val}\"")),
                            Err(usage) => self.push_console_line(usage),
                        }
                    }
                } else {
                    self.push_console_line("Not in a map.");
                }
                return true;
            }
        } else {
            let defaults = MovementSettings::default();
            let cfg = self.active_map.as_ref().map_or(&defaults, |m| &m.movement);
            if let Some((canonical, cur, default)) = cfg.query_cvar(&lower) {
                self.push_console_line(format_cvar_query(canonical, cur, default));
                return true;
            }
        }

        // 9. Weapon / sonic / tactical / speed / bot-damage cvars (63 cvars).
        if let Some(raw) = arg {
            if WeaponRulesOverrides::default().query_cvar(&lower).is_some() {
                if let Some(sess) = self.game_session.as_mut() {
                    if let Some(res) = sess.match_state.weapon_rules.set_cvar(&lower, raw) {
                        match res {
                            Ok((canonical, val)) => {
                                if lower == "pl_maxspeed"
                                    && let Some(map) = self.active_map.as_mut()
                                {
                                    map.movement.max_speed = sess.match_state.weapon_rules.max_speed;
                                }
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

fn parse_sky_color(raw: &str) -> Option<[f32; 3]> {
    let trimmed = raw.trim();
    let named = match trimmed.to_ascii_lowercase().as_str() {
        "black" => Some([0.0, 0.0, 0.0]),
        "white" => Some([1.0, 1.0, 1.0]),
        "red" => Some([1.0, 0.0, 0.0]),
        "green" => Some([0.0, 1.0, 0.0]),
        "blue" => Some([0.0, 0.0, 1.0]),
        "yellow" => Some([1.0, 1.0, 0.0]),
        "cyan" => Some([0.0, 1.0, 1.0]),
        "magenta" => Some([1.0, 0.0, 1.0]),
        "gray" | "grey" => Some([0.5, 0.5, 0.5]),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    if let Some(hex) = trimmed.strip_prefix('#').filter(|h| h.len() == 6) {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        return Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]);
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() == 3 {
        let r = parts[0].parse::<f32>().ok()?;
        let g = parts[1].parse::<f32>().ok()?;
        let b = parts[2].parse::<f32>().ok()?;
        if !r.is_finite() || !g.is_finite() || !b.is_finite() || r < 0.0 || g < 0.0 || b < 0.0 {
            return None;
        }
        let scale = if r > 1.0 || g > 1.0 || b > 1.0 { 1.0 / 255.0 } else { 1.0 };
        return Some([(r * scale).clamp(0.0, 1.0), (g * scale).clamp(0.0, 1.0), (b * scale).clamp(0.0, 1.0)]);
    }
    None
}
