//! Cross-platform SDL3 + OpenGL frontend.

#[cfg(feature = "frontend")]
pub(crate) mod gl_backend;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows", target_os = "emscripten"))]
pub mod map_view;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows", target_os = "emscripten"))]
pub mod match_sim;
#[cfg(feature = "frontend")]
pub mod sdl3_window;

/// Writes a line to stderr and appends it to `shine-native.log` (except on emscripten).
pub fn log_line(msg: &str) {
    eprintln!("{msg}");
    #[cfg(not(target_os = "emscripten"))]
    {
        use std::io::Write;
        static LOG_FILE: std::sync::OnceLock<std::sync::Mutex<Option<std::fs::File>>> =
            std::sync::OnceLock::new();
        let lock = LOG_FILE.get_or_init(|| {
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("shine-native.log")
                .ok();
            std::sync::Mutex::new(file)
        });
        if let Ok(mut guard) = lock.lock()
            && let Some(file) = guard.as_mut()
        {
            let _ = writeln!(file, "{msg}");
        }
    }
}
