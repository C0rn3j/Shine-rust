# 32-Bit Windows Launcher & DLL Bridge (`Shine.exe` / `src/win32_bridge/`)

Reference for the 32-bit Windows Rust replacement for `Shine.exe`, its build
variants, in-memory `ShineEng.dll` / `RendOGL.dll` compatibility patches,
environment switches, experimental Rust engine/renderer bridges, and Wine/GDB
testing harnesses.

Baseline binaries:
- `../Bin/Shine.exe` SHA-256: `4b458184aadb529685f045264488f1f29af9c64719362ec6f36ee8eb277e37d7`
- `../Bin/ShineEng.dll` SHA-256: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `../Bin/RendOGL.dll` SHA-256: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

All in-memory hooks verify the target DLL's on-disk SHA-256 and expected
in-memory instruction bytes before patching; no DLL files are modified on disk.
Test only on a **separate staged copy** of the game installation and an isolated
`WINEPREFIX`.

---

## 1. Build Variants & Exports

| Variant | Build command (from `shine-rust/`) | Output |
| --- | --- | --- |
| Windows 32-bit DLL-backed launcher | `cargo build --release --target i686-pc-windows-gnu --bin Shine` | `target/i686-pc-windows-gnu/release/Shine.exe` |
| Windows 64-bit native runtime | `cargo build --release --target x86_64-pc-windows-gnu --bin ShineNative` | `target/x86_64-pc-windows-gnu/release/ShineNative.exe` |
| Linux 64-bit native runtime | `cargo build --release --bin ShineNative` | `target/release/ShineNative` |
| Standalone map compiler | `cargo build --locked --release --bin ShineMap` | `target/release/ShineMap` |

- **Toolchains:** Windows cross-builds require `i686-pc-windows-gnu` (`Shine.exe`)
  and `x86_64-pc-windows-gnu` (`ShineNative.exe`) Rust targets plus MinGW GCC
  (`mingw-w64-gcc` on Arch). The `.def` file and `build.rs` target the GNU
  toolchain (not MSVC) and embed `shine.ico` via `windres`.
- **Required `Shine.exe` exports:** Verify with `objdump -p` or `dumpbin /exports`
  that `Shine.exe` exports `EXEget_hInstance` `@1`, `EXEget_lpCmdLine` `@2`, and
  `EXEget_nCmdShow` `@3` with those exact names. `ShineEng.dll` imports the
  executable by the literal filename **`Shine.exe`**, so do not rename it.
