#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

: "${SHINE_GAME_DIR:=../NMG/HTT}"
: "${SHINE_CUSTOM_MAPS_DIR:=../Shine-archive/custom-maps}"
# Arch's emscripten package installs its executables here, outside the
# standard PATH. Prefer an explicitly selected SDK already on PATH.
if ! command -v emcc >/dev/null && [ -x /usr/lib/emscripten/emcc ]; then
    export PATH="/usr/lib/emscripten:$PATH"
fi
command -v emcc >/dev/null || {
    echo "emcc not found on PATH. On Arch Linux install it with: sudo pacman -S emscripten" >&2
    exit 1
}
if [ ! -d "$SHINE_GAME_DIR/Data" ] || [ ! -d "$SHINE_GAME_DIR/Bin" ]; then
    echo "Game installation not found at $SHINE_GAME_DIR (expected Bin/ and Data/)." >&2
    echo "Set SHINE_GAME_DIR to the extracted game installation." >&2
    exit 1
fi
SHINE_GAME_DIR=$(realpath "$SHINE_GAME_DIR")

# Keep sources and build outputs between runs. Never replace a pre-existing
# checkout: a partial clone or a different revision needs manual attention.
if [ -z "${SDL3_BUILD_DIR:-}" ]; then
    sdl_revision=4efb4a0d95e8187a77f2574d197e6843e483c5bf # release-3.4.22
    deps="$PWD/target/web-deps"
    sdl_source="$deps/SDL-release-3.4.22"
    # CMake caches the compiler path. Don't reuse a build configured for a
    # different SDK (or for a different version installed at the same path).
    toolchain_id=$( { command -v emcc; emcc --version; } | sha256sum | cut -c1-12)
    SDL3_BUILD_DIR="$deps/SDL-build-3.4.22-$toolchain_id"
    mkdir -p "$deps"
    if [ ! -e "$sdl_source" ]; then
        git clone --depth 1 --branch release-3.4.22 https://github.com/libsdl-org/SDL.git "$sdl_source"
    fi
    if ! git -C "$sdl_source" rev-parse --verify HEAD >/dev/null 2>&1 ||
       [ "$(git -C "$sdl_source" rev-parse HEAD)" != "$sdl_revision" ]; then
        echo "SDL source at $sdl_source is not the expected 3.4.22 checkout" >&2
        exit 1
    fi
    if ! git -C "$sdl_source" diff --quiet || ! git -C "$sdl_source" diff --cached --quiet; then
        echo "SDL source at $sdl_source has local modifications; refusing to build it" >&2
        exit 1
    fi
    emcmake cmake -S "$sdl_source" -B "$SDL3_BUILD_DIR" -G Ninja \
        -DSDL_SHARED=OFF -DSDL_STATIC=ON -DSDL_TESTS=OFF -DCMAKE_BUILD_TYPE=Release
    cmake --build "$SDL3_BUILD_DIR"
fi
test -f "$SDL3_BUILD_DIR/libSDL3.a" || { echo "SDL3 static library not found in $SDL3_BUILD_DIR" >&2; exit 1; }
SDL3_BUILD_DIR=$(realpath "$SDL3_BUILD_DIR")
# RUSTFLAGS is whitespace-separated. Reject paths it cannot represent safely.
case "$SDL3_BUILD_DIR$SHINE_GAME_DIR$SHINE_CUSTOM_MAPS_DIR$(pwd)" in *[[:space:]]*) echo "Paths with whitespace are not supported" >&2; exit 1;; esac

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/Bin"
find "$SHINE_GAME_DIR/Bin" -maxdepth 1 -type f -iname '*.ini' -exec cp -t "$stage/Bin" -- {} +
flags="-L native=$SDL3_BUILD_DIR -C link-arg=-sMIN_WEBGL_VERSION=2 -C link-arg=-sMAX_WEBGL_VERSION=2 -C link-arg=-sALLOW_MEMORY_GROWTH=1 -C link-arg=-sSTACK_SIZE=1048576 -C link-arg=--use-preload-cache -C link-arg=--preload-file -C link-arg=$stage/Bin@/Bin"
flags="$flags -C link-arg=--js-library -C link-arg=$(pwd)/web/shine-web.js -C link-arg=-lidbfs.js"
# Music and intro movies are decoded during browser frames.
for dir in Textures System models Effectors Maps Sounds Music Video Scripts BotMaps; do
    if [ -d "$SHINE_GAME_DIR/Data/$dir" ]; then
        if [ "$dir" = "Textures" ]; then
            mkdir -p "$stage/Data/Textures"
            find "$SHINE_GAME_DIR/Data/Textures" -maxdepth 1 -type f ! -iname '*.stx' -exec cp -t "$stage/Data/Textures" -- {} +
            flags="$flags -C link-arg=--preload-file -C link-arg=$stage/Data/Textures@/Data/Textures"
        elif [ "$dir" = "Video" ]; then
            mkdir -p "$stage/Data/Video"
            find "$SHINE_GAME_DIR/Data/Video" -maxdepth 1 -type f ! -iname '*.avi' -exec cp -t "$stage/Data/Video" -- {} +
            flags="$flags -C link-arg=--preload-file -C link-arg=$stage/Data/Video@/Data/Video"
        elif [ "$dir" = "BotMaps" ] || [ "$dir" = "Scripts" ]; then
            mkdir -p "$stage/Data/$dir"
            find "$SHINE_GAME_DIR/Data/$dir" -maxdepth 1 -type f ! -iname '*.map' -exec cp -t "$stage/Data/$dir" -- {} +
            flags="$flags -C link-arg=--preload-file -C link-arg=$stage/Data/$dir@/Data/$dir"
        else
            flags="$flags -C link-arg=--preload-file -C link-arg=$SHINE_GAME_DIR/Data/$dir@/Data/$dir"
        fi
    fi
done
if [ -n "$SHINE_CUSTOM_MAPS_DIR" ] && [ -d "$SHINE_CUSTOM_MAPS_DIR" ]; then
    SHINE_CUSTOM_MAPS_DIR=$(realpath "$SHINE_CUSTOM_MAPS_DIR")
    custom_cache="$PWD/target/web-deps/custom-maps-cache"
    python3 scripts/stage-custom-maps-web.py \
        --src "$SHINE_CUSTOM_MAPS_DIR" \
        --out "$stage/CustomMaps" \
        --cache "$custom_cache"
    flags="$flags -C link-arg=--preload-file -C link-arg=$stage/CustomMaps@/CustomMaps"
fi
RUSTFLAGS="$flags" cargo build --release --bin ShineWeb --target wasm32-unknown-emscripten
out=target/wasm32-unknown-emscripten/release
# Cargo links from the build-script output directory; emcc places the
# preloaded data beside that intermediate output, not beside the final JS.
data=$(find "$out/build/shine-launcher" -path '*/out/ShineWeb.data' -printf '%T@ %p\n' | sort -nr | head -n 1 | cut -d' ' -f2-)
test -n "$data"
cp "$data" "$out/ShineWeb.data"
cp web/index.html "$out/index.html"
echo "Serve $out over HTTP (do not open it as a file URL)."
