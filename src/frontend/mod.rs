//! Cross-platform SDL3 + OpenGL frontend.

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub mod sdl3_window;
