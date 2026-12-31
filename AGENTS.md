# Agent guide: Hired Team: Trial Gold

## Instructions

Git commit your work in between milestones. If commit fails due to signing, set `gpgsign = false` in `~/.gitconfig`.

Preserve unrelated changes as they may have been made by the user or another AI running concurrently.

Use a change-specific validation matrix at the end of a run:
- **Docs only:** check links, exact paths, and consistency with the live files.
- **Python scripts / tooling:** run the matching `scripts/test-*.py` suite(s).
- **RE / Ghidra annotations only:** save all modified programs, run `update_progress.sh`, inspect `*-annotation-review.json`, and run the RE validation Python tests (`test-progress-report.py`, `test-analysis-report.py`, `test-annotation-quality.py`, `test-re-tracking.py`, `test-boundary-audit.py`).
- **Rust `src/` (`engine`, `renderer`, `frontend`, `bin/shine_native.rs`):** run relevant `cargo test` suites and build `--release --bin ShineNative` (plus `test-gl-parity.py` for renderer changes, `./scripts/verify-ai.sh` for AI changes, and `bash scripts/build-web.sh` when touching shared `ShineWeb` code).
- **Web (`ShineWeb`, `src/bin/shine_web.rs`, `web/`):** run `bash scripts/build-web.sh`.
- **Map compiler (`shinemap/`):** run `cargo test -p shinemap` and the integration suites (`cargo test --test shinemap_collision --test shinemap_lighting --test shinemap_movement`).
- **32-bit bridge / launcher (`src/win32_bridge/`, `src/bin/shine.rs`):** cross-build `--release --bin Shine --target i686-pc-windows-gnu` and run the applicable Wine hook/comparison checks when Wine and assets are available.

## Project and scope

- `shine-rust/` is the Git repository. It contains:
  - `decomp/` which contains 1:1 C++ decompiles, 99% complete for ShineEng.dll and mostly complete for RendOGL.dll at the time of writing, others are included but barely started
  - `Shine` (`src/bin/shine.rs`, `src/win32_bridge/`): a 32-bit Windows Rust replacement for `Shine.exe` with incremental `ShineEng.dll` / `RendOGL.dll` hooks and `thiscall` vtable bridges.
  - `ShineNative` (`src/bin/shine_native.rs`, `src/engine/`, `src/renderer/`, `src/frontend/`): an experimental cross-platform SDL3 + OpenGL native runtime (64-bit Linux `ShineNative`, 64-bit Windows `ShineNative.exe` loading `SDL3.dll` at runtime) with no game DLLs, using Shine.toml instead of Shine.ini.
  It should render and play like the original does - it should not reproduce exact code with its bugs however, it is fine to reimplement things differently in the back end as long as they work the same on the frontend.
  - `ShineWeb` (`src/bin/shine_web.rs`, `web/`, `scripts/build-web.sh`): Emscripten + WebGL 2.0 browser runtime sharing `src/engine/`, `src/renderer/`, and `src/frontend/` (see `docs/WEB-PORT.md`).
  - `shinemap` (`shinemap/`, workspace crate): Rust port of the `ShineMap` `.map` → `.slv` level compiler, `.map` reader/writer, and TrenchBroom config (`shinemap/trenchbroom/`, see `docs/ShineMap.md` and `docs/ShineRadiant-map.md`).
  - Tests, progress manifests (`progress/`), and Python master-server tools. It is not yet a full gameplay engine or renderer port.
- `Bin/` holds the selected game binaries; `NMG/HTT/` is an extracted game
  installation. Their DLLs differ: do not assume the extract is pristine or
  that any particular file has a verified provenance or patch level.
- Preserve the game, original binaries, tools, Ghidra project, and other user
  files. Test native execution in a separate staged copy, not the original
  installation. Avoid executing unknown binaries casually.
- The previous chronological handoff is in `docs/RESEARCH-HISTORY.md`. It records
  historical observations and hypotheses, not current status; prefer the code,
  current documentation, and verified evidence when they disagree.

## Documentation

- **Read first:** Check [docs/README.md](docs/README.md) before starting RE or
  implementation work to locate the relevant subsystem doc, file-format spec
  (`docs/file-formats/`), or stub.
