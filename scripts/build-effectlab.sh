#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
out=target/effectlab
mkdir -p "$out"
stage=$(mktemp -d "$out/.build.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT

cargo build --release --target-dir target --bin ShineMap --bin stxtool
python3 effectlab/generate.py "$stage" --compile

# Preserve captures and other test runs alongside the generated files.
if [[ -f "$out/gameplay.json" ]] && ! cmp -s "$out/gameplay.json" "$stage/gameplay.json"; then
    backup=$(mktemp "$out/gameplay.previous.XXXXXXXX")
    cp -- "$out/gameplay.json" "$backup"
    printf 'Saved previous gameplay sheet: %s\n' "$backup"
fi
mv -f -- "$stage"/* "$out/"
printf 'Built %s/EffectLab.slv and %s/EffectLab.zip\n' "$out" "$out"
