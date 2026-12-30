# Browser prototype

`ShineWeb` runs the experimental `ShineNative` frontend using Emscripten,
SDL3 and `LEGACY_GL_EMULATION`. It is not the Windows DLL-backed launcher or a
complete game. The prototype bypasses the x86-specific startup scaffold, uses
an animation-frame main loop and starts in Auto resolution. The canvas fills
the browser viewport, and SDL scales its backing buffer by device pixel ratio.
Resizing the browser updates the game without requesting fullscreen. Intro movies and
music are decoded during browser frames without WASM threads.

## Build

Install Emscripten, Git, CMake, Ninja, Python and Rust with
`wasm32-unknown-emscripten` installed. On Arch Linux:

```sh
sudo pacman -S --needed base-devel git cmake ninja emscripten rustup python chromium
rustup default stable
rustup target add wasm32-unknown-emscripten
```

From `shine-rust/`, with Emscripten available on `PATH`:

```sh
scripts/build-web.sh
python3 -m http.server 8000 --directory target/wasm32-unknown-emscripten/release
```

The script downloads SDL **3.4.22** and builds it for Emscripten under
`target/web-deps/`, reusing the checkout and build on subsequent runs. It
checks the release commit and refuses to replace a different or modified
checkout. If you already have an Emscripten-built SDL3 static library, set
`SDL3_BUILD_DIR` to its build directory to skip the download and build; the
host Arch `sdl3` package is not a WebAssembly library. When changing
Emscripten versions with `SDL3_BUILD_DIR`, use a matching SDL build.
The default game installation is `../NMG/HTT`, relative to `shine-rust/`.
Set `SHINE_GAME_DIR` to override it when your installation is elsewhere.
Custom maps are staged separately from `../Shine-archive/custom-maps` into
`/CustomMaps` (without mixing any files into `/Data/`) via
`scripts/stage-custom-maps-web.py`, which converts `.stx` and `BotMaps/*.map`
archives to `.7z` (cached under `target/web-deps/custom-maps-cache/`),
deduplicates byte-identical shared files into `/CustomMaps/_shared/Data/`, and
keeps per-pack `Overrides/Data/` isolated. Set `SHINE_CUSTOM_MAPS_DIR` to
override the source directory or `SHINE_CUSTOM_MAPS_DIR=` (empty) to omit
custom maps from the web bundle. In-game, open **Single Player → Custom** or
use the console commands `maps` and `map <name>`.
The script uses `emcc` from `PATH`, or automatically adds Arch's
`/usr/lib/emscripten` if `emcc` is not already available. No SDK activation
is necessary for the Arch package. Automatic SDL builds are cached separately
by Emscripten path and version.

Open `http://localhost:8000/`. Pass `?legacy` (or `?legacy=1`) in the URL
query string to forward `--legacy` to `ShineWeb` for strict OG parity mode
(for example, hiding the top-center match timer when `TimeLimit` is unset).
The game directory must contain `Bin/` and
`Data/`. Paths with spaces are currently unsupported. The script packages the
local assets into `ShineWeb.data`; the resulting download is hundreds of MiB.
If available, `Data/Music/track02.ogg` through `track08.ogg` are packaged for
music; click the page if the browser blocks audio until a user gesture.
The available `Data/Video` files are packaged for intro playback; press Escape
to skip a movie. Browser autoplay restrictions may mute movie audio until a
user gesture.
Game assets are not included in this repository; do not redistribute them
without permission. Config changes are held in the browser's in-memory
filesystem and do not persist across reloads.
At startup the browser console logs `ShineWeb` followed by the Cargo package
version and the Git tag/commit description embedded at build time. Builds
without Git metadata report `git-unavailable` instead.

The JS shim initializes Emscripten's internal immediate-mode emulation after
SDL3 creates the WebGL context. It relies on Emscripten internals and may need
adjustment for other SDK versions. Legacy emulation itself is limited:
- `glTexGeni` / `GL_SPHERE_MAP` is unimplemented in Emscripten's `LEGACY_GL_EMULATION` (it aborts with `glTexGeni: TODO`), so on `target_os = "emscripten"` the viewmodel chrome pass computes sphere-map texture coordinates on the CPU instead.
- `scripts/build-web.sh` links with `-sSTACK_SIZE=1048576` (1 MiB) because Emscripten's default 64 KiB WASM stack is exceeded by `Sdl3Window` / `BrowserState` startup.

## Verification and limitations

With Emscripten 7.0.4 and SDL 3.4.22, headless Chromium 159 with software WebGL
was used to load the page, dismiss
the welcome dialog, open the trial menu and start the Enter map. The menu and
map rendered without a JavaScript exception during that test. This is a smoke
test, not verification of gameplay, sound, multiplayer, every asset, or other
browsers. Audio generally remains subject
to browser user-gesture restrictions. Browser networking and persistence are
not implemented. The native runtime also remains incomplete.
