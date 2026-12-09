//! Portable engine behavior. Windows DLL hooks and ABI shims stay in the launcher.

pub mod record;
pub mod input_tokens;
pub mod network;
pub mod gl_extensions;
pub mod music;
pub mod startup;
pub mod native_startup;
pub mod rendogl;
pub mod avi_player;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub mod sdl3_window;
