//! Linux SDL3 window, OpenGL context, and event pump for `ShineNative`.

mod audio;
mod console;
mod ffi;
mod gl_textures;
mod render;
mod session;
mod settings;
#[cfg(test)]
mod tests;

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::engine::runtime::{
    EngineFrameState, InputEventQueue, MainLoopState, QueuedInputEvent, load_bot_definitions,
    run_main_loop,
};
use crate::engine::startup::Config;
use crate::renderer::fire::DeskFire;
use crate::renderer::formats::font::{FontGlyph32, FontMetrics};
use crate::renderer::formats::resource::load_named_texture_source;
use crate::renderer::formats::smd::SmdModelData;

use audio::*;
#[cfg(target_os = "windows")]
use ffi::win_sdl3::*;
use ffi::*;
use gl_textures::*;
use session::*;
use settings::*;

pub use ffi::{
    RawSdlEvent, SdlKeyboardEvent, SdlMouseButtonEvent, SdlMouseMotionEvent, SdlMouseWheelEvent,
    apply_sdl3_event,
};

/// Owned SDL3 window and OpenGL context on Linux.
pub struct Sdl3Window {
    pub(super) window: *mut c_void,
    pub(super) gl_context: *mut c_void,
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) sky: Option<GlTexture>,
    pub(super) clouds: Option<GlTexture>,
    pub(super) backdrop: Option<GlTexture>,
    pub(super) desk_logo_3d: Option<DeskLogo3D>,
    pub(super) textures_dir: Option<PathBuf>,
    pub(super) mission_preview: Option<GlTexture>,
    pub(super) iface_tex: Option<GlTexture>,
    pub(super) crosshair_tex: Option<GlTexture>,
    pub(super) crosshair_ring_tex: Option<GlTexture>,
    pub(super) weapon_hud_icons: [Option<GlTexture>; 9],
    pub(super) player_portraits: Vec<(&'static str, GlTexture)>,
    pub(super) font: Option<BitmapFont>,
    pub(super) layout: MenuLayout,
    pub(super) sub_menu: SubMenuData,
    pub(super) selected_button: Option<usize>,
    pub(super) settings_sub: Option<usize>,
    pub(super) display_settings: DisplaySettings,
    pub(super) advanced_graphics: AdvancedGraphicsSettings,
    pub(super) sky_rend_type: bool,
    pub(super) sky_color: [f32; 3],
    pub(super) sky_always: bool,
    pub(super) two_part_fog: bool,
    pub(super) lightmap_shift: u32,
    pub(super) detail_distance: f32,
    pub(super) detail_scale: f32,
    pub(super) detail_nums: u32,
    pub(super) ambient_light_scale: f32,
    pub(super) direct_light_scale: f32,
    pub(super) corona_fade: f32,
    pub(super) z_near: f32,
    pub(super) z_far: f32,
    pub(super) wave_scale: f32,
    pub(super) smooth_dlights: bool,
    pub(super) full_bright: bool,
    pub(super) portals_recursive: bool,
    pub(super) no_bind_textures: bool,
    pub(super) show_lines: bool,
    pub(super) show_normals: bool,
    pub(super) no_vis: bool,
    pub(super) lock_pvs: bool,
    pub(super) mesh_model_lod_bias: f32,
    pub(super) no_mesh_model: bool,
    pub(super) no_cull: bool,
    pub(super) draw_world: bool,
    pub(super) no_draw: bool,
    pub(super) game_options: GameOptionsSettings,
    pub(super) skins: Vec<SkinDefinition>,
    pub(super) player_setup: PlayerSetupSettings,
    pub(super) preferred_player_model: Vec<u8>,
    pub(super) audio_settings: AudioSettings,
    pub(super) controls_settings: ControlsSettings,
    pub(super) bindings_open: bool,
    pub(super) advanced_graphics_open: bool,
    pub(super) pause_menu_open: bool,
    pub(super) binding_wait: Option<usize>,
    pub(super) welcome_open: bool,
    pub(super) welcome_show_next: bool,
    pub(super) console_open: bool,
    pub(super) player_name_editing: bool,
    pub(super) taunt_menu_open: bool,
    pub(super) radio_menu_stage: Option<u8>,
    pub(super) radio_target_name: String,
    pub(super) scr_drawfps: bool,
    pub(super) scr_graph_frametime: bool,
    pub(super) scr_graph_velocity: bool,
    pub(super) scr_printspeed: bool,
    pub(super) scr_centertime: f32,
    pub(super) frame_time_samples: Vec<f32>,
    pub(super) velocity_samples: Vec<f32>,
    pub(super) hud_feed: Vec<(String, f32)>,
    pub(super) console_input: String,
    pub(super) console_lines: Vec<String>,
    pub(super) mouse_vx: f32,
    pub(super) mouse_vy: f32,
    pub(super) start_time: Instant,
    pub(super) last_frame_time: Instant,
    pub(super) fps_smoothed: f32,
    pub(super) music: MenuMusicPlayer,
    pub(super) sfx: SfxPlayer,
    pub(super) active_map: Option<crate::frontend::map_view::LoadedMap>,
    pub(super) demo_player: Option<crate::engine::demo::DemoPlayer<std::io::BufReader<std::fs::File>>>,
    pub(super) demo_playing_name: Option<String>,
    pub(super) demo_recorder: Option<(crate::engine::demo::DemoRecorder, Instant)>,
    pub(super) demo_recording_info: Option<(String, PathBuf)>,
    pub(super) demo_timedemo: Option<(Instant, u32)>,
    pub(super) game_session: Option<ActiveGameSession>,
    pub(super) relative_mouse: bool,
    pub(super) cam_pos: [f32; 3],
    pub(super) cam_yaw: f32,
    pub(super) cam_pitch: f32,
    pub(super) keys_held: std::collections::HashSet<u32>,
    pub(super) mouse_look_dragging: bool,
    pub(super) mouse_left_held: bool,
    pub(super) last_mouse_x: f32,
    pub(super) last_mouse_y: f32,
}

impl Sdl3Window {
    pub(super) unsafe fn set_game_viewport(&self) {
        let (mut w, mut h, mut pw, mut ph) = (0, 0, 0, 0);
        if SDL_GetWindowSize(self.window, &mut w, &mut h)
            && SDL_GetWindowSizeInPixels(self.window, &mut pw, &mut ph)
            && w > 0 && h > 0 && pw > 0 && ph > 0
        {
            let (x, y, width, height) = game_viewport((self.width, self.height), (w, h), (pw, ph));
            glViewport(x, y, width, height);
        } else {
            glViewport(0, 0, self.width, self.height);
        }
    }

