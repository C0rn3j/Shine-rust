## Cross-compiling for macOS

[GitHub Actions](.github/workflows/macos.yaml) builds `ShineNative`, `ShineMap`
and `stxtool` for Apple Silicon and Intel in Arch Linux `base-devel` containers.
To reproduce a build on Arch with `clang`, `lld`, `llvm` and `rustup` installed:

```sh
rustup toolchain install stable --profile minimal --target aarch64-apple-darwin,x86_64-apple-darwin
RUSTUP_TOOLCHAIN=stable bash scripts/build-macos.sh ShineNative aarch64-apple-darwin
RUSTUP_TOOLCHAIN=stable bash scripts/build-macos.sh ShineNative x86_64-apple-darwin
```

Substitute `ShineMap` or `stxtool` for either CLI. Set `SDKROOT` to an absolute
macOS SDK path to use a local SDK. Otherwise the script downloads a checksum-pinned
[macOS 15.5 SDK](https://github.com/joseluisq/macosx-sdks/releases/tag/15.5).
The minimum supported version is macOS 15.0. Keep the conda-forge dylibs beside `ShineNative`
and `stxtool` in `target/<target>/dist/<binary>/`. After unpacking a GitHub artifact, run
`chmod +x ShineNative` (or the CLI name). Builds use ad hoc signing and are
not notarized. CI checks Mach-O architecture and dependencies; running the
executables still requires a Mac.
