# Browser port investigation

`ShineNative` is the appropriate starting point; the Windows DLL-backed
launcher cannot run in a browser. This is not yet a working browser build.

The existing SDL3 frontend uses fixed-function OpenGL, so Emscripten's
`-sLEGACY_GL_EMULATION=1` is a candidate for an initial port, not a guarantee
that all renderer calls work. A WebGL renderer would be a larger alternative.
The SDL3 C library must itself be built for the same Emscripten SDK and linked;
the SDL3 declarations in Rust are not an SDL implementation.

As an initial type-checking milestone, install the Rust
`wasm32-unknown-emscripten` target and run:

```sh
cargo check --bin ShineNative --target wasm32-unknown-emscripten
```

This checks Rust code but does not link or run it. A release build attempted
in the development environment stopped because `emcc` was not installed.
No browser artifact or runtime test has been produced.

Before a useful browser build:

* Build and link SDL3 with Emscripten, configure the linker and test the legacy
  GL calls against an actual WebGL context.
* Adapt startup: the native CPU/timer probes fail on non-x86 and the window
  startup is currently gated to Linux and Windows.
* Replace the blocking frame loop and blocking AVI playback with browser-safe
  scheduling and owned state; address browser audio and input restrictions.
* Supply configuration and game assets through an Emscripten virtual
  filesystem or a browser-specific loader. The local extracted `Data`
  directory is approximately 533 MiB; do not redistribute game data without
  permission. Persistence and browser networking need separate adapters.

The existing native runtime is experimental and incomplete even on desktop.
