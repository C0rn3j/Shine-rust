//! Linux SDL3 window, OpenGL context, and event pump for `ShineNative`.

mod audio;
mod config_toml;
mod console;
mod chat;
mod diagnostics;
mod rotation;
mod screenshot;

#[derive(Clone)]
struct RestartSource {
    level: Option<rotation::Level>,
    path: std::path::PathBuf,
    name: String,
    pack: Option<crate::engine::custom_maps::CustomMapPack>,
}
mod ffi;
mod gl_textures;
mod input;
#[cfg(not(target_os = "emscripten"))]
mod lab_scenario;
mod player_loop;
mod render;
#[cfg(test)]
mod demo_capture;
mod session;
mod settings;
#[cfg(test)]
mod tests;

use std::ffi::{c_int, c_void, CString};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::engine::runtime::{EngineFrameState, MainLoopState, run_main_loop};

use audio::*;
use config_toml::*;
#[cfg(target_os = "windows")]
use ffi::win_sdl3::*;
use ffi::*;
use gl_textures::*;
use session::*;
use settings::*;

/// Concatenates raw 8-bit game text slices without UTF-8 lossy replacement.
pub(super) fn concat_bytes(parts: &[&[u8]]) -> Vec<u8> {
    let cap = parts.iter().map(|p| p.len()).sum();
    let mut out = Vec::with_capacity(cap);
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

pub use ffi::{
    RawSdlEvent, SdlKeyboardEvent, SdlMouseButtonEvent, SdlMouseMotionEvent, SdlMouseWheelEvent,
    apply_sdl3_event,
};

#[derive(Default)]
struct DemoScore {
    name: Vec<u8>,
    client: Option<i16>,
    score: i16,
    ping_ms: i32,
    start_time: f32,
    team: u8,
}

impl DemoScore {
    // ClientDrawScoreboardAndRequestScores, 1002080f: game time minus slot +0x100.
    fn elapsed_seconds(&self, now: f64) -> u32 {
        (now - f64::from(self.start_time)) as u32
    }
}

// Shipped Shine.ini values, shared by gameplay and headless captures.
const DEFAULT_LIGHTMAP_SHIFT: u32 = 0;
const DEFAULT_DETAIL_DISTANCE: f32 = 300.0;
const DEFAULT_DETAIL_SCALE: f32 = 12.0;

/// Owned SDL3 window and OpenGL context on Linux.
pub struct Sdl3Window {
    window: *mut c_void,
    gl_context: *mut c_void,
    width: i32,
    height: i32,
    available_resolutions: Vec<(i32, i32)>,
    auto_resolution: bool,
    sky: Option<GlTexture>,
    clouds: Option<GlTexture>,
    backdrop: Option<GlTexture>,
    window_background: Option<WindowBackground>,
    desk_logo_3d: Option<DeskLogo3D>,
    textures_dir: Option<PathBuf>,
    mission_preview: Option<GlTexture>,
    player_preview_3d: Option<PlayerPreview3D>,
    iface_tex: Option<GlTexture>,
    console_logo_tex: Option<GlTexture>,
    crosshair_tex: Option<GlTexture>,
    crosshair_ring_tex: Option<GlTexture>,
    weapon_hud_icons: [Option<GlTexture>; 9],
    simple_item_icons: std::collections::HashMap<&'static str, GlTexture>,
    player_portraits: Vec<(&'static str, GlTexture)>,
    font: Option<BitmapFont>,
    fonts: [Option<BitmapFont>; 4],
    layout: MenuLayout,
    sub_menu: SubMenuData,
    selected_button: Option<usize>,
    settings_sub: Option<usize>,
    display_settings: DisplaySettings,
    advanced_graphics: AdvancedGraphicsSettings,
    sky_rend_type: bool,
    sky_color: [f32; 3],
    sky_always: bool,
    two_part_fog: bool,
    no_light_styles_flare: bool,
    lightmap_shift: u32,
    detail_distance: f32,
    detail_scale: f32,
    detail_nums: u32,
    ambient_light_scale: f32,
    direct_light_scale: f32,
    corona_fade: f32,
    z_near: f32,
    z_far: f32,
    wave_scale: f32,
    smooth_dlights: bool,
    full_bright: bool,
    portals_recursive: bool,
    no_bind_textures: bool,
    show_lines: bool,
    show_normals: bool,
    no_vis: bool,
    lock_pvs: bool,
    mesh_model_lod_bias: f32,
    no_mesh_model: bool,
    no_cull: bool,
    draw_world: bool,
    no_draw: bool,
    game_options: GameOptionsSettings,
    skins: Vec<SkinDefinition>,
    player_setup: PlayerSetupSettings,
    preferred_player_model: Vec<u8>,
    audio_settings: AudioSettings,
    controls_settings: ControlsSettings,
    bindings_open: bool,
    active_slider: Option<ActiveSlider>,
    resolution_dropdown_open: bool,
    resolution_dropdown_scroll: usize,
    res_scrollbar_drag: Option<f32>,
    pause_menu_open: bool,
    quit_confirm_open: bool,
    binding_wait: Option<usize>,
    welcome_open: bool,
    welcome_show_next: bool,
    console_open: bool,
    console_ac_index: Option<usize>,
    player_name_editing: bool,
    taunt_menu_open: bool,
    radio_menu_stage: Option<u8>,
    radio_target_name: String,
    scr_drawfps: bool,
    scr_graph_frametime: bool,
    scr_graph_velocity: bool,
    scr_printspeed: bool,
    scr_centertime: f32,
    frame_time_samples: Vec<f32>,
    velocity_samples: Vec<f32>,
    hud_feed: Vec<(Vec<u8>, f32)>,
    console_input: String,
    chat_prompt: Option<bool>,
    demo_list: Vec<PathBuf>,
    demo_next: Option<usize>,
    console_program: console::ConsoleProgram,
    console_cursor: usize,
    console_ac_dismissed: bool,
    console_lines: Vec<Vec<u8>>,
    console_history: Vec<String>,
    console_history_pos: Option<usize>,
    console_scroll_offset: usize,
    console_notify: Vec<(Vec<u8>, f32)>,
    mouse_vx: f32,
    mouse_vy: f32,
    start_time: Instant,
    menu_pulses: render::MenuPulses,
    last_frame_time: Instant,
    fps_smoothed: f32,
    show_map_info: bool,
    music: MenuMusicPlayer,
    sfx: SfxPlayer,
    active_map: Option<crate::frontend::map_view::LoadedMap>,
    gallery: Option<lab_scenario::Gallery>,
    active_data_layers: Option<crate::engine::custom_maps::DataLayers>,
    restart_source: Option<RestartSource>,
    rotation: Vec<rotation::Level>,
    rotation_index: usize,
    zoom_fov: f32,
    view_size: i32,
    cd_disabled: bool,
    cd_ejected: bool,
    cd_remap: [u8; 100],
    screenshot_pending: bool,
    active_map_textures: Vec<(u32, Vec<u8>, bool)>,
    demo_player: Option<crate::engine::demo::DemoPlayer<std::io::BufReader<std::fs::File>>>,
    demo_playing_name: Option<String>,
    demo_last_snapshot: Option<crate::engine::demo::snapshot::Snapshot>,
    demo_center_print: Option<(Vec<u8>, f64)>,
    demo_impacts: Vec<crate::frontend::map_view::ImpactEffect>,
    demo_impact_time: f64,
    demo_scores: std::collections::BTreeMap<u8, DemoScore>,
    demo_match_flags: u16,
    demo_recorder: Option<(crate::engine::demo::DemoRecorder, Instant)>,
    demo_recording_info: Option<(String, PathBuf)>,
    demo_timedemo: Option<(Instant, u32)>,
    game_session: Option<ActiveGameSession>,
    relative_mouse: bool,
    cam_pos: [f32; 3],
    cam_yaw: f32,
    cam_pitch: f32,
    keys_held: std::collections::HashSet<u32>,
    mouse_look_dragging: bool,
    mouse_left_held: bool,
    force_respawn_delay: f32,
    sv_game_type: String,
    developer_cvar: f32,
    ui_drag: Option<UiDragState>,
    quit_confirm_pos: Option<(f32, f32)>,
    last_mouse_x: f32,
    last_mouse_y: f32,
    gamma_post: GammaPostProcess,
    intro_played: bool,
    custom_maps_dir: Option<String>,
    config_path: Option<PathBuf>,
}

fn auto_size(window: *mut c_void, fallback: (i32, i32)) -> (i32, i32) {
    let (mut w, mut h) = (0, 0);
    if unsafe { SDL_GetWindowSizeInPixels(window, &mut w, &mut h) } && w > 0 && h > 0 {
        auto_game_dimensions(w, h)
    } else {
        fallback
    }
}

fn auto_game_dimensions(w: i32, h: i32) -> (i32, i32) {
    // Keep the fixed-size menu reachable even on small browser viewports.
    let scale = (640.0 / w as f64).max(480.0 / h as f64).max(1.0);
    ((w as f64 * scale).round() as i32, (h as f64 * scale).round() as i32)
}

impl Sdl3Window {
    fn resolution_preference(&self) -> (i32, i32) {
        if self.auto_resolution { (0, 0) } else { (self.width, self.height) }
    }

    pub(super) unsafe fn game_viewport_pixels(&self) -> (i32, i32, i32, i32) {
        let (mut w, mut h, mut pw, mut ph) = (0, 0, 0, 0);
        if unsafe { SDL_GetWindowSize(self.window, &mut w, &mut h) }
            && unsafe { SDL_GetWindowSizeInPixels(self.window, &mut pw, &mut ph) }
            && w > 0 && h > 0 && pw > 0 && ph > 0
        {
            game_viewport((self.width, self.height), (w, h), (pw, ph))
        } else {
            (0, 0, self.width, self.height)
        }
    }

    pub(super) unsafe fn set_game_viewport(&self) {
        let (x, y, width, height) = unsafe { self.game_viewport_pixels() };
        unsafe { glViewport(x, y, width, height) };
    }

    pub(super) unsafe fn window_to_game(&self, x: f32, y: f32) -> (f32, f32) {
        let (mut w, mut h) = (0, 0);
        if unsafe { SDL_GetWindowSize(self.window, &mut w, &mut h) } && w > 0 && h > 0 {
            window_to_game_coords(x, y, (w, h), (self.width, self.height))
        } else {
            (x, y)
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
        let title_c = CString::new(title).map_err(|_| "invalid window title".to_string())?;
        unsafe {
            #[cfg(target_os = "windows")]
            win_sdl3::api()?;
            if !SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO) && !SDL_Init(SDL_INIT_VIDEO) {
                return Err(format!("SDL_Init failed: {}", sdl_error_string()));
            }
            let desktop = query_desktop_resolution(std::ptr::null_mut());
            let auto_resolution = width <= 0 || height <= 0
                || (!fullscreen && desktop.is_some_and(|(w,h)| width > w || height > h));
            let (width, height) = if auto_resolution {
                desktop.unwrap_or((640, 480))
            } else {
                (width.max(512), height.max(384))
            };
            let config_path = native_shine_toml_path();
            let toml_cfg = config_path
                .as_deref()
                .map(load_shine_toml)
                .unwrap_or_default();
            let display_settings = toml_cfg.display;
            let gl_backend_kind =
                crate::frontend::gl_backend::requested_backend_with_setting(display_settings.gl_backend);
            // Request an opaque framebuffer (no destination alpha channel) so textures with
            // zero/partial alpha (e.g. equ/ammobox_shells, cutouts) and subtractive/2x blend
            // passes (decals, detail textures) cannot punch transparent holes through X11/Wayland
            // compositors or the WebGL canvas.
            SDL_GL_SetAttribute(SDL_GL_ALPHA_SIZE, 0);
            SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
            SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, depth_bits.max(16));
            SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, stencil_bits.max(8));
            if gl_backend_kind == crate::frontend::gl_backend::GlBackendKind::Modern {
                #[cfg(target_os = "emscripten")]
                {
                    SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_ES);
                    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
                    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 0);
                }
                #[cfg(not(target_os = "emscripten"))]
                {
                    SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
                    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
                    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
                }
            }
            let mut flags = SDL_WINDOW_OPENGL;
            if auto_resolution {
                flags |= SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY;
                if !fullscreen && !cfg!(target_os = "emscripten") {
                    flags |= SDL_WINDOW_MAXIMIZED;
                }
            }
            if fullscreen {
                flags |= SDL_WINDOW_FULLSCREEN;
            }
            let window = SDL_CreateWindow(title_c.as_ptr(), width, height, flags);
            if window.is_null() {
                let err = sdl_error_string();
                SDL_Quit();
                return Err(format!("SDL_CreateWindow failed: {err}"));
            }
            if fullscreen && !auto_resolution {
                apply_fullscreen_display_mode(window, width, height);
            }
            let (width, height) = if auto_resolution {
                auto_size(window, (width, height))
            } else { (width, height) };
            let available_resolutions = query_available_resolutions(window);
            let gl_context = SDL_GL_CreateContext(window);
            if gl_context.is_null() {
                let err = sdl_error_string();
                SDL_DestroyWindow(window);
                SDL_Quit();
                return Err(format!("SDL_GL_CreateContext failed: {err}"));
            }
            if let Err(err) = crate::frontend::gl_backend::init(gl_backend_kind, |name| {
                SDL_GL_GetProcAddress(name.as_ptr().cast())
            }) {
                SDL_GL_DestroyContext(gl_context);
                SDL_DestroyWindow(window);
                SDL_Quit();
                return Err(format!("gl_backend::init failed: {err}"));
            }
            let advanced_graphics = toml_cfg.advanced_graphics;
            let render_flag = |key: &str, default: bool| -> bool {
                toml_cfg.render_flags.get(key).copied().unwrap_or(default)
            };
            let render_f32 = |key: &str, default: f32, valid: fn(&f32) -> bool| -> f32 {
                toml_cfg
                    .render_floats
                    .get(key)
                    .copied()
                    .filter(valid)
                    .unwrap_or(default)
            };
            let sky_rend_type = render_flag("SkyRendType", true);
            let sky_color = [0.0, 0.0, 0.0];
            let sky_always = render_flag("SkyAlways", false);
            let two_part_fog = render_flag("TwoPartFog", false);
            let no_light_styles_flare = render_flag("NoLightStylesFlare", true);
            // The shipped Shine.ini sets both overbright values to zero. The
            // renderer's bare cvar default of 2 clips gradients in baked lights.
            let lightmap_shift = toml_cfg
                .render_ints
                .get("MapOverbrightBits")
                .copied()
                .unwrap_or(DEFAULT_LIGHTMAP_SHIFT as i32)
                .clamp(0, 15) as u32;
            let ambient_light_scale = render_f32("AmbientLightScale", 0.5, |v| v.is_finite() && *v >= 0.0);
            let direct_light_scale = render_f32("DirectLightScale", 1.0, |v| v.is_finite() && *v >= 0.0);
            let corona_fade = render_f32("CoronaFade", 8.0, |v| v.is_finite() && *v >= 0.0);
            let z_near = 4.0f32;
            let z_far = 8192.0f32;
            let wave_scale = 1.0f32;
            let smooth_dlights = render_flag("SmoothDlights", false);
            let full_bright = render_flag("FullBright", false);
            let portals_recursive = render_flag("PortalsRecursive", false);
            let no_bind_textures = render_flag("NoBindTextures", false);
            let show_lines = render_flag("ShowLines", false);
            let show_normals = render_flag("ShowNormals", false);
            let no_vis = render_flag("NoVis", false);
            let lock_pvs = render_flag("LockPVS", false);
            let mesh_model_lod_bias = 250.0f32;
            let no_mesh_model = render_flag("NoMeshModel", false);
            let no_cull = render_flag("NoCull", false);
            let draw_world = render_flag("DrawWorld", true);
            let no_draw = render_flag("NoDraw", false);
            let detail_distance = DEFAULT_DETAIL_DISTANCE;
            let detail_scale = DEFAULT_DETAIL_SCALE;
            let detail_nums = 2u32;
            let game_options = toml_cfg.game_options;
            let skins = parse_skins_ini(&read_bin_file("skins.ini"));
            let player_setup = toml_cfg.player.clone();
            let preferred_player_model = player_setup.model.clone();
            let controls_settings = toml_cfg.controls;
            if !SDL_GL_SetSwapInterval(i32::from(display_settings.vsync)) {
                crate::frontend::log_line("ShineNative: requested VSync setting is not supported");
            }
            let (mut ww, mut wh, mut pw, mut ph) = (0, 0, 0, 0);
            if SDL_GetWindowSize(window, &mut ww, &mut wh)
                && SDL_GetWindowSizeInPixels(window, &mut pw, &mut ph)
                && ww > 0 && wh > 0 && pw > 0 && ph > 0
            {
                let (vx, vy, vw, vh) = game_viewport((width, height), (ww, wh), (pw, ph));
                glViewport(vx, vy, vw, vh);
            } else {
                glViewport(0, 0, width, height);
            }
            let tex_dir = find_data_subdir("Textures");
            let iface_tex = tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, b"Interface/iface", false));
            let console_logo_tex = tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, b"Interface/logo", false));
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
            let mut simple_item_icons: std::collections::HashMap<&'static str, GlTexture> =
                std::collections::HashMap::new();
            if let Some(d) = tex_dir.as_deref() {
                for &name in crate::frontend::map_view::SIMPLE_ITEM_ICON_NAMES {
                    let path = format!("iweapon/{name}");
                    if let Some(tex) = upload_rgba_texture(d, path.as_bytes(), false) {
                        simple_item_icons.insert(name, tex);
                    }
                }
            }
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
            let window_background = tex_dir.as_deref().zip(effectors_dir.as_deref())
                .and_then(|(textures, effectors)| WindowBackground::load(textures, effectors));
            let data_root = effectors_dir.as_deref().and_then(|d| d.parent());
            let mut fonts = match (tex_dir.as_deref(), sys_dir.as_deref()) {
                (Some(t), Some(s)) => load_all_renderer_fonts(t, s, data_root),
                _ => [None, None, None, None],
            };
            let font = fonts[2].take().or_else(|| fonts[0].clone());
            let welcome_show_next = toml_cfg.welcome_win;
            #[cfg(target_os = "emscripten")]
            let welcome_show_next = {
                unsafe extern "C" { fn shine_web_get_welcome(default_show: i32) -> i32; }
                unsafe { shine_web_get_welcome(i32::from(welcome_show_next)) != 0 }
            };
            let no_cd_arg = std::env::args_os().any(|arg| {
                let s = arg.to_string_lossy();
                s.eq_ignore_ascii_case("-nocdaudio") || s.eq_ignore_ascii_case("-nosound")
            });
            let audio_settings = toml_cfg.audio;
            let music = MenuMusicPlayer::new(
                find_data_subdir("Music"),
                !no_cd_arg,
                audio_settings.effective_music(),
            );
            let sub_menu = load_sub_menu_data(fullscreen, &toml_cfg.language, toml_cfg.custom_maps_dir.as_deref());
            let language = sub_menu.language.clone();
            let intro_played = toml_cfg.intro_played;
            let custom_maps_dir = toml_cfg.custom_maps_dir.clone();
            let layout = load_menu_layout_for_language(height, &language, &sub_menu.localization);
            Ok(Self {
                window,
                gl_context,
                width,
                height,
                available_resolutions,
                auto_resolution,
                sky,
                clouds,
                backdrop,
                window_background,
                desk_logo_3d,
                textures_dir: tex_dir,
                mission_preview: None,
                player_preview_3d: None,
                iface_tex,
                gamma_post: GammaPostProcess::default(),
                console_logo_tex,
                crosshair_tex,
                crosshair_ring_tex,
                weapon_hud_icons,
                simple_item_icons,
                player_portraits,
                font,
                fonts,
                layout,
                sub_menu,
                selected_button: None,
                settings_sub: None,
                display_settings,
                advanced_graphics,
                sky_rend_type,
                sky_color,
                sky_always,
                two_part_fog,
                no_light_styles_flare,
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
                active_slider: None,
                resolution_dropdown_open: false,
                resolution_dropdown_scroll: 0,
                res_scrollbar_drag: None,
                pause_menu_open: false,
                quit_confirm_open: false,
                binding_wait: None,
                welcome_open: welcome_show_next,
                welcome_show_next,
                console_open: false,
                console_ac_index: None,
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
                chat_prompt: None,
                demo_list: Vec::new(),
                demo_next: None,
                console_program: Default::default(),
                console_cursor: 0,
                console_ac_dismissed: false,
                console_lines: vec![
                    b"Shine 2 Native Linux Console".to_vec(),
                    b"Type 'help' for commands.".to_vec(),
                ],
                console_history: Vec::new(),
                console_history_pos: None,
                console_scroll_offset: 0,
                console_notify: Vec::new(),
                mouse_vx: -1.0,
                mouse_vy: -1.0,
                start_time: Instant::now(),
                menu_pulses: Default::default(),
                last_frame_time: Instant::now(),
                fps_smoothed: 0.0,
                show_map_info: false,
                music,
                sfx: {
                    let mut s = SfxPlayer::new(find_data_subdir("Sounds"), audio_settings.effective(audio_settings.effects));
                    s.sound_3d = audio_settings.sound_3d;
                    s.reverse_stereo = audio_settings.reverse_stereo;
                    s.set_language(&language);
                    s
                },
                active_map: None,
                gallery: None,
                active_data_layers: None,
                restart_source: None,
                rotation: Vec::new(),
                rotation_index: 0,
                zoom_fov: 22.0,
                view_size: 100,
                cd_disabled: false,
                cd_ejected: false,
                cd_remap: std::array::from_fn(|i| i as u8),
                screenshot_pending: false,
                active_map_textures: Vec::new(),
                demo_player: None,
                demo_playing_name: None,
                demo_last_snapshot: None,
                demo_center_print: None,
                demo_impacts: Vec::new(),
                demo_impact_time: 0.0,
                demo_scores: Default::default(),
                demo_match_flags: 0,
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
                force_respawn_delay: 0.0,
                sv_game_type: "DM".to_string(),
                developer_cvar: 0.0,
                ui_drag: None,
                quit_confirm_pos: None,
                last_mouse_x: 0.0,
                last_mouse_y: 0.0,
                intro_played,
                custom_maps_dir,
                config_path,
            })
        }
    }

    fn to_shine_config(&self) -> ShineConfig {
        let mut render_flags = std::collections::BTreeMap::new();
        for &(_, key, get, _) in console::BOOL_RENDER_CVARS {
            render_flags.insert(key.to_string(), get(self));
        }
        let mut render_ints = std::collections::BTreeMap::new();
        if self.lightmap_shift != DEFAULT_LIGHTMAP_SHIFT {
            render_ints.insert("MapOverbrightBits".to_string(), self.lightmap_shift as i32);
        }
        let mut render_floats = std::collections::BTreeMap::new();
        if (self.ambient_light_scale - 0.5).abs() > 1e-6 {
            render_floats.insert("AmbientLightScale".to_string(), self.ambient_light_scale);
        }
        if (self.direct_light_scale - 1.0).abs() > 1e-6 {
            render_floats.insert("DirectLightScale".to_string(), self.direct_light_scale);
        }
        if (self.corona_fade - 8.0).abs() > 1e-6 {
            render_floats.insert("CoronaFade".to_string(), self.corona_fade);
        }
        ShineConfig {
            width: self.resolution_preference().0,
            height: self.resolution_preference().1,
            fullscreen: self.sub_menu.fullscreen,
            display: self.display_settings,
            advanced_graphics: self.advanced_graphics,
            game_options: self.game_options,
            audio: self.audio_settings,
            controls: self.controls_settings,
            player: self.player_setup.clone(),
            language: self.sub_menu.language.clone(),
            custom_maps_dir: self.custom_maps_dir.clone(),
            welcome_win: self.welcome_show_next,
            intro_played: self.intro_played,
            render_flags,
            render_floats,
            render_ints,
        }
    }

    pub(super) fn persist_config(&self) -> std::io::Result<()> {
        let path = self
            .config_path
            .clone()
            .or_else(native_shine_toml_path)
            .ok_or_else(|| std::io::Error::other("no user data directory"))?;
        save_shine_toml(&path, &self.to_shine_config())
    }

    fn adv_graphics_layout(&self) -> AdvancedGraphicsLayout {
        AdvancedGraphicsLayout::from_font_and_loc(self.font.as_ref(), &self.sub_menu.localization)
    }

    pub(super) fn active_sub_window_rect(&self, idx: usize) -> (f32, f32, f32, f32) {
        let (px, py, pw, ph) = self.layout.sub_window_rect(
            idx,
            self.settings_sub,
            self.bindings_open,
            self.width as f32,
            self.height as f32,
        );
        if idx == 2 && self.settings_sub == Some(2) {
            let pw = pw.max(self.adv_graphics_layout().panel_w);
            let win = &self.layout.sub_windows[2];
            let px = win.x.min((self.width as f32 - pw - 4.0).max(0.0)).max(0.0);
            (px, py, pw, ph)
        } else {
            (px, py, pw, ph)
        }
    }

    pub(super) fn refresh_player_preview(&mut self) {
        let model = self.player_setup.model.clone();
        let color = self.player_setup.color;
        let matches_cached = self.player_preview_3d.as_ref().is_some_and(|p| {
            p.model_name.eq_ignore_ascii_case(&model) && p.color == color
        });
        if matches_cached {
            return;
        }
        if let Some(old) = self.player_preview_3d.take()
            && let Some(tex) = old.texture
        {
            unsafe { glDeleteTextures(1, &tex.id); }
        }
        let data_dir = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf));
        let eff = find_skin_effector(&self.skins, &model, color);
        self.player_preview_3d = load_player_preview_3d(
            data_dir.as_deref(),
            self.textures_dir.as_deref(),
            &model,
            color,
            eff.as_deref(),
        );
    }

    pub(super) fn active_texture_dirs(&self) -> Vec<PathBuf> {
        if let Some(layers) = self.active_data_layers.as_ref() {
            let dirs = layers.find_relative_dirs_ci(&["Textures"]);
            if !dirs.is_empty() {
                return dirs;
            }
        }
        self.textures_dir.iter().cloned().collect()
    }

    pub(super) fn apply_player_skin(&mut self, model: Vec<u8>, color: i32) {
        self.player_setup.model = model.clone();
        self.player_setup.color = color;
        self.preferred_player_model = model.clone();
        self.persist_player_setup();
        self.refresh_player_preview();
        let tex_dirs = self.active_texture_dirs();
        let layers = self.active_data_layers.clone().or_else(|| {
            find_data_subdir("Maps")
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .map(crate::engine::custom_maps::DataLayers::single)
        });
        if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
            sess.player_model = model.clone();
            let team_game = is_team_game(&sess.task_type);
            if let Some(layers) = layers.as_ref() {
                map.load_local_player_model_with_layers(
                    layers,
                    &model,
                    team_game,
                    team_game.then_some(b"1"),
                    |tex_name| {
                        upload_rgba_texture_from_dirs(
                            &tex_dirs,
                            tex_name,
                            true,
                            TextureUploadOptions {
                                half_resolution: false,
                                generate_mipmaps: false,
                                simple_mipmaps: false,
                                compressed: false,
                            },
                        )
                        .map(|t| t.id)
                    },
                );
            }
        }
    }

    pub(super) fn quit_confirm_rect(&self, w: f32, h: f32) -> (f32, f32, f32, f32) {
        let (qx, qy) = self.quit_confirm_pos.unwrap_or(((w - 440.0) * 0.5, (h - 90.0) * 0.5));
        (qx, qy, 440.0, 90.0)
    }

    pub(super) fn start_menu_music(&mut self) {
        self.play_cd_track(crate::engine::music::FIRST_TRACK, true);
    }

    fn play_cd_track(&mut self, track: u8, looping: bool) {
        if !self.cd_disabled && !self.cd_ejected && let Some(&physical) = self.cd_remap.get(track as usize) {
            self.music.play(physical, looping);
        }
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
                crate::frontend::log_line("ShineNative: could not change mouse capture");
            }
        }
    }

    pub(super) fn exit_to_menu(&mut self) {
        self.chat_prompt = None;
        self.demo_next = None;
        if self.demo_player.is_some() {
            self.sfx.stop_one_shots();
        }
        self.sfx.stop_all_loops();
        let was_in_game = self.active_map.is_some();
        self.active_map = None;
        self.gallery = None;
        self.active_data_layers = None;
        self.restart_source = None;
        self.active_map_textures.clear();
        self.sfx.set_overlay_sounds_dirs(Vec::new());
        self.pause_menu_open = false;
        self.taunt_menu_open = false;
        self.radio_menu_stage = None;
        self.hud_feed.clear();
        self.selected_button = None;
        self.settings_sub = None;
        self.active_slider = None;
        self.resolution_dropdown_open = false;
        self.bindings_open = false;
        self.demo_player = None;
        self.demo_playing_name = None;
        self.demo_last_snapshot = None;
        self.demo_center_print = None;
        self.demo_impacts.clear();
        self.demo_scores.clear();
        self.demo_match_flags = 0;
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
        self.ui_drag = None;
        self.set_relative_mouse(false);
        if was_in_game {
            self.start_menu_music();
        }
    }

    pub(super) fn load_custom_map(&mut self, index: usize, engine_state: &mut EngineFrameState) {
        let Some(pack) = self.sub_menu.custom_maps.get(index).cloned() else {
            return;
        };
        let Some(base_data) = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf)) else {
            let msg = "Data directory not found".to_string();
            self.sub_menu.status_line = msg.clone();
            self.push_console_line(msg);
            return;
        };
        let layers = pack.data_layers(&base_data);
        self.load_map_from_layers(
            &pack.slv_path,
            &pack.map_name,
            layers,
            None,
            Some(&pack),
            None,
            engine_state,
        );
    }

    pub(super) fn load_map(&mut self, map_name: &str, mission_index: Option<usize>, engine_state: &mut EngineFrameState) {
        self.load_level(map_name, mission_index, None, engine_state);
    }

    fn load_level(&mut self, map_name: &str, mission_index: Option<usize>, level: Option<&rotation::Level>, engine_state: &mut EngineFrameState) {
        let Some(maps_dir) = find_data_subdir("Maps") else {
            let msg = "Data/Maps directory not found".to_string();
            self.sub_menu.status_line = msg.clone();
            self.push_console_line(msg);
            return;
        };
        let Some(base_data) = maps_dir.parent().map(Path::to_path_buf) else {
            let msg = "Data directory not found".to_string();
            self.sub_menu.status_line = msg.clone();
            self.push_console_line(msg);
            return;
        };
        if let Some(og_path) = crate::frontend::map_view::find_map_file_ci(&maps_dir, map_name) {
            let layers = crate::engine::custom_maps::DataLayers::single(base_data);
            self.load_map_from_layers(&og_path, map_name, layers, mission_index, None, level, engine_state);
            return;
        }
        if mission_index.is_none()
            && let Some(pack) = self
                .sub_menu
                .custom_maps
                .iter()
                .find(|p| p.matches_query(map_name))
                .cloned()
        {
            let layers = pack.data_layers(&base_data);
            self.load_map_from_layers(
                &pack.slv_path,
                &pack.map_name,
                layers,
                None,
                Some(&pack),
                level,
                engine_state,
            );
            return;
        }
        let msg = format!("Map load failed: map '{map_name}' not found in {}", maps_dir.display());
        self.sub_menu.status_line = msg.clone();
        self.push_console_line(msg);
    }

    fn load_map_from_layers(
        &mut self,
        slv_path: &Path,
        map_name: &str,
        layers: crate::engine::custom_maps::DataLayers,
        mission_index: Option<usize>,
        custom_pack: Option<&crate::engine::custom_maps::CustomMapPack>,
        level: Option<&rotation::Level>,
        engine_state: &mut EngineFrameState,
    ) {
        let tex_dirs = {
            let found = layers.find_relative_dirs_ci(&["Textures"]);
            if found.is_empty() {
                self.textures_dir.iter().cloned().collect()
            } else {
                found
            }
        };
        let overlay_sounds = layers.find_overlay_dirs_ci(&["Sounds"]);
        self.sfx.set_overlay_sounds_dirs(overlay_sounds);
        let world_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.texture_quality_high,
            generate_mipmaps: true,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let sky_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.sky_quality_high,
            generate_mipmaps: false,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let uploaded_textures = std::cell::RefCell::new(Vec::<(u32, Vec<u8>, bool)>::new());
        match crate::frontend::map_view::load_slv_map_with_layers(
            slv_path,
            Some(&layers),
            |tex_name| {
                let tex = upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, world_tex_opts)?;
                uploaded_textures.borrow_mut().push((tex.id, tex_name.to_vec(), false));
                Some(tex.id)
            },
            Some(|tex_name: &[u8]| {
                match try_upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, sky_tex_opts) {
                    Ok(t) => {
                        uploaded_textures.borrow_mut().push((t.id, tex_name.to_vec(), true));
                        Some(t.id)
                    }
                    Err(err) => {
                        let is_optional_up = tex_name.len() >= 3
                            && tex_name[tex_name.len() - 3..].eq_ignore_ascii_case(b"_up")
                            && err.starts_with("texture entry missing:");
                        if !is_optional_up {
                            crate::frontend::log_line(&format!("Shine: texture '{}' load failed: {err}", String::from_utf8_lossy(tex_name)));
                        }
                        None
                    }
                }
            }),
            self.advanced_graphics.world_detail,
            self.lightmap_shift,
        ) {
            Ok(mut loaded) => {
                // Console loads of the campaign Domination maps inherit their
                // limits, but keep the empty roster and no campaign progress.
                let matched_mission = if custom_pack.is_some() {
                    None
                } else {
                    mission_index.and_then(|i| self.sub_menu.missions.get(i)).or_else(|| {
                        if mission_index.is_some() || loaded.dom_points.is_empty() { return None; }
                        self.sub_menu.missions.iter().find(|m| m.task_type.eq_ignore_ascii_case(b"Domination")
                            && m.map.eq_ignore_ascii_case(map_name.as_bytes()))
                    })
                };
                let skill = self.sub_menu.bot_skill.min(3);
                let (mission_title, task_type, score_limit, time_limit_secs, mission_mod_game, bots, briefing_text) = if let Some(level) = level {
                    (loaded.name.clone(), level.mode.clone(), level.limit, level.seconds,
                        level.profile.clone(), level.bots.clone(), None)
                } else if let Some(m) = matched_mission {
                    let title = if m.desc_map.is_empty() {
                        loaded.name.clone()
                    } else {
                        String::from_utf8_lossy(&m.desc_map).into_owned()
                    };
                    let task = String::from_utf8_lossy(&m.task_type).into_owned();
                    let bot_list: Vec<String> = if mission_index.is_none() {
                        Vec::new()
                    } else {
                        mission_bot_roster(m, skill).iter()
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                            .collect()
                    };
                    let briefing = if mission_index.is_some() && !m.description.is_empty() {
                        Some(m.description.clone())
                    } else {
                        None
                    };
                    let tlim = m.time_limit_minutes.map(|mins| mins as f32 * 60.0);
                    (title, task, m.score_limit, tlim, m.mod_game.clone(), bot_list, briefing)
                } else if let Some(pack) = custom_pack {
                    let task = pack.task_type.clone();
                    let team_mode = is_team_game(&task);
                    let skill_num = match skill {
                        0 => 0,
                        1 => 3,
                        2 => 6,
                        _ => 9,
                    };
                    let (bots, slim, tlim) = if pack.has_botmap {
                        let pool = ["Baster", "LR300", "Cat"];
                        let list = if team_mode {
                            vec![
                                format!("{} t=1 s={skill_num} n={}", pool[0], pool[0]),
                                format!("{} t=2 s={skill_num} n={}", pool[1], pool[1]),
                                format!("{} t=2 s={skill_num} n={}", pool[2], pool[2]),
                            ]
                        } else {
                            pool.iter()
                                .map(|b| format!("{b} s={skill_num} n={b}"))
                                .collect()
                        };
                        let limit = match pack.short_mode() {
                            "CTF" => Some(5),
                            "DOM" => Some(100),
                            "TDM" => Some(30),
                            _ => Some(20),
                        };
                        (list, limit, Some(15.0 * 60.0))
                    } else {
                        (Vec::new(), None, None)
                    };
                    (pack.title.clone(), task, slim, tlim, Vec::new(), bots, None)
                } else {
                    (loaded.name.clone(), "Deathmatch".to_string(), None, None, Vec::new(), Vec::new(), None)
                };
                let roster: Vec<_> = bots.iter().filter_map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s.as_bytes())).collect();
                if roster.len() != bots.len() {
                    self.push_console_line("Some mission bot entries could not be parsed".to_string());
                }
                let player_model = self.preferred_player_model.clone();
                let team_game = is_team_game(&task_type);
                if team_game { loaded.select_blue_team_spawn(); }
                loaded.load_local_player_model_with_layers(
                    &layers,
                    &player_model,
                    team_game,
                    team_game.then_some(b"1"),
                    |tex_name| {
                        let tex = upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, world_tex_opts)?;
                        uploaded_textures.borrow_mut().push((tex.id, tex_name.to_vec(), false));
                        Some(tex.id)
                    },
                );
                let warnings = loaded.spawn_bot_previews_with_layers(&layers, &roster, team_game, |tex_name| {
                    let tex = upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, world_tex_opts)?;
                    uploaded_textures.borrow_mut().push((tex.id, tex_name.to_vec(), false));
                    Some(tex.id)
                });
                for warning in warnings { self.push_console_line(warning); }
                let rules_name = if mission_index.is_some() || task_type == "SinglePlayer" {
                    "SingleRules.scr"
                } else if task_type.eq_ignore_ascii_case("CTF") || task_type.eq_ignore_ascii_case("Domination") {
                    "CTFRules.scr"
                } else if is_tdm_task_type(&task_type) {
                    "TeamRules.scr"
                } else {
                    "DMRules.scr"
                };
                let mod_game = if !mission_mod_game.is_empty() {
                    if mission_mod_game.eq_ignore_ascii_case(b"Tactical") {
                        "Tactical"
                    } else {
                        "Arcade"
                    }
                } else if self.sub_menu.active_profile.eq_ignore_ascii_case("Tactical") {
                    "Tactical"
                } else {
                    "Arcade"
                };
                let weapon_rules = layers
                    .find_relative_file_ci(&["Scripts", rules_name])
                    .or_else(|| layers.find_relative_file_ci(&["Scripts", "DMRules.scr"]))
                    .and_then(|p| std::fs::read(p).ok())
                    .map(|bytes| crate::frontend::map_view::parse_weapon_rules_from_script(&bytes, mod_game))
                    .unwrap_or_default();
                let live_gallery = self.demo_player.is_none() && map_name.eq_ignore_ascii_case("EffectLab");
                // The gallery shows Arcade health and the Tactical medipack together.
                if !live_gallery {
                    loaded.apply_mode_pickup_rules(&weapon_rules);
                }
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
                    time_limit_secs,
                    mission_index,
                    briefing_text: briefing_text.clone(),
                    match_result: None,
                    match_end_reason: None,
                    announcement_remaining: 0.0,
                    ctf,
                    team_score_audio: Default::default(),
                    deathmatch_score_audio: Default::default(),
                    bot_skill: skill,
                    feet_pos: feet,
                    velocity: [0.0; 3],
                    on_ground: false,
                    knockback_time: 0.,
                    landing_time: 0.,
                    noclip: false,
                    god: false,
                    notarget: false,
                    fly: false,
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
                    weapon_switch: (self.demo_player.is_none() && briefing_text.is_none())
                        .then_some(WeaponSwitchState::Draw { elapsed: 0.0 }),
                    pending_weapon_switch: None,
                    weapon_hand: 0,
                    v_gun_offset: [0.0; 3],
                    tactical_bleed: [0; 4],
                    tactical_bleed_accum: 0.0,
                    body_group_damage: [0.0; 8],
                    body_group_levels: [0; 8],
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
                    last_pickup_hud: None,
                    zoom: session::ViewZoom::default(),
                    match_elapsed: 0.0,
                    third_person: false,
                    bob_cycle: 0.0,
                    bob_xy_speed: 0.0,
                    view_origin_spring: ViewOriginSpring::default(),
                    view_origin_spring_offset: [0.0; 3],
                    death_cam: None,
                    respawn_input_locked: false,
                    death_gibbed: false,
                    death_raw_health: 0,
                    hurt_cooldown: 0.0,
                    teleport_cooldown: 0.0,
                    jumppad_cooldown: 0.0,
                    player_model,
                    water_level: 0,
                    underwater_sound_timer: 0.0,
                    air_deadline: 20.0,
                    liquid_pain_until: 0.0,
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
                self.gallery = live_gallery
                    .then(|| lab_scenario::Gallery::load(&mut loaded, &layers, |name| {
                        let tex = upload_rgba_texture_from_dirs(&tex_dirs, name, true, world_tex_opts)?;
                        uploaded_textures.borrow_mut().push((tex.id, name.to_vec(), false));
                        Some(tex.id)
                    }));
                self.active_map_textures = uploaded_textures.into_inner();
                // Briefings defer the spawn until dismissal. Demo snapshots
                // supply their own spawn events, including the initial one.
                if self.demo_player.is_none() && briefing_text.is_none() {
                    loaded.spawn_player_burst(feet);
                }
                self.restart_source = self.demo_player.is_none().then(|| RestartSource {
                    level: level.cloned(),
                    path: slv_path.to_owned(),
                    name: map_name.to_owned(),
                    pack: custom_pack.cloned(),
                });
                loaded.sv_game_type = self.sv_game_type.clone();
                loaded.developer_cvar = self.developer_cvar;
                self.active_data_layers = Some(layers);
                self.active_map = Some(loaded);
                self.sfx.play("misc/spawn.wav");
                if briefing_text.is_none() {
                    self.sfx.play_variant(&["coment/fight.wav", "coment/start.wav", "coment/gamebegin.wav"]);
                }
                self.set_relative_mouse(true);
                if find_data_subdir("Music").is_some_and(|d| crate::engine::music::track_path_in_dir(&d, 3).is_some_and(|p| p.is_file())) {
                    self.play_cd_track(3, true);
                }
            }
            Err(err) => {
                let msg = format!("Map load failed: {err}");
                self.sub_menu.status_line = msg.clone();
                self.push_console_line(msg);
            }
        }
    }

    pub(super) fn reload_active_map_textures(&mut self, world: bool, sky: bool) {
        let tex_dirs = self.active_texture_dirs();
        if tex_dirs.is_empty() || self.active_map.is_none() || self.active_map_textures.is_empty() {
            return;
        }
        let world_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.texture_quality_high,
            generate_mipmaps: true,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let sky_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.sky_quality_high,
            generate_mipmaps: false,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        for &(id, ref name, is_sky) in &self.active_map_textures {
            if (is_sky && !sky) || (!is_sky && !world) {
                continue;
            }
            let opts = if is_sky { sky_tex_opts } else { world_tex_opts };
            if let Err(err) = reupload_rgba_texture_from_dirs(id, &tex_dirs, name, true, opts) {
                crate::frontend::log_line(&format!(
                    "Shine: texture '{}' reload failed: {err}",
                    String::from_utf8_lossy(name)
                ));
            }
        }
        if let Some(map) = &self.active_map {
            map.set_texture_filter_options(
                self.display_settings.linear_filter,
                self.advanced_graphics.mip_mapping,
                self.advanced_graphics.trilinear_filter,
                self.advanced_graphics.anisotropic_filtering,
            );
        }
    }

    pub(super) fn start_demo(&mut self, path: &Path) -> bool {
        let result = std::fs::File::open(path)
            .and_then(|file| crate::engine::demo::DemoPlayer::new(std::io::BufReader::new(file)));
        match result {
            Ok(player) => {
                self.exit_to_menu();
                self.demo_player = Some(player);
                self.demo_playing_name = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_string());
                self.console_open = false;
                self.push_console_line(format!("Playing demo: {}", path.display()));
                true
            }
            Err(error) => {
                let message = format!("Cannot play demo: {error}");
                self.sub_menu.status_line = message.clone();
                self.push_console_line(message);
                false
            }
        }
    }

    fn demo_standings(&self) -> Vec<&DemoScore> {
        let mut rows: Vec<_> = self.demo_scores.values().filter(|r| !r.name.is_empty()).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.score));
        rows
    }

    fn apply_demo_impacts(&mut self, snap: &crate::engine::demo::snapshot::Snapshot) {
        use crate::engine::demo::impact::{Kind, impacts};
        use crate::frontend::map_view::{ImpactEffect, SurfaceMarkKind as Mark};
        let (Some(map), Some(player)) = (&self.active_map, &self.demo_player) else { return };
        let time = f64::from(snap.server_time);
        if self.demo_last_snapshot.is_none() {
            self.demo_impact_time = time;
            // ClientInstallInitialSnapshot -> ClientResetLocalPlayerSnapshotObject
            // -> ClientResetObjectAnimationAndEffects (1000e060/1000fc30/1000fc60).
            let origin = snap.player.pose().origin;
            if origin.iter().all(|v| v.is_finite()) {
                map.spawn_player_burst(origin);
            }
        }
        let now = player.presentation_time(snap);
        let age = (now - time).max(0.0) as f32;
        let spawn = (player.scene_time(snap) - age).max(0.0);
        if age < 0.35 {
            for pos in crate::engine::demo::impact::player_spawns(self.demo_last_snapshot.as_ref(), snap) {
                map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::PlayerSpawn, pos, None, spawn);
            }
        }
        let oil = |i| player.model_name(i).is_some_and(|name|
            name.get(..13).is_some_and(|prefix| prefix.eq_ignore_ascii_case("players/lr300")));
        for hit in impacts(self.demo_last_snapshot.as_ref(), snap, oil) {
            let (mark, radius, weapon) = match hit.kind {
                Kind::Bullet => {
                    if age < 0.1 && self.advanced_graphics.particles && map.can_spawn_demo_sparks() {
                        map.spawn_bullet_sparks(hit.incident, hit.origin, hit.normal, spawn);
                    }
                    (Some(Mark::Bullet), 8.0, None)
                }
                Kind::Grenade => (Some(Mark::Burn), 30.0, Some(3)),
                Kind::Rocket => (Some(Mark::Burn), 50.0, Some(5)),
                Kind::Blaster => (Some(Mark::HyperBlaster), 16.0, Some(6)),
                Kind::SonicCloud => {
                    map.spawn_sonic_cloud(hit.origin, 3.0 - age);
                    continue;
                }
                Kind::SonicBurst => {
                    if age < 1.0 {
                        map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::ShockWave,
                            hit.origin, None, spawn);
                    }
                    continue;
                }
                Kind::Gibs { oil } if self.game_options.show_blood && self.game_options.gibs => {
                    if age < 0.15 {
                        map.spawn_player_gibs_ex(hit.origin, oil);
                    }
                    continue;
                }
                Kind::Flow { oil } if self.game_options.show_blood => {
                    (Some(if oil { Mark::OilFlow } else { Mark::BloodFlow }), 4.0, None)
                }
                Kind::Splatter { oil } if self.game_options.show_blood => {
                    let size = 10 + (snap.sequence ^ hit.origin[0].to_bits()) % 20;
                    (Some(if oil { Mark::Oil } else { Mark::Blood }), size as f32, None)
                }
                Kind::Spray { .. } if self.game_options.show_blood => (None, 20.0, None),
                _ => continue,
            };
            if self.game_options.bullet_marks && let Some(kind) = mark {
                map.project_surface_mark_at(hit.origin, hit.normal, radius, kind, [1.0; 4], spawn);
            }
            if weapon.is_none() && mark.is_some() { continue; }
            let duration = if weapon.is_some() { 0.45 } else { 1.0 };
            if age >= duration || self.demo_impacts.len() >= 128 { continue; }
            self.demo_impacts.push(ImpactEffect {
                sprite: Default::default(),
                pos: hit.origin, beam_start: None, color: [0.988235; 3],
                // update_demo ages the entire batch from the previous presentation.
                ttl: duration + (time - self.demo_impact_time) as f32,
                size: radius, weapon_idx: weapon,
                oil: matches!(hit.kind, Kind::Spray { oil: true }),
                blood: matches!(hit.kind, Kind::Spray { oil: false }),
            });
        }
    }

    pub(super) fn update_demo(&mut self, dt: f32, engine_state: &mut EngineFrameState) {
        use crate::engine::demo::PlaybackEvent;
        let Some(player) = self.demo_player.as_mut() else { return };
        #[cfg(test)]
        let capture_time = demo_capture::TIME.get();
        #[cfg(test)]
        if let Some(time) = capture_time { player.set_capture_time(time); }
        let result = match self.demo_timedemo {
            #[cfg(test)]
            _ if capture_time.is_some() => player.advance(0.0),
            Some((_, frames)) => player.advance_timedemo(frames),
            None => player.advance(dt as f64),
        };
        let (events, finished) = match result {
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
        let mut received_snapshot = false;
        for event in events {
            match event {
                PlaybackEvent::Map(name) => {
                    self.demo_last_snapshot = None;
                    self.demo_center_print = None;
                    self.demo_impacts.clear();
                    self.demo_scores.clear();
                    self.demo_match_flags = 0;
                    received_snapshot = false;
                    // Recorded paths are never used as filesystem paths.
                    let name = name.rsplit(['/', '\\']).next().unwrap_or("");
                    self.load_map(name, None, engine_state);
                    if let Some(map) = self.active_map.as_mut() {
                        // Hide static map previews; recorded entities come from snapshots.
                        map.bots.clear();
                        map.pickups.clear();
                        if self.demo_player.as_ref().is_some_and(|p| p.has_effect_table()) {
                            map.prepare_demo_sprays();
                        }
                    }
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
                    received_snapshot = true;
                    self.apply_demo_impacts(&snapshot);
                    self.demo_last_snapshot = Some(snapshot);
                }
                PlaybackEvent::Sound { name, volume } => {
                    if let Some(path) = demo_sound_path(&name) {
                        self.sfx.play_with_gain(&path, f32::from(volume) / 255.0);
                    }
                }
                PlaybackEvent::PlayerName { index, name } => {
                    if name.is_empty() || name.eq_ignore_ascii_case(b"unconnected") {
                        self.demo_scores.remove(&index);
                    } else {
                        self.demo_scores.entry(index).or_default().name = name;
                    }
                }
                PlaybackEvent::PlayerTime { index, time } => {
                    if time.is_finite() {
                        self.demo_scores.entry(index).or_default().start_time = time;
                    }
                }
                PlaybackEvent::MatchFlags(flags) => self.demo_match_flags = flags,
                PlaybackEvent::PlayerScore { index, score, ping, client } => {
                    let row = self.demo_scores.entry(index).or_default();
                    row.client = Some(client);
                    row.score = score;
                    row.ping_ms = (ping * 1000.0) as i32;
                }
                PlaybackEvent::PlayerTeam { index, team, client } => {
                    let row = self.demo_scores.entry(index).or_default();
                    row.team = team;
                    row.client = Some(client);
                }
                PlaybackEvent::Text(text) => {
                    let expanded = self.sub_menu.localization.demo_text(&text);
                    for line in expanded.split(|&b| b == b'\n') {
                        if !line.trim_ascii().is_empty() {
                            self.push_console_line(line.trim_ascii().to_vec());
                        }
                    }
                }
                PlaybackEvent::CenterPrint { text, duration } => {
                    let duration = duration.unwrap_or(self.scr_centertime);
                    let start = self.demo_last_snapshot.as_ref().map_or_else(
                        || self.demo_player.as_ref().and_then(|p| p.clock()).unwrap_or_default(),
                        |s| f64::from(s.server_time),
                    );
                    self.demo_center_print = (!text.is_empty() && duration.is_finite() && duration > 0.0)
                        .then_some((text, start + f64::from(duration)));
                }
            }
        }
        // A stop record can arrive with the last snapshot, even in a one-frame demo.
        // Leave that pose visible for clear_and_swap before returning to the menu.
        if finished && !received_snapshot {
            let timedemo_stats = self.demo_timedemo.take();
            let next = self.demo_next;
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
                if let Some(index) = next {
                    self.play_list_entry(index);
                }
            }
            return;
        }
        if let (Some(player), Some(last)) = (self.demo_player.as_ref(), self.demo_last_snapshot.as_ref()) {
            let now = player.presentation_time(last);
            if self.demo_center_print.as_ref().is_some_and(|(_, until)| now >= *until) {
                self.demo_center_print = None;
            }
            let elapsed = (now - self.demo_impact_time).max(0.0) as f32;
            self.demo_impact_time = now;
            self.demo_impacts.retain_mut(|impact| {
                impact.ttl -= elapsed;
                impact.ttl > 0.0
            });
            if let Some((start, frames)) = self.demo_timedemo.as_mut() {
                if *frames == 0 {
                    *start = Instant::now();
                }
                *frames += 1;
            }
            let frame = player.frame(last);
            if let Some(map) = self.active_map.as_ref() {
                map.update_demo_sprays(last.objects.values().filter_map(|obj| {
                    // ClientUpdateAndQueueSnapshotObject (1000ec40) skips RF_NODRAW.
                    if obj.entity_type() != 9 || obj.render_fx() & 0x80000 != 0 { return None; }
                    let index = obj.effector_index();
                    let name = player.effect_name(index)?;
                    let (origin, yaw) = frame.entity_pose(obj);
                    Some((obj.number, obj.spawn_count(), index, name, origin, yaw))
                }));
            }
            let (origin, view_angles) = frame.camera();
            if origin.iter().chain(view_angles.iter()).all(|v| v.is_finite()) {
                self.cam_pos = origin;
                self.cam_yaw = view_angles[1] - 90.0;
                self.cam_pitch = view_angles[0];
            }
            let tex_dirs = self.active_texture_dirs();
            let layers = self.active_data_layers.clone().or_else(|| {
                find_data_subdir("Textures")
                    .as_deref()
                    .and_then(|d| d.parent())
                    .map(|p| crate::engine::custom_maps::DataLayers::single(p.to_path_buf()))
            });
            if let Some(map) = self.active_map.as_mut() {
                let tex_opts = TextureUploadOptions {
                    half_resolution: !self.advanced_graphics.texture_quality_high,
                    generate_mipmaps: true,
                    simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
                    compressed: self.advanced_graphics.compressed_textures,
                };
                let local_ent = last.player.client_entity_index();
                let mut previous = std::mem::take(&mut map.demo_entities);
                let time = player.presentation_time(last) as f32;
                map.demo_entities.reserve(previous.len());
                for (&num, obj) in &last.objects {
                    if num == local_ent {
                        continue;
                    }
                    let Some(model_name) = player.model_name(obj.model_index()) else { continue };
                    if let Some(inline) = model_name.strip_prefix('*') {
                        if let Ok(model) = inline.parse::<usize>()
                            && let Some((translation, angles)) = frame.brush_pose(obj, time)
                        {
                            map.apply_demo_brush(model, translation, angles);
                        }
                        continue;
                    }
                    let (origin, yaw) = frame.entity_pose(obj);
                    if !yaw.is_finite() || !origin.iter().all(|v| v.is_finite()) {
                        continue;
                    }
                    if model_name.is_empty()
                        || model_name.to_ascii_lowercase().ends_with(".slv")
                    {
                        continue;
                    }
                    if !map.has_demo_smd_model(model_name)
                        && let Some(l) = layers.as_ref()
                    {
                        let prev_nomip = map.no_mipmaps_textures().len();
                        map.load_demo_smd_model_with_layers(l, model_name, |tex_name| {
                            upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, tex_opts)
                                .map(|t| t.id)
                        });
                        let mag_filter = if self.display_settings.linear_filter || self.advanced_graphics.trilinear_filter {
                            GL_LINEAR
                        } else {
                            GL_NEAREST
                        };
                        for &tex_id in &map.no_mipmaps_textures()[prev_nomip..] {
                            unsafe {
                                glBindTexture(GL_TEXTURE_2D, tex_id);
                                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, mag_filter);
                            }
                        }
                    }
                    map.demo_entities.push(crate::frontend::map_view::DemoRenderEntity::from_snapshot(
                        obj, model_name, origin, yaw, time, player.actor_shot(num),
                        player.actor_death(num, time), &mut previous,
                    ));
                }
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
            if let Some(bg) = &self.window_background {
                glDeleteTextures(1, &bg.texture.id);
            }
            if let Some(tex) = self.mission_preview {
                glDeleteTextures(1, &tex.id);
            }
            if let Some(preview) = &self.player_preview_3d
                && let Some(tex) = preview.texture
            {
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
            self.gamma_post.destroy();
            crate::frontend::gl_backend::shutdown();
            self.music.stop();
            self.sfx.shutdown();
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
fn find_file_case_insensitive(dir: &Path, filename: &str) -> Option<PathBuf> {
    let direct = dir.join(filename);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().eq_ignore_ascii_case(filename) && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

pub(crate) fn resolve_video_path_in_dir(dir: &Path, filename: &str) -> Option<PathBuf> {
    let path = Path::new(filename);
    let is_webm = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("webm"));
    if !is_webm {
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let webm_name = format!("{stem}.webm");
            if let Some(found) = find_file_case_insensitive(dir, &webm_name) {
                return Some(found);
            }
        }
    }
    find_file_case_insensitive(dir, filename)
}

pub(super) fn resolve_video_path(filename: &str) -> Option<PathBuf> {
    let dir = find_data_subdir("Video")?;
    resolve_video_path_in_dir(&dir, filename)
}

impl Sdl3Window {
    /// Plays a WebM (AV1+Opus, preferred) or AVI movie file fullscreen (aspect-preserved),
    /// returning `Ok(false)` if the user closed the window or `Ok(true)` when finished or
    /// skipped via `ESC`.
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
        #[cfg(all(unix, not(target_os = "emscripten")))]
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("webm")) {
            return self.play_webm_movie(&path);
        }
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
                crate::frontend::gl_backend::flush_frame();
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

    #[cfg(all(unix, not(target_os = "emscripten")))]
    fn play_webm_movie(&self, path: &Path) -> Result<bool, String> {
        let mut movie = crate::engine::webm::native::WebmMovie::open(path)?;
        let vw = movie.width as i32;
        let vh = movie.height as i32;

        let mut tex_id: u32 = 0;
        unsafe {
            glGenTextures(1, &mut tex_id);
            glBindTexture(GL_TEXTURE_2D, tex_id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        }

        let audio_stream = if !movie.audio_pcm_bytes.is_empty() {
            let spec = SdlAudioSpec {
                format: SDL_AUDIO_S16,
                channels: i32::from(movie.audio_channels),
                freq: movie.audio_sample_rate as i32,
            };
            unsafe {
                let stream = SDL_OpenAudioDeviceStream(
                    SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
                    &spec,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
                if !stream.is_null() {
                    for chunk in movie.audio_pcm_bytes.chunks(1024 * 1024) {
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
        let mut keep_running = true;
        let mut have_frame = movie.decode_next_frame()?;
        let mut uploaded_pts = u64::MAX;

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
            if !keep_running || !have_frame {
                break;
            }

            let elapsed_ns = start.elapsed().as_nanos() as u64;
            while have_frame && movie.frame_pts_ns + 20_000_000 < elapsed_ns {
                have_frame = movie.decode_next_frame()?;
            }
            if !have_frame {
                break;
            }
            if movie.frame_pts_ns <= elapsed_ns && movie.frame_pts_ns != uploaded_pts {
                uploaded_pts = movie.frame_pts_ns;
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
                        movie.rgba.as_ptr().cast(),
                    );
                }
            }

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
                crate::frontend::gl_backend::flush_frame();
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
    let toml_cfg = native_shine_toml_path()
        .as_deref()
        .map(load_shine_toml)
        .unwrap_or_default();
    let req_w = toml_cfg.width;
    let req_h = toml_cfg.height;
    let req_fs = toml_cfg.fullscreen;
    let mut window = Sdl3Window::open(title, req_w, req_h, req_fs, 16, 4)?;
    engine_state.display_mode.width = window.width;
    engine_state.display_mode.height = window.height;
    engine_state.display_mode.fullscreen = req_fs;
    if !window.intro_played && !intro_movies.is_empty() {
        for &cmd in intro_movies {
            match window.play_avi_movie(cmd) {
                Ok(true) => {}
                Ok(false) => return Ok(0),
                Err(err) => crate::frontend::log_line(&format!("Shine: intro movie `{cmd}` skipped: {err}")),
            }
        }
        window.intro_played = true;
    }
    if let Err(err) = window.persist_config() {
        crate::frontend::log_line(&format!("ShineNative: failed to write Shine.toml: {err}"));
    }
    window.start_menu_music();
    crate::frontend::log_line(&format!(
        "Shine: opened SDL3 OpenGL window ({}x{}, fullscreen={}); press Esc or close window to exit",
        engine_state.display_mode.width,
        engine_state.display_mode.height,
        engine_state.display_mode.fullscreen,
    ));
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
pub(super) struct BrowserMovie;

#[cfg(target_os = "emscripten")]
impl BrowserMovie {
    pub(super) fn open(filename: &str) -> Result<Self, String> {
        unsafe extern "C" {
            fn shine_web_video_open(path: *const std::ffi::c_char) -> c_int;
        }
        let path = resolve_video_path(filename).ok_or_else(|| format!("video file not found: {filename}"))?;
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("webm")) {
            return Err(format!("AVI is disabled in WASM build; expected .webm for `{filename}`"));
        }
        let c_path = std::ffi::CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| "invalid video path".to_string())?;
        let ok = unsafe { shine_web_video_open(c_path.as_ptr()) };
        if ok == 0 {
            return Err(format!("failed to start WebM playback for `{}`", path.display()));
        }
        Ok(Self)
    }

    pub(super) fn frame(&mut self, _window: &Sdl3Window) -> Result<bool, String> {
        unsafe extern "C" {
            fn shine_web_video_poll() -> c_int;
        }
        Ok(unsafe { shine_web_video_poll() } != 0)
    }
}

#[cfg(target_os = "emscripten")]
impl Drop for BrowserMovie {
    fn drop(&mut self) {
        unsafe extern "C" {
            fn shine_web_video_close();
        }
        unsafe { shine_web_video_close() };
    }
}

/// Browser prototype: own all state across animation frames rather than
/// keeping a native blocking loop on the browser's main thread.
#[cfg(target_os = "emscripten")]
pub fn run_browser_window() -> Result<(), String> {
    use crate::engine::runtime::{
        ClientFrameState, FrameTimer, InputEventQueue, MciPlaybackState, ServerFrameState,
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
                    Err(err) => crate::frontend::log_line(&format!("Shine: intro movie `{name}` skipped: {err}")),
                }
            }
            if let Some(movie) = state.movie.as_mut() {
                match movie.frame(&state.window) {
                    Ok(true) => {}
                    Ok(false) => state.movie = None,
                    Err(err) => {
                        crate::frontend::log_line(&format!("Shine: intro movie playback failed: {err}"));
                        state.movie = None;
                    }
                }
            }
            if state.movie.is_none() && state.next_movie == 2 {
                // Intro playback consumes SDL resize events before normal polling starts.
                let size = auto_size(state.window.window, (state.window.width, state.window.height));
                state.window.update_dimensions(size, &mut state.engine);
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
    let mut window = Sdl3Window::open("Shine 2", 0, 0, false, 24, 8)?;
    let (width, height) = (window.width, window.height);
    window.clear_and_swap();
    let state = Box::new(BrowserState {
        window,
        engine: EngineFrameState {
            timer: FrameTimer::new(),
            input_queue: InputEventQueue::default(),
            command_buffer: Vec::new(),
            display_mode: VideoDisplayModeState { width, height, ..Default::default() },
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

#[cfg(not(target_os = "emscripten"))]
pub use crate::frontend::gl_backend::GlBackendKind;

#[cfg(not(target_os = "emscripten"))]
pub struct RenderSnapshotShot {
    pub gun_offset: [f32; 3],
    pub projection_aspect: Option<f32>,
    pub material_time: Option<f32>,
    pub vfov: f32,
    pub name: String,
    pub pos: [f32; 3],
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub time_sec: f32,
}

#[cfg(not(target_os = "emscripten"))]
pub struct RenderSnapshotConfig {
    /// Empty saves every shot. Filtering affects readback only, never simulation.
    pub save_shots: std::collections::HashSet<String>,
    pub replay_frames: bool,
    pub spawn_draw: bool,
    pub mirror_player: Option<(String, i32)>,
    pub sonic_at: Option<[f32; 3]>,
    pub lab_scenario: Option<String>,
    pub lab_trace: Option<PathBuf>,
    pub lab_spray_rng: Option<(String, Vec<u32>)>,
    pub lab_spray_draws: Option<(String, Vec<u32>)>,
    pub data_dir: PathBuf,
    pub custom_maps_dirs: Vec<PathBuf>,
    pub map_name: String,
    pub backend: crate::frontend::gl_backend::GlBackendKind,
    pub width: i32,
    pub height: i32,
    pub out_dir: PathBuf,
    pub shots: Vec<RenderSnapshotShot>,
    pub portals: bool,
    pub portals_recursive: bool,
    pub detail_textures: bool,
    pub show_fog: bool,
    pub coronas: bool,
    pub sky_texture: bool,
    pub lightmaps: bool,
    pub mip_mapping: bool,
    pub sky_quality_high: bool,
    pub bump_mapping: bool,
    pub enhanced_shadows: bool,
    pub show_weapon: bool,
    pub gamma: f32,
}

/// Renders one or more deterministic camera snapshots of a map using the requested
/// OpenGL backend (`Legacy` GL 1.1 or `Modern` GL 3.3 Core / WebGL 2.0 shim), saving
/// RGBA PNGs and asserting zero GL errors. Used for automated Legacy vs Modern/WebGL
/// visual parity testing.
#[cfg(not(target_os = "emscripten"))]
pub fn render_parity_snapshots(cfg: RenderSnapshotConfig) -> Result<(), String> {
    let width = cfg.width.max(64);
    let height = cfg.height.max(64);
    std::fs::create_dir_all(&cfg.out_dir)
        .map_err(|e| format!("failed to create {}: {e}", cfg.out_dir.display()))?;

    let title_c = CString::new("ShineNative Parity Snapshot").unwrap();
    unsafe {
        #[cfg(target_os = "windows")]
        win_sdl3::api()?;
        if !SDL_Init(SDL_INIT_VIDEO) {
            return Err(format!("SDL_Init failed: {}", sdl_error_string()));
        }
        SDL_GL_SetAttribute(SDL_GL_ALPHA_SIZE, 0);
        SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
        SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, 24);
        SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, 8);
        if cfg.backend == crate::frontend::gl_backend::GlBackendKind::Modern {
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
        }
        let window = SDL_CreateWindow(title_c.as_ptr(), width, height, SDL_WINDOW_OPENGL);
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
        if let Err(err) = crate::frontend::gl_backend::init(cfg.backend, |name| {
            SDL_GL_GetProcAddress(name.as_ptr().cast())
        }) {
            SDL_GL_DestroyContext(gl_context);
            SDL_DestroyWindow(window);
            SDL_Quit();
            return Err(format!("gl_backend::init failed: {err}"));
        }

        let result = (|| -> Result<(), String> {
            let maps_dir = cfg.data_dir.join("Maps");
            let (slv_path, layers) = if let Some(og_path) = crate::frontend::map_view::find_map_file_ci(&maps_dir, &cfg.map_name) {
                (og_path, crate::engine::custom_maps::DataLayers::single(cfg.data_dir.clone()))
            } else {
                let roots = if cfg.custom_maps_dirs.is_empty() {
                    crate::engine::custom_maps::discover_custom_map_roots(Some(&cfg.data_dir), None)
                } else {
                    cfg.custom_maps_dirs.clone()
                };
                let packs = crate::engine::custom_maps::discover_custom_maps(&roots);
                let pack = packs
                    .iter()
                    .find(|p| p.matches_query(&cfg.map_name))
                    .ok_or_else(|| format!("map '{}' not found in {} or custom maps", cfg.map_name, maps_dir.display()))?;
                (pack.slv_path.clone(), pack.data_layers(&cfg.data_dir))
            };
            let tex_dirs = {
                let found = layers.find_relative_dirs_ci(&["Textures"]);
                if found.is_empty() {
                    vec![cfg.data_dir.join("Textures")]
                } else {
                    found
                }
            };
            let upload_opts = TextureUploadOptions {
                half_resolution: false,
                generate_mipmaps: cfg.mip_mapping,
                simple_mipmaps: false,
                compressed: false,
            };
            let sky_opts = TextureUploadOptions {
                half_resolution: !cfg.sky_quality_high,
                generate_mipmaps: false,
                simple_mipmaps: false,
                compressed: false,
            };
            let mut map = crate::frontend::map_view::load_slv_map_with_layers(
                &slv_path,
                Some(&layers),
                |name| upload_rgba_texture_from_dirs(&tex_dirs, name, true, upload_opts).map(|t| t.id),
                Some(|name: &[u8]| {
                    upload_rgba_texture_from_dirs(&tex_dirs, name, true, sky_opts).map(|t| t.id)
                }),
                0,
                DEFAULT_LIGHTMAP_SHIFT,
            )?;
            if let Some((model, color)) = &cfg.mirror_player {
                let skins = player_skin_texture_candidates(model.as_bytes(), *color, None);
                if !map.load_local_player_model_with_layers(&layers, model.as_bytes(), false, None, |name| {
                    skins.iter().map(|s| s.as_bytes()).chain([name]).find_map(|tex|
                        upload_rgba_texture_from_dirs(&tex_dirs, tex, true, upload_opts).map(|t| t.id))
                }) {
                    return Err(format!("Could not load mirror player {model}"));
                }
            }
            map.set_texture_filter_options(true, cfg.mip_mapping, false, false);

            // Drain any benign startup query errors before rendering shots.
            while crate::frontend::gl_backend::glGetError() != 0 {}

            let mut gamma_post = GammaPostProcess::default();
            let mut cur_proc_time = 0.0f32;
            let mut rgba_buf = vec![0u8; (width as usize) * (height as usize) * 4];
            let mut flipped = vec![0u8; rgba_buf.len()];
            let row_bytes = (width as usize) * 4;

            let mut burst_pending = cfg.sonic_at;
            if cfg.replay_frames {
                map.prime_spawn_alpha();
            }
            if let Some(pos) = cfg.sonic_at {
                map.spawn_sonic_cloud(pos, 3.0);
            }
            let mut lab_driver = cfg
                .lab_scenario
                .as_deref()
                .map(|spec| lab_scenario::LabScenarioDriver::new(spec, cfg.lab_trace.as_deref()))
                .transpose()?;
            if let Some(driver) = lab_driver.as_mut() {
                driver.prepare_map(&mut map, &layers, |name| {
                    upload_rgba_texture_from_dirs(&tex_dirs, name, true, upload_opts).map(|t| t.id)
                });
            }
            for (shot_idx, shot) in cfg.shots.iter().enumerate() {
                if let Some((name, draws)) = &cfg.lab_spray_draws {
                    map.set_spray_replay_draws(name.as_bytes(), *draws.get(shot_idx).ok_or("missing spray draw count")?);
                }
                if let Some((name, seeds)) = &cfg.lab_spray_rng {
                    map.set_spray_replay_seed(name.as_bytes(), *seeds.get(shot_idx).ok_or("missing spray seed")?);
                }
                if shot.time_sec >= 0.1 && let Some(pos) = burst_pending.take() {
                    map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::ShockWave, pos, None, 0.1);
                }
                let (lab_projectiles, lab_impacts) = lab_driver
                    .as_mut()
                    .map(|d| d.step(&mut map, shot_idx, shot.time_sec, cfg.replay_frames))
                    .unwrap_or_default();
                // Sparse gallery shots need warmup. A complete live trace already
                // includes every presented frame, including the first after load.
                if !cfg.replay_frames && shot.time_sec > cur_proc_time {
                    let mut t = cur_proc_time + 0.04;
                    while t < shot.time_sec - 1e-4 {
                        map.advance_procedural_textures(t);
                        t += 0.04;
                    }
                }
                if cfg.replay_frames && shot_idx == 0 && cfg.spawn_draw {
                    map.begin_live_procedures();
                }
                map.advance_procedural_textures(shot.time_sec);
                cur_proc_time = cur_proc_time.max(shot.time_sec);

                let vp = (0, 0, width, height);
                let (mut ww, mut wh, mut pw, mut ph) = (0, 0, 0, 0);
            if SDL_GetWindowSize(window, &mut ww, &mut wh)
                && SDL_GetWindowSizeInPixels(window, &mut pw, &mut ph)
                && ww > 0 && wh > 0 && pw > 0 && ph > 0
            {
                let (vx, vy, vw, vh) = game_viewport((width, height), (ww, wh), (pw, ph));
                glViewport(vx, vy, vw, vh);
            } else {
                glViewport(0, 0, width, height);
            }
                let use_gamma = (cfg.gamma - 1.0).abs() > 1e-3;
                let gamma_fbo_active = use_gamma && gamma_post.begin_scene(vp);

                let opts = crate::frontend::map_view::RenderOptions {
                    local_player_aim_pitch: shot.pitch_deg,
                    mirror_player: cfg.mirror_player.as_ref().map(|_| {
                        if let Some(pose) = lab_driver.as_ref().and_then(|d| d.mirror_pose(&map, shot_idx)) {
                            return pose;
                        }
                        // Live shots record the bobbing eye, not the standing origin.
                        // Estimate the latter from the floor for stationary DM starts.
                        let mut feet = shot.pos;
                        let mut end = feet;
                        end[2] -= 96.0;
                        let distance = map.trace_world_box(feet, end, [0.; 3], [0.; 3])
                            .ok().filter(|hit| !hit.start_solid && hit.fraction < 1.)
                            .map_or(crate::frontend::map_view::PLAYER_EYE_HEIGHT, |hit| 96. * hit.fraction);
                        feet[2] -= distance;
                        (feet, shot.yaw_deg, [0.; 3], 0)
                    }),
                    material_time: shot.material_time,
                    projection_aspect: shot.projection_aspect,
                    // Live RendOGL projection[14] = -4.000977 at far 8192.
                    z_near: if cfg.replay_frames { 2.0 } else { 4.0 },
                    lightmaps: cfg.lightmaps,
                    sky_texture: cfg.sky_texture,
                    coronas: cfg.coronas,
                    portals: cfg.portals,
                    portals_recursive: cfg.portals_recursive,
                    detail_textures: cfg.detail_textures,
                    detail_distance: DEFAULT_DETAIL_DISTANCE,
                    detail_scale: DEFAULT_DETAIL_SCALE,
                    detail_nums: 2,
                    show_fog: cfg.show_fog,
                    enhanced_shadows: cfg.enhanced_shadows,
                    show_weapon: cfg.show_weapon,
                    tex_procedures: true,
                    ..Default::default()
                };
                map.render(
                    crate::frontend::map_view::RenderCamera {
                        pos: shot.pos,
                        yaw_deg: shot.yaw_deg,
                        pitch_deg: shot.pitch_deg,
                        width,
                        height,
                        fov: shot.vfov,
                    },
                    shot.time_sec,
                    crate::frontend::map_view::ViewWeaponFrame {
                        gun_offset: shot.gun_offset,
                        switch: cfg.spawn_draw.then(|| {
                            let elapsed = shot.time_sec - cfg.shots[0].time_sec;
                            let duration = crate::frontend::map_view::weapon_switch_duration(
                                0, true, map.view_weapon_frame_time(0));
                            (0.0..duration).contains(&elapsed).then_some((true, elapsed))
                        }).flatten(),
                        ..Default::default()
                    },
                    &lab_projectiles,
                    &lab_impacts,
                    None,
                    opts,
                );

                if use_gamma {
                    glDisable(GL_DEPTH_TEST);
                    glDepthMask(0);
                    glMatrixMode(GL_PROJECTION);
                    glLoadIdentity();
                    glOrtho(0.0, width as f64, height as f64, 0.0, -1.0, 1.0);
                    glMatrixMode(GL_MODELVIEW);
                    glLoadIdentity();
                    if gamma_fbo_active {
                        gamma_post.end_scene_and_apply(vp, width as f32, height as f32, cfg.gamma);
                    } else {
                        gamma_post.apply(vp, width as f32, height as f32, cfg.gamma);
                    }
                    glDepthMask(1);
                    glEnable(GL_DEPTH_TEST);
                }

                crate::frontend::gl_backend::flush_frame();
                let gl_err = crate::frontend::gl_backend::glGetError();
                if gl_err != 0 {
                    return Err(format!(
                        "OpenGL error {gl_err:#x} during shot '{}' ({:?})",
                        shot.name, cfg.backend
                    ));
                }

                if !cfg.save_shots.is_empty() && !cfg.save_shots.contains(&shot.name) {
                    continue;
                }
                glReadPixels(
                    0,
                    0,
                    width,
                    height,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    rgba_buf.as_mut_ptr().cast(),
                );
                for y in 0..(height as usize) {
                    let src_row = (height as usize - 1 - y) * row_bytes;
                    let dst_row = y * row_bytes;
                    flipped[dst_row..dst_row + row_bytes]
                        .copy_from_slice(&rgba_buf[src_row..src_row + row_bytes]);
                }

                let out_path = cfg.out_dir.join(format!("{}.png", shot.name));
                let file = std::fs::File::create(&out_path)
                    .map_err(|e| format!("failed to create {}: {e}", out_path.display()))?;
                let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder
                    .write_header()
                    .map_err(|e| format!("png header write failed: {e}"))?;
                writer
                    .write_image_data(&flipped)
                    .map_err(|e| format!("png image write failed: {e}"))?;
            }

            gamma_post.destroy();
            drop(map);
            Ok(())
        })();

        crate::frontend::gl_backend::shutdown();
        SDL_GL_DestroyContext(gl_context);
        SDL_DestroyWindow(window);
        SDL_Quit();
        result
    }
}

