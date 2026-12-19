//! Cross-platform SDL3 + OpenGL frontend.

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows", target_os = "emscripten"))]
pub mod map_view;
pub mod sdl3_window;
