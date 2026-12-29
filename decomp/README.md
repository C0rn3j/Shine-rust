# RendOGL.dll Matching Decompilation (`shine-rust/decomp/`)

<p align="center">
	<a href="https://c0rn3j.github.io/Shine-rust/decomp/progress.html">
		<img src="https://c0rn3j.github.io/Shine-rust/decomp/progress.svg" alt="Matching C++ decompilation progress"><br>
		Decompilation progress: matched functions, code bytes, and translation units
	</a>
</p>

Experimental 1:1 matching C++ reconstruction harness targeting `Bin/RendOGL.dll` (SHA-256 `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`).

## Layout

```text
decomp/
├── .gitignore                  # ignores tools/, build/, *.obj
├── tools/                      # gitignored: msvc6.4/, msvc6.5/, wineprefix/
├── config/
│   └── rendogl_symbols.json    # target binary, units, compiler flags, VA ranges
├── include/
│   └── ogl_types.h             # typedefs & OGLPlane (with VC6 size check)
├── src/RendOGL/
│   └── math_util.cpp           # initial math/plane helper unit (8 functions)
├── scripts/
│   ├── build.py                # compiles units with MSVC 6.0 SP4/SP5 under Wine
│   └── diff_func.py            # relocation-masked byte matcher (dir32/REL32/DISP32)
└── build/                      # gitignored: compiled COFF .obj files
```

## Toolchains

From the PE Rich headers (`2001-11-16` builds):
- **`msvc6.4`** (`CL.EXE` `12.00.8804`, `C2.DLL` `12.00.8799`, `LINK.EXE` `6.00.8447`) — primary compiler for `RendOGL.dll` (85 C++ objs), `ShineEng.dll` (285 C++ objs), and `RendD3D8.dll` (71 C++ objs).
- **`msvc6.5`** (`CL.EXE` `12.00.8804`, `C2.DLL` `12.00.8966`, `LINK.EXE` `6.00.8447`) — matches the 7 SP5 C++ objs in `RendOGL.dll`.

Extract `msvc6.4.tar.gz` and `msvc6.5.tar.gz` into `decomp/tools/msvc6.4/` and `decomp/tools/msvc6.5/` (gitignored).

## Usage

From `shine-rust/decomp/`:

```sh
python3 scripts/build.py --no-warm
python3 scripts/diff_func.py
python3 scripts/diff_func.py --write-progress
```

Pass `--verbose` / `-v` to `diff_func.py` to dump full hex on mismatches. `--write-progress` updates `decomp/progress.json` (used to generate `decomp/progress.html` and `decomp/progress.svg`).

> Note: `build.py` redirects `wineserver -p` stdio to `DEVNULL` and enforces a 30s timeout on `wine CL.EXE` so headless runs cannot hang on inherited pipes. Pass `--no-warm` for single-unit compiles if you don't want a persistent `wineserver`.

## Current Status (`src/RendOGL/math_util.cpp`, `/nologo /c /O2 /G5`)

| Function | VA | Size | Result |
|---|---:|---:|---|
| `FindBestNormalTableIndex` | `0x20001a20` | 89 B | 85/89 B (95.5%) — 1 operand-order swap on Y multiply |
| `SubtractScaledAxisComponent` | `0x20001cf0` | 137 B | **MATCH** (137/137 masked, 4B `dir32` reloc) |
| `BuildPerpendicularVectorCandidate` | `0x20001d80` | 197 B | **MATCH** (197/197 masked, 12B `dir32`/`REL32` relocs) |
| `MultiplyMatrix3x3` | `0x20001e50` | 231 B | **MATCH** (231/231 raw!) |
| `ClassifyBoundsAgainstPlane` | `0x20001f40` | 520 B | 59/520 B (11.3%) — switch case / branch layout WIP |
| `FindPositiveUnitNormalAxis` | `0x20002170` | 71 B | **MATCH** (71/71 masked, 12B `dir32` relocs) |
| `SetPlaneNormalSignBits` | `0x200021c0` | 51 B | **MATCH** (51/51 masked, 4B `dir32` reloc) |
| `RoundUpPowerOfTwoPositive` | `0x20002200` | 41 B | **MATCH** (41/41 raw!) |

**Total:** 6 / 8 functions matched (872 / 1337 bytes, 65.2%).
