# OFS — bitmap font metrics

`System/font_*.ofs` stores rectangles in a separate font atlas. Read a
little-endian signed `i32` count at offset 0. Record `i` starts at `4 + 8*i`
and contains four little-endian `i16`s: X, Y, width and height in pixels.
The [metrics parser](../../src/renderer/formats/font.rs) accepts 0–255
records, requires all declared bytes and ignores trailing data.

All four local files have 223 records and occupy 1,788 bytes. The
[native font lookup](../../src/frontend/sdl3_window/gl_textures.rs)
indexes them by character byte minus `0x21`, covering `!` through `0xff`.
Space is handled separately. In `font_large.ofs` the first record is
`01 00 03 00 04 00 15 00`: `!` starts at (1, 3) and measures 4 × 21.