- **Keep `docs/` complementary to Ghidra and `progress/*.csv`:** The live Ghidra
  DB (via `ghidra-htt` MCP) and its exported `progress/<Binary>-*.csv` files
  (`ShineEng`, `RendOGL`, `RendD3D8`, `ShineMap_v50`, `ShineMap_v51`,
  `ShineRadiant` — functions, `*-structs.csv`, `*-enums.csv`, `*-globals.csv`,
  `*-vtables.csv`, `*-classes.csv`, `*-typedefs.csv`) are the canonical source
  for exact struct layouts, field offsets, enums, globals, and signatures. Do
  not copy full struct layouts or exhaustive symbol dumps into `docs/`.
- **Update as RE and implementation progress:** Record subsystem architecture,
  control flow, algorithms, OG quirks/bugs, native implementation mapping, and
  open gaps in the matching `docs/` file during the same work run, referencing
  Ghidra symbol names and key entry-point VAs.
- **Populate stubs:** When working on a stubbed subsystem (`HUD-RE.md`,
  `UI-MENUS-RE.md`, `GAME-MODES-RE.md`, `ENTITIES-AND-MOVERS-RE.md`,
  `PORTALS-AND-PVS-RE.md`, `INPUT-AND-CAMERA-RE.md`), fill in
  the `TBD` sections with verified evidence and remove the `Status: Stub` notice
  (and `*(stub)*` marker in `docs/README.md`) once substantive coverage exists.
- **Document current state only:** Keep docs concise and current. Do not add
  chronological session logs, commit-by-commit progress tables, stale test counts,
  or "was broken, fixed in `<commit>`" notes. Prefer updating the existing
  subsystem doc over creating new `*-HANDOFF.md` files.
- **Keep `docs/README.md` in sync:** Whenever adding, renaming, or removing a
  doc, update [docs/README.md](docs/README.md) and verify relative links.

## Reverse engineering

- The Ghidra project is the canonical source for analysis, names, comments,
  prototypes, and structures. Use its available annotation tools to record
  supported findings, marking inferred names and unresolved behavior.
- Check [docs/RE-IMPROVEMENT.md](docs/RE-IMPROVEMENT.md) first for the current
  RE database snapshot, known non-issues (`CUserCmd::aAngles`,
  `OGLRenderStateFlags`, `CWaypointNode` type-prop warnings), and prioritized
  backlog.
- The `ghidra-htt` server can open and access all six programs in the same
  project: `/ShineEng.dll`, `/RendOGL.dll`, `/RendD3D8.dll`,
  `/ShineMap_v50.exe`, `/ShineMap_v51.exe`, and `/ShineRadiant.exe`. List
  project files/open programs, and pass the explicit `program` path on tool
  calls; open a project program on demand.
- Before analysis or modification, verify the program's executable path and
  recorded SHA-256 using metadata and `Program Information` options, and
  compare against the selected baseline. Do not assume a program's identity
  merely from its name.
