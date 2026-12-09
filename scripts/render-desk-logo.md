# Render the desktop logo

From `shine-rust/`, run:

```sh
sh scripts/render-desk-logo.sh [output.webp] [size] [game-data-directory] [quality]
```

Defaults are `desk-logo.webp`, 512 pixels square, `../NMG/HTT/Data`, and
quality 75 (0–100; smaller values compress more).
Requires Rust/Cargo and FFmpeg built with `libwebp_anim`. The output path is
relative to `shine-rust/`, and an existing file at that path is overwritten.

The offline software renderer uses the game's model and texture and the native
preview's camera and rotation. It animates the reconstructed procedural fire
at 30 fps after a warm-up; the fire can jump at the loop boundary.
Texture sampling and edges are approximations, not a capture of the original
game renderer.

The output uses lossy WebP color compression at quality 75, keeps a transparent
background, and loops indefinitely. It contains one
8-second revolution sampled at 60 fps (480 frames). WebP stores frame durations
in whole milliseconds, so frame delays alternate between 16 and 17 ms and sum
to exactly 8000 ms; player timing and playback support can vary.
