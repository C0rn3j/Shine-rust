use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=exports.def");
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=shine.ico");
    let target = env::var("TARGET").unwrap();
    if target != "i686-pc-windows-gnu" {
        // The portable library can be built and tested on the host. The
        // launcher itself remains Windows-only.
        return;
    }
    let exports = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("exports.def");
    let resource = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("icon.o");
    let status = Command::new("i686-w64-mingw32-windres")
        .args(["icon.rc", "-O", "coff", "-o"])
        .arg(&resource)
        .status()
        .expect("failed to run i686-w64-mingw32-windres");
    assert!(status.success(), "windres failed to compile icon.rc");
    println!("cargo:rustc-link-arg={}", exports.display());
    println!("cargo:rustc-link-arg={}", resource.display());
    println!("cargo:rustc-link-arg=-mwindows");
}
