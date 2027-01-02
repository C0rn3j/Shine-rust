# Matching Decompilation: RendOGL.dll, ShineEng.dll, RendD3D8.dll, ShineMap.exe (`shine-rust/decomp/`)

<p align="center">
	<a href="https://c0rn3j.github.io/Shine-rust/decomp/progress.html">
		<img src="https://c0rn3j.github.io/Shine-rust/decomp/progress.svg" alt="Matching C++ decompilation progress"><br>
		Decompilation progress: matched functions, code bytes, and translation units
	</a>
</p>

Experimental 1:1 matching C++ reconstruction harness. Targets (each configured in `config/<name>_symbols.json`):

| Target | Binary | SHA-256 |
|---|---|---|
| `RendOGL` | `Bin/RendOGL.dll` | `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493` |
| `ShineEng` | `Bin/ShineEng.dll` | `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70` |
| `RendD3D8` | `NMG/HTT/Bin/RendD3D8.dll` | `61ea2d2a7003d635a9269e87a6833f8ca8d45c088b793e6d203ce17950f90d06` |
| `ShineMap_v50` | `Shine-archive/tools/ShineTools_extracted/ShineMap.exe` | `de64f7d6fa57af0334c9e018584a3d690aeffa571025c70e199c91dcb009d6f0` |
| `ShineMap_v51` | `Bin/srad/ShineRadiant/ShineMap.exe` | `3d07660b6ff2bed62339d51d4eab8c3173e5e79d486fd9b25e2df6d6035dac02` |

Objects are built to `build/<Target>/<unit>.obj`. `src/ShineEng/net_msg.cpp` covers CNet bit-packed message I/O. `src/RendD3D8/math_util.cpp` shares all 14 functions with RendOGL, including `InvertMatrix4x4` at D3D8 `0x20002320`.

### Shared renderer functions

`src/RendD3D8/` includes the corresponding `../RendOGL/*.cpp` units where the two DLLs share code. This preserves the VC6 compilation context and gives D3D8 its own objects and dependency stamps. Only the functions listed in [rendd3d8_symbols.json](config/rendd3d8_symbols.json) are assigned D3D8 addresses. Other functions and data emitted by those includes can be OpenGL-specific. Rebuild and diff **both** targets when editing a shared unit.

The D3D8 totals in `progress.json` measure the selected function ranges after COFF relocation masking. D3D8 has no independent PE linker or standalone operand verifier. See [renderer differences](../docs/D3D8-DIFFERENCES.md) for examples of shared code and differing operands.

