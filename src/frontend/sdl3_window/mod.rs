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
mod map_demo;
mod movies;
#[cfg(not(target_os = "emscripten"))]
mod snapshot;
mod lab_scenario;
mod player_loop;
mod render;
#[cfg(test)]
mod demo_capture;
mod session;
mod view_motion;
mod pickup_hud;
mod settings;
#[cfg(test)]
mod tests;

use std::ffi::{c_void, CString};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[cfg(test)]
use crate::engine::runtime::EngineFrameState;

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


pub use movies::run_native_sdl3_window;
#[cfg(target_os = "emscripten")]
pub use movies::run_browser_window;
#[cfg(not(target_os = "emscripten"))]
pub use snapshot::{GlBackendKind, RenderSnapshotConfig, RenderSnapshotShot, render_parity_snapshots};
#[cfg(test)]
pub(crate) use movies::resolve_video_path_in_dir;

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
// RendOGL's parsed r_DetailScale: a UV of 0.5 becomes 6.0000005.
const DEFAULT_DETAIL_SCALE: f32 = 12.000001;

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
    crosshair_scale: f32,
    hud_blink_last: Option<f32>,
    hud_blink_on: bool,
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
    sky_color_name: String,
    sky_always: bool,
    sky_cull: bool,
    two_part_fog: bool,
    no_light_styles_flare: bool,
    lightmap_shift: u32,
    lightmap_only: bool,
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
    normals_length: f32,
    no_vis: bool,
    lock_pvs: bool,
    mesh_model_lod_bias: f32,
    no_mesh_model: bool,
    no_mot_model: bool,
    no_cull: bool,
    face_plane_cull: bool,
    draw_world: bool,
    draw_objects: bool,
    draw_curves: bool,
    curve_lod_bias_override: Option<f32>,
    no_draw: bool,
    gl_clear: bool,
    gl_finish: bool,
    polygon_offset_factor: f32,
    polygon_offset_units: f32,
    pausable: bool,
    max_fps: f32,
    mouse_filter: bool,
    prev_mouse_delta: (f32, f32),
    con_enable: bool,
    con_predict: u8,
    con_screen_stat_font: usize,
    scr_print_render_status: bool,
    cg_show_events: bool,
    show_activate: bool,
    in_init_mouse: bool,
    hostname: String,
    no_exit: bool,
    team_play: bool,
    filter_time: bool,
    prev_frame_dt: f32,
    temp1: f32,
    vid_x_pos: i32,
    vid_y_pos: i32,
    door_sound_defaults: crate::frontend::map_view::DoorSoundDefaults,
    vertex_light: bool,
    r_intensity: f32,
    r_overbright_bits: u32,
    r_show_light_info: bool,
    r_log_used_textures: bool,
    mot_model_lod_bias: f32,
    mot_model_no_deform: bool,
    r_shininess: f32,
    r_detail_default: String,
    r_border_texture: String,
    custom_offs_viewmodel: bool,
    r_terrains: bool,
    gl_no_hw_fog: bool,
    gl_ignore_errors: bool,
    gl_log: u8,
    gl_bump_mode: u8,
    gl_bump_shadowing: bool,
    gl_max_texture_size: u32,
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
    cartridge_case_time: f32,
    brass_trail: bool,
    cvar_store: std::collections::BTreeMap<String, String>,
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
    hud_fps: f32,
    fps_frames: i32,
    fps_last_time: Option<f64>,
    show_map_info: bool,
    music: MenuMusicPlayer,
    sfx: SfxPlayer,
    active_map: Option<crate::frontend::map_view::LoadedMap>,
    gallery: Option<lab_scenario::Gallery>,
    active_data_layers: Option<crate::engine::custom_maps::DataLayers>,
    restart_source: Option<RestartSource>,
    last_save_slot: Option<String>,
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
    demo_view: view_motion::DemoView,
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
    input_accumulator: crate::engine::sim::PlayerInputAccumulator,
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
            // Live projection[14] is -4.000977 with the default far plane.
            let z_near = 2.0f32;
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
            if let Some(tex) = iface_tex {
                glBindTexture(GL_TEXTURE_2D, tex.id);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
            }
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
                    if let Some(tex) = upload_rgba_texture_with_options(d, path.as_bytes(), true, TextureUploadOptions {
                        half_resolution: !advanced_graphics.texture_quality_high,
                        generate_mipmaps: advanced_graphics.mip_mapping,
                        simple_mipmaps: !advanced_graphics.mipmap_quality_high,
                        compressed: advanced_graphics.compressed_textures,
                    }) {
                        // Simple-item effectors retain world texture filtering in the HUD.
                        if advanced_graphics.mip_mapping {
                            const GL_LINEAR_MIPMAP_NEAREST: i32 = 0x2701;
                            const GL_LINEAR_MIPMAP_LINEAR: i32 = 0x2703;
                            let filter = if advanced_graphics.trilinear_filter {
                                GL_LINEAR_MIPMAP_LINEAR
                            } else {
                                GL_LINEAR_MIPMAP_NEAREST
                            };
                            glBindTexture(GL_TEXTURE_2D, tex.id);
                            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, filter);
                        }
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
                ("mario", b"interface/mario_hi.tga".as_slice()),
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
            let welcome_show_next = if config_path.as_deref().is_none_or(|p| !p.is_file()) {
                unsafe extern "C" { fn shine_web_get_welcome(default_show: i32) -> i32; }
                unsafe { shine_web_get_welcome(i32::from(welcome_show_next)) != 0 }
            } else {
                welcome_show_next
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
                crosshair_scale: 0.5,
                hud_blink_last: None,
                hud_blink_on: false,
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
                sky_color_name: "Black".to_string(),
                sky_always,
                sky_cull: true,
                two_part_fog,
                no_light_styles_flare,
                lightmap_shift,
                lightmap_only: false,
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
                normals_length: 10.0,
                no_vis,
                lock_pvs,
                mesh_model_lod_bias,
                no_mesh_model,
                no_mot_model: false,
                no_cull,
                face_plane_cull: true,
                draw_world,
                draw_objects: true,
                draw_curves: true,
                curve_lod_bias_override: None,
                no_draw,
                gl_clear: false,
                gl_finish: false,
                polygon_offset_factor: -1.0,
                polygon_offset_units: -2.0,
                pausable: true,
                max_fps: 90.0,
                mouse_filter: false,
                prev_mouse_delta: (0.0, 0.0),
                con_enable: true,
                con_predict: 2,
                con_screen_stat_font: 0,
                scr_print_render_status: false,
                cg_show_events: false,
                show_activate: false,
                in_init_mouse: true,
                hostname: "UNNAMED".to_string(),
                no_exit: false,
                team_play: false,
                filter_time: false,
                prev_frame_dt: 0.016,
                temp1: 0.0,
                vid_x_pos: 0,
                vid_y_pos: 0,
                door_sound_defaults: crate::frontend::map_view::DoorSoundDefaults::default(),
                vertex_light: false,
                r_intensity: 1.0,
                r_overbright_bits: 1,
                r_show_light_info: false,
                r_log_used_textures: false,
                mot_model_lod_bias: 250.0,
                mot_model_no_deform: false,
                r_shininess: 15.0,
                r_detail_default: "Detail/dirty".to_string(),
                r_border_texture: "Detail/darkgrn".to_string(),
                custom_offs_viewmodel: false,
                r_terrains: true,
                gl_no_hw_fog: false,
                gl_ignore_errors: false,
                gl_log: 0,
                gl_bump_mode: 1,
                gl_bump_shadowing: false,
                gl_max_texture_size: 0,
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
                cartridge_case_time: 3.5,
                brass_trail: true,
                cvar_store: std::collections::BTreeMap::new(),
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
                hud_fps: 0.0,
                fps_frames: 1,
                fps_last_time: None,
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
                last_save_slot: None,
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
                demo_view: Default::default(),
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
                input_accumulator: crate::engine::sim::PlayerInputAccumulator::new(),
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
        for &(_, key, _, get, _) in console::BOOL_RENDER_CVARS {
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
            sess.local_player_mut().player_model = model.clone();
            let team_game = is_team_game(&sess.match_state.task_type);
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
        self.demo_view = Default::default();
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
        self.input_accumulator.clear();
        self.mouse_look_dragging = false;
        self.mouse_left_held = false;
        self.ui_drag = None;
        self.set_relative_mouse(false);
        if was_in_game {
            self.start_menu_music();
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
