# STX / SPCK Texture Archive Format & Tools

Reference for Hired Team: Trial Gold's `.stx` texture archives, the original NMG tools (`Stx2Img.exe` / `Img2Stx.exe`), our Rust replacement (`stxtool`), and a full survey of the shipped game files.

## 1. What `.stx` Is

`.stx` is a **custom proprietary container format** created for the Shine engine (`CResFile` / `SPCK` v1), not a standard archive format. It bundles textures (and occasionally a shared `Palette` entry) into a single file.

Canonical Rust reader/decoder: [src/renderer/formats/resource.rs](../../src/renderer/formats/resource.rs).
See [SPCK v1](README.md#spck-v1) for the shared directory traversal and LZSS algorithm.

### 1.1 Archive header (20 bytes, little-endian)

| Offset | Size | Field | Notes |
| --- | ---: | --- | --- |
| `0x00` | 4 | Magic | ASCII `"SPCK"` |
| `0x04` | 4 | `version` | Always `1` across shipped files |
| `0x08` | 4 | `field8` | `PakOptimize` writes `1` for the contiguous layout (§4); see §3 for exceptions |
| `0x0c` | 4 | `entry_count` | Number of directory records (`>= 1`) |
| `0x10` | 4 | `first_dir_offset` | Byte offset of first record (normally `0x14` / `20`) |

### 1.2 Directory records (88 bytes each, doubly linked list)

| Offset | Size | Field | Notes |
| --- | ---: | --- | --- |
| `0x00` | 64 | `name` | NUL-terminated ASCII entry name. Shipped files often contain uninitialized padding bytes after `\0`. |
| `0x40` | 4 | `stored_size` | Payload size in bytes |
| `0x44` | 4 | `file_offset` | Absolute byte offset of payload |
| `0x48` | 4 | `next_offset` (`i32`) | Next record offset, or `-1` for the last entry |
| `0x4c` | 4 | `prev_offset` (`i32`) | Previous record offset, or `-1` for the first entry |
| `0x50` | 4 | `metadata` | `2` for texture entries, `5` for `Palette` |
| `0x54` | 4 | `compression` | `0` = stored uncompressed, `2` = LZSS (with 4-byte decoded length prefix). All 3,615 shipped entries use `0`. |

### 1.3 Texture entry header (108 bytes / `0x6c`)

All texture entries (everything except `Palette`) start with a 108-byte header:

| Offset | Size | Field | Notes |
| --- | ---: | --- | --- |
| `0x00` | 32 | Source name | Often `"<name>\0<ext>\0"` (e.g. `La1\0tga\0`), preserving the original source extension after the NUL byte |
| `0x20` | 4 | `width` | Width in pixels |
| `0x24` | 4 | `height` | Height in pixels |
| `0x28` | 4 | `pixel_offset` | Start of pixel/palette data (normally `0x6c` / `108`) |
| `0x2c` | 32 | Linked texture name | NUL-terminated; empty in all 3,613 sampled non-palette entries. [ShineMap](SLV.md#geometry) uses it to build the v50 `STexInfo` chain (`004345a0`, `004348f0`). |
| `0x4c` | 4 | `format` | `0` = indexed 8-bit, `2` = RGB24, `3` = RGBA32, `10` = single legacy entry (see §3) |
| `0x54` | 4 | `flags` | Bit `0` (`0x1`): embedded 1024-byte palette for format `0`. Bits `22..24` (`0x1c00000`): DXT1/DXT3/DXT5. Bits `0x2`/`0x8` (`0xa`): no mipmaps. |
| `0x60` | 12 | Average RGB | Three `u32` values (`avg_r`, `avg_g`, `avg_b`) |

### 1.4 Supported pixel payloads

| Format / Flags | Description |
| --- | --- |
| `format = 0`, `flags & 1 == 0` | **8-bit indexed, shared palette:** 1 byte per pixel (`0..=255`). Looks up a separate 1024-byte `Palette` entry in the same `.stx` archive. |
| `format = 0`, `flags & 1 != 0` | **8-bit indexed, embedded palette:** 1024-byte RGBA palette (`256 × 4`) immediately at `pixel_offset`, followed by `width × height` index bytes. |
| `format = 2` | **RGB24:** raw packed `[R, G, B]` pixels (`width × height × 3` bytes). |
| `format = 3` | **RGBA32:** raw packed `[R, G, B, A]` pixels (`width × height × 4` bytes). |
| `flags & 0x1c00000 != 0` | **DXT1 / DXT3 / DXT5** compressed mipmap chain (supported by the engine and `resource.rs`, though not used in the shipped `Data/Textures/*.stx` files). |

## 2. How Palettes Work

For `format = 0` textures, **no alpha channel points to a palette**. It is simple **paint-by-numbers**:

- Each pixel stores a single byte (`0`–`255`) instead of 3 or 4 bytes.
- The **palette** is a 256-entry RGBA lookup table (`256 × 4 = 1024` bytes) that maps each index to its final `[R, G, B, A]` color.
- Sharing one `Palette` entry across several textures in `Common.stx` and `interface.stx` avoided duplicating that 1024-byte table back in 2000.

**Quirks:**
- **Procedural textures require the 256-entry palette (`IndexedTextureSource`):** Procedural spark, fire, and static-noise effectors (`Sparks::HellFire01..13`, `MonitorNoise`, `Hell05_purple`, `FireCtfBlueN01`/`RedN01`, `DeskFire`, etc.) simulate a 2D scalar `u8` (`0..=255`) heat/noise buffer each tick and map every intensity byte through `palette[intensity]`. Gradient textures such as `test/firegradient11`, `test/firegradient13`, `test/graygradient`, `test/purplegradient05`, and `test/bluegradient1` exist specifically to supply that 256-color palette; flattening them into RGB24/RGBA32 discards the CLUT and causes those procedural surfaces to fall back to static gradient strips (breaking e.g. the `Hell11`, `Hell13`, and `MonitorN01` screens in `enter.SLV`).
- The original `RendOGL.dll` scans **all 256 palette alpha bytes**—including unused palette slots—to determine whether a texture has non-opaque alpha (`has_nonopaque_palette_entry` in `resource.rs`).
- **Standard `.pcx` files only store 768-byte RGB palettes (no alpha)**, so converting an embedded-palette texture with `alpha = 0` to `.pcx` resets that alpha byte to `255`.
- **No engine rework is needed** to drop shared palettes: both `RendOGL.dll` and `ShineNative` only consult the `Palette` entry when `format == 0 && (flags & 1) == 0`. Embedded-palette (`flags = 1`) and RGB24/RGBA32 textures ignore it completely.

## 3. Survey of Shipped Game Files

Location: `NMG/HTT/Data/Textures/*.stx`

- **Archives:** `77` files
- **Total size:** `178,531,971` bytes (`170.26 MiB`)
- **Total entries:** `3,615` (`3,613` textures + `2` shared `Palette` entries)
- **Compression:** `0` (uncompressed) for all `3,615` entries
- **Directory metadata:** `2` for all `3,613` texture entries, `5` for both `Palette` entries
- **DXT entries:** `0`

### Format breakdown

| Format | Count | Notes |
| --- | ---: | --- |
| `format = 2` (RGB24) | 2,366 | Plain RGB textures |
| `format = 3` (RGBA32) | 788 | Plain RGBA textures |
| `format = 0` (Indexed 8-bit) | 458 | `455` embedded palette (`flags = 0x1`) + `3` shared palette (`flags = 0x0`) |
| `format = 10` | 1 | `interface2.stx/hired_menu_tc` — **DXT5 full mipmap chain** (`1024×1024`, `start = 0x0`, `1,398,236` B = `108` B header + `1,398,128` B DXT5 mips; main menu backdrop with transparent sky cutout) |
| `Palette` entry | 2 | `Common.stx` and `interface.stx` (`1024` bytes each, `metadata = 5`) |

### Notable archive quirks

- **Non-`1` `field8` header values (6 archives):**
  - `2084`: `T04.stx`, `Test.stx`, `gothic_1.stx`, `interface2.stx`, `t02.stx`
  - `2012971227`: `interface.stx`
- **Unused DXT5 entry (`interface2.stx/hired_menu_tc`):**
  - Entry `#8` is a `1024×1024` **DXT5** full mipmap chain (`format = 10`, `flags = 0x0`, `pixel_offset = 0x0` even though data begins at `0x6c`; `1,398,236` B total = `108` B header + `1,398,128` B mips).
  - It is **unused**: both the original game (`Data/Effectors/RudyBear/Menus.ses`) and `ShineNative` load entry `#7`, the uncompressed **`interface2/hired_menu`** (`1024×1024` RGBA32, `4,194,412` B), instead.
- **Duplicate entry names (2 archives):**
  - `T00.stx`: `WHITE` appears twice — index `2` (`5,228` B) and index `15` (`3,180` B).
  - `T98.stx`: `FLOR05D3` appears twice — index `0` (`17,516` B) and index `2` (`49,260` B).
- **Shared-palette users (`format = 0, flags = 0`):**
  - `Common.stx`: `1` texture (`WHITE`)
  - `interface.stx`: `2` textures
- **Embedded-palette archives (`format = 0, flags = 1`, 455 textures across 10 archives):**
  `A1.stx` (309), `Detail.stx` (31), `Lens.stx` (39), `T00.stx` (1), `T98.stx` (3), `Test.stx` (40), `equ.stx` (2), `liquids.stx` (14), `t50.stx` (10), `t99.stx` (6).
- **Embedded-palette entries with non-255 alpha bytes (15 textures):**
  - `T98.stx`: `flor05b3` — index `255` (`A = 0`)
  - `liquids.stx`: `Bred01` — index `249` (`A = 0`); `Lava02`, `W02green01`, `W02green02`, `W03yell01` — index `255` (`A = 0`)
  - `t50.stx`: `BLOOD01` — index `249` (`A = 0`); `LAVA01`, `WBLUE01`, `WBLUE02`, `WGREEN01`, `WGREEN02`, `WGREEN03`, `WGREEN04`, `WYELL01` — index `255` (`A = 0`)

### Example: `a_city_1.stx`

- `1,383,528` bytes, `SPCK` v1, `field8 = 1`, `37` entries
- All 37 entries are uncompressed RGB24 (`format = 2`, `flags = 0x0`, `metadata = 0x2`), exact size `108 + w × h × 3`, with `<name>\0tga\0` in the 108-byte header:
  - `La1`–`La5`, `Lb1`–`Lb5`: 10× `128×32` (`12,396` B each)
  - `POL1a`, `POL2a`: 2× `128×128` (`49,260` B each)
  - `POL1b`, `POL2b`: 2× `64×64` (`12,396` B each)
  - `SR1`–`SR4`: 4× `128×128` (`49,260` B each)
  - `Vil1`, `Vil1a`–`Vil1d`, `Vil1x`, `Vil1z`: 7× `128×128` (`49,260` B each)
  - `Vil2`, `Vil2a`–`Vil2d`, `Vil2x`: 6× `128×128` (`49,260` B each)
  - `Vil3`, `Vil3a`–`Vil3d`, `Vil3x`: 6× `128×128` (`49,260` B each)

## 4. Original NMG Tools (`ShineTools_extract_hineT/`)

### `PakOptimize.exe` — *"Paks Optimize v1.0 (c) 2000 NMG."*

**Work on disposable copies only.** This tool rewrites SPCK v1 archives in place.
It deletes `_Temp` in the working directory at startup and uses that same name
for every pack. It makes no backup.

Static analysis of Ghidra `/PakOptimize.exe` matches the ShineTools binary
(SHA-256 `4dae3915f239dcca7ba14f5508a1e1d764c7073241a96d5168124a22c26277fb`).
The copy in `NMG/HTT/Data/Textures` is a later build (comparison below).
Names below describe the recovered behavior.

- `RunPakOptimizer` (`004019f0`) starts `OptimizeDirectoryTree` (`004017b0`)
  with an empty path. It recursively searches `*.*` from the working directory,
  skips dot-prefixed names and tries every file regardless of extension.
  There is no command-line file selection or check for an already optimized pack.
- `CResFile::OpenResourceFile` (`004010e0`, mode 1) checks `SPCK`, version 1
  and a nonempty directory. It follows `first_dir_offset` and `next_offset`
  until a negative link, then checks the count. Each 88-byte disk record
  becomes a 92-byte in-memory entry in this build.
- `CResFile::OptimizeResourceFile` (`00401450`, diagnostic name `mfOptimize`)
  rereads the source records starting at **20** even though Open used the
  header pointer. All surveyed packs start at 20. It writes the following
  layout in traversal order:

  ```text
  Before (interleaved): header | record A | data A | record B | data B | ...
  After:                header | record A | record B | ... | data A | data B | ...
  ```

  Record `i` (zero-based) moves to `20 + 88*i`. Links point to the adjacent
  records, with `-1` at either end. Payloads start at `20 + 88*entry_count`
  and advance by each `stored_size`. Only the three offsets at `+0x44..+0x4f`
  change within each record. The tool copies stored bytes verbatim, preserving
  compression, duplicate names, name padding and texture contents. It sets
  `field8 = 1` and `first_dir_offset = 20`. This puts the whole directory
  together for sequential reads; any loading speedup is unmeasured.
- The tool closes the source, opens its original path with `wb` (truncating
  it), copies the entire temporary file back through memory and deletes `_Temp`.
  Several I/O results go unchecked. The final reopen uses a path cleared by
  `CloseResourceFile` (`004013e0`). The caller ignores the optimizer's result
  and counts attempts, so the printed total cannot confirm successful writes.

**Read-only check:** Modeling the rewrite in memory across the 77 installed
packs (3,615 entries) produced 71 byte-identical files. Exactly the six
`field8` exceptions in §3 had interleaved records and payloads. All 77 kept
their original byte lengths. Neither executable was run. The correlation
supports interpreting `1` as an optimized-layout marker; it does not establish
how every reader treats the field or which tool produced the installed files.

#### Installed build: `Shine Paks Optimize v1.0`

`NMG/HTT/Data/Textures/PakOptimize.exe` (SHA-256
`8ef66c759e1c835c814b5b32641505b3aabc3ab168b38061a52f2423772c4c73`)
has a PE timestamp of 2001-02-01 UTC versus 2000-09-16 for ShineTools.
Both are 45,056 bytes. These VAs are from static disassembly of the installed
build, separate from the Ghidra addresses above.

- `00401360` accepts a case-insensitive `-out <directory>`. It appends `/`,
  creates the requested directory path (`004010b0`), and still scans from
  the working directory. Unknown leading switches produce an error and exit
  code 1. A positional argument stops option parsing without selecting an input.
- `004010f0` skips recursion when the relative directory prefix matches
  the output prefix case-insensitively. This is a string comparison, so do
  not rely on it to recognize equivalent spellings of a path.
- `004018c0` prefixes the **entire relative input path** with the output
  directory. For example, `-out converted` sends `T00.stx` to
  `converted/T00.stx` and `sub/Test.stx` to `converted/sub/Test.stx`.
  The latter needs `converted/sub` to exist; the scan does not create it.
  Without `-out`, the prefix is empty and the rewrite remains in place.
- The later build explicitly flushes the resource stream and `_Temp` before
  closing (`00401894`, `00401b1e`). It tries to open the destination in `wb`
  up to 100,000 times without a delay (`00401b47`). On exhaustion it prints
  `Can't open for write file` and returns 1, still counted as optimized.
- The SPCK reader (`00401550`) and directory/payload rewrite use the same
  layout and copying logic as ShineTools. Neither build checks `field8` to
  skip packs. Both still use `_Temp` in the working directory even with a
  separate destination. Runtime behavior on older Windows versions is untested.

The two converters below are PE32 i386 console executables from 2000 (accompanied by `Png.dll`, `Jpeg.dll`, `Zlib.dll`).

### `Stx2Img.exe` — *"STX to TGA/PCX converter v1.2 (c) 2000 NMG."*
- **List contents:** `Stx2Img.exe <file.stx>`
- **Extract:** `Stx2Img.exe +extract <file.stx>` → creates `<stem>/` containing `<name>.tga` (RGB24/RGBA32) and `<name>.pcx` (indexed 8-bit).
- Overwrites duplicate entry names directly (formats `%s%s.tga` / `%s%s.pcx`).
- Skips compressed textures (`"Warning: Compressed texture -- ignored"`).
- Drops `interface2.stx/hired_menu_tc` (`format = 10`).

### `Img2Stx.exe` — *"Img (Gif,Jpg,Pcx,Png,Tga,DDS) to STX package converter v1.0 (c) 2000 NMG."*
- **Pack:** `Img2Stx.exe <packname.stx> <file(s)>` (e.g. `Img2Stx.exe out.stx "dir\*.*"`)
- Supports `DXT1` / `DXT3` / `DXT5` via DDS and links PNG/JPEG decoders.
- Writes `field8 = 0` on every archive it creates.
- Adds an extra entry (shared palette) on all 10 embedded-palette archives.

## 5. Our Rust Tool (`stxtool`)

Source: [src/bin/stxtool.rs](../../src/bin/stxtool.rs) (binary target in [Cargo.toml](../../Cargo.toml), zero extra crate dependencies).

Build:
```sh
cargo build --release --bin stxtool
```

Usage:
```sh
# Inspect archive contents
./target/release/stxtool list ../NMG/HTT/Data/Textures/a_city_1.stx

# Default unpack (matches Stx2Img: .tga / .pcx / .raw, optional output dir)
./target/release/stxtool unpack ../NMG/HTT/Data/Textures/a_city_1.stx [output_dir]

# Opt-in PNG unpack (.png / .raw)
./target/release/stxtool unpack ../NMG/HTT/Data/Textures/a_city_1.stx output_dir --png

# Raw entry dump (.raw)
./target/release/stxtool unpack ../NMG/HTT/Data/Textures/a_city_1.stx output_dir --raw

# Pack directory or explicit files (accepts .tga, .pcx, .png, .raw)
./target/release/stxtool pack output_dir repacked.stx
./target/release/stxtool pack repacked.stx output_dir/La1.tga output_dir/La2.tga
```

**Format mapping:**
- `format = 2` (RGB24) ↔ uncompressed 24-bit `.tga` (also reads RLE `.tga` and `.png`)
- `format = 3` (RGBA32) ↔ uncompressed 32-bit `.tga` (also reads RLE `.tga` and `.png`)
- `format = 0` (indexed 8-bit) ↔ 8-bit RLE `.pcx` (repacked with embedded 1024-byte palette, `flags = 1`)
- `Palette` and unsupported entries (e.g. `format = 10`) ↔ `.raw` (preserved verbatim)
- Duplicate entry names overwrite the earlier output file (matching `Stx2Img.exe`) and emit a warning on `stderr`.
- Self-contained PNG encoder (stored zlib) and decoder (8-bit non-interlaced Gray/RGB/GrayA/RGBA, all 5 filters, stored/fixed/dynamic-Huffman DEFLATE).

## 6. 77-File Round-Trip Verification

Tested across all 77 shipped files in `NMG/HTT/Data/Textures/` (OG tools run via Wine in a disposable temp directory; `stxtool` run in default `.tga`/`.pcx`/`.raw` mode):

| Metric | OG (`Stx2Img.exe +extract` → `Img2Stx.exe`) | `stxtool` |
| --- | ---: | ---: |
| Exact byte match | 0 / 77 | 0 / 77 |
| Directory padding diff only | 0 / 77 | 12 / 77 |
| Failures / crashes | 0 / 77 | 0 / 77 |
| `field8` overwritten | 77 / 77 (always writes `0`) | 6 / 77 (writes `1`; originals `2084` / `2012971227`) |
| Dropped entries | 1 (`interface2.stx/hired_menu_tc`) | 0 (saved as `.raw`) |
| Extra entries added | 10 archives (`A1`, `Detail`, `Lens`, `T00`, `T98`, `Test`, `equ`, `liquids`, `t50`, `t99`) | 0 |
| Archives with payload/pixel diffs | 42 / 77 | 5 / 77 (PCX alpha byte / shared-`Palette` only) |
| Duplicate names (`T00.stx`, `T98.stx`) | Overwritten | Overwritten (with warning) |

All RGB24 and RGBA32 pixel data round-trips identically with `stxtool` (excluding the two duplicate-name overwrites). The only `pix` differences are the 3 archives with `alpha = 0` palette slots dropped by `.pcx` (`liquids.stx`, `t50.stx`, `T98.stx`) and the 2 shared-`Palette` archives promoted to embedded palettes (`Common.stx`, `interface.stx`).

## 7. `.7z` PNG Archives (`ShineNative` / `ShineWeb`)

`ShineNative` and `ShineWeb` support **`.7z` archives containing PNGs** via pure-Rust `sevenz-turbo` (LZMA/LZMA2 only, `default-features = false`) and `png` crates:

- `load_named_texture_source` (and `load_startup_texture_sources`) in [src/renderer/formats/resource.rs](../../src/renderer/formats/resource.rs) prefers `<archive>.7z` (case-insensitive) over `<archive>.stx` and caches decompressed `.7z` entries in RAM so each solid archive is decompressed once.
- **Indexed PNG palette preservation (critical caveat):** `decode_png_archived_texture` probes PNG headers before applying `EXPAND` and, for 8-bit `ColorType::Indexed` PNGs (color type `3`), retains the full 256-entry `PLTE` + optional `tRNS` chunk in `ArchivedTexture.indexed` (`IndexedTextureSource`) alongside the expanded RGBA pixels. Converting `format = 0` `.stx` entries into flat RGB24/RGBA32 PNGs strips their palette and breaks every procedural fire/spark/noise texture (`Hell11`, `Hell13`, `MonitorN01`, `Hell05_purple`, `FireCtf*`, `DeskFire`) on all GL backends whenever `.7z` archives are present.
- [scripts/build-web.sh](../../scripts/build-web.sh) excludes `*.stx` when staging `Data/Textures/` for the WASM preload bundle.

### Reproducible conversion script

[scripts/convert-stx-to-7z.py](../../scripts/convert-stx-to-7z.py) converts `Data/Textures/*.stx` → `*.7z` PNG archives (leaving original `.stx` files untouched):

```sh
python3 scripts/convert-stx-to-7z.py
python3 scripts/convert-stx-to-7z.py --dir ../NMG/HTT/Data/Textures --out /some/dir --level 5
```

- Writes stored-zlib PNGs (`level 0`) so 7z LZMA2 compresses directly across raw pixels.
- Preserves all `format = 0` textures as **8-bit indexed PNGs** (color type `3`, full 256-entry `PLTE` + `tRNS` when any palette alpha `< 255`) so procedural textures keep their exact palettes while still dropping the 2 standalone shared `Palette` entries (`Common.stx`, `interface.stx`).
- Removes the 3 unused/duplicate entries:
  - `interface2.stx/hired_menu_tc` (unused DXT5)
  - `T00.stx/WHITE` index `15` (`32×32` RGB24; keeps engine-picked `WHITE.GIF` `64×64`)
  - `T98.stx/flor05d3` index `0` (indexed PCX; keeps cleaner `FLOR05D3.TGA` `128×128` RGB24)
- Output: **77 `.7z` archives**, **`3,610` PNGs**, **`44.49 MiB`** (vs `170.26 MiB` `.stx`, **~73.9% smaller**).

### Benchmarks (all 77 archives / 3,610 textures)

| Format | Total Size | % of `.stx` | Cold Load / Decompress | Warm (RAM-cached) |
| --- | ---: | ---: | ---: | ---: |
| `.stx` (current uncached loader) | `170.26 MiB` | `100.0%` | `459.0 ms` | — |
| `.7z` (`-mx=5` LZMA2, `ShineNative` Rust) | **`44.76 MiB`** | **`26.3%`** | `1,794.2 ms` (`1,311 ms` CLI) | **`68.2 ms`** |
| `.tar.zst` (`-3` default) | `59.04 MiB` | `34.7%` | `186 ms` (CLI) | `~68.2 ms` |
| `.tar.zst` (`-19` max) | `50.21 MiB` | `29.5%` | `206 ms` (CLI) | `~68.2 ms` |
| `.tar.zst` (`-22 --ultra`) | `50.16 MiB` | `29.5%` | `210 ms` (CLI) | `~68.2 ms` |

## 8. Notes on Replacement Formats

For `ShineNative` going forward:
- Keep `.stx` read support so the runtime works directly off an unmodified `NMG/HTT/Data/` installation.
- For new assets/mods, **loose files** (`Textures/<archive>/<entry>.png`) are simpler than `SPCK` packing on modern SSDs; a standard **`.zip`** (Quake 3 `.pk3`-style) can be used if single-file distribution is ever wanted.
- **PNG** is strictly better than TGA for authoring (lossless, smaller, consistent orientation/alpha, universal tooling). Neither PNG nor TGA stores mipmaps or GPU block compression.
- **DDS** (`DXT1`/`DXT3`/`DXT5`/`BC7`) or **KTX2** (Basis Universal) are the right choices if mipmaps and GPU-compressed runtime uploads are ever needed.
