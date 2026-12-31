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

## 2. Logging (`shine-rust.log` & `OpenGL.log`)

`Shine.exe` appends `shine-rust.log` in the current working directory (recording
PID, local timestamps, executable/DLL paths, module bases, WinMain command-line
bytes, hook installation status, and callback counts). If the working directory
is not writable, logging silently fails. Review logs for sensitive paths or
command-line arguments before sharing.

### Built-In `RendOGL.dll` OpenGL Logging (`gl_Log` → `OpenGL.log`)

Original `RendOGL.dll` (`GLLog.cpp`) includes a built-in frame/pass and GL-call
logger controlled by the `gl_Log` cvar (`0x200a5f50`, default `"0"`, flags
`0x0`), registered in `OpenGLRegisterConfigurationVariables` (`0x20055e50`).

- **How to enable:**
  1. **Console:** run `gl_Log 1`, `gl_Log 2`, or `gl_Log 0` (applied on the next
     frame in `BeginOpenGLFrame` `0x20057200`).
  2. **`Bin/Shine.ini`:** set `Log = 1` or `Log = 2` under `[OpenGL]` (active
     from frame 1). `ConsoleVariableRegister` (`0x10125bb0` in `ShineEng.dll`)
     maps the `gl_` prefix to `[OpenGL]` and sets `CVAR_MODIFIED` (`0x2`).
  3. **Automated Wine runs (`Shine.exe`):** pass `SHINE_STARTUP_CMDS="gl_Log 2; ..."`
     (or patch the staged `Bin/Shine.ini`) and copy `Bin/OpenGL.log` out of the
     disposable stage before cleanup. Using `SHINE_STARTUP_CMDS` begins logging
     once the map starts rendering.

- **Modes (`BeginOpenGLFrame` `0x20057200`):**
  - **`gl_Log 0`:** calls `SetOpenGLCallLoggingEnabled(0)` (`0x20067f10`),
    writes `OpenGL Log file close: MM/DD/YY (HH:MM:SS)`, and closes
    `OGLRenderer::opengl_log_file`.
  - **`gl_Log 1`** (or any nonzero value other than `2`): opens `OpenGL.log` in
    the current working directory (typically `Bin/OpenGL.log`) without swapping
    GL dispatch pointers, recording high-level markers via
    `WriteRendererLogIfEnabled` (`0x2004ca30`):
    - `BeginFrame` / `EndFrame` banners (`BeginOpenGLFrame` `0x20057200`,
      `EndOpenGLFrameAndSwapBuffers` `0x20057900`).
    - `--Start Render frame %i`, `TotalTime 'RenderWorld': %d ms`, and
      `--End Render frame` (`OGLRenderer::RenderWorldFrame` `0x20058370`).
    - `Time 'OccludeBspWorld': %d ms (%d RendItems)`
      (`OGLRenderer::OccludeBspWorld` `0x200489f0`).
    - `Time 'OccludeObjects': %d ms (%d RendItems)`
      (`OccludeAndQueueSceneObjects` `0x20047ca0`).
    - `RenderSortedSurfaceRange` (`0x200747d0`) diverts to
      `OGLRenderer::RenderSortedSurfaceRangeWithTimingLog` (`0x20074ca0`),
      emitting `Time 'RenderSky': %d ms` and `Time 'RenderEffectors': %d ms`.
    - `Start Render Portal` / `End Render Portal` banners
      (`OGLRenderer::RenderPortalViewAndSurfaces` `0x20075380`).
    - `RendEffector '%s', ID: %d, LM: %d, Obj: 0x%x, Fog: %d (%d verts, %d inds)`
      for every drawn effector batch (`EndEffectorRenderBuffers` `0x20074260`,
      `EndEffectorRenderBuffersWithHardwarePasses` `0x20073ce0`).
    - `Update %d LightStyles for %d LM (%d x %d)`
      (`CLightOGL::UpdateLightmapTextureStyles` `0x2005fbe0`, both pbuffer and
      CPU paths).
  - **`gl_Log 2`:** opens `OpenGL.log` **and** calls
    `SetOpenGLCallLoggingEnabled(1)` (`0x20067f10`), saving the resolved driver
    function pointers and swapping 497 GL/WGL/extension dispatch slots to
    `LogGl*` / `LogWgl*` wrappers (including `LogGlBlendFunc` at
    `0x20060d60` for `glBlendFunc`). 44 wrappers format arguments/enums (e.g.
    `glBindTexture`, `glBlendFunc`, `glDrawElements`, `glEnable`/`glDisable`,
    `glStencilFunc`/`glStencilOp`/`glStencilMask`,
    `glVertexPointer`/`glColorPointer`/`glTexCoordPointer`, `glLockArraysEXT`,
    `glActiveTextureARB`/`glClientActiveTextureARB`, `glViewport`, `glScissor`,
    `glDepthRange`, `glDepthFunc`, `glDepthMask`, `glCullFace`, `glAlphaFunc`,
    `glClear`, `glMatrixMode`, `glColor4f`, `wglSwapIntervalEXT`); 453 log the
    function name only.