Both ShineMap targets cover brush geometry, winding helpers, curve vertex UVs and BSP portal traversal. The versioned units share geometry code in `src/ShineMap/`; v51 includes the v50 curve and portal implementations with its own BSP node layout. See [compiler notes](../docs/ShineMap-compiler.md#winding-geometry) and `progress.json` for the individual matches.

## Layout

```text
decomp/
├── .gitignore                  # ignores tools/, build/, *.obj
├── AGENTS.md                   # matching decomp workflow rules
├── MSVC6-BEHAVIOR.md           # living VC6 compiler behavior reference
├── tools/                      # gitignored: msvc6.4/, msvc6.5/, wineprefix/
├── config/
│   ├── rendogl_imports.txt     # import table ordering and hints
│   ├── rendogl_literals.json   # COFF literal addresses and per-site overrides
│   └── rendogl_symbols.json    # target binary, units, compiler flags, VA ranges
├── include/
│   ├── ogl_array.h             # shared TArray storage and lifetime
│   ├── ogl_color.h             # four-channel float colors and named entries
│   ├── ogl_combiner_errors.h   # NV combiner diagnostics
│   ├── ogl_driver.inc          # ordered GL/WGL groups, exports and logging slots
│   ├── ogl_fan.h               # common 2D and 3D queue header
│   ├── ogl_named_colors.inc    # script color dictionary and sentinel
│   ├── ogl_proc.h              # texture procedure structs & vtable (VC6 size checks)
│   ├── ogl_quantize.h          # color quantization structs (VC6 size checks)
│   ├── ogl_random.h            # procedural tree random generator
│   ├── ogl_resfile.h           # resource file cache/handle structs (VC6 size checks)
│   ├── ogl_runtime.h           # allocator, engine callbacks and exception frames
│   ├── ogl_shader_eval.h       # shader/deform/fog batch structs (VC6 size checks)
│   ├── ogl_smd.h               # SMD model, bone, alias group, and TArray structs
│   └── ogl_types.h             # typedefs, OGLPlane, OGLVec3, OGLTransformDecomposition
├── src/RendOGL/
│   ├── allocator.cpp           # renderer and procedure allocation (4 functions)
│   ├── *_registry.cpp          # renderer registry startup and shutdown
│   ├── branch_params.cpp       # procedural tree settings (13 functions)
│   ├── color.cpp               # color arithmetic and clamping (6 functions)
│   ├── color_quantize.cpp      # median-cut color quantization unit (16 functions)
│   ├── combiner_*.cpp          # error collection and lifetime (8 functions)
│   ├── curve_grid.cpp          # vertex averaging and grid transpose
│   ├── fan_*.cpp               # 2048-entry 2D and 3D queues
│   ├── gl_driver.cpp           # driver loading, logging, lookup and errors (12 functions)
│   ├── math_util.cpp           # math/matrix/plane helper unit (14 functions)
│   ├── names.cpp               # interned name table (12 functions)
│   ├── path_util.cpp           # path, formatting and file-length helpers (7 functions)
│   ├── proc_base.cpp           # texture procedure & water/spark helpers
│   ├── procedure_*.cpp         # registry, constructors, buffers, scheduling and input
│   ├── qgl_log.cpp             # OpenGL/WGL call-logging wrappers & toggle (502 functions)
│   ├── random_*.cpp            # procedural generator and random tree
│   ├── resource_file.cpp       # resource file cache/lookup/LZSS helpers (23 functions)
│   ├── script_values.cpp       # script scalars, vectors and named colors (10 functions)
│   ├── shader_eval.cpp         # shader waveform/lighting/deform/fog batch eval (37 functions)
│   └── smd_util.cpp            # SMD model bone/group & TArray helpers (39 functions)
├── progress.json               # versioned match snapshot (feeds decomp/progress.html)
├── scripts/
│   ├── build.py                # compiles units with MSVC 6.0 SP4/SP5 under Wine
│   ├── diff_func.py            # relocation-masked byte matcher (dir32/REL32/DISP32)
│   ├── link_rendogl.py         # place renderer COFF sections and check the PE
│   ├── rendogl_pe.py           # renderer PE layout, headers, imports and export
│   └── verify_rendogl.py       # check function operands at original addresses
└── build/                      # gitignored: compiled COFF .obj files
```

## Toolchains

From the PE Rich headers (`2001-11-16` builds, plus earlier `ShineMap.exe` releases):
- **`msvc6.0`** (`CL.EXE` `12.00.8168`, `C2.DLL` `12.00.8168`, `LINK.EXE` `6.00.8168`) — compiler for `ShineMap_v50.exe` (55 C++ objs, 143 C objs).
- **`msvc6.4`** (`CL.EXE` `12.00.8804`, `C2.DLL` `12.00.8799`, `LINK.EXE` `6.00.8447`) — primary compiler for `RendOGL.dll` (85 C++ objs), `ShineEng.dll` (285 C++ objs), `RendD3D8.dll` (71 C++ objs), and `ShineMap_v51.exe` (66 C++ objs).
- **`msvc6.5`** (`CL.EXE` `12.00.8804`, `C2.DLL` `12.00.8966`, `LINK.EXE` `6.00.8447`) — matches the 7 SP5 C++ objs in `RendOGL.dll`.

Extract `msvc6.0.tar.gz`, `msvc6.4.tar.gz`, and `msvc6.5.tar.gz` into `decomp/tools/msvc6.0/`, `decomp/tools/msvc6.4/`, and `decomp/tools/msvc6.5/` (gitignored).

## Usage

From `shine-rust/decomp/`:

```sh
python3 scripts/build.py --no-warm            # all targets
python3 scripts/build.py --target ShineEng --no-warm
python3 scripts/verify_shineeng.py             # resolve COFF fixups at original VAs
python3 scripts/verify_rendogl.py
python3 scripts/link_rendogl.py --partial      # compare all assigned file bytes
python3 scripts/diff_func.py                  # all targets
python3 scripts/diff_func.py --target RendD3D8 -v
python3 scripts/diff_func.py --write-progress # updates all targets in progress.json
```

`--target` accepts `RendOGL`, `ShineEng`, `RendD3D8`, `ShineMap_v50`, `ShineMap_v51` or `all` (default); `--config <path>` still selects one config file.

Pass `--verbose` / `-v` to `diff_func.py` to dump full hex on mismatches. `--write-progress` updates `decomp/progress.json` (used to generate `decomp/progress.html` and `decomp/progress.svg`).

### ShineEng verification

The independent link reproduces **1,843,200/1,843,200 bytes** and
**57,762/57,762 HIGHLOW sites**, including the complete relocation directory.
All 5,712 configured functions match. See the [ShineEng handoff](../docs/SHINEENG-DECOMP-HANDOFF.md)
for the inferred data extents and compiler evidence.

Run the full check from `decomp/` after a source edit:

```sh
python3 scripts/check_parity.py --target ShineEng
```

This rebuilds changed units, compares all functions, verifies operands and
links the whole DLL in memory. It stops on the first failed stage. Add `--force`
to recompile every unit, or set `DECOMP_BUILD_DIR` for an isolated build.
The individual commands below also show how to save a verified DLL.

[`verify_shineeng.py`](scripts/verify_shineeng.py) uses the COFF reader and
byte comparison in `verify_rendogl.py` with the [engine address map](config/shineeng_addresses.json).
It resolves each object's local VC6 helper symbols separately, checks pooled
literals, and compares the `.CRT$XCU` entries in unit order against the original
initializer table. It also checks the PE `HIGHLOW` sites in the verified
code, exception records, initialized data and initializer table against
the absolute COFF relocations. Shared literals count once in linked data
coverage. Overlapping function or unwind code ranges fail verification.

[`link_shineeng.py`](scripts/link_shineeng.py) places the rebuilt COFF
sections, including their compiler alignment and pooled literals, into a
separate file image. It uses the [import manifest](config/shineeng_imports.txt),
`ShineEng.def`, the VC6 linker DOS stub and the project icon to regenerate
the PE headers, imports, exports and resources. The link stage runs without
reading `Bin/ShineEng.dll`. The comparison stage then checks every assigned
byte and base relocation against that reference. The linker aligns pooled
strings and static guard names to four bytes with zeros. Between `.text$x`
handlers it aligns to 16 bytes with `INT3`, stopping at the virtual end
of `.text`. Separate data contributions use the alignment encoded in their
COFF section headers, reduced when a symbol starts partway through a section.

The two i386 compiler helpers `__chkstk` and `__allmul` come from
`vc98/lib/msvcrt.lib` in `VS6sp61.cab` (Visual Studio 6 Service Pack 6).
Place this library in `tools/shineeng-crt/msvcrt.lib` or pass its path
with `--crt-library`. The expected library SHA-256 is
`3efc3ddf045a459a2b6403f0b821be2cb7c316ffca67dddddb346cea7a9e4f63`.
The linker selects the two members by public symbol and links their
complete code sections. They contribute to file coverage separately from
the C++ function count. Partial links can run without the library.

```sh
python3 scripts/build.py --target ShineEng
python3 scripts/diff_func.py --target ShineEng --only-diffs
python3 scripts/verify_shineeng.py
python3 scripts/link_shineeng.py --output build/ShineEng/ShineEng.dll
python3 scripts/test-link-shineeng.py
```

For a development link, use `--partial --gaps <new-file>` in place of `--output`.
Ranges are half-open **file offsets**.
Unassigned bytes remain gaps even when the reference byte happens to be
zero. File coverage includes section alignment and reserved space. The
relocation directory remains unassigned until enough sites are available
to construct it. Without `--partial` the tool fails on any gap.
`--output build/ShineEng/ShineEng.dll` requires a complete byte-for-byte
match and refuses to overwrite a file. Omit `--output` to repeat verification.

The [registration units](src/ShineEng/registration/) use `/GX` for the
exception-aware CRT array iterators. VC6 numbers its `_$E` helpers locally;
changing declarations can renumber them. Verify the constructor, cleanup
and guard references before updating any symbol mappings. See
[startup analysis](../docs/STARTUP-RE.md#static-registration-before-engine-startup).

> Note: `build.py` redirects `wineserver -p` stdio to `DEVNULL` and enforces a 30s timeout on `wine CL.EXE` so headless runs cannot hang on inherited pipes. Pass `--no-warm` for single-unit compiles if you don't want a persistent `wineserver`.

## Current Status (`/nologo /c /O2 /G5`, `msvc6.4`)

**RendOGL:** **1,465 / 1,549** tracked functions matched | **270,495 / 332,525** bytes in matched functions (81.3%) | **299,944 / 332,525** masked bytes (90.2%).

The independent partial link reproduces **468,536 / 868,352** file bytes and **18,721 / 29,708** HIGHLOW sites. There are 401 unassigned ranges.

The matcher compares COFF function bodies with relocation operands masked. For protected routines, the ranges include contiguous catch handlers. The Ghidra inventory counts those handlers separately. Neither metric establishes byte equality of a linked DLL.

After rebuilding, run `python3 scripts/verify_rendogl.py` to check matched functions at the original addresses. Only the individual addresses in `PENDING` are skipped. `--all` includes unfinished functions and exits nonzero while any comparison fails. `--unit qgl_log` checks every function in a single unit. The verifier resolves COFF calls, local labels, jump tables, imports and globals, checks literal contents at the addresses used in the DLL, and compares mapped VC6 handler thunks, FuncInfo records and SEH scope tables separately. It checks rebasing sites against the PE HIGHLOW directory using `pe_relocations.py`.

`link_rendogl.py` constructs a sparse PE from the objects, layout manifests and toolchain metadata before opening the reference for comparison. It generates the headers, six section descriptors, nine DLL import lists, import jumps and export directory. The unprefixed `data` section maps RVA `0x580000` to file offset `0xaf000`; `.reloc` starts at file offset `0xc0000`. Literal placement uses decorated symbols with site overrides for duplicate strings. `--partial --gaps <new-file>` writes unassigned file ranges as JSON. The relocation directory requires the complete set of fixups. `--output <new-file>` refuses to write a DLL until every byte and all 29,708 HIGHLOW entries agree. Run `python3 scripts/test-verify-rendogl.py` and `python3 scripts/test-link-rendogl.py` for regression tests.

### Renderer startup and shared data

The only named export is `PackageRenderConstructor` (ordinal 1, `0x2007c570`). `factory.cpp` and `renderer_core.cpp` reproduce allocation, initialization and cleanup. The verifier checks the export definition, four lightmap slots and both 87-slot renderer tables. For pending methods it resolves names against `progress/RendOGL-vtables.csv`; a verified table does not imply a verified implementation of each entry. `renderer_cvars.cpp` defines 131 descriptors in storage order and visits them in registration order. Their 5,240 data bytes include 262 pointers to checked string literals.

The verifier resolves the 26 `.CRT$XCU` pointers in `crt_order` and compares the complete table, including the two null sentinels, at `0x2009c000`. VC6 `/Ob2` combines construction and exit registration for the early registries. The later resource and name arrays have separate helpers. The particle collision vector is the inferred owner of the empty initializer at `0x2002d490`; its single `ret` cannot identify the type. Several destructors share an address; the verifier checks the folded copies separately and counts the function once.

`renderer_crt_start.cpp` and `renderer_crt_arrays.cpp` compile the shared VC6 runtime source with `/O1 /G5 /Gy`. The renderer's `DllMain` disables thread callbacks on process attach when there is no raw entry callback. The three SEH tables at `0x200957b0`–`0x200957db` reference labels inside the array routines. The unwind filter uses the parent's EBP, and its C++ exception path jumps through the `terminate` import. `renderer_rtti.cpp` uses `/GR` to emit the `type_info` hierarchy, locator and deleting destructor. `link_rendogl.py` selects the complete 47-byte `__chkstk` section at `0x2008b680` from the same VC98 SP6 archive as ShineEng (`tools/shineeng-crt/msvcrt.lib` or `--crt-library`). A partial link without that library leaves the range unassigned.

### Scene status and procedural meshes

`scene_status.cpp` reproduces eight status overlays. Passing each counter by reference keeps the load after the preceding draw. The strip mesh, detail mesh and branch have separate 16-, 16- and 29-slot vtables. `procedural_mesh.cpp` reproduces their two mesh lifetimes, append routines and batch counters. The branch root, visibility queue, client object allocation, destruction and child display-list dispatch verify at their original addresses. The recursive builder, tip geometry, quaternion conversion, branch construction, parser, rebuild and immediate quad drawing remain pending. See [procedural trees](../docs/OPENGL-STRUCT-RE.md#procedural-trees) for the script parameters and mesh layout.

### Particle effects and patch helpers

`ogl_particle.h` separates the 664-byte clone copy from the pool pointers and frame stamp. The verifier checks the spray's 16 virtual slots, seven parser tables, pool initialization, allocating clone, destruction, stage defaults, movement stages, collision handling, culling and point/line drawing. The copy constructor, collision parser, motion, spawn, billboard drawing and once-per-frame update still differ. The patch-grid transpose, plane comparison, winding bounds and IPL resize helper match. Grid subdivision, coincident-row removal and software resampling remain pending.

`names.cpp` reproduces the predefined `None` entry, sentinel and reflected CRC-32 table. The verifier compares their 1,176 bytes and both double constants used by `random_fraction.cpp`. Separate compilation keeps the two x87 divisions and the calls from `random_tree.cpp`. Both lazy child allocations have exception cleanup paths that call the renderer's `operator delete`.

`OGLCombinerErrorList::AppendLine` passes only the line number to `sprintf` despite the additional `%s` in the format string. This reproduces the call at `0x20053e28`; using this routine can read an unintended pointer.

### Renderer state, lightmaps and NVIDIA scripts

`nvidia_buffers.cpp` covers the NVIDIA allocation path and the system-memory fallback at `0x2006f5f0`. The fallback advances an unaligned cursor and aligns each published array to 32 bytes. Both paths initialize seven 1,024-entry wave tables, two random tables, the square-root fog table and 35 shader dispatch slots. Sine and cosine include both endpoints (`i / 1023`); the sawtooth uses `i / 1024`.

`renderer_draw.cpp`, `texture_state.cpp`, `pbuffer.cpp`, `lightmap.cpp`, `light_styles.cpp` and `material_lookup.cpp` match at their original addresses. The verifier checks the six filter records, including their name pointers, and the 3×3 mipmap shift table. The model-loading flag conversion, video pixel upload and both RGBA mipmap loops still differ. The lightmap style update itself remains external.

`nv_commands.cpp` reproduces script selection, redirection of 12 active GL slots, command recording and replay. `nv_texture.cpp` and `nv_stages.cpp` reproduce the instruction and stage arrays, validation, padding and dispatch, including three switch tables. `nv_lexer.cpp` shares scanner operations between both languages. Its two refill routines still differ; NVIDIA tokenization and parsing remain external. The verifier checks 12,558 bytes of scanner tables.

`program_lookup.cpp`, `pixel_shader.cpp` and `vertex_program.cpp` reproduce registry lookup, static command recording, dynamic dispatch, NV program upload and parameter binding. The vertex script parser and vertex program destructor still differ. The verifier checks five program vtables, two parameter component vtables and the folded interface stubs. The effector script units cover token extraction, waveforms, vertex deformations, light styles, two-sided materials and texture-coordinate modifiers. Their keyword comparisons include token IDs, literal pointers, terminators and rebasing sites.

`word_map.cpp` reproduces the script index's hash buckets and checked arrays. `map_name.cpp` and `texture_layers.cpp` share the texture sequence representation. The wildcard loader matches, including its resource-path choices. The numbered loader, sequence parser, index builder and several layer operations still differ.

### Models and animation

The verifier checks the 26-slot base, inline brush and SMM model tables and the 16-slot client effect and flare tables. The animation units share four action slots, per-bone tracks and runtime keys through `ogl_animation.h`. Forward and reverse playback, event dispatch, completion callbacks, root translation and the model action wrappers match. `smd_events.cpp` matches action opening in both renderers, including the two blend-mode switch tables. `smd_text.cpp` includes seven checked keyword arrays. The top-level animation script parser, parameter, keyframe and alias-list parsers match, as do all five binary record loaders and the section loader in `sma_records.cpp`. Track finalization, alias-group parsing and resource cleanup still have differences. Pose blending remains external.

`smm_lifetime.cpp`, `smm_blend.cpp` and `smm_visibility.cpp` reproduce SMM construction and cleanup, compressed vertex blending, LOD selection, frustum culling and queue submission. `delete[] mesh` emits deleting-destructor flag 3. The culler retains the unreachable two-frame bounds calculation. Intermediate scale and axis sums control VC6's x87 scheduling. SMM loading and batch emission remain external.

### Views and BSP traversal

`bsp_load.cpp`, `bsp_nodes.cpp` and `bsp_atlas.cpp` match all eleven routines, including the static lightmap upload's catch handlers. Their shared `OGLBspModel` is 628 bytes. The node and leaf loaders reserve six and seven extra entries respectively. `flare_emit.cpp` and both depth helpers verify, as does the 16-slot flare instance table. The projected sprite queue still differs.

`bsp_visibility.cpp` matches leaf lookup, zero-run decompression and cluster PVS and PHS retrieval.

`bsp_postload.cpp` matches the post-load wrapper and face auxiliary allocation. `surface_lifetime.cpp`, `surface_queue.cpp` and `world_elements.cpp` cover face, curve, world-model and sky-zone lifetimes and visibility paths. The verifier checks all four tables and the SMM mesh table. The face and curve clones shallow-copy their owned pointers. The matrix transform returns the full vertex count even when the caller's limit stops the loops early. The inline brush traversal still differs. See [renderer structures](../docs/OPENGL-STRUCT-RE.md) for the culling and light-mask behavior.

`bsp_leaf.cpp`, `bsp_walk.cpp` and `bsp_world.cpp` match all three traversal paths, including light-mask splitting and visibility stamps. The PVS update, frame orchestration, view overlay, render-key sorting and some frustum and viewport calculations still differ. `ogl_scene_entry.h` shares the 0x46c-byte scene entry across SMD, shader and renderer code; `ogl_render_key.h` declares the common 65,536-entry render queue.

### `src/RendOGL/color.cpp` and `script_values.cpp` (16 / 16 matched — 5,597 B)

VC6 emits the named color initializer (`0x20083b30`) as `_$E1`. It inlines the first 37 entries and calls constructors for the rest. The `char*` label type affects that cutoff. `ParseNamedOrNumericColor` (`0x20084af0`) scales only RGB for a named color and clamps only numeric inputs. Its comparison includes the four switch targets after the return.

### `src/RendOGL/gl_driver.cpp` and `path_util.cpp` (19 / 19 matched — 24,428 B)

`InitializeWindowsOpenGLContext` (`0x2005aea0`, 1,513 B + 53 B catch, `mfInitGLContext`) and `OpenGLDetectExtensionsAndHardwareEffectorModes` (`0x2005f020`, 2,420 B) complete the GL driver setup and extension-gating paths. `mfInitGLContext` uses Unreal 224v's `DescribePixelFormat` enumeration loop with Shine's WGL/GDI branch; `0x2005f020` preserves the copy-paste `GL_NV_vertex_program not found` log on missing `GL_NV_texture_rectangle`.

`LogWindowsPixelFormat` (`0x2007a0f0`) matches 923 bytes of main code and 53 bytes of catch handlers. Unreal 224v's `OpenGLDrv/Src/OpenGL.cpp:611` provides the flag order and buffer layout. Shine selects WGL or GDI using `windows_display.driver_kind` and changes the log formatting. VC6 puts the empty string used to initialize the buffer in `.bss` at `0x2021469c`.

`gl_driver.cpp` uses `/GX` for VC6 exception handling. `ogl_driver.inc` supplies 36 groups and 500 export names in lookup order to both `OpenGLResolveCoreAndExtensionFunctions` (`0x2005b640`) and `UnloadOpenGLLibrariesAndClearFunctions` (`0x20059fc0`). Its wrapper names select the active slots shared with `qgl_log.cpp`, including distinct GDI and WGL exports. The loader calls the path helpers with C++ linkage; `CopyPathBeforeExtensionLikeDot` takes its source first.

### `src/RendOGL/math_util.cpp` (14 / 14 matched — 3,930 B)

| Function | VA | Size | Result |
|---|---:|---:|---|
| `ExtractMatrixTransformComponents` | `0x20001970` | 168 B | **MATCH** (168/168 masked, 8B reloc) |
| `FindBestNormalTableIndex` | `0x20001a20` | 89 B | **MATCH** (89/89 masked, 8B reloc) |
| `RotateVectorAroundAxis` | `0x20001a80` | 609 B | **MATCH** (609/609 masked, 28 B reloc) |
| `SubtractScaledAxisComponent` | `0x20001cf0` | 137 B | **MATCH** (137/137 masked, 4B `dir32` reloc) |
| `BuildPerpendicularVectorCandidate` | `0x20001d80` | 197 B | **MATCH** (197/197 masked, 12B `dir32`/`REL32` relocs) |
| `MultiplyMatrix3x3` | `0x20001e50` | 231 B | **MATCH** (231/231 raw!) |
| `ClassifyBoundsAgainstPlane` | `0x20001f40` | 552 B | **MATCH** including the switch table |
| `FindPositiveUnitNormalAxis` | `0x20002170` | 71 B | **MATCH** (71/71 masked, 12B `dir32` relocs) |
| `SetPlaneNormalSignBits` | `0x200021c0` | 51 B | **MATCH** (51/51 masked, 4B `dir32` reloc) |
| `RoundUpPowerOfTwoPositive` | `0x20002200` | 41 B | **MATCH** (41/41 raw!) |
| `InvertMatrix4x4` | `0x20002230` | 1354 B | **MATCH** (1354/1354 masked, 36 B reloc) |
| `MultiplyMatrix4x4` | `0x20002780` | 168 B | **MATCH** (168/168 raw!) |
| `OGLVec3::SetThreeWordComponents` | `0x20002830` | 25 B | **MATCH** (25/25 raw!) |
| `AnglesToDirectionVectors` | `0x20002850` | 237 B | **MATCH** (237/237 masked, 20B reloc) |

### Texture procedures (`proc_base.cpp` and `procedure_*.cpp`)

`ogl_proc.h` models the base, animated, water, water warp, WaterPhong, glass and sparks classes. `procedure_lifetime.cpp` emits the seven virtual tables (101 slots, 404 bytes), ordinary destructors and deleting destructors. The verifier resolves each slot and checks its HIGHLOW entry. The shared constructor definitions are compiled with exceptions for lifetime handling and without `/GX` in `procedure_init.cpp` for the derived water and sparks constructors. The table below covers the base helpers and associated lifetime routines.

`AllocTextureProcedureByType` (`0x20002b80`) matches across 916 bytes, including both switches and the catch blocks. Limiting VC6 inlining depth at the water constructor preserves the call to `0x200036e0` in the water-base case. The glass case inlines that constructor and passes the object in ECX to `InitProcedureSharedLookupTables`. The shared label switch is also used for lookup and formatting. See [water and glass behavior](../docs/WATER-AND-PARTICLES-RE.md) for the input, schedule and lookup-table details.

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

### Image loading (`image.cpp`, `image_formats.cpp`, `jpeg.cpp`, `pcx.cpp`, `png.cpp`, `targa.cpp`)

The base class, format probe and derived destructors match at their original addresses. The verifier checks the nine single-slot vtables at `0x20095780` using the COFF weak aliases for the deleting destructors. The probe requires C++ linkage under `/GX` to emit the eight unwind actions. The separate array allocation and release routines at `0x20004a90` and `0x200048c0` serve both the image loaders and the quantizer.

The TIFF, DDS, JPEG, PNG and Targa constructors, BMP probe, PNG read callback and four Targa helpers match. `/EHsc-` keeps the TIFF raster spill separate from the constructor's saved `this` pointer. The PNG constructor's two `_setjmp` calls reference the same exception data as its unwind handler.

`dds.cpp` matches the shared reader, allocation, surface-size helpers and DXT palette builders. `dds_texture.cpp` matches the shared cursor; its texture conversion differs in one addressing byte. The mip-level and surface decoders remain external. `proc_trig.cpp` matches table acquisition and quadrant lookup, including the switch table. Interpolation still differs in the scheduling of its stack allocation.

### `src/RendOGL/color_quantize.cpp` (17 / 17 matched — 3,054 B)

The average uses a separate sum for each channel. `pop edi` changes ESP between the two `[esp+0x18]` loads, so the load at `0x20088002` reads `sumG`. The histogram and palette mapping both use a local source cursor. The palette mapper also keeps a separate countdown variable.

| Function | VA | Size | Result |
|---|---:|---:|---|
| `InitializeColorQuantizationHistogram` | `0x200869f0` | 53 B | **MATCH** (53/53 masked, 20B reloc) |
| `FreeColorQuantizationBuffers` | `0x20086a30` | 69 B | **MATCH** (69/69 masked, 36B reloc) |
| `AccumulateRgb565ColorHistogram` | `0x20086a80` | 213 B | **MATCH** (213/213 masked, 20B reloc) |
| `ComputeQuantizationBoxWeightedExtent` | `0x20087840` | 101 B | **MATCH** (101/101 raw!) |
| `CountQuantizationBoxHistogram` | `0x200878b0` | 187 B | **MATCH** (187/187 masked, 4B reloc) |
| `OGLQuantizationBox::TrimQuantizationBoxRedMinimum` | `0x20087970` | 206 B | **MATCH** (206/206 masked, 4B reloc) |
| `OGLQuantizationBox::TrimQuantizationBoxRedMaximum` | `0x20087a40` | 211 B | **MATCH** (211/211 masked, 4B reloc) |
| `OGLQuantizationBox::TrimQuantizationBoxGreenMinimum` | `0x20087b20` | 211 B | **MATCH** (211/211 masked, 4B reloc) |
| `OGLQuantizationBox::TrimQuantizationBoxGreenMaximum` | `0x20087c00` | 211 B | **MATCH** (211/211 masked, 4B reloc) |
| `OGLQuantizationBox::TrimQuantizationBoxBlueMinimum` | `0x20087ce0` | 213 B | **MATCH** (213/213 masked, 4B reloc) |
| `OGLQuantizationBox::TrimQuantizationBoxBlueMaximum` | `0x20087dc0` | 213 B | **MATCH** (213/213 masked, 4B reloc) |
| `OGLQuantizationBox::ComputeQuantizationBoxAverageColor` | `0x20087ea0` | 405 B | **MATCH** (405/405 masked, 4B reloc) |
| `CompareByteEntryWeightDesc` | `0x20088040` | 56 B | **MATCH** (56/56 masked, 4B reloc) |
| `MapPixelsToQuantizedPalette` | `0x20088080` | 528 B | **MATCH** (528/528 masked, 32B reloc) |
| `QuantizeImagePixels` | `0x20088630` | 118 B | **MATCH** (118/118 masked, 28B reloc) |
| `OGLByteRGBA::SetRgbColorOpaque` | `0x200886c0` | 29 B | **MATCH** (29/29 raw!) |
| `InitializePaletteDistanceGrid` | `0x2008b5e0` | 30 B | **MATCH** (30/30 raw!) |

### `src/RendOGL/resource_file.cpp` (23 / 23 matched — 1,492 B)

The eight cache slots contain a `TArray` at `+0x40c`. Its inline `Count` and `Free` calls reproduce the load and store order. Defining the global array with `/GX` emits the four CRT helpers at `0x20084e20..0x20084e77`. LZSS tests the old input count and increments it even when a read fails.

| Function | VA | Size | Result |
|---|---:|---:|---|
| `ResourceFileFallbackOpenStub` | `0x20084e10` | 3 B | **MATCH** (3/3 raw!) |
| Cache initialization, array construction, registration and destruction | `0x20084e20`, `0x20084e30`, `0x20084e50`, `0x20084e60` | 73 B | **MATCH** |
| `ResetResourceCacheEntryHeader` | `0x20084e80` | 23 B | **MATCH** (23/23 raw!) |
| `OGLResourceCacheEntry::DestructResourceCacheEntry` | `0x20084ea0` | 49 B | **MATCH** (49/49 masked, 4B reloc) |
| `OGLResourceFileHandle::ReleaseResourceFileHandle` | `0x20085020` | 77 B | **MATCH** |
| `ClearResourceFileCache` | `0x20085070` | 129 B | **MATCH** |
| `OGLResourceFileHandle::GetResourceFileError` | `0x20085180` | 13 B | **MATCH** (13/13 raw!) |
| `OGLResourceFileHandle::GetResourceFileCacheEntry` | `0x20085190` | 18 B | **MATCH** (18/18 masked, 4B reloc) |
| `CloseResourceFileCacheEntry` | `0x20085510` | 160 B | **MATCH** |
| `OGLResourceFileHandle::FindResourceEntryOrSetError` | `0x200855b0` | 125 B | **MATCH** (125/125 masked, 16B reloc) |
| `OGLResourceFileHandle::FindResourceEntry` | `0x20085630` | 98 B | **MATCH** (98/98 masked, 8B reloc) |
| `OGLResourceFileHandle::LoadResourceEntryByName` | `0x20085910` | 25 B | **MATCH** (25/25 masked, 8B reloc) |
| `OGLResourceFileHandle::ReadResourceEntryByNameIntoBuffer` | `0x20085b50` | 32 B | **MATCH** (32/32 masked, 8B reloc) |
| `OGLResourceFileHandle::ReadResourceEntryChunkByName` | `0x20085ce0` | 32 B | **MATCH** (32/32 masked, 8B reloc) |
| `OGLResourceFileHandle::GetCachedResourceEntryBuffer` | `0x20085d00` | 80 B | **MATCH** (80/80 masked, 12B reloc) |
| `OGLResourceFileHandle::GetCachedResourceEntryBufferByName` | `0x20085d50` | 25 B | **MATCH** (25/25 masked, 8B reloc) |
| `OGLResourceFileHandle::GetResourceEntryLength` | `0x20085d70` | 89 B | **MATCH** (89/89 masked, 12B reloc) |
| `OGLResourceFileHandle::GetResourceEntryLengthByName` | `0x20085dd0` | 25 B | **MATCH** (25/25 masked, 8B reloc) |
| `DecompressResourceLzssSharedState` | `0x20085df0` | 372 B | **MATCH** (372/372 masked, 88B reloc) |
| `DecompressResourceLzss` | `0x20085f70` | 44 B | **MATCH** (44/44 masked, 20B reloc) |

### `src/RendOGL/shader_eval.cpp` (29 / 37 matched — 7,130 / 11,009 B exact)

Covers the contiguous waveform, specular/directional lighting, vertex color, deform, texcoord, and fog batch evaluation cluster at `0x20041e30..0x20044f8b` (skipping `DeformVerticesAlongNormalsWave` at `0x200432f0`). Preserves the original engine bug in `ApplyAlphaGenWaveformToBatchColors` (`dst = base + offset + 3; dst[3] = a;`) and merges Ghidra's split `0x20044250` + `0x20044260` into `TransformVertexTexcoords` (96 B).

| Function | VA | Size | Result |
|---|---:|---:|---|
| `EvaluateEffectorWaveformAtGlobalTime` | `0x20041e30` | 532 B | **MATCH** (532/532 masked, 184B reloc; incl. jump table) |
| `EvaluateEffectorWaveformAtInput` | `0x20042050` | 1032 B | 717/1032 B (69.5%) — branch layout WIP |
| `ComputeVertexSpecularAlpha` | `0x20042460` | 420 B | **MATCH** (420/420 masked, 104B reloc) |
| `ComputeVertexSpecularAlphaWithPointLights` | `0x20042610` | 547 B | **MATCH** (547/547 masked, 148B reloc) |
| `AccumulatePointLightSpecularAlpha` | `0x20042840` | 605 B | 212/605 B (34.0%) — WIP |
| `ComputeVertexSpecularRgb` | `0x20042aa0` | 452 B | 309/452 B (68.4%) — stack layout WIP |
| `ComputeDirectionalVertexColor` | `0x20042c70` | 369 B | **MATCH** (369/369 masked, 84B reloc) |
| `ComputeDirectionalVertexColorVariant` | `0x20042df0` | 369 B | **MATCH** (369/369 masked, 84B reloc) |
| `BatchColorFillFromEntityRgba` | `0x20042f70` | 103 B | **MATCH** (103/103 masked, 28B reloc) |
| `BatchColorFillFromEntityRgbaZeroFlag` | `0x20042fe0` | 110 B | **MATCH** (110/110 masked, 28B reloc) |
| `BatchAlphaFillFromEntityAlpha` | `0x20043050` | 63 B | **MATCH** (63/63 masked, 24B reloc) |
| `BatchAlphaFillFromEntityOneMinusAlpha` | `0x20043090` | 69 B | **MATCH** (69/69 masked, 24B reloc) |
| `GenerateVertDecayAlpha` | `0x200430e0` | 245 B | 67/245 B (27.3%) — WIP |
| `ApplyRgbGenWaveformToBatchColors` | `0x200431e0` | 150 B | **MATCH** (150/150 masked, 52B reloc) |
| `ApplyAlphaGenWaveformToBatchColors` | `0x20043280` | 97 B | **MATCH** (97/97 masked, 32B reloc; preserves double `+3` bug) |
| `ApplyVertexWaveDeformPosition` | `0x20043800` | 205 B | **MATCH** (205/205 masked, 40B reloc) |
| `DeformVerticesAlongNormalsWaveWithTexcoords` | `0x200438d0` | 407 B | 291/407 B (71.5%) — stack alignment WIP |
| `DeformVerticesFromCenter` | `0x20043a70` | 324 B | 179/324 B (55.2%) — `FastSqrt` check WIP |
| `ComputeEnvironmentMapTexcoords` | `0x20043bc0` | 307 B | 97/307 B (31.5%) — WIP |
| `ComputeSphereMapModelviewTexcoords` | `0x20043d00` | 212 B | **MATCH** (212/212 masked, 64B reloc) |
| `ComputeSphereMapEntityAxisTexcoords` | `0x20043de0` | 219 B | **MATCH** (219/219 masked, 44B reloc) |
| `ApplyPositionWaveToTexcoords` | `0x20043ec0` | 205 B | **MATCH** (205/205 masked, 56B reloc) |
| `ScaleVertexTexcoords` | `0x20043f90` | 74 B | **MATCH** (74/74 masked, 20B reloc) |
| `ScrollVertexTexcoords` | `0x20043fe0` | 165 B | **MATCH** (165/165 masked, 36 B reloc) |
| `OffsetVertexTexcoords` | `0x20044090` | 90 B | **MATCH** (90/90 masked, 20B reloc) |
| `RotateVertexTexcoords` | `0x200440f0` | 213 B | 208/213 B (97.7%) — 5-byte scheduling diff |
| `StretchVertexTexcoords` | `0x200441d0` | 118 B | **MATCH** (118/118 masked, 44B reloc) |
| `TransformVertexTexcoords` | `0x20044250` | 96 B | **MATCH** (96/96 masked, 20B reloc; merges `0x20044250`+`0x20044260`) |
| `ApplyTwoPartFogAdditiveRgb` | `0x200442b0` | 145 B | **MATCH** (145/145 masked, 68B reloc) |
| `ApplyTwoPartFogAttenuationRgb` | `0x20044350` | 86 B | **MATCH** (86/86 masked, 36B reloc) |
| `ApplySinglePassFogVertexColors` | `0x200443b0` | 83 B | **MATCH** (83/83 masked, 36B reloc) |
| `ComputeBatchVertexFogFactors` | `0x20044410` | 601 B | 403/601 B (67.1%) — 1-slot stack shift WIP |
| `GenerateFogVertexTexcoords` | `0x20044670` | 652 B | 208/652 B (31.9%) — WIP |
| `LookupFogFactor` | `0x20044900` | 146 B | **MATCH** (146/146 masked, 56B reloc) |
| `AttenuateVertexRgbByFog` | `0x200449a0` | 523 B | **MATCH** (523/523 masked, 136B reloc) |
| `AttenuateVertexAlphaByFog` | `0x20044bb0` | 388 B | **MATCH** (388/388 masked, 120B reloc) |
| `AttenuateVertexRgbaByFog` | `0x20044d40` | 587 B | **MATCH** (587/587 masked, 144B reloc) |

### `src/RendOGL/smd_util.cpp` (39 / 39 matched — 2,465 B)

The SMD vertex and texcoord arguments have empty destructors. `/GX` still emits their unwind handlers. The 32-byte vertex assignment copies only seven words, leaving the final word untouched. The queue helper inlines separately for the primary and fallback geometry entries.

| Function | VA | Size | Result |
|---|---:|---:|---|
| `OGLSmdModel::ReturnOneSmdModelSlot` | `0x2001c320` | 8 B | **MATCH** (8/8 raw!) |
| `OGLSmdModel::GetSmdBoneGroupDamageFactor` | `0x2001c330` | 80 B | **MATCH** |
| `OGLSmdModel::GetSmdBoneGroupIndex` | `0x2001c380` | 41 B | **MATCH** (41/41 raw!) |
| `OGLSmdModel::AddSmdBoneGroupValue` | `0x2001c3b0` | 185 B | **MATCH** |
| `OGLSmdModel::AddAllSmdBoneGroupValues` | `0x2001c470` | 144 B | **MATCH** |
| `OGLSmdModel::GetSmdBoneGroupFlags` | `0x2001c500` | 61 B | **MATCH** |
| `OGLSmdModel::GetSmdBoneMaterialCount` | `0x2001c540` | 39 B | **MATCH** (39/39 raw!) |
| `TrimTArrayStride4` | `0x2001c570` | 88 B | **MATCH** (88/88 masked, 24B reloc) |
| `TrimTArrayStride16` | `0x2001c5d0` | 88 B | **MATCH** (88/88 masked, 24B reloc) |
| `TrimTArrayStride32` | `0x2001c630` | 88 B | **MATCH** (88/88 masked, 24B reloc) |
| SMD vertex and texcoord append | `0x2001c690`, `0x2001c740` | 290 B | **MATCH** |
| `OGLTArrayHeader::ReallocateTArrayStride44` | `0x2001c7c0` | 41 B | **MATCH** (41/41 masked, 8B reloc) |
| `OGLTArrayHeader::ReallocateTArrayStride12` | `0x2001c7f0` | 38 B | **MATCH** (38/38 masked, 8B reloc) |
| `InitializeSmdRenderElementBase` | `0x2001c820` | 20 B | **MATCH** (20/20 masked, 4B reloc) |
| `OGLTArrayHeader::GrowTArrayStride4Count` | `0x2001c840` | 67 B | **MATCH** (67/67 masked, 8B reloc) |
| `OGLTArrayHeader::ReallocateTArrayStride2` | `0x2001c890` | 34 B | **MATCH** (34/34 masked, 8B reloc) |
| `QueuePackedRenderEntry` | `0x2001c8c0` | 65 B | **MATCH** (65/65 masked, 16B reloc) |
| `OGLTArrayHeader::ReallocateTArrayStride32` | `0x2001c910` | 35 B | **MATCH** (35/35 masked, 8B reloc) |
| `OGLTArrayHeader::ReallocateTArrayStride8` | `0x2001c940` | 35 B | **MATCH** (35/35 masked, 8B reloc) |
| `OGLTArrayHeader::ReallocateTArrayStride4` | `0x2001c970` | 35 B | **MATCH** (35/35 masked, 8B reloc) |
| `OGLTArrayHeader::ReallocateTArrayStride14` | `0x2001c9a0` | 43 B | **MATCH** (43/43 masked, 8B reloc) |
| `OGLTArrayHeader::GrowTArrayStride14Count` | `0x2001c9d0` | 75 B | **MATCH** (75/75 masked, 8B reloc) |
| `OGLTArrayHeader::ReallocateTArrayStride68` | `0x2001ca20` | 42 B | **MATCH** (42/42 masked, 8B reloc) |
| `OGLRenderElementBase::DeleteSmdRenderElementBase` | `0x2001ca50` | 30 B | **MATCH** (30/30 masked, 8B reloc) |
| `ConvertSmdVectorCoordinates` | `0x2001caa0` | 27 B | **MATCH** (27/27 raw!) |
| `NegateVector3XZ` | `0x2001cac0` | 25 B | **MATCH** |
| `OrderVector3Bounds` | `0x2001cae0` | 46 B | **MATCH** (46/46 raw!) |
| `RenderElementNoOp` | `0x2001cb10` | 1 B | **MATCH** (1/1 raw!) |
| `QueueSmdBoneSelectedRenderEntry` | `0x2001cb20` | 198 B | **MATCH** |
| `OGLSmdModel::GetSmdBoneCount` | `0x2001cbf0` | 7 B | **MATCH** (7/7 raw!) |
| `OGLSmdModel::GetSmdBoneGroupCount` | `0x2001cc00` | 7 B | **MATCH** (7/7 raw!) |
| Procedural array append (4, 12, 8 bytes) and growth (12, 8 bytes) | `0x20022690..0x20022843` | 400 B | **MATCH** |
| Array reallocation (24, 56 bytes) | `0x20028ed0`, `0x20040fe0` | 82 B | **MATCH** |

See [progress.html](https://c0rn3j.github.io/Shine-rust/decomp/progress.html) for the full per-function table.
