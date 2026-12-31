use std::ffi::{c_char, c_int, c_void, CStr};
use crate::engine::runtime::{InputEventQueue, MainLoopState, QueuedInputEvent};

pub(super) const SDL_INIT_AUDIO: u32 = 0x0000_0010;
pub(super) const SDL_INIT_VIDEO: u32 = 0x0000_0020;
pub(super) const SDL_AUDIO_S16: u32 = 0x8010;
pub(super) const SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK: u32 = 0xFFFF_FFFF;
pub(super) const SDL_WINDOW_FULLSCREEN: u64 = 0x0000_0000_0000_0001;
pub(super) const SDL_WINDOW_OPENGL: u64 = 0x0000_0000_0000_0002;

#[allow(dead_code)]
pub(super) const SDL_GL_ALPHA_SIZE: c_int = 3;
pub(super) const SDL_GL_DOUBLEBUFFER: c_int = 5;
pub(super) const SDL_GL_DEPTH_SIZE: c_int = 6;
pub(super) const SDL_GL_STENCIL_SIZE: c_int = 7;
pub(super) const SDL_GL_CONTEXT_MAJOR_VERSION: c_int = 17;
pub(super) const SDL_GL_CONTEXT_MINOR_VERSION: c_int = 18;
pub(super) const SDL_GL_CONTEXT_PROFILE_MASK: c_int = 20;
pub(super) const SDL_GL_CONTEXT_PROFILE_CORE: c_int = 0x0001;
#[allow(dead_code)]
pub(super) const SDL_GL_CONTEXT_PROFILE_COMPATIBILITY: c_int = 0x0002;
#[allow(dead_code)]
pub(super) const SDL_GL_CONTEXT_PROFILE_ES: c_int = 0x0004;

pub(super) const SDL_EVENT_QUIT: u32 = 0x100;
pub(super) const SDL_EVENT_DISPLAY_DESKTOP_MODE_CHANGED: u32 = 0x155;
pub(super) const SDL_EVENT_WINDOW_RESIZED: u32 = 0x206;
pub(super) const SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED: u32 = 0x207;
pub(super) const SDL_EVENT_WINDOW_DISPLAY_CHANGED: u32 = 0x214;
pub(super) const SDL_WINDOW_RESIZABLE: u64 = 0x20;
pub(super) const SDL_WINDOW_MAXIMIZED: u64 = 0x80;
pub(super) const SDL_WINDOW_HIGH_PIXEL_DENSITY: u64 = 0x2000;
pub(super) const SDL_EVENT_WINDOW_MINIMIZED: u32 = 0x20a;
pub(super) const SDL_EVENT_WINDOW_RESTORED: u32 = 0x20c;
pub(super) const SDL_EVENT_WINDOW_FOCUS_GAINED: u32 = 0x20f;
pub(super) const SDL_EVENT_WINDOW_FOCUS_LOST: u32 = 0x210;
pub(super) const SDL_EVENT_WINDOW_CLOSE_REQUESTED: u32 = 0x211;
pub(super) const SDL_EVENT_KEY_DOWN: u32 = 0x300;
pub(super) const SDL_EVENT_KEY_UP: u32 = 0x301;
pub(super) const SDL_EVENT_MOUSE_MOTION: u32 = 0x400;
pub(super) const SDL_EVENT_MOUSE_BUTTON_DOWN: u32 = 0x401;
pub(super) const SDL_EVENT_MOUSE_BUTTON_UP: u32 = 0x402;
pub(super) const SDL_EVENT_MOUSE_WHEEL: u32 = 0x403;

