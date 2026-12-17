//! Linux SDL3 window, OpenGL context, and event pump for `ShineNative`.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::engine::runtime::{
    EngineFrameState, InputEventQueue, MainLoopState, QueuedInputEvent, load_bot_definitions,
    run_main_loop,
};
use crate::renderer::fire::DeskFire;
use crate::renderer::formats::font::{FontGlyph32, FontMetrics};
use crate::renderer::formats::resource::load_named_texture_source;
use crate::renderer::formats::smd::SmdModelData;
use crate::engine::startup::Config;

const SDL_INIT_AUDIO: u32 = 0x0000_0010;
const SDL_INIT_VIDEO: u32 = 0x0000_0020;
const SDL_AUDIO_S16: u32 = 0x8010;
const SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK: u32 = 0xFFFF_FFFF;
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

const SDLK_BACKSPACE: u32 = 0x08;
const SDLK_RETURN: u32 = 0x0d;
const SDLK_TAB: u32 = 0x09;
const SDLK_ESCAPE: u32 = 0x1b;
const SDLK_SPACE: u32 = 0x20;
const SDLK_GRAVE: u32 = 0x60;
const SDLK_A: u32 = b'a' as u32;
const SDLK_C: u32 = b'c' as u32;
const SDLK_D: u32 = b'd' as u32;
const SDLK_G: u32 = b'g' as u32;
const SDLK_S: u32 = b's' as u32;
const SDLK_W: u32 = b'w' as u32;
const SDLK_F1: u32 = 0x4000_003a;
const SDLK_F6: u32 = 0x4000_003f;
const SDLK_RIGHT: u32 = 0x4000_004f;
const SDLK_LEFT: u32 = 0x4000_0050;
const SDLK_DOWN: u32 = 0x4000_0051;
const SDLK_UP: u32 = 0x4000_0052;
const SDLK_LSHIFT: u32 = 0x4000_00e1;
const SDLK_RSHIFT: u32 = 0x4000_00e5;
const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
const GL_DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
const GL_TRIANGLES: u32 = 0x0004;
const GL_QUADS: u32 = 0x0007;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_LEQUAL: u32 = 0x0203;
const GL_LESS: u32 = 0x0201;
const GL_BLEND: u32 = 0x0BE2;
const GL_ONE: u32 = 1;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_TEXTURE_WRAP_S: u32 = 0x2802;
const GL_TEXTURE_WRAP_T: u32 = 0x2803;
const GL_REPEAT: i32 = 0x2901;
const GL_NEAREST: i32 = 0x2600;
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

#[repr(C)]
#[derive(Clone, Copy)]
struct SdlAudioSpec {
    format: u32,
    channels: c_int,
    freq: c_int,
}