- Selected baselines (SHA-256):
  - `/ShineEng.dll` (`Bin/ShineEng.dll`): `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
  - `/RendOGL.dll` (`Bin/RendOGL.dll`): `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`
  - `/RendD3D8.dll` (`NMG/HTT/Bin/RendD3D8.dll`): `61ea2d2a7003d635a9269e87a6833f8ca8d45c088b793e6d203ce17950f90d06`
  - `/ShineMap_v50.exe` (`Shine-archive/tools/ShineTools_extracted/ShineMap.exe`): `de64f7d6fa57af0334c9e018584a3d690aeffa571025c70e199c91dcb009d6f0`
  - `/ShineMap_v51.exe` (`Bin/srad/ShineRadiant/ShineMap.exe`): `3d07660b6ff2bed62339d51d4eab8c3173e5e79d486fd9b25e2df6d6035dac02`
  - `/ShineRadiant.exe` (`Bin/srad/ShineRadiant/ShineRadiant.exe`): `e1fb325cb4a069ca86f2c15c98b474c48649b8db31045d28a8b21faf08c1b5a2`
- Separate static findings, inferred behavior, runtime observations, and
  untested cases. Check calling conventions, register effects, relocations,
  original instructions, and error paths before adding a hook.
- Use `python3 scripts/ghidra_mcp.py /ShineEng.dll COMMAND ...` (or
  `/RendOGL.dll`) for baseline-checked bulk work. See
  [Ghidra helper usage](scripts/ghidra/README.md). Run `audit` for function
  boundaries and callbacks, `validate` for annotation issues, `inventory`
  for calls and vtable candidates, and `stale` for old symbols in Ghidra
  and Git. Review candidates manually. Use fresh temporary output paths.
  `decompile` takes eight-digit VAs; `--compare` checks earlier snapshots.
  Use `signatures`, `globals`, `callbacks`, `unregistered`, `classes`, `vtables`
  or `calls` for focused reports. `layout` checks size and field offsets.
  `edit` previews locally; give both `--prototype` and `--variables` for one
  transaction. Use post-prototype variable names. Apply only reviewed changes,
  then verify the diff and save.
- **Session identity & change tokens:** Before any live Ghidra edit, verify the target program's executable path, recorded SHA-256, and live change token via `ghidra_mcp.Session.verify()` (matching the selected baseline above); `scripts/ghidra_mcp.py` enforces this automatically on every subcommand.
- **Decompile cache invalidation:** **Cached decompiles can be stale.** Before searching or relying on
  `.cache/ghidra/{ShineEng,RendOGL,RendD3D8,ShineMap_v50,ShineMap_v51,ShineRadiant}/<va>.c`, run
  `python3 scripts/ghidra_mcp.py /ShineEng.dll check-cache` for the relevant
  program (substitute `/RendOGL.dll`, `/RendD3D8.dll`, `/ShineMap_v50.exe`, `/ShineMap_v51.exe`, or `/ShineRadiant.exe`). Check for `"fresh": true`.
  If missing or stale, replace `check-cache` with `export-cache` to refresh
  (or pass `SHINE_UPDATE_DECOMPILE_CACHE=1` to `update_progress.sh`).
  Recheck after Ghidra edits. `update_progress.sh` only warns on a failed
  check, so a successful progress update does not guarantee freshness.
  Use `create-struct NAME SIZE FIELDS_JSON`
  to create structs under `/ghidra-mcp/`, move them out of `/` (#721), and
  assert their exact byte size in one command.
- **Check function boundaries before trusting signatures.** Start with
  `progress/<DLL>-function-quality.csv`. For full evidence run
  `python3 scripts/ghidra_mcp.py /ShineEng.dll audit /tmp/shine-audit.json`
  with a fresh path. This scans the whole program for incoming flags,
  fallthrough, missing references, mixed or ABI-inconsistent `RET` cleanup,
  unowned executable ranges and callback targets without entries. It also
  decompiles each function for `unaff_*`, `in_stack_*` and `extraout_*`.
  `quick` skips decompilation. Prioritize combinations of findings, especially
  `no-references` with `register-or-stack`. Check the preceding flag producer,
  inbound control flow, table contents, function extent and caller cleanup.
  Exclude padding, inline data, switch tables, thunks and unwind helpers as
  appropriate. Never auto-merge or create functions from a finding. Review
  ambiguous cases first; verify the resulting decompilation and callers.
- **Use adjusted pointers for interior cursors.** When MSVC emits a loop
  using negative indices, verify the record type, stride and initial cursor
  address. Use `adjust_pointer_offset` on the decompiler variable with the
  containing `base_type` and signed byte `component_offset = cursor - base`.
  For ShineEng `10060e30`, `directionZ` points 36 bytes into each 44-byte
  `VolumeBuhhRayContribution`. The store at `cursor - 20` is `flEnergy`
  at `+16`. Re-decompile and verify `ADJ(directionZ)->flEnergy`, `flRadius`
  and `flRadius_sq` against the instructions. Check the pointer width and
  storage; adjusting an implicit `this` can change function-wide storage.
  `progress/<DLL>-typedefs.csv` records the pointee, byte offset and stored
  local/parameter uses. See [inventory formats](progress/README.md).
- **Check annotation regressions and renames** before committing. Run
  `bash scripts/update_progress.sh` and inspect the printed
  `<DLL>-annotation-review.json` paths (`PROGRESS_JSON_DIR`, default `/tmp`).
  Compare `new`, `resolved`, `layout` and `stale` against the selected commit
  (`--base HEAD` by default). Use `--old OldName` for locals, parameters or
  names missing from the baseline; repeat as needed. `--fail-on-new` exits
  nonzero for new issues, layout changes or stale hits after writing reports.
  Inspect each old-name hit by context, including Ghidra field descriptions,
  bookmarks, docs, Rust and manifests. Check `stale[].program` for hits in
  the other DLL. Review `downstream` for affected types, globals, functions
  and call sites before committing `progress/*-annotations.csv` with the
  reviewed inventories. Treat constant-offset access findings as hypotheses:
  arrays of records, derived classes and merged stores can all explain them.
- **Record RE milestones independently.** Use `progress/<DLL>-re.csv` to
  prioritize function reviews. Add one supported claim per row to
  `progress/re-evidence.csv`, then refresh. Recheck evidence on signature,
  body or layout changes. Resolve `stale-re-evidence` after renames. Never
  infer runtime verification from a name, static analysis or installation.
  See [RE tracking](progress/README.md#function-review-and-re-milestones).
- For implementation changes, maintain the matching progress manifest
  (`progress/shineeng.json`, `opengl.json`, `d3d8.json`, `shinemap_v50.json`,
  `shinemap_v51.json`, or `shineradiant.json`) as described in
  `progress/README.md`. Ghidra is authoritative for analysis;
  the versioned manifest tracks implementation and verification, not
  completeness of the game.
- Add newly discovered functions, relevant structs, enums, function/parameter names/types and return types, or updates to existing ones via Ghidra MCP.
- `ghidra-htt` `create_struct` / `recreate_struct` can place structs in `/` even when `category: "/ghidra-mcp"` is passed (https://github.com/bethington/ghidra-mcp/issues/721); always verify the resulting path and move newly created/recreated RE structs into `/ghidra-mcp` via `move_data_type_to_category` (`type_name`, `category_path: "/ghidra-mcp"`).
- `recreate_struct` deletes the existing struct and replaces it, turning any member/pointer references in other structs into `/-BAD-` (`Type '...' was deleted`) and function parameters into `undefined` (https://github.com/bethington/ghidra-mcp/issues/722). Prefer `modify_struct_field` / `add_struct_field` / `remove_struct_field` when editing structs in place, or repair dependent structs, function signatures, and stale `"Type '...' was deleted"` comments afterward and verify with `progress/*-structs.csv` / `progress/*.csv`.
- `get_struct_layout` omits struct field comments (https://github.com/bethington/ghidra-mcp/issues/724); inspect `progress/*-structs.csv` (exported via `update_progress.sh`) or `run_script_inline` (Java `GhidraScript`) when checking field comments.
- Ghidra MCP starts with only default tool groups (`function`, `listing`, `program`) loaded; call `connect_instance` (`Hired team trial gold`) and `load_tool_group` (e.g., `datatype`, `xref`, `comment`) as needed.
- Save structs under `/ghidra-mcp/`, not in a bare root
- Many `/ghidra-mcp/*` structs are packed: `add_struct_field` rejects explicit offsets on packed structs, and changing a field's byte size with `modify_struct_field` shifts later fields. Keep equal byte sizes when retyping, or remove and re-append trailing fields in order, then verify total size with `get_struct_layout`. Use `rename_data_type` to rename structs in place while preserving references, and `save_all_programs` after edits.
- If a new function needs to be defined, inspect its entry, surrounding code,
  references and expected boundaries first. The MCP `create_function` tool
  supports dry runs and direct creation without stopping the server. Verify
  the resulting entry and body, review the decompilation, and save the correct
  program. Do not create speculative functions just to satisfy an inventory.
- Start RE sessions by searching the up-to-date `progress/*.csv` exports (`ShineEng*.csv`, `RendOGL*.csv`) locally to map functions, structs, and globals before making MCP calls. After verifying the baseline binary SHA-256 matches Ghidra, you can decode large static tables (item tables, animation descriptors, frame-event arrays, cvars) directly from `Bin/*.dll` with Python — this also surfaces callback pointers inside untyped tables that `get_xrefs_to` will miss until the structs are applied in Ghidra.
- Avoid `ghidra-mcp` naming-gate rejections and warning noise:
  - Name new functions in verb-first `PascalCase` (`Handle*`, `Start*`, `Stop*`, `Get*`, `Set*`, `Update*`, `Check*`, `Calculate*`, `Reset*`, etc.) and avoid non-verb prefixes like `Cmd*`.
  - Use `g_` + Hungarian prefixes for globals (`n`, `dw`, `fl`, `b`, `p`, `pfn`, `sz`, `ab`); note that `ghidra-mcp` warns on `g_s*` / `g_a*` / `g_cvar_*` for struct/array globals (requiring `strict_mode="warn"` if matching existing repo conventions).
  - After `set_function_prototype` on `__thiscall` / `__fastcall` methods, call `set_function_this_type` (`this_type: "Type *"`) so `this` accesses are typed. **Warning:** `set_function_this_type` moves a Global-namespace function into a Class namespace and MCP has no tool to move it back to `globalNamespace` (nor does `set_function_prototype` with `void * this` override auto-`this`). Before binding a base struct (`CEntity *`, `CIdealObject *`, `OGLModelBase *`, `OGLRenderElementBase *`), verify the function does not access offsets past `sizeof(Base)`.
  - Omit `new_name` in `modify_struct_field` when only changing a field's type (avoids field-rename quirks and `stale` noise).
  - `set_global` expects `type_name`, `plate_comment`, and `array_length` (not `data_type` or `comment`). Never delete and recreate a referenced enum via `delete_data_type` + `create_enum` (no in-place enum edit tool exists, and deletion risks `-BAD-` references).
  - `run_script_inline` can fail with `ClassNotFoundException` if `~/ghidra_scripts/` contains an unrelated script with compile errors; prefer direct HTTP MCP endpoints (after `ghidra_mcp.Session.verify()`) or `scripts/ghidra_mcp.py`.
  - When `set_global` / `apply_data_type` reports `type_would_evict`, run `audit_global` on the inner offset before clearing: clear `source: "DEFAULT"` `PTR_*` units with `clear_data`, but preserve `USER_DEFINED` inner globals unless intentionally subsuming them.
  - Because parallel sessions may edit `src/`, `progress/`, and `progress/shineeng.json` in the same working tree, never run `git add -A`; stage only the specific files you modified. When only a subset of Ghidra edits belongs to your run, use `python3 scripts/scoped_export_diff.py --dll <ShineEng|RendOGL> --fresh-dir <dir> --address/--struct/--enum ... --preview|--apply` to merge only selected rows and their transitive dependents while preserving unrelated edits and flagging concurrent changes against `--base HEAD`.
- MCP can run Ghidra scripts only when the server permits script execution
  (`GHIDRA_MCP_ALLOW_SCRIPTS=1`). If disabled, do not claim scripts ran or
  silently change the server configuration; use supported direct tools where
  appropriate, or ask for the server to be configured/restarted. The existing
  inventory export script still requires script execution or the documented
  offline/GUI workflow in `progress/README.md`.

## Implementation and tests

Run commands from `shine-rust/`:

```sh
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
cargo test --test native_launch
python3 scripts/test-progress-report.py
python3 scripts/test-analysis-report.py
python3 scripts/test-annotation-quality.py
python3 scripts/test-re-tracking.py
python3 scripts/test-boundary-audit.py
python3 scripts/test-ghidra-mcp.py
SHINE_TEST_GHIDRA=1 python3 scripts/test-ghidra-mcp.py
python3 scripts/test-gl-parity.py
cargo build --release --bin ShineNative
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu
```

In this workspace, the extracted game data directory is `../NMG/HTT/Data` (relative to `shine-rust/`).

The Windows builds need the matching Rust targets and MinGW GCC toolchains (`i686` for `Shine.exe`, `x86_64` for `ShineNative.exe`). If the
active toolchain lacks the target, check whether an existing isolated toolchain
is available; do not claim a cross-build or runtime test passed if it was not
run. See `docs/WIN32-BRIDGE.md` for `Shine.exe` exports, environment switches,
staged Wine/GDB tests, and the full build procedure. `scripts/test-default-hooks.py`
checks default hook installation and opt-outs in a disposable Wine process; it
needs the release executable, Wine, and the game test assets.

Prefer portable Rust logic in `src/engine/`, `src/renderer/`, and `src/frontend/` modules, with 32-bit Windows ABI and hook bridges isolated in `src/win32_bridge/`. For binary-specific hooks, check the exact DLL hash
and expected in-memory bytes, preserve the original ABI and state, provide a
safe failure path, and test the behavior and installation separately. A hook at
selected sites is not a full replacement. Do not silently overwrite binaries
on disk. Document switches, prerequisites, coverage, and limitations.

### Headless dedicated server & deterministic AI comparison (`Shine.exe -dedicated`)

- `ShineEng.dll` has a built-in headless dedicated server mode (`-dedicated`, `g_nIs_dedicated_server` at `0x10460ad4`, `g_bClient_enabled = 0`) that skips OpenGL, sound, HUD, and menus. Under Wine it runs with `DISPLAY` and `WAYLAND_DISPLAY` completely unset (no Xvfb needed).
- In `-dedicated`, always specify a multiplayer gametype with both `sv_GameType <DM|Team|CTF|Dom|Assault>` and `lev <map> <Deathmatch|Team|CTF|Domination|Assault>` (a bare `lev <map>` starts SinglePlayer frozen at `g_nLevel_freeze_players = 1` waiting for a human briefing). Spawn bots with `bot <Script> t=<1|2> s=<0..9> n=<Name>`.
- OG's developer AI logging is still live in `ShineEng.dll`: `ai_write_bot_log 1` and `ai_ophistory 1` write full CP1251-encoded `CIdealWorld` state + per-rule (`In/Out/d`, `fP`, `plus`, `ExRu`) scoring logs to `Data/Cache/<BotName><Id>.log` (and `ai_write_bot_output 1`, `ai_write_bot_errors 1`, `ai_botsdump` write `.out`/`.err`/`.aidump`).
- `Shine.exe` supports opt-in deterministic & AI-trace hooks (`src/win32_bridge/deterministic.rs`): `SHINE_DETERMINISTIC=1` (shorthand for `SHINE_DETERMINISTIC_RNG=const:16383` patching MSVCRT `rand`/`srand` IAT slots and `SHINE_FIXED_DT=0.05` hooking `AdvanceEngineFrameClock`), `SHINE_STARTUP_CMDS`, `SHINE_STOP_AT_TIME`, `SHINE_MAX_FRAMES`, and `SHINE_AI_TRACE_OG=<path>` (hooking 10 Hz `ThinkIdealWorldFrame`).
- `ShineNative` has matching `SHINE_AI_DETERMINISTIC=1` and a headless CLI runner (`ShineNative --ai-trace ...`). Use `python3 scripts/compare-ai.py --map <map> --mode <dm|tdm|ctf|dom>` to run both deterministically in a disposable staged copy and inspect side-by-side diffs with decoded OG `CIdealWorld` rule logs. See `docs/AI-DEBUGGING.md`.

### Headless GL snapshotting & Legacy vs. Modern parity (`ShineNative --render-snapshot`)

- `ShineNative --render-snapshot` renders deterministic RGBA PNG snapshots of any map at arbitrary camera poses and timestamps (stepping procedural textures at 25 Hz and asserting `glGetError() == 0`) on either `--backend legacy` (OpenGL 1.1) or `--backend modern` (GL 3.3 Core / WebGL 2.0 shader & command-queue shim):
  ```sh
  DISPLAY=:99 SDL_VIDEODRIVER=x11 LIBGL_ALWAYS_SOFTWARE=1 timeout -s KILL 45 \
    ./target/release/ShineNative --render-snapshot --data ../NMG/HTT/Data \
    --map enter --backend modern --gamma 1.8 --bump 1 \
    --shots "spawn:-32,-128,60,180,0,1.0;hell11:-240,-304,128,90,0,1.5" \
    --out-dir /tmp/shots
  ```
  Shot syntax is `name:x,y,z,yaw,pitch,time_sec` (semicolon-separated); graphics toggles (`--portals`, `--detail`, `--fog`, `--coronas`, `--sky`, `--lightmaps`, `--mipmaps`, `--bump`, `--show-weapon`, `--width`, `--height`, `--gamma`) are all configurable via CLI flags.
- `python3 scripts/test-gl-parity.py` (stdlib-only; supports `--quick`, `--suite <id>`, `--keep-diffs <dir>`) spawns an isolated `Xvfb -nolisten tcp` display, runs both `legacy` and `modern` passes across 6 maps (including FBO/direct gamma paths and `--bump 1`), and asserts zero GL errors, opaque framebuffer alpha (`minA == 255`), tight RGB parity, and non-blank procedural screens / lit bump floors.

### Isolated headless game display

- Use a staged `NMG/HTT` copy with the selected `Bin/` DLLs and built
  `target/i686-pc-windows-gnu/release/Shine.exe` in `Bin/`. The replacement
  launcher skips the CD check in memory. Use an isolated `WINEPREFIX`.
- In the staged `Bin/Shine.ini`, use `width = 1024`, `height = 768`,
  `fullscreen = 0`, `[Player] Intro_played = 1` and `WelcomeWin = 0`.
- Run Wine on an isolated Xvfb display with `WAYLAND_DISPLAY` unset,
  `LIBGL_ALWAYS_SOFTWARE=1` and `WINEDLLOVERRIDES='mscoree,mshtml='`.
  Disable TCP and use X authentication to protect the display from other local users.
- Use `xdotool search --name 'Shine-2'` to find and focus the window. Capture
  with `xwd -silent -id WINDOW_ID -out /tmp/opencode/game.xwd` and convert with
  `ffmpeg -i /tmp/opencode/game.xwd -frames:v 1 /tmp/opencode/game.png`.
  Set `DISPLAY` to the Xvfb display for X11 commands.
- The game cursor uses relative motion: inspect captures, move with
  `xdotool mousemove_relative -- DX DY`, then `xdotool click 1`.
- **OG OpenGL logging (`gl_Log`):** `RendOGL.dll` has a built-in logger writing
  `Bin/OpenGL.log` (`gl_Log 1` for frame/pass/`RendEffector` timing and portal
  boundaries; `gl_Log 2` adds wrapped GL/WGL call logging). Enable via console,
  `[OpenGL] Log = 1|2` in `Shine.ini`, or `SHINE_STARTUP_CMDS`; see
  `docs/WIN32-BRIDGE.md`.

### `ShineNative` and asset conventions

- `Cargo.toml` uses Rust `edition = "2024"`.
- `NMG/HTT/Data/` uses mixed-case paths (`Maps/enter.SLV`, `Textures/T00.stx`, `Scripts/SingleRules.scr`, `models/level/*.smd`); Linux asset lookups must be case-insensitive.
- `.slv` geometry, BSP collision, `SObjects` entities, and parsed `SmdModelData` vertices are **Z-up** (Quake-style). The GL camera rotates `-90°` around X for Y-up, and entity yaw `angle` maps to `cam_yaw = angle - 90.0`.
- Verified SLV BSP/surface flags: `CONTENTS_SOLID_MASK = 0x1 | 0x2 | 0x10000`, `CONTENTS_LAVA = 0x8`, `CONTENTS_SLIME = 0x10`, `CONTENTS_LADDER = 0x2000_0000`, `SURF_NODRAW = 0x80`. Editor utility textures (`T00/CLIP`, `T00/TRIGGER`, `T00/ORIGIN`, `T00/CLGAUGE`, `T00/HINT`, `T00/SKIP`, `T00/PORTAL`) should not be rendered.

The default-on OpenGL extension fix loads and patches the selected renderer in
memory; `SHINE_FIX_GL_EXTENSIONS=0` disables it. It replaces the fixed-buffer
logging loop rather than dropping the extension list as the supplied bugfix
DLL does.

## Further references

- `shine-rust/docs/README.md`: complete categorized index of all subsystem RE docs, stubs, file formats (`docs/file-formats/`), and tooling guides.
- `shine-rust/docs/RE-IMPROVEMENT.md`: current RE database snapshot, known non-issues, MCP guardrails, and prioritized backlog.
- `shine-rust/TODO.md` & `shine-rust/TODO_AI.md`: active `ShineNative` TODO list and 302-callback AI parity audit.
- `shine-rust/docs/AI-DEBUGGING.md`: `Shine.exe -dedicated` headless mode, deterministic RNG/dt hooks, OG `ai_write_bot_log`/`ai_ophistory` logging, and `scripts/compare-ai.py` OG vs. `ShineNative` diff workflow.
- `shine-rust/docs/PROFILING.md`: rendering profiler (`SHINE_GL_STATS=1`), safe headless Xvfb benchmarking (`timeout -s KILL`), `enter.SLV` baselines, and GL 3.3 Core / WebGL 2.0 optimization notes.
- `shine-rust/docs/WIN32-BRIDGE.md`: 32-bit `Shine.exe` launcher exports, `SHINE_*` environment switches, DLL hooks, Wine/GDB harnesses, and build variants.
- `shine-rust/README.md`: project overview, user-facing feature list, and liberties taken.
- `shine-rust/docs/RESEARCH-HISTORY.md`: chronological archive of early research. Do not treat old build status as current.
