#[cfg(target_os = "emscripten")]
fn main() {
    println!("ShineWeb {} ({})", env!("CARGO_PKG_VERSION"), env!("SHINE_GIT_VERSION"));
    if std::env::args().any(|arg| arg == "--legacy") {
        shine_launcher::set_legacy_mode(true);
        println!("ShineWeb: legacy OG parity mode enabled");
    }
    if let Err(error) = shine_launcher::frontend::sdl3_window::run_browser_window() {
        eprintln!("Shine browser startup failed: {error}");
    }
}

#[cfg(not(target_os = "emscripten"))]
fn main() {
    eprintln!("ShineWeb requires the wasm32-unknown-emscripten target");
}
