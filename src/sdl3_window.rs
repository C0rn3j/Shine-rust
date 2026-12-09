//! Linux SDL3 window, OpenGL context, and event pump for `ShineNative`.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::native_startup::{
    EngineFrameState, InputEventQueue, MainLoopState, QueuedInputEvent, load_bot_definitions,
    run_main_loop,
};
use crate::rendogl::fire::DeskFire;
use crate::rendogl::font::{FontGlyph32, FontMetrics};
use crate::rendogl::resource::load_named_texture_source;
use crate::rendogl::smd::SmdModelData;
use crate::startup::Config;

const SDL_INIT_VIDEO: u32 = 0x0000_0020;
const SDL_WINDOW_FULLSCREEN: u64 = 0x0000_0000_0000_0001;
const SDL_WINDOW_OPENGL: u64 = 0x0000_0000_0000_0002;

const SDL_GL_DOUBLEBUFFER: c_int = 5;
const SDL_GL_DEPTH_SIZE: c_int = 6;
const SDL_GL_STENCIL_SIZE: c_int = 7;

const SDL_EVENT_QUIT: u32 = 0x100;
const SDL_EVENT_WINDOW_MINIMIZED: u32 = 0x20a;
const SDL_EVENT_WINDOW_RESTORED: u32 = 0x20c;
const SDL_EVENT_WINDOW_FOCUS_GAINED: u32 = 0x20f;
const SDL_EVENT_WINDOW_FOCUS_LOST: u32 = 0x210;
const SDL_EVENT_WINDOW_CLOSE_REQUESTED: u32 = 0x211;
const SDL_EVENT_KEY_DOWN: u32 = 0x300;
const SDL_EVENT_KEY_UP: u32 = 0x301;
const SDL_EVENT_MOUSE_MOTION: u32 = 0x400;
const SDL_EVENT_MOUSE_BUTTON_DOWN: u32 = 0x401;
const SDL_EVENT_MOUSE_BUTTON_UP: u32 = 0x402;
const SDL_EVENT_MOUSE_WHEEL: u32 = 0x403;

const SDLK_ESCAPE: u32 = 0x1b;
const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
const GL_DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
const GL_TRIANGLES: u32 = 0x0004;
const GL_QUADS: u32 = 0x0007;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_LEQUAL: u32 = 0x0203;
const GL_LESS: u32 = 0x0201;
const GL_BLEND: u32 = 0x0BE2;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_TEXTURE_WRAP_S: u32 = 0x2802;
const GL_TEXTURE_WRAP_T: u32 = 0x2803;
const GL_REPEAT: i32 = 0x2901;
const GL_LINEAR: i32 = 0x2601;
const GL_MODELVIEW: u32 = 0x1700;
const GL_PROJECTION: u32 = 0x1701;