- **File lifecycle & quirks:**
  - Opens `OpenGL.log` with `"a+"`; if the existing file exceeds `0x10000`
    bytes (64 KiB), it closes and reopens with `"w"`, truncating prior runs.
  - Calls `fflush` at the end of every frame in `EndOpenGLFrameAndSwapBuffers`
    (`0x20057900`), so completed frames survive abrupt exits (e.g.
    `SHINE_CAPTURE_DEMO_FRAMES`, `SHINE_STOP_AT_TIME`, or `SIGKILL`), missing
    only the close banner written by `ShutdownWindowsOpenGLRenderer`
    (`0x2007bf50`).
  - **`2 → 1` quirk:** `BeginOpenGLFrame` only enables call logging when
    `gl_Log == 2` and only disables it when `gl_Log == 0`. Switching directly
    from `2` to `1` leaves the GL call wrappers active until `gl_Log 0` runs.
  - `RendD3D8.dll` contains a sibling `Direct3D.log` logger (strings
    `Direct3D Log file open/close`, `Direct3D.log`).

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
| `SHINE_FIX_ROTATING_BRUSH_SPEED` | `ShineEng.dll` RVA `0x71985` | Sets `SVF_NO_NET_ANGLES_SYNC` (`0x10`) alongside `SVF_NO_NET_ORIGIN_SYNC` (`0x08`) in `ToggleRotatingBrushMotion` (`0x100717f0`) so snapshot collection does not double-count `func_rotating` angles after unfreezing. |
| `SHINE_FIX_SAVEGAME` | `ShineEng.dll` RVAs `0xf6a9f`, `0x14432f`, `0x58bea`, `0x144553`, `0x1448a7`, `0x144703`, `0x589ae`, `0x589d0`, `0x541d0`, `0x5678e`, `0x1486f5` | Cleanly reinitializes bot AI worlds from script on `loadgame` while preserving `health`/`max_health`/`CPlayerState` (fixing `IdealAIWorld.sve` owner mismatch and `mfGetTargetsFild` crashes), guards null `g_pServerCurrentClientEntity`/`->playerState` in `HandleSaveGameCommand`, rebuilds the 4-slot `bodyque` pool (`InitializeBodyQuePool`) after `ServerLoadSerializedObjects` (fixing the `0x1011776a` crash on first death after `loadgame`), replaces `DeleteDirectoryRecursive` (leaked `_findfirst` handles and hung when overwriting existing save slots) with `std::fs::remove_dir_all`, strips case-insensitive `slot` prefix in `loadgame` args (`loadgame slot1` → `1`), reads `CServer.sve` light styles line-by-line so blank lines do not shift `waypointGraph.nodeCount` and CVAR reads, relinks/initializes `client->playerState` when `ServerInitializeConnectedClient` sees `loadingSave != 0` with null `playerState` (fixing the `0x1004e624` read of `0x00000020` in `CServerPlayer::mfRunClients`), and logs `PRINT_GPF_FATAL` text to `shine-rust.log` while skipping `ShutdownServerClients` if an active client slot has a null connection. |
| `SHINE_FIX_VIDEO_BLINK` | `ShineEng.dll` RVAs `0x1311e2`, `0x1310d9`, `0x131207`, `0x13d8d9`, `RendOGL.dll` RVA `0x7b050` | Full fullscreen activation fix for Wine/Wayland: NOPs `WM_KILLFOCUS` `ShowWindow(ghWnd, SW_SHOWMINNOACTIVE)` so focus bounces cannot minimize the window; patches `CRender3DOpenGL::OnActivate` to return 1 without calling `ChangeDisplaySettingsA(NULL, 0)` or `Shutdown(1)` + `Initialize("Hired Team")` (stopping the self-feeding GL re-init blink loop); NOPs `PumpFrame`'s fullscreen `!g_nApp_active` skip so transient deactivation cannot freeze the menu; wraps `WM_ACTIVATE` (`SetInputSystemActiveAndSoundSuppression`) to log transitions, ignore spurious `WM_ACTIVATE(0)` when `ghWnd` is still foreground, and restore iconic windows on `WM_ACTIVATE(1)`; and clears stale startup `vid_ColorDepth` `Modified` flag / skips redundant `VideoApplyChangedDisplayMode` re-inits. |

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
