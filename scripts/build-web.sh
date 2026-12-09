#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

: "${SDL3_BUILD_DIR:?Set SDL3_BUILD_DIR to the Emscripten SDL3 build directory}"
: "${SHINE_GAME_DIR:?Set SHINE_GAME_DIR to an extracted game installation containing Bin and Data}"
command -v emcc >/dev/null || { echo "Activate the Emscripten SDK first" >&2; exit 1; }
test -f "$SDL3_BUILD_DIR/libSDL3.a"
test -d "$SHINE_GAME_DIR/Data"
test -d "$SHINE_GAME_DIR/Bin"
SDL3_BUILD_DIR=$(realpath "$SDL3_BUILD_DIR")
SHINE_GAME_DIR=$(realpath "$SHINE_GAME_DIR")
# RUSTFLAGS is whitespace-separated. Reject paths it cannot represent safely.
case "$SDL3_BUILD_DIR$SHINE_GAME_DIR$(pwd)" in *[[:space:]]*) echo "Paths with whitespace are not supported" >&2; exit 1;; esac

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/Bin"
find "$SHINE_GAME_DIR/Bin" -maxdepth 1 -type f -iname '*.ini' -exec cp -t "$stage/Bin" -- {} +
flags="-L native=$SDL3_BUILD_DIR -C link-arg=-sLEGACY_GL_EMULATION=1 -C link-arg=-sALLOW_MEMORY_GROWTH=1 -C link-arg=--preload-file -C link-arg=$stage/Bin@/Bin"
flags="$flags -C link-arg=--js-library -C link-arg=$(pwd)/web/legacy-gl.js"
# AVI playback and threaded music are disabled on the web.
for dir in Textures System models Effectors Maps Sounds Scripts BotMaps; do
    if [ -d "$SHINE_GAME_DIR/Data/$dir" ]; then
        flags="$flags -C link-arg=--preload-file -C link-arg=$SHINE_GAME_DIR/Data/$dir@/Data/$dir"
    fi
done
RUSTFLAGS="$flags" cargo build --release --bin ShineWeb --target wasm32-unknown-emscripten
out=target/wasm32-unknown-emscripten/release
# Cargo links from the build-script output directory; emcc places the
# preloaded data beside that intermediate output, not beside the final JS.
data=$(find "$out/build/shine-launcher" -path '*/out/ShineWeb.data' -printf '%T@ %p\n' | sort -nr | head -n 1 | cut -d' ' -f2-)
test -n "$data"
cp "$data" "$out/ShineWeb.data"
cp web/index.html "$out/index.html"
echo "Serve $out over HTTP (do not open it as a file URL)."