#[repr(C)]
#[derive(Clone, Copy)]
pub union RawSdlEvent {
    pub r#type: u32,
    pub key: SdlKeyboardEvent,
    pub motion: SdlMouseMotionEvent,
    pub button: SdlMouseButtonEvent,
    pub wheel: SdlMouseWheelEvent,
    pub padding: [u8; 128],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlKeyboardEvent {
    pub r#type: u32,
    pub reserved: u32,
    pub timestamp: u64,
    pub window_id: u32,
    pub which: u32,
    pub scancode: u32,
    pub key: u32,
    pub r#mod: u16,
    pub raw: u16,
    pub down: bool,
    pub repeat: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlMouseMotionEvent {
    pub r#type: u32,
    pub reserved: u32,
    pub timestamp: u64,
    pub window_id: u32,
    pub which: u32,
    pub state: u32,
    pub x: f32,
    pub y: f32,
    pub xrel: f32,
    pub yrel: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlMouseButtonEvent {
    pub r#type: u32,
    pub reserved: u32,
    pub timestamp: u64,
    pub window_id: u32,
    pub which: u32,
    pub button: u8,
    pub down: bool,
    pub clicks: u8,
    pub padding: u8,
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SdlMouseWheelEvent {
    pub r#type: u32,
    pub reserved: u32,
    pub timestamp: u64,
    pub window_id: u32,
    pub which: u32,
    pub x: f32,
    pub y: f32,
    pub direction: u32,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub integer_x: i32,
    pub integer_y: i32,
}

#[link(name = "SDL3")]
extern "C" {
    fn SDL_Init(flags: u32) -> bool;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> bool;
    fn SDL_CreateWindow(title: *const c_char, w: c_int, h: c_int, flags: u64) -> *mut c_void;
    fn SDL_DestroyWindow(window: *mut c_void);
    fn SDL_SetWindowFullscreen(window: *mut c_void, fullscreen: bool) -> bool;
    fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void;
    fn SDL_GL_DestroyContext(context: *mut c_void) -> bool;
    fn SDL_GL_SetSwapInterval(interval: c_int) -> bool;
    fn SDL_GL_SwapWindow(window: *mut c_void) -> bool;
    fn SDL_PollEvent(event: *mut RawSdlEvent) -> bool;
}

#[link(name = "GL")]
extern "C" {
    fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32);
    fn glClear(mask: u32);
    fn glGenTextures(n: c_int, textures: *mut u32);
    fn glDeleteTextures(n: c_int, textures: *const u32);
    fn glBindTexture(target: u32, texture: u32);
    fn glTexParameteri(target: u32, pname: u32, param: c_int);
    fn glTexImage2D(
        target: u32,
        level: c_int,
        internalformat: c_int,
        width: c_int,
        height: c_int,
        border: c_int,
        format: u32,
        r#type: u32,
        pixels: *const c_void,
    );
    fn glEnable(cap: u32);
    fn glDisable(cap: u32);
    fn glDepthFunc(func: u32);
    fn glBlendFunc(sfactor: u32, dfactor: u32);
    fn glMatrixMode(mode: u32);
    fn glLoadIdentity();
    fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    fn glFrustum(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    fn glTranslatef(x: f32, y: f32, z: f32);
    fn glRotatef(angle: f32, x: f32, y: f32, z: f32);
    fn glBegin(mode: u32);
    fn glEnd();
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex2f(x: f32, y: f32);
    fn glVertex3f(x: f32, y: f32, z: f32);
    fn glColor4f(red: f32, green: f32, blue: f32, alpha: f32);
}

fn sdl_error_string() -> String {
    unsafe {
        let ptr = SDL_GetError();
        if ptr.is_null() {
            "unknown SDL3 error".to_string()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

/// Translates one raw `SDL_Event` into `MainLoopState` and `InputEventQueue` updates.
pub fn apply_sdl3_event(
    event: &RawSdlEvent,
    loop_state: &mut MainLoopState,
    input_queue: &mut InputEventQueue,
) {
    unsafe {
        match event.r#type {
            SDL_EVENT_QUIT | SDL_EVENT_WINDOW_CLOSE_REQUESTED => {
                loop_state.quit_requested = true;
            }
            SDL_EVENT_WINDOW_MINIMIZED => {
                loop_state.minimized = true;
            }
            SDL_EVENT_WINDOW_RESTORED => {
                loop_state.minimized = false;
            }
            SDL_EVENT_WINDOW_FOCUS_GAINED => {
                loop_state.active = true;
            }
            SDL_EVENT_WINDOW_FOCUS_LOST => {
                loop_state.active = false;
            }
            SDL_EVENT_KEY_DOWN => {
                if event.key.key == SDLK_ESCAPE {
                    loop_state.quit_requested = true;
                }
                input_queue.events.push(QueuedInputEvent::KeyDown {
                    key: event.key.key,
                    modifiers: u32::from(event.key.r#mod & 0x7),
                });
            }
            SDL_EVENT_KEY_UP => {
                input_queue.events.push(QueuedInputEvent::KeyUp {
                    key: event.key.key,
                    modifiers: u32::from(event.key.r#mod & 0x7),
                });
            }
            SDL_EVENT_MOUSE_MOTION => {
                input_queue.events.push(QueuedInputEvent::MouseMove {
                    dx: event.motion.xrel as i32,
                    dy: event.motion.yrel as i32,
                });
            }
            SDL_EVENT_MOUSE_BUTTON_DOWN => {
                input_queue.events.push(QueuedInputEvent::MouseButtonDown {
                    x: event.button.x as i32,
                    y: event.button.y as i32,
                    button: u32::from(event.button.button.saturating_sub(1)),
                    modifiers: 0,
                });
            }
            SDL_EVENT_MOUSE_BUTTON_UP => {
                input_queue.events.push(QueuedInputEvent::MouseButtonUp {
                    x: event.button.x as i32,
                    y: event.button.y as i32,
                    button: u32::from(event.button.button.saturating_sub(1)),
                    modifiers: 0,
                });
            }
            SDL_EVENT_MOUSE_WHEEL => {
                let x = event.wheel.mouse_x as i32;
                let y = event.wheel.mouse_y as i32;
                if event.wheel.y >= 0.0 {
                    input_queue.events.push(QueuedInputEvent::WheelUp { x, y, wheel: 0 });
                } else {
                    input_queue.events.push(QueuedInputEvent::WheelDown { x, y, wheel: 0 });
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
struct GlTexture {
    id: u32,
    width: u32,
    height: u32,
}

struct BitmapFont {
    texture: GlTexture,
    glyphs: Vec<FontGlyph32>,
}

#[derive(Clone)]
struct MenuButton {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: Vec<u8>,
    is_quit: bool,
}

struct MenuLayout {
    win_x: f32,
    win_y: f32,
    win_w: f32,
    win_h: f32,
    win_title: Vec<u8>,
    buttons: Vec<MenuButton>,
}

struct SubMenuData {
    maps: Vec<String>,
    selected_map: usize,
    map_scroll: usize,
    bot_names: Vec<String>,
    demos: Vec<String>,
    profiles: Vec<String>,
    active_profile: String,
    audio_device: String,
    language: String,
    fullscreen: bool,
    status_line: String,
}

fn scan_extension(dir: Option<PathBuf>, ext: &str) -> Vec<String> {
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

fn load_sub_menu_data(fullscreen: bool) -> SubMenuData {
    let maps = scan_extension(find_data_subdir("Maps"), ".slv");
    let demos = scan_extension(find_data_subdir("Demos"), ".dem");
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

    let profile_file = format!("{active_profile}.ini");
    let shine_bytes = std::fs::read(&profile_file)
        .or_else(|_| std::fs::read("Shine.ini"))
        .unwrap_or_default();
    let shine_cfg = Config::parse_text(&shine_bytes).unwrap_or_else(|_| Config::parse_text(b"").unwrap());
    let audio_device = shine_cfg
        .get(b"Engine", b"AudioDevice")
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_else(|| "auto".to_string());
    let language = shine_cfg
        .get(b"Engine", b"Language")
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_else(|| "English".to_string());

    SubMenuData {
        maps,
        selected_map: 0,
        map_scroll: 0,
        bot_names,
        demos,
        profiles,
        active_profile,
        audio_device,
        language,
        fullscreen,
        status_line: String::new(),
    }
}

fn find_data_subdir(sub: &str) -> Option<PathBuf> {
    for root in ["Data", "../Data"] {
        let path = Path::new(root).join(sub);
        if path.is_dir() {
            return Some(path);
        }
    }
    None
}

fn parse_ini_i32(cfg: &Config, section: &[u8], key: &[u8], default: i32) -> i32 {
    cfg.get(section, key)
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(default)
}

fn load_menu_layout() -> MenuLayout {
    let bytes = std::fs::read("Interface.ini").unwrap_or_default();
    let cfg = Config::parse_text(&bytes).unwrap_or_else(|_| Config::parse_text(b"").unwrap());
    let win_x = parse_ini_i32(&cfg, b"MainWnd", b"X", 22) as f32;
    let win_y = parse_ini_i32(&cfg, b"MainWnd", b"Y", 22) as f32;
    let win_w = parse_ini_i32(&cfg, b"MainWnd", b"W", 167) as f32;
    let win_h = parse_ini_i32(&cfg, b"MainWnd", b"H", 181) as f32;
    let win_title = cfg.get(b"MainWnd", b"Text").unwrap_or(b"Hired Team OS v1.0g").to_vec();

    let defs: [(&[u8], &[u8], i32, i32, bool); 6] = [
        (b"MBSingle", b"Single Player", 10, 0, false),
        (b"MBMulti", b"Multiplayer", 10, 25, false),
        (b"MBSet", b"Settings", 10, 50, false),
        (b"MBDemos", b"Demos", 10, 75, false),
        (b"MBUsers", b"Profile", 10, 100, false),
        (b"MBQuit", b"Quit", 10, 125, true),
    ];
    let buttons = defs
        .iter()
        .map(|&(sec, fallback, dx, dy, is_quit)| {
            let x = win_x + parse_ini_i32(&cfg, sec, b"X", dx) as f32;
            let y = win_y + 24.0 + parse_ini_i32(&cfg, sec, b"Y", dy) as f32;
            let w = parse_ini_i32(&cfg, sec, b"W", 172) as f32;
            let h = parse_ini_i32(&cfg, sec, b"H", 21) as f32;
            let label = cfg.get(sec, b"Text").unwrap_or(fallback).to_vec();
            MenuButton { x, y, w, h, label, is_quit }
        })
        .collect();

    MenuLayout {
        win_x,
        win_y,
        win_w: win_w.max(192.0),
        win_h,
        win_title,
        buttons,
    }
}

fn upload_rgba_texture(textures_dir: &Path, name: &[u8], repeat: bool) -> Option<GlTexture> {
    const ARCHIVE_LIMIT: u64 = 32 * 1024 * 1024;
    const TEXTURE_LIMIT: usize = 8 * 1024 * 1024;
    let tex = match load_named_texture_source(textures_dir, name, ARCHIVE_LIMIT, TEXTURE_LIMIT) {
        Ok(tex) => tex,
        Err(err) => {
            eprintln!("Shine: texture '{}' load failed: {err}", String::from_utf8_lossy(name));
            return None;
        }
    };
    let mut id = 0u32;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 {
            return None;
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        if repeat {
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        }
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as c_int,
            tex.width as c_int,
            tex.height as c_int,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            tex.pixels.as_ptr().cast(),
        );
    }
    Some(GlTexture {
        id,
        width: tex.width,
        height: tex.height,
    })
}

fn load_bitmap_font(textures_dir: &Path, system_dir: &Path) -> Option<BitmapFont> {
    let texture = upload_rgba_texture(textures_dir, b"interface/font_menu", false)?;
    let ofs_bytes = std::fs::read(system_dir.join("font_menu.ofs")).ok()?;
    let metrics = FontMetrics::parse(&ofs_bytes).ok()?;
    let glyphs = metrics
        .glyphs
        .iter()
        .map(|g| FontGlyph32 {
            x: i16::from_le_bytes([g[0], g[1]]),
            y: i16::from_le_bytes([g[2], g[3]]),
            width: i16::from_le_bytes([g[4], g[5]]),
            height: i16::from_le_bytes([g[6], g[7]]),
        })
        .collect();
    Some(BitmapFont { texture, glyphs })
}

unsafe fn draw_textured_rect(tex: GlTexture, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, alpha: f32) {
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, tex.id);
    glColor4f(1.0, 1.0, 1.0, alpha);
    glBegin(GL_QUADS);
    glTexCoord2f(u0, v0);
    glVertex2f(x, y);
    glTexCoord2f(u1, v0);
    glVertex2f(x + w, y);
    glTexCoord2f(u1, v1);
    glVertex2f(x + w, y + h);
    glTexCoord2f(u0, v1);
    glVertex2f(x, y + h);
    glEnd();
    glDisable(GL_TEXTURE_2D);
}

unsafe fn draw_solid_rect(x: f32, y: f32, w: f32, h: f32, r: f32, g: f32, b: f32, a: f32) {
    glColor4f(r, g, b, a);
    glBegin(GL_QUADS);
    glVertex2f(x, y);
    glVertex2f(x + w, y);
    glVertex2f(x + w, y + h);
    glVertex2f(x, y + h);
    glEnd();
}

unsafe fn draw_bitmap_text(font: &BitmapFont, text: &[u8], mut x: f32, y: f32, scale_x: f32, scale_y: f32) {
    let inv_w = 1.0 / font.texture.width.max(1) as f32;
    let inv_h = 1.0 / font.texture.height.max(1) as f32;
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, font.texture.id);
    glColor4f(0.92, 0.96, 1.0, 1.0);
    glBegin(GL_QUADS);
    for &ch in text {
        if ch == b' ' {
            x += 5.0 * scale_x;
            continue;
        }
        let Some(idx) = ch.checked_sub(33).map(usize::from) else {
            x += 5.0 * scale_x;
            continue;
        };
        let Some(g) = font.glyphs.get(idx) else {
            x += 5.0 * scale_x;
            continue;
        };
        if g.width <= 0 || g.height <= 0 {
            x += 5.0 * scale_x;
            continue;
        }
        let u0 = g.x as f32 * inv_w;
        let v0 = g.y as f32 * inv_h;
        let u1 = (g.x + g.width) as f32 * inv_w;
        let v1 = (g.y + g.height) as f32 * inv_h;
        let dw = g.width as f32 * scale_x;
        let dh = g.height as f32 * scale_y;
        glTexCoord2f(u0, v0);
        glVertex2f(x, y);
        glTexCoord2f(u1, v0);
        glVertex2f(x + dw, y);
        glTexCoord2f(u1, v1);
        glVertex2f(x + dw, y + dh);
        glTexCoord2f(u0, v1);
        glVertex2f(x, y + dh);
        x += dw + 1.0 * scale_x;
    }
    glEnd();
    glDisable(GL_TEXTURE_2D);
}

struct DeskLogo3D {
    model: SmdModelData,
    texture: GlTexture,
    fire: Option<DeskFire>,
    fire_texture_id: u32,
}

fn default_fire_palette() -> [[u8; 4]; 256] {
    std::array::from_fn(|i| {
        let v = i as u8;
        if i < 64 {
            [(v * 4).min(255), 0, 0, 255]
        } else if i < 128 {
            [255, ((i - 64) * 4).min(255) as u8, 0, 255]
        } else if i < 192 {
            [255, 255, ((i - 128) * 4).min(255) as u8, 255]
        } else {
            [255, 255, 255, 255]
        }
    })
}

fn load_desk_logo_3d(
    models_dir: Option<&Path>,
    tex_dir: Option<&Path>,
    effectors_dir: Option<&Path>,
) -> Option<DeskLogo3D> {
    let bytes = std::fs::read(models_dir?.join("DeskLogo.smd")).ok()?;
    let model = SmdModelData::parse(&bytes).ok()?;
    let texture = upload_rgba_texture(tex_dir?, b"interface2/desklogo", false)?;
    let fire = effectors_dir
        .and_then(|d| std::fs::read(d.join("RudyBear/Procedures4.ses")).ok())
        .and_then(|script| DeskFire::from_script(&script, default_fire_palette()).ok());
    let mut fire_texture_id = 0u32;
    if fire.is_some() {
        unsafe {
            glGenTextures(1, &mut fire_texture_id);
            if fire_texture_id != 0 {
                glBindTexture(GL_TEXTURE_2D, fire_texture_id);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
            }
        }
    }
    Some(DeskLogo3D {
        model,
        texture,
        fire,
        fire_texture_id,
    })
}

fn fire_uv_for_face(
    v0: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
    tc: [[f32; 2]; 3],
    inv_span: f32,
) -> [[f32; 2]; 3] {
    let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
    let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let area_3d = 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let uv_area = 0.5
        * ((tc[1][0] - tc[0][0]) * (tc[2][1] - tc[0][1])
            - (tc[2][0] - tc[0][0]) * (tc[1][1] - tc[0][1]))
            .abs();
    let expected_uv_area = area_3d * inv_span * inv_span;
    if expected_uv_area > 0.0 && uv_area >= expected_uv_area * 0.2 {
        return tc;
    }
    let ax = n[0].abs();
    let ay = n[1].abs();
    let az = n[2].abs();
    let project = |v: [f32; 3]| -> [f32; 2] {
        if ax >= ay && ax >= az {
            [v[2] * inv_span, v[1] * inv_span]
        } else if ay >= ax && ay >= az {
            [v[0] * inv_span, v[2] * inv_span]
        } else {
            [v[0] * inv_span, v[1] * inv_span]
        }
    };
    [project(v0), project(v1), project(v2)]
}

unsafe fn draw_desk_logo_3d(logo: &mut DeskLogo3D, win_w: i32, win_h: i32, elapsed_s: f32) {
    let (bmin, bmax) = (logo.model.bounds_min, logo.model.bounds_max);
    let cx = (bmin[0] + bmax[0]) * 0.5;
    let cy = (bmin[1] + bmax[1]) * 0.5;
    let cz = (bmin[2] + bmax[2]) * 0.5;
    let half_w = (bmax[0] - bmin[0]) * 0.5;
    let half_h = (bmax[1] - bmin[1]) * 0.5;
    let half_d = (bmax[2] - bmin[2]) * 0.5;
    let extent = half_w.max(half_h).max(half_d).max(1.0);

    let vp_w = (win_w as f32 * 0.48).round() as c_int;
    let vp_h = (win_h as f32 * 0.56).round() as c_int;
    let vp_x = win_w - vp_w;
    let vp_y = 0;
    glViewport(vp_x, vp_y, vp_w.max(1), vp_h.max(1));

    let aspect = (vp_w.max(1) as f64) / (vp_h.max(1) as f64);
    let near = 0.5f64;
    let top = near * 0.55;
    let right = top * aspect;
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glFrustum(-right, right, -top, top, near, 500.0);

    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    glTranslatef(0.0, 0.0, -extent * 2.2);
    glRotatef(elapsed_s * 45.0, 0.0, 1.0, 0.0);
    glRotatef(180.0, 0.0, 0.0, 1.0);
    glTranslatef(-cx, -cy, -cz);

    glDisable(GL_BLEND);
    glEnable(GL_DEPTH_TEST);
    glDepthFunc(GL_LEQUAL);
    glEnable(GL_TEXTURE_2D);
    glColor4f(1.0, 1.0, 1.0, 1.0);

    if let Some(fire) = &mut logo.fire {
        if logo.fire_texture_id != 0 {
            let target_frame = (elapsed_s * 30.0) as u32;
            let pixels = fire.advance(target_frame);
            glBindTexture(GL_TEXTURE_2D, logo.fire_texture_id);
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA as c_int,
                128,
                128,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                pixels.as_ptr().cast(),
            );
            let inv_span = 0.5 / extent;
            glBegin(GL_TRIANGLES);
            for &(vi, ti) in &logo.model.faces {
                let v0 = logo.model.vertices[vi[0] as usize];
                let v1 = logo.model.vertices[vi[1] as usize];
                let v2 = logo.model.vertices[vi[2] as usize];
                let tc0 = logo.model.texcoords[ti[0] as usize];
                let tc1 = logo.model.texcoords[ti[1] as usize];
                let tc2 = logo.model.texcoords[ti[2] as usize];
                let fire_tcs = fire_uv_for_face(v0, v1, v2, [tc0, tc1, tc2], inv_span);
                let verts = [v0, v1, v2];
                for k in 0..3 {
                    glTexCoord2f(fire_tcs[k][0] * 4.0, fire_tcs[k][1] * 4.0);
                    glVertex3f(verts[k][0], verts[k][1], verts[k][2]);
                }
            }
            glEnd();
        }
    }

    glEnable(GL_BLEND);
    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    glBindTexture(GL_TEXTURE_2D, logo.texture.id);
    glBegin(GL_TRIANGLES);
    for &(vi, ti) in &logo.model.faces {
        for k in 0..3 {
            let v = logo.model.vertices[vi[k] as usize];
            let tc = logo.model.texcoords[ti[k] as usize];
            glTexCoord2f(tc[0], tc[1]);
            glVertex3f(v[0], v[1], v[2]);
        }
    }
    glEnd();
    glDepthFunc(GL_LESS);
    glDisable(GL_TEXTURE_2D);
    glDisable(GL_DEPTH_TEST);
    glViewport(0, 0, win_w, win_h);
}

/// Owned SDL3 window and OpenGL context on Linux.
pub struct Sdl3Window {
    window: *mut c_void,
    gl_context: *mut c_void,
    width: i32,
    height: i32,
    sky: Option<GlTexture>,
    clouds: Option<GlTexture>,
    backdrop: Option<GlTexture>,
    desk_logo_3d: Option<DeskLogo3D>,
    font: Option<BitmapFont>,
    layout: MenuLayout,
    sub_menu: SubMenuData,
    selected_button: Option<usize>,
    mouse_vx: f32,
    mouse_vy: f32,
    start_time: Instant,
}

impl Sdl3Window {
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
            if !SDL_Init(SDL_INIT_VIDEO) {
                return Err(format!("SDL_Init failed: {}", sdl_error_string()));
            }
            SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
            SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, depth_bits.max(16));
            SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, stencil_bits.max(0));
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
            SDL_GL_SetSwapInterval(1);
            glViewport(0, 0, width, height);
            let tex_dir = find_data_subdir("Textures");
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
            Ok(Self {
                window,
                gl_context,
                width,
                height,
                sky,
                clouds,
                backdrop,
                desk_logo_3d,
                font,
                layout: load_menu_layout(),
                sub_menu: load_sub_menu_data(fullscreen),
                selected_button: None,
                mouse_vx: -1.0,
                mouse_vy: -1.0,
                start_time: Instant::now(),
            })
        }
    }

    pub fn poll_events(
        &mut self,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        let mut raw = RawSdlEvent { padding: [0; 128] };
        let sx = 640.0 / self.width.max(1) as f32;
        let sy = 480.0 / self.height.max(1) as f32;
        unsafe {
            while SDL_PollEvent(&mut raw) {
                if raw.r#type == SDL_EVENT_MOUSE_MOTION {
                    self.mouse_vx = raw.motion.x * sx;
                    self.mouse_vy = raw.motion.y * sy;
                } else if raw.r#type == SDL_EVENT_KEY_DOWN && raw.key.key == SDLK_ESCAPE {
                    if self.selected_button.is_some() {
                        self.selected_button = None;
                        self.sub_menu.status_line.clear();
                        continue;
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_WHEEL && self.selected_button == Some(0) {
                    let max_scroll = self.sub_menu.maps.len().saturating_sub(10);
                    if raw.wheel.y < 0.0 && self.sub_menu.map_scroll < max_scroll {
                        self.sub_menu.map_scroll += 1;
                    } else if raw.wheel.y > 0.0 && self.sub_menu.map_scroll > 0 {
                        self.sub_menu.map_scroll -= 1;
                    }
                } else if raw.r#type == SDL_EVENT_MOUSE_BUTTON_DOWN && raw.button.button == 1 {
                    let vx = raw.button.x * sx;
                    let vy = raw.button.y * sy;
                    if let Some((idx, btn)) = self.layout.buttons.iter().enumerate().find(|(_, b)| {
                        vx >= b.x && vx <= b.x + b.w && vy >= b.y && vy <= b.y + b.h
                    }) {
                        if btn.is_quit {
                            loop_state.quit_requested = true;
                        } else {
                            self.selected_button = Some(idx);
                            self.sub_menu.status_line.clear();
                        }
                    } else if let Some(active) = self.selected_button {
                        self.handle_sub_menu_click(active, vx, vy, engine_state);
                    }
                }
                apply_sdl3_event(&raw, loop_state, &mut engine_state.input_queue);
            }
        }
    }

    fn handle_sub_menu_click(
        &mut self,
        active: usize,
        vx: f32,
        vy: f32,
        engine_state: &mut EngineFrameState,
    ) {
        let px = 224.0;
        let py = 22.0;
        let pw = 384.0;
        // Close [X] button in top-right of sub-menu title bar
        if vx >= px + pw - 22.0 && vx <= px + pw - 2.0 && vy >= py + 2.0 && vy <= py + 18.0 {
            self.selected_button = None;
            self.sub_menu.status_line.clear();
            return;
        }
        match active {
            0 => {
                // Single Player map list + Start Map button
                for row in 0..10usize {
                    let ry = py + 32.0 + row as f32 * 22.0;
                    if vx >= px + 12.0 && vx <= px + pw - 12.0 && vy >= ry && vy <= ry + 20.0 {
                        let idx = self.sub_menu.map_scroll + row;
                        if idx < self.sub_menu.maps.len() {
                            self.sub_menu.selected_map = idx;
                        }
                        return;
                    }
                }
                if vx >= px + 12.0 && vx <= px + 170.0 && vy >= py + 286.0 && vy <= py + 310.0 {
                    if let Some(map) = self.sub_menu.maps.get(self.sub_menu.selected_map) {
                        let cmd = format!("map {map}\n");
                        engine_state.command_buffer.extend_from_slice(cmd.as_bytes());
                        self.sub_menu.status_line = format!("Queued: map {map}");
                    }
                }
            }
            1 => {
                // Multiplayer Host / Join buttons
                if vx >= px + 12.0 && vx <= px + 180.0 && vy >= py + 100.0 && vy <= py + 124.0 {
                    engine_state.command_buffer.extend_from_slice(b"listen 1\n");
                    self.sub_menu.status_line = "Queued: listen 1 (Host)".to_string();
                } else if vx >= px + 196.0 && vx <= px + 364.0 && vy >= py + 100.0 && vy <= py + 124.0 {
                    self.sub_menu.status_line = "LAN/Master browser ready".to_string();
                }
            }
            2 => {
                // Settings: Toggle Fullscreen
                if vx >= px + 12.0 && vx <= px + 200.0 && vy >= py + 140.0 && vy <= py + 164.0 {
                    self.sub_menu.fullscreen = !self.sub_menu.fullscreen;
                    unsafe {
                        SDL_SetWindowFullscreen(self.window, self.sub_menu.fullscreen);
                    }
                    self.sub_menu.status_line = format!(
                        "Fullscreen: {}",
                        if self.sub_menu.fullscreen { "On" } else { "Off" }
                    );
                }
            }
            4 => {
                // Profiles: click profile row
                for (i, prof) in self.sub_menu.profiles.iter().enumerate().take(8) {
                    let ry = py + 36.0 + i as f32 * 24.0;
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

    pub fn clear_and_swap(&mut self) {
        let w = self.width as f32;
        let h = self.height as f32;
        let sx = w / 640.0;
        let sy = h / 480.0;
        let t = self.start_time.elapsed().as_secs_f32();
        unsafe {
            glClearColor(0.02, 0.03, 0.05, 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            glOrtho(0.0, f64::from(w), f64::from(h), 0.0, -1.0, 1.0);
            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();

            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

            if let Some(sky) = self.sky {
                draw_textured_rect(sky, 0.0, 0.0, w, h, 0.0, 0.0, 1.0, 1.0, 1.0);
            }
            if let Some(clouds) = self.clouds {
                draw_textured_rect(clouds, 0.0, 0.0, w, h, t * 0.01, t * 0.03, t * 0.01 + 1.0, t * 0.03 + 1.0, 0.18);
                draw_textured_rect(clouds, 0.0, 0.0, w, h, t * 0.04, t * 0.01, t * 0.04 + 0.8, t * 0.01 + 0.81, 0.14);
            }
            if let Some(tex) = self.backdrop {
                draw_textured_rect(tex, 0.0, 0.0, w, h, 0.0, 0.0, 1.0, 1.0, 1.0);
            }
            if let Some(logo) = &mut self.desk_logo_3d {
                draw_desk_logo_3d(logo, self.width, self.height, t);
                glMatrixMode(GL_PROJECTION);
                glLoadIdentity();
                glOrtho(0.0, f64::from(w), f64::from(h), 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
            }

            let wx = self.layout.win_x * sx;
            let wy = self.layout.win_y * sy;
            let ww = self.layout.win_w * sx;
            let wh = self.layout.win_h * sy;
            draw_solid_rect(wx, wy, ww, wh, 0.06, 0.09, 0.14, 0.82);
            draw_solid_rect(wx, wy, ww, 20.0 * sy, 0.12, 0.22, 0.36, 0.92);
            if let Some(font) = &self.font {
                draw_bitmap_text(font, &self.layout.win_title, wx + 6.0 * sx, wy + 3.0 * sy, sx, sy);
            }

            for (idx, btn) in self.layout.buttons.iter().enumerate() {
                let hovered = self.mouse_vx >= btn.x
                    && self.mouse_vx <= btn.x + btn.w
                    && self.mouse_vy >= btn.y
                    && self.mouse_vy <= btn.y + btn.h;
                let selected = self.selected_button == Some(idx);
                let bx = btn.x * sx;
                let by = btn.y * sy;
                let bw = btn.w * sx;
                let bh = btn.h * sy;
                if selected {
                    draw_solid_rect(bx, by, bw, bh, 0.26, 0.48, 0.72, 0.94);
                } else if hovered {
                    draw_solid_rect(bx, by, bw, bh, 0.22, 0.38, 0.58, 0.90);
                } else {
                    draw_solid_rect(bx, by, bw, bh, 0.10, 0.15, 0.23, 0.85);
                }
                if let Some(font) = &self.font {
                    draw_bitmap_text(font, &btn.label, bx + 8.0 * sx, by + 3.0 * sy, sx, sy);
                }
            }

            if let Some(idx) = self.selected_button {
                if let Some(btn) = self.layout.buttons.get(idx) {
                    let px_v = 224.0f32;
                    let py_v = 22.0f32;
                    let pw_v = 384.0f32;
                    let ph_v = 330.0f32;
                    let px = px_v * sx;
                    let py = py_v * sy;
                    let pw = pw_v * sx;
                    let ph = ph_v * sy;
                    draw_solid_rect(px, py, pw, ph, 0.05, 0.08, 0.13, 0.90);
                    draw_solid_rect(px, py, pw, 20.0 * sy, 0.12, 0.22, 0.36, 0.95);
                    draw_solid_rect(px + pw - 22.0 * sx, py + 2.0 * sy, 18.0 * sx, 16.0 * sy, 0.45, 0.16, 0.18, 0.95);
                    if let Some(font) = &self.font {
                        draw_bitmap_text(font, &btn.label, px + 8.0 * sx, py + 3.0 * sy, sx, sy);
                        draw_bitmap_text(font, b"X", px + pw - 16.0 * sx, py + 3.0 * sy, sx, sy);
                        match idx {
                            0 => {
                                // Single Player: Map list
                                for row in 0..10usize {
                                    let map_idx = self.sub_menu.map_scroll + row;
                                    let Some(name) = self.sub_menu.maps.get(map_idx) else { break };
                                    let ry = py + (32.0 + row as f32 * 22.0) * sy;
                                    let is_sel = map_idx == self.sub_menu.selected_map;
                                    if is_sel {
                                        draw_solid_rect(px + 12.0 * sx, ry, pw - 24.0 * sx, 20.0 * sy, 0.24, 0.44, 0.68, 0.92);
                                    } else {
                                        draw_solid_rect(px + 12.0 * sx, ry, pw - 24.0 * sx, 20.0 * sy, 0.10, 0.14, 0.21, 0.80);
                                    }
                                    draw_bitmap_text(font, name.as_bytes(), px + 18.0 * sx, ry + 3.0 * sy, sx, sy);
                                }
                                let bot_line = format!("Bots loaded: {}", self.sub_menu.bot_names.len());
                                draw_bitmap_text(font, bot_line.as_bytes(), px + 14.0 * sx, py + 260.0 * sy, sx, sy);
                                draw_solid_rect(px + 12.0 * sx, py + 286.0 * sy, 158.0 * sx, 24.0 * sy, 0.18, 0.36, 0.56, 0.94);
                                draw_bitmap_text(font, b"Start Map", px + 24.0 * sx, py + 291.0 * sy, sx, sy);
                            }
                            1 => {
                                // Multiplayer
                                draw_bitmap_text(font, b"Network: UDP port 27960", px + 14.0 * sx, py + 38.0 * sy, sx, sy);
                                draw_bitmap_text(font, b"Modes: Deathmatch, TeamDM, CTF", px + 14.0 * sx, py + 62.0 * sy, sx, sy);
                                draw_solid_rect(px + 12.0 * sx, py + 100.0 * sy, 168.0 * sx, 24.0 * sy, 0.18, 0.36, 0.56, 0.94);
                                draw_bitmap_text(font, b"Host Server", px + 24.0 * sx, py + 105.0 * sy, sx, sy);
                                draw_solid_rect(px + 196.0 * sx, py + 100.0 * sy, 168.0 * sx, 24.0 * sy, 0.14, 0.22, 0.34, 0.90);
                                draw_bitmap_text(font, b"Find Servers", px + 208.0 * sx, py + 105.0 * sy, sx, sy);
                            }
                            2 => {
                                // Settings
                                let res = format!("Resolution: {}x{}", self.width, self.height);
                                let fs = format!("Fullscreen: {}", if self.sub_menu.fullscreen { "On" } else { "Off" });
                                let aud = format!("Audio: {}", self.sub_menu.audio_device);
                                let lang = format!("Language: {}", self.sub_menu.language);
                                draw_bitmap_text(font, res.as_bytes(), px + 14.0 * sx, py + 38.0 * sy, sx, sy);
                                draw_bitmap_text(font, fs.as_bytes(), px + 14.0 * sx, py + 62.0 * sy, sx, sy);
                                draw_bitmap_text(font, aud.as_bytes(), px + 14.0 * sx, py + 86.0 * sy, sx, sy);
                                draw_bitmap_text(font, lang.as_bytes(), px + 14.0 * sx, py + 110.0 * sy, sx, sy);
                                draw_solid_rect(px + 12.0 * sx, py + 140.0 * sy, 188.0 * sx, 24.0 * sy, 0.18, 0.36, 0.56, 0.94);
                                draw_bitmap_text(font, b"Toggle Fullscreen", px + 22.0 * sx, py + 145.0 * sy, sx, sy);
                            }
                            3 => {
                                // Demos
                                if self.sub_menu.demos.is_empty() {
                                    draw_bitmap_text(font, b"No .dem files found in Data/Demos", px + 14.0 * sx, py + 38.0 * sy, sx, sy);
                                } else {
                                    for (i, d) in self.sub_menu.demos.iter().enumerate().take(10) {
                                        draw_bitmap_text(font, d.as_bytes(), px + 14.0 * sx, py + (38.0 + i as f32 * 22.0) * sy, sx, sy);
                                    }
                                }
                            }
                            4 => {
                                // Profiles
                                for (i, prof) in self.sub_menu.profiles.iter().enumerate().take(8) {
                                    let ry = py + (36.0 + i as f32 * 24.0) * sy;
                                    let is_act = *prof == self.sub_menu.active_profile;
                                    if is_act {
                                        draw_solid_rect(px + 12.0 * sx, ry, pw - 24.0 * sx, 20.0 * sy, 0.24, 0.44, 0.68, 0.92);
                                    } else {
                                        draw_solid_rect(px + 12.0 * sx, ry, pw - 24.0 * sx, 20.0 * sy, 0.10, 0.14, 0.21, 0.80);
                                    }
                                    draw_bitmap_text(font, prof.as_bytes(), px + 18.0 * sx, ry + 3.0 * sy, sx, sy);
                                }
                            }
                            _ => {}
                        }
                        if !self.sub_menu.status_line.is_empty() {
                            draw_bitmap_text(
                                font,
                                self.sub_menu.status_line.as_bytes(),
                                px + 14.0 * sx,
                                py + (ph_v - 22.0) * sy,
                                sx,
                                sy,
                            );
                        }
                    }
                }
            }

            glDisable(GL_BLEND);
            SDL_GL_SwapWindow(self.window);
        }
    }
}

impl Drop for Sdl3Window {
    fn drop(&mut self) {
        unsafe {
            for tex in [self.sky, self.clouds, self.backdrop].into_iter().flatten() {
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
pub fn run_native_sdl3_window(
    title: &str,
    engine_state: &mut EngineFrameState,
) -> Result<u32, String> {
    let mut window = Sdl3Window::open(
        title,
        engine_state.display_mode.width,
        engine_state.display_mode.height,
        engine_state.display_mode.fullscreen,
        16,
        4,
    )?;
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
            window.clear_and_swap();
        },
        || start.elapsed().as_secs_f64(),
        |_| true,
    );
    Ok(loop_state.frames_run)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_sdl3_quit_window_and_input_events() {
        let mut loop_state = MainLoopState::default();
        let mut queue = InputEventQueue::default();

        let key = RawSdlEvent {
            key: SdlKeyboardEvent {
                r#type: SDL_EVENT_KEY_DOWN,
                reserved: 0,
                timestamp: 0,
                window_id: 1,
                which: 0,
                scancode: 0,
                key: b'w' as u32,
                r#mod: 1,
                raw: 0,
                down: true,
                repeat: false,
            },
        };
        apply_sdl3_event(&key, &mut loop_state, &mut queue);
        assert_eq!(
            queue.events,
            vec![QueuedInputEvent::KeyDown { key: b'w' as u32, modifiers: 1 }]
        );

        let min = RawSdlEvent {
            padding: {
                let mut buf = [0u8; 128];
                buf[..4].copy_from_slice(&SDL_EVENT_WINDOW_MINIMIZED.to_le_bytes());
                buf
            },
        };
        apply_sdl3_event(&min, &mut loop_state, &mut queue);
        assert!(loop_state.minimized);

        let quit = RawSdlEvent {
            padding: {
                let mut buf = [0u8; 128];
                buf[..4].copy_from_slice(&SDL_EVENT_QUIT.to_le_bytes());
                buf
            },
        };
        apply_sdl3_event(&quit, &mut loop_state, &mut queue);
        assert!(loop_state.quit_requested);
    }

    #[test]
    fn fire_uv_for_face_fixes_degenerate_side_walls_and_preserves_front_faces() {
        let front_tc = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5]];
        let kept = fire_uv_for_face([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], front_tc, 0.5);
        assert_eq!(kept, front_tc);

        // Extruded X-facing side wall where front/back share (u, v) = (0.25, 0.25)/(0.25, 0.75)
        let side_tc = [[0.25, 0.25], [0.25, 0.25], [0.25, 0.75]];
        let fixed = fire_uv_for_face([1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [1.0, 1.0, 0.0], side_tc, 0.5);
        let area = 0.5
            * ((fixed[1][0] - fixed[0][0]) * (fixed[2][1] - fixed[0][1])
                - (fixed[2][0] - fixed[0][0]) * (fixed[1][1] - fixed[0][1]))
                .abs();
        assert!(area > 0.05, "expected non-zero 2D UV area on side wall, got {area}");
    }
}
