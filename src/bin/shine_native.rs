fn main() {
    println!("ShineNative {} ({})", env!("CARGO_PKG_VERSION"), env!("SHINE_GIT_VERSION"));
    shine_launcher::engine::runtime::run();
}