- **Runtime notes:** `Shine.exe` initializes callbacks before dynamically
  loading `ShineEng.dll` (unlike the original's implicit import) and omits the
  unused `FindWindowA("Shine", NULL)` call. Place `Shine.exe` in `Bin/` of a
  staged game copy and run from the same working directory as the original.
  `ShineNative.exe` dynamically loads 64-bit `SDL3.dll` placed next to it.
- **CI artifacts:** GitHub Actions publishes `Shine-windows-i686` on pushes/PRs
  and `ShineMap-<target>` via **Actions → Build ShineMap → Run workflow**.

---

## 2. Logging (`shine-rust.log`)

`Shine.exe` appends `shine-rust.log` in the current working directory (recording
PID, local timestamps, executable/DLL paths, module bases, WinMain command-line
bytes, hook installation status, and callback counts). If the working directory
is not writable, logging silently fails. Review logs for sensitive paths or
command-line arguments before sharing.

---

## 3. Environment Switches

### Default-On Compatibility, Security & Feature Patches

Set any switch to `0` to disable the patch and restore original DLL behavior.

| Switch | Target | Behavior |
| --- | --- | --- |
| `SHINE_SKIP_CD_CHECK` | `ShineEng.dll` RVA `0x13ce6f` (orig `0x13d370`) | Skips CD-ROM `htt.exe` disc check at startup. |
| `SHINE_REPLACE_MASTER_HOST` | `ShineEng.dll` | Redirects master server hostname from `hiredteam.cm.ru` to `htt.rys.rs` in memory. |
| `SHINE_FOLDER_MUSIC` | `ShineEng.dll` | Plays `Data/Music/track02.ogg`..`track08.ogg` (decoded into memory) using `s_CDVolume` and `cd` controls instead of CD audio. |
| `SHINE_FIX_AVI_NULL_FRAME` | `ShineEng.dll` | Ends movie playback cleanly when `AVIStreamGetFrame` returns null instead of crashing. (Wine's `fixme:avifile:AVIFileExit (): stub!` is normal Wine output.) |
| `SHINE_FIX_GL_EXTENSIONS` | `RendOGL.dll` | Replaces the fixed-stack-buffer GL extension logging loop with unbounded per-token logging (unlike `RendOGL_bugfix.dll`, which skips logging). |
| `SHINE_FIX_SPARKS_DEP` | `RendOGL.dll` | Marks the 4 KiB page holding two self-modifying sparks filter loops `RWX` for DEP compatibility. |
| `SHINE_FIX_BUMP_LAYERS` | `RendOGL.dll` | Bounds generated UV sets to vertex capacity and binds the DOT3 normalization cube map to the correct target. |
| `SHINE_FIX_BUMP_STATE` | `RendOGL.dll` | Skips compiled array locks for 3-texture batches and disables unit 1 tangent array after bump draws. |
| `SHINE_FIX_BUMP_FORMAT` | `RendOGL.dll` | Requests normals for world bump materials and separates packed base/lightmap UVs (`SHINE_BUMP_BASE_ONLY=1` skips DOT3 passes for diagnosis). |
| `SHINE_FIX_BUMP_HEIGHT` | `RendOGL.dll` | Uses extracted grayscale channel in row order when building bump normals. |
| `SHINE_FIX_BUMP_STRIDE` | `RendOGL.dll` | Corrects texture coordinate stride in OpenGL bump passes. |
| `SHINE_FIX_FORMAT_STRINGS` | `ShineEng.dll` | Routes player/bot chat, console, logger, and type-4 client parser text through bounded literal formats (fails closed on hash/byte mismatch). |
| `SHINE_FIX_STATUS` | `ShineEng.dll` | Fixes `status` player count and output arguments and avoids format-string reinterpretation (fails closed on mismatch). |
| `SHINE_FIX_DATAGRAM_SOURCE` | `ShineEng.dll` | Ignores datagrams from unexpected source IPs instead of dropping the client socket. |

### Default-On Incremental Rust Function Replacements

Early RE call-site replacements guarded by DLL hash, instruction bytes, and (where
applicable) startup oracle checks. Set any switch to `0` to keep the original DLL
call:

- **Networking:** `SHINE_REPLACE_NETWORK_HELPERS` (5 reliable-channel / client-port sites; see [NETWORK-RE.md](NETWORK-RE.md)), `SHINE_REPLACE_NETWORK_PORT_SCAN` (Winsock port-scanner vtable slot).
- **Startup, config & cvars:** `SHINE_REPLACE_STARTUP_OPTIONS` (11 sites), `SHINE_REPLACE_SIZE_BUFFER_INIT` (4 sites), `SHINE_REPLACE_POINTER_ARRAY_CONSTRUCT` (5 sites), `SHINE_REPLACE_STARTUP_CONFIG_STRING` (4 sites), `SHINE_REPLACE_CONFIG_SECTION` (6 sites), `SHINE_REPLACE_CONFIG_KEY`, `SHINE_REPLACE_CONFIG_ENUM` (4 sites), `SHINE_REPLACE_CONFIG_INTEGER` (5 sites), `SHINE_REPLACE_CONFIG_FLOAT`, `SHINE_REPLACE_CVAR_STRING`, `SHINE_REPLACE_COMMAND_LOOKUP`, `SHINE_REPLACE_CVAR_FIND`, `SHINE_REPLACE_CONFIG_SECTION_ENUM`, `SHINE_REPLACE_CONSOLE_LINK_CHECK` (RVA `0x125bf0` / `0x125b90`), `SHINE_REPLACE_STARTUP_CLEARS` (4 sites).
- **Parsers & records:** `SHINE_REPLACE_RENDER_PARSER` (RVA `0x263c3`; also `SHINE_COMPARE_RENDER_PARSER=1` to run the 73-case startup oracle), `SHINE_REPLACE_INPUT_TOKENS` (6 sites, `src/engine/input_tokens.rs`), `SHINE_REPLACE_SCRIPT_SKIP` (9 sites), `SHINE_REPLACE_VECTOR_RECORD` (2 sites), `SHINE_REPLACE_RECORD_5C` (4 sites, `src/engine/record.rs`).
- **AVI helpers:** `SHINE_REPLACE_AVI_CLOCK` (RVA `0x191e2`), `SHINE_REPLACE_AVI_START_CLOCK` (RVA `0x191bb` / `0x195d0`; override oracle AVI with `SHINE_AVI_ORACLE_PATH`), `SHINE_REPLACE_AVI_FILE` (open/close hooks).

### Opt-In Diagnostic & Tracing Hooks

| Switch | Behavior |
| --- | --- |
| `SHINE_TRACE_INIT=1` | Hooks `ShineRun` → RVA `0x13df70` (call site `0x14996e`) and `CRealShineApp::mfInitialize` (vtable `0x15c88c` → `0x13cc30`). |
| `SHINE_TRACE_RENDER=1` | Hooks the two renderer-loader call sites; add `SHINE_TRACE_RENDER_DETAIL=1` to dump `0xc8` bytes of the interface pointer before/after loading. |
| `SHINE_TRACE_SOUND=1` | Logs `sound dispatch` (registry index and 64-byte name) from `ShineEng.dll` loaded-effect dispatch (`src/win32_bridge/sound_trace.rs`). |
| `SHINE_DETERMINISTIC=1` | Deterministic RNG (`SHINE_DETERMINISTIC_RNG=const:16383`) + fixed dt (`SHINE_FIXED_DT=0.05`), plus `SHINE_STARTUP_CMDS`, `SHINE_STOP_AT_TIME`, `SHINE_MAX_FRAMES`, `SHINE_AI_TRACE_OG=<path>` (`src/win32_bridge/deterministic.rs`; see [AI-DEBUGGING.md](AI-DEBUGGING.md)). |
| `SHINE_CAPTURE_DEMO_FRAMES` | Readback capture before `EndOpenGLFrameAndSwapBuffers` (`0x20057900`, vtable RVA `0x95110`) for `scripts/compare-demo.py` (`src/win32_bridge/demo_capture.rs`; see [DEMOS.md](DEMOS.md)). |

### Experimental Full-DLL Scaffolds (Development Only)

- **`SHINE_RUST_RENDERER=1`** (`src/win32_bridge/rendogl_abi/`): Intercepts the
  two renderer-loader call sites and returns an incomplete Rust renderer vtable
  object without loading `RendOGL.dll` (aborts on unimplemented vtable offsets).
  Related switches: `SHINE_RUST_RENDERER_TRAP=1` (probe hidden GL window and
  exit), `SHINE_RUST_RENDERER_UNSAFE_RETURN=0` (disable returning object to
  engine), `SHINE_RUST_RENDERER_BORDERLESS=1`, `SHINE_SLV_LIGHTMAP_PREVIEW=0`,
  `SHINE_SMD_SKELETON=1`, `SHINE_SMD_PLAYER_ANIMATION=0`,
  `SHINE_EXPERIMENT_PLAYER_FIRE=0`, `SHINE_EXPERIMENT_PLAYER_DEATH=0`,
  `SHINE_TRACE_SMD_ACTIONS=1`.
- **`SHINE_RUST_ENGINE=1`**: Runs the incomplete Rust startup scaffold instead
  of loading `ShineEng.dll`, logging to `shine-rust.log` and aborting at the
  first unimplemented step.

---

## 4. Implementation & Wine/GDB Test Harnesses

- **Source layout:** [`src/bin/shine.rs`](../src/bin/shine.rs) and
  [`src/win32_bridge/`](../src/win32_bridge/) (`bump_*.rs`, `demo_capture.rs`,
  `deterministic.rs`, `lab_scenario.rs`, `music_windows.rs`, `physics_trace.rs`,
  `projectile_trace.rs`, `sound_trace.rs`, `wgl_window.rs`, `rendogl_abi/`).
- **Automated Wine verification scripts** (run from `shine-rust/`):
  - `python3 scripts/test-default-hooks.py` — default hook installation and opt-outs.
  - `python3 scripts/test-format-fix.py`, `scripts/test-status-fix.py`, `scripts/test-datagram-source.py` — security/protocol patch checks against the real DLL.
  - `python3 scripts/test-render-parser.py [--avi ../NMG/HTT/Data/Video/intronmg.avi]` — isolated DLL oracle comparisons (`SHINE_TEST_RENDER_PARSER=1`).
  - `python3 scripts/test-rust-renderer.py`, `scripts/test-rust-renderer-trap.py [--visible]`, `scripts/test-renderer-textures.py` — experimental renderer hook/window/texture checks.
  - `python3 scripts/test-rust-engine.py`, `scripts/test-native-windows.py` — startup scaffold checks without game DLLs.
- **First-use GDB/Wine tracing:**
  - `scripts/first-use-gdb.py` — GDB Python command (`shine-first-use <base> <manifest> <out.txt>`) installing one-shot breakpoints from manifests like `scripts/first-use-init.txt` or `scripts/first-use-ghidra-fun.txt` (rebuilt via `scripts/build-function-manifest.py`).
  - `python3 scripts/test-first-use-wine.py` — automated hardware-breakpoint Wine/GDB test (`SHINE_TEST_DEBUG_READY=1`).
  - `python3 scripts/trace-game-wine.py <HTT_dir> <new_out_dir> [--disable-intros] [--baseline-dir <Bin>] [--manifest <file>] [--skip-mismatches]` — stages a copy and traces first-use hits under Wine/GDB.

---

## 5. Open Gaps

- Fix missing `[Input]` section crash, enumerate OS display modes above
  `1600x1200`, and unify network/console logging into `Shine.log` (see
  [TODO.md](../TODO.md)).
