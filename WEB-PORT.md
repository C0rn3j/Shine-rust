# Browser prototype

`ShineWeb` runs the experimental `ShineNative` frontend using Emscripten,
SDL3 and `LEGACY_GL_EMULATION`. It is not the Windows DLL-backed launcher or a
complete game. The prototype bypasses the x86-specific startup scaffold, uses
an animation-frame main loop, starts windowed at 640×480, and skips intro
movies and music (music currently requires a native decoding thread).

## Build

The following was tested with Emscripten **7.0.4**, SDL **3.2.28**, CMake,
Ninja and Rust with `wasm32-unknown-emscripten` installed. Activate the SDK in
your shell first. Build SDL3 for that SDK, not for the host:

```sh
rustup target add wasm32-unknown-emscripten
emcmake cmake -S /path/to/SDL -B /path/to/SDL-build -G Ninja \
  -DSDL_SHARED=OFF -DSDL_STATIC=ON -DSDL_TESTS=OFF -DCMAKE_BUILD_TYPE=Release
cmake --build /path/to/SDL-build
SDL3_BUILD_DIR=/path/to/SDL-build SHINE_GAME_DIR=/path/to/game \
  scripts/build-web.sh
python3 -m http.server 8000 --directory target/wasm32-unknown-emscripten/release
```

Open `http://localhost:8000/`. The game directory must contain `Bin/` and
`Data/`. Paths with spaces are currently unsupported. The script packages the
local assets into `ShineWeb.data`; the resulting download is hundreds of MiB.
Game assets are not included in this repository; do not redistribute them
without permission. Config changes are held in the browser's in-memory
filesystem and do not persist across reloads.

The JS shim initializes Emscripten's internal immediate-mode emulation after
SDL3 creates the WebGL context. It relies on Emscripten internals and may need
adjustment for other SDK versions. Legacy emulation itself is limited.

## Verification and limitations

Headless Chromium 159 with software WebGL was used to load the page, dismiss
the welcome dialog, open the trial menu and start the Enter map. The menu and
map rendered without a JavaScript exception during that test. This is a smoke
test, not verification of gameplay, sound, multiplayer, every asset, or other
browsers. Music and intro movies are disabled; audio generally remains subject
to browser user-gesture restrictions. Browser networking and persistence are
not implemented. The native runtime also remains incomplete.
