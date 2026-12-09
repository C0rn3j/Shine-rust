use std::{env, path::PathBuf, process::Command};

fn main() {
    // Rebuild the version when HEAD, a branch, or a tag changes.
    if let Ok(output) = Command::new("git").args(["rev-parse", "--absolute-git-dir"]).output() {
        if output.status.success() {
            let git_dir = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            for path in ["HEAD", "refs", "packed-refs"] {
                println!("cargo:rerun-if-changed={git_dir}/{path}");
            }
        }
    }
    let git_description = Command::new("git")
        .args(["describe", "--tags", "--always"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|description| description.trim().to_owned())
        .filter(|description| !description.is_empty())
        .unwrap_or_else(|| "git-unavailable".to_owned());
    println!("cargo:rustc-env=SHINE_GIT_VERSION={git_description}");
    println!("cargo:rerun-if-changed=exports.def");
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=shine.ico");
    let target = env::var("TARGET").unwrap();
    if target != "i686-pc-windows-gnu" {
        // Windows resources and exports are not needed on the host.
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
    println!("cargo:rustc-link-arg-bin=Shine={}", exports.display());
    println!("cargo:rustc-link-arg-bin=Shine={}", resource.display());
    println!("cargo:rustc-link-arg-bin=Shine=-mwindows");
}
