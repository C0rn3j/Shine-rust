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
│   ├── ogl_proc.h              # texture procedure structs & vtable (VC6 size checks)
│   └── ogl_types.h             # typedefs, OGLPlane, OGLVec3, OGLTransformDecomposition
├── src/RendOGL/
│   ├── math_util.cpp           # math/matrix/plane helper unit (14 functions)
│   ├── proc_base.cpp           # texture procedure & water/spark helpers (18 functions)
│   └── qgl_log.cpp             # OpenGL/WGL call-logging wrappers & toggle (502 functions)
├── progress.json               # versioned match snapshot (feeds decomp/progress.html)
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

## Current Status (`/nologo /c /O2 /G5`, `msvc6.4`)

**Total:** **531 / 534** tracked functions matched | **45,897 / 48,412** exact bytes (94.8%) | **46,467 / 48,412** masked bytes (96.0%) | **8.44%** of `RendOGL.dll` code bytes (543,999 B across 1,680 code functions) | **31.61%** of code functions.

### `src/RendOGL/math_util.cpp` (11 / 14 matched — 1,415 / 3,930 B exact)

| Function | VA | Size | Result |
|---|---:|---:|---|
| `ExtractMatrixTransformComponents` | `0x20001970` | 168 B | **MATCH** (168/168 masked, 8B reloc) |
| `FindBestNormalTableIndex` | `0x20001a20` | 89 B | **MATCH** (89/89 masked, 8B reloc) |
| `RotateVectorAroundAxis` | `0x20001a80` | 609 B | 345/609 B (56.5%) — cross-product / matrix layout WIP |
| `SubtractScaledAxisComponent` | `0x20001cf0` | 137 B | **MATCH** (137/137 masked, 4B `dir32` reloc) |
| `BuildPerpendicularVectorCandidate` | `0x20001d80` | 197 B | **MATCH** (197/197 masked, 12B `dir32`/`REL32` relocs) |
| `MultiplyMatrix3x3` | `0x20001e50` | 231 B | **MATCH** (231/231 raw!) |
| `ClassifyBoundsAgainstPlane` | `0x20001f40` | 552 B | 132/552 B (23.9%) — switch body matches 0 diffs; axial `return 2;` tail-merge WIP |
| `FindPositiveUnitNormalAxis` | `0x20002170` | 71 B | **MATCH** (71/71 masked, 12B `dir32` relocs) |
| `SetPlaneNormalSignBits` | `0x200021c0` | 51 B | **MATCH** (51/51 masked, 4B `dir32` reloc) |
| `RoundUpPowerOfTwoPositive` | `0x20002200` | 41 B | **MATCH** (41/41 raw!) |
| `InvertMatrix4x4` | `0x20002230` | 1354 B | 93/1354 B (6.9%) — WIP |
| `MultiplyMatrix4x4` | `0x20002780` | 168 B | **MATCH** (168/168 raw!) |
| `OGLVec3::SetThreeWordComponents` | `0x20002830` | 25 B | **MATCH** (25/25 raw!) |
| `AnglesToDirectionVectors` | `0x20002850` | 237 B | **MATCH** (237/237 masked, 20B reloc) |

### `src/RendOGL/proc_base.cpp` (18 / 18 matched — 1,253 / 1,253 B exact)

| Function | VA | Size | Result |
|---|---:|---:|---|
| `ClearProcedureRegistryTexturePointers` | `0x20002ae0` | 39 B | **MATCH** (39/39 masked, 12B reloc) |
| `OGLTextureProcedure::FormatTextureProcedureLabel` | `0x20002b10` | 108 B | **MATCH** (108/108 masked, 56B reloc) |
| `UnregisterAndDeleteTextureProcedure` | `0x20002f20` | 28 B | **MATCH** (28/28 masked, 4B reloc) |
| `OGLTextureProcedure::DestroyTextureProcedureBase` | `0x20003170` | 32 B | **MATCH** (32/32 masked, 8B reloc) |
| `OGLTextureProcedure::InitTextureProcedureBase` | `0x20003190` | 44 B | **MATCH** (44/44 masked, 4B reloc) |
| `OGLTextureProcedure::InitTextureProcedureDimensions` | `0x20003400` | 158 B | **MATCH** (158/158 masked, 8B reloc) |
| `OGLTextureProcedure::StepTextureProcedureOnSchedule` | `0x20003580` | 326 B | **MATCH** (326/326 masked, 48B reloc) |
| `IgnoreTextureProcedureCallbackStub` | `0x200036d0` | 3 B | **MATCH** (3/3 raw!) |
| `OGLTextureProcedure::DeleteTextureProcedureBase` | `0x20003760` | 30 B | **MATCH** (30/30 masked, 8B reloc) |
| `OGLTextureProcedure::DestructTextureProcedureBase` | `0x20003780` | 7 B | **MATCH** (7/7 masked, 4B reloc) |
| `IgnoreTextureProcedureUpdateStub` | `0x20003790` | 3 B | **MATCH** (3/3 raw!) |
| `InitProcedureSharedLookupTables` | `0x200037b0` | 198 B | **MATCH** (198/198 masked, 68B reloc) |
| `OGLWaterProcedure::WriteWaterProcedureHeightSample` | `0x200039c0` | 38 B | **MATCH** (38/38 masked, 4B reloc) |
| `OGLWaterProcedure::ResetWaterSimulationState` | `0x20003c70` | 77 B | **MATCH** (77/77 raw!) |
| `DispatchWaterSimulationKernel` | `0x20005990` | 95 B | **MATCH** (95/95 masked, 40B reloc) |
| `IgnoreTextureProcedureResetStub` | `0x20005aa0` | 3 B | **MATCH** (3/3 raw!) |
| `OGLSparksProcedure::WriteSparkProcedurePixel` | `0x20007190` | 40 B | **MATCH** (40/40 masked, 4B reloc) |
| `OGLSparksProcedure::ResetSparkProcedureFlag` | `0x200071c0` | 24 B | **MATCH** (24/24 raw!) |

### `src/RendOGL/qgl_log.cpp` (502 / 502 matched — 43,229 / 43,229 B exact)

Complete contiguous OpenGL/WGL call-logging unit (`0x20060a80..0x2006bf01`):
- 497 `__stdcall` `LogGl*` / `LogWgl*` wrappers (485 straight logging/forwarding wrappers + 12 GLenum `switch` wrappers, preserving original binary quirks such as `LogWglCreateLayerContext` `RET 4`, `LogGlMultiTexCoord2fvARB` `RET 0xc`, and `LogGlClearDepth` logging `double` with `0x%x`).
- 4 enum-name helpers: `GetGlCapabilityName` (`0x20061cd0`, 419 B), `FormatGlListModeName` (`0x200637c0`, 80 B), `FormatGlPixelTypeName` (`0x20063a40`, 133 B), `FormatGlFenceConditionName` (`0x20066910`, 67 B).
- `SetOpenGLCallLoggingEnabled` (`0x20067f10`, 16,369 B) — saves, hooks, and restores all 500 OpenGL/WGL dispatch pointers.

See [progress.html](https://c0rn3j.github.io/Shine-rust/decomp/progress.html) for the full per-function table.
