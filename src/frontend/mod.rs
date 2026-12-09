//! Cross-platform SDL3 + OpenGL frontend.

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub mod map_view;
pub mod sdl3_window;