#[cfg(any(target_os = "linux", target_os = "emscripten"))]
#[cfg_attr(target_os = "linux", link(name = "SDL3"))]
#[cfg_attr(target_os = "emscripten", link(name = "SDL3", kind = "static"))]
unsafe extern "C" {
    fn SDL_Init(flags: u32) -> bool;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> bool;
    fn SDL_CreateWindow(title: *const c_char, w: c_int, h: c_int, flags: u64) -> *mut c_void;
    fn SDL_DestroyWindow(window: *mut c_void);
    fn SDL_SetWindowFullscreen(window: *mut c_void, fullscreen: bool) -> bool;
    fn SDL_SetWindowSize(window: *mut c_void, w: c_int, h: c_int) -> bool;
    fn SDL_GetWindowSize(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool;
    fn SDL_GetWindowSizeInPixels(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool;
    fn SDL_SetWindowRelativeMouseMode(window: *mut c_void, enabled: bool) -> bool;
    fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void;
    fn SDL_GL_DestroyContext(context: *mut c_void) -> bool;
    fn SDL_GL_SetSwapInterval(interval: c_int) -> bool;
    fn SDL_GL_SwapWindow(window: *mut c_void) -> bool;
    fn SDL_GL_GetProcAddress(proc: *const c_char) -> *mut c_void;
    fn SDL_PollEvent(event: *mut RawSdlEvent) -> bool;
    fn SDL_OpenAudioDeviceStream(
        devid: u32,
        spec: *const SdlAudioSpec,
        callback: *const c_void,
        userdata: *mut c_void,
    ) -> *mut c_void;
    fn SDL_PutAudioStreamData(stream: *mut c_void, buf: *const c_void, len: c_int) -> bool;
    fn SDL_GetAudioStreamQueued(stream: *mut c_void) -> c_int;
    fn SDL_ClearAudioStream(stream: *mut c_void) -> bool;
    fn SDL_SetAudioStreamGain(stream: *mut c_void, gain: f32) -> bool;
    fn SDL_PauseAudioStreamDevice(stream: *mut c_void) -> bool;
    fn SDL_ResumeAudioStreamDevice(stream: *mut c_void) -> bool;
    fn SDL_DestroyAudioStream(stream: *mut c_void);
}

const WINDOW_RESOLUTIONS: &[(i32, i32)] = &[
    (640, 480), (800, 600), (1024, 768), (1280, 720),
    (1280, 1024), (1600, 900), (1600, 1200), (1920, 1080),
    (2560, 1440), (3840, 2160),
];

fn next_window_resolution(width: i32, height: i32, forward: bool) -> (i32, i32) {
    let current = WINDOW_RESOLUTIONS.iter().position(|&mode| mode == (width, height));
    let index = match (current, forward) {
        (Some(i), true) => (i + 1) % WINDOW_RESOLUTIONS.len(),
        (Some(i), false) => (i + WINDOW_RESOLUTIONS.len() - 1) % WINDOW_RESOLUTIONS.len(),
        (None, true) => 0,
        (None, false) => WINDOW_RESOLUTIONS.len() - 1,
    };
    WINDOW_RESOLUTIONS[index]
}

#[cfg(test)]
#[test]
fn window_resolution_selection_wraps_and_handles_custom_sizes() {
    assert_eq!(next_window_resolution(640, 480, true), (800, 600));
    assert_eq!(next_window_resolution(640, 480, false), (3840, 2160));
    assert_eq!(next_window_resolution(3840, 2160, true), (640, 480));
    assert_eq!(next_window_resolution(1234, 567, true), (640, 480));
    assert_eq!(next_window_resolution(1234, 567, false), (3840, 2160));
}

#[cfg(target_os = "windows")]
mod win_sdl3 {
    use super::*;
    use std::sync::OnceLock;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(lp_lib_file_name: *const c_char) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
    }

    pub struct Sdl3Api {
        pub init: unsafe extern "C" fn(u32) -> bool,
        pub quit: unsafe extern "C" fn(),
        pub get_error: unsafe extern "C" fn() -> *const c_char,
        pub gl_set_attribute: unsafe extern "C" fn(c_int, c_int) -> bool,
        pub create_window: unsafe extern "C" fn(*const c_char, c_int, c_int, u64) -> *mut c_void,
        pub destroy_window: unsafe extern "C" fn(*mut c_void),
        pub set_window_fullscreen: unsafe extern "C" fn(*mut c_void, bool) -> bool,
        pub set_window_size: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> bool,
        pub get_window_size: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> bool,
        pub get_window_size_in_pixels: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> bool,
        pub set_window_relative_mouse_mode: unsafe extern "C" fn(*mut c_void, bool) -> bool,
        pub gl_create_context: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        pub gl_destroy_context: unsafe extern "C" fn(*mut c_void) -> bool,
        pub gl_set_swap_interval: unsafe extern "C" fn(c_int) -> bool,
        pub gl_swap_window: unsafe extern "C" fn(*mut c_void) -> bool,
        pub gl_get_proc_address: unsafe extern "C" fn(*const c_char) -> *mut c_void,
        pub poll_event: unsafe extern "C" fn(*mut RawSdlEvent) -> bool,
        pub open_audio_device_stream: unsafe extern "C" fn(
            u32,
            *const SdlAudioSpec,
            *const c_void,
            *mut c_void,
        ) -> *mut c_void,
        pub put_audio_stream_data: unsafe extern "C" fn(*mut c_void, *const c_void, c_int) -> bool,
        pub get_audio_stream_queued: unsafe extern "C" fn(*mut c_void) -> c_int,
        pub clear_audio_stream: unsafe extern "C" fn(*mut c_void) -> bool,
        pub set_audio_stream_gain: unsafe extern "C" fn(*mut c_void, f32) -> bool,
        pub pause_audio_stream_device: unsafe extern "C" fn(*mut c_void) -> bool,
        pub resume_audio_stream_device: unsafe extern "C" fn(*mut c_void) -> bool,
        pub destroy_audio_stream: unsafe extern "C" fn(*mut c_void),
    }

    unsafe impl Sync for Sdl3Api {}
    unsafe impl Send for Sdl3Api {}

    static SDL3_API: OnceLock<Result<Sdl3Api, String>> = OnceLock::new();

    unsafe fn sym<T: Copy>(dll: *mut c_void, name: &[u8]) -> Result<T, String> {
        let ptr = GetProcAddress(dll, name.as_ptr().cast());
        if ptr.is_null() {
            return Err(format!(
                "SDL3.dll missing export {}",
                String::from_utf8_lossy(&name[..name.len().saturating_sub(1)])
            ));
        }
        Ok(std::mem::transmute_copy(&ptr))
    }

    pub fn api() -> Result<&'static Sdl3Api, String> {
        SDL3_API
            .get_or_init(|| unsafe {
                let dll = LoadLibraryA(b"SDL3.dll\0".as_ptr().cast());
                if dll.is_null() {
                    return Err("failed to load SDL3.dll (place SDL3.dll next to ShineNative.exe)".to_string());
                }
                Ok(Sdl3Api {
                    init: sym(dll, b"SDL_Init\0")?,
                    quit: sym(dll, b"SDL_Quit\0")?,
                    get_error: sym(dll, b"SDL_GetError\0")?,
                    gl_set_attribute: sym(dll, b"SDL_GL_SetAttribute\0")?,
                    create_window: sym(dll, b"SDL_CreateWindow\0")?,
                    destroy_window: sym(dll, b"SDL_DestroyWindow\0")?,
                    set_window_fullscreen: sym(dll, b"SDL_SetWindowFullscreen\0")?,
                    set_window_size: sym(dll, b"SDL_SetWindowSize\0")?,
                    get_window_size: sym(dll, b"SDL_GetWindowSize\0")?,
                    get_window_size_in_pixels: sym(dll, b"SDL_GetWindowSizeInPixels\0")?,
                    set_window_relative_mouse_mode: sym(dll, b"SDL_SetWindowRelativeMouseMode\0")?,
                    gl_create_context: sym(dll, b"SDL_GL_CreateContext\0")?,
                    gl_destroy_context: sym(dll, b"SDL_GL_DestroyContext\0")?,
                    gl_set_swap_interval: sym(dll, b"SDL_GL_SetSwapInterval\0")?,
                    gl_swap_window: sym(dll, b"SDL_GL_SwapWindow\0")?,
                    gl_get_proc_address: sym(dll, b"SDL_GL_GetProcAddress\0")?,
                    poll_event: sym(dll, b"SDL_PollEvent\0")?,
                    open_audio_device_stream: sym(dll, b"SDL_OpenAudioDeviceStream\0")?,
                    put_audio_stream_data: sym(dll, b"SDL_PutAudioStreamData\0")?,
                    get_audio_stream_queued: sym(dll, b"SDL_GetAudioStreamQueued\0")?,
                    clear_audio_stream: sym(dll, b"SDL_ClearAudioStream\0")?,
                    set_audio_stream_gain: sym(dll, b"SDL_SetAudioStreamGain\0")?,
                    pause_audio_stream_device: sym(dll, b"SDL_PauseAudioStreamDevice\0")?,
                    resume_audio_stream_device: sym(dll, b"SDL_ResumeAudioStreamDevice\0")?,
                    destroy_audio_stream: sym(dll, b"SDL_DestroyAudioStream\0")?,
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}

#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_Init(flags: u32) -> bool {
    win_sdl3::api().map(|a| (a.init)(flags)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_Quit() {
    if let Ok(a) = win_sdl3::api() { (a.quit)(); }
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GetError() -> *const c_char {
    match win_sdl3::api() {
        Ok(a) => (a.get_error)(),
        Err(_) => b"SDL3.dll not loaded\0".as_ptr().cast(),
    }
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> bool {
    win_sdl3::api().map(|a| (a.gl_set_attribute)(attr, value)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_CreateWindow(title: *const c_char, w: c_int, h: c_int, flags: u64) -> *mut c_void {
    win_sdl3::api().map(|a| (a.create_window)(title, w, h, flags)).unwrap_or(std::ptr::null_mut())
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_DestroyWindow(window: *mut c_void) {
    if let Ok(a) = win_sdl3::api() { (a.destroy_window)(window); }
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_SetWindowFullscreen(window: *mut c_void, fullscreen: bool) -> bool {
    win_sdl3::api().map(|a| (a.set_window_fullscreen)(window, fullscreen)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_SetWindowSize(window: *mut c_void, w: c_int, h: c_int) -> bool {
    win_sdl3::api().map(|a| (a.set_window_size)(window, w, h)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GetWindowSize(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool {
    win_sdl3::api().map(|a| (a.get_window_size)(window, w, h)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GetWindowSizeInPixels(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool {
    win_sdl3::api().map(|a| (a.get_window_size_in_pixels)(window, w, h)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_SetWindowRelativeMouseMode(window: *mut c_void, enabled: bool) -> bool {
    win_sdl3::api().map(|a| (a.set_window_relative_mouse_mode)(window, enabled)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void {
    win_sdl3::api().map(|a| (a.gl_create_context)(window)).unwrap_or(std::ptr::null_mut())
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GL_DestroyContext(context: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.gl_destroy_context)(context)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GL_SetSwapInterval(interval: c_int) -> bool {
    win_sdl3::api().map(|a| (a.gl_set_swap_interval)(interval)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GL_SwapWindow(window: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.gl_swap_window)(window)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_PollEvent(event: *mut RawSdlEvent) -> bool {
    win_sdl3::api().map(|a| (a.poll_event)(event)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_OpenAudioDeviceStream(
    devid: u32,
    spec: *const SdlAudioSpec,
    callback: *const c_void,
    userdata: *mut c_void,
) -> *mut c_void {
    win_sdl3::api()
        .map(|a| (a.open_audio_device_stream)(devid, spec, callback, userdata))
        .unwrap_or(std::ptr::null_mut())
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_PutAudioStreamData(stream: *mut c_void, buf: *const c_void, len: c_int) -> bool {
    win_sdl3::api().map(|a| (a.put_audio_stream_data)(stream, buf, len)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GetAudioStreamQueued(stream: *mut c_void) -> c_int {
    win_sdl3::api().map(|a| (a.get_audio_stream_queued)(stream)).unwrap_or(0)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_ClearAudioStream(stream: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.clear_audio_stream)(stream)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_SetAudioStreamGain(stream: *mut c_void, gain: f32) -> bool {
    win_sdl3::api().map(|a| (a.set_audio_stream_gain)(stream, gain)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_PauseAudioStreamDevice(stream: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.pause_audio_stream_device)(stream)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_ResumeAudioStreamDevice(stream: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.resume_audio_stream_device)(stream)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_DestroyAudioStream(stream: *mut c_void) {
    if let Ok(a) = win_sdl3::api() { (a.destroy_audio_stream)(stream); }
}

#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
unsafe fn SDL_GL_GetProcAddress(proc_name: *const c_char) -> *mut c_void {
    win_sdl3::api().map(|a| (a.gl_get_proc_address)(proc_name)).unwrap_or(std::ptr::null_mut())
}

#[cfg_attr(target_os = "linux", link(name = "GL"))]
#[cfg_attr(target_os = "windows", link(name = "opengl32"))]
unsafe extern "system" {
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
    fn glGetString(name: u32) -> *const u8;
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

#[derive(Clone)]
struct SubWindowRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: Vec<u8>,
}

struct SingleMission {
    map: Vec<u8>,
    desc_map: Vec<u8>,
    task_type: Vec<u8>,
    profile: Vec<u8>,
    score_limit: Option<i32>,
    description: Vec<u8>,
    bots: [Vec<Vec<u8>>; 4],
}

fn mission_progress_key(mission: &SingleMission) -> &[u8] {
    if mission.profile.is_empty() { &mission.map } else { &mission.profile }
}

fn native_progress_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME").filter(|p| Path::new(p).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    base.map(|p| p.join("ShineNative").join("mission-unlocks"))
}

fn mission_unlock_path(dir: &Path, key: &[u8]) -> PathBuf {
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    dir.join(format!("{hex}.unlocked"))
}

fn persist_mission_unlock(dir: &Path, key: &[u8]) -> std::io::Result<()> {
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
fn mission_bot_roster(mission: &SingleMission, skill: usize) -> &[Vec<u8>] {
    &mission.bots[skill.min(2)]
}

struct SinglePlayerLayout {
    mission_label_x: f32,
    mission_label_y: f32,
    mission_label: Vec<u8>,
    preview_x: f32,
    preview_y: f32,
    name_x: f32,
    name_y: f32,
    type_x: f32,
    type_y: f32,
    skill_label_x: f32,
    skill_label_y: f32,
    skill_label: Vec<u8>,
    skill_x: f32,
    skill_y: f32,
    skill_w: f32,
    desc_x: f32,
    desc_y: f32,
    desc_w: f32,
    prev_btn: MenuButton,
    next_btn: MenuButton,
    start_btn: MenuButton,
    close_btn: MenuButton,
}

struct WelcomeLayout {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: Vec<u8>,
    heading_x: f32,
    heading_y: f32,
    heading: Vec<u8>,
    text1_x: f32,
    text1_y: f32,
    text1_w: f32,
    text1: Vec<u8>,
    text2_x: f32,
    text2_y: f32,
    text2_w: f32,
    text2: Vec<u8>,
    cb_x: f32,
    cb_y: f32,
    cb_w: f32,
    cb_h: f32,
    cb_label: Vec<u8>,
    ok_btn: MenuButton,
}

struct PauseMenuLayout {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: Vec<u8>,
    buttons: [MenuButton; 4], // 0: Resume, 1: To Menu, 2: Settings, 3: Quit
}

struct MenuLayout {
    win_x: f32,
    win_y: f32,
    win_w: f32,
    win_h: f32,
    win_title: Vec<u8>,
    buttons: Vec<MenuButton>,
    console_button: MenuButton,
    sub_windows: [SubWindowRect; 5],
    settings_buttons: Vec<MenuButton>,
    single_player: SinglePlayerLayout,
    welcome: WelcomeLayout,
    pause_menu: PauseMenuLayout,
}

struct SubMenuData {
    maps: Vec<String>,
    missions: Vec<SingleMission>,
    selected_mission: usize,
    unlocked_missions: std::collections::HashSet<Vec<u8>>,
    bot_skill: usize,
    bot_names: Vec<String>,
    demos: Vec<String>,
    selected_demo: usize,
    demo_timedemo: bool,
    profiles: Vec<String>,
    active_profile: String,
    language: String,
    fullscreen: bool,
    status_line: String,
}

#[derive(Clone, Copy, Debug)]
struct DisplaySettings {
    vsync: bool,
    linear_filter: bool,
    lightmaps: bool,
    fov: i32,
    brightness: i32,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self { vsync: true, linear_filter: true, lightmaps: true, fov: 75, brightness: 100 }
    }
}

impl DisplaySettings {
    fn from_shine_ini(cfg: &Config) -> Self {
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
            // Shine.ini gamma defaults around 1.0..1.8; map 1.0 -> 100%, 1.8 -> 120%, clamped to 50..150.
            let pct = (100.0 + (g - 1.0) * 25.0).round() as i32;
            settings.brightness = pct.clamp(50, 150);
        }
        settings
    }

    fn parse(bytes: &[u8]) -> Self {
        Self::parse_with_default(bytes, Self::default())
    }

    fn parse_with_default(bytes: &[u8], mut settings: Self) -> Self {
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
        settings
    }

    fn serialize(self) -> String {
        format!("[Display]\nVSync={}\nLinearFilter={}\nLightmaps={}\nFOV={}\nBrightness={}\n",
            u8::from(self.vsync), u8::from(self.linear_filter), u8::from(self.lightmaps),
            self.fov, self.brightness)
    }
}

fn parse_ini_flag(bytes: &[u8], default: bool) -> bool {
    let Ok(s) = std::str::from_utf8(bytes) else { return default };
    let trimmed = s.trim();
    if let Ok(v) = trimmed.parse::<f32>() && v.is_finite() {
        return v != 0.0;
    }
    default
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AdvancedGraphicsSettings {
    // Top 9 rows x 2 columns (Yes/No) matching RendWnd / Interface.ini RWL1..RWL24
    sky_texture: bool,          // [Render] SkyFlat (0=Yes, 1=No)
    lens_flares: bool,          // [Render] SunFlares (1=Yes, 0=No)
    coronas: bool,              // [Render] Coronas (1=Yes, 0=No)
    bump_mapping: bool,         // [Render] UseBumpmap (1=Yes, 0=No)
    portals: bool,              // [Render] NoPortals (0=Yes, 1=No)
    light_styles: bool,         // [Render] nolightstyles (0=Yes, 1=No)
    tex_procedures: bool,       // [Render] texprocedures (1=Yes, 0=No)
    show_fog: bool,             // [Render] NoFog (0=Yes, 1=No)
    detail_textures: bool,      // [Render] DetailTextures (1=Yes, 0=No)
    dynamic_lights: bool,       // [Render] DynamicLights (1=Yes, 0=No)
    model_lighting: bool,       // [Render] nolightcalc (0=Yes, 1=No)
    mip_mapping: bool,          // [Direct3D] usemipmapping / [OpenGL] texturefilter
    compressed_textures: bool,  // [Render] CompressTextures (1=Yes, 0=No)
    enhanced_shadows: bool,     // [Render] Shadows (1=Yes, 0=No)
    anisotropic_filtering: bool,// [Render] Texture_Filter_Anisotropic (1=Yes, 0=No)
    particles: bool,            // [Render] NoParticles (0=Yes, 1=No)
    trees: bool,                // [Render] Trees (1=Yes, 0=No)
    hw_lights: bool,            // [Render] HWLights (1=Yes, 0=No)
    // Bottom 6 rows (multi-choice)
    mipmap_quality_high: bool,  // [Render] SimpleMipmaps (0=High, 1=Low)
    texture_quality_high: bool, // [Render] texresolution (1=High, 0=Low)
    trilinear_filter: bool,     // [OpenGL] texturefilter == GL_LINEAR_MIPMAP_LINEAR
    world_detail: u8,           // [Render] CurveSubdivisions (2=High/0, 4=Medium/1, 6=Low/2)
    fog_quality_high: bool,     // [Render] FogNoTess (0=High, 1=Low)
    sky_quality_high: bool,     // [Render] SkyQuality (1=High, 0=Low)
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
    fn from_shine_ini(cfg: &Config) -> Self {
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
            2 => 0,
            4 => 1,
            _ => 2,
        };
        s.fog_quality_high = !flag(b"Render", b"FogNoTess", !s.fog_quality_high);
        s.sky_quality_high = flag(b"Render", b"SkyQuality", s.sky_quality_high);
        s
    }

    fn parse_with_default(bytes: &[u8], mut s: Self) -> Self {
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
            && v <= 2
        {
            s.world_detail = v;
        }
        s.fog_quality_high = b(b"FogQualityHigh", s.fog_quality_high);
        s.sky_quality_high = b(b"SkyQualityHigh", s.sky_quality_high);
        s
    }

    fn serialize(self) -> String {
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

fn native_advanced_graphics_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("advanced_graphics.ini"))
}

fn save_advanced_graphics_settings(path: &Path, settings: AdvancedGraphicsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GameOptionsSettings {
    target_id: bool,          // [Client] Identitytarget
    bullet_marks: bool,       // [ClientGame] NoMarks (0=Yes, 1=No)
    show_fps: bool,           // [Screen] drawfps
    always_run: bool,         // [Client] AlwaysRun
    show_blood: bool,         // [ClientGame] Blood
    simple_items: bool,       // [ClientGame] IconItems
    show_weapon: bool,        // [View] DrawGun
    shell_ejection: bool,     // [ClientGame] cartridgeCaseTime (!=0 = Yes)
    gibs: bool,               // [ClientGame] Gibs
    water_splashes: bool,     // [ClientGame] nosplash (0=Yes, 1=No)
    show_shadows: bool,       // [ClientGame] noshadows (0=Yes, 1=No)
    smoke_trails: bool,       // [ClientGame] smoketrail (!=0 = Yes)
    auto_switch_weapon: bool, // [Client] autoswitch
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
    fn from_shine_ini(cfg: &Config) -> Self {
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

    fn parse_with_default(bytes: &[u8], mut s: Self) -> Self {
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

    fn serialize(self) -> String {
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

fn native_game_options_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("game_options.ini"))
}

fn save_game_options_settings(path: &Path, settings: GameOptionsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

fn native_display_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("display.ini"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SkinDefinition {
    model: Vec<u8>,
    color: i32,
}

fn parse_skins_ini(bytes: &[u8]) -> Vec<SkinDefinition> {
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
        skins.push(SkinDefinition { model, color });
    }
    skins
}

#[derive(Clone, Debug)]
struct PlayerSetupSettings {
    name: String,
    model: Vec<u8>,
    color: i32,
    crosshair_type: u8,
}

impl PlayerSetupSettings {
    fn from_shine_ini(cfg: &Config) -> Self {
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

    fn parse_with_default(bytes: &[u8], defaults: Self) -> Self {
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

    fn serialize(&self) -> String {
        format!(
            "[Client]\nname={}\nmodel={}\ncolor={}\ncrosshairetype={}\n",
            self.name,
            String::from_utf8_lossy(&self.model),
            self.color,
            self.crosshair_type
        )
    }
}

fn native_player_setup_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("player.ini"))
}

fn save_player_setup_settings(path: &Path, settings: &PlayerSetupSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

fn save_display_settings(path: &Path, settings: DisplaySettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

#[derive(Clone, Copy, Debug)]
struct AudioSettings {
    music: u8,
    effects: u8,
    muted: bool,
    sound_3d: bool,
    reverse_stereo: bool,
    cd_audio: bool,
}

impl AudioSettings {
    fn parse(bytes: &[u8], defaults: Self) -> Self {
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

    fn serialize(self) -> String {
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

    fn effective(self, volume: u8) -> f32 {
        if self.muted { 0.0 } else { f32::from(volume) / 100.0 }
    }

    fn effective_music(self) -> f32 {
        if self.muted || !self.cd_audio { 0.0 } else { f32::from(self.music) / 100.0 }
    }
}

fn sound_settings_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(12.0..=248.0).contains(&x) || y < 60.0 { return None; }
    let row = ((y - 60.0) / 28.0) as usize;
    if row >= 6 || (y - 60.0) % 28.0 > 24.0 { return None; }
    Some((row, x >= 130.0))
}

fn native_audio_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("audio.ini"))
}

fn save_audio_settings(path: &Path, settings: AudioSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

fn audio_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(12.0..=248.0).contains(&x) || y < 60.0 { return None; }
    let row = ((y - 60.0) / 28.0) as usize;
    if row >= 3 || (y - 60.0) % 28.0 > 24.0 { return None; }
    Some((row, x >= 130.0))
}

#[derive(Clone, Copy, Debug)]
struct ControlsSettings {
    sensitivity: u16,
    invert_y: bool,
    capture_mouse: bool,
    keys: [u32; 6],
}

const BIND_NAMES: [&str; 6] = ["Forward", "Backward", "Left", "Right", "Jump", "Fly down"];
const BIND_KEYS: [&[u8]; 6] = [b"Forward", b"Backward", b"Left", b"Right", b"Jump", b"FlyDown"];
const DEFAULT_BINDINGS: [u32; 6] = [SDLK_W, SDLK_S, SDLK_A, SDLK_D, SDLK_SPACE, SDLK_C];

fn bindable_key(key: u32) -> bool {
    (u32::from(b'a')..=u32::from(b'z')).contains(&key) || key == SDLK_SPACE
}

fn binding_label(key: u32) -> String {
    if key == SDLK_SPACE { "Space".into() } else { (key as u8 as char).to_ascii_uppercase().to_string() }
}

impl Default for ControlsSettings {
    fn default() -> Self {
        Self { sensitivity: 100, invert_y: false, capture_mouse: true, keys: DEFAULT_BINDINGS }
    }
}

impl ControlsSettings {
    fn parse(bytes: &[u8]) -> Self {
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

    fn serialize(self) -> String {
        let mut text = format!("[Controls]\nSensitivity={}\nInvertY={}\nCaptureMouse={}\n",
            self.sensitivity, u8::from(self.invert_y), u8::from(self.capture_mouse));
        for (name, key) in BIND_KEYS.iter().zip(self.keys) {
            text.push_str(&format!("{}={key}\n", std::str::from_utf8(name).unwrap()));
        }
        text
    }

    fn rebind(&mut self, action: usize, key: u32) {
        if let Some(other) = self.keys.iter().position(|&old| old == key) {
            self.keys.swap(action, other);
        } else {
            self.keys[action] = key;
        }
    }

    fn look(self, yaw: f32, pitch: f32, dx: f32, dy: f32) -> (f32, f32) {
        let scale = 0.22 * f32::from(self.sensitivity) / 100.0;
        let vertical = if self.invert_y { -dy } else { dy };
        ((yaw - dx * scale) % 360.0, (pitch - vertical * scale).clamp(-89.0, 89.0))
    }
}

fn native_controls_settings_path() -> Option<PathBuf> {
    native_progress_dir()?.parent().map(|dir| dir.join("controls.ini"))
}

fn save_controls_settings(path: &Path, settings: ControlsSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    std::fs::write(path, settings.serialize())
}

// The display panel has seven 24-pixel rows, each with a small gap.
fn display_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(12.0..=248.0).contains(&x) || y < 32.0 { return None; }
    let row = ((y - 32.0) / 28.0) as usize;
    if row >= 7 || (y - 32.0) % 28.0 > 24.0 { return None; }
    Some((row, x >= 130.0))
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

    let profile_file = format!("{active_profile}.ini");
    let shine_bytes = std::fs::read(&profile_file)
        .or_else(|_| std::fs::read("Shine.ini"))
        .unwrap_or_default();
    let shine_cfg = Config::parse_text(&shine_bytes).unwrap_or_else(|_| Config::parse_text(b"").unwrap());
    let language = shine_cfg
        .get(b"Engine", b"Language")
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_else(|| "English".to_string());

    let scripts_dir = find_data_subdir("Scripts");
    let mut missions = parse_single_missions(scripts_dir.as_deref());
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
                score_limit: None,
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

    SubMenuData {
        maps,
        missions,
        selected_mission: 0,
        unlocked_missions,
        bot_skill: 1,
        bot_names,
        demos,
        selected_demo: 0,
        demo_timedemo: false,
        profiles,
        active_profile,
        language,
        fullscreen,
        status_line: String::new(),
    }
}

fn read_script_file_ci(scripts_dir: &Path, filename: &str) -> Option<Vec<u8>> {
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

fn trim_ascii_bytes(mut bytes: &[u8]) -> &[u8] {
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

fn extract_quoted_or_eq_bytes(line: &[u8]) -> Option<&[u8]> {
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

fn strip_comment_bytes(line: &[u8]) -> &[u8] {
    for i in 0..line.len().saturating_sub(1) {
        if line[i] == b'/' && line[i + 1] == b'/' {
            return trim_ascii_bytes(&line[..i]);
        }
    }
    trim_ascii_bytes(line)
}

fn parse_single_missions(scripts_dir: Option<&Path>) -> Vec<SingleMission> {
    let Some(dir) = scripts_dir else { return Vec::new() };
    let Some(bytes) = read_script_file_ci(dir, "SingleRules.scr") else { return Vec::new() };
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
                score_limit: None,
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
                    let limits = profiles.iter().find(|(name, _, _)| name.eq_ignore_ascii_case(&m.profile));
                    m.score_limit = limits.and_then(|(_, frag, capture)| {
                        if m.task_type.eq_ignore_ascii_case(b"CTF") { *capture } else { *frag }
                    });
                    missions.push(current.take().unwrap());
                } else {
                    current = None;
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix(b"Description") {
                if let Some(file) = extract_quoted_or_eq_bytes(rest) {
                    let file_str = String::from_utf8_lossy(file);
                    if let Some(desc_bytes) = read_script_file_ci(dir, &file_str) {
                        let cleaned: Vec<u8> = desc_bytes.into_iter().filter(|&b| b != b'\r').collect();
                        m.description = trim_ascii_bytes(&cleaned).to_vec();
                    }
                }
            } else if let Some(rest) = line.strip_prefix(b"TaskType") {
                if let Some(tt) = extract_quoted_or_eq_bytes(rest) {
                    m.task_type = tt.to_vec();
                }
            } else if let Some(rest) = line.strip_prefix(b"Profile") {
                if let Some(profile) = extract_quoted_or_eq_bytes(rest) {
                    m.profile = profile.to_vec();
                }
            } else if let Some(rest) = line.strip_prefix(b"Map") {
                if let Some(map) = extract_quoted_or_eq_bytes(rest) {
                    m.map = map.to_vec();
                }
            } else if let Some(rest) = line.strip_prefix(b"DescMap") {
                if let Some(dm) = extract_quoted_or_eq_bytes(rest) {
                    m.desc_map = dm.to_vec();
                }
            } else if let Some(rest) = line.strip_prefix(b"BotEasy") {
                if let Some(b) = extract_quoted_or_eq_bytes(rest) {
                    m.bots[0].push(b.to_vec());
                }
            } else if let Some(rest) = line.strip_prefix(b"BotMedium") {
                if let Some(b) = extract_quoted_or_eq_bytes(rest) {
                    m.bots[1].push(b.to_vec());
                }
            } else if let Some(rest) = line.strip_prefix(b"BotHard") {
                if let Some(b) = extract_quoted_or_eq_bytes(rest) {
                    m.bots[2].push(b.to_vec());
                }
            } else if let Some(rest) = line.strip_prefix(b"BotImpossible") {
                if let Some(b) = extract_quoted_or_eq_bytes(rest) {
                    m.bots[3].push(b.to_vec());
                }
            }
        }
    }
    missions
}

// Profile sections use both inline and multiline Vars (...) forms.
fn parse_mission_limits(bytes: &[u8]) -> Vec<(Vec<u8>, Option<i32>, Option<i32>)> {
    let mut profiles: Vec<(Vec<u8>, Option<i32>, Option<i32>)> = Vec::new();
    let mut current: Option<usize> = None;
    for raw in bytes.split(|&b| b == b'\n') {
        let line = strip_comment_bytes(raw);
        if let Some(rest) = line.strip_prefix(b".Profile") {
            current = extract_quoted_or_eq_bytes(rest).map(|name| {
                profiles.push((name.to_vec(), None, None));
                profiles.len() - 1
            });
        } else if line.starts_with(b".Task") {
            current = None;
        } else if let Some(index) = current {
            let words: Vec<_> = line.split(|b: &u8| b.is_ascii_whitespace() || matches!(b, b'(' | b')' | b'='))
                .filter(|s| !s.is_empty()).collect();
            for pair in words.windows(2) {
                let value = std::str::from_utf8(pair[1]).ok().and_then(|s| s.parse::<i32>().ok()).filter(|v| *v > 0);
                if pair[0].eq_ignore_ascii_case(b"FragLimit") { profiles[index].1 = value; }
                if pair[0].eq_ignore_ascii_case(b"CaptureLimit") { profiles[index].2 = value; }
            }
        }
    }
    profiles
}

fn wrap_text_lines(text: &[u8], max_chars: usize) -> Vec<Vec<u8>> {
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

fn parse_ini_f32(cfg: &Config, section: &[u8], key: &[u8], default: f32) -> f32 {
    cfg.get(section, key)
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn read_bin_file(name: &str) -> Vec<u8> {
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

fn load_menu_layout(win_h_px: i32) -> MenuLayout {
    let bytes = read_bin_file("Interface.ini");
    let cfg = Config::parse_text_lenient(&bytes);
    let strings_bytes = read_bin_file("Strings.ini");
    let strings_cfg = Config::parse_text_lenient(&strings_bytes);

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
            let rel_x = parse_ini_i32(&cfg, sec, b"X", dx) as f32;
            let x = win_x + rel_x;
            let y = win_y + 20.0 + parse_ini_i32(&cfg, sec, b"Y", dy) as f32;
            let raw_w = parse_ini_i32(&cfg, sec, b"W", 172) as f32;
            let w = raw_w.min((win_w - rel_x * 2.0).max(40.0));
            let h = parse_ini_i32(&cfg, sec, b"H", 21) as f32;
            let label = cfg.get(sec, b"Text").unwrap_or(fallback).to_vec();
            MenuButton { x, y, w, h, label, is_quit }
        })
        .collect();

    let load_win = |sec: &[u8], fx: i32, fy: i32, fw: i32, fh: i32, ftitle: &[u8]| SubWindowRect {
        x: parse_ini_i32(&cfg, sec, b"X", fx) as f32,
        y: parse_ini_i32(&cfg, sec, b"Y", fy) as f32,
        w: parse_ini_i32(&cfg, sec, b"W", fw) as f32,
        h: parse_ini_i32(&cfg, sec, b"H", fh) as f32,
        title: cfg.get(sec, b"Text").unwrap_or(ftitle).to_vec(),
    };
    let sub_windows = [
        load_win(b"SGWnd", 62, 32, 490, 420, b"Single Player"),
        load_win(b"MGWnd", 20, 20, 600, 440, b"Multiplayer"),
        load_win(b"SetWnd", 62, 32, 270, 200, b"Settings"),
        load_win(b"DMWnd", 32, 62, 310, 310, b"Demos"),
        load_win(b"AboutWnd", 100, 100, 300, 140, b"About / Profile"),
    ];
    let set_win = &sub_windows[2];
    let set_defs: [(&[u8], &[u8], i32); 7] = [
        (b"SBCont", b"Controls", 0),
        (b"SBSound", b"Sound", 25),
        (b"SBDisp", b"Display", 50),
        (b"SBGameOpt", b"Game Options", 75),
        (b"SBPlSet", b"Player Setup", 100),
        (b"NetworkSetup", b"Network", 125),
        (b"CGSB", b"GS Calibration", 150),
    ];
    let settings_buttons = set_defs
        .iter()
        .map(|&(sec, fallback, dy)| MenuButton {
            x: set_win.x + parse_ini_i32(&cfg, sec, b"X", 10) as f32,
            y: set_win.y + 24.0 + parse_ini_i32(&cfg, sec, b"Y", dy) as f32,
            w: parse_ini_i32(&cfg, sec, b"W", 250) as f32,
            h: parse_ini_i32(&cfg, sec, b"H", 21) as f32,
            label: cfg.get(sec, b"Text").unwrap_or(fallback).to_vec(),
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
    let sg_btn = |sec: &[u8], fallback: &[u8], fx: i32, fy: i32, fw: i32, fh: i32| MenuButton {
        x: sg_win.x + parse_ini_i32(&cfg, sec, b"X", fx) as f32,
        y: sg_win.y + 24.0 + parse_ini_i32(&cfg, sec, b"Y", fy) as f32,
        w: parse_ini_i32(&cfg, sec, b"W", fw) as f32,
        h: parse_ini_i32(&cfg, sec, b"H", fh) as f32,
        label: cfg.get(sec, b"Text").unwrap_or(fallback).to_vec(),
        is_quit: false,
    };
    let close_w = parse_ini_i32(&cfg, b"Standart", b"CloseW", 60) as f32;
    let close_x_off = parse_ini_i32(&cfg, b"Standart", b"CloseX", 71) as f32;
    let single_player = SinglePlayerLayout {
        mission_label_x: sg_win.x + parse_ini_i32(&cfg, b"MM", b"X", 10) as f32,
        mission_label_y: sg_win.y + 24.0 + parse_ini_i32(&cfg, b"MM", b"Y", 0) as f32,
        mission_label: cfg.get(b"MM", b"Text").unwrap_or(b"Mission").to_vec(),
        preview_x: sg_win.x + parse_ini_i32(&cfg, b"MP", b"X", 10) as f32,
        preview_y: sg_win.y + 24.0 + parse_ini_i32(&cfg, b"MP", b"Y", 20) as f32,
        name_x: sg_win.x + parse_ini_i32(&cfg, b"MN", b"X", 120) as f32,
        name_y: sg_win.y + 24.0 + parse_ini_i32(&cfg, b"MN", b"Y", 20) as f32,
        type_x: sg_win.x + parse_ini_i32(&cfg, b"MA", b"X", 100) as f32,
        type_y: sg_win.y + 24.0 + parse_ini_i32(&cfg, b"MA", b"Y", 40) as f32,
        skill_label_x: sg_win.x + parse_ini_i32(&cfg, b"GL", b"X", 320) as f32,
        skill_label_y: sg_win.y + 24.0 + parse_ini_i32(&cfg, b"GL", b"Y", 0) as f32,
        skill_label: cfg.get(b"GL", b"Text").unwrap_or(b"Bot Skill").to_vec(),
        skill_x: sg_win.x + parse_ini_i32(&cfg, b"GLRB", b"X", 320) as f32,
        skill_y: sg_win.y + 24.0 + parse_ini_i32(&cfg, b"GLRB", b"Y", 15) as f32,
        skill_w: parse_ini_i32(&cfg, b"GLRB", b"W", 100) as f32,
        desc_x: sg_win.x + parse_ini_i32(&cfg, b"MMiss", b"X", 10) as f32,
        desc_y: sg_win.y + 24.0 + parse_ini_i32(&cfg, b"MMiss", b"Y", 120) as f32,
        desc_w: parse_ini_i32(&cfg, b"MMiss", b"W", 460) as f32,
        prev_btn: sg_btn(b"PM", b"Previous", 10, 335, 150, 21),
        next_btn: sg_btn(b"NM", b"Next", 170, 335, 150, 21),
        start_btn: sg_btn(b"SGSB", b"Start", 10, 370, 400, 21),
        close_btn: MenuButton {
            x: sg_win.x + sg_win.w - close_x_off,
            y: sg_win.y + sg_win.h - 27.0,
            w: close_w,
            h: 21.0,
            label: b"Close".to_vec(),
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
    let ig_title = cfg.get(b"IGWnd", b"Text").unwrap_or(b"Menu hry").to_vec();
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
            ig_btn(b"IGRB", b"Zp\xect do hry", 0, false),
            ig_btn(b"IGRL", b"Do Menu", 1, false),
            ig_btn(b"IGRC", b"Nastaven\xed", 2, false),
            ig_btn(b"IGRQ", b"P\xf8eru\x9ait", 3, true),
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

#[derive(Clone, Copy)]
struct TextureUploadOptions {
    half_resolution: bool,
    generate_mipmaps: bool,
    simple_mipmaps: bool,
    compressed: bool,
}

fn downsample_rgba_2x2(pixels: &[[u8; 4]], width: u32, height: u32) -> (Vec<[u8; 4]>, u32, u32) {
    let w = width as usize;
    let h = height as usize;
    let nw = (w >> 1).max(1);
    let nh = (h >> 1).max(1);
    let mut out = vec![[0u8; 4]; nw * nh];
    for y in 0..nh {
        let sy = (y * 2).min(h - 1);
        let sy1 = (sy + 1).min(h - 1);
        for x in 0..nw {
            let sx = (x * 2).min(w - 1);
            let sx1 = (sx + 1).min(w - 1);
            let p00 = pixels[sy * w + sx];
            let p10 = pixels[sy * w + sx1];
            let p01 = pixels[sy1 * w + sx];
            let p11 = pixels[sy1 * w + sx1];
            let dst = &mut out[y * nw + x];
            for c in 0..4 {
                let sum = u16::from(p00[c]) + u16::from(p10[c]) + u16::from(p01[c]) + u16::from(p11[c]);
                dst[c] = (sum >> 2) as u8;
            }
        }
    }
    (out, nw as u32, nh as u32)
}

fn downsample_rgba_3x3_weighted(pixels: &[[u8; 4]], width: u32, height: u32) -> (Vec<[u8; 4]>, u32, u32) {
    const KERNEL: [u32; 9] = [1, 2, 1, 2, 4, 2, 1, 2, 1];
    let w = width as usize;
    let h = height as usize;
    let nw = (w >> 1).max(1);
    let nh = (h >> 1).max(1);
    let mut out = vec![[0u8; 4]; nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            let mut ki = 0usize;
            for dy in 0..3 {
                let sy = (h + y * 2 + dy - 1) % h;
                for dx in 0..3 {
                    let sx = (w + x * 2 + dx - 1) % w;
                    let p = pixels[sy * w + sx];
                    let kw = KERNEL[ki];
                    ki += 1;
                    for c in 0..4 {
                        acc[c] += u32::from(p[c]) * kw;
                    }
                }
            }
            let dst = &mut out[y * nw + x];
            for c in 0..4 {
                dst[c] = (acc[c] >> 4) as u8;
            }
        }
    }
    (out, nw as u32, nh as u32)
}

type GlCompressedTexImage2DFn = unsafe extern "system" fn(
    target: u32,
    level: c_int,
    internalformat: c_int,
    width: c_int,
    height: c_int,
    border: c_int,
    image_size: c_int,
    data: *const c_void,
);

unsafe fn compressed_tex_image_2d_fn() -> Option<GlCompressedTexImage2DFn> {
    let ext_ptr = unsafe { glGetString(0x1F03) }; // GL_EXTENSIONS
    if ext_ptr.is_null() {
        return None;
    }
    let exts = unsafe { CStr::from_ptr(ext_ptr.cast()) }.to_string_lossy();
    if !exts.split_whitespace().any(|e| e == "GL_EXT_texture_compression_s3tc") {
        return None;
    }
    for name in [b"glCompressedTexImage2D\0".as_slice(), b"glCompressedTexImage2DARB\0".as_slice()] {
        let ptr = unsafe { SDL_GL_GetProcAddress(name.as_ptr().cast()) };
        if !ptr.is_null() {
            return Some(unsafe { std::mem::transmute::<*mut c_void, GlCompressedTexImage2DFn>(ptr) });
        }
    }
    None
}

fn upload_rgba_texture(textures_dir: &Path, name: &[u8], repeat: bool) -> Option<GlTexture> {
    upload_rgba_texture_with_options(
        textures_dir,
        name,
        repeat,
        TextureUploadOptions {
            half_resolution: false,
            generate_mipmaps: false,
            simple_mipmaps: false,
            compressed: false,
        },
    )
}

fn upload_rgba_texture_with_options(
    textures_dir: &Path,
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Option<GlTexture> {
    const ARCHIVE_LIMIT: u64 = 32 * 1024 * 1024;
    const TEXTURE_LIMIT: usize = 8 * 1024 * 1024;
    let tex = match load_named_texture_source(textures_dir, name, ARCHIVE_LIMIT, TEXTURE_LIMIT) {
        Ok(tex) => tex,
        Err(err) => {
            eprintln!("Shine: texture '{}' load failed: {err}", String::from_utf8_lossy(name));
            return None;
        }
    };
    let (mut pixels, mut w, mut h) = if opts.half_resolution && (tex.width > 1 || tex.height > 1) {
        downsample_rgba_2x2(&tex.pixels, tex.width, tex.height)
    } else {
        (tex.pixels, tex.width, tex.height)
    };
    let out_w = w;
    let out_h = h;
    let mut id = 0u32;
    let internal_format = if opts.compressed { 0x84EE } else { GL_RGBA as c_int }; // GL_COMPRESSED_RGBA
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
        let mut uploaded_compressed = false;
        if let Some(comp) = tex.compressed.as_ref().filter(|_| !opts.half_resolution) {
            if let Some(gl_compressed_tex_image_2d) = compressed_tex_image_2d_fn() {
                let mut offset = 0usize;
                let mut cw = tex.width as i32;
                let mut ch = tex.height as i32;
                let mut level = 0 as c_int;
                let block_bytes = comp.format.block_bytes();
                let gl_fmt = comp.format.gl_internal_format() as c_int;
                while (cw > 0 || ch > 0) && offset < comp.mip_data.len() {
                    let mw = cw.max(1);
                    let mh = ch.max(1);
                    let size = ((mw as usize + 3) >> 2) * ((mh as usize + 3) >> 2) * block_bytes;
                    if offset + size > comp.mip_data.len() {
                        break;
                    }
                    gl_compressed_tex_image_2d(
                        GL_TEXTURE_2D,
                        level,
                        gl_fmt,
                        mw,
                        mh,
                        0,
                        size as c_int,
                        comp.mip_data[offset..offset + size].as_ptr().cast(),
                    );
                    uploaded_compressed = true;
                    if !opts.generate_mipmaps || comp.no_mipmaps {
                        break;
                    }
                    offset += size;
                    level += 1;
                    cw >>= 1;
                    ch >>= 1;
                }
            }
        }
        if !uploaded_compressed {
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                internal_format,
                w as c_int,
                h as c_int,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                pixels.as_ptr().cast(),
            );
            if opts.generate_mipmaps {
                let mut level = 1 as c_int;
                while w > 1 || h > 1 {
                    let (next_pixels, nw, nh) = if opts.simple_mipmaps {
                        downsample_rgba_2x2(&pixels, w, h)
                    } else {
                        downsample_rgba_3x3_weighted(&pixels, w, h)
                    };
                    pixels = next_pixels;
                    w = nw;
                    h = nh;
                    glTexImage2D(
                        GL_TEXTURE_2D,
                        level,
                        internal_format,
                        w as c_int,
                        h as c_int,
                        0,
                        GL_RGBA,
                        GL_UNSIGNED_BYTE,
                        pixels.as_ptr().cast(),
                    );
                    level += 1;
                }
            }
        }
    }
    Some(GlTexture {
        id,
        width: out_w,
        height: out_h,
    })
}

fn load_bitmap_font(textures_dir: &Path, system_dir: &Path) -> Option<BitmapFont> {
    let texture = upload_rgba_texture(textures_dir, b"interface/font_menu", false)?;
    unsafe {
        glBindTexture(GL_TEXTURE_2D, texture.id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    }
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

unsafe fn draw_tinted_textured_rect(
    tex: GlTexture,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    color: [f32; 4],
) {
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, tex.id);
    glColor4f(color[0], color[1], color[2], color[3]);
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

unsafe fn draw_textured_rect(tex: GlTexture, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, alpha: f32) {
    draw_tinted_textured_rect(tex, x, y, w, h, u0, v0, u1, v1, [1.0, 1.0, 1.0, alpha]);
}

unsafe fn draw_ctf_hud_flag_icon(iface: GlTexture, x: f32, y: f32, size_scale: f32, color: [f32; 4]) {
    // Source rect (7, 94, 29, 28) in Interface/iface (`ClientDrawTimedHudAndTeamIndicators` 0x10023e20).
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    draw_tinted_textured_rect(
        iface,
        x,
        y,
        29.0 * size_scale,
        28.0 * size_scale,
        7.0 / tw,
        94.0 / th,
        36.0 / tw,
        122.0 / th,
        color,
    );
}

/// Tactical body-region HUD diagram and medipack active icon (`ClientDrawHudAtlasIcon` `0x10022ff0`).
unsafe fn draw_tactical_body_diagram_hud(
    iface: GlTexture,
    win_w: f32,
    win_h: f32,
    organ_bits: u32,
    tactical_mode: bool,
    blink_on: bool,
) {
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    let draw_part = |dx: f32, dy: f32, sx: f32, sy: f32, pw: f32, ph: f32, color: [f32; 4]| {
        draw_tinted_textured_rect(
            iface,
            dx,
            dy,
            pw,
            ph,
            sx / tw,
            sy / th,
            (sx + pw) / tw,
            (sy + ph) / th,
            color,
        );
    };
    if tactical_mode {
        let x_base = win_w - 60.0;
        let y_base = 100.0;
        let region_style = |bits: u32| -> Option<[f32; 4]> {
            let v = bits & 7;
            if !blink_on && v >= 4 {
                return None;
            }
            let color = if (v & 1) != 0 {
                [0.3, 0.3, 0.0, 0.4]
            } else if (v & 2) != 0 {
                [0.3, 0.0, 0.0, 0.4]
            } else {
                [0.3, 0.3, 0.3, 0.4]
            };
            Some(color)
        };
        if let Some(col) = region_style(organ_bits >> 9) {
            draw_part(win_w - 41.0, y_base, 194.0, 63.0, 19.0, 22.0, col);
        }
        if let Some(col) = region_style(organ_bits) {
            draw_part(x_base + 5.0, y_base + 20.0, 180.0, 85.0, 47.0, 39.0, col);
            draw_part(x_base + 14.0, y_base + 59.0, 189.0, 125.0, 29.0, 19.0, col);
        }
        if let Some(col) = region_style(organ_bits >> 3) {
            draw_part(x_base, y_base + 34.0, 158.0, 102.0, 12.0, 57.0, col);
            draw_part(x_base + 43.0, y_base + 34.0, 243.0, 102.0, 12.0, 57.0, col);
        }
        if let Some(col) = region_style(organ_bits >> 6) {
            draw_part(x_base + 8.0, y_base + 66.0, 170.0, 134.0, 19.0, 87.0, col);
            draw_part(x_base + 29.0, y_base + 66.0, 220.0, 134.0, 23.0, 87.0, col);
        }
    }
    if (organ_bits & 0x4000) != 0 {
        draw_part(21.0, win_h - 130.0, 21.0, 125.0, 18.0, 18.0, [0.8039, 0.1961, 0.0, 0.85]);
    }
}

/// Domination control-point HUD indicator (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`).
unsafe fn draw_domination_hud_point_icon(iface: GlTexture, x: f32, y: f32, color: [f32; 4]) {
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    draw_tinted_textured_rect(
        iface,
        x,
        y,
        29.0,
        28.0,
        37.0 / tw,
        94.0 / th,
        66.0 / tw,
        122.0 / th,
        color,
    );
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

unsafe fn draw_bevel_box(x: f32, y: f32, w: f32, h: f32, fill: [f32; 4], sunken: bool) {
    draw_solid_rect(x, y, w, h, fill[0], fill[1], fill[2], fill[3]);
    // Outer 1px black border
    draw_solid_rect(x, y, w, 1.0, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x, y + h - 1.0, w, 1.0, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x, y, 1.0, h, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x + w - 1.0, y, 1.0, h, 0.04, 0.05, 0.07, 0.95);
    let (tl, br) = if sunken {
        ([0.32, 0.34, 0.38, 0.92], [0.94, 0.95, 0.97, 0.92])
    } else {
        ([0.94, 0.95, 0.97, 0.92], [0.32, 0.34, 0.38, 0.92])
    };
    draw_solid_rect(x + 1.0, y + 1.0, (w - 2.0).max(0.0), 1.0, tl[0], tl[1], tl[2], tl[3]);
    draw_solid_rect(x + 1.0, y + 1.0, 1.0, (h - 2.0).max(0.0), tl[0], tl[1], tl[2], tl[3]);
    draw_solid_rect(x + 1.0, y + h - 2.0, (w - 2.0).max(0.0), 1.0, br[0], br[1], br[2], br[3]);
    draw_solid_rect(x + w - 2.0, y + 1.0, 1.0, (h - 2.0).max(0.0), br[0], br[1], br[2], br[3]);
}

unsafe fn draw_og_window(x: f32, y: f32, w: f32, h: f32, title: &[u8], font: Option<&BitmapFont>) {
    draw_bevel_box(x, y, w, h, [0.76, 0.78, 0.81, 0.88], false);
    draw_solid_rect(x + 2.0, y + 2.0, (w - 4.0).max(0.0), 18.0, 0.24, 0.28, 0.34, 0.92);
    if let Some(font) = font {
        draw_bitmap_text_colored(font, title, x + 6.0, y + 4.0, 1.0, 1.0, [0.95, 0.97, 1.0, 1.0]);
    }
}

unsafe fn draw_og_button(x: f32, y: f32, w: f32, h: f32, label: &[u8], hovered: bool, font: Option<&BitmapFont>) {
    let fill = if hovered {
        [0.88, 0.90, 0.94, 0.96]
    } else {
        [0.80, 0.82, 0.85, 0.92]
    };
    draw_bevel_box(x, y, w, h, fill, false);
    if let Some(font) = font {
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((w - tw) * 0.5).max(4.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.05, 0.05, 0.06, 1.0]);
    }
}

unsafe fn draw_desk_button(x: f32, y: f32, w: f32, h: f32, label: &[u8], active_or_hovered: bool, font: Option<&BitmapFont>) {
    let fill = if active_or_hovered {
        [0.14, 0.20, 0.28, 0.84]
    } else {
        [0.05, 0.07, 0.11, 0.68]
    };
    draw_solid_rect(x, y, w, h, fill[0], fill[1], fill[2], fill[3]);
    draw_solid_rect(x, y, w, 1.0, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x, y + h - 1.0, w, 1.0, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x, y, 1.0, h, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x + w - 1.0, y, 1.0, h, 0.72, 0.76, 0.82, 0.85);
    if let Some(font) = font {
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((w - tw) * 0.5).max(4.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.92, 0.96, 1.0, 1.0]);
    }
}

unsafe fn draw_og_checkbox_state(x: f32, y: f32, checked: bool, enabled: bool, label: &[u8], font: Option<&BitmapFont>) {
    let box_fill = if enabled { [0.92, 0.93, 0.95, 0.95] } else { [0.76, 0.77, 0.79, 0.85] };
    let check_col = if enabled { [0.06, 0.07, 0.09, 1.0] } else { [0.46, 0.47, 0.49, 0.90] };
    let text_col = if enabled { [0.05, 0.05, 0.06, 1.0] } else { [0.45, 0.46, 0.48, 1.0] };
    draw_bevel_box(x, y + 2.0, 12.0, 12.0, box_fill, true);
    if checked {
        draw_solid_rect(x + 3.0, y + 5.0, 6.0, 6.0, check_col[0], check_col[1], check_col[2], check_col[3]);
    }
    if let Some(font) = font {
        draw_bitmap_text_colored(font, label, x + 18.0, y + 1.0, 1.0, 1.0, text_col);
    }
}

unsafe fn draw_og_checkbox(x: f32, y: f32, checked: bool, label: &[u8], font: Option<&BitmapFont>) {
    draw_og_checkbox_state(x, y, checked, true, label, font);
}

fn format_local_hhmmss() -> String {
    #[repr(C)]
    struct CTm {
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        _rest: [c_int; 6],
    }
    unsafe extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime(t: *const i64) -> *const CTm;
    }
    unsafe {
        let mut now: i64 = 0;
        time(&mut now);
        let tm = localtime(&now);
        if tm.is_null() {
            return "00:00:00".to_string();
        }
        format!("{:02}:{:02}:{:02}", (*tm).tm_hour, (*tm).tm_min, (*tm).tm_sec)
    }
}

fn measure_bitmap_text_width(font: &BitmapFont, text: &[u8], scale_x: f32) -> f32 {
    let mut w = 0.0f32;
    for &ch in text {
        if ch == b' ' {
            w += 5.0 * scale_x;
            continue;
        }
        let Some(idx) = ch.checked_sub(33).map(usize::from) else {
            w += 5.0 * scale_x;
            continue;
        };
        if let Some(g) = font.glyphs.get(idx) {
            if g.width > 0 && g.height > 0 {
                w += (g.width as f32 + 1.0) * scale_x;
            }
        }
    }
    w
}

unsafe fn draw_bitmap_text(font: &BitmapFont, text: &[u8], x: f32, y: f32, scale_x: f32, scale_y: f32) {
    draw_bitmap_text_colored(font, text, x, y, scale_x, scale_y, [0.92, 0.96, 1.0, 1.0]);
}

unsafe fn draw_bitmap_text_colored(
    font: &BitmapFont,
    text: &[u8],
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    color: [f32; 4],
) {
    let mut x = x.round();
    let y = y.round();
    let inv_w = 1.0 / font.texture.width.max(1) as f32;
    let inv_h = 1.0 / font.texture.height.max(1) as f32;
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, font.texture.id);
    glColor4f(color[0], color[1], color[2], color[3]);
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


    let aspect = (win_w.max(1) as f64) / (win_h.max(1) as f64);
    let near = 0.5f64;
    let top = near * 0.55;
    let right = top * aspect;
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glFrustum(-right, right, -top, top, near, 500.0);

    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    glTranslatef(0.0, -extent * 0.08, -extent * 2.15);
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
}

#[cfg(not(target_os = "emscripten"))]
const MUSIC_TARGET_QUEUE_BYTES: usize = 512 * 1024;
#[cfg(not(target_os = "emscripten"))]
const MUSIC_CHUNK_BYTES: usize = 128 * 1024;

#[cfg(not(target_os = "emscripten"))]
struct MenuMusicPlayer {
    music_dir: Option<PathBuf>,
    enabled: bool,
    volume: f32,
    current_track: Option<u8>,
    looping: bool,
    paused: bool,
    pending_decode: Option<std::sync::mpsc::Receiver<(u8, Result<crate::engine::music::DecodedTrack, String>)>>,
    pcm_bytes: Vec<u8>,
    cursor: usize,
    audio_stream: *mut c_void,
}

#[cfg(not(target_os = "emscripten"))]
impl MenuMusicPlayer {
    fn new(music_dir: Option<PathBuf>, enabled: bool, volume: f32) -> Self {
        let clamped = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
        Self {
            music_dir,
            enabled,
            volume: clamped,
            current_track: None,
            looping: false,
            paused: false,
            pending_decode: None,
            pcm_bytes: Vec::new(),
            cursor: 0,
            audio_stream: std::ptr::null_mut(),
        }
    }

    fn play(&mut self, track: u8, looping: bool) {
        if !self.enabled {
            return;
        }
        let Some(dir) = self.music_dir.clone() else {
            return;
        };
        if crate::engine::music::track_path_in_dir(&dir, track).is_none() {
            return;
        }
        self.stop();
        self.current_track = Some(track);
        self.looping = looping;
        self.paused = false;
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending_decode = Some(rx);
        std::thread::spawn(move || {
            let result = crate::engine::music::load_track_from_dir(&dir, track);
            let _ = tx.send((track, result));
        });
    }

    fn stop(&mut self) {
        self.pending_decode = None;
        self.pcm_bytes.clear();
        self.cursor = 0;
        self.current_track = None;
        self.paused = false;
        if !self.audio_stream.is_null() {
            unsafe {
                SDL_ClearAudioStream(self.audio_stream);
                SDL_DestroyAudioStream(self.audio_stream);
            }
            self.audio_stream = std::ptr::null_mut();
        }
    }

    fn pause(&mut self) {
        if !self.paused {
            self.paused = true;
            if !self.audio_stream.is_null() {
                unsafe {
                    SDL_PauseAudioStreamDevice(self.audio_stream);
                }
            }
        }
    }

    fn resume(&mut self) {
        if self.paused {
            self.paused = false;
            if !self.audio_stream.is_null() && self.volume > 0.0 {
                unsafe {
                    SDL_ResumeAudioStreamDevice(self.audio_stream);
                }
            }
        }
    }

    fn set_volume(&mut self, volume: f32) {
        let clamped = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
        let prev = self.volume;
        self.volume = clamped;
        if !self.audio_stream.is_null() {
            unsafe {
                SDL_SetAudioStreamGain(self.audio_stream, self.volume);
                if self.volume == 0.0 && prev != 0.0 {
                    SDL_PauseAudioStreamDevice(self.audio_stream);
                } else if self.volume > 0.0 && prev == 0.0 && !self.paused {
                    SDL_ResumeAudioStreamDevice(self.audio_stream);
                }
            }
        }
    }

    fn feed_chunks(&mut self) {
        if self.audio_stream.is_null() || self.pcm_bytes.is_empty() {
            return;
        }
        unsafe {
            while SDL_GetAudioStreamQueued(self.audio_stream) < MUSIC_TARGET_QUEUE_BYTES as c_int {
                if self.cursor >= self.pcm_bytes.len() {
                    if self.looping {
                        self.cursor = 0;
                    } else {
                        break;
                    }
                }
                let end = (self.cursor + MUSIC_CHUNK_BYTES).min(self.pcm_bytes.len());
                let chunk = &self.pcm_bytes[self.cursor..end];
                if !SDL_PutAudioStreamData(self.audio_stream, chunk.as_ptr().cast(), chunk.len() as c_int) {
                    break;
                }
                self.cursor = end;
            }
        }
    }

    fn update(&mut self) {
        if let Some(rx) = &self.pending_decode {
            match rx.try_recv() {
                Ok((track, Ok(decoded))) => {
                    self.pending_decode = None;
                    if self.current_track == Some(track) && !decoded.samples.is_empty() {
                        let mut bytes = Vec::with_capacity(decoded.samples.len() * 2);
                        for sample in decoded.samples {
                            bytes.extend_from_slice(&sample.to_le_bytes());
                        }
                        self.pcm_bytes = bytes;
                        self.cursor = 0;
                        let spec = SdlAudioSpec {
                            format: SDL_AUDIO_S16,
                            channels: i32::from(decoded.channels),
                            freq: decoded.sample_rate as i32,
                        };
                        unsafe {
                            let stream = SDL_OpenAudioDeviceStream(
                                SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
                                &spec,
                                std::ptr::null(),
                                std::ptr::null_mut(),
                            );
                            if !stream.is_null() {
                                SDL_SetAudioStreamGain(stream, self.volume);
                                self.audio_stream = stream;
                                self.feed_chunks();
                                if !self.paused && self.volume > 0.0 {
                                    SDL_ResumeAudioStreamDevice(stream);
                                }
                            } else {
                                eprintln!("Shine: menu music audio stream failed: {}", sdl_error_string());
                                self.current_track = None;
                                self.pcm_bytes.clear();
                            }
                        }
                    }
                }
                Ok((track, Err(err))) => {
                    self.pending_decode = None;
                    if self.current_track == Some(track) {
                        self.current_track = None;
                    }
                    eprintln!("Shine: menu music track {track:02} skipped: {err}");
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.pending_decode = None;
                }
            }
        }

        if !self.audio_stream.is_null() && !self.paused && self.volume > 0.0 {
            self.feed_chunks();
            if !self.looping && self.cursor >= self.pcm_bytes.len() {
                let queued = unsafe { SDL_GetAudioStreamQueued(self.audio_stream) };
                if queued <= 0 {
                    self.stop();
                }
            }
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
impl Drop for MenuMusicPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

// Decode a bounded number of Vorbis packets per animation frame. Browser
// builds do not need pthreads or a whole decoded track resident in memory.
#[cfg(target_os = "emscripten")]
struct MenuMusicPlayer {
    music_dir: Option<PathBuf>,
    enabled: bool,
    volume: f32,
    current_track: Option<u8>,
    looping: bool,
    paused: bool,
    decoder: Option<lewton::inside_ogg::OggStreamReader<std::io::BufReader<std::fs::File>>>,
    audio_stream: *mut c_void,
}

#[cfg(target_os = "emscripten")]
impl MenuMusicPlayer {
    fn new(music_dir: Option<PathBuf>, enabled: bool, volume: f32) -> Self {
        Self {
            music_dir, enabled,
            volume: if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 },
            current_track: None, looping: false, paused: false,
            decoder: None, audio_stream: std::ptr::null_mut(),
        }
    }

    fn play(&mut self, track: u8, looping: bool) {
        if !self.enabled { return; }
        let Some(path) = self.music_dir.as_deref()
            .and_then(|dir| crate::engine::music::track_path_in_dir(dir, track)) else { return; };
        self.stop();
        let decoder = std::fs::File::open(&path)
            .map_err(|e| e.to_string())
            .and_then(|f| lewton::inside_ogg::OggStreamReader::new(std::io::BufReader::new(f))
                .map_err(|e| e.to_string()));
        let decoder = match decoder {
            Ok(decoder) => decoder,
            Err(err) => { eprintln!("Shine: music {}: {err}", path.display()); return; }
        };
        let spec = SdlAudioSpec {
            format: SDL_AUDIO_S16,
            channels: i32::from(decoder.ident_hdr.audio_channels),
            freq: decoder.ident_hdr.audio_sample_rate as i32,
        };
        let stream = unsafe {
            SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec,
                std::ptr::null(), std::ptr::null_mut())
        };
        if stream.is_null() {
            eprintln!("Shine: music audio stream failed: {}", sdl_error_string());
            return;
        }
        self.current_track = Some(track);
        self.looping = looping;
        self.decoder = Some(decoder);
        self.audio_stream = stream;
        unsafe {
            SDL_SetAudioStreamGain(stream, self.volume);
            if self.volume > 0.0 { SDL_ResumeAudioStreamDevice(stream); }
        }
    }

    fn stop(&mut self) {
        self.decoder = None;
        self.current_track = None;
        self.paused = false;
        if !self.audio_stream.is_null() {
            unsafe { SDL_DestroyAudioStream(self.audio_stream); }
            self.audio_stream = std::ptr::null_mut();
        }
    }

    fn pause(&mut self) {
        self.paused = true;
        if !self.audio_stream.is_null() {
            unsafe { SDL_PauseAudioStreamDevice(self.audio_stream); }
        }
    }

    fn resume(&mut self) {
        self.paused = false;
        if !self.audio_stream.is_null() && self.volume > 0.0 {
            unsafe { SDL_ResumeAudioStreamDevice(self.audio_stream); }
        }
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
        if !self.audio_stream.is_null() {
            unsafe {
                SDL_SetAudioStreamGain(self.audio_stream, self.volume);
                if self.volume == 0.0 { SDL_PauseAudioStreamDevice(self.audio_stream); }
                else if !self.paused { SDL_ResumeAudioStreamDevice(self.audio_stream); }
            }
        }
    }

    fn update(&mut self) {
        if self.audio_stream.is_null() || self.paused || self.volume == 0.0 { return; }
        for _ in 0..16 {
            if unsafe { SDL_GetAudioStreamQueued(self.audio_stream) } >= 128 * 1024 { break; }
            let Some(decoder) = self.decoder.as_mut() else { break; };
            match decoder.read_dec_packet_itl() {
                Ok(Some(samples)) => {
                    let mut bytes = Vec::with_capacity(samples.len() * 2);
                    for sample in samples { bytes.extend_from_slice(&sample.to_le_bytes()); }
                    if !bytes.is_empty() && !unsafe {
                        SDL_PutAudioStreamData(self.audio_stream, bytes.as_ptr().cast(), bytes.len() as c_int)
                    } {
                        eprintln!("Shine: music audio queue failed: {}", sdl_error_string());
                        self.stop();
                        return;
                    }
                }
                Ok(None) => {
                    if self.looping {
                        if let Err(err) = decoder.seek_absgp_pg(0) {
                            eprintln!("Shine: music loop failed: {err}");
                            self.decoder = None;
                        }
                    } else {
                        self.decoder = None;
                    }
                    break;
                }
                Err(err) => {
                    eprintln!("Shine: music decoding failed: {err}");
                    self.decoder = None;
                    break;
                }
            }
        }
        if self.decoder.is_none() && unsafe { SDL_GetAudioStreamQueued(self.audio_stream) } <= 0 {
            self.stop();
        }
    }
}

#[cfg(target_os = "emscripten")]
impl Drop for MenuMusicPlayer {
    fn drop(&mut self) { self.stop(); }
}

struct CachedWav {
    channels: i32,
    freq: i32,
    pcm: Vec<u8>,
}

#[derive(Clone, Copy, Default)]
struct LoopStream {
    stream: *mut c_void,
    cursor: usize,
    stereo: bool,
}

struct SfxPlayer {
    sounds_dir: Option<PathBuf>,
    cache: std::collections::HashMap<String, Option<CachedWav>>,
    streams: Vec<(*mut c_void, f32)>,
    door_loop: LoopStream,
    elektra_loop: LoopStream,
    hyperblaster_loop: LoopStream,
    rocket_fly_loop: LoopStream,
    supersonic_fly_loop: LoopStream,
    powerup_loop: LoopStream,
    ambient_loops: Vec<(String, LoopStream, f32)>,
    listener_pos: [f32; 3],
    listener_right: [f32; 3],
    volume: f32,
    sound_3d: bool,
    reverse_stereo: bool,
    variant_seq: u32,
}

// ClientPlayPlayerModelSound in the selected ShineEng.dll maps model paths
// explicitly; several characters share a voice set.
fn player_voice_directory(model: &[u8]) -> &'static str {
    if model.eq_ignore_ascii_case(b"ron") || model.eq_ignore_ascii_case(b"fatman") { "ron" }
    else if model.eq_ignore_ascii_case(b"baster") || model.eq_ignore_ascii_case(b"rock_ray")
        || model.eq_ignore_ascii_case(b"paul") { "baster" }
    else if model.eq_ignore_ascii_case(b"lr300") || model.eq_ignore_ascii_case(b"rd_600m")
        || model.eq_ignore_ascii_case(b"kc_301f") { "lr300" }
    else if model.eq_ignore_ascii_case(b"cat") { "cat" }
    else { "default" }
}

fn bot_voice_filename(voice: super::map_view::BotVoice) -> &'static str {
    match voice {
        super::map_view::BotVoice::Pain(value) => player_pain_filename(value),
        super::map_view::BotVoice::Death => "death1.wav",
    }
}

fn player_pain_filename(health: i32) -> &'static str {
    if health < 25 { "pain25.wav" }
    else if health < 50 { "pain50.wav" }
    else if health < 75 { "pain75.wav" }
    else { "pain100.wav" }
}

/// Recorded names are untrusted; keep lookup below Data/Sounds.
fn demo_sound_path(name: &str) -> Option<String> {
    let normalized = name.replace('\\', "/");
    let mut parts = normalized.split('/').collect::<Vec<_>>();
    if parts.first().is_some_and(|part| part.eq_ignore_ascii_case("sounds")) {
        parts.remove(0);
    }
    if parts.is_empty() || parts.iter().any(|part| part.is_empty() || *part == "." || *part == ".." || part.contains(':')) {
        return None;
    }
    let mut path = parts.join("/");
    if !parts.last()?.contains('.') { path.push_str(".wav"); }
    if !path.to_ascii_lowercase().ends_with(".wav") { return None; }
    Some(path)
}

impl SfxPlayer {
    fn new(sounds_dir: Option<PathBuf>, volume: f32) -> Self {
        Self {
            sounds_dir,
            cache: std::collections::HashMap::new(),
            streams: Vec::new(),
            door_loop: LoopStream::default(),
            elektra_loop: LoopStream::default(),
            hyperblaster_loop: LoopStream::default(),
            rocket_fly_loop: LoopStream::default(),
            supersonic_fly_loop: LoopStream::default(),
            powerup_loop: LoopStream::default(),
            ambient_loops: Vec::new(),
            listener_pos: [0.0; 3],
            listener_right: [1.0, 0.0, 0.0],
            volume: volume.clamp(0.0, 1.0),
            sound_3d: true,
            reverse_stereo: false,
            variant_seq: 0,
        }
    }

    fn set_listener(&mut self, pos: [f32; 3], cam_yaw: f32) {
        self.listener_pos = pos;
        let yaw_rad = cam_yaw.to_radians();
        self.listener_right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
    }

    /// Equal-loudness linear pan `(left, right)` in `[0.0, 1.0]` matching
    /// `UpdateSoundChannelVolume` (`0x1012e720`) projection onto listener right.
    fn spatial_pan(&self, pos: [f32; 3]) -> (f32, f32) {
        if !self.sound_3d {
            return (1.0, 1.0);
        }
        let dx = pos[0] - self.listener_pos[0];
        let dy = pos[1] - self.listener_pos[1];
        let dz = pos[2] - self.listener_pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if !dist.is_finite() || dist <= 1.0 {
            return (1.0, 1.0);
        }
        let dot = ((dx * self.listener_right[0] + dy * self.listener_right[1]) / dist).clamp(-1.0, 1.0);
        let (l, r) = ((1.0 - dot).clamp(0.0, 1.0), (1.0 + dot).clamp(0.0, 1.0));
        if self.reverse_stereo { (r, l) } else { (l, r) }
    }

    /// Linear distance attenuation (`1 - dist / clip_dist`) and stereo pan.
    /// `UpdateSoundChannelVolume` uses `g_flSound_nominal_clip_dist = 1000.0`.
    fn spatial_gains(&self, pos: [f32; 3], clip_dist: f32) -> (f32, f32) {
        let dx = pos[0] - self.listener_pos[0];
        let dy = pos[1] - self.listener_pos[1];
        let dz = pos[2] - self.listener_pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if !dist.is_finite() {
            return (0.0, 0.0);
        }
        let atten = if clip_dist > 0.0 { (1.0 - dist / clip_dist).clamp(0.0, 1.0) } else { 1.0 };
        let (l, r) = self.spatial_pan(pos);
        (atten * l, atten * r)
    }

    fn pan_pcm_to_stereo(pcm: &[u8], channels: i32, left: f32, right: f32) -> Vec<u8> {
        let l = left.clamp(0.0, 1.0);
        let r = right.clamp(0.0, 1.0);
        if channels == 2 {
            let mut out = Vec::with_capacity(pcm.len());
            for frame in pcm.chunks_exact(4) {
                let s_l = (f32::from(i16::from_le_bytes([frame[0], frame[1]])) * l) as i16;
                let s_r = (f32::from(i16::from_le_bytes([frame[2], frame[3]])) * r) as i16;
                out.extend_from_slice(&s_l.to_le_bytes());
                out.extend_from_slice(&s_r.to_le_bytes());
            }
            out
        } else {
            let mut out = Vec::with_capacity(pcm.len() * 2);
            for sample in pcm.chunks_exact(2) {
                let v = f32::from(i16::from_le_bytes([sample[0], sample[1]]));
                let s_l = (v * l) as i16;
                let s_r = (v * r) as i16;
                out.extend_from_slice(&s_l.to_le_bytes());
                out.extend_from_slice(&s_r.to_le_bytes());
            }
            out
        }
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
        unsafe {
            for &(stream, gain) in &self.streams {
                SDL_SetAudioStreamGain(stream, self.volume * gain);
            }
            for lp in [
                self.door_loop,
                self.elektra_loop,
                self.hyperblaster_loop,
                self.rocket_fly_loop,
                self.supersonic_fly_loop,
            ] {
                if !lp.stream.is_null() {
                    SDL_SetAudioStreamGain(lp.stream, self.volume);
                }
            }
            for (_, lp, gain) in &self.ambient_loops {
                if !lp.stream.is_null() {
                    SDL_SetAudioStreamGain(lp.stream, self.volume * *gain);
                }
            }
        }
    }

    fn load_wav(sounds_dir: &Path, rel: &str) -> Option<CachedWav> {
        let mut cur = sounds_dir.to_path_buf();
        for part in rel.split('/') {
            let direct = cur.join(part);
            if direct.exists() {
                cur = direct;
                continue;
            }
            let entries = std::fs::read_dir(&cur).ok()?;
            let mut matched = None;
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part) {
                    matched = Some(entry.path());
                    break;
                }
            }
            cur = matched?;
        }
        let bytes = std::fs::read(cur).ok()?;
        if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return None;
        }
        let mut pos = 12usize;
        let mut channels = 0i32;
        let mut freq = 0i32;
        let mut bits = 0u16;
        let mut pcm_raw: Option<&[u8]> = None;
        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let sz = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
            pos += 8;
            let end = pos.saturating_add(sz).min(bytes.len());
            let chunk = &bytes[pos..end];
            if id == b"fmt " && chunk.len() >= 16 {
                let fmt_tag = u16::from_le_bytes([chunk[0], chunk[1]]);
                if fmt_tag != 1 {
                    return None;
                }
                channels = i32::from(u16::from_le_bytes([chunk[2], chunk[3]]));
                freq = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as i32;
                bits = u16::from_le_bytes([chunk[14], chunk[15]]);
            } else if id == b"data" {
                pcm_raw = Some(chunk);
            }
            pos = end + (sz & 1);
        }
        let raw = pcm_raw?;
        if channels <= 0 || freq <= 0 {
            return None;
        }
        let pcm = match bits {
            16 => raw[..raw.len() & !1].to_vec(),
            8 => {
                let mut out = Vec::with_capacity(raw.len() * 2);
                for &b in raw {
                    let s = ((i16::from(b) - 128) << 8).to_le_bytes();
                    out.extend_from_slice(&s);
                }
                out
            }
            _ => return None,
        };
        Some(CachedWav { channels, freq, pcm })
    }

    fn play(&mut self, rel: &str) {
        self.play_with_gain(rel, 1.0);
    }

    fn stop_one_shots(&mut self) {
        for (stream, _) in self.streams.drain(..) {
            unsafe { SDL_DestroyAudioStream(stream); }
        }
    }

    fn play_variant(&mut self, paths: &[&str]) {
        self.play_variant_with_gain(paths, 1.0);
    }

    fn play_variant_with_gain(&mut self, paths: &[&str], gain: f32) {
        if paths.is_empty() { return; }
        let idx = (self.variant_seq as usize) % paths.len();
        self.variant_seq = self.variant_seq.wrapping_add(1);
        self.play_with_gain(paths[idx], gain);
    }

    fn play_variant_at(&mut self, paths: &[&str], pos: [f32; 3], gain: f32) {
        if paths.is_empty() { return; }
        let idx = (self.variant_seq as usize) % paths.len();
        self.variant_seq = self.variant_seq.wrapping_add(1);
        self.play_at(paths[idx], pos, gain);
    }

    fn play_player_model_sound(&mut self, model: &[u8], filename: &str, gain: f32) {
        self.play_player_model_sound_panned(model, filename, gain, None);
    }

    fn play_player_model_sound_panned(&mut self, model: &[u8], filename: &str, gain: f32, pan: Option<(f32, f32)>) {
        if self.volume <= 0.0 || !gain.is_finite() || gain <= 0.0 { return; }
        let model = player_voice_directory(model);
        let path = format!("player/{model}/{filename}");
        let key = path.to_ascii_lowercase();
        if !self.cache.contains_key(&key) {
            let loaded = self.sounds_dir.as_deref().and_then(|dir| Self::load_wav(dir, &path));
            self.cache.insert(key.clone(), loaded);
        }
        if self.cache.get(&key).is_some_and(Option::is_some) {
            self.play_with_gain_panned(&path, gain, pan);
        } else {
            self.play_with_gain_panned(&format!("player/default/{filename}"), gain, pan);
        }
    }

    fn play_bot_voice_at(&mut self, model: &[u8], voice: super::map_view::BotVoice, pos: [f32; 3]) {
        let (l, r) = self.spatial_gains(pos, 1000.0);
        let max_lr = l.max(r);
        if max_lr <= 0.001 { return; }
        let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
        self.play_player_model_sound_panned(model, bot_voice_filename(voice), max_lr, pan);
    }

    fn play_at(&mut self, rel: &str, pos: [f32; 3], gain: f32) {
        if !gain.is_finite() || gain <= 0.0 { return; }
        let (l, r) = self.spatial_gains(pos, 1000.0);
        let max_lr = l.max(r);
        if max_lr <= 0.001 { return; }
        let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
        self.play_with_gain_panned(rel, gain * max_lr, pan);
    }

    fn play_with_gain(&mut self, rel: &str, gain: f32) {
        self.play_with_gain_panned(rel, gain, None);
    }

    fn play_with_gain_panned(&mut self, rel: &str, gain: f32, pan: Option<(f32, f32)>) {
        if self.volume <= 0.0 || !gain.is_finite() || gain <= 0.0 {
            return;
        }
        let gain = gain.min(1.0);
        let Some(ref dir) = self.sounds_dir else {
            return;
        };
        let key = rel.to_ascii_lowercase();
        if !self.cache.contains_key(&key) {
            let loaded = Self::load_wav(dir, rel);
            self.cache.insert(key.clone(), loaded);
        }
        let Some(Some(wav)) = self.cache.get(&key) else {
            return;
        };
        let (channels, panned_buf);
        let pcm_slice: &[u8] = if let Some((l, r)) = pan {
            channels = 2;
            panned_buf = Self::pan_pcm_to_stereo(&wav.pcm, wav.channels, l, r);
            &panned_buf
        } else {
            channels = wav.channels;
            &wav.pcm
        };
        unsafe {
            self.streams.retain(|&(s, _)| SDL_GetAudioStreamQueued(s) > 0 || {
                SDL_DestroyAudioStream(s);
                false
            });
            if self.streams.len() >= 12 {
                let (oldest, _) = self.streams.remove(0);
                SDL_DestroyAudioStream(oldest);
            }
            let spec = SdlAudioSpec {
                format: SDL_AUDIO_S16,
                channels,
                freq: wav.freq,
            };
            let stream = SDL_OpenAudioDeviceStream(
                SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
                &spec,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            if !stream.is_null() {
                SDL_SetAudioStreamGain(stream, self.volume * gain);
                SDL_PutAudioStreamData(stream, pcm_slice.as_ptr().cast(), pcm_slice.len() as c_int);
                SDL_ResumeAudioStreamDevice(stream);
                self.streams.push((stream, gain));
            }
        }
    }

    fn destroy_loop_stream(lp: &mut LoopStream) {
        if !lp.stream.is_null() {
            unsafe { SDL_DestroyAudioStream(lp.stream); }
            lp.stream = std::ptr::null_mut();
        }
        lp.cursor = 0;
        lp.stereo = false;
    }

    fn update_loop_stream(
        sounds_dir: Option<&Path>,
        cache: &mut std::collections::HashMap<String, Option<CachedWav>>,
        lp: &mut LoopStream,
        path: &str,
        active: bool,
        volume: f32,
        gain: f32,
        pan: Option<(f32, f32)>,
    ) {
        let effective_gain = if gain.is_finite() { volume * gain.clamp(0.0, 1.0) } else { 0.0 };
        if !active || effective_gain <= 0.0 {
            Self::destroy_loop_stream(lp);
            return;
        }
        let key = path.to_ascii_lowercase();
        if !cache.contains_key(&key) {
            let wav = sounds_dir.and_then(|dir| Self::load_wav(dir, path));
            cache.insert(key.clone(), wav);
        }
        if let Some(Some(wav)) = cache.get(&key) {
            if wav.pcm.is_empty() { return; }
            let want_stereo = pan.is_some();
            if !lp.stream.is_null() && lp.stereo != want_stereo {
                Self::destroy_loop_stream(lp);
            }
            unsafe {
                if lp.stream.is_null() {
                    let channels = if want_stereo { 2 } else { wav.channels };
                    let spec = SdlAudioSpec { format: SDL_AUDIO_S16, channels, freq: wav.freq };
                    lp.stream = SDL_OpenAudioDeviceStream(
                        SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, std::ptr::null(), std::ptr::null_mut());
                    if !lp.stream.is_null() {
                        lp.stereo = want_stereo;
                        lp.cursor = 0;
                        SDL_ResumeAudioStreamDevice(lp.stream);
                    }
                }
                if !lp.stream.is_null() {
                    SDL_SetAudioStreamGain(lp.stream, effective_gain);
                    if let Some((l, r)) = pan {
                        let frame_bytes = (wav.channels as usize) * 2;
                        let total_frames = wav.pcm.len() / frame_bytes.max(1);
                        if total_frames > 0 {
                            while SDL_GetAudioStreamQueued(lp.stream) < 8192 {
                                let chunk_bytes = 4096.min(wav.pcm.len());
                                let start = lp.cursor % wav.pcm.len();
                                let first = (wav.pcm.len() - start).min(chunk_bytes);
                                let panned_first = Self::pan_pcm_to_stereo(&wav.pcm[start..start + first], wav.channels, l, r);
                                SDL_PutAudioStreamData(lp.stream, panned_first.as_ptr().cast(), panned_first.len() as c_int);
                                if first < chunk_bytes {
                                    let rest = chunk_bytes - first;
                                    let panned_rest = Self::pan_pcm_to_stereo(&wav.pcm[0..rest], wav.channels, l, r);
                                    SDL_PutAudioStreamData(lp.stream, panned_rest.as_ptr().cast(), panned_rest.len() as c_int);
                                }
                                lp.cursor = (start + chunk_bytes) % wav.pcm.len();
                            }
                        }
                    } else if SDL_GetAudioStreamQueued(lp.stream) < wav.pcm.len() as c_int {
                        SDL_PutAudioStreamData(lp.stream, wav.pcm.as_ptr().cast(), wav.pcm.len() as c_int);
                    }
                }
            }
        }
    }

    fn stop_door_loop(&mut self) {
        Self::destroy_loop_stream(&mut self.door_loop);
    }

    fn stop_all_loops(&mut self) {
        Self::destroy_loop_stream(&mut self.door_loop);
        Self::destroy_loop_stream(&mut self.elektra_loop);
        Self::destroy_loop_stream(&mut self.hyperblaster_loop);
        Self::destroy_loop_stream(&mut self.rocket_fly_loop);
        Self::destroy_loop_stream(&mut self.supersonic_fly_loop);
        Self::destroy_loop_stream(&mut self.powerup_loop);
        for (_, mut lp, _) in self.ambient_loops.drain(..) {
            Self::destroy_loop_stream(&mut lp);
        }
    }

    fn update_ambient_loops(&mut self, active: &[(String, f32, Option<[f32; 3]>)]) {
        if self.volume <= 0.0 || active.is_empty() {
            for (_, mut lp, _) in self.ambient_loops.drain(..) {
                Self::destroy_loop_stream(&mut lp);
            }
            return;
        }
        let mut wanted: Vec<(&str, f32, Option<(f32, f32)>)> = active
            .iter()
            .map(|(p, g, pos)| (p.as_str(), *g, pos.map(|origin| self.spatial_pan(origin))))
            .collect();
        wanted.sort_by(|a, b| b.1.total_cmp(&a.1));
        wanted.truncate(8);

        let mut kept = Vec::with_capacity(wanted.len());
        for (path, mut lp, _) in self.ambient_loops.drain(..) {
            if let Some(&(_, gain, pan)) = wanted.iter().find(|(p, _, _)| p.eq_ignore_ascii_case(&path)) {
                Self::update_loop_stream(
                    self.sounds_dir.as_deref(),
                    &mut self.cache,
                    &mut lp,
                    &path,
                    true,
                    self.volume,
                    gain,
                    pan,
                );
                kept.push((path, lp, gain));
            } else {
                Self::destroy_loop_stream(&mut lp);
            }
        }
        for (path, gain, pan) in wanted {
            if !kept.iter().any(|(p, _, _)| p.eq_ignore_ascii_case(path)) {
                let mut lp = LoopStream::default();
                Self::update_loop_stream(
                    self.sounds_dir.as_deref(),
                    &mut self.cache,
                    &mut lp,
                    path,
                    true,
                    self.volume,
                    gain,
                    pan,
                );
                if !lp.stream.is_null() {
                    kept.push((path.to_string(), lp, gain));
                }
            }
        }
        self.ambient_loops = kept;
    }

    // The original stores a sound id on entering the firing loop and clears it
    // on stop. One managed SDL stream approximates the resulting playback.
    fn update_hyperblaster_loop(&mut self, firing: bool) {
        Self::update_loop_stream(
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.hyperblaster_loop,
            "weapon/hyperblaster/rotate.wav",
            firing,
            self.volume,
            1.0,
            None,
        );
    }

    // Approximation: a single looping stream rather than overlapping one-shot
    // copies for every damage tick. Original stream scheduling is unverified.
    fn update_elektra_loop(&mut self, firing: bool) {
        Self::update_loop_stream(
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.elektra_loop,
            "weapon/elektra/elektra_fire_loop.wav",
            firing,
            self.volume,
            1.0,
            None,
        );
    }

    fn update_projectile_fly_loops(&mut self, rocket_pos: Option<[f32; 3]>, supersonic_pos: Option<[f32; 3]>) {
        let (r_gain, r_pan) = rocket_pos
            .map(|p| {
                let (l, r) = self.spatial_gains(p, 1000.0);
                let max_lr = l.max(r);
                (max_lr, (max_lr > 0.001).then_some((l / max_lr, r / max_lr)))
            })
            .unwrap_or((0.0, None));
        let (s_gain, s_pan) = supersonic_pos
            .map(|p| {
                let (l, r) = self.spatial_gains(p, 1000.0);
                let max_lr = l.max(r);
                (max_lr, (max_lr > 0.001).then_some((l / max_lr, r / max_lr)))
            })
            .unwrap_or((0.0, None));
        Self::update_loop_stream(
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.rocket_fly_loop,
            "weapon/rl/fly.wav",
            r_gain > 0.001,
            self.volume,
            r_gain,
            r_pan,
        );
        Self::update_loop_stream(
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.supersonic_fly_loop,
            "weapon/supersonic/fly1.wav",
            s_gain > 0.001,
            self.volume,
            s_gain,
            s_pan,
        );
    }

    fn update_powerup_loop(&mut self, wav: Option<&str>) {
        Self::update_loop_stream(
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.powerup_loop,
            wav.unwrap_or("items/protector.wav"),
            wav.is_some(),
            self.volume,
            0.7,
            None,
        );
    }

    fn update_door_sounds(&mut self, sounds: super::map_view::DoorSounds) {
        for (path, pos) in sounds.one_shots {
            self.play_at(&path, pos, 1.0);
        }
        let best_loop = sounds
            .active_loops
            .into_iter()
            .filter_map(|(path, pos)| {
                let (l, r) = self.spatial_gains(pos, 1000.0);
                let max_lr = l.max(r);
                (max_lr > 0.01).then(|| (path, max_lr, (l / max_lr, r / max_lr)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((path, gain, pan)) = best_loop {
            Self::update_loop_stream(
                self.sounds_dir.as_deref(),
                &mut self.cache,
                &mut self.door_loop,
                &path,
                self.volume > 0.0,
                self.volume,
                gain,
                Some(pan),
            );
        } else {
            self.stop_door_loop();
        }
    }
}

impl Drop for SfxPlayer {
    fn drop(&mut self) {
        self.stop_all_loops();
        for (s, _) in self.streams.drain(..) {
            unsafe { SDL_DestroyAudioStream(s); }
        }
    }
}

fn handed_right_sign(weapon_hand: u8) -> f32 {
    match weapon_hand {
        1 => -1.0,
        2 => 0.0,
        _ => 1.0,
    }
}

#[derive(Clone, Copy, Debug)]
enum WeaponSwitchState {
    Holster { target: usize, elapsed: f32 },
    Draw { elapsed: f32 },
}

fn weapon_ammo_slot(widx: usize) -> usize {
    if widx == 8 { 6 } else { widx }
}

fn weapon_ammo_cost(widx: usize, rules: &super::map_view::WeaponRulesOverrides) -> i32 {
    if widx == 8 {
        rules.sonic_shot_size
    } else {
        super::map_view::WEAPONS[widx].ammo_per_shot
    }
}

/// Priority order from `SwitchToBestAvailableWeaponOnEmpty` (`0x1011ad90`):
/// highest-index owned weapon (`8` down to `0`) with sufficient ammo.
fn best_available_weapon_on_empty(
    owned: &[bool; 9],
    ammo: &[i32; 9],
    current: usize,
    rules: &super::map_view::WeaponRulesOverrides,
) -> Option<usize> {
    for idx in (0..9).rev() {
        if idx == current || !owned[idx] {
            continue;
        }
        let cost = weapon_ammo_cost(idx, rules);
        if cost == 0 || ammo[weapon_ammo_slot(idx)] >= cost {
            return Some(idx);
        }
    }
    None
}

fn elektra_loop_should_play(in_game: bool, held: bool, console_open: bool,
                            finished: bool, noclip: bool, weapon: usize, ammo: i32,
                            fire: Option<(usize, f32)>, frame_time: f32) -> bool {
    in_game && held && !console_open && !finished && !noclip && weapon == 7 && ammo > 0
        && fire.is_some_and(|(active, elapsed)| active == 7 && elapsed >= 10.0 * frame_time)
}

fn hyperblaster_loop_should_play(in_game: bool, console_open: bool, finished: bool, noclip: bool,
                                weapon: usize, fire: Option<(usize, f32)>,
                                events: Option<&HyperblasterEvents>) -> bool {
    in_game && !console_open && !finished && !noclip && weapon == 6
        && fire.is_some_and(|(active, _)| active == 6)
        && events.is_some_and(|events| events.loop_start.is_some())
}

#[test]
fn hyperblaster_rotation_loop_tracks_firing_state() {
    let startup = HyperblasterEvents::default();
    let looping = HyperblasterEvents { loop_start: Some(0.33), next_event: 0 };
    let active = |in_game, console, finished, noclip, weapon, fire, events| {
        hyperblaster_loop_should_play(in_game, console, finished, noclip, weapon, fire, events)
    };
    assert!(active(true, false, false, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, false, false, false, 6, Some((6, 0.2)), Some(&startup)));
    assert!(!active(true, false, false, false, 6, None, Some(&looping)));
    assert!(!active(true, false, false, false, 7, Some((6, 0.4)), Some(&looping)));
    assert!(!active(false, false, false, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, true, false, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, false, true, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, false, false, true, 6, Some((6, 0.4)), Some(&looping)));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), "weapon/hyperblaster/rotate.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

fn start_weapon_fire_animation(current: Option<(usize, f32)>, weapon: usize) -> Option<(usize, f32)> {
    if matches!(weapon, 1 | 6 | 7) && current.is_some_and(|(active, _)| active == weapon) {
        current
    } else {
        Some((weapon, 0.0))
    }
}

fn advance_elektra_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
                           active: usize, held: bool, ammo: i32, dt: f32, frame_time: f32) {
    if active != 7 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 10.0 * frame_time { *release = None; }
    }
    if fire.is_some_and(|(weapon, _)| weapon == 7) && (!held || active != 7 || ammo <= 0) {
        *fire = None;
        if active == 7 { *release = Some(0.0); }
    }
}

fn advance_machinegun_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
                              active: usize, held: bool, ammo: i32, dt: f32, frame_time: f32) {
    if active != 1 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 6.0 * frame_time { *release = None; }
    }
    if fire.is_some_and(|(weapon, _)| weapon == 1) && (!held || active != 1 || ammo <= 0) {
        *fire = None;
        if active == 1 { *release = Some(0.0); }
    }
}

#[test]
fn machinegun_release_starts_once_finishes_and_is_cleared_on_switch() {
    let mut fire = Some((1, 0.6));
    let mut release = None;
    advance_machinegun_release(&mut fire, &mut release, 1, false, 4, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_machinegun_release(&mut fire, &mut release, 1, false, 4, 0.1, 0.05);
    assert_eq!(release, Some(0.1));
    advance_machinegun_release(&mut fire, &mut release, 1, false, 4, 0.3, 0.05);
    assert_eq!(release, None);
    fire = Some((1, 0.6));
    advance_machinegun_release(&mut fire, &mut release, 1, true, 0, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_machinegun_release(&mut fire, &mut release, 2, false, 0, 0.1, 0.05);
    assert_eq!(release, None);
}

#[test]
fn elektra_release_starts_once_finishes_and_is_cleared_on_switch() {
    let mut fire = Some((7, 0.6));
    let mut release = None;
    advance_elektra_release(&mut fire, &mut release, 7, false, 4, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_elektra_release(&mut fire, &mut release, 7, false, 4, 0.1, 0.05);
    assert_eq!(release, Some(0.1));
    advance_elektra_release(&mut fire, &mut release, 7, true, 4, 0.5, 0.05);
    assert_eq!(release, None);
    fire = Some((7, 0.6));
    advance_elektra_release(&mut fire, &mut release, 7, true, 0, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_elektra_release(&mut fire, &mut release, 2, false, 0, 0.1, 0.05);
    assert_eq!(release, None);
}

#[test]
fn elektra_ticks_preserve_animation_clock_but_new_firing_restarts() {
    assert_eq!(start_weapon_fire_animation(None, 7), Some((7, 0.0)));
    assert_eq!(start_weapon_fire_animation(Some((7, 0.4)), 7), Some((7, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((6, 0.4)), 7), Some((7, 0.0)));
    assert_eq!(start_weapon_fire_animation(Some((6, 0.4)), 6), Some((6, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((1, 0.4)), 1), Some((1, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((0, 0.4)), 0), Some((0, 0.0)));
}

fn advance_hyperblaster_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
                               active: usize, held: bool, ammo: i32, dt: f32, frame_time: f32) -> bool {
    if active != 6 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 30.0 * frame_time { *release = None; }
    }
    let _ = ammo;
    if fire.is_some_and(|(weapon, elapsed)| weapon == 6 &&
        (active != 6 || (!held && elapsed >= super::map_view::hyperblaster_startup_duration(frame_time)))) {
        *fire = None;
        if active == 6 {
            *release = Some(0.0);
            return true;
        }
    }
    false
}

#[derive(Debug, Default)]
struct MachinegunEvents {
    startup_fired: bool,
    loop_start: Option<f32>,
    next_event: usize,
}

impl MachinegunEvents {
    fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let mut shots = 0;
        if !self.startup_fired && elapsed >= frame_time {
            self.startup_fired = true;
            shots += 1;
        }
        let startup = 3.0 * frame_time;
        if self.loop_start.is_none() {
            if elapsed >= startup {
                self.loop_start = Some(elapsed);
            }
            return shots;
        }
        let loop_ft = frame_time * 1.5;
        let start = self.loop_start.unwrap();
        let offsets = [0.0, 3.0, 6.0, 9.0, 12.0];
        while self.next_event < offsets.len()
            && elapsed >= start + offsets[self.next_event] * loop_ft
        {
            shots += 1;
            self.next_event += 1;
        }
        if self.next_event == offsets.len() {
            self.loop_start = Some(elapsed);
            self.next_event = 0;
        }
        shots
    }
}

#[derive(Debug)]
struct ElektraEvents {
    next_tick: f32,
}

impl ElektraEvents {
    fn new(frame_time: f32) -> Self {
        Self { next_tick: 10.0 * frame_time }
    }

    fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let ft = frame_time.max(0.001);
        let mut shots = 0;
        while elapsed >= self.next_tick {
            shots += 1;
            self.next_tick += ft;
            if shots >= 4 {
                self.next_tick = elapsed + ft;
                break;
            }
        }
        shots
    }
}

#[derive(Debug, Default)]
struct HyperblasterEvents {
    loop_start: Option<f32>,
    next_event: usize,
}

impl HyperblasterEvents {
    // Completion installs a new action; its first-frame event is delivered by
    // a later action update. Loop completion similarly re-enters at that update's
    // time instead of carrying the previous loop's overshoot forward.
    fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let frame_time = super::map_view::hyperblaster_startup_duration(frame_time) / 10.0;
        if self.loop_start.is_none() {
            if elapsed >= 10.0 * frame_time { self.loop_start = Some(elapsed); }
            return 0;
        }
        let start = self.loop_start.unwrap();
        let offsets = [0.0, 3.0, 6.0, 9.0, 12.0];
        let mut shots = 0;
        while self.next_event < offsets.len()
            && elapsed >= start + offsets[self.next_event] * frame_time {
            shots += 1;
            self.next_event += 1;
        }
        if self.next_event == offsets.len() {
            self.loop_start = Some(elapsed);
            self.next_event = 0;
        }
        shots
    }

    fn pose_elapsed(&self, elapsed: f32, frame_time: f32) -> f32 {
        self.loop_start.map_or(elapsed, |start|
            super::map_view::hyperblaster_startup_duration(frame_time) + (elapsed - start).max(0.0))
    }
}

#[test]
fn hyperblaster_events_follow_descriptor_frames_and_loop_reentry() {
    let mut events = HyperblasterEvents::default();
    assert_eq!(events.advance(0.49, 0.05), 0);
    assert_eq!(events.advance(0.50, 0.05), 0);
    assert_eq!(events.advance(0.51, 0.05), 1);
    assert_eq!(events.advance(0.64, 0.05), 0);
    assert_eq!(events.advance(0.66, 0.05), 1);
    assert_eq!(events.advance(1.11, 0.05), 3);
    assert!((events.pose_elapsed(1.11, 0.05) - 0.5).abs() < 0.0001);
    assert_eq!(events.advance(1.12, 0.05), 1);
    assert_eq!(events.advance(1.12, 0.05), 0);
}

#[derive(Debug, PartialEq, Eq)]
enum HyperblasterFireGate { Start, Wait, Ready }

fn hyperblaster_fire_gate(current: Option<(usize, f32)>, frame_time: f32) -> HyperblasterFireGate {
    match current {
        Some((6, elapsed)) if elapsed >= super::map_view::hyperblaster_startup_duration(frame_time) =>
            HyperblasterFireGate::Ready,
        Some((6, _)) => HyperblasterFireGate::Wait,
        _ => HyperblasterFireGate::Start,
    }
}

#[test]
fn hyperblaster_release_starts_once_finishes_and_is_cleared_on_switch() {
    let mut fire = Some((6, 0.6));
    let mut release = None;
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, true, 1, 0.1, 0.05));
    assert_eq!((fire, release), (Some((6, 0.6)), None));
    assert!(advance_hyperblaster_release(&mut fire, &mut release, 6, false, 1, 0.1, 0.05));
    assert_eq!((fire, release), (None, Some(0.0)));
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, false, 1, 0.1, 0.05));
    assert_eq!(release, Some(0.1));
    advance_hyperblaster_release(&mut fire, &mut release, 6, false, 1, 1.5, 0.05);
    assert_eq!(release, None);
    fire = Some((6, 0.4));
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, true, 0, 0.1, 0.05));
    assert_eq!((fire, release), (Some((6, 0.4)), None));
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 2, false, 0, 0.1, 0.05));
    assert_eq!(release, None);
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let sounds = Path::new(&data).join("Sounds");
        for path in ["weapon/hyperblaster/start_1.wav", "weapon/hyperblaster/stop.wav"] {
            assert!(!SfxPlayer::load_wav(&sounds, path).unwrap().pcm.is_empty(), "{path}");
        }
    }
}

#[test]
fn hyperblaster_firing_waits_for_startup_and_restarts_after_interruption() {
    let frame_time = 0.05;
    let mut fire = None;
    let mut release = None;
    let mut ammo = 3;
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Start);
    fire = start_weapon_fire_animation(fire, 6);
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Wait);
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, false, ammo, 0.01, frame_time));
    assert_eq!(fire, Some((6, 0.0)));
    fire = Some((6, 0.499));
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Wait);
    assert_eq!(ammo, 3);
    fire = Some((6, 0.5));
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Ready);
    ammo -= 1;
    assert_eq!(ammo, 2);
    assert_eq!(hyperblaster_fire_gate(Some((6, 0.75)), frame_time), HyperblasterFireGate::Ready);
    assert!(advance_hyperblaster_release(&mut fire, &mut release, 6, false, ammo, 0.01, frame_time));
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Start);
    fire = start_weapon_fire_animation(fire, 6);
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Wait);
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 2, true, ammo, 0.01, frame_time));
    assert_eq!(fire, None);
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Start);
    assert_eq!(hyperblaster_fire_gate(Some((6, 0.329)), f32::NAN), HyperblasterFireGate::Wait);
    assert_eq!(hyperblaster_fire_gate(Some((6, 0.34)), f32::NAN), HyperblasterFireGate::Ready);
}

#[test]
fn elektra_loop_requires_active_firing_and_ammunition() {
    let active = |in_game, held, console, finished, noclip, weapon, ammo, fire| {
        elektra_loop_should_play(in_game, held, console, finished, noclip, weapon, ammo, fire, 0.033)
    };
    assert!(active(true, true, false, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, false, 7, 1, Some((7, 0.1))));
    assert!(!active(false, true, false, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, false, false, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, true, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, true, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, true, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, false, 6, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, false, 7, 0, Some((7, 0.4))));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), "weapon/elektra/elektra_fire_loop.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

#[test]
fn machinegun_elektra_and_sonic_ammo_slot_match_og() {
    assert_eq!(weapon_ammo_slot(6), 6);
    assert_eq!(weapon_ammo_slot(8), 6);
    assert_eq!(weapon_ammo_slot(7), 7);

    let mut mg = MachinegunEvents::default();
    assert_eq!(mg.advance(0.01, 0.033), 0);
    assert_eq!(mg.advance(0.033, 0.033), 1); // frame 21
    assert_eq!(mg.advance(0.099, 0.033), 0); // enters loop at 3 * 0.033
    assert_eq!(mg.advance(0.100, 0.033), 1); // loop frame 31
    assert_eq!(mg.advance(0.100 + 3.0 * 0.033 * 1.5, 0.033), 1); // loop frame 34

    let mut el = ElektraEvents::new(0.033);
    assert_eq!(el.advance(0.10, 0.033), 0); // startup 20..30
    assert_eq!(el.advance(0.32, 0.033), 0);
    assert_eq!(el.advance(0.33, 0.033), 1); // frame 30
    assert_eq!(el.advance(0.363, 0.033), 1);

    let rules = super::map_view::WeaponRulesOverrides::default();
    let owned = [true, true, false, false, false, false, true, false, true];
    let mut ammo = [999, 10, 0, 0, 0, 0, 100, 0, 0];
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 1, &rules), Some(8));
    ammo[6] = 50; // enough for HyperBlaster (6), not Sonic (8)
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 1, &rules), Some(6));
    ammo[6] = 0;
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 6, &rules), Some(1));
    ammo[1] = 0;
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 1, &rules), Some(0));

    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let dm = std::fs::read(Path::new(&data).join("Scripts/DMRules.scr")).unwrap();
        let arcade = super::map_view::parse_weapon_rules_from_script(&dm, "Arcade");
        let tactical = super::map_view::parse_weapon_rules_from_script(&dm, "Tactical");
        assert_eq!(arcade.damages[6], 17);
        assert_eq!(tactical.damages[6], 75);
        assert_eq!(arcade.sonic_shot_size, 100);
    }
}

#[cfg(test)]
fn bot_shot_gain(source: [f32; 3], listener: [f32; 3]) -> f32 {
    let distance = source.iter().zip(listener).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
    if !distance.is_finite() { return 0.0; }
    (1.0 - (distance - 128.0).max(0.0) / 1920.0).clamp(0.0, 1.0)
}

const HUD_WEAPONS: [&str; 9] = [
    "Pistol",
    "MachineGun",
    "Shotgun",
    "Grenade Launcher",
    "Rifle",
    "Rocket Launcher",
    "HyperBlaster",
    "Elektra",
    "Sonic",
];

// Preview scoring: a player frag is credited on a bot's alive-to-dead
// transition during player weapon processing; team kills subtract one.
fn player_frag_delta(team_game: bool, victim_team: Option<&[u8]>) -> i32 {
    if team_game && victim_team == Some(b"1") { -1 } else { 1 }
}

fn preview_team_scores(player_frags: i32, bots: &[(Option<&[u8]>, i32)]) -> (i32, i32) {
    let mut scores = (player_frags, 0i32);
    for (team, frags) in bots {
        match *team {
            Some(b"1") => scores.0 = scores.0.saturating_add(*frags),
            Some(b"2") => scores.1 = scores.1.saturating_add(*frags),
            _ => {}
        }
    }
    scores
}

// Stable ties retain roster order (local player first); this is a preview
// ordering, not a claim about the original game's tie-break rules.
fn preview_standings(scores: &[(i32, u32)]) -> Vec<usize> {
    let mut order: Vec<_> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].0.cmp(&scores[a].0).then(scores[a].1.cmp(&scores[b].1)));
    order
}

fn visible_standings(total: usize, capacity: usize) -> (usize, usize) {
    if total <= capacity { (total, 0) }
    else if capacity == 0 { (0, total) }
    else { (capacity - 1, total - (capacity - 1)) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MatchResult { Win, Loss, Draw }

fn team_match_result(limit: Option<i32>, blue: i32, red: i32) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    if blue < limit && red < limit { return None; }
    Some(match blue.cmp(&red) {
        std::cmp::Ordering::Greater => MatchResult::Win,
        std::cmp::Ordering::Less => MatchResult::Loss,
        std::cmp::Ordering::Equal => MatchResult::Draw,
    })
}

fn deathmatch_result(limit: Option<i32>, player: i32, bots: impl Iterator<Item = i32>) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    let best_bot = bots.max();
    if player < limit && best_bot.is_none_or(|score| score < limit) { return None; }
    Some(match best_bot {
        Some(score) if score > player => MatchResult::Loss,
        Some(score) if score == player => MatchResult::Draw,
        _ => MatchResult::Win,
    })
}

struct ActiveGameSession {
    mission_title: String,
    task_type: String,
    score_limit: Option<i32>,
    mission_index: Option<usize>,
    match_result: Option<MatchResult>,
    ctf: Option<crate::engine::ctf::CtfMatch>,
    team_score_audio: crate::engine::ctf::TeamScoreAudio,
    deathmatch_score_audio: crate::engine::ctf::DeathmatchScoreAudio,
    bot_skill: usize,
    feet_pos: [f32; 3],
    velocity: [f32; 3],
    on_ground: bool,
    noclip: bool,
    health: i32,
    deaths: u32,
    frags: i32,
    armor: i32,
    active_weapon: usize,
    owned_weapons: [bool; 9],
    ammo: [i32; 9],
    fire_cooldown: f32,
    recoil_kick: f32,
    weapon_fire_animation: Option<(usize, f32)>,
    elektra_release_elapsed: Option<f32>,
    machinegun_release_elapsed: Option<f32>,
    hyperblaster_release_elapsed: Option<f32>,
    hyperblaster_events: Option<HyperblasterEvents>,
    machinegun_events: Option<MachinegunEvents>,
    elektra_events: Option<ElektraEvents>,
    muzzle_flash_timer: f32,
    projectiles: Vec<super::map_view::Projectile>,
    impacts: Vec<super::map_view::ImpactEffect>,
    hurt_cooldown: f32,
    teleport_cooldown: f32,
    jumppad_cooldown: f32,
    player_model: Vec<u8>,
    water_level: u8,
    underwater_sound_timer: f32,
    air_timer: f32,
    drown_tick_timer: f32,
    drown_damage: i32,
    step_sound_cooldown: f32,
    pain_sound_cooldown: f32,
    brass_sound_timer: Option<f32>,
    weapon_rules: super::map_view::WeaponRulesOverrides,
    sonic_clouds: Vec<([f32; 3], f32)>,
    weapon_switch: Option<WeaponSwitchState>,
    weapon_hand: u8,
    v_gun_offset: [f32; 3],
    tactical_bleed: [i8; 4],
    tactical_bleed_accum: f32,
    tactical_bleed_drop_timer: f32,
    tactical_organ_damage: [i16; 4],
    view_weapon_spring: ViewWeaponSpring,
    medipacks: i32,
    boomer_timer: f32,
    protector_timer: f32,
    protector_regen_timer: f32,
    fatality_timer: f32,
    target_player_hint: Option<(String, u8, f32)>,
    damage_view_kick: (f32, f32, f32),
    damage_indicator: Option<(f32, f32, f32)>,
    weapon_bar_highlight_timer: f32,
    match_elapsed: f32,
    third_person: bool,
    bob_cycle: f32,
    bob_xy_speed: f32,
    view_origin_spring: ViewOriginSpring,
    view_origin_spring_offset: [f32; 3],
    death_cam: Option<(f32, f32)>,
    death_gibbed: bool,
}

#[derive(Clone, Copy, Default)]
struct ViewWeaponSpring {
    offset: [f32; 3],
    vel: [f32; 3],
    prev_yaw: f32,
    prev_pitch: f32,
    initialized: bool,
}

impl ViewWeaponSpring {
    /// Damped 3-axis viewmodel lag matching `ClientCalculateViewWeaponTransform` (`0x10014650`)
    /// and `StepDampedSpringVector3` (`0x1001bdc0`) using `v_mViewKolbasa_*` defaults.
    fn step(
        &mut self,
        yaw_deg: f32,
        pitch_deg: f32,
        vel_z: f32,
        dt: f32,
        tactical_mode: bool,
        leg_damage: i16,
        arm_damage: i16,
        time_sec: f32,
    ) -> [f32; 3] {
        if !self.initialized {
            self.prev_yaw = yaw_deg;
            self.prev_pitch = pitch_deg;
            self.initialized = true;
            return [0.0; 3];
        }
        let mut dyaw = yaw_deg - self.prev_yaw;
        if dyaw > 180.0 { dyaw -= 360.0; }
        if dyaw < -180.0 { dyaw += 360.0; }
        let dpitch = pitch_deg - self.prev_pitch;
        self.prev_yaw = yaw_deg;
        self.prev_pitch = pitch_deg;

        self.offset[1] = (self.offset[1] + dyaw * 0.12).clamp(-8.0, 8.0);
        let z_limit = if tactical_mode { 4.0 } else { 16.0 };
        self.offset[2] = (self.offset[2] - dpitch * 0.12 - vel_z * 0.002 * dt).clamp(-z_limit, z_limit);
        self.offset[0] = self.offset[0].clamp(-8.0, 8.0);

        let mut remaining = dt.clamp(0.001, 0.25);
        // `ClientUpdateViewBobAndAngles` (`0x1001cd60`): Tactical leg damage scales spring stiffness/damping.
        let (impulse_scale, damping, base_stiffness) = if tactical_mode && leg_damage >= 50 {
            (2.5 * 0.6, 0.015f32, 3.8f32)
        } else if tactical_mode && leg_damage >= 15 {
            (2.5 * 0.8, 0.015f32, 4.2f32)
        } else {
            (2.5f32, 0.0002f32, 5.95f32)
        };
        while remaining > 0.0 {
            let sub = remaining.min(0.02);
            remaining -= sub;
            let follow_rate = 1.7f32;
            for i in 0..3 {
                let stiffness = if i == 2 && self.offset[2] > 0.0 { base_stiffness + 5.5 } else { base_stiffness };
                let accel = -self.offset[i] * follow_rate - self.vel[i] * impulse_scale;
                self.vel[i] = (self.vel[i] + accel * sub * stiffness) / (1.0 + sub * damping);
                self.offset[i] += self.vel[i] * sub;
            }
        }
        if tactical_mode && arm_damage >= 15 {
            let amp = if arm_damage >= 50 { 0.85 } else { 0.4 };
            self.offset[0] = (self.offset[0] + (time_sec * 4.7).sin() * amp * dt * 8.0).clamp(-8.0, 8.0);
            self.offset[1] = (self.offset[1] + (time_sec * 3.9).cos() * amp * dt * 8.0).clamp(-8.0, 8.0);
        }
        for axis in &mut self.offset {
            if *axis > 0.02 {
                *axis -= 0.02;
            } else if *axis < -0.02 {
                *axis += 0.02;
            } else {
                *axis = 0.0;
            }
        }
        self.offset
    }
}

#[derive(Clone, Copy, Default)]
struct ViewOriginSpring {
    offset: [f32; 3],
    vel: [f32; 3],
    prev_origin: [f32; 3],
    prev_vel: [f32; 3],
    initialized: bool,
}

impl ViewOriginSpring {
    fn reset(&mut self) {
        *self = Self::default();
    }

    /// Damped 3-axis view-origin spring matching `g_Client_view_origin_spring` in
    /// `ClientApplyFirstPersonViewOffsets` (`0x10015030`) and `StepDampedSpringVector3` (`0x1001bdc0`).
    fn step(&mut self, origin: [f32; 3], vel: [f32; 3], dt: f32) -> [f32; 3] {
        if !self.initialized || dt <= 0.0 {
            self.prev_origin = origin;
            self.prev_vel = vel;
            self.initialized = true;
            return [0.0; 3];
        }
        let mut delta = [
            origin[0] - (self.prev_origin[0] + self.prev_vel[0] * dt),
            origin[1] - (self.prev_origin[1] + self.prev_vel[1] * dt),
            origin[2] - (self.prev_origin[2] + self.prev_vel[2] * dt),
        ];
        self.prev_origin = origin;
        self.prev_vel = vel;

        let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if dist > 0.1 {
            let speed = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
            if speed > 0.0 && dist < speed * dt {
                let inv_d = 1.0 / dist;
                let inv_s = 1.0 / speed;
                let dot = (delta[0] * inv_d) * (vel[0] * inv_s)
                    + (delta[1] * inv_d) * (vel[1] * inv_s)
                    + (delta[2] * inv_d) * (vel[2] * inv_s);
                if dot > 0.0 {
                    let scale = dot - 1.0;
                    delta[0] *= scale;
                    delta[1] *= scale;
                    delta[2] *= scale;
                }
            }
        }
        delta[0] *= 0.2;
        delta[1] *= 0.2;
        for i in 0..3 {
            self.offset[i] = (self.offset[i] - delta[i]).clamp(-32.0, 32.0);
        }
        self.offset[0] = self.offset[0].clamp(-10.0, 10.0);
        self.offset[1] = self.offset[1].clamp(-10.0, 10.0);
        self.offset[2] = self.offset[2].clamp(-30.0, 30.0);
        if self.offset[2] > 7.0 {
            self.offset[2] = 7.0;
            if self.vel[2] > 0.0 {
                self.vel[2] *= 0.1;
            }
        }

        let mut remaining = dt.clamp(0.001, 1.0);
        while remaining > 0.0 {
            let sub = remaining.min(0.02);
            remaining -= sub;
            let impulse_scale = 0.7f32;
            let damping = 4.0f32;
            let base_stiffness = 0.0002f32;
            for i in 0..3 {
                let stiffness = if i == 2 && self.offset[2] > 0.0 {
                    base_stiffness + 5.5
                } else {
                    base_stiffness
                };
                let old_off = self.offset[i];
                self.offset[i] -= self.vel[i] * impulse_scale * sub;
                let d = damping * sub;
                self.offset[i] /= 1.0 + d + d * d * d;
                let s = (stiffness + 1e-5) * sub;
                if self.offset[i] <= 0.0 {
                    self.offset[i] = (self.offset[i] + s).min(0.0);
                } else {
                    self.offset[i] = (self.offset[i] - s).max(0.0);
                }
                self.vel[i] += sub * 50.0 * (old_off + self.offset[i]) * 0.5;
            }
        }
        for axis in &mut self.offset {
            if *axis > 0.12 {
                *axis -= 0.12;
            } else if *axis < -0.12 {
                *axis += 0.12;
            } else {
                *axis = 0.0;
            }
        }
        [
            self.offset[0].clamp(-10.0, 10.0),
            self.offset[1].clamp(-10.0, 10.0),
            self.offset[2].clamp(-25.0, 25.0),
        ]
    }
}

#[test]
fn view_origin_spring_smooths_step_up_and_decays_to_zero() {
    let mut spring = ViewOriginSpring::default();
    assert_eq!(spring.step([0.0, 0.0, 50.0], [0.0, 0.0, 0.0], 1.0 / 60.0), [0.0; 3]);
    // Sudden +16 unit step-up produces a negative Z offset that pulls the eye down toward the old height.
    let off = spring.step([0.0, 0.0, 66.0], [0.0, 0.0, 0.0], 1.0 / 60.0);
    assert!(off[2] < -10.0 && off[2] >= -25.0, "unexpected step-up offset: {off:?}");
    let mut settled = off;
    for _ in 0..120 {
        settled = spring.step([0.0, 0.0, 66.0], [0.0, 0.0, 0.0], 1.0 / 60.0);
    }
    assert!(settled[2].abs() < 0.01, "spring did not settle: {settled:?}");
}

fn shotgun_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = super::map_view::shotgun_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
}

fn grenade_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = super::map_view::grenade_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
}

#[test]
fn grenade_reload_sound_crosses_boundary_once_even_on_long_frames() {
    let (fire_end, _) = super::map_view::grenade_cycle_times(0.033);
    assert!(!grenade_reload_event_crossed(0.0, fire_end - 0.001, 0.033));
    assert!(grenade_reload_event_crossed(fire_end - 0.01, fire_end + 0.5, 0.033));
    assert!(!grenade_reload_event_crossed(fire_end, fire_end + 0.5, 0.033));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), "weapon/gl/reload.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

#[test]
fn shotgun_reload_sound_crosses_boundary_once_even_on_long_frames() {
    let (fire_end, _) = super::map_view::shotgun_cycle_times(0.033);
    assert!(!shotgun_reload_event_crossed(0.0, fire_end - 0.001, 0.033));
    assert!(shotgun_reload_event_crossed(fire_end - 0.01, fire_end + 0.1, 0.033));
    assert!(!shotgun_reload_event_crossed(fire_end, fire_end + 0.1, 0.033));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let sounds = Path::new(&data).join("Sounds");
        let wav = SfxPlayer::load_wav(&sounds, "weapon/shotgun/shotgun_reload.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

impl ActiveGameSession {
    fn reset_death_loadout(&mut self) {
        self.active_weapon = 0;
        self.owned_weapons = [true, false, false, false, false, false, false, false, false];
        self.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
        self.fire_cooldown = 0.0;
        self.recoil_kick = 0.0;
        self.weapon_fire_animation = None;
        self.elektra_release_elapsed = None;
        self.machinegun_release_elapsed = None;
        self.hyperblaster_release_elapsed = None;
        self.hyperblaster_events = None;
        self.muzzle_flash_timer = 0.0;
        self.water_level = 0;
        self.underwater_sound_timer = 0.0;
        self.air_timer = 20.0;
        self.drown_tick_timer = 0.0;
        self.drown_damage = 2;
        self.step_sound_cooldown = 0.0;
        self.pain_sound_cooldown = 0.0;
        self.brass_sound_timer = None;
        self.tactical_bleed = [0; 4];
        self.tactical_bleed_accum = 0.0;
        self.tactical_bleed_drop_timer = 0.0;
        self.tactical_organ_damage = [0; 4];
        self.view_weapon_spring = ViewWeaponSpring::default();
        self.medipacks = 0;
        self.boomer_timer = 0.0;
        self.protector_timer = 0.0;
        self.protector_regen_timer = 0.0;
        self.fatality_timer = 0.0;
        self.target_player_hint = None;
        self.damage_view_kick = (0.0, 0.0, 0.0);
        self.bob_cycle = 0.0;
        self.bob_xy_speed = 0.0;
        self.view_origin_spring.reset();
        self.view_origin_spring_offset = [0.0; 3];
        self.death_cam = None;
        self.death_gibbed = false;
    }
}

fn weapon_fire_sound_candidates(weapon_idx: usize) -> &'static [&'static str] {
    match weapon_idx {
        0 => &["weapon/pistol/shot_2.wav"],
        1 => &["weapon/mg/mg_1.wav", "weapon/mg/mg_2.wav"],
        2 => &["weapon/shotgun/shot_1.wav"],
        3 => &["weapon/gl/shot.wav"],
        4 => &["weapon/rifle/shot.wav"],
        5 => &["weapon/rl/rl_6_1.wav", "weapon/rl/rl_4_1.wav", "weapon/rl/rl_1_1.wav"],
        6 => &["weapon/hyperblaster/shot.wav"],
        7 => &["weapon/elektra/elektra_fire_loop.wav"],
        _ => &["weapon/supersonic/shot.wav"],
    }
}

fn play_weapon_fire_sound(sfx: &mut SfxPlayer, weapon_idx: usize, source: Option<[f32; 3]>) {
    if weapon_idx == 7 && source.is_none() {
        return;
    }
    let candidates = weapon_fire_sound_candidates(weapon_idx);
    match source {
        Some(pos) => {
            let gain = if weapon_idx == 7 { 0.8 } else { 1.0 };
            sfx.play_variant_at(candidates, pos, gain);
        }
        None => sfx.play_variant(candidates),
    }
}

fn play_breakable_sound(sfx: &mut SfxPlayer, map: &mut super::map_view::LoadedMap, pos: [f32; 3]) {
    if let Some(custom) = map.take_last_break_sound() {
        sfx.play_at(&custom, pos, 1.0);
    } else {
        sfx.play_variant_at(&["misc/glass_1.wav", "misc/glass_2.wav"], pos, 1.0);
    }
}

fn play_player_pain_sound(sfx: &mut SfxPlayer, sess: &mut ActiveGameSession) {
    if sess.pain_sound_cooldown <= 0.0 {
        sfx.play_player_model_sound(&sess.player_model, player_pain_filename(sess.health), 1.0);
        sess.pain_sound_cooldown = 0.5;
    }
}

fn normalize_player_model_name(raw: Option<&[u8]>) -> Vec<u8> {
    let Some(raw) = raw else { return b"baster".to_vec(); };
    let text = String::from_utf8_lossy(raw);
    let mut name = text.trim();
    if let Some(rest) = name.strip_prefix("players/").or_else(|| name.strip_prefix("players\\"))
        .or_else(|| name.strip_prefix("Players/")).or_else(|| name.strip_prefix("Players\\"))
    {
        name = rest;
    }
    if let Some(stem) = name.strip_suffix(".smd").or_else(|| name.strip_suffix(".SMD")) {
        name = stem;
    }
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        name.as_bytes().to_vec()
    } else {
        b"baster".to_vec()
    }
}

fn is_team_game(task_type: &str) -> bool {
    task_type.eq_ignore_ascii_case("Team")
        || task_type.eq_ignore_ascii_case("CTF")
        || task_type.eq_ignore_ascii_case("Domination")
        || task_type.eq_ignore_ascii_case("Assault")
}

fn play_player_death_sound(sfx: &mut SfxPlayer, sess: &ActiveGameSession) {
    if sess.health <= -40 {
        sfx.play_variant(&["misc/gib_sound.wav", "misc/gib_sound_2.wav"]);
    }
    let variants = ["death1.wav", "death2.wav", "death3.wav"];
    let idx = (sess.deaths as usize) % variants.len();
    sfx.play_player_model_sound(&sess.player_model, variants[idx], 1.0);
}

fn play_player_death_and_spawn_sound(sfx: &mut SfxPlayer, sess: &ActiveGameSession) {
    play_player_death_sound(sfx, sess);
    sfx.play("misc/spawn.wav");
}

// SDL mouse coordinates are window-relative, with the origin at the top left.
// OpenGL viewport coordinates are framebuffer pixels, with the origin at the bottom left.
fn game_viewport(game: (i32, i32), window: (i32, i32), pixels: (i32, i32)) -> (i32, i32, i32, i32) {
    let scale_x = pixels.0 as f64 / window.0.max(1) as f64;
    let scale_y = pixels.1 as f64 / window.1.max(1) as f64;
    let width = (game.0.max(1) as f64 * scale_x).round() as i32;
    let height = (game.1.max(1) as f64 * scale_y).round() as i32;
    (0, pixels.1 - height, width, height)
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
    textures_dir: Option<PathBuf>,
    mission_preview: Option<GlTexture>,
    iface_tex: Option<GlTexture>,
    crosshair_tex: Option<GlTexture>,
    crosshair_ring_tex: Option<GlTexture>,
    weapon_hud_icons: [Option<GlTexture>; 9],
    player_portraits: Vec<(&'static str, GlTexture)>,
    font: Option<BitmapFont>,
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
    advanced_graphics_open: bool,
    pause_menu_open: bool,
    binding_wait: Option<usize>,
    welcome_open: bool,
    welcome_show_next: bool,
    console_open: bool,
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
    hud_feed: Vec<(String, f32)>,
    console_input: String,
    console_lines: Vec<String>,
    mouse_vx: f32,
    mouse_vy: f32,
    start_time: Instant,
    last_frame_time: Instant,
    fps_smoothed: f32,
    music: MenuMusicPlayer,
    sfx: SfxPlayer,
    active_map: Option<super::map_view::LoadedMap>,
    demo_player: Option<crate::engine::demo::DemoPlayer<std::io::BufReader<std::fs::File>>>,
    demo_playing_name: Option<String>,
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
    last_mouse_x: f32,
    last_mouse_y: f32,
}

impl Sdl3Window {
    unsafe fn set_game_viewport(&self) {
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

    fn start_menu_music(&mut self) {
        self.music.play(crate::engine::music::FIRST_TRACK, true);
    }

    fn update_music(&mut self) {
        self.music.update();
    }

    fn set_relative_mouse(&mut self, enabled: bool) {
        let enabled = enabled && self.controls_settings.capture_mouse;
        if self.relative_mouse != enabled {
            if unsafe { SDL_SetWindowRelativeMouseMode(self.window, enabled) } {
                self.relative_mouse = enabled;
            } else {
                eprintln!("ShineNative: could not change mouse capture");
            }
        }
    }

    fn exit_to_menu(&mut self) {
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

    fn load_map(&mut self, map_name: &str, mission_index: Option<usize>, engine_state: &mut EngineFrameState) {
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
        match super::map_view::load_slv_map_with_sky_uploader_and_shift(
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
                    .map(|bytes| super::map_view::parse_weapon_rules_from_script(&bytes, mod_game))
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
                    feet[2] + super::map_view::PLAYER_EYE_HEIGHT,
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

    fn start_demo(&mut self, path: &Path) {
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

    fn update_demo(&mut self, dt: f32, engine_state: &mut EngineFrameState) {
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

    fn save_render_cvars_to_shine_ini(&self) -> std::io::Result<PathBuf> {
        let path = PathBuf::from("Shine.ini");
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let entries: [(&str, String); 13] = [
            ("NoDraw", i32::from(self.no_draw).to_string()),
            ("DrawWorld", i32::from(self.draw_world).to_string()),
            ("NoCull", i32::from(self.no_cull).to_string()),
            ("LockPVS", i32::from(self.lock_pvs).to_string()),
            ("ShowLines", i32::from(self.show_lines).to_string()),
            ("ShowNormals", i32::from(self.show_normals).to_string()),
            ("FullBright", i32::from(self.full_bright).to_string()),
            ("NoBindTextures", i32::from(self.no_bind_textures).to_string()),
            ("NoMeshModel", i32::from(self.no_mesh_model).to_string()),
            ("PortalsRecursive", i32::from(self.portals_recursive).to_string()),
            ("TwoPartFog", i32::from(self.two_part_fog).to_string()),
            ("SmoothDlights", i32::from(self.smooth_dlights).to_string()),
            ("SkyAlways", i32::from(self.sky_always).to_string()),
        ];
        let mut out = existing;
        if !out.contains("[Render]") {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("[Render]\n");
        }
        for (k, v) in entries {
            let line = format!("{k}={v}");
            if let Some(pos) = out.find(&format!("{k}=")) {
                let end = out[pos..].find('\n').map_or(out.len(), |i| pos + i);
                out.replace_range(pos..end, &line);
            } else {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&line);
                out.push('\n');
            }
        }
        std::fs::write(&path, out)?;
        Ok(path)
    }

    fn query_renderer_cvar(&self, name: &str) -> Option<String> {
        Some(match name {
            "r_nodraw" => i32::from(self.no_draw).to_string(),
            "r_drawworld" => i32::from(self.draw_world).to_string(),
            "r_nocull" => i32::from(self.no_cull).to_string(),
            "r_lockpvs" => i32::from(self.lock_pvs).to_string(),
            "r_showlines" => i32::from(self.show_lines).to_string(),
            "r_shownormals" => i32::from(self.show_normals).to_string(),
            "r_fullbright" => i32::from(self.full_bright).to_string(),
            "r_nobindtextures" => i32::from(self.no_bind_textures).to_string(),
            "r_nomeshmodel" => i32::from(self.no_mesh_model).to_string(),
            "r_portalsrecursive" => i32::from(self.portals_recursive).to_string(),
            "r_twopartfog" => i32::from(self.two_part_fog).to_string(),
            "r_smoothdlights" => i32::from(self.smooth_dlights).to_string(),
            "r_skyalways" => i32::from(self.sky_always).to_string(),
            "r_ambientlightscale" => format!("{:.3}", self.ambient_light_scale),
            "r_directlightscale" => format!("{:.3}", self.direct_light_scale),
            "r_wavescale" => format!("{:.3}", self.wave_scale),
            "r_znear" => format!("{:.3}", self.z_near),
            "r_zfar" => format!("{:.1}", self.z_far),
            "r_coronafade" => format!("{:.3}", self.corona_fade),
            "r_meshmodellodbias" => format!("{:.1}", self.mesh_model_lod_bias),
            "r_detaildistance" => format!("{:.1}", self.detail_distance),
            "r_detailscale" => format!("{:.3}", self.detail_scale),
            _ => return None,
        })
    }

    fn push_console_line(&mut self, line: String) {
        self.console_lines.push(line);
        if self.console_lines.len() > 64 {
            let drain = self.console_lines.len() - 64;
            self.console_lines.drain(..drain);
        }
    }

    fn drop_weapon_command(&mut self, arg: Option<&str>) -> String {
        let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) else {
            return "Not in a map.".to_string();
        };
        if sess.health <= 0 {
            return "Cannot drop weapon while dead.".to_string();
        }
        if let Some(name) = arg {
            let needle = name.trim().to_ascii_lowercase();
            let Some(idx) = super::map_view::WEAPONS.iter().position(|w| {
                w.name.to_ascii_lowercase().contains(&needle) || w.hand_smd.to_ascii_lowercase().contains(&needle)
            }) else {
                return format!("Unknown weapon: {name}");
            };
            if idx == sess.active_weapon && sess.owned_weapons[idx] {
                return "Can't drop - Weapon is in use".to_string();
            }
            if idx == 0 || !sess.owned_weapons[idx] || sess.ammo[idx] <= 0 {
                return format!("Cannot drop {}", super::map_view::WEAPONS[idx].name);
            }
            map.drop_weapon_at(sess.feet_pos, idx, sess.ammo[idx]);
            sess.owned_weapons[idx] = false;
            sess.ammo[idx] = 0;
            return format!("Dropped {}", super::map_view::WEAPONS[idx].name);
        }
        let idx = sess.active_weapon;
        if idx == 0 || !sess.owned_weapons[idx] || sess.ammo[idx] <= 0 {
            return "Can't drop - Weapon is in use".to_string();
        }
        map.drop_weapon_at(sess.feet_pos, idx, sess.ammo[idx]);
        sess.owned_weapons[idx] = false;
        sess.ammo[idx] = 0;
        let next = (1..9).rev().find(|&i| sess.owned_weapons[i]).unwrap_or(0);
        sess.active_weapon = next;
        sess.weapon_fire_animation = None;
        sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
        sess.weapon_bar_highlight_timer = 1.5;
        format!("Dropped {}", super::map_view::WEAPONS[idx].name)
    }

    fn execute_console_line(
        &mut self,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        let cmd = self.console_input.trim().to_string();
        self.console_input.clear();
        if cmd.is_empty() {
            return;
        }
        self.push_console_line(format!("> {cmd}"));
        let lower = cmd.to_ascii_lowercase();
        if lower == "clear" {
            self.console_lines.clear();
        } else if let Some(arg) = lower.strip_prefix("hand ") {
            if let Ok(h) = arg.trim().parse::<u8>() && h <= 2 {
                if let Some(ref mut sess) = self.game_session {
                    sess.weapon_hand = h;
                }
                self.push_console_line(format!("weapon hand = {h}"));
            }
        } else if let Some((axis, arg)) = lower
            .strip_prefix("v_gun_x ").map(|a| (0usize, a))
            .or_else(|| lower.strip_prefix("v_gun_y ").map(|a| (1usize, a)))
            .or_else(|| lower.strip_prefix("v_gun_z ").map(|a| (2usize, a)))
        {
            if let Ok(val) = arg.trim().parse::<f32>() && val.is_finite() {
                if let Some(ref mut sess) = self.game_session {
                    sess.v_gun_offset[axis] = val;
                }
                let name = ["v_Gun_X", "v_Gun_Y", "v_Gun_Z"][axis];
                self.push_console_line(format!("{name} = {val}"));
            }
        } else if lower == "usemedipack" {
            if let Some(ref mut sess) = self.game_session {
                if sess.medipacks > 0 && sess.health > 0 {
                    sess.medipacks -= 1;
                    super::map_view::apply_medipack_tactical_healing(
                        &mut sess.health,
                        100,
                        &mut sess.tactical_organ_damage,
                        &mut sess.tactical_bleed,
                        &sess.weapon_rules,
                    );
                    self.sfx.play("items/m_use.wav");
                    self.push_console_line("Used Medipack.".to_string());
                } else {
                    self.push_console_line("No medipack available.".to_string());
                }
            }
        } else if lower == "help" {
            self.push_console_line("Commands: help, clear, status, version, echo <t>, map <slv>, playdemo <path>, quit".to_string());
        } else if lower == "version" {
            self.push_console_line("Hired Team OS v1.0g (ShineNative SDL3/OpenGL)".to_string());
        } else if lower == "status" {
            self.push_console_line(format!(
                "res={}x{} fullscreen={} profile={} maps={}",
                self.width,
                self.height,
                self.sub_menu.fullscreen,
                self.sub_menu.active_profile,
                self.sub_menu.maps.len()
            ));
        } else if lower == "quit" || lower == "exit" {
            loop_state.quit_requested = true;
        } else if let Some(rest) = cmd.strip_prefix("echo ") {
            self.push_console_line(rest.to_string());
        } else if lower.starts_with("playdemo ") {
            self.start_demo(Path::new(cmd[9..].trim()));
        } else if lower.starts_with("map ") {
            let map_name = cmd[4..].trim().to_string();
            if map_name.is_empty() {
                self.push_console_line("Usage: map <name>".to_string());
            } else {
                self.load_map(&map_name, None, engine_state);
            }
        } else if lower == "disconnect" {
            self.exit_to_menu();
            engine_state.server_active = false;
            self.push_console_line("Disconnected from map.".to_string());
        } else if lower == "noclip" {
            let toggled = if let Some(ref mut sess) = self.game_session {
                sess.noclip = !sess.noclip;
                sess.velocity = [0.0; 3];
                Some(sess.noclip)
            } else {
                None
            };
            if let Some(on) = toggled {
                self.push_console_line(format!("noclip {}", if on { "ON" } else { "OFF" }));
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower == "give all" {
            if let Some(ref mut sess) = self.game_session {
                sess.owned_weapons = [true; 9];
                sess.ammo = [999, 200, 50, 50, 50, 50, 200, 100, 50];
                sess.health = 100;
                sess.armor = 100;
                self.push_console_line("Granted all weapons, ammo, health, and armor.".to_string());
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower.starts_with("name ") {
            let new_name = cmd[5..].trim();
            if !new_name.is_empty() {
                self.player_setup.name = new_name.to_string();
                let _ = native_player_setup_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                self.push_console_line(format!("Player name set to {}", self.player_setup.name));
            }
        } else if lower.starts_with("cl_color ") {
            if let Ok(val) = cmd[9..].trim().parse::<i32>() {
                self.player_setup.color = val;
                let _ = native_player_setup_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                self.push_console_line(format!("cl_color set to {val}"));
            } else {
                self.push_console_line("Usage: cl_color <int>".to_string());
            }
        } else if lower.starts_with("cl_crosshairetype ") {
            if let Ok(val) = cmd[18..].trim().parse::<u8>() {
                self.player_setup.crosshair_type = val.min(12);
                let _ = native_player_setup_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                self.push_console_line(format!("cl_crosshairetype set to {}", self.player_setup.crosshair_type));
            } else {
                self.push_console_line("Usage: cl_crosshairetype <0..12>".to_string());
            }
        } else if lower.starts_with("model ") {
            let model = normalize_player_model_name(Some(cmd[6..].as_bytes()));
            self.preferred_player_model = model.clone();
            self.player_setup.model = model.clone();
            let _ = native_player_setup_path()
                .ok_or_else(|| std::io::Error::other("no user data directory"))
                .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
            let model_str = String::from_utf8_lossy(&model).into_owned();
            if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
                sess.player_model = model.clone();
                let team_game = is_team_game(&sess.task_type);
                let data_dir = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf));
                let tex_dir = self.textures_dir.clone();
                if let Some(data) = data_dir.as_deref() {
                    map.load_local_player_model(
                        data,
                        &model,
                        team_game,
                        team_game.then_some(b"1"),
                        |tex_name| tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, tex_name, true)).map(|t| t.id),
                    );
                }
            }
            self.push_console_line(format!("Player model set to {model_str}"));
        } else if lower == "stop" {
            self.demo_recording_info = None;
            if let Some((rec, _)) = self.demo_recorder.take() {
                match rec.finish() {
                    Ok(()) => {
                        self.sub_menu.demos = scan_extension(find_data_subdir("Demos"), ".sdm");
                        self.push_console_line("Completed demo".to_string());
                    }
                    Err(e) => self.push_console_line(format!("Error closing demo: {e}")),
                }
            } else {
                self.push_console_line("Not recording a demo.".to_string());
            }
        } else if lower.starts_with("record ") {
            if self.demo_recorder.is_some() {
                self.push_console_line("Already recording".to_string());
            } else {
                let parts: Vec<&str> = cmd.split_whitespace().collect();
                if parts.len() < 2 {
                    self.push_console_line("Usage: record <demoname> [map]".to_string());
                } else {
                    let demo_arg = parts[1];
                    if parts.len() >= 3 {
                        self.load_map(parts[2], None, engine_state);
                    }
                    if let Some(map_name) = self.active_map.as_ref().map(|m| m.name.clone()) {
                        let demos_dir = find_data_subdir("Demos")
                            .or_else(|| find_data_subdir("Maps").and_then(|p| p.parent().map(|d| d.join("Demos"))));
                        if let Some(dir) = demos_dir {
                            let mut path = dir.join(demo_arg);
                            if path.extension().is_none() {
                                path.set_extension("sdm");
                            }
                            match crate::engine::demo::DemoRecorder::create(&path, &map_name) {
                                Ok(rec) => {
                                    let disp_name = path.file_name().and_then(|n| n.to_str()).unwrap_or(demo_arg).to_string();
                                    self.demo_recorder = Some((rec, Instant::now()));
                                    self.demo_recording_info = Some((disp_name, path.clone()));
                                    self.push_console_line(format!("Recording to '{}'", path.display()));
                                }
                                Err(e) => self.push_console_line(format!("ERROR: Couldn't open for writing: {e}")),
                            }
                        } else {
                            self.push_console_line("Data/Demos directory not found.".to_string());
                        }
                    } else {
                        self.push_console_line("Not in a map. Usage: record <demoname> <map>".to_string());
                    }
                }
            }
        } else if lower.starts_with("play ") || lower.starts_with("timedemo ") {
            let is_timedemo = lower.starts_with("timedemo ");
            let arg = cmd.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
            if arg.is_empty() {
                self.push_console_line(if is_timedemo { "Usage: timedemo <demoname>" } else { "Usage: play <demoname>" }.to_string());
            } else if let Some(demos_dir) = find_data_subdir("Demos") {
                let mut path = demos_dir.join(arg);
                if !path.is_file() && path.extension().is_none() {
                    path.set_extension("sdm");
                }
                self.start_demo(&path);
                if is_timedemo && self.demo_player.is_some() {
                    self.demo_timedemo = Some((Instant::now(), 0));
                }
            } else {
                self.push_console_line("Data/Demos directory not found.".to_string());
            }
        } else if let Some((cvar, val_str)) = lower.split_once(' ')
            && matches!(cvar, "scr_drawfps" | "scr_graphframetime" | "scr_graphvelocity" | "scr_printspeed" | "scr_centertime")
        {
            if cvar == "scr_centertime" {
                if let Ok(v) = val_str.trim().parse::<f32>() {
                    self.scr_centertime = v.clamp(0.5, 30.0);
                    self.push_console_line(format!("scr_centertime set to {:.1}", self.scr_centertime));
                } else {
                    self.push_console_line("Usage: scr_centertime <seconds>".to_string());
                }
            } else if let Ok(v) = val_str.trim().parse::<i32>() {
                let on = v != 0;
                match cvar {
                    "scr_drawfps" => self.scr_drawfps = on,
                    "scr_graphframetime" => self.scr_graph_frametime = on,
                    "scr_graphvelocity" => self.scr_graph_velocity = on,
                    "scr_printspeed" => self.scr_printspeed = on,
                    _ => {}
                }
                self.push_console_line(format!("{cvar} set to {v}"));
            } else {
                self.push_console_line(format!("Usage: {cvar} <0|1>"));
            }
        } else if let Some((cvar, val_str)) = lower.split_once(' ')
            && matches!(
                cvar,
                "r_nodraw"
                    | "r_drawworld"
                    | "r_nocull"
                    | "r_lockpvs"
                    | "r_showlines"
                    | "r_shownormals"
                    | "r_fullbright"
                    | "r_nobindtextures"
                    | "r_nomeshmodel"
                    | "r_portalsrecursive"
                    | "r_twopartfog"
                    | "r_smoothdlights"
                    | "r_skyalways"
                    | "r_ambientlightscale"
                    | "r_directlightscale"
                    | "r_wavescale"
                    | "r_znear"
                    | "r_zfar"
                    | "r_coronafade"
                    | "r_meshmodellodbias"
                    | "r_detaildistance"
                    | "r_detailscale"
            )
        {
            let trimmed = val_str.trim();
            match cvar {
                "r_ambientlightscale" | "r_directlightscale" | "r_wavescale" | "r_znear"
                | "r_zfar" | "r_coronafade" | "r_meshmodellodbias" | "r_detaildistance"
                | "r_detailscale" => {
                    if let Some(v) = trimmed.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        match cvar {
                            "r_ambientlightscale" => self.ambient_light_scale = v.clamp(0.0, 4.0),
                            "r_directlightscale" => self.direct_light_scale = v.clamp(0.0, 4.0),
                            "r_wavescale" => self.wave_scale = v.max(0.0),
                            "r_znear" => self.z_near = v.max(0.1).min(self.z_far - 1.0),
                            "r_zfar" => self.z_far = v.max(self.z_near + 1.0),
                            "r_coronafade" => self.corona_fade = v.max(0.0),
                            "r_meshmodellodbias" => self.mesh_model_lod_bias = v.max(1.0),
                            "r_detaildistance" => self.detail_distance = v.max(1.0),
                            "r_detailscale" => self.detail_scale = v.max(0.1),
                            _ => {}
                        }
                        self.push_console_line(format!("{cvar} set to {v}"));
                    } else {
                        self.push_console_line(format!("Usage: {cvar} <float>"));
                    }
                }
                _ => {
                    if let Ok(v) = trimmed.parse::<i32>() {
                        let on = v != 0;
                        match cvar {
                            "r_nodraw" => self.no_draw = on,
                            "r_drawworld" => self.draw_world = on,
                            "r_nocull" => self.no_cull = on,
                            "r_lockpvs" => self.lock_pvs = on,
                            "r_showlines" => self.show_lines = on,
                            "r_shownormals" => self.show_normals = on,
                            "r_fullbright" => self.full_bright = on,
                            "r_nobindtextures" => self.no_bind_textures = on,
                            "r_nomeshmodel" => self.no_mesh_model = on,
                            "r_portalsrecursive" => self.portals_recursive = on,
                            "r_twopartfog" => self.two_part_fog = on,
                            "r_smoothdlights" => self.smooth_dlights = on,
                            "r_skyalways" => self.sky_always = on,
                            _ => {}
                        }
                        self.push_console_line(format!("{cvar} set to {}", i32::from(on)));
                    } else {
                        self.push_console_line(format!("Usage: {cvar} <0|1>"));
                    }
                }
            }
        } else if let Some((cvar, val_str)) = lower.split_once(' ')
            && matches!(cvar, "cg_nomarks" | "cg_noshadows" | "cg_nosplash" | "cg_smoketrail" | "cl_autoswitch" | "cl_identitytarget" | "cg_brasstrail")
        {
            if let Ok(v) = val_str.trim().parse::<i32>() {
                let on = v != 0;
                match cvar {
                    "cg_nomarks" => self.game_options.bullet_marks = !on,
                    "cg_noshadows" => self.game_options.show_shadows = !on,
                    "cg_nosplash" => self.game_options.water_splashes = !on,
                    "cg_smoketrail" => self.game_options.smoke_trails = on,
                    "cl_autoswitch" => self.game_options.auto_switch_weapon = on,
                    "cl_identitytarget" => self.game_options.target_id = on,
                    _ => {}
                }
                let _ = native_game_options_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_game_options_settings(&path, self.game_options));
                self.push_console_line(format!("{cvar} set to {v}"));
            } else {
                self.push_console_line(format!("Usage: {cvar} <0|1>"));
            }
        } else if lower == "drop" || lower.starts_with("drop ") {
            let arg = cmd.get(4..).map(str::trim).filter(|s| !s.is_empty());
            let msg = self.drop_weapon_command(arg);
            self.push_console_line(msg);
        } else if lower == "respawn" || lower == "spawn" {
            if let (Some(map), Some(sess)) = (&self.active_map, &mut self.game_session) {
                let team_game = is_team_game(&sess.task_type);
                let (feet, yaw) = map.select_player_respawn(team_game);
                sess.feet_pos = feet;
                sess.velocity = [0.0; 3];
                sess.on_ground = false;
                sess.bob_cycle = 0.0;
                sess.bob_xy_speed = 0.0;
                sess.view_origin_spring.reset();
                sess.view_origin_spring_offset = [0.0; 3];
                self.cam_pos = [
                    sess.feet_pos[0],
                    sess.feet_pos[1],
                    sess.feet_pos[2] + super::map_view::PLAYER_EYE_HEIGHT,
                ];
                self.cam_yaw = yaw - 90.0;
                self.cam_pitch = 0.0;
                self.push_console_line("Respawned.".to_string());
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower == "cd stop" {
            self.music.stop();
            self.push_console_line("CD audio stopped.".to_string());
        } else if lower == "cd pause" {
            self.music.pause();
            self.push_console_line("CD audio paused.".to_string());
        } else if lower == "cd resume" {
            self.music.resume();
            self.push_console_line("CD audio resumed.".to_string());
        } else if let Some(arg) = lower.strip_prefix("cd play ").or_else(|| lower.strip_prefix("cd loop ")) {
            let looping = lower.starts_with("cd loop ");
            match arg.trim().parse::<u8>() {
                Ok(track) if (crate::engine::music::FIRST_TRACK..=crate::engine::music::LAST_TRACK).contains(&track) => {
                    self.music.play(track, looping);
                    self.push_console_line(format!("Playing track {track:02} (loop={looping})."));
                }
                _ => self.push_console_line(format!(
                    "Usage: cd play <{}-{}>",
                    crate::engine::music::FIRST_TRACK,
                    crate::engine::music::LAST_TRACK
                )),
            }
        } else if let Some(arg) = lower.strip_prefix("cd volume ") {
            if let Ok(vol) = arg.trim().parse::<f32>() {
                let vol = if vol.is_finite() { vol.clamp(0.0, 1.0) } else { 0.0 };
                self.audio_settings.music = (vol * 100.0).round() as u8;
                self.music.set_volume(self.audio_settings.effective_music());
                let saved = native_audio_settings_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_audio_settings(&path, self.audio_settings));
                self.push_console_line(format!("CD volume set to {:.2}.{}", vol,
                    if saved.is_err() { " Could not save audio settings." } else { "" }));
            } else {
                self.push_console_line("Usage: cd volume <0.0-1.0>".to_string());
            }
        } else if lower == "writeconfig" {
            let saved = self.save_render_cvars_to_shine_ini();
            self.push_console_line(match saved {
                Ok(path) => format!("Wrote renderer config to '{}'.", path.display()),
                Err(e) => format!("writeconfig failed: {e}"),
            });
        } else if let Some(val) = self.query_renderer_cvar(&lower) {
            self.push_console_line(format!("\"{lower}\" is \"{val}\""));
        } else {
            engine_state.command_buffer.extend_from_slice(cmd.as_bytes());
            engine_state.command_buffer.push(b'\n');
            self.push_console_line(format!("Queued: {cmd}"));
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
                                super::map_view::apply_medipack_tactical_healing(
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

    fn refresh_mission_preview(&mut self) {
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

    fn handle_sub_menu_click(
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

    fn update_player_movement(&mut self, dt: f32) {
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
                    self.cam_pos[2] - super::map_view::PLAYER_EYE_HEIGHT,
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
                    sess.velocity[2] = super::map_view::tactical_jump_speed(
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
                            let mat = if super::map_view::is_robotic_player_model(&sess.player_model) {
                                Some(super::map_view::SurfaceMaterial::Metal)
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
                        map.spawn_world_effect(super::map_view::WorldEffectKind::TeleOut, pos, None, self.start_time.elapsed().as_secs_f32());
                        sess.impacts.push(super::map_view::ImpactEffect {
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
                sess.feet_pos[2] + super::map_view::PLAYER_EYE_HEIGHT];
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
                map.spawn_world_effect(super::map_view::WorldEffectKind::PlayerSpawn, source, None, self.start_time.elapsed().as_secs_f32());
            }
            for (attacker, bot_damage) in bot_attacks.player_damage {
                map.trigger_screen_blood(self.start_time.elapsed().as_secs_f32());
                let scaled_bot_dmg = if sess.boomer_timer > 0.0 { bot_damage * 2 } else { bot_damage };
                let absorbed = super::map_view::apply_armor_absorption(
                    scaled_bot_dmg,
                    &mut sess.armor,
                    sess.weapon_rules.tactical_mode,
                    0,
                );
                let take = (scaled_bot_dmg - absorbed).max(0);
                if take > 0 {
                    let (pk, rk) = super::map_view::compute_directional_damage_kick(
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
                let bleed_dmg = super::map_view::tactical_bleed_dps(&sess.tactical_bleed, &sess.weapon_rules) * dt;
                if bleed_dmg > 0.0 {
                    sess.tactical_bleed_drop_timer = (sess.tactical_bleed_drop_timer + bleed_dmg).min(sess.weapon_rules.tct_drop_of_blood);
                    if sess.on_ground && sess.tactical_bleed_drop_timer >= sess.weapon_rules.tct_drop_of_blood {
                        map.project_surface_mark(
                            [sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 4.0],
                            [0.0, 0.0, 1.0],
                            8.0,
                            super::map_view::SurfaceMarkKind::Blood,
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
                    super::map_view::PickupKind::Health { amount, overheal } => {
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
                    super::map_view::PickupKind::Armor { amount, max_armor } => {
                        sess.armor = (sess.armor + amount).min(max_armor);
                        self.sfx.play("items/ar_pickup.wav");
                    }
                    super::map_view::PickupKind::Weapon { weapon_idx, ammo_amount } => {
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
                    super::map_view::PickupKind::Ammo { weapon_idx, amount } => {
                        if weapon_idx < 9 {
                            sess.ammo[weapon_ammo_slot(weapon_idx)] += amount;
                            self.sfx.play("items/am_pickup.wav");
                        }
                    }
                    super::map_view::PickupKind::Powerup(kind) => {
                        match kind {
                            super::map_view::PowerupKind::Fatality => sess.fatality_timer = 20.0,
                            super::map_view::PowerupKind::Protector => {
                                sess.protector_timer = 20.0;
                                sess.protector_regen_timer = 0.0;
                            }
                            super::map_view::PowerupKind::Boomer => sess.boomer_timer = 20.0,
                            super::map_view::PowerupKind::Pack => {
                                sess.medipacks += 1;
                                self.sfx.play("items/am_pickup.wav");
                            }
                        }
                    }
                    super::map_view::PickupKind::Medipack => {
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
                        let (hf, hl, _, _) = super::map_view::weapon_switch_frames(sess.active_weapon);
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
                        let (_, _, df, dl) = super::map_view::weapon_switch_frames(sess.active_weapon);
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
                sess.feet_pos[2] + super::map_view::PLAYER_EYE_HEIGHT,
            ];
            if sess.weapon_switch.is_none() && self.mouse_left_held && sess.active_weapon == 6 && sess.fire_cooldown <= 0.0
                && sess.ammo[6] >= super::map_view::WEAPONS[6].ammo_per_shot
                && hyperblaster_fire_gate(sess.weapon_fire_animation, map.view_weapon_frame_time(6))
                    == HyperblasterFireGate::Start
            {
                sess.weapon_fire_animation = Some((6, 0.0));
                sess.hyperblaster_events = Some(HyperblasterEvents::default());
                sess.hyperblaster_release_elapsed = None;
                self.sfx.play("weapon/hyperblaster/start_1.wav");
            }
            if sess.weapon_switch.is_none() && self.mouse_left_held && sess.active_weapon == 1 && sess.fire_cooldown <= 0.0
                && sess.ammo[1] >= super::map_view::WEAPONS[1].ammo_per_shot
                && !sess.weapon_fire_animation.is_some_and(|(w, _)| w == 1)
            {
                sess.weapon_fire_animation = Some((1, 0.0));
                sess.machinegun_events = Some(MachinegunEvents::default());
                sess.machinegun_release_elapsed = None;
            }
            if sess.weapon_switch.is_none() && self.mouse_left_held && sess.active_weapon == 7 && sess.fire_cooldown <= 0.0
                && sess.ammo[7] >= super::map_view::WEAPONS[7].ammo_per_shot
                && !sess.weapon_fire_animation.is_some_and(|(w, _)| w == 7)
            {
                let ft = map.view_weapon_frame_time(7);
                sess.weapon_fire_animation = Some((7, 0.0));
                sess.elektra_events = Some(ElektraEvents::new(ft));
                sess.elektra_release_elapsed = None;
            }
            if sess.weapon_switch.is_none() && self.mouse_left_held && !matches!(sess.active_weapon, 1 | 6 | 7) && sess.fire_cooldown <= 0.0 {
                let widx = sess.active_weapon.min(super::map_view::WEAPONS.len() - 1);
                let wdef = super::map_view::WEAPONS[widx];
                let slot = weapon_ammo_slot(widx);
                let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
                if cost == 0 || sess.ammo[slot] >= cost {
                    let ft = map.view_weapon_frame_time(widx);
                    sess.weapon_fire_animation = Some((widx, 0.0));
                    sess.fire_cooldown = match widx {
                        2 => if sess.ammo[slot] > cost {
                            super::map_view::shotgun_cycle_times(ft).1
                        } else {
                            super::map_view::shotgun_cycle_times(ft).0
                        },
                        3 => super::map_view::grenade_cycle_times(ft).1,
                        4 => super::map_view::rifle_cycle_times(ft).2,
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
                let widx = sess.active_weapon.min(super::map_view::WEAPONS.len() - 1);
                let wdef = super::map_view::WEAPONS[widx];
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
                        sess.projectiles.push(super::map_view::Projectile {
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
                            ttl: super::map_view::Projectile::initial_lifetime(widx),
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
                                    map.project_surface_mark(hit, [-pdir[0], -pdir[1], -pdir[2]], 8.0, super::map_view::SurfaceMarkKind::Bullet, [1.0; 4]);
                                    if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                        self.sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                                    }
                                } else if !broke_now {
                                    let kind = if oil { super::map_view::SurfaceMarkKind::Oil } else { super::map_view::SurfaceMarkKind::Blood };
                                    map.project_surface_mark(hit, [0.0, 0.0, 1.0], 14.0, kind, [1.0; 4]);
                                    if !oil {
                                        map.spawn_world_effect(super::map_view::WorldEffectKind::BloodTrail, hit, None, self.start_time.elapsed().as_secs_f32());
                                    }
                                }
                                sess.impacts.push(super::map_view::ImpactEffect {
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
                            map.project_surface_mark(hit, [-dir[0], -dir[1], -dir[2]], 8.0, super::map_view::SurfaceMarkKind::Bullet, [1.0; 4]);
                            if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                self.sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                            }
                        } else if !broke_now {
                            let kind = if oil { super::map_view::SurfaceMarkKind::Oil } else { super::map_view::SurfaceMarkKind::Blood };
                            map.project_surface_mark(hit, [0.0, 0.0, 1.0], 14.0, kind, [1.0; 4]);
                            if !oil {
                                map.spawn_world_effect(super::map_view::WorldEffectKind::BloodTrail, hit, None, self.start_time.elapsed().as_secs_f32());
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
                        sess.impacts.push(super::map_view::ImpactEffect {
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
                                super::map_view::WorldEffectKind::PulserRibbon,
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
                && sess.ammo[6] < super::map_view::WEAPONS[6].ammo_per_shot && sess.fire_cooldown <= 0.0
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
                    && let Some(player_dist) = super::map_view::player_ray_distance(proj.pos, proj_dir, sess.feet_pos, bot_distance)
                {
                    let hit = std::array::from_fn(|i| proj.pos[i] + proj_dir[i] * player_dist);
                    if !matches!(proj.weapon_idx, 3 | 5 | 8) {
                        let raw_dmg = (sess.weapon_rules.damages[proj.weapon_idx] / 3).max(6);
                        let dmg = if sess.boomer_timer > 0.0 { raw_dmg * 2 } else { raw_dmg };
                        let view_height = super::map_view::PLAYER_EYE_HEIGHT;
                        let (loc, mult) = if sess.weapon_rules.tactical_mode {
                            super::map_view::tactical_hit_location_and_multiplier(hit[2], sess.feet_pos[2], view_height)
                        } else {
                            (0, 1.0)
                        };
                        let absorbed = super::map_view::apply_armor_absorption(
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
                            let (pk, rk) = super::map_view::compute_directional_damage_kick(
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
                    sess.impacts.push(super::map_view::ImpactEffect {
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
                    map.project_surface_mark(hit, [-proj_dir[0], -proj_dir[1], -proj_dir[2]], 16.0, super::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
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
                            3 => (super::map_view::SurfaceMarkKind::Burn, 30.0),
                            5 => (super::map_view::SurfaceMarkKind::Burn, 50.0),
                            6 => (super::map_view::SurfaceMarkKind::HyperBlaster, 16.0),
                            _ => (super::map_view::SurfaceMarkKind::Bullet, 8.0),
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
                    map.spawn_world_effect(super::map_view::WorldEffectKind::ShockWave, exp_pos, None, now_sec);
                    if widx == 8 {
                        sess.sonic_clouds.push((exp_pos, sess.weapon_rules.sonic_life_time));
                    }
                }
                sess.impacts.push(super::map_view::ImpactEffect {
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
                        sess.feet_pos[2] + super::map_view::PLAYER_HEIGHT * 0.5,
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
                        let absorbed = super::map_view::apply_armor_absorption(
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
                    sess.feet_pos[2] + super::map_view::PLAYER_HEIGHT * 0.5,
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
                sess.feet_pos[2] + super::map_view::PLAYER_EYE_HEIGHT,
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
                let source = [bot.feet[0], bot.feet[1], bot.feet[2] + super::map_view::PLAYER_EYE_HEIGHT];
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

    unsafe fn draw_console_overlay(&self, w: f32) {
        if !self.console_open {
            return;
        }
        draw_solid_rect(0.0, 0.0, w, 240.0, 0.03, 0.05, 0.09, 0.92);
        draw_solid_rect(0.0, 238.0, w, 2.0, 0.22, 0.42, 0.68, 0.96);
        if let Some(font) = &self.font {
            let max_lines = 10usize;
            let start = self.console_lines.len().saturating_sub(max_lines);
            for (row, line) in self.console_lines[start..].iter().enumerate() {
                draw_bitmap_text(font, line.as_bytes(), 12.0, 10.0 + row as f32 * 20.0, 1.0, 1.0);
            }
            let prompt = format!("> {}_", self.console_input);
            draw_bitmap_text(font, prompt.as_bytes(), 12.0, 214.0, 1.0, 1.0);
        }
    }

    pub fn clear_and_swap(&mut self) {
        unsafe { self.set_game_viewport(); }
        let dt = self.last_frame_time.elapsed().as_secs_f32().min(0.1);
        self.last_frame_time = Instant::now();
        if dt > 0.0001 {
            let inst_fps = 1.0 / dt;
            self.fps_smoothed = if self.fps_smoothed <= 0.0 {
                inst_fps
            } else {
                self.fps_smoothed * 0.9 + inst_fps * 0.1
            };
        }
        let time_sec = self.start_time.elapsed().as_secs_f32();
        let elektra_ft = self.active_map.as_ref().map_or(0.033, |m| m.view_weapon_frame_time(7));
        let elektra_firing = self.game_session.as_ref().is_some_and(|s| {
            elektra_loop_should_play(self.active_map.is_some(), self.mouse_left_held,
                self.console_open, s.match_result.is_some(), s.noclip, s.active_weapon, s.ammo[7],
                s.weapon_fire_animation, elektra_ft)
        });
        if let Some(map) = self.active_map.as_mut() { map.set_rotator_time(time_sec); }
        if !self.pause_menu_open && !self.game_session.as_ref().is_some_and(|s| s.match_result.is_some()) {
            self.update_player_movement(dt);
        }
        let finished = if let (Some(sess), Some(map)) = (&self.game_session, &self.active_map) {
            if sess.match_result.is_none() && sess.mission_index.is_some() {
                let result = if sess.task_type.eq_ignore_ascii_case("Team") {
                    let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                    let (blue, red) = preview_team_scores(sess.frags, &bots);
                    team_match_result(sess.score_limit, blue, red)
                } else if sess.task_type.eq_ignore_ascii_case("Deathmatch") || sess.task_type.eq_ignore_ascii_case("DM") {
                    deathmatch_result(sess.score_limit, sess.frags, map.bots.iter().map(|bot| bot.frags))
                } else if sess.task_type.eq_ignore_ascii_case("CTF") {
                    sess.ctf.as_ref().and_then(|ctf| team_match_result(sess.score_limit, ctf.captures[0], ctf.captures[1]))
                } else { None };
                result.map(|result| (result, sess.mission_index.unwrap()))
            } else { None }
        } else { None };
        if let Some((result, mission)) = finished {
            self.game_session.as_mut().unwrap().match_result = Some(result);
            self.keys_held.clear();
            self.mouse_left_held = false;
            self.mouse_look_dragging = false;
            self.console_open = false;
            self.set_relative_mouse(false);
            self.sfx.stop_all_loops();
            if result == MatchResult::Win {
                if let Some(next) = self.sub_menu.missions.get(mission + 1) {
                    let key = mission_progress_key(next).to_vec();
                    self.sub_menu.unlocked_missions.insert(key.clone());
                    self.sub_menu.selected_mission = mission + 1;
                    let saved = native_progress_dir().ok_or_else(|| std::io::Error::other("no user data directory"))
                        .and_then(|dir| persist_mission_unlock(&dir, &key));
                    self.sub_menu.status_line = match saved {
                        Ok(()) => "Next mission unlocked.".to_string(),
                        Err(e) => format!("Next mission unlocked for this session; saving failed: {e}"),
                    };
                }
            }
        }
        self.sfx.update_elektra_loop(elektra_firing && self.game_session.as_ref()
            .is_some_and(|s| s.match_result.is_none() && s.active_weapon == 7));
        let hyperblaster_firing = self.game_session.as_ref().is_some_and(|s| {
            hyperblaster_loop_should_play(self.active_map.is_some(), self.console_open,
                s.match_result.is_some(), s.noclip, s.active_weapon, s.weapon_fire_animation,
                s.hyperblaster_events.as_ref())
        });
        self.sfx.update_hyperblaster_loop(hyperblaster_firing);
        self.sfx.set_listener(self.cam_pos, self.cam_yaw);
        let (rocket_pos, supersonic_pos) = self.game_session.as_ref()
            .filter(|s| self.active_map.is_some() && !self.console_open && s.match_result.is_none())
            .map(|s| {
                let listener = self.cam_pos;
                let dist_sq = |p: [f32; 3]| -> f32 {
                    (p[0] - listener[0]).powi(2) + (p[1] - listener[1]).powi(2) + (p[2] - listener[2]).powi(2)
                };
                let mut best_rocket: Option<(f32, [f32; 3])> = None;
                let mut best_supersonic: Option<(f32, [f32; 3])> = None;
                for p in &s.projectiles {
                    let d2 = dist_sq(p.pos);
                    if p.weapon_idx == 5 && best_rocket.is_none_or(|(bd, _)| d2 < bd) {
                        best_rocket = Some((d2, p.pos));
                    } else if p.weapon_idx == 8 && best_supersonic.is_none_or(|(bd, _)| d2 < bd) {
                        best_supersonic = Some((d2, p.pos));
                    }
                }
                (best_rocket.map(|(_, p)| p), best_supersonic.map(|(_, p)| p))
            })
            .unwrap_or((None, None));
        self.sfx.update_projectile_fly_loops(rocket_pos, supersonic_pos);
        let powerup_wav = self.game_session.as_ref()
            .filter(|s| self.active_map.is_some() && !self.console_open && s.match_result.is_none() && s.health > 0)
            .and_then(|s| {
                if s.protector_timer > 0.0 { Some("items/protector.wav") }
                else if s.boomer_timer > 0.0 { Some("items/boomer.wav") }
                else if s.fatality_timer > 0.0 { Some("items/fatality.wav") }
                else { None }
            });
        self.sfx.update_powerup_loop(powerup_wav);
        let player_powerup_bits = self.game_session.as_ref().map_or(0, |s| {
            (if s.fatality_timer > 0.0 { 0x40 } else { 0 })
                | (if s.boomer_timer > 0.0 { 0x80 } else { 0 })
                | (if s.protector_timer > 0.0 { 0x100 } else { 0 })
        });
        if let Some(ref sess) = self.game_session
            && sess.weapon_rules.tactical_mode
            && sess.health > 0
            && sess.tactical_organ_damage[3] >= 15
        {
            // `ClientUpdateViewBobAndAngles` (`0x1001cd60`): head damage causes occasional view jitter.
            let tick = (time_sec * 60.0) as u32;
            let hash = tick.wrapping_mul(2654435761);
            if (hash & 0xff) < 8 {
                let amp = if sess.tactical_organ_damage[3] >= 50 { 0.8 } else { 0.35 };
                let jx = (((hash >> 8) & 0xff) as f32 / 127.5 - 1.0) * amp;
                let jy = (((hash >> 16) & 0xff) as f32 / 127.5 - 1.0) * amp;
                self.cam_yaw += jx;
                self.cam_pitch = (self.cam_pitch + jy).clamp(-89.0, 89.0);
            }
        }

        if let Some(ref mut sess) = self.game_session {
            let now_hud = self.start_time.elapsed().as_secs_f32();
            if self.game_options.target_id && let Some(ref map) = self.active_map && sess.health > 0 {
                let yr = self.cam_yaw.to_radians();
                let pr = self.cam_pitch.to_radians();
                let cam_fwd = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                if let Some((_, name_bytes, team, health)) = map.aimed_bot_index(self.cam_pos, cam_fwd) {
                    let name = String::from_utf8_lossy(name_bytes).into_owned();
                    sess.target_player_hint = Some((format!("{health} | {name}"), team, now_hud));
                }
            } else if !self.game_options.target_id {
                sess.target_player_hint = None;
            }
            if let Some((_, _, seen_at)) = &sess.target_player_hint
                && now_hud >= *seen_at + 1.0
            {
                sess.target_player_hint = None;
            }
        }
        if let Some((ref mut rec, rec_start)) = self.demo_recorder
            && let Some(ref sess) = self.game_session
        {
            let vh = (self.cam_pos[2] - sess.feet_pos[2]).round() as i32;
            let _ = rec.record_snapshot(
                rec_start.elapsed().as_secs_f32(),
                sess.feet_pos,
                [self.cam_pitch, self.cam_yaw + 90.0, 0.0],
                vh,
            );
        }
        let w = self.width as f32;
        let h = self.height as f32;
        if let Some(ref map) = self.active_map {
            let (widx, recoil, dmg_pitch, dmg_roll, origin_spring, bob_pru, run_pr, tp_player, projs, imps) = if let Some(sess) = &self.game_session {
                let factor = if sess.damage_view_kick.2 > 0.0 {
                    let elapsed = (0.5 - sess.damage_view_kick.2).max(0.0);
                    if elapsed < 0.1 { elapsed * 10.0 } else { (1.0 - (elapsed - 0.1) * 2.5).max(0.0) }
                } else {
                    0.0
                };
                let dp = sess.damage_view_kick.0 * factor * 0.35;
                let dr = sess.damage_view_kick.1 * factor * 0.35;
                let bob_sin = ((sess.bob_cycle * 2.0).fract() * std::f32::consts::PI).sin().abs();
                let bob_side = if sess.bob_cycle >= 0.5 { -1.0 } else { 1.0 };
                let bob_speed = sess.bob_xy_speed.max(200.0);
                let crouch_scale = if self.keys_held.contains(&SDLK_C) { 3.0 } else { 1.0 };
                let bob_pru = [
                    0.002 * bob_sin * bob_speed * crouch_scale,
                    0.002 * bob_sin * bob_speed * crouch_scale * bob_side,
                    (0.005 * bob_sin * sess.bob_xy_speed).min(6.0),
                ];
                let (sy, cy) = self.cam_yaw.to_radians().sin_cos();
                let fwd_spd = -sy * sess.velocity[0] + cy * sess.velocity[1];
                let right_spd = cy * sess.velocity[0] + sy * sess.velocity[1];
                let rpr = [0.002 * fwd_spd, -0.005 * right_spd];
                let tp = if let Some((_, kyaw)) = sess.death_cam {
                    Some((sess.feet_pos, kyaw, [0.0; 3], sess.active_weapon))
                } else if sess.third_person {
                    Some((sess.feet_pos, self.cam_yaw, sess.velocity, sess.active_weapon))
                } else {
                    None
                };
                (sess.active_weapon, sess.recoil_kick, dp, dr, sess.view_origin_spring_offset, bob_pru, rpr, tp, sess.projectiles.as_slice(), sess.impacts.as_slice())
            } else {
                (0, 0.0, 0.0, 0.0, [0.0; 3], [0.0; 3], [0.0, 0.0], None, &[][..], &[][..])
            };
            let base_pitch = (self.cam_pitch + recoil * 0.4 + dmg_pitch).clamp(-89.0, 89.0);
            let base_eye = [
                self.cam_pos[0] + origin_spring[0],
                self.cam_pos[1] + origin_spring[1],
                self.cam_pos[2] + origin_spring[2],
            ];
            let (render_cam_pos, render_cam_yaw, render_cam_pitch) = if let Some((_, tp_yaw, _, _)) = tp_player {
                let tp_pitch = if self.game_session.as_ref().is_some_and(|s| s.death_cam.is_some()) { 20.0 } else { base_pitch };
                map.calculate_third_person_camera(base_eye, tp_yaw, tp_pitch, 50.0, 0.0)
            } else {
                (base_eye, self.cam_yaw, base_pitch)
            };
            map.render(
                render_cam_pos,
                render_cam_yaw,
                render_cam_pitch,
                self.width,
                self.height,
                time_sec,
                widx,
                recoil,
                self.game_session.as_ref().and_then(|s| s.weapon_fire_animation)
                    .and_then(|(weapon, elapsed)| (weapon == widx).then(|| {
                        if weapon == 6 {
                            self.game_session.as_ref().and_then(|s| s.hyperblaster_events.as_ref())
                                .map_or(elapsed, |events| events.pose_elapsed(elapsed, map.view_weapon_frame_time(6)))
                        } else { elapsed }
                    })),
                self.game_session.as_ref().and_then(|s| match widx {
                    1 => s.machinegun_release_elapsed,
                    6 => s.hyperblaster_release_elapsed,
                    7 => s.elektra_release_elapsed,
                    _ => None,
                }),
                self.game_session.as_ref().and_then(|s| s.weapon_switch.map(|sw| match sw {
                    WeaponSwitchState::Holster { elapsed, .. } => (false, elapsed),
                    WeaponSwitchState::Draw { elapsed } => (true, elapsed),
                })),
                self.game_session.as_ref().map_or(0, |s| s.weapon_hand),
                self.game_session.as_ref().map_or([0.0; 3], |s| [
                    s.v_gun_offset[0] + s.view_weapon_spring.offset[0],
                    s.v_gun_offset[1] + s.view_weapon_spring.offset[1],
                    s.v_gun_offset[2] + s.view_weapon_spring.offset[2],
                ]),
                self.game_session.as_ref().is_some_and(|s| s.ammo[2] > 0),
                self.game_session.as_ref().map_or(0.0, |s| s.velocity[0].hypot(s.velocity[1])),
                self.game_session.as_ref().is_some_and(|s| s.on_ground && !s.noclip),
                self.game_session.as_ref().is_some_and(|s| s.muzzle_flash_timer > 0.0),
                projs,
                imps,
                self.game_session.as_ref().and_then(|s| s.ctf.as_ref()),
                self.display_settings.fov as f32,
                super::map_view::RenderOptions {
                    lightmaps: self.display_settings.lightmaps,
                    full_bright: self.full_bright,
                    sky_texture: self.advanced_graphics.sky_texture,
                    sky_rend_type: self.sky_rend_type,
                    sky_color: self.sky_color,
                    sky_always: self.sky_always,
                    lens_flares: self.advanced_graphics.lens_flares,
                    coronas: self.advanced_graphics.coronas,
                    corona_fade: self.corona_fade,
                    z_near: self.z_near,
                    z_far: self.z_far,
                    light_styles: self.advanced_graphics.light_styles,
                    tex_procedures: self.advanced_graphics.tex_procedures,
                    no_bind_textures: self.no_bind_textures,
                    show_lines: self.show_lines,
                    show_normals: self.show_normals,
                    no_vis: self.no_vis,
                    lock_pvs: self.lock_pvs,
                    mesh_model_lod_bias: self.mesh_model_lod_bias,
                    no_mesh_model: self.no_mesh_model,
                    no_cull: self.no_cull,
                    draw_world: self.draw_world,
                    no_draw: self.no_draw,
                    wave_scale: self.wave_scale,
                    detail_textures: self.advanced_graphics.detail_textures,
                    detail_distance: self.detail_distance,
                    detail_scale: self.detail_scale,
                    detail_nums: self.detail_nums,
                    portals: self.advanced_graphics.portals,
                    portals_recursive: self.portals_recursive,
                    trees: self.advanced_graphics.trees,
                    show_fog: self.advanced_graphics.show_fog,
                    fog_quality_high: self.advanced_graphics.fog_quality_high,
                    two_part_fog: self.two_part_fog,
                    dynamic_lights: self.advanced_graphics.dynamic_lights,
                    smooth_dlights: self.smooth_dlights,
                    model_lighting: self.advanced_graphics.model_lighting,
                    ambient_light_scale: self.ambient_light_scale,
                    direct_light_scale: self.direct_light_scale,
                    particles: self.advanced_graphics.particles,
                    show_blood: self.game_options.show_blood,
                    show_weapon: self.game_options.show_weapon && tp_player.is_none(),
                    bullet_marks: self.game_options.bullet_marks,
                    simple_items: self.game_options.simple_items,
                    brass_trail: true,
                    water_splashes: self.game_options.water_splashes,
                    show_shadows: self.game_options.show_shadows,
                    enhanced_shadows: self.advanced_graphics.enhanced_shadows,
                    bump_mapping: self.advanced_graphics.bump_mapping,
                    compressed_textures: self.advanced_graphics.compressed_textures,
                    hw_lights: self.advanced_graphics.hw_lights,
                    smoke_trails: self.game_options.smoke_trails,
                    player_powerup_bits,
                    team_game: self.game_session.as_ref().is_some_and(|s| is_team_game(&s.task_type)),
                    domination_active: self.game_session.as_ref().is_some_and(|s| s.task_type.eq_ignore_ascii_case("Domination")),
                    damage_roll_deg: dmg_roll,
                    view_bob_pitch_roll_up: bob_pru,
                    view_run_pitch_roll: run_pr,
                    third_person_player: tp_player,
                    third_person_player_death: self.game_session.as_ref().and_then(|s| {
                        s.death_cam.map(|(rem, _)| ((2.0 - rem).max(0.0), (s.deaths as usize) % 6, s.death_gibbed))
                    }),
                },
            );
            unsafe {
                glDisable(GL_DEPTH_TEST);
                glDisable(GL_TEXTURE_2D);
                glMatrixMode(GL_PROJECTION);
                glLoadIdentity();
                glOrtho(0.0, f64::from(w), f64::from(h), 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

                // A framebuffer overlay is an approximation, not hardware gamma.
                let brightness = (self.display_settings.brightness - 100) as f32 / 100.0;
                if brightness != 0.0 {
                    let color = if brightness > 0.0 { 1.0 } else { 0.0 };
                    draw_solid_rect(0.0, 0.0, w, h, color, color, color, brightness.abs());
                }

                // Crosshair (`ClientDrawCrosshair` 0x10021da0, `crosshairs.ses` Blend ONE ONE)
                let cx = w * 0.5;
                let cy = h * 0.5;
                glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                if self.game_session.as_ref().is_some_and(|s| s.active_weapon == 4)
                    && let Some(ring) = self.crosshair_ring_tex
                {
                    let on_cd = self.game_session.as_ref().is_some_and(|s| s.fire_cooldown > 0.0);
                    let col = if on_cd { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0, 0.75] };
                    draw_tinted_textured_rect(ring, cx - 16.0, cy - 16.0, 32.0, 32.0, 0.0, 0.0, 1.0, 1.0, col);
                }
                let ch_type = self.player_setup.crosshair_type;
                if (1..=12).contains(&ch_type) {
                    if let Some(tex) = self.crosshair_tex {
                        let tile_w = 32.0 / tex.width.max(1) as f32;
                        let u0 = f32::from(ch_type - 1) * tile_w;
                        let u1 = f32::from(ch_type) * tile_w;
                        draw_tinted_textured_rect(tex, cx - 16.0, cy - 16.0, 32.0, 32.0, u0, 0.0, u1, 1.0, [1.0, 1.0, 1.0, 1.0]);
                    } else {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        draw_solid_rect(cx - 7.0, cy - 1.0, 14.0, 2.0, 0.25, 0.95, 0.45, 0.85);
                        draw_solid_rect(cx - 1.0, cy - 7.0, 2.0, 14.0, 0.25, 0.95, 0.45, 0.85);
                    }
                }
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

                // Top-left mission info
                draw_solid_rect(8.0, 8.0, (w - 16.0).min(640.0), 42.0, 0.03, 0.05, 0.09, 0.68);
                if let Some(font) = &self.font {
                    let (title, mode, skill, bots_n, noclip, health, armor, weapon_idx, ammo_cnt, flash) = if let Some(ref sess) = self.game_session {
                        let widx = sess.active_weapon.min(HUD_WEAPONS.len() - 1);
                        (
                            sess.mission_title.as_str(),
                            sess.task_type.as_str(),
                            sess.bot_skill,
                            map.bots.len(),
                            sess.noclip,
                            sess.health,
                            sess.armor,
                            widx,
                            sess.ammo[weapon_ammo_slot(widx)],
                            sess.muzzle_flash_timer > 0.0,
                        )
                    } else {
                        (map.name.as_str(), "Free", 1, 0, false, 100, 0, 0, 999, false)
                    };
                    if flash {
                        draw_solid_rect(cx - 10.0, cy - 10.0, 20.0, 20.0, 1.0, 0.85, 0.35, 0.25);
                    }
                    let line1 = format!(
                        "{title} [{mode}]  |  Skill {skill}  Bots {bots_n}  |  {}  |  Pos ({:.0}, {:.0}, {:.0})",
                        if noclip { "NOCLIP" } else { "WALK" },
                        self.cam_pos[0], self.cam_pos[1], self.cam_pos[2]
                    );
                    let line2 = "WASD + Space: Move/Jump  |  LMB: Fire  |  Tab: Roster  |  ~/F1: Console  |  ESC: Menu";
                    draw_bitmap_text(font, line1.as_bytes(), 16.0, 14.0, 1.0, 1.0);
                    draw_bitmap_text(font, line2.as_bytes(), 16.0, 32.0, 1.0, 1.0);
                    if self.game_options.show_fps {
                        let fps_txt = format!("FPS: {:.0}", self.fps_smoothed.round());
                        let fw = measure_bitmap_text_width(font, fps_txt.as_bytes(), 1.0);
                        draw_bitmap_text_colored(font, fps_txt.as_bytes(), (w - fw - 16.0).max(16.0), 14.0, 1.0, 1.0, [0.95, 0.95, 0.35, 1.0]);
                    }

                    if let Some(sess) = &self.game_session {
                        let dom = sess.task_type.eq_ignore_ascii_case("Domination");
                        let ctf = sess.task_type.eq_ignore_ascii_case("CTF")
                            || sess.task_type.eq_ignore_ascii_case("Assault");
                        let team_game = sess.task_type.eq_ignore_ascii_case("Team")
                            || ctf
                            || dom;
                        let (red, blue) = if ctf {
                            sess.ctf.as_ref().map(|c| (c.captures[1].to_string(), c.captures[0].to_string()))
                                .unwrap_or_else(|| ("--".to_string(), "--".to_string()))
                        } else if dom {
                            (map.dom_scores[1].to_string(), map.dom_scores[0].to_string())
                        } else if team_game {
                            let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
                            let (one, two) = preview_team_scores(sess.frags, &bots);
                            (two.to_string(), one.to_string())
                        } else {
                            ("--".to_string(), "--".to_string())
                        };
                        if dom && let Some(iface) = self.iface_tex {
                            for (idx, pt) in map.dom_points.iter().enumerate() {
                                let col = match pt.owner_team {
                                    1 => [0.0, 0.0, 1.0, 1.0],
                                    2 => [1.0, 0.0, 0.0, 1.0],
                                    _ => [0.988_235, 0.988_235, 0.988_235, 1.0],
                                };
                                draw_domination_hud_point_icon(iface, (w - 40.0 - idx as f32 * 30.0).max(0.0), 48.0, col);
                            }
                        }
                        if let Some((ref target_name, target_team, seen_at)) = sess.target_player_hint {
                            let now_hud = self.start_time.elapsed().as_secs_f32();
                            let alpha = (1.0 - (now_hud - seen_at).max(0.0)).clamp(0.0, 1.0);
                            if alpha > 0.01 {
                                let col = if team_game {
                                    if target_team == 1 { [0.35, 0.65, 1.0, alpha] } else { [1.0, 0.35, 0.35, alpha] }
                                } else {
                                    [1.0, 1.0, 1.0, alpha]
                                };
                                let tw = measure_bitmap_text_width(font, target_name.as_bytes(), 1.0);
                                draw_bitmap_text_colored(font, target_name.as_bytes(), (w - tw) * 0.5, (h - 120.0).max(40.0), 1.0, 1.0, col);
                            }
                        }
                        let target = sess.score_limit.map(|n| n.to_string()).unwrap_or_else(|| "--".to_string());
                        let personal = if ctf {
                            sess.ctf.as_ref().map(|c| c.personal_captures.get(&0).copied().unwrap_or(0).to_string())
                                .unwrap_or_else(|| "--".to_string())
                        } else { sess.frags.to_string() };
                        let x = (w - 220.0).max(0.0);
                        let mins = (sess.match_elapsed as u32) / 60;
                        let secs = (sess.match_elapsed as u32) % 60;
                        let timer_str = format!("{mins:02}:{secs:02}");
                        draw_solid_rect(x, 58.0, w.min(212.0), if ctf { 60.0 } else { 42.0 }, 0.03, 0.05, 0.09, 0.8);
                        for (index, (text, color)) in [
                            (target, [0.30, 0.95, 0.35, 1.0]),
                            (red, [1.0, 0.25, 0.25, 1.0]),
                            (blue, [0.30, 0.55, 1.0, 1.0]),
                            (personal, [0.30, 0.55, 1.0, 1.0]),
                        ].into_iter().enumerate() {
                            draw_bitmap_text_colored(font, text.as_bytes(), x + 8.0 + index as f32 * 50.0, 65.0, 1.0, 1.0, color);
                        }
                        draw_bitmap_text_colored(font, timer_str.as_bytes(), x + 8.0, if ctf { 99.0 } else { 83.0 }, 1.0, 1.0, [0.85, 0.88, 0.92, 1.0]);
                        if let Some(game) = sess.ctf.as_ref() {
                            let status = |flag| match flag {
                                crate::engine::ctf::FlagState::Home => "HOME",
                                crate::engine::ctf::FlagState::Carried { .. } => "TAKEN",
                                crate::engine::ctf::FlagState::Dropped { .. } => "DROPPED",
                            };
                            let line = format!("BLUE {} RED {}", status(game.flags[0]), status(game.flags[1]));
                            draw_bitmap_text(font, line.as_bytes(), x + 8.0, 83.0, 1.0, 1.0);
                            if let Some(iface) = self.iface_tex {
                                let blink_on = time_sec.fract() < 0.5;
                                if let crate::engine::ctf::FlagState::Carried { actor, .. } = game.flags[1] {
                                    if actor == 0 || blink_on {
                                        draw_ctf_hud_flag_icon(iface, (w - 128.0).max(0.0), 30.0, 1.0, [1.0, 0.0, 0.0, 1.0]);
                                    }
                                }
                                if let crate::engine::ctf::FlagState::Carried { actor, .. } = game.flags[0] {
                                    if actor == 0 || blink_on {
                                        draw_ctf_hud_flag_icon(iface, (w - 40.0).max(0.0), 30.0, 1.0, [0.0, 0.0, 1.0, 1.0]);
                                    }
                                }
                            }
                        }
                    }

                    // Update debug telemetry ring buffers & timed HUD feed
                    if self.frame_time_samples.len() >= 256 {
                        self.frame_time_samples.remove(0);
                    }
                    self.frame_time_samples.push(dt * 1000.0);
                    let speed_ups = self.game_session.as_ref().map_or(0.0, |s| s.velocity[0].hypot(s.velocity[1]));
                    if self.velocity_samples.len() >= 256 {
                        self.velocity_samples.remove(0);
                    }
                    self.velocity_samples.push(speed_ups);
                    for (_, rem) in &mut self.hud_feed {
                        *rem -= dt;
                    }
                    self.hud_feed.retain(|(_, rem)| *rem > 0.0);

                    if self.scr_drawfps || self.scr_printspeed {
                        let mut y_dbg = 56.0;
                        if self.scr_drawfps {
                            let fps_line = format!("FPS: {:.0}", self.fps_smoothed);
                            draw_bitmap_text_colored(font, fps_line.as_bytes(), 12.0, y_dbg, 1.0, 1.0, [0.804, 0.196, 0.0, 0.90]);
                            y_dbg += 16.0;
                        }
                        if self.scr_printspeed {
                            let spd_line = format!("SPEED: {:.0} ups", speed_ups);
                            draw_bitmap_text_colored(font, spd_line.as_bytes(), 12.0, y_dbg, 1.0, 1.0, [0.35, 0.90, 0.45, 0.90]);
                        }
                    }

                    // Timed center-print / kill-feed / taunt-radio HUD (`ClientDrawTimedOverlayText` 0x10045ea0)
                    for (i, (msg, rem)) in self.hud_feed.iter().enumerate() {
                        let alpha = (*rem).min(1.0).clamp(0.0, 1.0);
                        let mw = measure_bitmap_text_width(font, msg.as_bytes(), 1.0);
                        draw_bitmap_text_colored(font, msg.as_bytes(), (w - mw) * 0.5, 60.0 + i as f32 * 16.0, 1.0, 1.0, [1.0, 0.95, 0.65, alpha]);
                    }

                    // Frametime & Velocity Debug Graphs (`ClientDrawFrameTimeGraph` 0x10021860 / `ClientDrawVelocityGraphs` 0x10021610)
                    if self.scr_graph_frametime {
                        let gx = (w - 270.0).max(12.0);
                        let gy = h - 180.0;
                        draw_solid_rect(gx, gy, 256.0, 64.0, 0.03, 0.05, 0.09, 0.72);
                        draw_bitmap_text_colored(font, b"Frame Time", gx + 6.0, gy + 4.0, 1.0, 1.0, [0.98, 0.98, 0.98, 1.0]);
                        for (i, &ms) in self.frame_time_samples.iter().enumerate() {
                            let bh = (ms * 1.5).clamp(1.0, 56.0);
                            draw_solid_rect(gx + i as f32, gy + 62.0 - bh, 1.0, bh, 0.0, 1.0, 0.0, 0.85);
                        }
                    }
                    if self.scr_graph_velocity {
                        let gx = (w - 270.0).max(12.0);
                        let gy = if self.scr_graph_frametime { h - 252.0 } else { h - 180.0 };
                        draw_solid_rect(gx, gy, 256.0, 64.0, 0.03, 0.05, 0.09, 0.72);
                        draw_bitmap_text_colored(font, b"Client Velocity", gx + 6.0, gy + 4.0, 1.0, 1.0, [0.98, 0.98, 0.98, 1.0]);
                        for (i, &vel) in self.velocity_samples.iter().enumerate() {
                            let bh = (vel / 10.0).clamp(1.0, 56.0);
                            draw_solid_rect(gx + i as f32, gy + 62.0 - bh, 1.0, bh, 1.0, 0.0, 0.0, 0.85);
                        }
                    }

                    // In-game Taunt & Team Radio Command Menus (`ClientDrawAndHandleTauntMenu` 0x10025980 / `CommandMenuDrawAndHandleSelection` 0x10024ff0)
                    if self.taunt_menu_open {
                        let mx = (w * 0.5 - 120.0).max(12.0);
                        let my = 100.0;
                        draw_solid_rect(mx, my, 240.0, 128.0, 0.03, 0.05, 0.09, 0.88);
                        draw_bitmap_text_colored(font, b"TAUNT MENU", mx + 12.0, my + 8.0, 1.0, 1.0, [1.0, 0.9, 0.3, 1.0]);
                        for (i, line) in ["1. Nice shot!", "2. You're dead!", "3. Come get some!", "4. Too slow!", "5. Good game!", "0. Cancel"].iter().enumerate() {
                            draw_bitmap_text(font, line.as_bytes(), mx + 12.0, my + 26.0 + i as f32 * 16.0, 1.0, 1.0);
                        }
                    } else if let Some(stage) = self.radio_menu_stage {
                        let mx = (w * 0.5 - 130.0).max(12.0);
                        let my = 100.0;
                        draw_solid_rect(mx, my, 260.0, 148.0, 0.03, 0.05, 0.09, 0.88);
                        if stage == 1 {
                            draw_bitmap_text_colored(font, b"SELECT TEAMMATE", mx + 12.0, my + 8.0, 1.0, 1.0, [0.4, 0.8, 1.0, 1.0]);
                            draw_bitmap_text(font, b"1. Everyone", mx + 12.0, my + 28.0, 1.0, 1.0);
                            let mut row = 2usize;
                            for bot in &map.bots {
                                if bot.roster.option(b"t") != Some(b"2") && row <= 8 {
                                    let bname = String::from_utf8_lossy(bot.roster.option(b"n").unwrap_or(&bot.roster.logic));
                                    let line = format!("{row}. {bname}");
                                    draw_bitmap_text(font, line.as_bytes(), mx + 12.0, my + 28.0 + (row - 1) as f32 * 16.0, 1.0, 1.0);
                                    row += 1;
                                }
                            }
                            draw_bitmap_text(font, b"0. Cancel", mx + 12.0, my + 126.0, 1.0, 1.0);
                        } else {
                            let title = format!("ORDER -> {}", self.radio_target_name);
                            draw_bitmap_text_colored(font, title.as_bytes(), mx + 12.0, my + 8.0, 1.0, 1.0, [0.4, 0.8, 1.0, 1.0]);
                            let orders = match self.game_session.as_ref().map(|s| s.task_type.as_str()) {
                                Some(t) if t.eq_ignore_ascii_case("CTF") => [
                                    "1. Defend the flag!",
                                    "2. Attack enemy flag!",
                                    "3. Get their flag!",
                                    "4. Cover me!",
                                    "5. Return our flag!",
                                ],
                                Some(t) if t.eq_ignore_ascii_case("Domination") => [
                                    "1. Defend the point!",
                                    "2. Capture the point!",
                                    "3. Hold position!",
                                    "4. Cover me!",
                                    "5. Regroup!",
                                ],
                                _ => [
                                    "1. Guard the base!",
                                    "2. Attack!",
                                    "3. Follow me!",
                                    "4. Cover me!",
                                    "5. Regroup!",
                                ],
                            };
                            for (i, line) in orders.iter().enumerate() {
                                draw_bitmap_text(font, line.as_bytes(), mx + 12.0, my + 28.0 + i as f32 * 16.0, 1.0, 1.0);
                            }
                            draw_bitmap_text(font, b"0. Cancel", mx + 12.0, my + 118.0, 1.0, 1.0);
                        }
                    }

                    // Demo recording / playback HUD (`ClientDrawDemoAndConnectionStatus` 0x10021080)
                    if let Some((ref name, ref path)) = self.demo_recording_info {
                        let line1 = format!("Recording demo file \"{name}\"...");
                        let kb = std::fs::metadata(path).map(|m| m.len() / 1024).unwrap_or(0);
                        let line2 = format!("File size: {kb} kb");
                        let w1 = measure_bitmap_text_width(font, line1.as_bytes(), 1.0);
                        let w2 = measure_bitmap_text_width(font, line2.as_bytes(), 1.0);
                        draw_bitmap_text_colored(font, line1.as_bytes(), (w - w1) * 0.5, 20.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                        draw_bitmap_text_colored(font, line2.as_bytes(), (w - w2) * 0.5, 34.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                    } else if self.demo_player.is_some()
                        && let Some(ref name) = self.demo_playing_name
                    {
                        let line1 = format!("Playback demo file \"{name}\"...");
                        let w1 = measure_bitmap_text_width(font, line1.as_bytes(), 1.0);
                        draw_bitmap_text_colored(font, line1.as_bytes(), (w - w1) * 0.5, 20.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                        if let Some((start, frames)) = self.demo_timedemo {
                            let secs = start.elapsed().as_secs_f32().max(0.001);
                            let line2 = format!("Current frame: {frames}  Avg. FPS: {:.2}", frames as f32 / secs);
                            let w2 = measure_bitmap_text_width(font, line2.as_bytes(), 1.0);
                            draw_bitmap_text_colored(font, line2.as_bytes(), (w - w2) * 0.5, 34.0, 1.0, 1.0, [1.0, 1.0, 1.0, 1.0]);
                        }
                    }

                    // Bottom-left Health / Armor HUD (+ Tactical Medipack indicator)
                    if let Some(ref sess) = self.game_session {
                        if sess.medipacks > 0 {
                            draw_solid_rect(12.0, h - 82.0, 145.0, 24.0, 0.03, 0.05, 0.09, 0.72);
                            let medi_text = format!("MEDI: {} [H]", sess.medipacks);
                            draw_bitmap_text_colored(font, medi_text.as_bytes(), 20.0, h - 75.0, 1.0, 1.0, [0.95, 0.85, 0.35, 1.0]);
                        }
                        if let Some(iface) = self.iface_tex {
                            let organ_bits = super::map_view::tactical_organ_state_bits(
                                sess.tactical_organ_damage,
                                sess.tactical_bleed,
                                sess.weapon_rules.tct_critical_piersing,
                                sess.medipacks > 0,
                            );
                            let blink_on = ((time_sec / 0.3) as u64).is_multiple_of(2);
                            draw_tactical_body_diagram_hud(iface, w, h, organ_bits, sess.weapon_rules.tactical_mode, blink_on);
                        }
                    }
                    draw_solid_rect(12.0, h - 54.0, 220.0, 42.0, 0.03, 0.05, 0.09, 0.72);
                    let blink_on = ((time_sec / 0.3) as u64).is_multiple_of(2);
                    let hp_col = if health < 25 {
                        if blink_on { [1.0, 0.25, 0.0, 1.0] } else { [1.0, 0.25, 0.0, 0.15] }
                    } else if health <= 100 {
                        [0.804, 0.196, 0.0, 0.85]
                    } else {
                        [1.0, 0.64, 0.24, 0.85]
                    };
                    let ar_col = if armor > 0 && armor < 25 {
                        if blink_on { [1.0, 0.25, 0.0, 1.0] } else { [1.0, 0.25, 0.0, 0.15] }
                    } else if armor <= 100 {
                        [0.804, 0.196, 0.0, 0.85]
                    } else {
                        [1.0, 0.64, 0.24, 0.85]
                    };
                    let hp_str = format!("HP: {health:3}");
                    let ar_str = format!("ARMOR: {armor:3}");
                    draw_bitmap_text_colored(font, hp_str.as_bytes(), 22.0, h - 40.0, 1.0, 1.0, hp_col);
                    draw_bitmap_text_colored(font, ar_str.as_bytes(), 106.0, h - 40.0, 1.0, 1.0, ar_col);

                    // Right-side active powerup timers (`ClientDrawTimedHudAndTeamIndicators`)
                    if let Some(ref sess) = self.game_session {
                        let mut py = h * 0.5 + 20.0;
                        for (label, timer, col) in [
                            ("FATALITY", sess.fatality_timer, [1.0, 0.35, 0.25, 1.0]),
                            ("BOOMER", sess.boomer_timer, [0.35, 0.75, 1.0, 1.0]),
                            ("PROTECT", sess.protector_timer, [0.35, 0.95, 0.45, 1.0]),
                        ] {
                            if timer > 0.0 {
                                draw_solid_rect(w - 132.0, py, 120.0, 24.0, 0.03, 0.05, 0.09, 0.75);
                                let txt = format!("{label}: {:2.0}s", timer.ceil());
                                draw_bitmap_text_colored(font, txt.as_bytes(), w - 124.0, py + 6.0, 1.0, 1.0, col);
                                py += 30.0;
                            }
                        }
                    }

                    // In-game Player Portrait & Team Frame (`ClientDrawTimedHudAndTeamIndicators` 0x10023e20)
                    if let Some(ref sess) = self.game_session {
                        let model_lc = String::from_utf8_lossy(&sess.player_model).to_ascii_lowercase();
                        let portrait = self.player_portraits.iter()
                            .find(|(k, _)| model_lc.contains(k))
                            .or_else(|| self.player_portraits.first())
                            .map(|(_, t)| *t);
                        if let Some(ptex) = portrait {
                            let px = (w * 0.5 - 220.0).max(240.0);
                            let py = h - 70.0;
                            let team_game = sess.task_type.eq_ignore_ascii_case("Team")
                                || sess.task_type.eq_ignore_ascii_case("CTF")
                                || sess.task_type.eq_ignore_ascii_case("Domination")
                                || sess.task_type.eq_ignore_ascii_case("Assault");
                            if team_game {
                                draw_solid_rect(px - 2.0, py - 2.0, 68.0, 68.0, 0.15, 0.40, 1.0, 0.90);
                            }
                            draw_tinted_textured_rect(ptex, px, py, 64.0, 64.0, 0.0, 0.0, 1.0, 1.0, [0.988_235, 0.988_235, 0.988_235, 1.0]);
                        }
                    }

                    // Bottom-right Weapon & Ammo HUD + 85x64 Weapon HUD Icon (`ClientDrawCurrentWeaponHudIcon` 0x10023a70)
                    let wep = HUD_WEAPONS[weapon_idx.min(HUD_WEAPONS.len() - 1)];
                    let has_wep_icon = self.game_session.is_some()
                        && self.weapon_hud_icons.get(weapon_idx).and_then(|o| *o).is_some();
                    let box_right = if has_wep_icon { w - 92.0 } else { w - 12.0 };
                    draw_solid_rect((box_right - 270.0).max(0.0), h - 54.0, 270.0, 42.0, 0.03, 0.05, 0.09, 0.72);
                    let ammo_str = if weapon_idx == 0 { "INF".to_string() } else { format!("{ammo_cnt:3}") };
                    let wep_text = format!("[{}] {}  ({})", weapon_idx + 1, wep, ammo_str);
                    let ammo_col = if weapon_idx > 0 && ammo_cnt < 10 {
                        if blink_on { [1.0, 0.25, 0.0, 1.0] } else { [1.0, 0.25, 0.0, 0.15] }
                    } else {
                        [0.95, 0.85, 0.35, 1.0]
                    };
                    draw_bitmap_text_colored(font, wep_text.as_bytes(), (box_right - 258.0).max(0.0), h - 40.0, 1.0, 1.0, ammo_col);
                    if self.game_session.is_some()
                        && let Some(Some(wtex)) = self.weapon_hud_icons.get(weapon_idx)
                    {
                        draw_tinted_textured_rect(*wtex, w - 85.0, h - 64.0, 85.0, 64.0, 0.0, 0.0, 1.0, 1.0, [0.753, 0.753, 0.753, 1.0]);
                    }

                    // Directional damage indicator flash
                    if let Some((pk, rk, rem)) = self.game_session.as_ref().and_then(|s| s.damage_indicator) {
                        let alpha = (rem / 0.75).clamp(0.0, 1.0) * 0.45;
                        if rk < -0.5 {
                            draw_solid_rect(0.0, h * 0.2, 18.0, h * 0.6, 0.95, 0.08, 0.08, alpha);
                        } else if rk > 0.5 {
                            draw_solid_rect(w - 18.0, h * 0.2, 18.0, h * 0.6, 0.95, 0.08, 0.08, alpha);
                        }
                        if pk > 0.5 {
                            draw_solid_rect(w * 0.2, 0.0, w * 0.6, 18.0, 0.95, 0.08, 0.08, alpha);
                        } else if pk < -0.5 {
                            draw_solid_rect(w * 0.2, h - 18.0, w * 0.6, 18.0, 0.95, 0.08, 0.08, alpha);
                        }
                    }

                    // Bottom-center 1-9 Weapon Slots Bar (`ClientDrawStatusHud` 0x10022430)
                    if let Some(ref sess) = self.game_session {
                        let slot_w = 24.0f32;
                        let gap = 4.0f32;
                        let bar_w = 9.0 * slot_w + 8.0 * gap;
                        let bar_x = (w - bar_w) * 0.5;
                        let bar_y = h - 42.0;
                        let highlight_t = (sess.weapon_bar_highlight_timer / 1.5).clamp(0.0, 1.0);
                        if highlight_t > 0.01 {
                            let label = HUD_WEAPONS[weapon_idx.min(HUD_WEAPONS.len() - 1)];
                            let lw = measure_bitmap_text_width(font, label.as_bytes(), 1.0);
                            draw_bitmap_text_colored(font, label.as_bytes(), (w - lw) * 0.5, bar_y - 18.0, 1.0, 1.0, [1.0, 0.92, 0.40, highlight_t]);
                        }
                        for idx in 0..9 {
                            let sx = bar_x + idx as f32 * (slot_w + gap);
                            let owned = sess.owned_weapons[idx];
                            let active = idx == weapon_idx;
                            let (bg, fg) = if active {
                                let boost = highlight_t * 0.25;
                                ([0.22 + boost, 0.42 + boost, 0.68, 0.92], [1.0, 0.92, 0.40, 1.0])
                            } else if owned {
                                ([0.05, 0.10, 0.16, 0.75], [0.804, 0.196, 0.0, 0.85])
                            } else {
                                ([0.03, 0.04, 0.06, 0.50], [0.196, 0.082, 0.0, 0.45])
                            };
                            if active && highlight_t > 0.01 {
                                draw_solid_rect(sx - 2.0, bar_y - 2.0, slot_w + 4.0, 30.0, 1.0, 0.85, 0.25, highlight_t * 0.65);
                            }
                            draw_solid_rect(sx, bar_y, slot_w, 26.0, bg[0], bg[1], bg[2], bg[3]);
                            let num = format!("{}", idx + 1);
                            draw_bitmap_text_colored(font, num.as_bytes(), sx + 7.0, bar_y + 6.0, 1.0, 1.0, fg);
                        }
                    }
                    let show_scoreboard = (self.keys_held.contains(&SDLK_TAB) && !self.console_open)
                        || self.game_session.as_ref().is_some_and(|s| s.match_result.is_some());
                    if show_scoreboard {
                        if let Some(sess) = &self.game_session {
                            let team_game = sess.task_type.eq_ignore_ascii_case("Team")
                                || sess.task_type.eq_ignore_ascii_case("CTF")
                                || sess.task_type.eq_ignore_ascii_case("Domination")
                                || sess.task_type.eq_ignore_ascii_case("Assault");
                            let x = (w * 0.1).max(0.0);
                            let y = 64.0;
                            let width = w * 0.8;
                            let rows = ((h - y - 70.0).max(0.0) / 20.0) as usize;
                            draw_solid_rect(x, y, width, (h - y - 58.0).max(0.0), 0.03, 0.05, 0.09, 0.90);
                            let mins = (sess.match_elapsed as u32) / 60;
                            let secs = (sess.match_elapsed as u32) % 60;
                            let header = format!("SCORE    PING   TIME     NAME                          AI/TYPE   ({mins:02}:{secs:02})");
                            draw_bitmap_text_colored(font, header.as_bytes(), x + 12.0, y + 8.0, 1.0, 1.0, [1.0, 1.0, 0.25, 1.0]);
                            let mut scores = vec![(sess.frags, sess.deaths)];
                            scores.extend(map.bots.iter().map(|bot| (bot.frags, bot.deaths)));
                            let order = preview_standings(&scores);
                            if let Some(result) = sess.match_result {
                                let banner = match result {
                                    MatchResult::Win => "MATCH OVER - VICTORY (ENTER / ESC: MENU)",
                                    MatchResult::Loss => "MATCH OVER - DEFEAT (ENTER / ESC: MENU)",
                                    MatchResult::Draw => "MATCH OVER - DRAW (ENTER / ESC: MENU)",
                                };
                                draw_bitmap_text_colored(font, banner.as_bytes(), x + 12.0, y + 26.0, 1.0, 1.0, [0.30, 0.95, 0.45, 1.0]);
                            } else if team_game {
                                let (blue_s, red_s) = if let Some(ctf) = &sess.ctf {
                                    (ctf.captures[0], ctf.captures[1])
                                } else {
                                    let mut b = sess.frags;
                                    let mut r = 0;
                                    for bot in &map.bots {
                                        if bot.roster.option(b"t") == Some(b"2") { r += bot.frags; } else { b += bot.frags; }
                                    }
                                    (b, r)
                                };
                                let lead = if blue_s > red_s {
                                    format!("BLUE LEAD: {blue_s} - {red_s}")
                                } else if red_s > blue_s {
                                    format!("RED LEAD: {red_s} - {blue_s}")
                                } else {
                                    format!("DEUCE: {blue_s} - {red_s}")
                                };
                                draw_bitmap_text_colored(font, lead.as_bytes(), x + 12.0, y + 26.0, 1.0, 1.0, [0.65, 0.85, 1.0, 1.0]);
                            }
                            let (shown, omitted) = visible_standings(order.len(), rows.saturating_sub(2));
                            for (row, &index) in order.iter().take(shown).enumerate() {
                                let row_y = y + 46.0 + row as f32 * 20.0;
                                let (is_local, team_num) = if index == 0 {
                                    (true, 1u8)
                                } else {
                                    let t = if map.bots[index - 1].roster.option(b"t") == Some(b"2") { 2 } else { 1 };
                                    (false, t)
                                };
                                let bar_col = if team_game {
                                    if team_num == 1 {
                                        [0.0, 0.0, 1.0, if is_local { 0.50 } else { 0.25 }]
                                    } else {
                                        [1.0, 0.0, 0.0, if is_local { 0.50 } else { 0.25 }]
                                    }
                                } else if is_local {
                                    [0.64, 0.64, 0.64, 0.45]
                                } else {
                                    [0.30, 0.30, 0.30, 0.35]
                                };
                                draw_solid_rect(x + 8.0, row_y - 2.0, width - 16.0, 18.0, bar_col[0], bar_col[1], bar_col[2], bar_col[3]);
                                let mut line = Vec::new();
                                if index == 0 {
                                    line.extend_from_slice(format!("{:<8} {:<6} {:02}:{:02}    ", sess.frags, 0, mins, secs).as_bytes());
                                    line.extend_from_slice(self.player_setup.name.as_bytes());
                                    line.extend_from_slice(b"  | Human");
                                } else {
                                    let bot = &map.bots[index - 1];
                                    line.extend_from_slice(format!("{:<8} {:<6} {:02}:{:02}    ", bot.frags, 0, mins, secs).as_bytes());
                                    line.extend_from_slice(bot.roster.option(b"n").unwrap_or(&bot.roster.logic));
                                    line.extend_from_slice(if bot.health > 0 { b"  | Bot" } else { b"  | Bot (Dead)" });
                                }
                                if let Some(game) = sess.ctf.as_ref() {
                                    let carrying_red = matches!(game.flags[1], crate::engine::ctf::FlagState::Carried { actor, .. } if actor == index);
                                    let carrying_blue = matches!(game.flags[0], crate::engine::ctf::FlagState::Carried { actor, .. } if actor == index);
                                    if carrying_red || carrying_blue {
                                        let color = if carrying_red { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0, 1.0] };
                                        if let Some(iface) = self.iface_tex {
                                            draw_ctf_hud_flag_icon(iface, (x - 22.0).max(2.0), row_y - 2.0, 0.65, color);
                                        } else {
                                            line.extend_from_slice(if carrying_red { b" [RED FLAG]" } else { b" [BLUE FLAG]" });
                                        }
                                    }
                                }
                                draw_bitmap_text(font, &line, x + 12.0, row_y, 1.0, 1.0);
                            }
                            if omitted > 0 && rows > 2 {
                                let line = format!("... {omitted} more");
                                draw_bitmap_text(font, line.as_bytes(), x + 12.0, y + 46.0 + shown as f32 * 20.0, 1.0, 1.0);
                            }
                        }
                    }
                }
                if let Some(result) = self.game_session.as_ref().and_then(|s| s.match_result) {
                    let x = w * 0.2;
                    let y = h * 0.3;
                    draw_solid_rect(x, y, w * 0.6, 125.0, 0.03, 0.05, 0.09, 0.96);
                    if let Some(font) = &self.font {
                        let (label, color): (&[u8], [f32; 4]) = match result {
                            MatchResult::Win => (b"VICTORY", [0.3, 0.95, 0.45, 1.0]),
                            MatchResult::Loss => (b"DEFEAT", [1.0, 0.3, 0.3, 1.0]),
                            MatchResult::Draw => (b"DRAW", [1.0, 0.9, 0.4, 1.0]),
                        };
                        draw_bitmap_text_colored(font, label, x + 20.0, y + 20.0, 1.0, 1.0, color);
                        if result == MatchResult::Win && !self.sub_menu.status_line.is_empty() {
                            draw_bitmap_text(font, self.sub_menu.status_line.as_bytes(), x + 20.0, y + 48.0, 1.0, 1.0);
                        }
                        draw_bitmap_text(font, b"ENTER / ESC: SINGLE PLAYER MENU", x + 20.0, y + 78.0, 1.0, 1.0);
                    }
                }
                if self.pause_menu_open {
                    if let Some(idx) = self.selected_button {
                        self.draw_sub_window_ui(idx);
                    } else {
                        let pm = &self.layout.pause_menu;
                        draw_og_window(pm.x, pm.y, pm.w, pm.h, &pm.title, self.font.as_ref());
                        for btn in &pm.buttons {
                            let hovered = !self.console_open
                                && self.mouse_vx >= btn.x
                                && self.mouse_vx <= btn.x + btn.w
                                && self.mouse_vy >= btn.y
                                && self.mouse_vy <= btn.y + btn.h;
                            draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, hovered, self.font.as_ref());
                        }
                    }
                }
                self.draw_console_overlay(w);
                glDisable(GL_BLEND);
                SDL_GL_SwapWindow(self.window);
            }
            return;
        }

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
                draw_textured_rect(clouds, 0.0, 0.0, w, h, t * 0.01, t * 0.03, t * 0.01 + 2.5, t * 0.03 + 2.5, 0.24);
                draw_textured_rect(clouds, 0.0, 0.0, w, h, t * 0.04, t * 0.01, t * 0.04 + 2.0, t * 0.01 + 2.0, 0.18);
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

            if self.selected_button.is_none() {
                draw_og_window(
                    self.layout.win_x,
                    self.layout.win_y,
                    self.layout.win_w,
                    self.layout.win_h,
                    &self.layout.win_title,
                    self.font.as_ref(),
                );

                for btn in &self.layout.buttons {
                    let hovered = !self.console_open
                        && !self.welcome_open
                        && self.mouse_vx >= btn.x
                        && self.mouse_vx <= btn.x + btn.w
                        && self.mouse_vy >= btn.y
                        && self.mouse_vy <= btn.y + btn.h;
                    draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, hovered, self.font.as_ref());
                }
            } else if let Some(idx) = self.selected_button {
                self.draw_sub_window_ui(idx);
            }

            if self.welcome_open {
                let wel = &self.layout.welcome;
                draw_og_window(wel.x, wel.y, wel.w, wel.h, &wel.title, self.font.as_ref());
                if let Some(font) = &self.font {
                    let black = [0.05, 0.05, 0.06, 1.0];
                    draw_bitmap_text_colored(font, &wel.heading, wel.heading_x, wel.heading_y, 1.0, 1.0, black);
                    let max_chars = ((wel.text1_w / 7.5) as usize).max(36);
                    for (row, line) in wrap_text_lines(&wel.text1, max_chars).iter().enumerate() {
                        draw_bitmap_text_colored(font, line, wel.text1_x, wel.text1_y + row as f32 * 16.0, 1.0, 1.0, black);
                    }
                    let max_chars2 = ((wel.text2_w / 7.5) as usize).max(36);
                    for (row, line) in wrap_text_lines(&wel.text2, max_chars2).iter().enumerate() {
                        draw_bitmap_text_colored(font, line, wel.text2_x, wel.text2_y + row as f32 * 16.0, 1.0, 1.0, black);
                    }
                    draw_og_checkbox(wel.cb_x, wel.cb_y, self.welcome_show_next, &wel.cb_label, Some(font));
                    let ok = &wel.ok_btn;
                    let hovered = !self.console_open
                        && self.mouse_vx >= ok.x
                        && self.mouse_vx <= ok.x + ok.w
                        && self.mouse_vy >= ok.y
                        && self.mouse_vy <= ok.y + ok.h;
                    draw_og_button(ok.x, ok.y, ok.w, ok.h, &ok.label, hovered, Some(font));
                }
            }

            // Bottom-left Console button (UIInitializeMenuSystem: X=20, Y=h-51, W=100, H=21)
            {
                let cb = &self.layout.console_button;
                let hovered = self.mouse_vx >= cb.x
                    && self.mouse_vx <= cb.x + cb.w
                    && self.mouse_vy >= cb.y
                    && self.mouse_vy <= cb.y + cb.h;
                draw_desk_button(cb.x, cb.y, cb.w, cb.h, &cb.label, self.console_open || hovered, self.font.as_ref());
            }

            // Bottom-right keyboard/language indicator & clock (UIBuildMainMenu: w-100, w-60, h-20)
            if let Some(font) = &self.font {
                let lang_code = if self.sub_menu.language.eq_ignore_ascii_case("czech") {
                    b"CZ"
                } else {
                    b"EN"
                };
                draw_bitmap_text(font, lang_code, w - 100.0, h - 20.0, 1.0, 1.0);
                let clock = format_local_hhmmss();
                draw_bitmap_text(font, clock.as_bytes(), w - 60.0, h - 20.0, 1.0, 1.0);
            }

            self.draw_console_overlay(w);

            glDisable(GL_BLEND);
            SDL_GL_SwapWindow(self.window);
        }
    }

    unsafe fn draw_sub_window_ui(&self, idx: usize) {
        let win = &self.layout.sub_windows[idx.min(4)];
                let px = win.x;
                let py = win.y;
                let pw = if idx == 2 && self.settings_sub == Some(2) && self.advanced_graphics_open { 580.0 }
                    else if idx == 2 && self.settings_sub == Some(3) { 360.0 }
                    else { win.w };
                let ph = if idx == 2 && self.settings_sub == Some(2) && self.advanced_graphics_open { 372.0 }
                    else if idx == 2 && self.settings_sub == Some(2) { 316.0 }
                    else if idx == 2 && self.settings_sub == Some(3) { 332.0 }
                    else if idx == 2 && self.settings_sub == Some(0) { if self.bindings_open { 260.0 } else { 240.0 } }
                    else { win.h };
                let title: &[u8] = if idx == 2 && self.settings_sub == Some(2) && self.advanced_graphics_open {
                    b"Advanced Graphics"
                } else if idx == 2 && self.settings_sub == Some(3) {
                    b"Game Options"
                } else {
                    &win.title
                };
                draw_og_window(px, py, pw, ph, title, self.font.as_ref());
                draw_og_button(px + pw - 20.0, py + 3.0, 16.0, 16.0, b"X", false, self.font.as_ref());
                if let Some(font) = &self.font {
                    let black = [0.05, 0.05, 0.06, 1.0];
                    match idx {
                        0 => {
                            // Single Player ([SGWnd]): OG mission card
                            let sp = &self.layout.single_player;
                            draw_bitmap_text_colored(font, &sp.mission_label, sp.mission_label_x, sp.mission_label_y, 1.0, 1.0, black);
                            draw_bitmap_text_colored(font, &sp.skill_label, sp.skill_label_x, sp.skill_label_y, 1.0, 1.0, black);

                            if let Some(tex) = self.mission_preview {
                                draw_textured_rect(tex, sp.preview_x, sp.preview_y, 96.0, 96.0, 0.0, 0.0, 1.0, 1.0, 1.0);
                            } else {
                                draw_bevel_box(sp.preview_x, sp.preview_y, 96.0, 96.0, [0.12, 0.14, 0.18, 0.90], true);
                            }

                            if let Some(m) = self.sub_menu.missions.get(self.sub_menu.selected_mission) {
                                let mut header = m.desc_map.clone();
                                header.extend_from_slice(
                                    format!(
                                        " ({}/{})",
                                        self.sub_menu.selected_mission + 1,
                                        self.sub_menu.missions.len()
                                    )
                                    .as_bytes(),
                                );
                                header.extend_from_slice(if self.sub_menu.unlocked_missions.contains(mission_progress_key(m)) {
                                    b" [UNLOCKED]"
                                } else {
                                    b" [TEST ACCESS]"
                                });
                                draw_bitmap_text_colored(font, &header, sp.name_x, sp.name_y, 1.0, 1.0, black);
                                let mut sub = b"Map: ".to_vec();
                                sub.extend_from_slice(&m.map);
                                sub.extend_from_slice(b"  Mode: ");
                                sub.extend_from_slice(&m.task_type);
                                draw_bitmap_text_colored(font, &sub, sp.type_x + 20.0, sp.type_y, 1.0, 1.0, black);

                                let max_chars = ((sp.desc_w / 7.5) as usize).max(32);
                                draw_bevel_box(sp.desc_x, sp.desc_y, sp.desc_w, 185.0, [0.88, 0.90, 0.92, 0.92], true);
                                let mut lines = wrap_text_lines(&m.description, max_chars);
                                let bots = mission_bot_roster(m, self.sub_menu.bot_skill);
                                if !bots.is_empty() {
                                    lines.push(Vec::new());
                                    lines.push(format!("Bots ({}): {}", bots.len(), self.sub_menu.bot_names.len()).into_bytes());
                                }
                                for (row, line) in lines.iter().take(9).enumerate() {
                                    draw_bitmap_text_colored(
                                        font,
                                        line,
                                        sp.desc_x + 6.0,
                                        sp.desc_y + 6.0 + row as f32 * 19.0,
                                        1.0,
                                        1.0,
                                        black,
                                    );
                                }
                            }

                            let skills = ["Easy", "Medium", "Hard", "Impossible"];
                            for (i, label) in skills.iter().enumerate() {
                                let ry = sp.skill_y + i as f32 * 18.0;
                                let selected = self.sub_menu.bot_skill == i;
                                let fill = if selected {
                                    [0.32, 0.48, 0.72, 0.95]
                                } else {
                                    [0.82, 0.84, 0.87, 0.90]
                                };
                                draw_bevel_box(sp.skill_x, ry, sp.skill_w, 16.0, fill, selected);
                                let tc = if selected { [0.96, 0.98, 1.0, 1.0] } else { black };
                                draw_bitmap_text_colored(font, label.as_bytes(), sp.skill_x + 8.0, ry + 1.0, 1.0, 1.0, tc);
                            }

                            for btn in [&sp.prev_btn, &sp.next_btn, &sp.start_btn, &sp.close_btn] {
                                let hovered = !self.console_open
                                    && self.mouse_vx >= btn.x
                                    && self.mouse_vx <= btn.x + btn.w
                                    && self.mouse_vy >= btn.y
                                    && self.mouse_vy <= btn.y + btn.h;
                                draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, hovered, Some(font));
                            }
                        }
                        1 => {
                            // Multiplayer ([MGWnd])
                            draw_bitmap_text_colored(font, b"Network: UDP port 27960", px + 14.0, py + 38.0, 1.0, 1.0, black);
                            draw_bitmap_text_colored(font, b"Modes: Deathmatch, TeamDM, CTF", px + 14.0, py + 62.0, 1.0, 1.0, black);
                            draw_og_button(px + 12.0, py + 100.0, 168.0, 24.0, b"Host Server", false, Some(font));
                            draw_og_button(px + 196.0, py + 100.0, 168.0, 24.0, b"Find Servers", false, Some(font));
                        }
                        2 => {
                            // Settings ([SetWnd]): 7 OG category buttons or active category
                            if let Some(cat) = self.settings_sub {
                                let cat_name = self.layout.settings_buttons.get(cat).map(|b| b.label.as_slice()).unwrap_or(b"Settings");
                                if cat != 1 && cat != 2 && cat != 3 && !(cat == 0 && self.bindings_open) {
                                    draw_bitmap_text_colored(font, cat_name, px + 14.0, py + 32.0, 1.0, 1.0, black);
                                }
                                match cat {
                                    0 => {
                                        if self.bindings_open {
                                            for (i, name) in BIND_NAMES.iter().enumerate() {
                                                let label = format!("{name}: {}", binding_label(self.controls_settings.keys[i]));
                                                let y = py + 32.0 + i as f32 * 28.0;
                                                let hovered = !self.console_open && display_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == i);
                                                draw_og_button(px + 12.0, y, 236.0, 24.0, label.as_bytes(), hovered, Some(font));
                                            }
                                        } else {
                                            let rows = [
                                                format!("Sensitivity: <  {}%  >", self.controls_settings.sensitivity),
                                                format!("Invert Y: {}", if self.controls_settings.invert_y { "On" } else { "Off" }),
                                                format!("Mouse: {}", if self.controls_settings.capture_mouse { "Captured" } else { "Drag to look" }),
                                            ];
                                            for (i, label) in rows.iter().enumerate() {
                                                let y = py + 60.0 + i as f32 * 28.0;
                                                let hovered = !self.console_open && audio_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == i);
                                                draw_og_button(px + 12.0, y, 236.0, 24.0, label.as_bytes(), hovered, Some(font));
                                            }
                                            draw_og_button(px + 12.0, py + 144.0, 236.0, 24.0, b"Movement keys", false, Some(font));
                                        }
                                    }
                                    1 => {
                                        let aud: &[u8] = if self.music.enabled { b"System default output" } else { b"Music disabled by startup" };
                                        draw_bitmap_text_colored(font, aud, px + 14.0, py + 32.0, 1.0, 1.0, black);
                                        let rows = [
                                            format!("Music: <  {}%  >", self.audio_settings.music),
                                            format!("Effects: <  {}%  >", self.audio_settings.effects),
                                            format!("Mute: {}", if self.audio_settings.muted { "On" } else { "Off" }),
                                            format!("3D Sound: {}", if self.audio_settings.sound_3d { "On" } else { "Off" }),
                                            format!("Reverse Stereo: {}", if self.audio_settings.reverse_stereo { "On" } else { "Off" }),
                                            format!("CD Audio: {}", if self.audio_settings.cd_audio { "On" } else { "Off" }),
                                        ];
                                        for (i, label) in rows.iter().enumerate() {
                                            let y = py + 60.0 + i as f32 * 28.0;
                                            let hovered = !self.console_open && sound_settings_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == i);
                                            draw_og_button(px + 12.0, y, 236.0, 24.0, label.as_bytes(), hovered, Some(font));
                                        }
                                    }
                                    2 => {
                                        if self.advanced_graphics_open {
                                            let disabled_col = [0.45, 0.46, 0.48, 1.0];
                                            let adv = &self.advanced_graphics;
                                            let left_rows: [(&[u8], bool, bool); 9] = [
                                                (b"Sky Texture", adv.sky_texture, true),
                                                (b"Coronas", adv.coronas, true),
                                                (b"Portals", adv.portals, true),
                                                (b"Texture Procedures", adv.tex_procedures, true),
                                                (b"Detail Textures", adv.detail_textures, true),
                                                (b"Model Lighting", adv.model_lighting, true),
                                                (b"Compressed Textures", adv.compressed_textures, true),
                                                (b"Anisotropic Filter", adv.anisotropic_filtering, true),
                                                (b"Trees", adv.trees, true),
                                            ];
                                            let right_rows: [(&[u8], bool, bool); 9] = [
                                                (b"Lens Flares", adv.lens_flares, true),
                                                (b"Bump-mapping", adv.bump_mapping, true),
                                                (b"Light Styles", adv.light_styles, true),
                                                (b"Show Fog", adv.show_fog, true),
                                                (b"Dynamic Lights", adv.dynamic_lights, true),
                                                (b"Mip-mapping", adv.mip_mapping, true),
                                                (b"Enhanced Shadows", adv.enhanced_shadows, true),
                                                (b"Particles", adv.particles, true),
                                                (b"Hardware Lights", adv.hw_lights, true),
                                            ];
                                            for (row, ((llabel, lval, lenabled), (rlabel, rval, renabled))) in left_rows.iter().zip(right_rows.iter()).enumerate() {
                                                let y = py + 28.0 + row as f32 * 20.0;
                                                let lc = if *lenabled { black } else { disabled_col };
                                                draw_bitmap_text_colored(font, llabel, px + 12.0, y + 1.0, 1.0, 1.0, lc);
                                                draw_og_checkbox_state(px + 178.0, y, *lval, *lenabled, b"Yes", Some(font));
                                                draw_og_checkbox_state(px + 236.0, y, !*lval, *lenabled, b"No", Some(font));

                                                let rc = if *renabled { black } else { disabled_col };
                                                draw_bitmap_text_colored(font, rlabel, px + 298.0, y + 1.0, 1.0, 1.0, rc);
                                                draw_og_checkbox_state(px + 464.0, y, *rval, *renabled, b"Yes", Some(font));
                                                draw_og_checkbox_state(px + 522.0, y, !*rval, *renabled, b"No", Some(font));
                                            }
                                            let bottom_rows: [(&[u8], &[(&[u8], bool)]); 6] = [
                                                (b"Mip-Map Quality", &[
                                                    (b"High", adv.mipmap_quality_high),
                                                    (b"Low", !adv.mipmap_quality_high),
                                                ]),
                                                (b"Texture Quality", &[
                                                    (b"High", adv.texture_quality_high),
                                                    (b"Low", !adv.texture_quality_high),
                                                ]),
                                                (b"Texture Filtering", &[
                                                    (b"Trilinear", adv.trilinear_filter),
                                                    (b"Bilinear", !adv.trilinear_filter),
                                                ]),
                                                (b"World Detail", &[
                                                    (b"High", adv.world_detail == 0),
                                                    (b"Medium", adv.world_detail == 1),
                                                    (b"Low", adv.world_detail == 2),
                                                ]),
                                                (b"Fog Quality", &[
                                                    (b"High", adv.fog_quality_high),
                                                    (b"Low", !adv.fog_quality_high),
                                                ]),
                                                (b"Sky Quality", &[
                                                    (b"High", adv.sky_quality_high),
                                                    (b"Low", !adv.sky_quality_high),
                                                ]),
                                            ];
                                            for (i, (label, opts)) in bottom_rows.iter().enumerate() {
                                                let y = py + 28.0 + (9 + i) as f32 * 20.0;
                                                let enabled = true;
                                                let col = black;
                                                draw_bitmap_text_colored(font, label, px + 12.0, y + 1.0, 1.0, 1.0, col);
                                                for (j, (opt_label, selected)) in opts.iter().enumerate() {
                                                    draw_og_checkbox_state(px + 178.0 + j as f32 * 88.0, y, *selected, enabled, opt_label, Some(font));
                                                }
                                            }
                                        } else {
                                            let on_off = |value| if value { "On" } else { "Off" };
                                            let rows = [
                                                format!("Fullscreen: {}", on_off(self.sub_menu.fullscreen)),
                                                format!("<  {}x{}  >", self.width, self.height),
                                                format!("VSync: {}", on_off(self.display_settings.vsync)),
                                                format!("Map filter: {}", if self.display_settings.linear_filter { "Linear" } else { "Nearest" }),
                                                format!("Lightmaps: {}", on_off(self.display_settings.lightmaps)),
                                                format!("FOV: <  {}  >", self.display_settings.fov),
                                                format!("Brightness: <  {}%  >", self.display_settings.brightness),
                                            ];
                                            for (i, label) in rows.iter().enumerate() {
                                                let y = py + 32.0 + i as f32 * 28.0;
                                                let hovered = !self.console_open && display_row(self.mouse_vx - px, self.mouse_vy - py).is_some_and(|(row, _)| row == i);
                                                draw_og_button(px + 12.0, y, 236.0, 24.0, label.as_bytes(), hovered, Some(font));
                                            }
                                            let adv_hovered = !self.console_open
                                                && self.mouse_vx >= px + 12.0 && self.mouse_vx <= px + 248.0
                                                && self.mouse_vy >= py + 234.0 && self.mouse_vy <= py + 258.0;
                                            draw_og_button(px + 12.0, py + 234.0, 236.0, 24.0, b"Advanced...", adv_hovered, Some(font));
                                        }
                                    }
                                    3 => {
                                        let disabled_col = [0.45, 0.46, 0.48, 1.0];
                                        let go = &self.game_options;
                                        let rows: [(&[u8], bool, bool); 13] = [
                                            (b"Target ID", go.target_id, true),
                                            (b"Bullet Marks", go.bullet_marks, true),
                                            (b"Show FPS", go.show_fps, true),
                                            (b"Always Run", go.always_run, true),
                                            (b"Show Blood", go.show_blood, true),
                                            (b"Simple Items", go.simple_items, true),
                                            (b"Show Weapon", go.show_weapon, true),
                                            (b"Shell Ejection", go.shell_ejection, true),
                                            (b"Gibs", go.gibs, true),
                                            (b"Water Splashes", go.water_splashes, true),
                                            (b"Show Shadows", go.show_shadows, true),
                                            (b"Smoke Trails", go.smoke_trails, true),
                                            (b"Auto Switch Weapon", go.auto_switch_weapon, true),
                                        ];
                                        for (row, (label, val, enabled)) in rows.iter().enumerate() {
                                            let y = py + 28.0 + row as f32 * 20.0;
                                            let lc = if *enabled { black } else { disabled_col };
                                            draw_bitmap_text_colored(font, label, px + 12.0, y + 1.0, 1.0, 1.0, lc);
                                            draw_og_checkbox_state(px + 232.0, y, *val, *enabled, b"Yes", Some(font));
                                            draw_og_checkbox_state(px + 292.0, y, !*val, *enabled, b"No", Some(font));
                                        }
                                    }
                                    4 => {
                                        let prof = format!("Profile: {}", self.sub_menu.active_profile);
                                        let lang = format!("Language: {}", self.sub_menu.language);
                                        let pname = if self.player_name_editing {
                                            format!("Name: {}_", self.player_setup.name)
                                        } else {
                                            format!("Name: {}", self.player_setup.name)
                                        };
                                        draw_bitmap_text_colored(font, prof.as_bytes(), px + 14.0, py + 44.0, 1.0, 1.0, black);
                                        draw_bitmap_text_colored(font, lang.as_bytes(), px + 14.0, py + 66.0, 1.0, 1.0, black);
                                        let name_hovered = !self.console_open
                                            && self.mouse_vx >= px + 12.0 && self.mouse_vx <= px + 260.0
                                            && self.mouse_vy >= py + 80.0 && self.mouse_vy <= py + 104.0;
                                        draw_og_button(px + 12.0, py + 82.0, 248.0, 22.0, pname.as_bytes(), name_hovered || self.player_name_editing, Some(font));
                                        let skin_label = format!(
                                            "Skin: < {} ({}) >",
                                            String::from_utf8_lossy(&self.player_setup.model),
                                            self.player_setup.color
                                        );
                                        let hovered = !self.console_open
                                            && self.mouse_vx >= px + 12.0 && self.mouse_vx <= px + 260.0
                                            && self.mouse_vy >= py + 108.0 && self.mouse_vy <= py + 134.0;
                                        draw_og_button(px + 12.0, py + 108.0, 248.0, 24.0, skin_label.as_bytes(), hovered, Some(font));
                                        let ch_type = self.player_setup.crosshair_type;
                                        let ch_label = if ch_type == 0 {
                                            "Crosshair: < Off >".to_string()
                                        } else {
                                            format!("Crosshair: < {ch_type} >")
                                        };
                                        let ch_hovered = !self.console_open
                                            && self.mouse_vx >= px + 12.0 && self.mouse_vx <= px + 260.0
                                            && self.mouse_vy >= py + 140.0 && self.mouse_vy <= py + 166.0;
                                        draw_og_button(px + 12.0, py + 140.0, 248.0, 24.0, ch_label.as_bytes(), ch_hovered, Some(font));
                                        if (1..=12).contains(&ch_type)
                                            && let Some(tex) = self.crosshair_tex
                                        {
                                            let tile_w = 32.0 / tex.width.max(1) as f32;
                                            let u0 = f32::from(ch_type - 1) * tile_w;
                                            let u1 = f32::from(ch_type) * tile_w;
                                            glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                                            draw_tinted_textured_rect(tex, px + 272.0, py + 136.0, 32.0, 32.0, u0, 0.0, u1, 1.0, [1.0, 1.0, 1.0, 1.0]);
                                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                                        }
                                    }
                                    _ => {
                                        draw_bitmap_text_colored(font, b"Not implemented yet", px + 14.0, py + 60.0, 1.0, 1.0, black);
                                    }
                                }
                                draw_og_button(px + 12.0, py + ph - 32.0, 100.0, 22.0, b"Back", false, Some(font));
                            } else {
                                for btn in &self.layout.settings_buttons {
                                    let hovered = !self.console_open
                                        && self.mouse_vx >= btn.x
                                        && self.mouse_vx <= btn.x + btn.w
                                        && self.mouse_vy >= btn.y
                                        && self.mouse_vy <= btn.y + btn.h;
                                    draw_og_button(btn.x, btn.y, btn.w, btn.h, &btn.label, hovered, Some(font));
                                }
                            }
                        }
                        3 => {
                            // Demos ([DMWnd]: UIBuildDemoWindow 0x10030cb0)
                            if self.sub_menu.demos.is_empty() {
                                draw_bitmap_text_colored(font, b"No .sdm files in Data/Demos", px + 14.0, py + 38.0, 1.0, 1.0, black);
                            } else {
                                for (i, d) in self.sub_menu.demos.iter().enumerate().take(9) {
                                    let ry = py + 32.0 + i as f32 * 22.0;
                                    let selected = i == self.sub_menu.selected_demo;
                                    let hovered = !self.console_open
                                        && self.mouse_vx >= px + 12.0 && self.mouse_vx <= px + pw - 12.0
                                        && self.mouse_vy >= ry && self.mouse_vy <= ry + 20.0;
                                    let fill = if selected {
                                        [0.24, 0.42, 0.70, 0.95]
                                    } else if hovered {
                                        [0.38, 0.54, 0.76, 0.95]
                                    } else {
                                        [0.82, 0.84, 0.87, 0.90]
                                    };
                                    draw_bevel_box(px + 12.0, ry, pw - 24.0, 20.0, fill, selected || hovered);
                                    let tc = if selected || hovered { [0.96, 0.98, 1.0, 1.0] } else { black };
                                    draw_bitmap_text_colored(font, d.as_bytes(), px + 18.0, ry + 3.0, 1.0, 1.0, tc);
                                }
                            }
                            draw_og_checkbox_state(px + 14.0, py + ph - 52.0, self.sub_menu.demo_timedemo, true, b"Timedemo", Some(font));
                            let btn_y = py + ph - 28.0;
                            for (bx, label) in [(px + 14.0, b"Play".as_slice()), (px + 114.0, b"Delete".as_slice())] {
                                let hov = !self.console_open
                                    && self.mouse_vx >= bx && self.mouse_vx <= bx + 90.0
                                    && self.mouse_vy >= btn_y && self.mouse_vy <= btn_y + 22.0;
                                let fill = if hov { [0.32, 0.48, 0.72, 0.95] } else { [0.82, 0.84, 0.87, 0.95] };
                                draw_bevel_box(bx, btn_y, 90.0, 22.0, fill, hov);
                                let tc = if hov { [0.96, 0.98, 1.0, 1.0] } else { black };
                                draw_bitmap_text_colored(font, label, bx + 20.0, btn_y + 4.0, 1.0, 1.0, tc);
                            }
                        }
                        4 => {
                            // Profiles / About ([AboutWnd])
                            for (i, prof) in self.sub_menu.profiles.iter().enumerate().take(4) {
                                let ry = py + 32.0 + i as f32 * 22.0;
                                let is_act = *prof == self.sub_menu.active_profile;
                                let fill = if is_act {
                                    [0.32, 0.48, 0.72, 0.95]
                                } else {
                                    [0.82, 0.84, 0.87, 0.90]
                                };
                                draw_bevel_box(px + 12.0, ry, pw - 24.0, 20.0, fill, is_act);
                                let tc = if is_act { [0.96, 0.98, 1.0, 1.0] } else { black };
                                draw_bitmap_text_colored(font, prof.as_bytes(), px + 18.0, ry + 3.0, 1.0, 1.0, tc);
                            }
                        }
                        _ => {}
                    }
                    if !self.sub_menu.status_line.is_empty() {
                        draw_bitmap_text_colored(
                            font,
                            self.sub_menu.status_line.as_bytes(),
                            px + 14.0,
                            py + ph - if idx == 2 && (self.settings_sub == Some(2) || self.bindings_open) { 50.0 }
                                else if idx == 2 && matches!(self.settings_sub, Some(0 | 1)) { 52.0 } else { 18.0 },
                            1.0,
                            1.0,
                            black,
                        );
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
fn resolve_video_path(filename: &str) -> Option<PathBuf> {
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
struct BrowserMovie {
    movie: crate::engine::avi::AviMovie,
    texture: u32,
    audio: *mut c_void,
    start: Instant,
    decoded: isize,
}

#[cfg(target_os = "emscripten")]
impl BrowserMovie {
    fn open(filename: &str) -> Result<Self, String> {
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

    fn frame(&mut self, window: &Sdl3Window) -> Result<bool, String> {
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
    fn drop(&mut self) {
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
        window: Sdl3Window,
        engine: EngineFrameState,
        loop_state: MainLoopState,
        last: Instant,
        movie: Option<BrowserMovie>,
        next_movie: usize,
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

#[cfg(test)]
mod tests {
    #[test]
    fn demo_sound_paths_stay_under_sounds_directory() {
        assert_eq!(super::demo_sound_path("Sounds\\Weapon\\shot.wav").as_deref(), Some("Weapon/shot.wav"));
        assert_eq!(super::demo_sound_path("weapon/shot").as_deref(), Some("weapon/shot.wav"));
        for path in ["../secret.wav", "/tmp/file.wav", "x/../../file.wav", "C:\\file.wav", "x.ogg"] {
            assert!(super::demo_sound_path(path).is_none(), "{path}");
        }
    }

    #[test]
    fn supplied_demo_sound_resolves_to_decodable_asset_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let sounds = std::path::Path::new(&data).join("Sounds");
        let mut player = crate::engine::demo::DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let mut found = false;
        for _ in 0..300 {
            let (events, done) = player.advance(1.0).unwrap();
            for event in events {
                if let crate::engine::demo::PlaybackEvent::Sound { name, .. } = event {
                    if let Some(path) = super::demo_sound_path(&name) {
                        if super::SfxPlayer::load_wav(&sounds, &path).is_some() { found = true; break; }
                    }
                }
            }
            if found || done { break; }
        }
        assert!(found, "recorded sound must resolve to a decodable asset");
    }
    #[test]
    fn bot_voice_selection_uses_original_model_groups_and_thresholds() {
        use super::super::map_view::BotVoice;
        for (model, expected) in [(b"LR300".as_slice(), "lr300"), (b"rd_600m", "lr300"),
            (b"kc_301f", "lr300"), (b"fatman", "ron"), (b"rock_ray", "baster"),
            (b"paul", "baster"), (b"cat", "cat"), (b"../bad", "default")] {
            assert_eq!(super::player_voice_directory(model), expected);
        }
        for (value, file) in [(24, "pain25.wav"), (25, "pain50.wav"),
            (49, "pain50.wav"), (50, "pain75.wav"), (74, "pain75.wav"), (75, "pain100.wav"),
            (76, "pain100.wav")] {
            assert_eq!(super::bot_voice_filename(BotVoice::Pain(value)), file);
        }
        assert_eq!(super::bot_voice_filename(BotVoice::Death), "death1.wav");
    }

    #[test]
    fn spatial_pan_and_attenuation_match_og_formula() {
        let mut sfx = super::SfxPlayer::new(None, 1.0);
        sfx.set_listener([0.0, 0.0, 0.0], 0.0);
        // Dead ahead (+Y): equal left/right, attenuated by dist/1000.
        let (l, r) = sfx.spatial_gains([0.0, 500.0, 0.0], 1000.0);
        assert!((l - 0.5).abs() < 1e-5 && (r - 0.5).abs() < 1e-5, "ahead: l={l} r={r}");
        // Directly to the right (+X): left=0, right=atten.
        let (l, r) = sfx.spatial_gains([500.0, 0.0, 0.0], 1000.0);
        assert!(l.abs() < 1e-5 && (r - 0.5).abs() < 1e-5, "right: l={l} r={r}");
        // Directly to the left (-X): left=atten, right=0.
        let (l, r) = sfx.spatial_gains([-500.0, 0.0, 0.0], 1000.0);
        assert!((l - 0.5).abs() < 1e-5 && r.abs() < 1e-5, "left: l={l} r={r}");
        // Beyond clip distance (1000.0): silent.
        let (l, r) = sfx.spatial_gains([1000.0, 0.0, 0.0], 1000.0);
        assert!(l == 0.0 && r == 0.0);
        // Mono S16 sample 1000 panned (0.25, 0.75) -> stereo (250, 750).
        let mono = 1000i16.to_le_bytes();
        let stereo = super::SfxPlayer::pan_pcm_to_stereo(&mono, 1, 0.25, 0.75);
        assert_eq!(stereo.len(), 4);
        assert_eq!(i16::from_le_bytes([stereo[0], stereo[1]]), 250);
        assert_eq!(i16::from_le_bytes([stereo[2], stereo[3]]), 750);
    }

    #[test]
    fn newly_wired_sound_helpers_and_assets_are_valid() {
        assert_eq!(super::player_pain_filename(10), "pain25.wav");
        assert_eq!(super::player_pain_filename(40), "pain50.wav");
        assert_eq!(super::player_pain_filename(60), "pain75.wav");
        assert_eq!(super::player_pain_filename(90), "pain100.wav");
        assert_eq!(super::normalize_player_model_name(Some(b"players/fatman")), b"fatman");
        assert_eq!(super::normalize_player_model_name(Some(b"Players\\lr300.smd")), b"lr300");
        assert_eq!(super::normalize_player_model_name(None), b"baster");
        let skins = super::parse_skins_ini(b"[TotalSkins]\nNum=2\n[Skin0]\nModel=players/baster\nColor=0\n[Skin1]\nModel=players/lr300\nColor=2\n");
        assert_eq!(skins.len(), 2);
        assert_eq!(skins[1].model, b"lr300");
        assert_eq!(skins[1].color, 2);
        if let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") {
            let sounds = std::path::Path::new(&data).join("Sounds");
            for path in [
                "misc/glass_1.wav",
                "misc/glass_2.wav",
                "misc/gib_sound.wav",
                "misc/gib_sound_2.wav",
                "weapon/brass.wav",
                "misc/spawn.wav",
                "coment/fight.wav",
                "coment/start.wav",
                "coment/gamebegin.wav",
                "player/water_in.wav",
                "player/water_out.wav",
                "player/player_underwater.wav",
                "player/stepwade.wav",
                "player/beton_jump.wav",
                "player/beton_run_1_l.wav",
                "player/beton_run_1_r.wav",
                "player/metal_jump.wav",
                "player/metal_run_1_l.wav",
                "player/metal_run_1_r.wav",
                "player/wood_jump.wav",
                "player/wood_run_1_l.wav",
                "player/wood_run_1_r.wav",
                "player/sand_jump.wav",
                "player/sand_run_1_l.wav",
                "player/sand_run_1_r.wav",
                "player/mud_jump.wav",
                "player/mud_run_1_l.wav",
                "player/mud_run_1_r.wav",
                "player/baster/pain_1.wav",
                "player/baster/pain_2.wav",
                "player/baster/gurp1.wav",
                "player/baster/gurp2.wav",
                "player/baster/drown.wav",
                "player/baster/death2.wav",
                "player/baster/death3.wav",
                "player/stepladder.wav",
                "player/stepwade.wav",
                "weapon/mg/mg_1.wav",
                "weapon/mg/mg_2.wav",
                "weapon/gl/Hgrenb1a.wav",
                "weapon/gl/Hgrenb2a.wav",
                "weapon/gl/expl.wav",
                "weapon/gl/expl_1.wav",
                "weapon/rl/rl_expl_1.wav",
                "weapon/rl/rl_expl_2.wav",
                "weapon/rl/rl_4_1.wav",
                "weapon/rl/rl_6_1.wav",
                "weapon/rl/fly.wav",
                "weapon/supersonic/fly1.wav",
                "weapon/hyperblaster/expl.wav",
                "weapon/hyperblaster/expl_2.wav",
                "ambient/dsthund1.wav",
                "ambient/dsthund2.wav",
                "ambient/dsthund3.wav",
                "items/fatality.wav",
                "items/protector.wav",
                "items/boomer.wav",
                "items/poweruprespawn.wav",
                "items/poweruprespawn1.wav",
                "coment/blueret.wav",
                "coment/redret.wav",
                "weapon/ricochet1.wav",
                "weapon/ricochet2.wav",
                "elevator/big_start.wav",
                "elevator/big_go.wav",
                "elevator/big_end.wav",
                "elevator/slow_platf_start.wav",
                "elevator/slow_platf_go.wav",
                "elevator/slow_platf_end.wav",
            ] {
                assert!(
                    !super::SfxPlayer::load_wav(&sounds, path).unwrap_or_else(|| panic!("missing {path}")).pcm.is_empty(),
                    "{path}"
                );
            }
            for weapon_idx in 0..9 {
                for path in super::weapon_fire_sound_candidates(weapon_idx) {
                    assert!(
                        !super::SfxPlayer::load_wav(&sounds, path).unwrap_or_else(|| panic!("missing {path}")).pcm.is_empty(),
                        "weapon {weapon_idx}: {path}"
                    );
                }
            }
        }
    }

    #[test]
    fn bot_shot_attenuation_is_bounded_and_distance_based() {
        let listener = [0.0; 3];
        assert_eq!(super::bot_shot_gain([0.0; 3], listener), 1.0);
        assert_eq!(super::bot_shot_gain([128.0, 0.0, 0.0], listener), 1.0);
        assert_eq!(super::bot_shot_gain([1088.0, 0.0, 0.0], listener), 0.5);
        assert_eq!(super::bot_shot_gain([2048.0, 0.0, 0.0], listener), 0.0);
        assert_eq!(super::bot_shot_gain([f32::NAN, 0.0, 0.0], listener), 0.0);
        if let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") {
            let sounds = std::path::Path::new(&data).join("Sounds");
            let wav = super::SfxPlayer::load_wav(&sounds, "weapon/pistol/shot_2.wav").unwrap();
            assert!(!wav.pcm.is_empty());
            for path in ["player/lr300/pain25.wav", "player/lr300/pain50.wav",
                "player/lr300/pain75.wav", "player/lr300/pain100.wav", "player/lr300/death1.wav",
                "player/default/pain25.wav", "player/default/death1.wav"] {
                assert!(!super::SfxPlayer::load_wav(&sounds, path).unwrap().pcm.is_empty(), "{path}");
            }
        }
    }

    #[test]
    fn mouse_controls_round_trip_and_transform_both_axes() {
        let settings = super::ControlsSettings { sensitivity: 200, invert_y: true, capture_mouse: false, ..Default::default() };
        let loaded = super::ControlsSettings::parse(settings.serialize().as_bytes());
        assert_eq!((loaded.sensitivity, loaded.invert_y, loaded.capture_mouse), (200, true, false));
        let (yaw, pitch) = loaded.look(0.0, 0.0, 10.0, 10.0);
        assert!((yaw + 4.4).abs() < 0.0001);
        assert!((pitch - 4.4).abs() < 0.0001);
        assert_eq!(loaded.look(0.0, 88.0, 0.0, 100.0).1, 89.0);
        let defaults = super::ControlsSettings::parse(b"[Controls]\nSensitivity=0\nInvertY=2\nCaptureMouse=no\n");
        assert_eq!((defaults.sensitivity, defaults.invert_y, defaults.capture_mouse), (100, false, true));
    }

    #[test]
    fn movement_bindings_swap_conflicts_and_reject_invalid_saved_layouts() {
        let mut settings = super::ControlsSettings::default();
        settings.rebind(0, super::SDLK_S);
        assert_eq!(settings.keys[0], super::SDLK_S);
        assert_eq!(settings.keys[1], super::SDLK_W);
        settings.rebind(4, b'q' as u32);
        let restored = super::ControlsSettings::parse(settings.serialize().as_bytes());
        assert_eq!(restored.keys, settings.keys);
        let duplicate = super::ControlsSettings::parse(b"[Controls]\nForward=115\n");
        assert_eq!(duplicate.keys, super::DEFAULT_BINDINGS);
        assert!(!super::bindable_key(super::SDLK_ESCAPE));
        assert!(!super::bindable_key(super::SDLK_TAB));
        assert!(!super::bindable_key(b'1' as u32));
        assert!(super::bindable_key(super::SDLK_SPACE));
    }

    #[test]
    fn audio_settings_validate_values_and_mute_without_losing_volumes() {
        let defaults = super::AudioSettings { music: 75, effects: 65, muted: false, sound_3d: true, reverse_stereo: false, cd_audio: true };
        let settings = super::AudioSettings::parse(b"[Audio]\nMusic=20\nEffects=90\nMute=1\n", defaults);
        assert_eq!((settings.music, settings.effects, settings.muted), (20, 90, true));
        assert_eq!(settings.effective(settings.music), 0.0);
        let restored = super::AudioSettings::parse(settings.serialize().as_bytes(), defaults);
        assert_eq!((restored.music, restored.effects, restored.muted), (20, 90, true));
        let invalid = super::AudioSettings::parse(b"[Audio]\nMusic=101\nEffects=-1\nMute=maybe\n", defaults);
        assert_eq!((invalid.music, invalid.effects, invalid.muted), (75, 65, false));
        assert!((invalid.effective(invalid.effects) - 0.65).abs() < 0.001);
    }

    #[test]
    fn sound_rows_match_controls_and_exclude_gaps() {
        for row in 0..3 {
            let y = 60.0 + row as f32 * 28.0;
            assert_eq!(super::audio_row(12.0, y), Some((row, false)));
            assert_eq!(super::audio_row(248.0, y + 24.0), Some((row, true)));
            assert_eq!(super::audio_row(20.0, y + 26.0), None);
        }
        assert_eq!(super::audio_row(20.0, 144.0), None);
        assert_eq!(super::audio_row(11.0, 60.0), None);
    }

    #[test]
    fn display_rows_match_visible_controls_and_exclude_gaps() {
        for row in 0..7 {
            let y = 32.0 + row as f32 * 28.0;
            assert_eq!(super::display_row(12.0, y), Some((row, false)));
            assert_eq!(super::display_row(248.0, y + 24.0), Some((row, true)));
            assert_eq!(super::display_row(20.0, y + 26.0), None);
        }
        assert_eq!(super::display_row(11.0, 32.0), None);
        assert_eq!(super::display_row(249.0, 32.0), None);
        assert_eq!(super::display_row(20.0, 228.0), None);
    }

    #[test]
    fn display_settings_round_trip_and_reject_invalid_values() {
        let settings = super::DisplaySettings {
            vsync: false, linear_filter: false, lightmaps: false, fov: 110, brightness: 130,
        };
        let restored = super::DisplaySettings::parse(settings.serialize().as_bytes());
        assert!(!restored.vsync);
        assert!(!restored.linear_filter);
        assert!(!restored.lightmaps);
        assert_eq!(restored.fov, 110);
        assert_eq!(restored.brightness, 130);
        let invalid = super::DisplaySettings::parse(b"[Display]\nVSync=2\nLinearFilter=no\nFOV=900\nBrightness=-1\n");
        assert!(invalid.vsync);
        assert!(invalid.linear_filter);
        assert_eq!(invalid.fov, 75);
        assert_eq!(invalid.brightness, 100);
    }

    #[test]
    fn display_settings_are_written_to_the_requested_file() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("shine-display-{}-{unique}", std::process::id()));
        let path = dir.join("display.ini");
        let settings = super::DisplaySettings { brightness: 70, ..Default::default() };
        super::save_display_settings(&path, settings).unwrap();
        let restored = super::DisplaySettings::parse(&std::fs::read(&path).unwrap());
        assert_eq!(restored.brightness, 70);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn shine_ini_loads_advanced_graphics_and_game_options_with_og_polarities() {
        let ini = br#"
[Render]
SkyFlat = 1.000000
SunFlares = 1.000000
Coronas = 0.000000
UseBumpmap = 0.000000
NoPortals = 1.000000
nolightstyles = 1.000000
texprocedures = 1.000000
NoFog = 0.000000
DetailTextures = 0.000000
DynamicLights = 1.000000
nolightcalc = 1.000000
CompressTextures = 0.000000
Shadows = 0.000000
SimpleMipmaps = 0.000000
texresolution = 1.000000
CurveSubdivisions = 4.000000
FogNoTess = 1.000000
SkyQuality = 0.000000
Texture_Filter_Anisotropic = 0.000000
NoParticles = 0.000000
Trees = 0.000000
HWLights = 0.000000
[OpenGL]
texturefilter = GL_LINEAR_MIPMAP_LINEAR
[Direct3D]
usemipmapping = 1
[Screen]
drawfps = 1
[Client]
Identitytarget = 1
AlwaysRun = 1
autoswitch = 0
[ClientGame]
NoMarks = 0
Blood = 1
IconItems = 0
cartridgeCaseTime = 3.500000
Gibs = 1
nosplash = 0
noshadows = 0
smoketrail = 0.000000
[View]
DrawGun = 1
"#;
        let cfg = crate::engine::startup::Config::parse_text_lenient(ini);
        let adv = super::AdvancedGraphicsSettings::from_shine_ini(&cfg);
        assert!(!adv.sky_texture);
        assert!(adv.lens_flares);
        assert!(!adv.coronas);
        assert!(!adv.portals);
        assert!(!adv.light_styles);
        assert!(adv.tex_procedures);
        assert!(adv.show_fog);
        assert!(!adv.detail_textures);
        assert!(adv.dynamic_lights);
        assert!(!adv.model_lighting);
        assert!(adv.mip_mapping);
        assert!(adv.particles);
        assert!(adv.mipmap_quality_high);
        assert!(adv.texture_quality_high);
        assert!(adv.trilinear_filter);
        assert_eq!(adv.world_detail, 1);
        assert!(!adv.fog_quality_high);
        assert!(!adv.sky_quality_high);

        let adv_round = super::AdvancedGraphicsSettings::parse_with_default(adv.serialize().as_bytes(), Default::default());
        assert_eq!(adv_round, adv);

        let go = super::GameOptionsSettings::from_shine_ini(&cfg);
        assert!(go.target_id);
        assert!(go.bullet_marks);
        assert!(go.show_fps);
        assert!(go.always_run);
        assert!(go.show_blood);
        assert!(!go.simple_items);
        assert!(go.show_weapon);
        assert!(go.shell_ejection);
        assert!(go.gibs);
        assert!(go.water_splashes);
        assert!(go.show_shadows);
        assert!(!go.smoke_trails);
        assert!(!go.auto_switch_weapon);

        let go_round = super::GameOptionsSettings::parse_with_default(go.serialize().as_bytes(), Default::default());
        assert_eq!(go_round, go);
    }

    #[test]
    fn player_setup_roundtrips_crosshair_type_and_clamps_range() {
        let cfg = crate::engine::startup::Config::parse_text_lenient(
            b"[Client]\nname = Tester\nmodel = players/fatman\ncolor = 3\ncrosshairetype = 7\n",
        );
        let setup = super::PlayerSetupSettings::from_shine_ini(&cfg);
        assert_eq!(setup.crosshair_type, 7);
        let round = super::PlayerSetupSettings::parse_with_default(setup.serialize().as_bytes(), setup.clone());
        assert_eq!(round.crosshair_type, 7);
        let clamped = super::PlayerSetupSettings::parse_with_default(b"[Client]\ncrosshairetype = 99\n", setup);
        assert_eq!(clamped.crosshair_type, 12);
    }

    #[test]
    fn team_limit_ends_match_without_unlocking_a_tie() {
        use super::MatchResult::*;
        assert_eq!(super::team_match_result(None, 100, 0), None);
        assert_eq!(super::team_match_result(Some(0), 0, 0), None);
        assert_eq!(super::team_match_result(Some(10), 9, 9), None);
        assert_eq!(super::team_match_result(Some(10), 10, 9), Some(Win));
        assert_eq!(super::team_match_result(Some(10), 9, 10), Some(Loss));
        assert_eq!(super::team_match_result(Some(10), 10, 10), Some(Draw));
    }

    #[test]
    fn deathmatch_limit_requires_a_unique_player_lead_to_win() {
        use super::MatchResult::*;
        assert_eq!(super::deathmatch_result(Some(10), 9, [8, 9].into_iter()), None);
        assert_eq!(super::deathmatch_result(Some(10), 10, [8, 9].into_iter()), Some(Win));
        assert_eq!(super::deathmatch_result(Some(10), 9, [10, 4].into_iter()), Some(Loss));
        assert_eq!(super::deathmatch_result(Some(10), 10, [10].into_iter()), Some(Draw));
    }

    #[test]
    fn mission_unlock_paths_are_safe_and_distinct() {
        let dir = std::path::Path::new("/progress");
        assert_eq!(super::mission_unlock_path(dir, b"../x"), dir.join("2e2e2f78.unlocked"));
        assert_ne!(super::mission_unlock_path(dir, b"Mission1"), super::mission_unlock_path(dir, b"Mission2"));
    }
    #[test]
    fn mission_limits_parse_inline_and_multiline_profiles() {
        let limits = super::parse_mission_limits(b".Profile 'One'\n(\n Vars (FragLimit = 10)\n)\n.Task 'One'\n{}\n.Profile 'Two'\n(\n Vars\n (\n CaptureLimit = 5\n )\n)\n");
        assert_eq!(limits, vec![(b"One".to_vec(), Some(10), None), (b"Two".to_vec(), None, Some(5))]);
    }
    #[test]
    fn preview_standings_sort_stably_and_reserve_overflow_row() {
        assert_eq!(super::preview_standings(&[(2, 4), (5, 2), (5, 1), (5, 1)]), [2, 3, 1, 0]);
        assert_eq!(super::visible_standings(4, 4), (4, 0));
        assert_eq!(super::visible_standings(5, 4), (3, 2));
        assert_eq!(super::visible_standings(5, 1), (0, 5));
        assert_eq!(super::visible_standings(5, 0), (0, 5));
    }
    #[test]
    fn preview_scores_distinguish_team_kills_and_unknown_teams() {
        assert_eq!(super::player_frag_delta(true, Some(b"1")), -1);
        assert_eq!(super::player_frag_delta(true, Some(b"2")), 1);
        assert_eq!(super::player_frag_delta(false, Some(b"1")), 1);
        assert_eq!(super::preview_team_scores(2, &[(Some(b"1"), 3), (Some(b"2"), 4), (None, 99)]), (5, 4));
    }
    #[test]
    fn viewport_tracks_top_left_and_pixel_scaling() {
        assert_eq!(super::game_viewport((800, 600), (1920, 1080), (1920, 1080)), (0, 480, 800, 600));
        assert_eq!(super::game_viewport((800, 600), (1920, 1080), (3840, 2160)), (0, 960, 1600, 1200));
        assert_eq!(super::game_viewport((800, 600), (800, 600), (800, 600)), (0, 0, 800, 600));
    }

    #[test]
    fn mission_unlock_marker_is_persistent_and_idempotent() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("shine-unlock-{}-{unique}", std::process::id()));
        super::persist_mission_unlock(&dir, b"Mission2").unwrap();
        super::persist_mission_unlock(&dir, b"Mission2").unwrap();
        assert!(super::mission_unlock_path(&dir, b"Mission2").is_file());
        assert!(!super::mission_unlock_path(&dir, b"Mission3").exists());
        std::fs::remove_file(super::mission_unlock_path(&dir, b"Mission2")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn shipped_mission_rosters_parse() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let missions = super::parse_single_missions(Some(&std::path::Path::new(&dir).join("Scripts")));
        assert!(!missions.is_empty());
        assert_eq!(missions[0].score_limit, Some(10));
        assert_eq!(missions[3].score_limit, Some(5));
        assert_eq!(missions[5].score_limit, Some(5));
        for mission in missions {
            assert_eq!(super::mission_bot_roster(&mission, 3), super::mission_bot_roster(&mission, 2));
            for entry in mission.bots.iter().flatten() {
                assert!(crate::engine::bot_logic::BotRosterEntry::parse(entry).is_some(),
                    "invalid roster entry: {:?}", String::from_utf8_lossy(entry));
            }
        }
    }

    use super::*;

    #[test]
    fn shipped_default_door_sounds_are_loadable() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        for path in ["elevator/fast_platf_start.wav", "elevator/fast_platf_go.wav", "elevator/fast_platf_end.wav"] {
            let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), path)
                .expect("default door sound");
            assert!(wav.freq > 0 && wav.channels > 0 && !wav.pcm.is_empty());
        }
    }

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

    #[test]
    fn wrap_text_lines_preserves_cp1250_bytes_verbatim() {
        // "Souboj začal. Úkolem mise je zabít nepřítele" in Windows-1250
        let cp1250 = b"Souboj za\xe8al. \xdakolem mise je zab\xedt nep\xf8\xedtele";
        let lines = wrap_text_lines(cp1250, 20);
        assert_eq!(
            lines,
            vec![
                b"Souboj za\xe8al. \xdakolem".to_vec(),
                b"mise je zab\xedt".to_vec(),
                b"nep\xf8\xedtele".to_vec(),
            ]
        );
    }

    #[test]
    fn menu_music_player_clamps_volume_and_respects_disabled_flag() {
        let cfg = Config::parse_text(b"[Sound]\ncdvolume = 0.75\nNoSound = 0\n").unwrap();
        let vol = parse_ini_f32(&cfg, b"Sound", b"cdvolume", 1.0);
        assert!((vol - 0.75).abs() < 1e-6);

        let mut disabled = MenuMusicPlayer::new(Some(PathBuf::from("Data/Music")), false, 2.5);
        assert!((disabled.volume - 1.0).abs() < 1e-6);
        disabled.play(2, true);
        assert_eq!(disabled.current_track, None);
        assert!(disabled.pending_decode.is_none());

        let mut player = MenuMusicPlayer::new(Some(PathBuf::from("Data/Music")), true, -0.5);
        assert_eq!(player.volume, 0.0);
        player.play(1, true); // track 1 is data track, not audio
        assert_eq!(player.current_track, None);
        player.set_volume(0.4);
        assert!((player.volume - 0.4).abs() < 1e-6);
    }
}
