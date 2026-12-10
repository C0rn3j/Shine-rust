//! Portable engine and renderer library. Windows DLL hooks and ABI shims live in `win32_bridge`.

pub mod engine;
pub mod frontend;
pub mod renderer;
#[path = "win32_bridge/rendogl_abi/mod.rs"]
pub mod rendogl_abi;

// Exercise the architecture-independent x86 byte generator on non-Windows too.
#[cfg(test)]
#[path = "win32_bridge/sound_trace.rs"]
mod sound_trace;