pub(super) const SDLK_BACKSPACE: u32 = 0x08;
pub(super) const SDLK_RETURN: u32 = 0x0d;
pub(super) const SDLK_TAB: u32 = 0x09;
pub(super) const SDLK_ESCAPE: u32 = 0x1b;
pub(super) const SDLK_SPACE: u32 = 0x20;
pub(super) const SDLK_GRAVE: u32 = 0x60;
pub(super) const SDLK_DELETE: u32 = 0x7f;
pub(super) const SDLK_A: u32 = b'a' as u32;
pub(super) const SDLK_C: u32 = b'c' as u32;
pub(super) const SDLK_D: u32 = b'd' as u32;
pub(super) const SDLK_G: u32 = b'g' as u32;
pub(super) const SDLK_S: u32 = b's' as u32;
pub(super) const SDLK_V: u32 = b'v' as u32;
pub(super) const SDLK_W: u32 = b'w' as u32;
pub(super) const SDLK_X: u32 = b'x' as u32;
pub(super) const SDLK_F1: u32 = 0x4000_003a;
pub(super) const SDLK_F3: u32 = 0x4000_003c;
pub(super) const SDLK_F6: u32 = 0x4000_003f;
pub(super) const SDLK_INSERT: u32 = 0x4000_0049;
pub(super) const SDLK_HOME: u32 = 0x4000_004a;
pub(super) const SDLK_PAGEUP: u32 = 0x4000_004b;
pub(super) const SDLK_END: u32 = 0x4000_004d;
pub(super) const SDLK_PAGEDOWN: u32 = 0x4000_004e;
pub(super) const SDLK_RIGHT: u32 = 0x4000_004f;
pub(super) const SDLK_LEFT: u32 = 0x4000_0050;
pub(super) const SDLK_DOWN: u32 = 0x4000_0051;
pub(super) const SDLK_UP: u32 = 0x4000_0052;
pub(super) const SDLK_LCTRL: u32 = 0x4000_00e0;
pub(super) const SDLK_LSHIFT: u32 = 0x4000_00e1;
pub(super) const SDLK_RCTRL: u32 = 0x4000_00e4;
pub(super) const SDLK_RSHIFT: u32 = 0x4000_00e5;
pub(super) const SDL_KMOD_SHIFT: u16 = 0x0003;
pub(super) const SDL_KMOD_CTRL: u16 = 0x00c0;
pub(super) const SDL_KMOD_GUI: u16 = 0x0c00;
pub(super) use crate::frontend::gl_backend::*;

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
pub(super) struct SdlDisplayMode {
    pub(super) display_id: u32,
    pub(super) format: u32,
    pub(super) w: c_int,
    pub(super) h: c_int,
    pub(super) pixel_density: f32,
    pub(super) refresh_rate: f32,
    pub(super) refresh_rate_numerator: c_int,
    pub(super) refresh_rate_denominator: c_int,
    pub(super) internal: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct SdlAudioSpec {
    pub(super) format: u32,
    pub(super) channels: c_int,
    pub(super) freq: c_int,
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "emscripten"))]
#[cfg_attr(any(target_os = "linux", target_os = "macos"), link(name = "SDL3"))]
#[cfg_attr(target_os = "emscripten", link(name = "SDL3", kind = "static"))]
unsafe extern "C" {
    pub(super) fn SDL_Init(flags: u32) -> bool;
    pub(super) fn SDL_Quit();
    pub(super) fn SDL_GetError() -> *const c_char;
    pub(super) fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> bool;
    pub(super) fn SDL_CreateWindow(title: *const c_char, w: c_int, h: c_int, flags: u64) -> *mut c_void;
    pub(super) fn SDL_DestroyWindow(window: *mut c_void);
    pub(super) fn SDL_free(mem: *mut c_void);
    pub(super) fn SDL_GetPrimaryDisplay() -> u32;
    pub(super) fn SDL_GetDisplayForWindow(window: *mut c_void) -> u32;
    pub(super) fn SDL_GetDesktopDisplayMode(display_id: u32) -> *const SdlDisplayMode;
    pub(super) fn SDL_GetFullscreenDisplayModes(display_id: u32, count: *mut c_int) -> *mut *mut SdlDisplayMode;
    pub(super) fn SDL_GetClosestFullscreenDisplayMode(
        display_id: u32,
        w: c_int,
        h: c_int,
        refresh_rate: f32,
        include_high_density_modes: bool,
        closest: *mut SdlDisplayMode,
    ) -> bool;
    pub(super) fn SDL_SetWindowFullscreenMode(window: *mut c_void, mode: *const SdlDisplayMode) -> bool;
    pub(super) fn SDL_SyncWindow(window: *mut c_void) -> bool;
    pub(super) fn SDL_SetWindowFullscreen(window: *mut c_void, fullscreen: bool) -> bool;
    pub(super) fn SDL_SetWindowSize(window: *mut c_void, w: c_int, h: c_int) -> bool;
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn SDL_GetWindowPosition(window: *mut c_void, x: *mut c_int, y: *mut c_int) -> bool;
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn SDL_SetWindowPosition(window: *mut c_void, x: c_int, y: c_int) -> bool;
    pub(super) fn SDL_SetWindowResizable(window: *mut c_void, resizable: bool) -> bool;
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn SDL_MaximizeWindow(window: *mut c_void) -> bool;
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn SDL_RestoreWindow(window: *mut c_void) -> bool;
    pub(super) fn SDL_GetWindowSize(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool;
    pub(super) fn SDL_GetWindowSizeInPixels(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool;
    pub(super) fn SDL_SetWindowRelativeMouseMode(window: *mut c_void, enabled: bool) -> bool;
    pub(super) fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void;
    pub(super) fn SDL_GL_DestroyContext(context: *mut c_void) -> bool;
    pub(super) fn SDL_GL_SetSwapInterval(interval: c_int) -> bool;
    pub(super) fn SDL_GL_SwapWindow(window: *mut c_void) -> bool;
    pub(super) fn SDL_GL_GetProcAddress(proc: *const c_char) -> *mut c_void;
    pub(super) fn SDL_PollEvent(event: *mut RawSdlEvent) -> bool;
    pub(super) fn SDL_OpenAudioDeviceStream(
        devid: u32,
        spec: *const SdlAudioSpec,
        callback: *const c_void,
        userdata: *mut c_void,
    ) -> *mut c_void;
    pub(super) fn SDL_PutAudioStreamData(stream: *mut c_void, buf: *const c_void, len: c_int) -> bool;
    pub(super) fn SDL_GetAudioStreamQueued(stream: *mut c_void) -> c_int;
    pub(super) fn SDL_ClearAudioStream(stream: *mut c_void) -> bool;
    pub(super) fn SDL_SetAudioStreamGain(stream: *mut c_void, gain: f32) -> bool;
    pub(super) fn SDL_PauseAudioStreamDevice(stream: *mut c_void) -> bool;
    pub(super) fn SDL_ResumeAudioStreamDevice(stream: *mut c_void) -> bool;
    pub(super) fn SDL_DestroyAudioStream(stream: *mut c_void);
    pub(super) fn SDL_GetClipboardText() -> *mut c_char;
    pub(super) fn SDL_SetClipboardText(text: *const c_char) -> bool;
    pub(super) fn SDL_HasClipboardText() -> bool;
}

pub(super) const WINDOW_RESOLUTIONS: &[(i32, i32)] = &[
    (640, 480), (800, 600), (1024, 768), (1280, 720),
    (1280, 1024), (1600, 900), (1600, 1200), (1920, 1080),
    (2560, 1440), (3840, 2160),
];

fn gcd_i32(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.abs().max(1)
}

/// Formats a resolution's display aspect ratio using common marketing aliases
/// (e.g. `2560x1600` -> `16:10`, `1366x768` -> `16:9`, `3440x1440` -> `21:9`).
pub(super) fn format_aspect_ratio(width: i32, height: i32) -> String {
    if width <= 0 || height <= 0 {
        return String::from("?");
    }
    let g = gcd_i32(width, height);
    let rw = width / g;
    let rh = height / g;
    let ratio = width as f64 / height as f64;
    if (rw, rh) == (8, 5) || (ratio - 1.6).abs() < 0.015 {
        return String::from("16:10");
    }
    if (rw, rh) == (16, 9) || (ratio - 16.0 / 9.0).abs() < 0.02 {
        return String::from("16:9");
    }
    if (rw, rh) == (4, 3) || (ratio - 4.0 / 3.0).abs() < 0.015 {
        return String::from("4:3");
    }
    if (rw, rh) == (5, 4) || (ratio - 1.25).abs() < 0.015 {
        return String::from("5:4");
    }
    if (ratio - 21.0 / 9.0).abs() < 0.07 {
        return String::from("21:9");
    }
    if (rw, rh) == (32, 9) || (ratio - 32.0 / 9.0).abs() < 0.05 {
        return String::from("32:9");
    }
    if (rw, rh) == (3, 2) || (ratio - 1.5).abs() < 0.015 {
        return String::from("3:2");
    }
    format!("{rw}:{rh}")
}

pub(super) fn dedup_and_sort_resolutions(mut modes: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    modes.retain(|&(w, h)| w >= 512 && h >= 384);
    modes.sort_by_key(|&(w, h)| (i64::from(w) * i64::from(h), w, h));
    modes.dedup();
    modes
}

pub(super) unsafe fn query_desktop_resolution(window: *mut c_void) -> Option<(i32, i32)> {
    unsafe {
        let mut display = if !window.is_null() { SDL_GetDisplayForWindow(window) } else { 0 };
        if display == 0 {
            display = SDL_GetPrimaryDisplay();
        }
        if display != 0 {
            let desktop = SDL_GetDesktopDisplayMode(display);
            if !desktop.is_null() && (*desktop).w >= 512 && (*desktop).h >= 384 {
                return Some(((*desktop).w, (*desktop).h));
            }
        }
        None
    }
}

pub(super) fn merge_with_standard_resolutions(mut modes: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    let max_mode = modes
        .iter()
        .copied()
        .max_by_key(|&(w, h)| i64::from(w) * i64::from(h));
    if let Some((mw, mh)) = max_mode {
        for &(sw, sh) in WINDOW_RESOLUTIONS {
            if sw <= mw && sh <= mh {
                modes.push((sw, sh));
            }
        }
    }
    let sorted = dedup_and_sort_resolutions(modes);
    if sorted.is_empty() {
        WINDOW_RESOLUTIONS.to_vec()
    } else {
        sorted
    }
}

pub(super) unsafe fn query_available_resolutions(window: *mut c_void) -> Vec<(i32, i32)> {
    unsafe {
        let mut display = if !window.is_null() { SDL_GetDisplayForWindow(window) } else { 0 };
        if display == 0 {
            display = SDL_GetPrimaryDisplay();
        }
        let mut collected = Vec::new();
        if display != 0 {
            let mut count: c_int = 0;
            let list = SDL_GetFullscreenDisplayModes(display, &mut count);
            if !list.is_null() {
                for i in 0..(count.max(0) as usize) {
                    let mode = *list.add(i);
                    if !mode.is_null() {
                        collected.push(((*mode).w, (*mode).h));
                    }
                }
                SDL_free(list.cast());
            }
            let desktop = SDL_GetDesktopDisplayMode(display);
            if !desktop.is_null() {
                collected.push(((*desktop).w, (*desktop).h));
            }
        }
        let mut choices = merge_with_standard_resolutions(collected);
        choices.insert(0, (0, 0)); // Auto is a preference, never an SDL display mode.
        choices
    }
}

pub(super) unsafe fn apply_fullscreen_display_mode(window: *mut c_void, width: i32, height: i32) {
    unsafe {
        let mut display = SDL_GetDisplayForWindow(window);
        if display == 0 {
            display = SDL_GetPrimaryDisplay();
        }
        let mut matched = false;
        let mut closest = std::mem::zeroed::<SdlDisplayMode>();
        if display != 0
            && SDL_GetClosestFullscreenDisplayMode(display, width, height, 0.0, true, &mut closest)
            && closest.w == width
            && closest.h == height
        {
            matched = SDL_SetWindowFullscreenMode(window, &closest);
        }
        if !matched {
            // Fall back to borderless desktop fullscreen and let game_viewport stretch to fill.
            let _ = SDL_SetWindowFullscreenMode(window, std::ptr::null());
        }
        let _ = SDL_SyncWindow(window);
    }
}

#[cfg(test)]
pub(super) fn next_window_resolution(width: i32, height: i32, forward: bool) -> (i32, i32) {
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
pub(super) fn merge_with_standard_resolutions_fills_smaller_common_modes() {
    let merged = merge_with_standard_resolutions(vec![(1280, 1024)]);
    assert_eq!(merged, vec![
        (640, 480),
        (800, 600),
        (1024, 768),
        (1280, 720),
        (1280, 1024),
    ]);
    assert_eq!(merge_with_standard_resolutions(Vec::new()), WINDOW_RESOLUTIONS.to_vec());
}

#[cfg(test)]
#[test]
pub(super) fn dedup_and_sort_resolutions_orders_ascending_and_filters_tiny() {
    let res = dedup_and_sort_resolutions(vec![
        (2560, 1600), (320, 240), (1920, 1080), (2560, 1600), (640, 480), (1280, 720),
    ]);
    assert_eq!(res, vec![(640, 480), (1280, 720), (1920, 1080), (2560, 1600)]);
    assert_eq!(res.last().copied(), Some((2560, 1600)));
}

#[cfg(test)]
#[test]
pub(super) fn window_resolution_selection_wraps_and_handles_custom_sizes() {
    assert_eq!(next_window_resolution(640, 480, true), (800, 600));
    assert_eq!(next_window_resolution(640, 480, false), (3840, 2160));
    assert_eq!(next_window_resolution(3840, 2160, true), (640, 480));
    assert_eq!(next_window_resolution(1234, 567, true), (640, 480));
    assert_eq!(next_window_resolution(1234, 567, false), (3840, 2160));
}

#[cfg(target_os = "windows")]
pub(super) mod win_sdl3 {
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
        pub free: unsafe extern "C" fn(*mut c_void),
        pub get_primary_display: unsafe extern "C" fn() -> u32,
        pub get_display_for_window: unsafe extern "C" fn(*mut c_void) -> u32,
        pub get_desktop_display_mode: unsafe extern "C" fn(u32) -> *const SdlDisplayMode,
        pub get_fullscreen_display_modes: unsafe extern "C" fn(u32, *mut c_int) -> *mut *mut SdlDisplayMode,
        pub get_closest_fullscreen_display_mode: unsafe extern "C" fn(
            u32, c_int, c_int, f32, bool, *mut SdlDisplayMode,
        ) -> bool,
        pub set_window_fullscreen_mode: unsafe extern "C" fn(*mut c_void, *const SdlDisplayMode) -> bool,
        pub sync_window: unsafe extern "C" fn(*mut c_void) -> bool,
        pub set_window_fullscreen: unsafe extern "C" fn(*mut c_void, bool) -> bool,
        pub set_window_size: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> bool,
        pub set_window_resizable: unsafe extern "C" fn(*mut c_void, bool) -> bool,
        pub maximize_window: unsafe extern "C" fn(*mut c_void) -> bool,
        pub restore_window: unsafe extern "C" fn(*mut c_void) -> bool,
        pub get_window_size: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> bool,
        pub get_window_position: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> bool,
        pub set_window_position: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> bool,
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
        pub get_clipboard_text: unsafe extern "C" fn() -> *mut c_char,
        pub set_clipboard_text: unsafe extern "C" fn(*const c_char) -> bool,
        pub has_clipboard_text: unsafe extern "C" fn() -> bool,
    }

    unsafe impl Sync for Sdl3Api {}
    unsafe impl Send for Sdl3Api {}

    static SDL3_API: OnceLock<Result<Sdl3Api, String>> = OnceLock::new();

    pub(super) unsafe fn sym<T: Copy>(dll: *mut c_void, name: &[u8]) -> Result<T, String> {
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
                    free: sym(dll, b"SDL_free\0")?,
                    get_primary_display: sym(dll, b"SDL_GetPrimaryDisplay\0")?,
                    get_display_for_window: sym(dll, b"SDL_GetDisplayForWindow\0")?,
                    get_desktop_display_mode: sym(dll, b"SDL_GetDesktopDisplayMode\0")?,
                    get_fullscreen_display_modes: sym(dll, b"SDL_GetFullscreenDisplayModes\0")?,
                    get_closest_fullscreen_display_mode: sym(dll, b"SDL_GetClosestFullscreenDisplayMode\0")?,
                    set_window_fullscreen_mode: sym(dll, b"SDL_SetWindowFullscreenMode\0")?,
                    sync_window: sym(dll, b"SDL_SyncWindow\0")?,
                    set_window_fullscreen: sym(dll, b"SDL_SetWindowFullscreen\0")?,
                    set_window_size: sym(dll, b"SDL_SetWindowSize\0")?,
                    set_window_resizable: sym(dll, b"SDL_SetWindowResizable\0")?,
                    maximize_window: sym(dll, b"SDL_MaximizeWindow\0")?,
                    restore_window: sym(dll, b"SDL_RestoreWindow\0")?,
                    get_window_size: sym(dll, b"SDL_GetWindowSize\0")?,
                    get_window_position: sym(dll, b"SDL_GetWindowPosition\0")?,
                    set_window_position: sym(dll, b"SDL_SetWindowPosition\0")?,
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
                    get_clipboard_text: sym(dll, b"SDL_GetClipboardText\0")?,
                    set_clipboard_text: sym(dll, b"SDL_SetClipboardText\0")?,
                    has_clipboard_text: sym(dll, b"SDL_HasClipboardText\0")?,
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}

#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_Init(flags: u32) -> bool {
    win_sdl3::api().map(|a| (a.init)(flags)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_Quit() {
    if let Ok(a) = win_sdl3::api() { (a.quit)(); }
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetError() -> *const c_char {
    match win_sdl3::api() {
        Ok(a) => (a.get_error)(),
        Err(_) => b"SDL3.dll not loaded\0".as_ptr().cast(),
    }
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> bool {
    win_sdl3::api().map(|a| (a.gl_set_attribute)(attr, value)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_CreateWindow(title: *const c_char, w: c_int, h: c_int, flags: u64) -> *mut c_void {
    win_sdl3::api().map(|a| (a.create_window)(title, w, h, flags)).unwrap_or(std::ptr::null_mut())
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_DestroyWindow(window: *mut c_void) {
    if let Ok(a) = win_sdl3::api() { (a.destroy_window)(window); }
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_free(mem: *mut c_void) {
    if let Ok(a) = win_sdl3::api() { (a.free)(mem); }
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetPrimaryDisplay() -> u32 {
    win_sdl3::api().map(|a| (a.get_primary_display)()).unwrap_or(0)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetDisplayForWindow(window: *mut c_void) -> u32 {
    win_sdl3::api().map(|a| (a.get_display_for_window)(window)).unwrap_or(0)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetDesktopDisplayMode(display_id: u32) -> *const SdlDisplayMode {
    win_sdl3::api().map(|a| (a.get_desktop_display_mode)(display_id)).unwrap_or(std::ptr::null())
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetFullscreenDisplayModes(display_id: u32, count: *mut c_int) -> *mut *mut SdlDisplayMode {
    win_sdl3::api().map(|a| (a.get_fullscreen_display_modes)(display_id, count)).unwrap_or(std::ptr::null_mut())
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetClosestFullscreenDisplayMode(
    display_id: u32,
    w: c_int,
    h: c_int,
    refresh_rate: f32,
    include_high_density_modes: bool,
    closest: *mut SdlDisplayMode,
) -> bool {
    win_sdl3::api()
        .map(|a| (a.get_closest_fullscreen_display_mode)(display_id, w, h, refresh_rate, include_high_density_modes, closest))
        .unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetWindowFullscreenMode(window: *mut c_void, mode: *const SdlDisplayMode) -> bool {
    win_sdl3::api().map(|a| (a.set_window_fullscreen_mode)(window, mode)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SyncWindow(window: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.sync_window)(window)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetWindowFullscreen(window: *mut c_void, fullscreen: bool) -> bool {
    win_sdl3::api().map(|a| (a.set_window_fullscreen)(window, fullscreen)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetWindowSize(window: *mut c_void, w: c_int, h: c_int) -> bool {
    win_sdl3::api().map(|a| (a.set_window_size)(window, w, h)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetWindowPosition(window: *mut c_void, x: *mut c_int, y: *mut c_int) -> bool {
    win_sdl3::api().map(|a| (a.get_window_position)(window, x, y)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetWindowPosition(window: *mut c_void, x: c_int, y: c_int) -> bool {
    win_sdl3::api().map(|a| (a.set_window_position)(window, x, y)).unwrap_or(false)
}
#[cfg(target_os = "emscripten")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetWindowPosition(_window: *mut c_void, _x: *mut c_int, _y: *mut c_int) -> bool {
    false
}
#[cfg(target_os = "emscripten")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetWindowPosition(_window: *mut c_void, _x: c_int, _y: c_int) -> bool {
    false
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetWindowResizable(window: *mut c_void, enabled: bool) -> bool {
    win_sdl3::api().map(|a| (a.set_window_resizable)(window, enabled)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_MaximizeWindow(window: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.maximize_window)(window)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_RestoreWindow(window: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.restore_window)(window)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetWindowSize(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool {
    win_sdl3::api().map(|a| (a.get_window_size)(window, w, h)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetWindowSizeInPixels(window: *mut c_void, w: *mut c_int, h: *mut c_int) -> bool {
    win_sdl3::api().map(|a| (a.get_window_size_in_pixels)(window, w, h)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetWindowRelativeMouseMode(window: *mut c_void, enabled: bool) -> bool {
    win_sdl3::api().map(|a| (a.set_window_relative_mouse_mode)(window, enabled)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void {
    win_sdl3::api().map(|a| (a.gl_create_context)(window)).unwrap_or(std::ptr::null_mut())
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GL_DestroyContext(context: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.gl_destroy_context)(context)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GL_SetSwapInterval(interval: c_int) -> bool {
    win_sdl3::api().map(|a| (a.gl_set_swap_interval)(interval)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GL_SwapWindow(window: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.gl_swap_window)(window)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_PollEvent(event: *mut RawSdlEvent) -> bool {
    win_sdl3::api().map(|a| (a.poll_event)(event)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_OpenAudioDeviceStream(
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
pub(super) unsafe fn SDL_PutAudioStreamData(stream: *mut c_void, buf: *const c_void, len: c_int) -> bool {
    win_sdl3::api().map(|a| (a.put_audio_stream_data)(stream, buf, len)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetAudioStreamQueued(stream: *mut c_void) -> c_int {
    win_sdl3::api().map(|a| (a.get_audio_stream_queued)(stream)).unwrap_or(0)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_ClearAudioStream(stream: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.clear_audio_stream)(stream)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetAudioStreamGain(stream: *mut c_void, gain: f32) -> bool {
    win_sdl3::api().map(|a| (a.set_audio_stream_gain)(stream, gain)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_PauseAudioStreamDevice(stream: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.pause_audio_stream_device)(stream)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_ResumeAudioStreamDevice(stream: *mut c_void) -> bool {
    win_sdl3::api().map(|a| (a.resume_audio_stream_device)(stream)).unwrap_or(false)
}
#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_DestroyAudioStream(stream: *mut c_void) {
    if let Ok(a) = win_sdl3::api() { (a.destroy_audio_stream)(stream); }
}

#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GL_GetProcAddress(proc_name: *const c_char) -> *mut c_void {
    win_sdl3::api().map(|a| (a.gl_get_proc_address)(proc_name)).unwrap_or(std::ptr::null_mut())
}

#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_GetClipboardText() -> *mut c_char {
    win_sdl3::api().map(|a| (a.get_clipboard_text)()).unwrap_or(std::ptr::null_mut())
}

#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_SetClipboardText(text: *const c_char) -> bool {
    win_sdl3::api().map(|a| (a.set_clipboard_text)(text)).unwrap_or(false)
}

#[cfg(target_os = "windows")]
#[allow(non_snake_case)]
pub(super) unsafe fn SDL_HasClipboardText() -> bool {
    win_sdl3::api().map(|a| (a.has_clipboard_text)()).unwrap_or(false)
}

pub(super) fn get_clipboard_text() -> Option<String> {
    unsafe {
        if !SDL_HasClipboardText() {
            return None;
        }
        let ptr = SDL_GetClipboardText();
        if ptr.is_null() {
            return None;
        }
        let text = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        SDL_free(ptr.cast());
        Some(text)
    }
}

pub(super) fn set_clipboard_text(text: &str) -> bool {
    let cleaned: String = text.chars().filter(|&c| c != '\0').collect();
    let Ok(cstr) = std::ffi::CString::new(cleaned) else {
        return false;
    };
    unsafe { SDL_SetClipboardText(cstr.as_ptr()) }
}



pub(super) fn sdl_error_string() -> String {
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
