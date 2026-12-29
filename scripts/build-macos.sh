#!/usr/bin/env bash
set -euo pipefail

binary=${1:?expected ShineNative, stxtool or ShineMap}
target=${2:?expected Darwin target triple}
case "$binary" in
    ShineNative|stxtool|ShineMap) ;;
    *) exit 2 ;;
esac
case "$target" in
    aarch64-apple-darwin) arch=arm64 ;;
    x86_64-apple-darwin) arch=x86_64 ;;
    *) exit 2 ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
out="$PWD/target/$target/dist/$binary"
mkdir -p "$out" "$work/lib"

fetch() {
    curl -fsSL --retry 3 "$1" -o "$work/archive"
    echo "$2  $work/archive" | sha256sum -c -
}

if [[ -z ${SDKROOT:-} ]]; then
    fetch https://github.com/joseluisq/macosx-sdks/releases/download/15.5/MacOSX15.5.sdk.tar.xz \
        c15cf0f3f17d714d1aa5a642da8e118db53d79429eb015771ba816aa7c6c1cbd
    tar -xf "$work/archive" -C "$work"
    export SDKROOT="$work/MacOSX15.5.sdk"
fi

# Use the original @rpath install names and preserve the arm64 signatures.
library() {
    local name=$1
    fetch "https://conda.anaconda.org/conda-forge/$2.conda" "$3"
    bsdtar -xOf "$work/archive" 'pkg-*.tar.zst' |
        bsdtar -xf - -C "$work" "lib/lib$name.*.dylib"
    ln -s "$work/lib/lib$name".*.dylib "$work/lib/lib$name.dylib"
    mkdir -p "$out/licenses/$name"
    bsdtar -xOf "$work/archive" 'info-*.tar.zst' |
        bsdtar -xf - -C "$out/licenses/$name" --strip-components 2 'info/licenses/*'
    cp "$work/lib/lib$name".*.dylib "$out/"
}

if [[ $binary != ShineMap ]]; then
    if [[ $arch == arm64 ]]; then
        library SDL3 osx-arm64/sdl3-3.4.22-h1fce74f_0 a4e1ad015bb6c8310ce58ee096335cce818e9ddfcbac46eacac784a42af092e2
        library dav1d osx-arm64/libdav1d7-1.5.5-h602ebc4_0 8ac62d590c1d7476af6a32ab339aee73659cceef98e5fc266cf5b9e8dd19c6fd
        library opus osx-arm64/libopus-1.6.1-h74c22ad_1 f5fd2e1b1fec6da5d9218177b7d989af15f5aa14a84a1b1491dc3572e2457f1f
    else
        library SDL3 osx-64/sdl3-3.4.22-hb52266c_0 452f37ad85fe6d57fb24f9ac015cad8a360a615d39f6938433257ca36c2be643
        library dav1d osx-64/libdav1d7-1.5.5-h9ec13f6_0 6d834029d1818647dd17af8fda3a5bf7a463af4a4258601e990574b79fe2597c
        library opus osx-64/libopus-1.6.1-had63097_1 5513f55c05a5ce39f6babbb56100eb05f23ccdedbad4707bf74a3f3a5125cdd6
    fi
fi

export MACOSX_DEPLOYMENT_TARGET=15.0
export RUSTFLAGS="-C linker=clang -C link-arg=--target=$target -C link-arg=-fuse-ld=lld \
    -C link-arg=-isysroot -C link-arg=$SDKROOT -L native=$work/lib \
    -C link-arg=-Wl,-dead_strip_dylibs,-adhoc_codesign,-rpath,@executable_path"
cargo build --locked --release --target "$target" --bin "$binary"
cp "target/$target/release/$binary" "$out/"

shopt -s nullglob
for file in "$out/$binary" "$out"/*.dylib; do
    llvm-lipo "$file" -verify_arch "$arch"
    llvm-otool -l "$file" > "$work/headers"
    if [[ $file == "$out/$binary" ]]; then
        grep -Eq 'minos +15\.0(\.0)?$' "$work/headers"
    fi
    if [[ $file == "$out/$binary" && $binary != ShineMap ]]; then
        grep -q 'path @executable_path ' "$work/headers"
    fi
    if [[ $arch == arm64 ]]; then
        grep -q LC_CODE_SIGNATURE "$work/headers"
    fi
    llvm-otool -L "$file" | tee "$work/links"
    while read -r link _; do
        case "$link" in
            /usr/lib/*|/System/Library/*) ;;
            @rpath/*) test -f "$out/${link#@rpath/}" ;;
            *) echo "Unexpected dependency: $link" >&2; exit 1 ;;
        esac
    done < <(tail -n +2 "$work/links")
done
