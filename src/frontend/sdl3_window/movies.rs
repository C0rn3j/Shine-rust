//! Video lookup, AVI/WebM movie playback, and native/browser SDL3 main loops.

use std::ffi::c_int;
use std::path::{Path, PathBuf};
use std::time::Instant;
use crate::engine::runtime::{EngineFrameState, MainLoopState, run_main_loop};
use super::*;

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
            let frame_start = Instant::now();
            window.poll_events(st, eng);
            let dt = window.last_frame_time.elapsed().as_secs_f32();
            window.update_demo(dt, eng);
            window.update_music();
            window.clear_and_swap();
            if window.max_fps > 0.0 && window.demo_timedemo.is_none() {
                let target = std::time::Duration::from_secs_f64(1.0 / f64::from(window.max_fps));
                if let Some(remaining) = target.checked_sub(frame_start.elapsed()) {
                    std::thread::sleep(remaining);
                }
            }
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
                if !state.window.intro_played {
                    state.window.intro_played = true;
                    let _ = state.window.persist_config();
                }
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
    let next_movie = if window.intro_played { 2 } else { 0 };
    if next_movie == 2 {
        window.start_menu_music();
    }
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
        next_movie,
    });
    unsafe { emscripten_set_main_loop_arg(frame, Box::into_raw(state).cast(), 0, 0) };
    Ok(())
}