    pub fn open(
        title: &str,
        width: i32,
        height: i32,
        fullscreen: bool,
        depth_bits: i32,
        stencil_bits: i32,
    ) -> Result<Self, String> {
        let width = width.max(512);
        let height = height.max(384);
        let title_c = CString::new(title).map_err(|_| "invalid window title".to_string())?;
        unsafe {
            #[cfg(target_os = "windows")]
            win_sdl3::api()?;
            if !SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO) && !SDL_Init(SDL_INIT_VIDEO) {
                return Err(format!("SDL_Init failed: {}", sdl_error_string()));
            }
            SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
            SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, depth_bits.max(16));
            SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, stencil_bits.max(8));
            let mut flags = SDL_WINDOW_OPENGL;
            if fullscreen {
                flags |= SDL_WINDOW_FULLSCREEN;
            }
            let window = SDL_CreateWindow(title_c.as_ptr(), width, height, flags);
            if window.is_null() {
                let err = sdl_error_string();
                SDL_Quit();
                return Err(format!("SDL_CreateWindow failed: {err}"));
            }
            let gl_context = SDL_GL_CreateContext(window);
            if gl_context.is_null() {
                let err = sdl_error_string();
                SDL_DestroyWindow(window);
                SDL_Quit();
                return Err(format!("SDL_GL_CreateContext failed: {err}"));
            }
            #[cfg(target_os = "emscripten")]
            {
                unsafe extern "C" { fn shine_web_init_legacy_gl(); }
                shine_web_init_legacy_gl();
            }
            let shine_ini = Config::parse_text_lenient(&read_bin_file("Shine.ini"));
            let display_default = DisplaySettings::from_shine_ini(&shine_ini);
            let display_settings = native_display_settings_path()
                .and_then(|path| std::fs::read(path).ok())
                .map(|bytes| DisplaySettings::parse_with_default(&bytes, display_default))
                .unwrap_or(display_default);
            let adv_default = AdvancedGraphicsSettings::from_shine_ini(&shine_ini);
            let advanced_graphics = native_advanced_graphics_path()
                .and_then(|path| std::fs::read(path).ok())
                .map(|bytes| AdvancedGraphicsSettings::parse_with_default(&bytes, adv_default))
                .unwrap_or(adv_default);
            let sky_rend_type = shine_ini
                .get(b"Render", b"SkyRendType")
                .map_or(true, |v| parse_ini_flag(v, true));
            let sky_color = shine_ini
                .get(b"Render", b"SkyColor")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| crate::renderer::formats::resource::parse_named_or_numeric_color(s.trim()))
                .map(|c| [c[0], c[1], c[2]])
                .unwrap_or([0.0, 0.0, 0.0]);
            let sky_always = shine_ini
                .get(b"Render", b"SkyAlways")
                .map_or(false, |v| parse_ini_flag(v, false));
            let two_part_fog = shine_ini
                .get(b"Render", b"TwoPartFog")
                .map_or(false, |v| parse_ini_flag(v, false));
            let map_overbright_bits = shine_ini
                .get(b"Render", b"MapOverbrightBits")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(2);
            // ShineNative does not install a Win32 hardware gamma ramp (overbright_bits = 0).
            let lightmap_shift = map_overbright_bits.clamp(0, 15) as u32;
            let ambient_light_scale = shine_ini
                .get(b"Render", b"AmbientLightScale")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.5);
            let direct_light_scale = shine_ini
                .get(b"Render", b"DirectLightScale")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(1.0);
            let corona_fade = shine_ini
                .get(b"Render", b"CoronaFade")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(8.0);
            let z_near = shine_ini
                .get(b"Render", b"ZNear")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.1)
                .unwrap_or(4.0);
            let z_far = shine_ini
                .get(b"Render", b"ZFar")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > z_near)
                .unwrap_or(8192.0);
            let wave_scale = shine_ini
                .get(b"Render", b"WaveScale")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(1.0);
            let smooth_dlights = shine_ini
                .get(b"Render", b"SmoothDlights")
                .map_or(false, |v| parse_ini_flag(v, false));
            let full_bright = shine_ini
                .get(b"Render", b"FullBright")
                .map_or(false, |v| parse_ini_flag(v, false));
            let portals_recursive = shine_ini
                .get(b"Render", b"PortalsRecursive")
                .map_or(false, |v| parse_ini_flag(v, false));
            let no_bind_textures = shine_ini
                .get(b"Render", b"NoBindTextures")
                .map_or(false, |v| parse_ini_flag(v, false));
            let show_lines = shine_ini
                .get(b"Render", b"ShowLines")
                .map_or(false, |v| parse_ini_flag(v, false));
            let show_normals = shine_ini
                .get(b"Render", b"ShowNormals")
                .map_or(false, |v| parse_ini_flag(v, false));
            let no_vis = shine_ini
                .get(b"Render", b"NoVis")
                .map_or(false, |v| parse_ini_flag(v, false));
            let lock_pvs = shine_ini
                .get(b"Render", b"LockPVS")
                .map_or(false, |v| parse_ini_flag(v, false));
            let mesh_model_lod_bias = shine_ini
                .get(b"Render", b"MeshModelLodBias")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(250.0);
            let no_mesh_model = shine_ini
                .get(b"Render", b"NoMeshModel")
                .map_or(false, |v| parse_ini_flag(v, false));
            let no_cull = shine_ini
                .get(b"Render", b"NoCull")
                .map_or(false, |v| parse_ini_flag(v, false));
            let draw_world = shine_ini
                .get(b"Render", b"DrawWorld")
                .map_or(true, |v| parse_ini_flag(v, true));
            let no_draw = shine_ini
                .get(b"Render", b"NoDraw")
                .map_or(false, |v| parse_ini_flag(v, false));
            let detail_distance = shine_ini
                .get(b"Render", b"DetailDistance")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(200.0);
            let detail_scale = shine_ini
                .get(b"Render", b"DetailScale")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(8.0);
            let detail_nums = shine_ini
                .get(b"Render", b"DetailNums")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(2);
            let game_default = GameOptionsSettings::from_shine_ini(&shine_ini);
            let game_options = native_game_options_path()
                .and_then(|path| std::fs::read(path).ok())
                .map(|bytes| GameOptionsSettings::parse_with_default(&bytes, game_default))
                .unwrap_or(game_default);
            let skins = parse_skins_ini(&read_bin_file("skins.ini"));
            let player_default = PlayerSetupSettings::from_shine_ini(&shine_ini);
            let player_setup = native_player_setup_path()
                .and_then(|path| std::fs::read(path).ok())
                .map(|bytes| PlayerSetupSettings::parse_with_default(&bytes, player_default.clone()))
                .unwrap_or(player_default);
            let preferred_player_model = player_setup.model.clone();
            let controls_settings = native_controls_settings_path()
                .and_then(|path| std::fs::read(path).ok())
                .map(|bytes| ControlsSettings::parse(&bytes))
                .unwrap_or_default();
            if !SDL_GL_SetSwapInterval(i32::from(display_settings.vsync)) {
                eprintln!("ShineNative: requested VSync setting is not supported");
            }
            glViewport(0, 0, width, height);
            let tex_dir = find_data_subdir("Textures");
            let iface_tex = tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, b"Interface/iface", false));
            let crosshair_tex = tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, b"crosshairs/cross.tga", false));
            let crosshair_ring_tex = tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, b"crosshairs/outer_ring32_1.tga", false));
            let weapon_hud_icons: [Option<GlTexture>; 9] = [
                b"iweapon/pistol.tga".as_slice(),
                b"iweapon/machineGun.tga".as_slice(),
                b"iweapon/shotgun.tga".as_slice(),
                b"iweapon/glauncher.tga".as_slice(),
                b"iweapon/rifle.tga".as_slice(),
                b"iweapon/rlauncher.tga".as_slice(),
                b"iweapon/hyperblaster.tga".as_slice(),
                b"iweapon/elektra.tga".as_slice(),
                b"iweapon/sonic.tga".as_slice(),
            ].map(|p| tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, p, false)));
            let player_portraits: Vec<(&'static str, GlTexture)> = [
                ("baster", b"interface/baster_hi.tga".as_slice()),
                ("cat", b"interface/cat_hi.tga".as_slice()),
                ("fatman", b"interface/fatman_hi.tga".as_slice()),
                ("kc_301f", b"interface/KC_301F_hi.tga".as_slice()),
                ("lr300", b"interface/lr300_hi.tga".as_slice()),
                ("paul", b"interface/paul_hi.tga".as_slice()),
                ("rd_600m", b"interface/RD_600M_hi.tga".as_slice()),
                ("rock_ray", b"interface/Rock_Ray_hi.tga".as_slice()),
                ("ron", b"interface/ron_hi.tga".as_slice()),
            ].into_iter().filter_map(|(k, p)| {
                tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, p, false)).map(|t| (k, t))
            }).collect();
            let sys_dir = find_data_subdir("System");
            let models_dir = find_data_subdir("models");
            let effectors_dir = find_data_subdir("Effectors");
            let sky = tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, b"t99/sky50_dn", true));
            let clouds = tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, b"t99/cloud_up", true));
            let backdrop = tex_dir.as_deref().and_then(|d| {
                upload_rgba_texture(d, b"interface2/hired_menu", false)
                    .or_else(|| upload_rgba_texture(d, b"T00/notex", false))
            });
            let desk_logo_3d = load_desk_logo_3d(models_dir.as_deref(), tex_dir.as_deref(), effectors_dir.as_deref());
            let font = match (tex_dir.as_deref(), sys_dir.as_deref()) {
                (Some(t), Some(s)) => load_bitmap_font(t, s),
                _ => None,
            };
            let welcome_show_next = parse_ini_i32(&shine_ini, b"Player", b"WelcomeWin", 1) != 0;
            let no_cd_arg = std::env::args_os().any(|arg| {
                let s = arg.to_string_lossy();
                s.eq_ignore_ascii_case("-nocdaudio") || s.eq_ignore_ascii_case("-nosound")
            });
            let no_sound_ini = parse_ini_i32(&shine_ini, b"Sound", b"NoSound", 0) != 0;
            let cd_volume = parse_ini_f32(&shine_ini, b"Sound", b"cdvolume", 1.0);
            let default_music = if cd_volume.is_finite() { (cd_volume.clamp(0.0, 1.0) * 100.0).round() as u8 } else { 100 };
            let audio_settings = native_audio_settings_path()
                .and_then(|path| std::fs::read(path).ok())
                .map(|bytes| AudioSettings::parse(&bytes, AudioSettings { music: default_music, effects: 65, muted: false, sound_3d: true, reverse_stereo: false, cd_audio: true }))
                .unwrap_or(AudioSettings { music: default_music, effects: 65, muted: false, sound_3d: true, reverse_stereo: false, cd_audio: true });
            let music = MenuMusicPlayer::new(
                find_data_subdir("Music"),
                !no_cd_arg && !no_sound_ini,
                audio_settings.effective_music(),
            );
            Ok(Self {
                window,
                gl_context,
                width,
                height,
                sky,
                clouds,
                backdrop,
                desk_logo_3d,
                textures_dir: tex_dir,
                mission_preview: None,
                iface_tex,
                crosshair_tex,
                crosshair_ring_tex,
                weapon_hud_icons,
                player_portraits,
                font,
                layout: load_menu_layout(height),
                sub_menu: load_sub_menu_data(fullscreen),
                selected_button: None,
                settings_sub: None,
                display_settings,
                advanced_graphics,
                sky_rend_type,
                sky_color,
                sky_always,
                two_part_fog,
                lightmap_shift,
                detail_distance,
                detail_scale,
                detail_nums,
                ambient_light_scale,
                direct_light_scale,
                corona_fade,
                z_near,
                z_far,
                wave_scale,
                smooth_dlights,
                full_bright,
                portals_recursive,
                no_bind_textures,
                show_lines,
                show_normals,
                no_vis,
                lock_pvs,
                mesh_model_lod_bias,
                no_mesh_model,
                no_cull,
                draw_world,
                no_draw,
                game_options,
                skins,
                player_setup,
                preferred_player_model,
                audio_settings,
                controls_settings,
                bindings_open: false,
                advanced_graphics_open: false,
                pause_menu_open: false,
                binding_wait: None,
                welcome_open: welcome_show_next,
                welcome_show_next,
                console_open: false,
                player_name_editing: false,
                taunt_menu_open: false,
                radio_menu_stage: None,
                radio_target_name: String::new(),
                scr_drawfps: false,
                scr_graph_frametime: false,
                scr_graph_velocity: false,
                scr_printspeed: false,
                scr_centertime: 3.5,
                frame_time_samples: Vec::with_capacity(256),
                velocity_samples: Vec::with_capacity(256),
                hud_feed: Vec::new(),
                console_input: String::new(),
                console_lines: vec![
                    "Shine 2 Native Linux Console".to_string(),
                    "Type 'help' for commands.".to_string(),
                ],
                mouse_vx: -1.0,
                mouse_vy: -1.0,
                start_time: Instant::now(),
                last_frame_time: Instant::now(),
                fps_smoothed: 0.0,
                music,
                sfx: {
                    let mut s = SfxPlayer::new(find_data_subdir("Sounds"), audio_settings.effective(audio_settings.effects));
                    s.sound_3d = audio_settings.sound_3d;
                    s.reverse_stereo = audio_settings.reverse_stereo;
                    s
                },
                active_map: None,
                demo_player: None,
                demo_playing_name: None,
                demo_recorder: None,
                demo_recording_info: None,
                demo_timedemo: None,
                game_session: None,
                relative_mouse: false,
                cam_pos: [0.0, 64.0, 0.0],
                cam_yaw: 0.0,
                cam_pitch: 0.0,
                keys_held: std::collections::HashSet::new(),
                mouse_look_dragging: false,
                mouse_left_held: false,
                last_mouse_x: 0.0,
                last_mouse_y: 0.0,
            })
        }
    }

    pub(super) fn start_menu_music(&mut self) {
        self.music.play(crate::engine::music::FIRST_TRACK, true);
    }

    pub(super) fn update_music(&mut self) {
        self.music.update();
    }

    pub(super) fn set_relative_mouse(&mut self, enabled: bool) {
        let enabled = enabled && self.controls_settings.capture_mouse;
        if self.relative_mouse != enabled {
            if unsafe { SDL_SetWindowRelativeMouseMode(self.window, enabled) } {
                self.relative_mouse = enabled;
            } else {
                eprintln!("ShineNative: could not change mouse capture");
            }
        }
    }

    pub(super) fn exit_to_menu(&mut self) {
        if self.demo_player.is_some() {
            self.sfx.stop_one_shots();
        }
        self.sfx.stop_all_loops();
        let was_in_game = self.active_map.is_some();
        self.active_map = None;
        self.pause_menu_open = false;
        self.taunt_menu_open = false;
        self.radio_menu_stage = None;
        self.hud_feed.clear();
        self.selected_button = None;
        self.settings_sub = None;
        self.advanced_graphics_open = false;
        self.bindings_open = false;
        self.demo_player = None;
        self.demo_playing_name = None;
        if let Some((rec, _)) = self.demo_recorder.take() {
            let _ = rec.finish();
            self.sub_menu.demos = scan_extension(find_data_subdir("Demos"), ".sdm");
        }
        self.demo_recording_info = None;
        self.demo_timedemo = None;
        self.game_session = None;
        self.keys_held.clear();
        self.mouse_look_dragging = false;
        self.mouse_left_held = false;
        self.set_relative_mouse(false);
        if was_in_game {
            self.music.play(crate::engine::music::FIRST_TRACK, true);
        }
    }

    pub(super) fn load_map(&mut self, map_name: &str, mission_index: Option<usize>, engine_state: &mut EngineFrameState) {
        let Some(maps_dir) = find_data_subdir("Maps") else {
            let msg = "Data/Maps directory not found".to_string();
            self.sub_menu.status_line = msg.clone();
            self.push_console_line(msg);
            return;
        };
        let data_dir = maps_dir.parent().map(Path::to_path_buf);
        let tex_dir = self.textures_dir.clone();
        let world_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.texture_quality_high,
            generate_mipmaps: true,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let sky_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.sky_quality_high,
            generate_mipmaps: true,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        match crate::frontend::map_view::load_slv_map_with_sky_uploader_and_shift(
            map_name,
            &maps_dir,
            data_dir.as_deref(),
            |tex_name| {
                tex_dir
                    .as_deref()
                    .and_then(|d| upload_rgba_texture_with_options(d, tex_name, true, world_tex_opts))
                    .map(|t| t.id)
            },
            Some(|tex_name: &[u8]| {
                tex_dir
                    .as_deref()
                    .and_then(|d| upload_rgba_texture_with_options(d, tex_name, true, sky_tex_opts))
                    .map(|t| t.id)
            }),
            self.advanced_graphics.world_detail,
            self.lightmap_shift,
        ) {
            Ok(mut loaded) => {
                let matched_mission = mission_index.and_then(|i| self.sub_menu.missions.get(i));
                let skill = self.sub_menu.bot_skill.min(3);
                let (mission_title, task_type, score_limit, bots) = if let Some(m) = matched_mission {
                    let title = if m.desc_map.is_empty() {
                        loaded.name.clone()
                    } else {
                        String::from_utf8_lossy(&m.desc_map).into_owned()
                    };
                    let task = String::from_utf8_lossy(&m.task_type).into_owned();
                    let bot_list: Vec<String> = mission_bot_roster(m, skill)
                        .iter()
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .collect();
                    (title, task, m.score_limit, bot_list)
                } else {
                    (loaded.name.clone(), "Deathmatch".to_string(), None, Vec::new())
                };
                let roster: Vec<_> = bots.iter().filter_map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s.as_bytes())).collect();
                if roster.len() != bots.len() {
                    self.push_console_line("Some mission bot entries could not be parsed".to_string());
                }
                let player_model = self.preferred_player_model.clone();
                if let Some(data) = data_dir.as_deref() {
                    let team_game = is_team_game(&task_type);
                    if team_game { loaded.select_blue_team_spawn(); }
                    loaded.load_local_player_model(
                        data,
                        &player_model,
                        team_game,
                        team_game.then_some(b"1"),
                        |tex_name| tex_dir.as_deref().and_then(|d| upload_rgba_texture_with_options(d, tex_name, true, world_tex_opts)).map(|t| t.id),
                    );
                    let warnings = loaded.spawn_bot_previews(data, &roster, team_game, |tex_name| {
                        tex_dir.as_deref().and_then(|d| upload_rgba_texture_with_options(d, tex_name, true, world_tex_opts)).map(|t| t.id)
                    });
                    for warning in warnings { self.push_console_line(warning); }
                }
                let rules_name = if task_type.eq_ignore_ascii_case("CTF") {
                    "CTFRules.scr"
                } else if task_type.eq_ignore_ascii_case("Team") {
                    "TeamRules.scr"
                } else if mission_index.is_some() {
                    "SingleRules.scr"
                } else {
                    "DMRules.scr"
                };
                let mod_game = if self.sub_menu.active_profile.eq_ignore_ascii_case("Tactical") {
                    "Tactical"
                } else {
                    "Arcade"
                };
                let weapon_rules = data_dir.as_deref()
                    .map(|d| d.join("Scripts"))
                    .and_then(|sdir| read_script_file_ci(&sdir, rules_name))
                    .map(|bytes| crate::frontend::map_view::parse_weapon_rules_from_script(&bytes, mod_game))
                    .unwrap_or_default();
                let info = format!(
                    "Loaded '{}' [{}] ({} surfaces, {} tris, {} approximate bots, skill {})",
                    mission_title, task_type, loaded.surface_count, loaded.triangle_count, loaded.bots.len(), skill
                );
                let ctf = if task_type.eq_ignore_ascii_case("CTF") || task_type.eq_ignore_ascii_case("Assault") {
                    if let Some([blue, red]) = loaded.ctf_bases {
                        Some(if task_type.eq_ignore_ascii_case("Assault") {
                            crate::engine::ctf::CtfMatch::new_assault(blue, red)
                        } else {
                            crate::engine::ctf::CtfMatch::new(blue, red)
                        })
                    } else {
                        self.push_console_line("Flag bases missing; flag objective mode unavailable".to_string());
                        None
                    }
                } else { None };
                let feet = loaded.spawn_pos;
                self.cam_pos = [
                    feet[0],
                    feet[1],
                    feet[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                ];
                self.cam_yaw = loaded.spawn_yaw - 90.0;
                self.cam_pitch = 0.0;
                self.keys_held.clear();
                self.mouse_look_dragging = false;
                self.mouse_left_held = false;
                self.selected_button = None;
                self.welcome_open = false;
                self.console_open = false;
                self.sub_menu.status_line.clear();
                self.push_console_line(info);
                engine_state.server_active = true;
                self.game_session = Some(ActiveGameSession {
                    mission_title,
                    task_type,
                    score_limit,
                    mission_index,
                    match_result: None,
                    ctf,
                    team_score_audio: Default::default(),
                    deathmatch_score_audio: Default::default(),
                    bot_skill: skill,
                    feet_pos: feet,
                    velocity: [0.0; 3],
                    on_ground: false,
                    noclip: false,
                    health: 100,
                    deaths: 0,
                    frags: 0,
                    armor: 0,
                    active_weapon: 0,
                    owned_weapons: [true, false, false, false, false, false, false, false, false],
                    ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0],
                    fire_cooldown: 0.0,
                    recoil_kick: 0.0,
                    weapon_fire_animation: None,
                    elektra_release_elapsed: None,
                    machinegun_release_elapsed: None,
                    hyperblaster_release_elapsed: None,
                    hyperblaster_events: None,
                    machinegun_events: None,
                    elektra_events: None,
                    muzzle_flash_timer: 0.0,
                    projectiles: Vec::new(),
                    impacts: Vec::new(),
                    weapon_rules,
                    sonic_clouds: Vec::new(),
                    weapon_switch: None,
                    weapon_hand: 0,
                    v_gun_offset: [0.0; 3],
                    tactical_bleed: [0; 4],
                    tactical_bleed_accum: 0.0,
                    tactical_bleed_drop_timer: 0.0,
                    tactical_organ_damage: [0; 4],
                    view_weapon_spring: ViewWeaponSpring::default(),
                    medipacks: 0,
                    boomer_timer: 0.0,
                    protector_timer: 0.0,
                    protector_regen_timer: 0.0,
                    fatality_timer: 0.0,
                    target_player_hint: None,
                    damage_view_kick: (0.0, 0.0, 0.0),
                    damage_indicator: None,
                    weapon_bar_highlight_timer: 0.0,
                    match_elapsed: 0.0,
                    third_person: false,
                    bob_cycle: 0.0,
                    bob_xy_speed: 0.0,
                    view_origin_spring: ViewOriginSpring::default(),
                    view_origin_spring_offset: [0.0; 3],
                    death_cam: None,
                    death_gibbed: false,
                    hurt_cooldown: 0.0,
                    teleport_cooldown: 0.0,
                    jumppad_cooldown: 0.0,
                    player_model,
                    water_level: 0,
                    underwater_sound_timer: 0.0,
                    air_timer: 20.0,
                    drown_tick_timer: 0.0,
                    drown_damage: 2,
                    step_sound_cooldown: 0.0,
                    pain_sound_cooldown: 0.0,
                    brass_sound_timer: None,
                });
                loaded.set_texture_filter_options(
                    self.display_settings.linear_filter,
                    self.advanced_graphics.mip_mapping,
                    self.advanced_graphics.trilinear_filter,
                    self.advanced_graphics.anisotropic_filtering,
                );
                self.active_map = Some(loaded);
                self.sfx.play("misc/spawn.wav");
                self.sfx.play_variant(&["coment/fight.wav", "coment/start.wav", "coment/gamebegin.wav"]);
                self.set_relative_mouse(true);
                if find_data_subdir("Music").is_some_and(|d| crate::engine::music::track_path_in_dir(&d, 3).is_some_and(|p| p.is_file())) {
                    self.music.play(3, true);
                }
            }
            Err(err) => {
                let msg = format!("Map load failed: {err}");
                self.sub_menu.status_line = msg.clone();
                self.push_console_line(msg);
            }
        }
    }

    pub(super) fn start_demo(&mut self, path: &Path) {
        let result = std::fs::File::open(path)
            .and_then(|file| crate::engine::demo::DemoPlayer::new(std::io::BufReader::new(file)));
        match result {
            Ok(player) => {
                self.exit_to_menu();
                self.demo_player = Some(player);
                self.demo_playing_name = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_string());
                self.console_open = false;
                self.push_console_line(format!("Playing demo: {}", path.display()));
            }
            Err(error) => {
                let message = format!("Cannot play demo: {error}");
                self.sub_menu.status_line = message.clone();
                self.push_console_line(message);
            }
        }
    }

    pub(super) fn update_demo(&mut self, dt: f32, engine_state: &mut EngineFrameState) {
        use crate::engine::demo::PlaybackEvent;
        if let Some((_, ref mut frames)) = self.demo_timedemo {
            *frames += 1;
        }
        let Some(player) = self.demo_player.as_mut() else { return };
        let (events, finished) = match player.advance(dt as f64) {
            Ok(result) => result,
            Err(error) => {
                self.exit_to_menu();
                engine_state.server_active = false;
                let message = format!("Demo playback failed: {error}");
                self.sub_menu.status_line = message.clone();
                self.push_console_line(message);
                return;
            }
        };
        for event in events {
            match event {
                PlaybackEvent::Map(name) => {
                    // Recorded paths are never used as filesystem paths.
                    let name = name.rsplit(['/', '\\']).next().unwrap_or("");
                    self.load_map(name, None, engine_state);
                    self.game_session = None;
                    self.set_relative_mouse(false);
                    engine_state.server_active = false;
                    // Asset loading time is not recorded playback time.
                    self.last_frame_time = Instant::now();
                    if self.active_map.is_none() {
                        self.demo_player = None;
        self.demo_playing_name = None;
        if let Some((rec, _)) = self.demo_recorder.take() {
            let _ = rec.finish();
            self.sub_menu.demos = scan_extension(find_data_subdir("Demos"), ".sdm");
        }
        self.demo_recording_info = None;
        self.demo_timedemo = None;
                        return;
                    }
                }
                PlaybackEvent::Snapshot(snapshot) => {
                    let pose = snapshot.player.pose();
                    if pose.origin.iter().chain(pose.view_angles.iter()).all(|v| v.is_finite()) {
                        self.cam_pos = pose.origin;
                        self.cam_pos[2] += pose.view_height as f32;
                        self.cam_yaw = pose.view_angles[1] - 90.0;
                        self.cam_pitch = pose.view_angles[0];
                    }
                }
                PlaybackEvent::Sound { name, volume } => {
                    if let Some(path) = demo_sound_path(&name) {
                        self.sfx.play_with_gain(&path, f32::from(volume) / 255.0);
                    }
                }
            }
        }
        if finished {
            let timedemo_stats = self.demo_timedemo.take();
            self.exit_to_menu();
            engine_state.server_active = false;
            if let Some((start, frames)) = timedemo_stats {
                let secs = start.elapsed().as_secs_f32().max(0.001);
                let fps = frames as f32 / secs;
                let msg = format!("Timedemo: {frames} frames, {secs:.2}s, {fps:.1} fps");
                self.sub_menu.status_line = msg.clone();
                self.push_console_line(msg);
            } else {
                self.sub_menu.status_line = "Demo finished".into();
            }
        }
    }

    pub fn poll_events(
        &mut self,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        let mut raw = RawSdlEvent { padding: [0; 128] };
        unsafe {
            while SDL_PollEvent(&mut raw) {
                if self.demo_player.is_some() && matches!(raw.r#type, SDL_EVENT_KEY_DOWN | SDL_EVENT_KEY_UP | SDL_EVENT_MOUSE_MOTION | SDL_EVENT_MOUSE_BUTTON_DOWN | SDL_EVENT_MOUSE_BUTTON_UP | SDL_EVENT_MOUSE_WHEEL) {
                    if raw.r#type == SDL_EVENT_KEY_DOWN && raw.key.key == SDLK_ESCAPE {
                        self.exit_to_menu();
                        engine_state.server_active = false;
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
                    if self.active_map.is_some() && !self.console_open && !self.pause_menu_open {
                        let (dx, dy) = if self.relative_mouse {
                            (raw.motion.xrel, raw.motion.yrel)
                        } else if self.mouse_look_dragging {
                            (raw.motion.x - self.last_mouse_x, raw.motion.y - self.last_mouse_y)
                        } else {
                            (0.0, 0.0)
                        };
                        if dx != 0.0 || dy != 0.0 {
                            (self.cam_yaw, self.cam_pitch) = self.controls_settings.look(self.cam_yaw, self.cam_pitch, dx, dy);
                        }
                    }
                    self.last_mouse_x = raw.motion.x;
                    self.last_mouse_y = raw.motion.y;
                    self.mouse_vx = raw.motion.x;
                    self.mouse_vy = raw.motion.y;
                } else if raw.r#type == SDL_EVENT_KEY_UP {
                    self.keys_held.remove(&raw.key.key);
                } else if raw.r#type == SDL_EVENT_KEY_DOWN {
                    let key = raw.key.key;
                    if let Some(action) = self.binding_wait {
                        if key == SDLK_ESCAPE {
                            self.binding_wait = None;
                            self.sub_menu.status_line.clear();
                        } else if bindable_key(key) {
                            self.controls_settings.rebind(action, key);
                            self.binding_wait = None;
                            let result = native_controls_settings_path()
                                .ok_or_else(|| std::io::Error::other("no user data directory"))
                                .and_then(|path| save_controls_settings(&path, self.controls_settings));
                            self.sub_menu.status_line = if result.is_err() { "Could not save controls".into() } else { String::new() };
                        } else {
                            self.sub_menu.status_line = "Use A-Z or Space; Esc cancels".into();
                        }
                        continue;
                    }
                    if key == SDLK_GRAVE || key == SDLK_F1 {
                        self.console_open = !self.console_open;
                        self.keys_held.clear();
                        self.mouse_look_dragging = false;
                        if self.active_map.is_some() {
                            self.set_relative_mouse(!self.console_open && !self.pause_menu_open && self.controls_settings.capture_mouse);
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
                    if key == SDLK_ESCAPE {
                        if self.console_open {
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
                                        if self.bindings_open {
                                            self.bindings_open = false;
                                        } else if self.advanced_graphics_open {
                                            self.advanced_graphics_open = false;
                                        } else {
                                            self.settings_sub = None;
                                        }
                                        self.sub_menu.status_line.clear();
                                    } else {
                                        self.selected_button = None;
                                        self.sub_menu.status_line.clear();
                                    }
                                } else {
                                    self.pause_menu_open = false;
        self.taunt_menu_open = false;
        self.radio_menu_stage = None;
        self.hud_feed.clear();
                                    self.set_relative_mouse(self.controls_settings.capture_mouse);
                                }
                            } else {
                                self.pause_menu_open = true;
                                self.selected_button = None;
                                self.settings_sub = None;
                                self.advanced_graphics_open = false;
                                self.bindings_open = false;
                                self.sub_menu.status_line.clear();
                                self.keys_held.clear();
                                self.mouse_look_dragging = false;
                                self.mouse_left_held = false;
                                self.set_relative_mouse(false);
                            }
                            continue;
                        }
                        if self.welcome_open {
                            self.welcome_open = false;
                            continue;
                        }
                        if self.settings_sub.is_some() {
                            if self.bindings_open {
                                self.bindings_open = false;
                            } else {
                                self.settings_sub = None;
                            }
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
                            self.taunt_menu_open = !self.taunt_menu_open;
                            self.radio_menu_stage = None;
                            continue;
                        }
                        if key == b'r' as u32 && let Some(ref sess) = self.game_session {
                            let team_game = is_team_game(&sess.task_type);
                            if team_game {
                                if self.radio_menu_stage.is_some() {
                                    self.radio_menu_stage = None;
                                } else {
                                    self.radio_menu_stage = Some(1);
                                    self.radio_target_name.clear();
                                }
                                self.taunt_menu_open = false;
                            }
                            continue;
                        }
                        if self.taunt_menu_open && (key == b'0' as u32 || (b'1' as u32..=b'5' as u32).contains(&key)) {
                            self.taunt_menu_open = false;
                            if key != b'0' as u32 {
                                const TAUNTS: [&str; 5] = [
                                    "Nice shot!",
                                    "You're dead!",
                                    "Come get some!",
                                    "Too slow!",
                                    "Good game!",
                                ];
                                let idx = (key - b'1' as u32) as usize;
                                let msg = format!("{}: {}", self.player_setup.name, TAUNTS[idx]);
                                self.push_console_line(msg.clone());
                                self.hud_feed.push((msg, self.scr_centertime));
                                if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
                                if let Some(ref sess) = self.game_session {
                                    self.sfx.play_player_model_sound(&sess.player_model, "pain100.wav", 0.9);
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
                                    self.hud_feed.push((msg, self.scr_centertime));
                                    if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
                                }
                                self.radio_menu_stage = None;
                            }
                            continue;
                        }
                        if let Some(ref mut sess) = self.game_session {
                            if (b'1' as u32..=b'9' as u32).contains(&key) {
                                let idx = (key - b'1' as u32) as usize;
                                if sess.owned_weapons[idx] && sess.active_weapon != idx {
                                    sess.weapon_fire_animation = None;
                                    sess.weapon_switch = Some(WeaponSwitchState::Holster { target: idx, elapsed: 0.0 });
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
                            let _ = native_player_setup_path()
                                .ok_or_else(|| std::io::Error::other("no user data directory"))
                                .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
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
                            self.console_input.pop();
                        } else if key == SDLK_RETURN {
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
                            } else {
                                ch
                            };
                            if self.console_input.len() < 72 {
                                self.console_input.push(out);
                            }
                        }
                        continue;
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_WHEEL && !self.console_open && self.active_map.is_some() && !self.pause_menu_open {
                    if let Some(ref mut sess) = self.game_session {
                        let len = HUD_WEAPONS.len();
                        let step = if raw.wheel.y > 0.0 { 1 } else if raw.wheel.y < 0.0 { len - 1 } else { 0 };
                        if step != 0 {
                            for off in 1..=len {
                                let cand = (sess.active_weapon + off * step) % len;
                                if sess.owned_weapons[cand] {
                                    if sess.active_weapon != cand {
                                        sess.weapon_fire_animation = None;
                                        sess.weapon_switch = Some(WeaponSwitchState::Holster { target: cand, elapsed: 0.0 });
                                        sess.weapon_bar_highlight_timer = 1.5;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_WHEEL && !self.console_open && self.selected_button == Some(0) {
                    let count = self.sub_menu.missions.len();
                    if count > 0 {
                        if raw.wheel.y < 0.0 {
                            self.sub_menu.selected_mission = (self.sub_menu.selected_mission + 1) % count;
                        } else if raw.wheel.y > 0.0 {
                            self.sub_menu.selected_mission = (self.sub_menu.selected_mission + count - 1) % count;
                        }
                        self.refresh_mission_preview();
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_UP && self.active_map.is_some() && !self.pause_menu_open {
                    self.mouse_look_dragging = false;
                    if raw.button.button == 1 {
                        self.mouse_left_held = false;
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_DOWN && self.active_map.is_some() && self.pause_menu_open && !self.console_open && raw.button.button == 1 {
                    let vx = raw.button.x;
                    let vy = raw.button.y;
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
                                self.advanced_graphics_open = false;
                                self.bindings_open = false;
                                self.sub_menu.status_line.clear();
                            }
                            3 => {
                                loop_state.quit_requested = true;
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
                    let vx = raw.button.x;
                    let vy = raw.button.y;
                    let cb = &self.layout.console_button;
                    if vx >= cb.x && vx <= cb.x + cb.w && vy >= cb.y && vy <= cb.y + cb.h {
                        self.binding_wait = None;
                        self.sub_menu.status_line.clear();
                        self.console_open = !self.console_open;
                        continue;
                    }
                    if self.console_open {
                        continue;
                    }
                    if self.welcome_open {
                        let wel = &self.layout.welcome;
                        if vx >= wel.cb_x && vx <= wel.cb_x + wel.cb_w && vy >= wel.cb_y && vy <= wel.cb_y + wel.cb_h {
                            self.welcome_show_next = !self.welcome_show_next;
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
                            loop_state.quit_requested = true;
                        } else {
                            self.selected_button = Some(idx);
                            self.settings_sub = None;
                            self.advanced_graphics_open = false;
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

    pub(super) fn refresh_mission_preview(&mut self) {
        if let Some(old) = self.mission_preview.take() {
            unsafe {
                glDeleteTextures(1, &old.id);
            }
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

    pub(super) fn handle_sub_menu_click(
        &mut self,
        active: usize,
        vx: f32,
        vy: f32,
        engine_state: &mut EngineFrameState,
    ) {
        let win = &self.layout.sub_windows[active.min(4)];
        let px = win.x;
        let py = win.y;
        let pw = if active == 2 && self.settings_sub == Some(2) && self.advanced_graphics_open { 580.0 }
            else if active == 2 && self.settings_sub == Some(3) { 360.0 }
            else { win.w };
        // Close [X] button in top-right of sub-menu title bar
        if vx >= px + pw - 22.0 && vx <= px + pw - 2.0 && vy >= py + 2.0 && vy <= py + 18.0 {
            if active == 2 && self.settings_sub.is_some() {
                if self.bindings_open {
                    self.bindings_open = false;
                    self.binding_wait = None;
                } else if self.advanced_graphics_open {
                    self.advanced_graphics_open = false;
                } else {
                    self.settings_sub = None;
                }
            } else {
                self.selected_button = None;
            }
            self.sub_menu.status_line.clear();
            return;
        }
        match active {
            0 => {
                // Single Player ([SGWnd]): Previous, Next, Bot Skill ([GLRB]), Start ([SGSB]), Close
                let sp = &self.layout.single_player;
                let hit = |b: &MenuButton| vx >= b.x && vx <= b.x + b.w && vy >= b.y && vy <= b.y + b.h;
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
            3 => {
                if vx >= px + 12.0 && vx <= px + pw - 12.0 && vy >= py + 38.0 {
                    let index = ((vy - py - 38.0) / 22.0) as usize;
                    if index < 10 {
                        if let (Some(dir), Some(name)) = (find_data_subdir("Demos"), self.sub_menu.demos.get(index)) {
                            self.start_demo(&dir.join(name));
                        }
                    }
                }
            }
            2 => {
                // Settings ([SetWnd]): 7 OG category buttons or active category panel
                if let Some(cat) = self.settings_sub {
                    let panel_h = if cat == 2 && self.advanced_graphics_open { 372.0 }
                        else if cat == 2 { 316.0 }
                        else if cat == 3 { 332.0 }
                        else if cat == 0 { if self.bindings_open { 260.0 } else { 240.0 } }
                        else { win.h };
                    if cat == 2 && self.advanced_graphics_open {
                        let rx = vx - px;
                        let ry = vy - py;
                        if (28.0..208.0).contains(&ry) {
                            let row = ((ry - 28.0) / 20.0) as usize;
                            let row_y = ry - (28.0 + row as f32 * 20.0);
                            if row < 9 && row_y <= 16.0 {
                                let left_yes = (178.0..=230.0).contains(&rx);
                                let left_no = (236.0..=288.0).contains(&rx);
                                let right_yes = (464.0..=516.0).contains(&rx);
                                let right_no = (522.0..=574.0).contains(&rx);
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
                                        6 => { self.advanced_graphics.compressed_textures = val; changed = true; }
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
                                    let result = native_advanced_graphics_path()
                                        .ok_or_else(|| std::io::Error::other("no user data directory"))
                                        .and_then(|path| save_advanced_graphics_settings(&path, self.advanced_graphics));
                                    if result.is_err() {
                                        self.sub_menu.status_line = "Could not save advanced graphics".into();
                                    }
                                    return;
                                }
                            }
                        } else if (208.0..328.0).contains(&ry) {
                            let row = ((ry - 28.0) / 20.0) as usize;
                            let row_y = ry - (28.0 + row as f32 * 20.0);
                            if matches!(row, 9..=14) && row_y <= 16.0 {
                                let high = (178.0..=258.0).contains(&rx);
                                let low = (266.0..=346.0).contains(&rx);
                                let third = (354.0..=434.0).contains(&rx);
                                let mut saved = false;
                                match row {
                                    9 if high || low => {
                                        self.advanced_graphics.mipmap_quality_high = high;
                                        saved = true;
                                    }
                                    10 if high || low => {
                                        self.advanced_graphics.texture_quality_high = high;
                                        saved = true;
                                    }
                                    11 if high || low => {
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
                                    12 if high || low || third => {
                                        let detail = if high { 0 } else if low { 1 } else { 2 };
                                        self.advanced_graphics.world_detail = detail;
                                        if let Some(map) = &mut self.active_map {
                                            map.set_world_detail(detail);
                                        }
                                        saved = true;
                                    }
                                    13 if high || low => {
                                        self.advanced_graphics.fog_quality_high = high;
                                        saved = true;
                                    }
                                    14 if high || low => {
                                        self.advanced_graphics.sky_quality_high = high;
                                        saved = true;
                                    }
                                    _ => {}
                                }
                                if saved {
                                    self.sub_menu.status_line.clear();
                                    let result = native_advanced_graphics_path()
                                        .ok_or_else(|| std::io::Error::other("no user data directory"))
                                        .and_then(|path| save_advanced_graphics_settings(&path, self.advanced_graphics));
                                    if result.is_err() {
                                        self.sub_menu.status_line = "Could not save advanced graphics".into();
                                    }
                                    return;
                                }
                            }
                        }
                        if vx >= px + 12.0 && vx <= px + 112.0 && vy >= py + panel_h - 32.0 && vy <= py + panel_h - 10.0 {
                            self.advanced_graphics_open = false;
                            self.sub_menu.status_line.clear();
                        }
                        return;
                    }
                    if cat == 2 && vx >= px + 12.0 && vx <= px + 248.0 && vy >= py + 234.0 && vy <= py + 258.0 {
                        self.advanced_graphics_open = true;
                        self.sub_menu.status_line.clear();
                        return;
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
                                    let result = native_game_options_path()
                                        .ok_or_else(|| std::io::Error::other("no user data directory"))
                                        .and_then(|path| save_game_options_settings(&path, self.game_options));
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
                        if (12.0..=260.0).contains(&rx) && (80.0..=104.0).contains(&ry) {
                            self.player_name_editing = !self.player_name_editing;
                            if !self.player_name_editing {
                                if self.player_setup.name.trim().is_empty() {
                                    self.player_setup.name = "Player".to_string();
                                }
                                let _ = native_player_setup_path()
                                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                                    .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                            }
                            self.sub_menu.status_line.clear();
                            return;
                        }
                        if (12.0..=260.0).contains(&rx) && (140.0..=166.0).contains(&ry) {
                            let next = rx >= 136.0;
                            self.player_setup.crosshair_type = if next {
                                (self.player_setup.crosshair_type + 1) % 13
                            } else {
                                (self.player_setup.crosshair_type + 12) % 13
                            };
                            let _ = native_player_setup_path()
                                .ok_or_else(|| std::io::Error::other("no user data directory"))
                                .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                            self.sub_menu.status_line.clear();
                            return;
                        }
                    }
                    if cat == 4 && !self.skins.is_empty() {
                        let rx = vx - px;
                        let ry = vy - py;
                        if (12.0..=260.0).contains(&rx) && (108.0..=134.0).contains(&ry) {
                            let next = rx >= 136.0;
                            let cur = self.skins.iter().position(|s| {
                                s.model.eq_ignore_ascii_case(&self.player_setup.model) && s.color == self.player_setup.color
                            }).or_else(|| self.skins.iter().position(|s| s.model.eq_ignore_ascii_case(&self.player_setup.model)))
                            .unwrap_or(0);
                            let idx = if next { (cur + 1) % self.skins.len() } else { (cur + self.skins.len() - 1) % self.skins.len() };
                            let skin = self.skins[idx].clone();
                            self.player_setup.model = skin.model.clone();
                            self.player_setup.color = skin.color;
                            self.preferred_player_model = skin.model.clone();
                            let _ = native_player_setup_path()
                                .ok_or_else(|| std::io::Error::other("no user data directory"))
                                .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                            if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
                                sess.player_model = skin.model.clone();
                                let team_game = is_team_game(&sess.task_type);
                                let data_dir = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf));
                                let tex_dir = self.textures_dir.clone();
                                if let Some(data) = data_dir.as_deref() {
                                    map.load_local_player_model(
                                        data,
                                        &skin.model,
                                        team_game,
                                        team_game.then_some(b"1"),
                                        |tex_name| tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, tex_name, true)).map(|t| t.id),
                                    );
                                }
                            }
                            self.sub_menu.status_line.clear();
                            return;
                        }
                    }
                    if cat == 2 && let Some((row, next)) = display_row(vx - px, vy - py) {
                        self.sub_menu.status_line.clear();
                        match row {
                            0 => {
                                let fullscreen = !self.sub_menu.fullscreen;
                                if unsafe { SDL_SetWindowFullscreen(self.window, fullscreen) } {
                                    self.sub_menu.fullscreen = fullscreen;
                                    engine_state.display_mode.fullscreen = fullscreen;
                                } else {
                                    self.sub_menu.status_line = "Could not change fullscreen".into();
                                }
                            }
                            1 => {
                                if self.sub_menu.fullscreen {
                                    self.sub_menu.status_line = "Use windowed mode first".into();
                                } else {
                                    let (width, height) = next_window_resolution(self.width, self.height, next);
                                    if unsafe { SDL_SetWindowSize(self.window, width, height) } {
                                        self.width = width;
                                        self.height = height;
                                        engine_state.display_mode.width = width;
                                        engine_state.display_mode.height = height;
                                    } else {
                                        self.sub_menu.status_line = "Could not change resolution".into();
                                    }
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
                            5 => self.display_settings.fov = (self.display_settings.fov + if next { 5 } else { -5 }).clamp(50, 120),
                            6 => self.display_settings.brightness = (self.display_settings.brightness + if next { 10 } else { -10 }).clamp(50, 150),
                            _ => unreachable!(),
                        }
                        if row >= 2 && self.sub_menu.status_line.is_empty() {
                            let result = native_display_settings_path()
                                .ok_or_else(|| std::io::Error::other("no user data directory"))
                                .and_then(|path| save_display_settings(&path, self.display_settings));
                            if result.is_err() {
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
                        let result = native_controls_settings_path()
                            .ok_or_else(|| std::io::Error::other("no user data directory"))
                            .and_then(|path| save_controls_settings(&path, self.controls_settings));
                        if result.is_err() { self.sub_menu.status_line = "Could not save controls".into(); }
                    } else if cat == 1 && let Some((row, next)) = sound_settings_row(vx - px, vy - py) {
                        match row {
                            0 => self.audio_settings.music = if next {
                                self.audio_settings.music.saturating_add(10).min(100)
                            } else { self.audio_settings.music.saturating_sub(10) },
                            1 => self.audio_settings.effects = if next {
                                self.audio_settings.effects.saturating_add(10).min(100)
                            } else { self.audio_settings.effects.saturating_sub(10) },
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
                        self.sub_menu.status_line.clear();
                        let result = native_audio_settings_path()
                            .ok_or_else(|| std::io::Error::other("no user data directory"))
                            .and_then(|path| save_audio_settings(&path, self.audio_settings));
                        if result.is_err() { self.sub_menu.status_line = "Could not save audio settings".into(); }
                    } else if vx >= px + 12.0 && vx <= px + 112.0 && vy >= py + panel_h - 32.0 && vy <= py + panel_h - 10.0 {
                        if cat == 0 && self.bindings_open {
                            self.bindings_open = false;
                            self.binding_wait = None;
                        } else if cat == 2 && self.advanced_graphics_open {
                            self.advanced_graphics_open = false;
                        } else {
                            self.settings_sub = None;
                        }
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
                    self.advanced_graphics_open = false;
                    self.sub_menu.status_line.clear();
                }
            }
            3 => {
                // Demos ([DMWnd]: UIBuildDemoWindow 0x10030cb0, UIOnDemoPlayClicked 0x10030be0, UIOnDemoDeleteClicked 0x10030c60)
                for (i, _) in self.sub_menu.demos.iter().enumerate().take(9) {
                    let ry = py + 32.0 + i as f32 * 22.0;
                    if vx >= px + 12.0 && vx <= px + pw - 12.0 && vy >= ry && vy <= ry + 20.0 {
                        self.sub_menu.selected_demo = i;
                        self.sub_menu.status_line.clear();
                        return;
                    }
                }
                let ph = win.h;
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

    pub(super) fn update_player_movement(&mut self, dt: f32) {
        if self.active_map.is_none() || self.console_open {
            self.sfx.stop_door_loop();
            if let Some(sess) = &mut self.game_session {
                if sess.weapon_fire_animation.is_some_and(|(weapon, _)| matches!(weapon, 1 | 6 | 7)) {
                    sess.weapon_fire_animation = None;
                }
                sess.elektra_release_elapsed = None;
                sess.machinegun_release_elapsed = None;
                sess.hyperblaster_release_elapsed = None;
                sess.hyperblaster_events = None;
            }
            return;
        }
        let turn_speed = 90.0f32 * dt;
        if self.keys_held.contains(&SDLK_LEFT) {
            self.cam_yaw = (self.cam_yaw + turn_speed) % 360.0;
        }
        if self.keys_held.contains(&SDLK_RIGHT) {
            self.cam_yaw = (self.cam_yaw - turn_speed) % 360.0;
        }
        if self.keys_held.contains(&SDLK_UP) {
            self.cam_pitch = (self.cam_pitch + turn_speed).clamp(-89.0, 89.0);
        }
        if self.keys_held.contains(&SDLK_DOWN) {
            self.cam_pitch = (self.cam_pitch - turn_speed).clamp(-89.0, 89.0);
        }

        let shift_held = self.keys_held.contains(&SDLK_LSHIFT) || self.keys_held.contains(&SDLK_RSHIFT);
        let sprint = self.game_options.always_run ^ shift_held;
        let yaw_rad = self.cam_yaw.to_radians();

        if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
            if sess.noclip {
                self.sfx.stop_door_loop();
                let speed = if sprint { 900.0 } else { 360.0 } * dt;
                let pitch_rad = self.cam_pitch.to_radians();
                let fwd = [
                    -yaw_rad.sin() * pitch_rad.cos(),
                    yaw_rad.cos() * pitch_rad.cos(),
                    pitch_rad.sin(),
                ];
                let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                if self.keys_held.contains(&self.controls_settings.keys[0]) {
                    for i in 0..3 { self.cam_pos[i] += fwd[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[1]) {
                    for i in 0..3 { self.cam_pos[i] -= fwd[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[3]) {
                    for i in 0..3 { self.cam_pos[i] += right[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[2]) {
                    for i in 0..3 { self.cam_pos[i] -= right[i] * speed; }
                }
                if self.keys_held.contains(&self.controls_settings.keys[4]) {
                    self.cam_pos[2] += speed;
                }
                if self.keys_held.contains(&self.controls_settings.keys[5]) {
                    self.cam_pos[2] -= speed;
                }
                sess.feet_pos = [
                    self.cam_pos[0],
                    self.cam_pos[1],
                    self.cam_pos[2] - crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                ];
                return;
            }

            if let Some((ref mut rem, _)) = sess.death_cam {
                let team_game_dc = sess.task_type.eq_ignore_ascii_case("Team")
                    || sess.task_type.eq_ignore_ascii_case("CTF")
                    || sess.task_type.eq_ignore_ascii_case("Domination")
                    || sess.task_type.eq_ignore_ascii_case("Assault");
                *rem = (*rem - dt).max(0.0);
                let ready = *rem <= 0.0 || (self.mouse_left_held && *rem <= 1.5);
                if ready {
                    let (feet, yaw) = map.select_player_respawn(team_game_dc);
                    sess.feet_pos = feet;
                    sess.velocity = [0.0; 3];
                    sess.on_ground = false;
                    sess.health = 100;
                    sess.armor = 0;
                    sess.reset_death_loadout();
                    self.cam_yaw = yaw - 90.0;
                    self.cam_pitch = 0.0;
                    self.sfx.play("misc/spawn.wav");
                } else {
                    map.step_bots_with_rules_and_projectiles(
                        sess.feet_pos,
                        team_game_dc,
                        sess.bot_skill == 3,
                        dt,
                        sess.ctf.as_ref(),
                        &sess.weapon_rules,
                        &sess.projectiles,
                    );
                    map.step_pickups(sess.feet_pos, 0, 0, dt);
                    return;
                }
            }
            let fwd_xy = [-yaw_rad.sin(), yaw_rad.cos()];
            let right_xy = [yaw_rad.cos(), yaw_rad.sin()];
            let mut wish = [0.0f32, 0.0f32];
            if self.keys_held.contains(&self.controls_settings.keys[0]) {
                wish[0] += fwd_xy[0];
                wish[1] += fwd_xy[1];
            }
            if self.keys_held.contains(&self.controls_settings.keys[1]) {
                wish[0] -= fwd_xy[0];
                wish[1] -= fwd_xy[1];
            }
            if self.keys_held.contains(&self.controls_settings.keys[3]) {
                wish[0] += right_xy[0];
                wish[1] += right_xy[1];
            }
            if self.keys_held.contains(&self.controls_settings.keys[2]) {
                wish[0] -= right_xy[0];
                wish[1] -= right_xy[1];
            }
            let len = (wish[0] * wish[0] + wish[1] * wish[1]).sqrt();
            if len > 1e-4 {
                wish[0] /= len;
                wish[1] /= len;
            }
            let jump = self.keys_held.contains(&self.controls_settings.keys[4]);
            let door_sounds = map.step_lifts(&mut sess.feet_pos, &mut sess.velocity, dt);
            let rotator_damage = map.step_rotators(&mut sess.feet_pos, dt);
            map.step_breakables(dt);
            map.step_surface_flares(self.start_time.elapsed().as_secs_f32());
            self.sfx.update_door_sounds(door_sounds);
            let was_on_ground = sess.on_ground;
            let pre_step_vel_z = sess.velocity[2];
            map.step_player(
                &mut sess.feet_pos,
                &mut sess.velocity,
                &mut sess.on_ground,
                wish,
                jump,
                sprint,
                self.cam_pitch,
                dt,
            );
            if jump && was_on_ground && !sess.on_ground {
                if sess.weapon_rules.tactical_mode && sess.tactical_organ_damage[2] > 0 {
                    sess.velocity[2] = crate::frontend::map_view::tactical_jump_speed(
                        sess.velocity[2],
                        sess.tactical_organ_damage[2],
                        &sess.weapon_rules,
                    );
                }
                self.sfx.play_player_model_sound(&sess.player_model, "jump.wav", 1.0);
            }
            if !was_on_ground && sess.on_ground && pre_step_vel_z < -200.0 {
                let speed = -pre_step_vel_z;
                // CalculateFallDamageFromSpeed (0x10114480) + ClientDispatchSnapshotEvent case 0x35.
                let fall_dmg = if speed * speed > 330_000.0 {
                    (speed * speed - 330_000.0) * 0.00025
                } else {
                    0.0
                };
                if fall_dmg > 10.0 {
                    self.sfx.play_player_model_sound(&sess.player_model, "pain_2.wav", 1.0);
                } else if fall_dmg > 7.0 {
                    self.sfx.play_player_model_sound(&sess.player_model, "pain_1.wav", 1.0);
                } else if let Some(mat) = map.ground_surface_material(sess.feet_pos) {
                    self.sfx.play(mat.jump_sound());
                }
            }

            sess.hurt_cooldown = (sess.hurt_cooldown - dt).max(0.0);
            sess.teleport_cooldown = (sess.teleport_cooldown - dt).max(0.0);
            sess.jumppad_cooldown = (sess.jumppad_cooldown - dt).max(0.0);
            sess.step_sound_cooldown = (sess.step_sound_cooldown - dt).max(0.0);
            sess.pain_sound_cooldown = (sess.pain_sound_cooldown - dt).max(0.0);
            if let Some(t) = &mut sess.brass_sound_timer {
                *t -= dt;
                if *t <= 0.0 {
                    sess.brass_sound_timer = None;
                    self.sfx.play_with_gain("weapon/brass.wav", 0.25);
                }
            }

            let new_water_level = map.player_water_level(sess.feet_pos);
            let old_water_level = sess.water_level;
            if old_water_level == 0 && new_water_level > 0 {
                self.sfx.play("player/water_in.wav");
            } else if old_water_level > 0 && new_water_level == 0 {
                self.sfx.play("player/water_out.wav");
            }
            if old_water_level < 3 && new_water_level == 3 {
                self.sfx.play("player/water_in.wav");
            } else if old_water_level == 3 && new_water_level < 3 {
                self.sfx.play("player/water_out.wav");
            }
            sess.water_level = new_water_level;

            if map.player_eyes_in_water(sess.feet_pos) {
                sess.underwater_sound_timer -= dt;
                if sess.underwater_sound_timer <= 0.0 {
                    self.sfx.play("player/player_underwater.wav");
                    sess.underwater_sound_timer = 12.0;
                }
            } else {
                sess.underwater_sound_timer = 0.0;
            }

            let crouching = self.keys_held.contains(&SDLK_C);
            let stealth_quiet = sess.weapon_rules.tactical_mode && crouching;
            if map.player_on_ladder(sess.feet_pos) {
                if sess.step_sound_cooldown <= 0.0
                    && (wish[0].abs() > 0.05 || wish[1].abs() > 0.05 || sess.velocity[2].abs() > 40.0)
                {
                    self.sfx.play("Player/StepLadder.wav");
                    sess.step_sound_cooldown = 0.35;
                }
            } else if sess.on_ground {
                let speed = (sess.velocity[0] * sess.velocity[0]
                    + sess.velocity[1] * sess.velocity[1]
                    + sess.velocity[2] * sess.velocity[2])
                .sqrt();
                if speed < 5.0 {
                    sess.bob_cycle = 0.0;
                } else {
                    let prev_half = (sess.bob_cycle * 2.0).floor() as u32 & 1;
                    sess.bob_cycle = (sess.bob_cycle + speed * dt * 0.0055).fract();
                    let new_half = (sess.bob_cycle * 2.0).floor() as u32 & 1;
                    let tactical_walk_quiet = sess.weapon_rules.tactical_mode && speed < 190.0;
                    if prev_half != new_half && speed >= 120.0 && !stealth_quiet && !tactical_walk_quiet {
                        if new_water_level >= 1 {
                            self.sfx.play("player/stepwade.wav");
                        } else {
                            let mat = if crate::frontend::map_view::is_robotic_player_model(&sess.player_model) {
                                Some(crate::frontend::map_view::SurfaceMaterial::Metal)
                            } else {
                                map.ground_surface_material(sess.feet_pos)
                            };
                            if let Some(mat) = mat {
                                self.sfx.play_variant(mat.footstep_sounds());
                            }
                        }
                    }
                }
            }

            if sess.teleport_cooldown <= 0.0 {
                if let Some(tp) = map.check_teleport(sess.feet_pos) {
                    let old_pos = sess.feet_pos;
                    sess.feet_pos = tp.dest_origin;
                    sess.on_ground = false;
                    sess.view_origin_spring.reset();
                    sess.view_origin_spring_offset = [0.0; 3];
                    self.cam_yaw = tp.dest_yaw - 90.0;
                    if let Some(max_spd) = tp.max_speed.filter(|&s| s > 0.0) {
                        let cur_spd = (sess.velocity[0] * sess.velocity[0]
                            + sess.velocity[1] * sess.velocity[1]
                            + sess.velocity[2] * sess.velocity[2])
                            .sqrt()
                            .min(max_spd);
                        let dyaw = tp.dest_yaw.to_radians();
                        sess.velocity = [dyaw.cos() * cur_spd, dyaw.sin() * cur_spd, 0.0];
                    } else {
                        sess.velocity = [0.0; 3];
                    }
                    sess.teleport_cooldown = 0.25;
                    self.sfx.play("misc/tele_in.wav");
                    self.sfx.play("misc/tele_out.wav");
                    for pos in [
                        [old_pos[0], old_pos[1], old_pos[2] + 28.0],
                        [tp.dest_origin[0], tp.dest_origin[1], tp.dest_origin[2] + 28.0],
                    ] {
                        map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::TeleOut, pos, None, self.start_time.elapsed().as_secs_f32());
                        sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                            pos,
                            beam_start: None,
                            color: [0.45, 0.85, 1.0],
                            ttl: 0.45,
                            size: 16.0,
                            blood: false,
                            oil: false,
                            weapon_idx: None,
                        });
                    }
                }
            }

            if let Some(jp) = map.check_jumppad(sess.feet_pos) {
                if jp.continuous_push {
                    let blend = (dt * 6.0).min(1.0);
                    for i in 0..3 {
                        sess.velocity[i] += (jp.velocity[i] - sess.velocity[i]) * blend;
                    }
                    sess.on_ground = false;
                } else if sess.jumppad_cooldown <= 0.0 {
                    sess.velocity = jp.velocity;
                    sess.on_ground = false;
                    sess.jumppad_cooldown = 0.15;
                    self.sfx.play("misc/jumppad_1.wav");
                }
            }

            let team_game = sess.task_type.eq_ignore_ascii_case("Team")
                || sess.task_type.eq_ignore_ascii_case("CTF");
            let mut death_msg: Option<&'static str> = None;
            if rotator_damage > 0 {
                sess.health -= rotator_damage;
                if sess.health <= 0 {
                    sess.deaths = sess.deaths.saturating_add(1);
                    sess.frags = sess.frags.saturating_sub(1);
                    let (feet, yaw) = map.select_player_respawn(team_game);
                    sess.feet_pos = feet;
                    sess.velocity = [0.0; 3];
                    sess.on_ground = false;
                    sess.health = 100;
                    sess.armor = 0;
                    sess.reset_death_loadout();
                    self.cam_yaw = yaw - 90.0;
                    self.cam_pitch = 0.0;
                    play_player_death_and_spawn_sound(&mut self.sfx, sess);
                    death_msg = Some("Crushed by rotating machinery. Respawned.");
                } else {
                    play_player_pain_sound(&mut self.sfx, sess);
                }
            }
            let bot_attacks = map.step_bots_with_rules_and_projectiles(
                sess.feet_pos,
                team_game,
                sess.bot_skill == 3,
                dt,
                sess.ctf.as_ref(),
                &sess.weapon_rules,
                &sess.projectiles,
            );
            sess.projectiles.extend(bot_attacks.projectiles);
            let listener = [sess.feet_pos[0], sess.feet_pos[1],
                sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT];
            for ((source, weapon_idx), shot_yaw) in bot_attacks.shots.into_iter().zip(bot_attacks.shot_yaws) {
                play_weapon_fire_sound(&mut self.sfx, weapon_idx, Some(source));
                if self.game_options.shell_ejection && matches!(weapon_idx, 0 | 1 | 2 | 4) {
                    let (sy, cy) = shot_yaw.to_radians().sin_cos();
                    let fwd = [cy, sy, 0.0];
                    let right = [sy, -cy, 0.0];
                    let casing_origin = [source[0], source[1], source[2] - 6.0];
                    map.spawn_shell_casing(casing_origin, fwd, right, [0.0, 0.0, 1.0], weapon_idx == 2);
                }
            }
            for source in bot_attacks.spawns {
                self.sfx.play_at("misc/spawn.wav", source, 1.0);
                map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::PlayerSpawn, source, None, self.start_time.elapsed().as_secs_f32());
            }
            for (attacker, bot_damage) in bot_attacks.player_damage {
                map.trigger_screen_blood(self.start_time.elapsed().as_secs_f32());
                let scaled_bot_dmg = if sess.boomer_timer > 0.0 { bot_damage * 2 } else { bot_damage };
                let absorbed = crate::frontend::map_view::apply_armor_absorption(
                    scaled_bot_dmg,
                    &mut sess.armor,
                    sess.weapon_rules.tactical_mode,
                    0,
                );
                let take = (scaled_bot_dmg - absorbed).max(0);
                if take > 0 {
                    let (pk, rk) = crate::frontend::map_view::compute_directional_damage_kick(
                        sess.health,
                        take,
                        Some(map.bots[attacker].feet),
                        sess.feet_pos,
                        self.cam_yaw,
                        self.cam_pitch,
                    );
                    sess.damage_view_kick = (pk, rk, 0.5);
                    sess.damage_indicator = Some((pk, rk, 0.75));
                }
                sess.health -= take;
                if sess.weapon_rules.tactical_mode && take > 0 {
                    let max_bleed = sess.weapon_rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                    sess.tactical_bleed[0] = (f32::from(sess.tactical_bleed[0]) + take as f32).min(max_bleed) as i8;
                    let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    sess.tactical_organ_damage[0] = (f32::from(sess.tactical_organ_damage[0]) + take as f32).min(max_dmg) as i16;
                    sess.tactical_organ_damage[2] = (f32::from(sess.tactical_organ_damage[2]) + (take / 3) as f32).min(max_dmg) as i16;
                }
                if sess.health <= 0 {
                    sess.deaths = sess.deaths.saturating_add(1);
                    map.drop_weapon_at(sess.feet_pos, sess.active_weapon, sess.ammo[sess.active_weapon]);
                    let kpos = map.bots[attacker].feet;
                    let killer_yaw = (kpos[1] - sess.feet_pos[1]).atan2(kpos[0] - sess.feet_pos[0]).to_degrees() - 90.0;
                    let gibbed = sess.health <= -40;
                    if gibbed && self.game_options.gibs {
                        map.spawn_player_gibs(sess.feet_pos);
                    }
                    play_player_death_sound(&mut self.sfx, sess);
                    sess.velocity = [0.0; 3];
                    sess.health = 0;
                    sess.death_gibbed = gibbed;
                    sess.death_cam = Some((2.0, killer_yaw));
                    death_msg = Some("Killed by a bot.");
                    map.bots[attacker].frags = map.bots[attacker].frags.saturating_add(1);
                    break;
                } else {
                    play_player_pain_sound(&mut self.sfx, sess);
                }
            }
            if sess.weapon_rules.tactical_mode && sess.health > 0 {
                let bleed_dmg = crate::frontend::map_view::tactical_bleed_dps(&sess.tactical_bleed, &sess.weapon_rules) * dt;
                if bleed_dmg > 0.0 {
                    sess.tactical_bleed_drop_timer = (sess.tactical_bleed_drop_timer + bleed_dmg).min(sess.weapon_rules.tct_drop_of_blood);
                    if sess.on_ground && sess.tactical_bleed_drop_timer >= sess.weapon_rules.tct_drop_of_blood {
                        map.project_surface_mark(
                            [sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 4.0],
                            [0.0, 0.0, 1.0],
                            8.0,
                            crate::frontend::map_view::SurfaceMarkKind::Blood,
                            [1.0; 4],
                        );
                        sess.tactical_bleed_drop_timer = 0.0;
                    }
                    sess.tactical_bleed_accum += bleed_dmg;
                    let whole = sess.tactical_bleed_accum.floor() as i32;
                    if whole > 0 {
                        sess.tactical_bleed_accum -= whole as f32;
                        sess.health -= whole;
                        if sess.health <= 0 {
                            sess.deaths = sess.deaths.saturating_add(1);
                            sess.frags = sess.frags.saturating_sub(1);
                            let (feet, yaw) = map.select_player_respawn(team_game);
                            sess.feet_pos = feet;
                            sess.velocity = [0.0; 3];
                            sess.on_ground = false;
                            sess.health = 100;
                            sess.armor = 0;
                            sess.reset_death_loadout();
                            self.cam_yaw = yaw - 90.0;
                            self.cam_pitch = 0.0;
                            play_player_death_and_spawn_sound(&mut self.sfx, sess);
                            death_msg = Some("Bled out. Respawned.");
                        }
                    }
                }
            }
            if sess.hurt_cooldown <= 0.0 {
                if let Some((dmg, interval)) = map.check_hurt(sess.feet_pos) {
                    map.trigger_screen_blood(self.start_time.elapsed().as_secs_f32());
                    sess.health -= dmg;
                    sess.hurt_cooldown = interval;
                    if sess.health <= 0 {
                        sess.deaths = sess.deaths.saturating_add(1);
                        sess.frags = sess.frags.saturating_sub(1);
                        let (feet, yaw) = map.select_player_respawn(team_game);
                        sess.feet_pos = feet;
                        sess.velocity = [0.0; 3];
                        sess.on_ground = false;
                        sess.health = 100;
                        sess.armor = 0;
                        sess.reset_death_loadout();
                        sess.hurt_cooldown = 0.5;
                        self.cam_yaw = yaw - 90.0;
                        self.cam_pitch = 0.0;
                        play_player_death_and_spawn_sound(&mut self.sfx, sess);
                        death_msg = Some("Died in hazard. Respawned.");
                    } else {
                        play_player_pain_sound(&mut self.sfx, sess);
                    }
                }
            }
            if sess.water_level == 3 {
                sess.air_timer = (sess.air_timer - dt).max(0.0);
                if sess.air_timer <= 0.0 {
                    sess.drown_tick_timer -= dt;
                    if sess.drown_tick_timer <= 0.0 {
                        sess.drown_tick_timer = 1.0;
                        // UpdatePlayerWaterAndHazardDamage (0x10117f90): increments debounce damage
                        // by +2 (from 2.0, capped at 15.0) before applying: 4, 6, 8, 10, 12, 14, 15.
                        sess.drown_damage = (sess.drown_damage + 2).min(15);
                        let dmg = sess.drown_damage;
                        sess.health -= dmg;
                        if sess.health <= 0 {
                            sess.deaths = sess.deaths.saturating_add(1);
                            sess.frags = sess.frags.saturating_sub(1);
                            let (feet, yaw) = map.select_player_respawn(team_game);
                            sess.feet_pos = feet;
                            sess.velocity = [0.0; 3];
                            sess.on_ground = false;
                            sess.health = 100;
                            sess.armor = 0;
                            sess.reset_death_loadout();
                            self.cam_yaw = yaw - 90.0;
                            self.cam_pitch = 0.0;
                            self.sfx.play_player_model_sound(&sess.player_model, "drown.wav", 1.0);
                            self.sfx.play("misc/spawn.wav");
                            death_msg = Some("Drowned. Respawned.");
                        } else {
                            let gurp = if (dmg / 2) % 2 == 0 { "gurp2.wav" } else { "gurp1.wav" };
                            self.sfx.play_player_model_sound(&sess.player_model, gurp, 1.0);
                        }
                    }
                }
            } else {
                sess.air_timer = 20.0;
                sess.drown_tick_timer = 0.0;
                sess.drown_damage = 2;
            }

            if let Some(gain) = map.take_due_thunder(self.start_time.elapsed().as_secs_f32()) {
                self.sfx.play_variant_with_gain(
                    &["ambient/dsthund1.wav", "ambient/dsthund2.wav", "ambient/dsthund3.wav"],
                    gain,
                );
            }
            let collected = map.step_pickups(sess.feet_pos, sess.health, sess.armor, dt);
            if map.take_powerup_respawned() {
                self.sfx.play_variant(&["items/poweruprespawn.wav", "items/poweruprespawn1.wav"]);
            }
            for item in collected {
                match item {
                    crate::frontend::map_view::PickupKind::Health { amount, overheal } => {
                        if sess.weapon_rules.tactical_mode && !sess.weapon_rules.tct_healthitem_in_tactical {
                            continue;
                        }
                        let cap = if overheal { 200 } else { 100 };
                        sess.health = (sess.health + amount).min(cap);
                        if sess.weapon_rules.tactical_mode {
                            sess.tactical_bleed = [0; 4];
                            sess.tactical_bleed_accum = 0.0;
                            sess.tactical_bleed_drop_timer = 0.0;
                            sess.tactical_organ_damage = [0; 4];
                        }
                        let wav = if amount >= 100 {
                            "items/mega_pickup.wav"
                        } else if amount >= 25 {
                            "items/midh_pickup.wav"
                        } else {
                            "items/mh_pickup.wav"
                        };
                        self.sfx.play(wav);
                    }
                    crate::frontend::map_view::PickupKind::Armor { amount, max_armor } => {
                        sess.armor = (sess.armor + amount).min(max_armor);
                        self.sfx.play("items/ar_pickup.wav");
                    }
                    crate::frontend::map_view::PickupKind::Weapon { weapon_idx, ammo_amount } => {
                        if weapon_idx < 9 {
                            sess.owned_weapons[weapon_idx] = true;
                            sess.ammo[weapon_ammo_slot(weapon_idx)] += ammo_amount;
                            if sess.active_weapon != weapon_idx {
                                sess.active_weapon = weapon_idx;
                                sess.weapon_fire_animation = None;
                            }
                            self.sfx.play("weapon/w_pickup.wav");
                        }
                    }
                    crate::frontend::map_view::PickupKind::Ammo { weapon_idx, amount } => {
                        if weapon_idx < 9 {
                            sess.ammo[weapon_ammo_slot(weapon_idx)] += amount;
                            self.sfx.play("items/am_pickup.wav");
                        }
                    }
                    crate::frontend::map_view::PickupKind::Powerup(kind) => {
                        match kind {
                            crate::frontend::map_view::PowerupKind::Fatality => sess.fatality_timer = 20.0,
                            crate::frontend::map_view::PowerupKind::Protector => {
                                sess.protector_timer = 20.0;
                                sess.protector_regen_timer = 0.0;
                            }
                            crate::frontend::map_view::PowerupKind::Boomer => sess.boomer_timer = 20.0,
                            crate::frontend::map_view::PowerupKind::Pack => {
                                sess.medipacks += 1;
                                self.sfx.play("items/am_pickup.wav");
                            }
                        }
                    }
                    crate::frontend::map_view::PickupKind::Medipack => {
                        sess.medipacks += 1;
                        self.sfx.play("items/am_pickup.wav");
                    }
                }
            }

            // Weapon cooldowns, firing, projectiles, and impact sparks
            let alive_before_player_fire: Vec<bool> = map.bots.iter().map(|bot| bot.health > 0).collect();
            sess.fire_cooldown = (sess.fire_cooldown - dt).max(0.0);
            sess.boomer_timer = (sess.boomer_timer - dt).max(0.0);
            sess.fatality_timer = (sess.fatality_timer - dt).max(0.0);
            if sess.protector_timer > 0.0 {
                sess.protector_timer = (sess.protector_timer - dt).max(0.0);
                sess.protector_regen_timer += dt;
                if sess.protector_regen_timer >= 1.0 && sess.health > 1 {
                    sess.protector_regen_timer -= 1.0;
                    sess.health = (sess.health + 5).min(200);
                    sess.armor = (sess.armor + 5).min(200);
                }
            }
            sess.recoil_kick = (sess.recoil_kick - dt * 6.0).max(0.0);
            if sess.match_result.is_none() {
                sess.match_elapsed += dt;
            }
            if sess.weapon_bar_highlight_timer > 0.0 {
                sess.weapon_bar_highlight_timer = (sess.weapon_bar_highlight_timer - dt).max(0.0);
            }
            if let Some((_, _, ref mut rem)) = sess.damage_indicator {
                *rem = (*rem - dt).max(0.0);
                if *rem <= 0.0 {
                    sess.damage_indicator = None;
                }
            }
            if sess.damage_view_kick.2 > 0.0 {
                sess.damage_view_kick.2 = (sess.damage_view_kick.2 - dt).max(0.0);
            }
            if sess.task_type.eq_ignore_ascii_case("Domination")
                && map.step_domination(sess.feet_pos, sess.health > 0, dt)
            {
                self.sfx.play("teamplay/flagcapture.wav");
            }
            sess.view_weapon_spring.step(
                self.cam_yaw,
                self.cam_pitch,
                sess.velocity[2],
                dt,
                sess.weapon_rules.tactical_mode,
                sess.tactical_organ_damage[2],
                sess.tactical_organ_damage[1],
                self.start_time.elapsed().as_secs_f32(),
            );
            if let Some(sw) = sess.weapon_switch {
                match sw {
                    WeaponSwitchState::Holster { target, mut elapsed } => {
                        elapsed += dt;
                        let ft = map.view_weapon_frame_time(sess.active_weapon);
                        let (hf, hl, _, _) = crate::frontend::map_view::weapon_switch_frames(sess.active_weapon);
                        let dur = (hl.saturating_sub(hf) as f32) * ft;
                        if elapsed >= dur {
                            sess.active_weapon = target;
                            sess.weapon_fire_animation = None;
                            sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
        sess.weapon_bar_highlight_timer = 1.5;
                            self.sfx.play("weapon/change.wav");
                        } else {
                            sess.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed });
                        }
                    }
                    WeaponSwitchState::Draw { mut elapsed } => {
                        elapsed += dt;
                        let ft = map.view_weapon_frame_time(sess.active_weapon);
                        let (_, _, df, dl) = crate::frontend::map_view::weapon_switch_frames(sess.active_weapon);
                        let dur = (dl.saturating_sub(df) as f32) * ft;
                        if elapsed >= dur {
                            sess.weapon_switch = None;
                        } else {
                            sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed });
                        }
                    }
                }
            }
            advance_elektra_release(&mut sess.weapon_fire_animation, &mut sess.elektra_release_elapsed,
                sess.active_weapon, self.mouse_left_held, sess.ammo[7], dt, map.view_weapon_frame_time(7));
            advance_machinegun_release(&mut sess.weapon_fire_animation, &mut sess.machinegun_release_elapsed,
                sess.active_weapon, self.mouse_left_held, sess.ammo[1], dt, map.view_weapon_frame_time(1));
            if advance_hyperblaster_release(&mut sess.weapon_fire_animation, &mut sess.hyperblaster_release_elapsed,
                sess.active_weapon, self.mouse_left_held, sess.ammo[6], dt, map.view_weapon_frame_time(6)) {
                self.sfx.play("weapon/hyperblaster/stop.wav");
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 6) {
                sess.hyperblaster_events = None;
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 1) {
                sess.machinegun_events = None;
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 7) {
                sess.elektra_events = None;
            }
            let mut single_shot_events = 0usize;
            if let Some((weapon, elapsed)) = &mut sess.weapon_fire_animation {
                let previous = *elapsed;
                *elapsed += dt;
                let ft = map.view_weapon_frame_time(*weapon);
                if *weapon == 2 && sess.active_weapon == 2 && sess.ammo[2] > 0
                    && shotgun_reload_event_crossed(previous, *elapsed, ft)
                {
                    self.sfx.play("weapon/shotgun/shotgun_reload.wav");
                }
                if *weapon == 3 && sess.active_weapon == 3 && sess.ammo[3] > 0
                    && grenade_reload_event_crossed(previous, *elapsed, ft)
                {
                    self.sfx.play("weapon/gl/reload.wav");
                }
                if *weapon == 8 && sess.active_weapon == 8 {
                    let fly_event_t = 30.0 * ft; // frame 35 at 2x frame_time
                    if previous < fly_event_t && *elapsed >= fly_event_t {
                        self.sfx.play("weapon/supersonic/fly.wav");
                    }
                }
                if *weapon == sess.active_weapon {
                    let fire_event_t = match *weapon {
                        0 => Some(ft),                 // Pistol frame 51 (50..60)
                        2 => Some(2.0 * ft),           // Shotgun frame 22 (20..35)
                        3 => Some(ft),                 // Grenade Launcher frame 21 (20..30)
                        4 => Some(ft),                 // Rifle frame 21 (20..25)
                        5 => Some(ft),                 // Rocket Launcher frame 21 (20..75)
                        8 => Some(24.0 * ft),          // Sonic frame 32 (20..60 at 2x frame_time)
                        _ => None,
                    };
                    if let Some(ev_t) = fire_event_t
                        && previous < ev_t
                        && *elapsed >= ev_t
                    {
                        single_shot_events = 1;
                    }
                }
            }
            sess.muzzle_flash_timer = (sess.muzzle_flash_timer - dt).max(0.0);

            let eye_pos = [
                sess.feet_pos[0],
                sess.feet_pos[1],
                sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
            ];
            if sess.weapon_switch.is_none() && self.mouse_left_held && sess.active_weapon == 6 && sess.fire_cooldown <= 0.0
                && sess.ammo[6] >= crate::frontend::map_view::WEAPONS[6].ammo_per_shot
                && hyperblaster_fire_gate(sess.weapon_fire_animation, map.view_weapon_frame_time(6))
                    == HyperblasterFireGate::Start
            {
                sess.weapon_fire_animation = Some((6, 0.0));
                sess.hyperblaster_events = Some(HyperblasterEvents::default());
                sess.hyperblaster_release_elapsed = None;
                self.sfx.play("weapon/hyperblaster/start_1.wav");
            }
            if sess.weapon_switch.is_none() && self.mouse_left_held && sess.active_weapon == 1 && sess.fire_cooldown <= 0.0
                && sess.ammo[1] >= crate::frontend::map_view::WEAPONS[1].ammo_per_shot
                && !sess.weapon_fire_animation.is_some_and(|(w, _)| w == 1)
            {
                sess.weapon_fire_animation = Some((1, 0.0));
                sess.machinegun_events = Some(MachinegunEvents::default());
                sess.machinegun_release_elapsed = None;
            }
            if sess.weapon_switch.is_none() && self.mouse_left_held && sess.active_weapon == 7 && sess.fire_cooldown <= 0.0
                && sess.ammo[7] >= crate::frontend::map_view::WEAPONS[7].ammo_per_shot
                && !sess.weapon_fire_animation.is_some_and(|(w, _)| w == 7)
            {
                let ft = map.view_weapon_frame_time(7);
                sess.weapon_fire_animation = Some((7, 0.0));
                sess.elektra_events = Some(ElektraEvents::new(ft));
                sess.elektra_release_elapsed = None;
            }
            if sess.weapon_switch.is_none() && self.mouse_left_held && !matches!(sess.active_weapon, 1 | 6 | 7) && sess.fire_cooldown <= 0.0 {
                let widx = sess.active_weapon.min(crate::frontend::map_view::WEAPONS.len() - 1);
                let wdef = crate::frontend::map_view::WEAPONS[widx];
                let slot = weapon_ammo_slot(widx);
                let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
                if cost == 0 || sess.ammo[slot] >= cost {
                    let ft = map.view_weapon_frame_time(widx);
                    sess.weapon_fire_animation = Some((widx, 0.0));
                    sess.fire_cooldown = match widx {
                        2 => if sess.ammo[slot] > cost {
                            crate::frontend::map_view::shotgun_cycle_times(ft).1
                        } else {
                            crate::frontend::map_view::shotgun_cycle_times(ft).0
                        },
                        3 => crate::frontend::map_view::grenade_cycle_times(ft).1,
                        4 => crate::frontend::map_view::rifle_cycle_times(ft).2,
                        5 => 20.0 * ft, // frame 40 ready-again event
                        8 => 80.0 * ft, // 40 frames at 2x frame_time
                        _ => wdef.fire_interval,
                    };
                    if widx == 8 {
                        let now_sec = self.start_time.elapsed().as_secs_f32();
                        map.trigger_sonic_preshot(now_sec);
                        self.sfx.play("weapon/supersonic/shot.wav");
                    }
                } else {
                    sess.fire_cooldown = 0.25;
                    self.sfx.play("weapon/noammo.wav");
                    if self.game_options.auto_switch_weapon
                        && let Some(next_w) = best_available_weapon_on_empty(
                            &sess.owned_weapons, &sess.ammo, widx, &sess.weapon_rules,
                        )
                    {
                        sess.weapon_fire_animation = None;
                        sess.weapon_switch = Some(WeaponSwitchState::Holster { target: next_w, elapsed: 0.0 });
                    }
                }
            }
            let hyperblaster_shots = if sess.active_weapon == 6 {
                match (sess.weapon_fire_animation, &mut sess.hyperblaster_events) {
                    (Some((6, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(6)),
                    _ => 0,
                }
            } else { 0 };
            let machinegun_shots = if sess.active_weapon == 1 {
                match (sess.weapon_fire_animation, &mut sess.machinegun_events) {
                    (Some((1, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(1)),
                    _ => 0,
                }
            } else { 0 };
            let elektra_shots = if sess.active_weapon == 7 {
                match (sess.weapon_fire_animation, &mut sess.elektra_events) {
                    (Some((7, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(7)),
                    _ => 0,
                }
            } else { 0 };
            let shot_attempts = match sess.active_weapon {
                1 => machinegun_shots,
                6 => hyperblaster_shots,
                7 => elektra_shots,
                _ => single_shot_events,
            };
            for _ in 0..shot_attempts {
                let widx = sess.active_weapon.min(crate::frontend::map_view::WEAPONS.len() - 1);
                let wdef = crate::frontend::map_view::WEAPONS[widx];
                let slot = weapon_ammo_slot(widx);
                let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
                let base_dmg = sess.weapon_rules.damages[widx];
                let dmg = if sess.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
                if cost == 0 || sess.ammo[slot] >= cost {
                    if cost > 0 {
                        sess.ammo[slot] -= cost;
                    }
                    if widx == 7 { sess.elektra_release_elapsed = None; }
                    if widx == 1 { sess.machinegun_release_elapsed = None; }
                    if widx == 6 { sess.hyperblaster_release_elapsed = None; }
                    sess.recoil_kick = 1.0;
                    sess.muzzle_flash_timer = 0.06;

                    if widx != 8 {
                        play_weapon_fire_sound(&mut self.sfx, widx, None);
                    }
                    if self.game_options.shell_ejection && matches!(widx, 0 | 1 | 2 | 4) {
                        sess.brass_sound_timer = Some(0.32);
                    }

                    let pitch_rad = self.cam_pitch.to_radians();
                    let dir = [
                        -yaw_rad.sin() * pitch_rad.cos(),
                        yaw_rad.cos() * pitch_rad.cos(),
                        pitch_rad.sin(),
                    ];
                    let hand_sign = handed_right_sign(sess.weapon_hand);
                    if wdef.is_projectile {
                        let is_grenade = widx == 3;
                        let now_sec = self.start_time.elapsed().as_secs_f32();
                        let spawn_pos = if widx == 6 {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            std::array::from_fn(|i| {
                                (eye_pos[i] + right[i] * (6.0 * hand_sign) - if i == 2 { 8.0 } else { 0.0 }).round()
                            })
                        } else if widx == 8 {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            [
                                eye_pos[0] + right[0] * (7.0 * hand_sign),
                                eye_pos[1] + right[1] * (7.0 * hand_sign),
                                eye_pos[2] - 8.0,
                            ]
                        } else if widx == 3 {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            [
                                eye_pos[0] + dir[0] * 2.0 + right[0] * (7.0 * hand_sign),
                                eye_pos[1] + dir[1] * 2.0 + right[1] * (7.0 * hand_sign),
                                eye_pos[2] - 15.0,
                            ]
                        } else {
                            // Rocket Launcher (5) spawns at `(0, 0, viewheight)` (`FireWeaponRocketLauncher`).
                            eye_pos
                        };
                        sess.projectiles.push(crate::frontend::map_view::Projectile {
                            weapon_idx: widx,
                            pos: spawn_pos,
                            vel: [
                                dir[0] * wdef.projectile_speed,
                                dir[1] * wdef.projectile_speed,
                                dir[2] * wdef.projectile_speed + if is_grenade { 140.0 } else { 0.0 },
                            ],
                            gravity: wdef.projectile_gravity,
                            bounce: is_grenade,
                            color: wdef.color,
                            ttl: crate::frontend::map_view::Projectile::initial_lifetime(widx),
                            in_water: false,
                            spawn_time: now_sec,
                            next_trail_time: now_sec + 0.05,
                            owner_bot: None,
                        });
                    } else if widx == 2 {
                        // Shotgun: `w_shotgun_nlead` pellets with `w_shotgun_hspread` / `w_shotgun_vspread`.
                        let right = [yaw_rad.cos() * hand_sign, yaw_rad.sin() * hand_sign, 0.0];
                        let up = [
                            yaw_rad.sin() * pitch_rad.sin(),
                            -yaw_rad.cos() * pitch_rad.sin(),
                            pitch_rad.cos(),
                        ];
                        if self.game_options.shell_ejection {
                            map.spawn_shell_casing(eye_pos, dir, right, up, true);
                        }
                        let nlead = sess.weapon_rules.shotgun_pellets.max(1);
                        let h_amp = sess.weapon_rules.shotgun_hspread as f32 / 8192.0;
                        let v_amp = sess.weapon_rules.shotgun_vspread as f32 / 8192.0;
                        let pellet_kick = sess.weapon_rules.kicks[2];
                        let mut seed = (self.start_time.elapsed().as_nanos() as u32) ^ 0x9e37_79b9;
                        for _ in 0..nlead {
                            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            let rx = (((seed >> 16) & 0x7fff) as f32 / 32767.0 - 0.5) * 2.0 * h_amp;
                            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            let ry = (((seed >> 16) & 0x7fff) as f32 / 32767.0 - 0.5) * 2.0 * v_amp;
                            let pdir = [
                                dir[0] + right[0] * rx + up[0] * ry,
                                dir[1] + right[1] * rx + up[1] * ry,
                                dir[2] + right[2] * rx + up[2] * ry,
                            ];
                            let mut broke_now = false;
                            if let Some((hit, blood, oil)) = map.damage_bot_ray_tactical(eye_pos, pdir, 2048.0, dmg.max(1), pellet_kick, Some(&sess.weapon_rules))
                                .map(|(hit, robotic)| (hit, !robotic, robotic))
                                .or_else(|| map.damage_breakable_ray(eye_pos, pdir, 2048.0, dmg.max(1)).map(|(hit, broke)| {
                                    broke_now = broke;
                                    (hit, false, false)
                                }))
                                .or_else(|| map.damage_button_ray(eye_pos, pdir, 2048.0, dmg.max(1)).map(|hit| (hit, false, false)))
                                .or_else(|| map.trace_ray(eye_pos, pdir, 2048.0).map(|hit| (hit, false, false))) {
                                if broke_now {
                                    play_breakable_sound(&mut self.sfx, map, hit);
                                }
                                if !blood && !oil {
                                    map.trigger_surface_flare_at_point(hit, 8.0, self.start_time.elapsed().as_secs_f32());
                                    map.project_surface_mark(hit, [-pdir[0], -pdir[1], -pdir[2]], 8.0, crate::frontend::map_view::SurfaceMarkKind::Bullet, [1.0; 4]);
                                    if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                        self.sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                                    }
                                } else if !broke_now {
                                    let kind = if oil { crate::frontend::map_view::SurfaceMarkKind::Oil } else { crate::frontend::map_view::SurfaceMarkKind::Blood };
                                    map.project_surface_mark(hit, [0.0, 0.0, 1.0], 14.0, kind, [1.0; 4]);
                                    if !oil {
                                        map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::BloodTrail, hit, None, self.start_time.elapsed().as_secs_f32());
                                    }
                                }
                                sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                                    pos: hit,
                                    beam_start: None,
                                    color: wdef.color,
                                    ttl: if blood || oil { 0.5 } else { 0.35 },
                                    size: if blood || oil { 1.5 } else { 3.0 },
                                    blood,
                                    oil,
                                    weapon_idx: Some(widx),
                                });
                            }
                        }
                    } else {
                        if self.game_options.shell_ejection && matches!(widx, 0 | 1 | 4) {
                            let right = [yaw_rad.cos() * hand_sign, yaw_rad.sin() * hand_sign, 0.0];
                            let up = [
                                yaw_rad.sin() * pitch_rad.sin(),
                                -yaw_rad.cos() * pitch_rad.sin(),
                                pitch_rad.cos(),
                            ];
                            map.spawn_shell_casing(eye_pos, dir, right, up, false);
                        }
                        let mut broke_now = false;
                        if let Some((hit, blood, oil)) = map.damage_bot_ray_tactical(eye_pos, dir, 4096.0, dmg, sess.weapon_rules.kicks[widx], Some(&sess.weapon_rules))
                            .map(|(hit, robotic)| (hit, !robotic, robotic))
                            .or_else(|| map.damage_breakable_ray(eye_pos, dir, 4096.0, dmg).map(|(hit, broke)| {
                                broke_now = broke;
                                (hit, false, false)
                            }))
                            .or_else(|| map.damage_button_ray(eye_pos, dir, 4096.0, dmg).map(|hit| (hit, false, false)))
                            .or_else(|| map.trace_ray(eye_pos, dir, 4096.0).map(|hit| (hit, false, false))) {
                            if broke_now {
                                play_breakable_sound(&mut self.sfx, map, hit);
                            }
                        if !blood && !oil {
                            map.trigger_surface_flare_at_point(hit, 8.0, self.start_time.elapsed().as_secs_f32());
                            map.project_surface_mark(hit, [-dir[0], -dir[1], -dir[2]], 8.0, crate::frontend::map_view::SurfaceMarkKind::Bullet, [1.0; 4]);
                            if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                self.sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                            }
                        } else if !broke_now {
                            let kind = if oil { crate::frontend::map_view::SurfaceMarkKind::Oil } else { crate::frontend::map_view::SurfaceMarkKind::Blood };
                            map.project_surface_mark(hit, [0.0, 0.0, 1.0], 14.0, kind, [1.0; 4]);
                            if !oil {
                                map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::BloodTrail, hit, None, self.start_time.elapsed().as_secs_f32());
                            }
                        }
                        let beam_start = if matches!(widx, 1 | 7) {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            let up = [
                                yaw_rad.sin() * pitch_rad.sin(),
                                -yaw_rad.cos() * pitch_rad.sin(),
                                pitch_rad.cos(),
                            ];
                            let fire_elapsed = sess.weapon_fire_animation
                                .and_then(|(weapon, elapsed)| (weapon == widx).then(|| {
                                    if weapon == 6 {
                                        sess.hyperblaster_events.as_ref()
                                            .map_or(elapsed, |events| events.pose_elapsed(elapsed, map.view_weapon_frame_time(6)))
                                    } else {
                                        elapsed
                                    }
                                }));
                            let release_elapsed = match widx {
                                1 => sess.machinegun_release_elapsed,
                                6 => sess.hyperblaster_release_elapsed,
                                7 => sess.elektra_release_elapsed,
                                _ => None,
                            };
                            Some(map.view_weapon_barrel_world_pos(
                                widx,
                                eye_pos,
                                dir,
                                right,
                                up,
                                90.0,
                                4.0 / 3.0,
                                fire_elapsed,
                                release_elapsed,
                                sess.ammo[2] > 0,
                            ))
                        } else {
                            None
                        };
                        if widx == 7 && let Some(start) = beam_start {
                            map.spawn_pulser_ribbon_and_mark(start, hit, [-dir[0], -dir[1], -dir[2]], self.start_time.elapsed().as_secs_f32());
                        }
                        sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                            pos: hit,
                            beam_start: if widx == 7 { None } else { beam_start },
                            color: wdef.color,
                            ttl: if blood || oil { 0.5 } else { 0.35 },
                            size: if blood || oil { 1.5 } else { 3.5 },
                            blood,
                            oil,
                            weapon_idx: Some(widx),
                        });
                        } else if widx == 7 {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            let up = [
                                yaw_rad.sin() * pitch_rad.sin(),
                                -yaw_rad.cos() * pitch_rad.sin(),
                                pitch_rad.cos(),
                            ];
                            let fire_elapsed = sess.weapon_fire_animation
                                .and_then(|(weapon, elapsed)| (weapon == 7).then_some(elapsed));
                            let barrel = map.view_weapon_barrel_world_pos(
                                7,
                                eye_pos,
                                dir,
                                right,
                                up,
                                90.0,
                                4.0 / 3.0,
                                fire_elapsed,
                                sess.elektra_release_elapsed,
                                sess.ammo[2] > 0,
                            );
                            let sky_end = [
                                eye_pos[0] + dir[0] * 4096.0,
                                eye_pos[1] + dir[1] * 4096.0,
                                eye_pos[2] + dir[2] * 4096.0,
                            ];
                            map.spawn_world_effect(
                                crate::frontend::map_view::WorldEffectKind::PulserRibbon,
                                barrel,
                                Some(sky_end),
                                self.start_time.elapsed().as_secs_f32(),
                            );
                        }
                    }
                } else if cost > 0 && sess.ammo[slot] < cost {
                    if widx == 6 {
                        sess.weapon_fire_animation = None;
                        sess.hyperblaster_events = None;
                        sess.hyperblaster_release_elapsed = Some(0.0);
                        self.sfx.play("weapon/hyperblaster/stop.wav");
                    } else {
                        sess.fire_cooldown = 0.25;
                        self.sfx.play("weapon/noammo.wav");
                    }
                    if self.game_options.auto_switch_weapon
                        && let Some(next_w) = best_available_weapon_on_empty(
                            &sess.owned_weapons, &sess.ammo, widx, &sess.weapon_rules,
                        )
                    {
                        sess.weapon_fire_animation = None;
                        sess.weapon_switch = Some(WeaponSwitchState::Holster { target: next_w, elapsed: 0.0 });
                    }
                    break;
                }
            }
            if self.mouse_left_held && sess.active_weapon == 6 && sess.weapon_fire_animation.is_none()
                && sess.ammo[6] < crate::frontend::map_view::WEAPONS[6].ammo_per_shot && sess.fire_cooldown <= 0.0
                && hyperblaster_shots == 0 {
                sess.fire_cooldown = 0.25;
                self.sfx.play("weapon/noammo.wav");
            }

            let now_sec = self.start_time.elapsed().as_secs_f32();
            let mut next_projectiles = Vec::with_capacity(sess.projectiles.len());
            let mut explosions: Vec<(usize, [f32; 3], [f32; 3], Option<usize>)> = Vec::new();
            let drained_projectiles = std::mem::take(&mut sess.projectiles);
            for mut proj in drained_projectiles {
                let (step_dt, blaster_expired) = if proj.weapon_idx == 6 {
                    proj.blaster_step_time(dt)
                } else {
                    proj.ttl -= dt;
                    (dt, false)
                };
                proj.in_water = (map.point_contents(proj.pos) & 0x38) != 0;
                if matches!(proj.weapon_idx, 3 | 5) && now_sec >= proj.next_trail_time {
                    if proj.in_water {
                        map.spawn_bubble_puff(proj.pos, now_sec);
                    } else if self.game_options.smoke_trails {
                        let (radius, life) = if proj.weapon_idx == 3 { (50.0, 1.5) } else { (64.0, 2.0) };
                        map.spawn_smoke_puff(proj.pos, radius, now_sec, life);
                    }
                    proj.next_trail_time = now_sec + 0.05;
                }
                proj.vel[2] -= proj.gravity * step_dt;
                if proj.weapon_idx != 6 && proj.ttl <= 0.0 {
                    if proj.bounce {
                        explosions.push((proj.weapon_idx, proj.pos, proj.color, proj.owner_bot));
                    }
                    continue;
                }
                let next_pos = [
                    proj.pos[0] + proj.vel[0] * step_dt,
                    proj.pos[1] + proj.vel[1] * step_dt,
                    proj.pos[2] + proj.vel[2] * step_dt,
                ];
                let delta = std::array::from_fn::<_, 3, _>(|i| next_pos[i] - proj.pos[i]);
                let distance = delta.iter().map(|v| v * v).sum::<f32>().sqrt();
                // Arcade w_missile_size is 8; the original blaster uses half
                // that value as each extent. Rules overrides are not yet loaded.
                let wall_hit = if proj.weapon_idx == 6 || proj.weapon_idx == 8 {
                    match map.trace_world_box(proj.pos, next_pos, [-4.0; 3], [4.0; 3]) {
                        Ok(hit) if hit.start_solid || hit.fraction < 1.0 => {
                            let fraction = if hit.start_solid { 0.0 } else { hit.fraction.clamp(0.0, 1.0) };
                            Some(std::array::from_fn(|i| proj.pos[i] + delta[i] * fraction))
                        }
                        Ok(_) => None,
                        Err(_) => map.trace_ray(proj.pos, delta.map(|v| v / distance.max(1e-6)), distance),
                    }
                } else { None };
                let bot_distance = wall_hit.map(|hit| {
                    (0..3).map(|i| (hit[i] - proj.pos[i]).powi(2)).sum::<f32>().sqrt()
                }).unwrap_or(distance);
                let direct_damage = if matches!(proj.weapon_idx, 3 | 5 | 8) { 1 }
                    else { sess.weapon_rules.damages[proj.weapon_idx] };
                let bot_hit = if proj.weapon_idx == 6 {
                    let wall_fraction = if wall_hit.is_some() && distance > 1e-6 {
                        bot_distance / distance
                    } else if wall_hit.is_some() { 0.0 } else { 1.0 };
                    map.damage_bot_blaster_kind(proj.pos, next_pos, wall_fraction, direct_damage)
                } else {
                    map.damage_bot_ray_kind(proj.pos, delta, bot_distance, direct_damage)
                };
                let proj_dir = if distance > 1e-6 {
                    delta.map(|v| v / distance)
                } else {
                    [0.0, 0.0, 1.0]
                };
                if proj.owner_bot.is_some()
                    && distance > 1e-4
                    && let Some(player_dist) = crate::frontend::map_view::player_ray_distance(proj.pos, proj_dir, sess.feet_pos, bot_distance)
                {
                    let hit = std::array::from_fn(|i| proj.pos[i] + proj_dir[i] * player_dist);
                    if !matches!(proj.weapon_idx, 3 | 5 | 8) {
                        let raw_dmg = (sess.weapon_rules.damages[proj.weapon_idx] / 3).max(6);
                        let dmg = if sess.boomer_timer > 0.0 { raw_dmg * 2 } else { raw_dmg };
                        let view_height = crate::frontend::map_view::PLAYER_EYE_HEIGHT;
                        let (loc, mult) = if sess.weapon_rules.tactical_mode {
                            crate::frontend::map_view::tactical_hit_location_and_multiplier(hit[2], sess.feet_pos[2], view_height)
                        } else {
                            (0, 1.0)
                        };
                        let absorbed = crate::frontend::map_view::apply_armor_absorption(
                            dmg,
                            &mut sess.armor,
                            sess.weapon_rules.tactical_mode,
                            loc,
                        );
                        let take = (dmg - absorbed).max(0);
                        let final_dmg = if sess.weapon_rules.tactical_mode && take > 0 {
                            ((take as f32) * mult).round().max(1.0) as i32
                        } else {
                            take
                        };
                        sess.health -= final_dmg;
                        if final_dmg > 0 {
                            let (pk, rk) = crate::frontend::map_view::compute_directional_damage_kick(
                                sess.health,
                                final_dmg,
                                Some(proj.pos),
                                sess.feet_pos,
                                self.cam_yaw,
                                self.cam_pitch,
                            );
                            sess.damage_view_kick = (pk, rk, 0.5);
                    sess.damage_indicator = Some((pk, rk, 0.75));
                        }
                        if sess.weapon_rules.tactical_mode && take > 0 && loc < 4 {
                            let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                            let max_bleed = sess.weapon_rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                            sess.tactical_organ_damage[loc] = (f32::from(sess.tactical_organ_damage[loc]) + take as f32).min(max_dmg) as i16;
                            sess.tactical_bleed[loc] = (f32::from(sess.tactical_bleed[loc]) + take as f32).min(max_bleed) as i8;
                        }
                        map.trigger_screen_blood(now_sec);
                        if sess.health <= 0 {
                            sess.deaths = sess.deaths.saturating_add(1);
                            let (feet, yaw) = map.select_player_respawn(team_game);
                            sess.feet_pos = feet;
                            sess.velocity = [0.0; 3];
                            sess.on_ground = false;
                            sess.health = 100;
                            sess.armor = 0;
                            sess.reset_death_loadout();
                            self.cam_yaw = yaw - 90.0;
                            self.cam_pitch = 0.0;
                            play_player_death_and_spawn_sound(&mut self.sfx, sess);
                            death_msg = Some("Killed by a bot. Respawned.");
                        } else {
                            play_player_pain_sound(&mut self.sfx, sess);
                        }
                    }
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                    continue;
                }
                let _ = map.damage_button_ray(proj.pos, proj_dir, bot_distance, direct_damage);
                let breakable_hit = map.damage_breakable_ray(proj.pos, proj_dir, bot_distance, direct_damage);
                if let Some((hit, robotic)) = bot_hit {
                    sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                        pos: hit,
                        beam_start: None,
                        color: if robotic { [0.08, 0.07, 0.05] } else { [0.55, 0.015, 0.01] },
                        ttl: 0.5,
                        size: 1.5,
                        blood: !robotic,
                        oil: robotic,
                        weapon_idx: Some(proj.weapon_idx),
                    });
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if let Some((hit, broke)) = breakable_hit {
                    if broke {
                        play_breakable_sound(&mut self.sfx, map, hit);
                    }
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if let Some(hit) = wall_hit {
                    map.trigger_surface_flare_at_point(hit, 30.0, self.start_time.elapsed().as_secs_f32());
                    map.project_surface_mark(hit, [-proj_dir[0], -proj_dir[1], -proj_dir[2]], 16.0, crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if map.point_solid(next_pos) {
                    if proj.bounce {
                        for axis in 0..3 {
                            let mut probe = proj.pos;
                            probe[axis] = next_pos[axis];
                            if map.point_solid(probe) {
                                proj.vel[axis] = -proj.vel[axis] * 0.55;
                            } else {
                                proj.pos[axis] = next_pos[axis];
                            }
                        }
                        if proj.vel[0].abs() + proj.vel[1].abs() + proj.vel[2].abs() > 40.0 {
                            self.sfx.play_variant_at(&["weapon/gl/Hgrenb1a.wav", "weapon/gl/Hgrenb2a.wav"], proj.pos, 1.0);
                        }
                        next_projectiles.push(proj);
                    } else {
                        let (mark_kind, mark_rad) = match proj.weapon_idx {
                            3 => (crate::frontend::map_view::SurfaceMarkKind::Burn, 30.0),
                            5 => (crate::frontend::map_view::SurfaceMarkKind::Burn, 50.0),
                            6 => (crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, 16.0),
                            _ => (crate::frontend::map_view::SurfaceMarkKind::Bullet, 8.0),
                        };
                        map.project_surface_mark(proj.pos, [-proj_dir[0], -proj_dir[1], -proj_dir[2]], mark_rad, mark_kind, [1.0; 4]);
                        map.spawn_explosion_sprays(proj.pos, [-proj_dir[0], -proj_dir[1], -proj_dir[2]], proj.weapon_idx, now_sec);
                        explosions.push((proj.weapon_idx, proj.pos, proj.color, proj.owner_bot));
                    }
                } else if blaster_expired {
                    map.spawn_explosion_sprays(next_pos, [0.0, 0.0, 1.0], proj.weapon_idx, now_sec);
                    explosions.push((proj.weapon_idx, next_pos, proj.color, proj.owner_bot));
                } else {
                    proj.pos = next_pos;
                    next_projectiles.push(proj);
                }
            }
            sess.projectiles = next_projectiles;
            for pos in map.take_brass_sounds() {
                self.sfx.play_at("weapon/brass.wav", pos, 0.7);
            }

            for (widx, exp_pos, color, owner_bot) in explosions {
                if matches!(widx, 3 | 5 | 8) {
                    let splash_r = match widx {
                        3 => sess.weapon_rules.grenade_radius,
                        5 => sess.weapon_rules.missile_radius,
                        _ => sess.weapon_rules.sonic_cloud_radius,
                    };
                    map.damage_bots_splash_with_rules(exp_pos, splash_r, sess.weapon_rules.damages[widx], owner_bot, &sess.weapon_rules);
                    map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::ShockWave, exp_pos, None, now_sec);
                    if widx == 8 {
                        sess.sonic_clouds.push((exp_pos, sess.weapon_rules.sonic_life_time));
                    }
                }
                sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                    pos: exp_pos,
                    beam_start: None,
                    color,
                    ttl: if widx == 8 { sess.weapon_rules.sonic_life_time } else { 0.45 },
                    size: if widx == 6 { 5.5 } else { 12.0 },
                    blood: false,
                    oil: false,
                    weapon_idx: Some(widx),
                });
                match widx {
                    3 => self.sfx.play_variant_at(&["weapon/gl/expl.wav", "weapon/gl/expl_1.wav"], exp_pos, 1.0),
                    5 => self.sfx.play_variant_at(&["weapon/rl/rl_expl_1.wav", "weapon/rl/rl_expl_2.wav"], exp_pos, 1.0),
                    6 => self.sfx.play_variant_at(&["weapon/hyperblaster/expl.wav", "weapon/hyperblaster/expl_2.wav"], exp_pos, 1.0),
                    _ => self.sfx.play_at("weapon/supersonic/expl.wav", exp_pos, 1.0),
                }

                // Splash knockback & self-damage for explosives (enables rocket jumping!)
                if matches!(widx, 3 | 5 | 8) {
                    let center = [
                        sess.feet_pos[0],
                        sess.feet_pos[1],
                        sess.feet_pos[2] + crate::frontend::map_view::PLAYER_HEIGHT * 0.5,
                    ];
                    let dx = center[0] - exp_pos[0];
                    let dy = center[1] - exp_pos[1];
                    let dz = center[2] - exp_pos[2];
                    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                    let radius = 140.0;
                    if dist < radius {
                        let falloff = 1.0 - dist / radius;
                        let inv = if dist > 1.0 { 1.0 / dist } else { 0.0 };
                        let mode_kb = if sess.weapon_rules.tactical_mode { 500.0 / 1600.0 } else { 1.0 };
                        let sonic_kb = if widx == 8 { sess.weapon_rules.tct_buhhh_kick_factor } else { 1.0 };
                        let push = 620.0 * falloff * sess.weapon_rules.tct_knockback_factor * sonic_kb * mode_kb;
                        sess.velocity[0] += dx * inv * push;
                        sess.velocity[1] += dy * inv * push;
                        sess.velocity[2] += (dz * inv * push).max(220.0 * falloff * mode_kb);
                        sess.on_ground = false;
                        let raw_splash = (35.0 * falloff * sess.weapon_rules.tct_self_radius_damage_factor).round() as i32;
                        let absorbed = crate::frontend::map_view::apply_armor_absorption(
                            raw_splash,
                            &mut sess.armor,
                            sess.weapon_rules.tactical_mode,
                            0,
                        );
                        let splash_dmg = (raw_splash - absorbed).max(0);
                        if splash_dmg > 0 {
                            sess.health -= splash_dmg;
                            if sess.health <= 0 {
                                sess.deaths = sess.deaths.saturating_add(1);
                                sess.frags = sess.frags.saturating_sub(1);
                                let (feet, yaw) = map.select_player_respawn(team_game);
                                sess.feet_pos = feet;
                                sess.velocity = [0.0; 3];
                                sess.on_ground = false;
                                sess.health = 100;
                                sess.armor = 0;
                                sess.reset_death_loadout();
                                self.cam_yaw = yaw - 90.0;
                                self.cam_pitch = 0.0;
                                play_player_death_and_spawn_sound(&mut self.sfx, sess);
                                death_msg = Some("Killed by own explosion. Respawned.");
                            }
                        }
                    }
                }
            }

            let cloud_r = sess.weapon_rules.sonic_cloud_radius;
            let cloud_dmg = sess.weapon_rules.sonic_cloud_max_damage;
            let wind_max = sess.weapon_rules.sonic_max_wind_speed;
            let max_quake = sess.weapon_rules.sonic_max_quake_amplitude;
            let wavelength = sess.weapon_rules.sonic_quake_wavelength.max(1.0);
            let h_amp = sess.weapon_rules.sonic_quake_h_wave_amplitude;
            let r2 = cloud_r * cloud_r;
            sess.sonic_clouds.retain_mut(|(cpos, ttl)| {
                *ttl -= dt;
                if *ttl <= 0.0 {
                    return false;
                }
                map.apply_sonic_cloud_damage(*cpos, cloud_r, cloud_dmg, dt);
                map.apply_sonic_cloud_impulse(*cpos, cloud_r, &sess.weapon_rules, dt);
                let center = [
                    sess.feet_pos[0],
                    sess.feet_pos[1],
                    sess.feet_pos[2] + crate::frontend::map_view::PLAYER_HEIGHT * 0.5,
                ];
                let dx = cpos[0] - center[0];
                let dy = cpos[1] - center[1];
                let dz = cpos[2] - center[2];
                let dist_sq = dx * dx + dy * dy + dz * dz;
                if r2 > 0.0 && dist_sq < r2 {
                    let dist = dist_sq.sqrt();
                    let impulse_z = ((r2 - dist_sq) * wind_max / r2).min(max_quake);
                    let horiz_wave = h_amp * impulse_z * (dist * std::f32::consts::TAU / wavelength).sin();
                    let h_dist = dx.hypot(dy);
                    let (hx, hy) = if h_dist > 1e-4 { (dx / h_dist, dy / h_dist) } else { (0.0, 0.0) };
                    sess.velocity[0] += hx * horiz_wave * dt;
                    sess.velocity[1] += hy * horiz_wave * dt;
                    sess.velocity[2] += impulse_z * dt;
                    if sess.weapon_rules.tactical_mode {
                        sess.recoil_kick = sess.recoil_kick.max((impulse_z * 0.02).min(8.0));
                    }
                }
                true
            });

            for (was_alive, bot) in alive_before_player_fire.into_iter().zip(&map.bots) {
                if was_alive && bot.health <= 0 {
                    sess.frags = sess.frags.saturating_add(player_frag_delta(team_game, bot.roster.option(b"t")));
                    let bname = String::from_utf8_lossy(bot.roster.option(b"n").unwrap_or(&bot.roster.logic)).into_owned();
                    self.hud_feed.push((format!("You fragged {bname}"), self.scr_centertime));
                    if self.hud_feed.len() > 4 { self.hud_feed.remove(0); }
                }
            }

            if let Some(ctf) = &mut sess.ctf {
                use crate::engine::ctf::{Actor, Team};
                let mut actors = vec![Actor { id: 0, team: Team::Blue, position: sess.feet_pos, alive: true, deaths: sess.deaths }];
                actors.extend(map.bots.iter().enumerate().filter_map(|(index, bot)| {
                    let team = match bot.roster.option(b"t") { Some(b"1") => Team::Blue, Some(b"2") => Team::Red, _ => return None };
                    Some(Actor { id: index + 1, team, position: bot.feet, alive: bot.health > 0, deaths: bot.deaths })
                }));
                for event in ctf.step(&actors, dt) {
                    let gain = if matches!(event, crate::engine::ctf::CtfAudioEvent::FlagTaken) { 0.8 } else { 1.0 };
                    let sound = match event.sound(Team::Blue) {
                        "coment/blueretflag.wav" => "coment/blueret.wav",
                        "coment/redretflag.wav" => "coment/redret.wav",
                        other => other,
                    };
                    self.sfx.play_with_gain(sound, gain);
                }
            }
            if sess.task_type.eq_ignore_ascii_case("Team") {
                let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                let (blue, red) = preview_team_scores(sess.frags, &bots);
                for sound in sess.team_score_audio.step([blue, red], sess.score_limit, false, dt) {
                    self.sfx.play(sound);
                }
            } else if let Some(ctf) = &sess.ctf {
                for sound in sess.team_score_audio.step(ctf.captures, sess.score_limit, true, dt) {
                    self.sfx.play(sound);
                }
            } else if sess.task_type.eq_ignore_ascii_case("Deathmatch") || sess.task_type.eq_ignore_ascii_case("DM") {
                for sound in sess.deathmatch_score_audio.step(
                    sess.frags, map.bots.iter().map(|bot| bot.frags), sess.score_limit, dt,
                ) {
                    self.sfx.play(sound);
                }
            }

            sess.impacts.retain_mut(|imp| {
                imp.ttl -= dt;
                imp.ttl > 0.0
            });

            self.cam_pos = [
                sess.feet_pos[0],
                sess.feet_pos[1],
                sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
            ];
            let xy_speed = sess.velocity[0].hypot(sess.velocity[1]);
            sess.bob_xy_speed = (xy_speed + sess.bob_xy_speed) * 0.5;
            sess.view_origin_spring_offset = if sess.noclip || sess.death_cam.is_some() {
                sess.view_origin_spring.reset();
                [0.0; 3]
            } else {
                sess.view_origin_spring.step(self.cam_pos, sess.velocity, dt)
            };
            self.sfx.set_listener(self.cam_pos, self.cam_yaw);
            let listener = self.cam_pos;
            let (ambient_one_shots, mut ambient_loops) = map.step_target_speakers(listener, dt);
            for (path, gain, pos) in ambient_one_shots {
                let pan = pos.map(|p| self.sfx.spatial_pan(p));
                self.sfx.play_with_gain_panned(&path, gain, pan);
            }
            let (rot_one_shots, rot_loops) = map.take_rotator_sounds();
            for (path, pos) in rot_one_shots {
                self.sfx.play_at(&path, pos, 1.0);
            }
            for (path, pos) in rot_loops {
                let (l, r) = self.sfx.spatial_gains(pos, 1000.0);
                let gain = l.max(r);
                if gain > 0.01 {
                    ambient_loops.push((path, gain, Some(pos)));
                }
            }
            self.sfx.update_ambient_loops(&ambient_loops);
            let mut gib_positions = Vec::new();
            for bot in &mut map.bots {
                let source = [bot.feet[0], bot.feet[1], bot.feet[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT];
                if bot.take_gibbed() {
                    self.sfx.play_variant_at(&["misc/gib_sound.wav", "misc/gib_sound_2.wav"], source, 1.0);
                    if self.game_options.gibs {
                        gib_positions.push(bot.feet);
                    }
                }
                if let Some(voice) = bot.take_voice() {
                    let model = bot.roster.option(b"m").unwrap_or(&bot.roster.logic);
                    self.sfx.play_bot_voice_at(model, voice, source);
                }
            }
            for pos in gib_positions {
                map.spawn_player_gibs(pos);
            }
            for (path, pos) in bot_attacks.surface_sounds {
                self.sfx.play_at(path, pos, 0.85);
            }
            if let Some(msg) = death_msg {
                self.push_console_line(msg.to_string());
            }
        }
    }

}

impl Drop for Sdl3Window {
    fn drop(&mut self) {
        unsafe {
            for tex in [self.sky, self.clouds, self.backdrop].into_iter().flatten() {
                glDeleteTextures(1, &tex.id);
            }
            if let Some(tex) = self.mission_preview {
                glDeleteTextures(1, &tex.id);
            }
            if let Some(logo) = &self.desk_logo_3d {
                glDeleteTextures(1, &logo.texture.id);
                if logo.fire_texture_id != 0 {
                    glDeleteTextures(1, &logo.fire_texture_id);
                }
            }
            if let Some(font) = &self.font {
                glDeleteTextures(1, &font.texture.id);
            }
            self.exit_to_menu();
            self.music.stop();
            if !self.gl_context.is_null() {
                SDL_GL_DestroyContext(self.gl_context);
            }
            if !self.window.is_null() {
                SDL_DestroyWindow(self.window);
            }
            SDL_Quit();
        }
    }
}

/// Runs the native SDL3 + OpenGL main loop (`CRealShineApp::Run`, `0x130fc0`) until quit.
pub(super) fn resolve_video_path(filename: &str) -> Option<PathBuf> {
    let dir = find_data_subdir("Video")?;
    let direct = dir.join(filename);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(&dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().eq_ignore_ascii_case(filename) && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

impl Sdl3Window {
    /// Plays an AVI movie file fullscreen (aspect-preserved), returning `Ok(false)` if the user
    /// closed the window or `Ok(true)` when finished or skipped via `ESC`.
    pub fn play_avi_movie(&self, command_or_file: &str) -> Result<bool, String> {
        let mut parts = command_or_file.split_whitespace();
        let first = parts.next().unwrap_or("");
        let filename = if first.eq_ignore_ascii_case("aviplay") {
            parts.next().unwrap_or("")
        } else {
            first
        };
        if filename.is_empty() {
            return Ok(true);
        }
        let Some(path) = resolve_video_path(filename) else {
            return Err(format!("video file not found: {filename}"));
        };
        let mut movie = crate::engine::avi::AviMovie::open(&path)?;
        let vw = movie.video.width as i32;
        let vh = movie.video.height as i32;
        let frame_dur = movie.frame_duration_secs();

        let mut tex_id: u32 = 0;
        unsafe {
            glGenTextures(1, &mut tex_id);
            glBindTexture(GL_TEXTURE_2D, tex_id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        }

        let audio_stream = if let Some(ref audio) = movie.audio {
            let spec = SdlAudioSpec {
                format: SDL_AUDIO_S16,
                channels: i32::from(audio.channels),
                freq: audio.sample_rate as i32,
            };
            unsafe {
                let stream = SDL_OpenAudioDeviceStream(
                    SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
                    &spec,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
                if !stream.is_null() {
                    for chunk in audio.pcm_bytes.chunks(1024 * 1024) {
                        SDL_PutAudioStreamData(
                            stream,
                            chunk.as_ptr().cast(),
                            chunk.len() as c_int,
                        );
                    }
                    SDL_ResumeAudioStreamDevice(stream);
                }
                stream
            }
        } else {
            std::ptr::null_mut()
        };

        let start = Instant::now();
        let mut decoded_until: isize = -1;
        let mut keep_running = true;

        loop {
            unsafe {
                let mut event = std::mem::zeroed::<RawSdlEvent>();
                while SDL_PollEvent(&mut event) {
                    match event.r#type {
                        SDL_EVENT_QUIT | SDL_EVENT_WINDOW_CLOSE_REQUESTED => {
                            keep_running = false;
                            break;
                        }
                        SDL_EVENT_KEY_DOWN if event.key.key == SDLK_ESCAPE => {
                            if !audio_stream.is_null() {
                                SDL_DestroyAudioStream(audio_stream);
                            }
                            if tex_id != 0 {
                                glDeleteTextures(1, &tex_id);
                            }
                            return Ok(true);
                        }
                        _ => {}
                    }
                }
            }
            if !keep_running {
                break;
            }

            let target_frame = (start.elapsed().as_secs_f64() / frame_dur).floor() as usize;
            if target_frame >= movie.video.frame_count {
                break;
            }

            let mut updated_pixels = false;
            while decoded_until < target_frame as isize {
                let next_idx = (decoded_until + 1) as usize;
                let rgba = movie.decode_frame_rgba(next_idx)?;
                decoded_until = next_idx as isize;
                if decoded_until == target_frame as isize {
                    unsafe {
                        glBindTexture(GL_TEXTURE_2D, tex_id);
                        glTexImage2D(
                            GL_TEXTURE_2D,
                            0,
                            GL_RGBA as c_int,
                            vw,
                            vh,
                            0,
                            GL_RGBA,
                            GL_UNSIGNED_BYTE,
                            rgba.as_ptr().cast(),
                        );
                    }
                    updated_pixels = true;
                }
            }
            let _ = updated_pixels;

            let ww = self.width as f32;
            let wh = self.height as f32;
            let vid_aspect = vw as f32 / vh.max(1) as f32;
            let win_aspect = ww / wh.max(1.0);
            let (dw, dh) = if win_aspect > vid_aspect {
                (wh * vid_aspect, wh)
            } else {
                (ww, ww / vid_aspect)
            };
            let x0 = (ww - dw) * 0.5;
            let y0 = (wh - dh) * 0.5;

            unsafe {
                self.set_game_viewport();
                glClearColor(0.0, 0.0, 0.0, 1.0);
                glClear(GL_COLOR_BUFFER_BIT);
                glDisable(GL_DEPTH_TEST);
                glDisable(GL_BLEND);
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, tex_id);
                glMatrixMode(GL_PROJECTION);
                glLoadIdentity();
                glOrtho(0.0, ww as f64, wh as f64, 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 0.0);
                glVertex2f(x0, y0);
                glTexCoord2f(1.0, 0.0);
                glVertex2f(x0 + dw, y0);
                glTexCoord2f(1.0, 1.0);
                glVertex2f(x0 + dw, y0 + dh);
                glTexCoord2f(0.0, 1.0);
                glVertex2f(x0, y0 + dh);
                glEnd();
                SDL_GL_SwapWindow(self.window);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        unsafe {
            if !audio_stream.is_null() {
                SDL_DestroyAudioStream(audio_stream);
            }
            if tex_id != 0 {
                glDeleteTextures(1, &tex_id);
            }
        }
        Ok(keep_running)
    }
}

pub fn run_native_sdl3_window(
    title: &str,
    engine_state: &mut EngineFrameState,
    intro_movies: &[&str],
) -> Result<u32, String> {
    let mut window = Sdl3Window::open(
        title,
        engine_state.display_mode.width,
        engine_state.display_mode.height,
        engine_state.display_mode.fullscreen,
        16,
        4,
    )?;
    for &cmd in intro_movies {
        match window.play_avi_movie(cmd) {
            Ok(true) => {}
            Ok(false) => return Ok(0),
            Err(err) => eprintln!("Shine: intro movie `{cmd}` skipped: {err}"),
        }
    }
    window.start_menu_music();
    eprintln!(
        "Shine: opened SDL3 OpenGL window ({}x{}, fullscreen={}); press Esc or close window to exit",
        engine_state.display_mode.width,
        engine_state.display_mode.height,
        engine_state.display_mode.fullscreen,
    );
    let mut loop_state = MainLoopState {
        fullscreen: engine_state.display_mode.fullscreen,
        ..MainLoopState::default()
    };
    let start = Instant::now();
    run_main_loop(
        &mut loop_state,
        engine_state,
        None,
        |st, eng| {
            window.poll_events(st, eng);
            let dt = window.last_frame_time.elapsed().as_secs_f32();
            window.update_demo(dt, eng);
            window.update_music();
            window.clear_and_swap();
        },
        || start.elapsed().as_secs_f64(),
        |_| true,
    );
    Ok(loop_state.frames_run)
}

#[cfg(target_os = "emscripten")]
pub(super) struct BrowserMovie {
    pub(super) movie: crate::engine::avi::AviMovie,
    pub(super) texture: u32,
    pub(super) audio: *mut c_void,
    pub(super) start: Instant,
    pub(super) decoded: isize,
}

#[cfg(target_os = "emscripten")]
impl BrowserMovie {
    pub(super) fn open(filename: &str) -> Result<Self, String> {
        let path = resolve_video_path(filename).ok_or_else(|| format!("video file not found: {filename}"))?;
        let movie = crate::engine::avi::AviMovie::open(&path)?;
        let mut texture = 0;
        unsafe {
            glGenTextures(1, &mut texture);
            glBindTexture(GL_TEXTURE_2D, texture);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        }
        let audio = if let Some(ref audio) = movie.audio {
            let spec = SdlAudioSpec { format: SDL_AUDIO_S16, channels: i32::from(audio.channels), freq: audio.sample_rate as i32 };
            unsafe {
                let stream = SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, std::ptr::null(), std::ptr::null_mut());
                if !stream.is_null() {
                    for chunk in audio.pcm_bytes.chunks(1024 * 1024) {
                        SDL_PutAudioStreamData(stream, chunk.as_ptr().cast(), chunk.len() as c_int);
                    }
                    SDL_ResumeAudioStreamDevice(stream);
                }
                stream
            }
        } else { std::ptr::null_mut() };
        Ok(Self { movie, texture, audio, start: Instant::now(), decoded: -1 })
    }

    pub(super) fn frame(&mut self, window: &Sdl3Window) -> Result<bool, String> {
        let target = (self.start.elapsed().as_secs_f64() / self.movie.frame_duration_secs()).floor() as usize;
        if target >= self.movie.video.frame_count { return Ok(false); }
        let vw = self.movie.video.width as i32;
        let vh = self.movie.video.height as i32;
        while self.decoded < target as isize {
            let next = (self.decoded + 1) as usize;
            let rgba = self.movie.decode_frame_rgba(next)?;
            self.decoded = next as isize;
            if next == target {
                unsafe {
                    glBindTexture(GL_TEXTURE_2D, self.texture);
                    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, vw, vh, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba.as_ptr().cast());
                }
            }
        }
        let ww = window.width as f32;
        let wh = window.height as f32;
        let aspect = vw as f32 / vh.max(1) as f32;
        let (dw, dh) = if ww / wh.max(1.0) > aspect { (wh * aspect, wh) } else { (ww, ww / aspect) };
        let x = (ww - dw) * 0.5;
        let y = (wh - dh) * 0.5;
        unsafe {
            window.set_game_viewport();
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glClear(GL_COLOR_BUFFER_BIT);
            glDisable(GL_DEPTH_TEST);
            glDisable(GL_BLEND);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, self.texture);
            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            glOrtho(0.0, ww as f64, wh as f64, 0.0, -1.0, 1.0);
            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();
            glColor4f(1.0, 1.0, 1.0, 1.0);
            glBegin(GL_QUADS);
            glTexCoord2f(0.0, 0.0); glVertex2f(x, y);
            glTexCoord2f(1.0, 0.0); glVertex2f(x + dw, y);
            glTexCoord2f(1.0, 1.0); glVertex2f(x + dw, y + dh);
            glTexCoord2f(0.0, 1.0); glVertex2f(x, y + dh);
            glEnd();
            SDL_GL_SwapWindow(window.window);
        }
        Ok(true)
    }
}

#[cfg(target_os = "emscripten")]
impl Drop for BrowserMovie {
    pub(super) fn drop(&mut self) {
        unsafe {
            if !self.audio.is_null() { SDL_DestroyAudioStream(self.audio); }
            if self.texture != 0 { glDeleteTextures(1, &self.texture); }
        }
    }
}

/// Browser prototype: own all state across animation frames rather than
/// keeping a native blocking loop on the browser's main thread.
#[cfg(target_os = "emscripten")]
pub fn run_browser_window() -> Result<(), String> {
    use crate::engine::runtime::{
        ClientFrameState, FrameTimer, MciPlaybackState, ServerFrameState,
        VideoDisplayModeState, run_engine_frame,
    };
    unsafe extern "C" {
        fn emscripten_set_main_loop_arg(
            callback: extern "C" fn(*mut c_void), arg: *mut c_void, fps: c_int, simulate_infinite_loop: c_int,
        );
        fn emscripten_cancel_main_loop();
    }
    struct BrowserState {
        pub(super) window: Sdl3Window,
        pub(super) engine: EngineFrameState,
        pub(super) loop_state: MainLoopState,
        pub(super) last: Instant,
        pub(super) movie: Option<BrowserMovie>,
        pub(super) next_movie: usize,
    }
    extern "C" fn frame(arg: *mut c_void) {
        // The browser invokes callbacks serially; the box stays alive until quit.
        let state = unsafe { &mut *arg.cast::<BrowserState>() };
        if state.movie.is_some() || state.next_movie < 2 {
            let mut skip = false;
            unsafe {
                let mut event = std::mem::zeroed::<RawSdlEvent>();
                while SDL_PollEvent(&mut event) {
                    match event.r#type {
                        SDL_EVENT_QUIT | SDL_EVENT_WINDOW_CLOSE_REQUESTED => state.loop_state.quit_requested = true,
                        SDL_EVENT_KEY_DOWN if event.key.key == SDLK_ESCAPE => skip = true,
                        _ => {}
                    }
                }
            }
            if state.loop_state.quit_requested {
                unsafe {
                    emscripten_cancel_main_loop();
                    drop(Box::from_raw(arg.cast::<BrowserState>()));
                }
                return;
            }
            if skip { state.movie = None; }
            while state.movie.is_none() && state.next_movie < 2 {
                let name = ["intronmg.avi", "introhtt.avi"][state.next_movie];
                state.next_movie += 1;
                match BrowserMovie::open(name) {
                    Ok(movie) => state.movie = Some(movie),
                    Err(err) => eprintln!("Shine: intro movie `{name}` skipped: {err}"),
                }
            }
            if let Some(movie) = state.movie.as_mut() {
                match movie.frame(&state.window) {
                    Ok(true) => {}
                    Ok(false) => state.movie = None,
                    Err(err) => {
                        eprintln!("Shine: intro movie playback failed: {err}");
                        state.movie = None;
                    }
                }
            }
            if state.movie.is_none() && state.next_movie == 2 {
                state.window.start_menu_music();
            }
            state.last = Instant::now();
            return;
        }
        state.window.poll_events(&mut state.loop_state, &mut state.engine);
        if state.loop_state.quit_requested {
            unsafe {
                emscripten_cancel_main_loop();
                drop(Box::from_raw(arg.cast::<BrowserState>()));
            }
            return;
        }
        state.window.update_music();
        state.window.clear_and_swap();
        let now = Instant::now();
        let dt = now.duration_since(state.last).as_secs_f64();
        state.last = now;
        if state.loop_state.active || !state.loop_state.fullscreen {
            if run_engine_frame(&mut state.engine, dt, false, 0.0, 0, 0.0, |_| true) {
                state.loop_state.frames_run = state.loop_state.frames_run.wrapping_add(1);
            }
        }
    }
    let mut window = Sdl3Window::open("Shine 2", 640, 480, false, 16, 0)?;
    // Legacy GL's immediate-mode buffers must be initialized before
    // Emscripten's pre-main-loop frame hook runs.
    window.clear_and_swap();
    let state = Box::new(BrowserState {
        window,
        engine: EngineFrameState {
            timer: FrameTimer::new(),
            input_queue: InputEventQueue::default(),
            command_buffer: Vec::new(),
            display_mode: VideoDisplayModeState { width: 640, height: 480, ..Default::default() },
            net_callbacks: Vec::new(),
            server: ServerFrameState::default(),
            client: ClientFrameState::default(),
            mci: MciPlaybackState { initialized: false, last_volume: 0.0, mixer_enabled: false, min_volume: 0.0 },
            total_time: 0.0,
            frame_count: 0,
            server_active: false,
            dedicated: false,
        },
        loop_state: MainLoopState::default(),
        last: Instant::now(),
        movie: None,
        next_movie: 0,
    });
    unsafe { emscripten_set_main_loop_arg(frame, Box::into_raw(state).cast(), 0, 0) };
    Ok(())
}

