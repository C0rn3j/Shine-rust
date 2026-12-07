#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "main.rs"]
mod windows_launcher;

#[cfg(windows)]
fn main() {
    windows_launcher::main();
}

#[cfg(target_os = "linux")]
fn main() {
    eprintln!("Shine: experimental native Linux startup (no game DLLs)");
    match shine_launcher::native_startup::attempt() {
        Err(error) => {
            eprintln!("Shine: {error}");
            std::process::exit(1);
        }
        Ok(()) => {}
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("The launcher currently supports Windows and experimental Linux builds only");
