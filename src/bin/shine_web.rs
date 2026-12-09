#[cfg(target_os = "emscripten")]
fn main() {
    if let Err(error) = shine_launcher::frontend::sdl3_window::run_browser_window() {
        eprintln!("Shine browser startup failed: {error}");
    }
}

#[cfg(not(target_os = "emscripten"))]
fn main() {
    eprintln!("ShineWeb requires the wasm32-unknown-emscripten target");
}
