#!/bin/sh
# Usage: sh scripts/render-desk-logo.sh [output.webp] [size] [game-data-directory] [quality]
set -eu
cd "$(dirname "$0")/.."
output=${1:-desk-logo.webp}
size=${2:-512}
data=${3:-../NMG/HTT/Data}
quality=${4:-75}
command -v ffmpeg >/dev/null || { echo "ffmpeg with libwebp_anim is required" >&2; exit 1; }
cargo build --release --bin RenderDeskLogo
exec target/release/RenderDeskLogo "$data" "$output" "$size" "$quality"
