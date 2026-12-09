#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "../win32_bridge/mod.rs"]
mod windows_launcher;

#[cfg(windows)]
fn main() {
    windows_launcher::main();
}

#[cfg(target_os = "linux")]
fn main() {
    shine_launcher::engine::runtime::run();
}

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("The launcher currently supports Windows and experimental Linux builds only");
