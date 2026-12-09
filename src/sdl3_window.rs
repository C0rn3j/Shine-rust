//! Linux SDL3 window, OpenGL context, and event pump for `ShineNative`.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::time::Instant;

use crate::native_startup::{
    EngineFrameState, InputEventQueue, MainLoopState, QueuedInputEvent, run_main_loop,
};
use crate::rendogl::resource::load_named_texture_source;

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
const GL_QUADS: u32 = 0x0007;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_BLEND: u32 = 0x0BE2;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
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
    fn glBlendFunc(sfactor: u32, dfactor: u32);
    fn glMatrixMode(mode: u32);
    fn glLoadIdentity();
    fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    fn glBegin(mode: u32);
    fn glEnd();
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex2f(x: f32, y: f32);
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

struct GlTexture {
    id: u32,
    width: u32,
    height: u32,
}

fn find_textures_dir() -> Option<std::path::PathBuf> {
    for candidate in ["Data/Textures", "../Data/Textures"] {
        let path = Path::new(candidate);
        if path.is_dir() {
            return Some(path.to_path_buf());
        }
    }
    None
}

fn upload_rgba_texture(textures_dir: &Path, name: &[u8]) -> Option<GlTexture> {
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

/// Owned SDL3 window and OpenGL context on Linux.
pub struct Sdl3Window {
    window: *mut c_void,
    gl_context: *mut c_void,
    width: i32,
    height: i32,
    backdrop: Option<GlTexture>,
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
            let backdrop = find_textures_dir().and_then(|dir| {
                upload_rgba_texture(&dir, b"interface2/hired_menu")
                    .or_else(|| upload_rgba_texture(&dir, b"interface2/desklogo"))
                    .or_else(|| upload_rgba_texture(&dir, b"T00/notex"))
            });
            Ok(Self {
                window,
                gl_context,
                width,
                height,
                backdrop,
            })
        }
    }

    pub fn poll_events(
        &self,
        loop_state: &mut MainLoopState,
        input_queue: &mut InputEventQueue,
    ) {
        let mut raw = RawSdlEvent { padding: [0; 128] };
        unsafe {
            while SDL_PollEvent(&mut raw) {
                apply_sdl3_event(&raw, loop_state, input_queue);
            }
        }
    }

    pub fn clear_and_swap(&self) {
        let w = self.width as f32;
        let h = self.height as f32;
        unsafe {
            glClearColor(0.03, 0.04, 0.06, 1.0);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            glOrtho(0.0, f64::from(w), f64::from(h), 0.0, -1.0, 1.0);
            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();

            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

            if let Some(tex) = &self.backdrop {
                let scale = (w / tex.width as f32).min(h / tex.height as f32).min(1.0);
                let draw_w = tex.width as f32 * scale;
                let draw_h = tex.height as f32 * scale;
                let x0 = (w - draw_w) * 0.5;
                let y0 = (h - draw_h) * 0.5;
                let x1 = x0 + draw_w;
                let y1 = y0 + draw_h;

                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, tex.id);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 0.0);
                glVertex2f(x0, y0);
                glTexCoord2f(1.0, 0.0);
                glVertex2f(x1, y0);
                glTexCoord2f(1.0, 1.0);
                glVertex2f(x1, y1);
                glTexCoord2f(0.0, 1.0);
                glVertex2f(x0, y1);
                glEnd();
                glDisable(GL_TEXTURE_2D);
            }

            glDisable(GL_BLEND);
            SDL_GL_SwapWindow(self.window);
        }
    }
}

impl Drop for Sdl3Window {
    fn drop(&mut self) {
        unsafe {
            if let Some(tex) = &self.backdrop {
                glDeleteTextures(1, &tex.id);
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
    let window = Sdl3Window::open(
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
            window.poll_events(st, &mut eng.input_queue);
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
}
