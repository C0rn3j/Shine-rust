# ShineEng.dll 1:1 Decompilation Handoff

## 1. Current Verified State

- **Target binary:** `../Bin/ShineEng.dll`
  - Size: `1,843,200` bytes
  - SHA-256: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- **Compiler provenance (PE Rich header):**
  - C/C++: `prod=0x000b build=8799` (`count=285`) -> `decomp/tools/msvc6.4` (VC6 SP4 `CL.EXE 12.00.8804`)
  - MASM: `prod=0x000c build=7291` (`count=9`) -> `decomp/tools/msvc6.4/Bin/ml.exe` (MASM 6.15)
  - Other Rich entries: `prod=0x000b build=8797` (3), `prod=0x000e build=7299` (3), `prod=0x000a build=8797` (4), `prod=0x0004 build=8797` (2), `prod=0x001c build=8830` (2), `prod=0x0004 build=8168` (4), `prod=0x0013 build=8034` (17), `prod=0x0005 build=8447` (1), `prod=0x000a build=8799` (1), `prod=0x0006 build=1735` (1), `prod=0x0004 build=8447` (8)
- **Verified metrics:**
  - `diff_func.py --target ShineEng --write-progress --only-diffs`: **5,705/5,705** configured functions, **1,303,994/1,303,994 B (100.0%)**
  - `verify_shineeng.py`: `5705 functions, 1303994 bytes identical after 65327 fixups; 13252 unwind code bytes, 264160 data bytes, 5 exports mapped; 450/450 CRT initializers in order; 57047/57762 PE HIGHLOW sites verified`
  - `link_shineeng.py --partial`:
    - `.text`: `1,344,272 / 1,396,736` file bytes
    - `.rdata`: `72,880 / 73,728` file bytes
    - `.data`: `212,932 / 212,992` file bytes (**0 nonzero gaps remaining!** only the 3 zero-only holes = 60 B)
    - `.rsrc`: `8,192 / 8,192` file bytes
    - `.reloc`: `28,376 / 147,456` file bytes (reserved zero-filled space; encoder already verified 1:1 given the original 57,762 site list)
    - **Total (latest):** `1,692,076 / 1,843,200` file bytes (**91.8%**), `57,082 / 57,762` HIGHLOW sites, **21 gaps remaining** (`.text` `1,365,296 / 1,396,736`, `.rdata` `73,184 / 73,728`; per-section lines above predate this)
  - `python3 decomp/scripts/try_match.py --wip --check-regression`: **8/8 compiled, 0 ERR, 0 MATCH, 0 regression(s) vs baseline** (7 primary + 1 alt draft)
  - **Latest integration:** `CIdealWorld::StepBotNavigationPath` (`src/ShineEng/ideal_bot_step.cpp`) and `AICallback_OTHER_Deviation_Think` + `EvaluateBotDeviationStepCost` (`src/ShineEng/ideal_other_deviation.cpp`, moved out of `ideal_actor_callbacks.cpp`, no `FpoContext0`). `ideal_object.h` gained `AdvanceBotWaypointIndex()`; that header change flipped a scheduling tie in `DumpIdealWorldStateToLogFile`, fixed by dropping the unused `network_schedule.h` include from `ideal_world_dump.cpp`.
- **Recent commits** (`origin/main` is at `a2608621`; commits after it are local only, not pushed):
  - `9cfbb341` `decomp: add stack/register structural diffing and /FAcs slot report` (`--score-mode`/`--diff-mode {raw,stack,struct}` in `try_match.py`/`auto_search.py`, PE/call/tail-jmp `orig` reloc masking, `decomp/scripts/stack_slots.py`, 5 new tests in `test-try-match.py` — 18/18 passing; uncommitted doc updates in `decomp/MSVC6-BEHAVIOR.md` and `docs/SHINEENG-DECOMP-HANDOFF.md`)
  - `e61f7488` `scripts: Update decomp` (`auto_search.py` + `try_match.py` default `jobs = os.cpu_count()`)
  - `18dc626d` `docs: Update docs`
  - `42fcc8fc` `docs: Update decomp docs`
  - `2eaee3bf` `decomp: Added opt-in VC6 precompiled header (/Yc + /Yu) support`
  - `04bf22cd` `decomp(ShineEng): improve VolumeBuhh sub10 WIP draft (57 -> 43 diffs, no volatile)`
  - `48803372` `decomp(ShineEng): commit 12 WIP unmatched function drafts under src/ShineEng/wip`
  - `c8d3c3ee` `docs(ShineEng): add 1:1 decomp handoff for remaining 12 functions and 44 gaps`
  - `2d635617` `decomp: prioritize -I include dirs over live source dirs in try_match.py`
  - `a49ef994` `decomp(ShineEng): match AICallback_R_Fighting (5,700/5,700)`
  - `a2608621` `docs(decomp): update AGENTS.md with current build, try_match, MASM, and verification workflow`
  - `bfc0daa6` `decomp: add try_match.py variant harness, diff classifier, and /FAcs helper`
  - `cae45846` `decomp: support configurable DECOMP_BUILD_DIR and --build-dir`
  - `253c6b8b` `decomp(ShineEng): add MASM ml.exe support and match sound_mixa.asm (5,699/5,699)`
  - `969b49ff` `decomp(ShineEng): match SearchIdealWaypointGraph and CheckBotNavigationObstacleAndTrace (5,697/5,697)`
  - `af0e4878` `decomp: batch/parallelize VC6 builds with incremental caching and parallel diffing`

## 2. Hard Scope Boundaries & Environment Rules

- **Never touch `RendOGL`:** Another agent is concurrently working on `RendOGL.dll`. Never modify `RendOGL` sources, configs, `verify_rendogl.py`, `vc6_link.py`, Ghidra `/RendOGL.dll`, `progress/RendOGL*.csv`, or `RendOGL` entries in `decomp/progress.json`.
- **Never push** to remote unless explicitly requested.
- **Wine pipe hang trap:** Never use `subprocess.run(..., capture_output=True)` with Wine — always redirect stdout/stderr to a regular file (all scripts in `decomp/scripts/` already do this).
- **Exactness policy:** No embedded original bytes, no hand-written ASM substitutes for C++ functions, no artificial padding, no relaxed comparison masks.
- **Tooling reference:** See [decomp/AGENTS.md](../decomp/AGENTS.md) for full details. Key features and gotchas:
  - `python3 decomp/scripts/try_match.py --wip --check-regression` runs all 14 drafts in `decomp/src/ShineEng/wip/manifest.json` and checks against recorded baselines.
  - `try_match.py --flags` **replaces** default flags — always pass the full flag string (e.g., `--flags "/nologo /c /O2 /G5 /GX /EHc-"`).
  - `try_match.py -I decomp/src/ShineEng/wip/include` builds a runtime overlay over live headers (only the modified `ideal_object.h` lives in `wip/include/`), taking priority over live `decomp/src/ShineEng` so quoted includes resolve transitively.
  - **Structural/stack diff & `/FAcs` slot tooling (`9cfbb341`):**
    - `try_match.py --score-mode {raw,stack,struct}` and `--diff-mode {raw,stack,struct}` normalize stack displacements, branch targets, and GP registers with offset-independent original PE HIGHLOW + `call rel32` + tail `jmp rel32` + `fs:0x0` masking (scores all 9 WIPs structurally in ~0.62s via `wibo`).
    - `scripts/stack_slots.py` (also `try_match.py --stack-report [--all-slots]`) parses VC6 `/FAcs` listings, aligns compiled vs original stack slots, classifies `MATCH`/`PERM`/`SPLIT`/`MERGE`/`ONLY_COMP`/`ONLY_ORIG`, reports `Sz`/`Refs`/`Dens`/`Span`, and prints per-variable breakdowns (~0.2s/func).
    - **2 small `try_match.py` bugs to fix next:**
      1. Trailing 4-byte-aligned relocation-covered switch jump tables in `.text` (`+3d1c..+3d53` in `ideal_bot_step`, `+1468..+1493` in `ai_other_deviation`, `+0bd0..+0bfa` in `ai_rl_deviation`) are disassembled as bogus x86 instructions in `classify_diff` / `score_structural`, inflating `struct_diffs` (e.g. `struct=19` even on `exact=True` `ideal_bot_step`).
      2. In `classify_diff`, `_mask_reloc_pair` runs at raw byte offsets even when `diff_mode in ("stack", "struct")` and `spec is not None`, corrupting `orig` masking whenever `comp` has a size delta (skip `_mask_reloc_pair` and rely on `apply_orig_reloc_mask` in `stack`/`struct` modes).
  - **Opt-in VC6 PCH support (`2eaee3bf`) + `wibo` runner + pure-Python COFF parser:** pass `--pch-stop <header>` on CLI or `pch_stop="<header>"` to `try_match.eval_variants(...)` for multi-variant sweeps sharing an identical preamble through a common header. `diff_func.parse_obj_functions` now parses COFF `.obj` files in pure Python (345/345 identical to `objdump`, `0.056s` single-core vs `0.559s` 16-core `objdump`), and `try_match.py`/`auto_search.py` default `--runner` (`DECOMP_RUNNER`) to `auto` (preferring `wibo`, capping `/Yu` PCH batches at `WIBO_MAX_PCH_BATCH = 16` for `decompals/wibo#186`, and caching `/Yc` PCHs across waves in `auto_search.py`). Measured 256-variant wave speedups: `rules` `107 -> 317 var/s` (71–80% CPU), `advance` `141 -> 437 var/s` (68–70% CPU), `walk` `213 -> 1,059 var/s` (45–58% CPU). `scripts/build.py` still uses `wine`.
  - `ERR` output now prints the first lines of `CL.EXE` diagnostics; `--end-va` warns on trailing `0x90` NOP padding (`ideal_bot_aim_wip.cpp` unpadded end is `0x100d1b1c` vs padded `0x100d1b20`).
  - **Python harness gotchas:**
    - `spec = tm.resolve_target("ShineEng", va=..., end_va=...)`
    - `tm.eval_variants(variants, spec, symbol=..., flags=..., include_dirs=[Path(...)], pch_stop=...)` returns results **sorted by rank** (best first, NOT input order — always read `r.label`, `r.comp_len`, `r.len_delta`, `r.masked_diffs`, `r.first_diff`).
    - `tm.emit_facs(src, flags=..., include_dirs=[Path(...)])` requires `Path` objects (not `str`).
    - `pefile` is not installed; disassemble `../Bin/ShineEng.dll` directly with `objdump -d -M intel --start-address=... --stop-address=...`.
    - `shineeng_symbols.json` top-level list is `syms["units"]` (each containing `u["functions"]`).
  - `DECOMP_BUILD_DIR` / `--build-dir` overrides the build output directory.
  - Isolated snapshot: `/tmp/opencode/shineeng.VBQ8nA/repo/decomp/` (sync updated `shineeng_{symbols,addresses}.json` when integrating).
  - `decomp/tools/shineeng-crt/msvcrt.lib` is gitignored and present in both live and isolated trees.

## 3. Complete Inventory of Remaining Linker Gaps (21 as of latest link; sections below partly predate it)

### 3.1 Remaining C++ Functions (7 left; rows 5 and 6 below are now MATCHED & INTEGRATED)

Ordered by proximity to exact match (verified live via `try_match.py --wip --check-regression`):

| # | Function | VA Range (True Len) | Diffs / Match% | Best Draft (`decomp/src/ShineEng/wip/`) | Flags / EH |
|---|---|---|---|---|---|
| 1 | `CWorldCollision::WorldClipBoxTraceToBrush` | `0x10129c00..0x1012a179` (1,401 B) | **10** (99.3%) | `world_trace_brush_wip.cpp` | `/O2 /G5` |
| 2 | `AICallback_RL_Deviation_Think` | `0x100ab380..0x100abf7c` (3,068 B) | **10** (99.7%) | `ai_rl_deviation_wip.cpp` | `/O2 /G5 /GX /EHc-` |
| 3 | `CIdealWorld::FindBotPathToTargetList` | `0x100dbe50..0x100dc4a8` (1,624 B) | **13** (99.2%) vol; **19** plain | `ideal_bot_target_list_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154260`/`0x10163968` |
| 4 | `ServerExtractMapNameAndIntermissionSpawn` | `0x10055b10..0x10055ef7` (999 B) | **19** (98.1%) | `server_map_extract_wip.cpp` | `/O2 /G5 /GX`, EH `0x10152ff0`/`0x10160640` |
| 5 | `CIdealWorld::StepBotNavigationPath` | `0x100d2a20..0x100d6774` (15,700 B) | **0 (100.0%, `MATCH`)** saved in WIP — ready to integrate! | `ideal_bot_step_wip.cpp` (`-I decomp/src/ShineEng/wip/include`) | `/O2 /G5 /GX`, EH `0x10154210` |
| 6 | `AICallback_OTHER_Deviation_Think` | `0x100ac8a0..0x100add34` (5,268 B) | **0 (100.0%, `MATCH`)** saved in WIP — ready to integrate! | `ai_other_deviation_wip.cpp` (standalone uses `FpoContext0`; real TU replaces it with `EvaluateBotDeviationStepCost`) | `/O2 /G5 /GX /EHc-`, EH `0x10153c70`/`0x10162430` |
| 7 | `CIdealWorld::AdvanceBotWaypointIndex` | `0x100de9f0..0x100dff55` (5,477 B) | **118** (97.8%) | `ideal_bot_advance_wip.cpp` (`-I decomp/src/ShineEng/wip/include`) | `/O2 /G5 /GX` |
| 8 | `CIdealWorld::FindBotLedgeDropPath` | `0x100daad0..0x100dbe41` (4,977 B) | **3,109** (37.5%, **exact size**) | `ideal_bot_ledge_drop_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154240`/`0x101638f0` |
| 9 | `CIdealWorld::UpdateBotMovementAndAimControls` | `0x100ce580..0x100d1b1c` (13,724 B unpadded; `0x100d1b20` incl. 4 `0x90` pad bytes) | **10,394** (24.3%, **exact size** unpadded); **11,687** (14.9%, `+4 B` alt) | `ideal_bot_aim_wip.cpp`; `ideal_bot_aim_exact_size_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154210` |

Note: `FindBotLedgeDropPath` (`0x100daad0`) and `FindBotPathToTargetList` (`0x100dbe50`) share `.text` gap `0x0daad0..0x0dc4b0` (6,624 B).

**Base Quake II comparison** (`quake-2` checkout `372afde`). VC6 trials across all
ten drafts (nine functions) produced no improvement to the best same-size bodies.

- `qcommon/cmodel.c:989` matches the brush entry/exit tests and solid flags.
  Shine uses 0.0125 instead of 0.03125 and adds a texture-alpha scan. The
  scheduling difference at `+0x49a` is in that scan. Indexed sides, separate
  early-out tests, a shared fraction local and split plane-distance evaluation
  did not reduce it.
- `game/g_spawn.c:520`, `game/g_utils.c:116` and `ctf/p_hud.c:131` explain
  individual parsing, eight-choice and intermission idioms. Shine pools four
  groups of up to eight spawns. Quake II prioritizes intermission spots and
  falls back to start/deathmatch. Parser loop and local lifetime trials tied
  at best (19 diffs).
- `game/p_trail.c` tracks eight recent player positions. `game/m_move.c` probes
  ground support and steers monsters; `game/g_weapon.c:32` traces a shot and
  calls a monster dodge callback. None supplies Shine's waypoint expansion,
  landing scoring or multi-action evasion. `game/q_shared.c:681`-style guarded
  normalization reduced alternate aim to 11,364 diffs at 13,724 B, still behind
  primary aim (10,398 with padded comparison). Varying the two flag declarations
  did not improve primary aim. In the alternate ledge draft, folding temporary
  dot products into the alignment multiply reached 2,855 diffs at 5,017 B
  (+40 B); keep the +22 B draft for instruction-level comparison.

### 3.2 Per-Function Root Causes & Dead Ends

*(Previously #1 `VolumeBuhhApplyDamageToObjects` is now **MATCHED 100.0% (430/430 B, 0 diffs)** in `src/ShineEng/entity_projectiles.cpp` via `auto_search.py` using `center_style='inplace_center'` + `loop_style='nested_if'`, zero `volatile`.)*

1. **`WorldClipBoxTraceToBrush` (`0x10129c00..0x1012a179`, 1,401 B, 10 diffs):**
   - Single 4-instruction `/G5` scheduling hunk at `+049a`:
     - orig: `xor edx, edx; sub esi, eax; mov [esp+0x1c], ecx; mov [esp+0x14], ebx`
     - ours: `mov [esp+0x1c], ecx; mov [esp+0x14], ebx; xor edx, edx; sub esi, eax`
   - Exhausted: `msvc6.5`, `/O2 /G5 /GX`, `/O2 /G6`, `brush37.py` (1,201 variants), `brush_b1` (24 variants), **plus 279 fresh PCH variants**:
     - All 120 `x0` decl/init permutations (explicit `x0` adds a local & hurts stack layout).
     - All 24 `nox0` permutations (`x1, y0, y1, sum` uniquely hits 10 diffs).
     - All 120 outer-`column` init permutations.
     - All 16 hoist subsets (`x0/x1/y0/y1`) x 3 `sum` placements (`before_r`/`after_r`/`end`).
     - `for` comma init, `while` loop, `y0/y1` declared inside outer loop, `r + x`/`r + y`, `column < x1 + 1`.
   - **`MSVC6-decomp/c2/sched/` check:** `sched_ready_insert.c` breaks equal-priority ties strictly by pre-scheduling tuple `index`, and `sched_build_dependency_graph.c` checks `stack_slot_aliased_symbols` (note `_sum$1007` shares slot offset `8` with `_squared$1050`). Tested `union_tbr` (eliminating `&squared` `ADDRTAKEN`), `ptr_tbr`, `plain_inline`, and `sum_first`/`y0_sum_x1_y1` variants: all stayed at 10 diffs (or worsened to 25–27 diffs).

3. **`AICallback_RL_Deviation_Think` (`0x100ab380..0x100abf7c`, 3,068 B, 10 diffs):**
   - `ai_rl_deviation_wip.cpp` (`rl30.cpp`) matches 3,058/3,068 B; only prologue `+0004..+000d` differs (`mov ebx, [esp+0x60]; ...; push edi` vs `push edi; mov ebx, [esp+0x6c]`). The `+0bd0` diff reported by `try_match.py` is the already-verified 11-entry jump table data.
   - Removing `static_cast<CIdealObject* volatile&>(obj)` at line 142 (`plain_head.cpp`) fixes the prologue 100%, leaving `+0000..+07d6` and `+0804..+0bcf` 100% exact, and isolates all 32 diffs (`first=+0x377`) to `+07d7..+0803`: VC6 inserts `mov ebx, [esp+0x6c]` on the fall-through edge before `cmp ebp, 1` (`hoist_candidate_reloads.c`) instead of keeping `obj` spilled and reloading `[esp+0x70]` into `edi` at `+07e6` and `+0809`.
   - Compared against 100%-matched sibling `AICallback_GL_Deviation_Think` in `src/ShineEng/ideal_evasion.cpp` (same flags `/O2 /G5 /GX /EHc-`, zero `volatile`, uses `goto apply;` on `action = 3` and inner `float blast, closest, delay;` declarations): removing both `volatile` casts gives `3060 B (-8 B), 760 diffs` (with or without inner decls), and adding `goto apply;` on `action = 3` gives `3072 B (+4 B), 1625 diffs`.
   - Exhausted: `msvc6.5`, `rl36.py` (2,049 variants), 24 variants in `rl_b1`, and 22 variants in `rl_b2` (inline/forceinline helpers with/without volatile, `action != 1`, delayed `volatile` inside `if (list)`, `delay = 2` after counter).
   - **Latest `MSVC6-decomp` finding:** `a3_goto` (`if (blast > 200 && closest > 64) { action = 3; goto apply; }`) drops `StrDiff` from 39 → **15** (better than baseline's 18, though +4 B); full verified `volatile`/`sched_make_barrier`/`hoist_candidate_reloads` rules in [decomp/MSVC6-BEHAVIOR.md](../decomp/MSVC6-BEHAVIOR.md).

4. **`FindBotPathToTargetList` (`0x100dbe50..0x100dc4a8`, 1,624 B, 13 diffs vol / 19 diffs plain):**
   - Current WIP draft (`ideal_bot_target_list_wip.cpp`, `1624/1624 B`, 13 diffs) uses `volatile int` cast:
     ```cpp
     int idx = *(volatile int*)&current * 300 + p;
     CWaypointNode* node = (&frontier[0][0])[idx];
     ```
     Only 5 instructions remain at `+0120..+012d`:
     - orig: `lea eax,[eax+eax*4]; lea ecx,[eax+eax*4]; mov eax,edi; xor edi,edi; lea ecx,[eax+ecx*4]; mov ebx,[ebp+ecx*4-0xfe8]`
     - ours: `mov ecx,edi; xor edi,edi; lea eax,[eax+eax*4]; lea eax,[eax+eax*4]; lea eax,[ecx+eax*4]; mov ebx,[ebp+eax*4-0xfe8]`
   - **New root-cause finding:** plain non-volatile `CWaypointNode* node = frontier[current][p];` (`plain_2d`) compiles to **exact `1624/1624 B (+0)` and 19 diffs** (`+0000..+011c` and `+013e..+0658` are 100% byte-for-byte exact; `SHINE_GUARD` EH already disables LICM, so `volatile` is NOT needed for LICM).
     - All 19 diffs (`+011d..+013d`) collapse to **one register choice**: `orig` copies `p` (`edi`) into **`eax`** (`mov eax, edi`), forcing `current * 75` into **`ecx`** (`lea ecx, [eax+eax*4]`), which via WAR dependencies locks `mov eax, edi; xor edi, edi` to `+0126..+0128` and leaves `eax` free for `+0134: xor eax, eax; mov al, [ebx+0xfd]; cmp edi, eax`. `plain_2d` copies `p` into `ecx` (`mov ecx, edi`).
   - Exhausted: `msvc6.5`, `be50_b1` (38), `be50_b2` (31), `be50_b3` (16), plus all non-volatile indexing forms (`plain_2d`, 1D, `row_ptr`, `struct Row`, `typedef Row`, `FrontierAt`, outer `j/p/node/other`, `while p`, `p++`, `unsigned current`, `n > p`, `neighborCount > j`, `c*75*4`, `c*15*20`, `c*3*25*4`, splicing into `ideal_descent_search.cpp`).
   - **Latest `MSVC6-decomp` finding:** `g_local_rotation_cursor` resets once per function and advances on scaled `LEA`s (`[eax+eax*4]`), explaining the `{eax, ecx}` flip at `+0x11d..+0x136` (see [decomp/MSVC6-BEHAVIOR.md](../decomp/MSVC6-BEHAVIOR.md)).

5. **`ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10..0x10055ef7`, 999 B, 19 diffs):**
   - `server_map_extract_wip.cpp` (`999/999 B`, 19 diffs, improved `32 -> 26 -> 20 -> 19`).
   - Exact positions matched: `+004f lea ecx, [esp+0xb0]`, `+0056 types=0`, `+005a..+0066 counts[3,0,1,2]=0`, `+006e g_allowMapCvarOverrides=0`. Only 5 hunks remain (`text` load/store swapped with `found=0`, plus `ebp<->edi` on `counts[0]` and `esi<->ebx` on `__$EHRec$` in `+0043..+007d`).
   - **Important correction to prior `volatile text` conclusion:**
     - Sibling map-entity parsers by the same author (`ListMapsCommand` in `engine_commands.cpp:1226`, `ParseMapEntitiesForServerWindow` in `client_console_ui.cpp:1606`) literally write `while (1) { if (!data) break; CEntity* entity = ServerAllocateGenericIndexedObject(); parser.Reset(); data = parser.Parse(data); entity->ApplyMapKeyValuePairs(&parser); ... }` with **NO `volatile` and NO `ReadMapEntity`**.
     - `text` at `+006a` in `orig` was **non-volatile**: `volatile text` blocks hoisting `lea ecx, [esp+0xb0]` above `+0063`, whereas `orig` has `lea ecx` at `+004f` above `+006a` (matching non-volatile `map_w1vc_ftmx.cpp`).
     - 2x2x2 matrix between `wip` (19 diffs, 999 B) and `map_w1vc_ftmx.cpp` (282 diffs, 995 B): `ReadMapEntity` + `char* volatile&` keeps `counts[3]=esi, current/_stricmp=edi` (`999 B`), while `while(1)` or non-volatile `text` swaps `esi<->edi` (`995 B`). Non-volatile `while (text)` reproduces `orig`'s exact `counts[0]=ebp` and `__$EHRec$` sharing `counts[3]`'s zero reg, plus callee-saved `text`, but inverts the loop test to the bottom (`991 B`).
   - Confirmed `memset(counts, 0, sizeof(counts))` is genuine (explicit `counts[0..3]=0` shrinks `-8 B` to `991 B`).
   - Exhausted: `msvc6.5`, all 24 `TYCF` decl/init perms, `split_text_*`, `allow_before_T_*`, `ReadMapEntity` pointer/ref/bool variants (`rme4_*`), `MapCursor`, `ReadNext`, `while(1)`/`for(;;)`/`do..while`/`while(char* cur=text)`/`register`, `vfound`/`vtypes`, splicing into `server_map_lifecycle.cpp`, `/EHc-`.
   - **Latest `MSVC6-decomp` finding:** moving `text` after `found`/`types`/`counts` cuts `StrDiff` 4 → **2** (99.6%), leaving only `edi` vs `ebp` on `counts[0]` and `ebx` vs `esi` on `__$EHRec$ = 0` (`late_register_value_cse.c` LIFO value stack; see [decomp/MSVC6-BEHAVIOR.md](../decomp/MSVC6-BEHAVIOR.md)).

6. **`AICallback_Walk_GetTargetsFild` (`0x100bb610..0x100bbcc8`, matched):**
   - `decomp/src/ShineEng/ai_walk_targets.cpp` selects the waypoint pointer inside each random-choice branch. Merging the branches on an integer index instead changes register allocation as early as `+0x4f`.
   - Copy the chosen origin through a three-float temporary, set `moveTo`, then copy to `point` and assign `waypoint`. Both copies use X/Y/Z order. The history shift uses ordinary integer locals. With `ideal_classes.h` and `guard.h`, VC6 also orders the fallback loads at `+0x2a5` and `+0x2a8` correctly.

7. **`CIdealWorld::StepBotNavigationPath` (`0x100d2a20..0x100d6774`, 15,700 B) — SOLVED 0 DIFFS (saved in `ideal_bot_step_wip.cpp`, ready to integrate!):**
   - `ideal_bot_step_wip.cpp` now matches `15700/15700 B, 0 diffs, exact=True` (`145/145` stack slots exact, zero `volatile`, `/nologo /c /O2 /G5 /GX` + `-I decomp/src/ShineEng/wip/include`).
   - **Applied 0-diff recipe:**
     1. Remove function-top `float midSpeed;` (line 133) and make line 303 a block-local `float midSpeed = Length(owner->velocity);`.
     2. Declare `float down, up;` immediately before `if (path.cursor > 0)` (lines 596–608) and assign `down = -64; up = 18;` on all 3 non-`break` paths (`!onGround && !inWater`, inner `else`, outer `else`), renaming `midSpeed` → `up` in `case Environment:` and `case Point:`. (`count_stack_object_references.c` counts 8 unweighted refs for `up` *before* `cross_jump` merges the 3 stores back to 1 with 0 extra bytes, packing `_up` ahead of `_obstacle` [7] and sorting at `[ebp-0x70]` between `_radius` [8] and `_step` [8].)
     3. At line 375 (`dir[2] = 0; FastNormalize(dir);`), call a value-based helper `FastNormalizeHorizontal(float* v)`:
        ```cpp
        static inline void FastNormalizeHorizontal(float* v) {
            float square = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
            float half = square * 0.5f;
            unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
            float inv = *(float*)&bits;
            float scale = inv * (1.5f - inv * (inv * half));
            if (scale != 0) { v[0] *= scale; v[1] *= scale; v[2] *= scale; }
        }
        ```
        This leaves all other `FastNormalize` call sites (including `case Jump:` `+38c5`) untouched with `float& inv = *(float*)&bits;`, avoiding the `+2 B` regression while landing `[ebp-0x14]`/`[ebp-0x20]` exact at line 375 (`+11ef..+1206`).
   - **Integration checklist:** add `bool AdvanceBotWaypointIndex();` from `wip/include/ideal_object.h` into `src/ShineEng/ideal_object.h`, create `src/ShineEng/ideal_bot_step.cpp`, register in `config/shineeng_symbols.json`, remove `?StepBotNavigationPath@CIdealWorld@@QAEHXZ` from `config/shineeng_addresses.json`, and update `scripts/test-try-match.py:564` (which currently references `ideal_bot_step_wip.cpp`).

8. **`AICallback_OTHER_Deviation_Think` (`0x100ac8a0..0x100add34`, 5,268 B) — SOLVED 0 DIFFS (saved in `ai_other_deviation_wip.cpp`, ready to integrate!):**
   - `ai_other_deviation_wip.cpp` now matches `5268/5268 B, 0 diffs, exact=True` (standalone retains `FpoContext0`; real TU replaces it with `EvaluateBotDeviationStepCost` `748/748 B, 0 diffs, exact=True`, zero `volatile`, `/nologo /c /O2 /G5 /GX /EHc-`).
   - **Applied 0-diff recipe:**
     1. In `NormalizeProjectileDirection(float* dir)`, stage `float sq = dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]; float scale = InverseLength(sq);` — eliminates all 108 stack-slot diffs (`116 → 8 diffs`, `first=+0x12d4`).
     2. In `cases 7, 8, 9, 10`, replace `ScalePoint(step, forward/right, gravity * ±300);` with `CopyPosition(step, forward/right); ScaleVelocity(step, gravity * ±300);` — eliminates the remaining 8 x87 diffs (`8 → 0 diffs`, `exact=True`).
     3. Move `EvaluateBotDeviationStepCost` (`0x100ac560..0x100ac84c`, keeping `g_cvar_ai_trace_stats` and `RecordStringAndValueOccurrence` decls in `ideal_actor_callbacks.cpp` for `ScoreGrenadeDeviationDirection`) into a new TU `src/ShineEng/ideal_other_deviation.cpp` directly before `AICallback_OTHER_Deviation_Think` (matching their adjacent order in original `DeviationFromRocketsOProcs.cpp`), compiled with `/nologo /c /O2 /G5 /GX /EHc-`. Delete `FpoContext0`, register both in `config/shineeng_symbols.json`, and update `scripts/test-try-match.py:579` (which currently references `ai_other_deviation_wip.cpp`).

9. **`CIdealWorld::AdvanceBotWaypointIndex` (`0x100de9f0..0x100dff55`, 5,477 B, 118 diffs):**
   - `ideal_bot_advance_wip.cpp` (requires `-I decomp/src/ShineEng/wip/include`; improved `4225 -> 129 -> 123 -> 121 -> 118 diffs`, 97.8%).
   - `{ float t = impulse; velocity[2] = t + velocity[2]; }` fixed all 3 impulse hunks (`+0e7d`, `+113a`, `+13e7`). Plain `center = maxs + mins` fixed `+0829`.
   - Comparing `predictedWaypoint == target->node` while keeping the neighbor comparison unchanged saves one byte difference. Writing out the lower-bound addition on the second mover probe fixes the `fld`/`fadd` operands at `+0xef4` (two more bytes). `inlineMins` is a reconstruction aid; VC6 folds it at each call.
   - Only 14 hunks remain:
     - `[1]..[14]` (`+0280..+0569`): callee-saved reg cycle (orig `ebx=i, edi=target, ebp=node` with `dec ebx; sub edi, 0x14; test ebx, ebx; jl` vs compiled `ebp=i, ebx=target, edi=node` with `sub ebx, 0x14; dec ebp; js`).
     - **New finding (`dowhile_swap_dec`):** swapping `--target; --i;` -> `--i; --target;` immediately fixes **both** `edi = target` AND the exact loop-bottom sequence (`dec <i_reg>; sub edi, 20; test <i_reg>, <i_reg>; jl; jmp SHORT`), leaving only the single 2-way callee-saved swap between `i` (`ebp` vs `orig: ebx`, adding `+1 B` x2 for `[ebp+ebp*4+0]`, hence `5479 B, +2 B`) and `target->node` (`ebx` vs `orig: ebp`).
   - Exhausted: `adv_b1` (24), `adv_b2` (21), `adv_b3` (23), **plus 37 fresh PCH variants**: `for` direct/`goto`/`break`/`continue`, `while`, `for_dual_it`, `if_for_dec_swap`, explicit `tnode` (else/outer), `i` hoisted to `if`/function top, `target` before `i`, `register int i`, cmp/branch flips, plain `AddPoints`, swapped `AddPoints(c/d)` args.

10. **`CIdealWorld::FindBotLedgeDropPath` (`0x100daad0..0x100dbe41`, 4,977 B — MAJOR BREAKTHROUGH: `/tmp/sep_si.cpp` + `f_rep_all` has 0 regalloc diffs, 0 stack-slot diffs, only 3 micro-diffs left!):**
    - **Baseline WIP vs new draft:** `decomp/src/ShineEng/wip/ideal_bot_ledge_drop_wip.cpp` (`4,977/4,977 B`, `3,109 diffs`) is left untouched for now so `try_match.py --wip --check-regression` stays green (the `+22 B` shift in `TRY_DROP` shifts later byte offsets until closed). The breakthrough draft lives in `/tmp/sep_si.cpp` (`4,999/4,977 B`, `+22 B`, `first=+0x230`, **0 regalloc diffs, 0 stack-slot diffs**, `+0000..+022f` first 560 B 100% byte-for-byte exact, and `+1020..+10b8` 100% exact with `f_rep_all`).
    - **Why the baseline WIP's `4,977/4,977` was an accidental size cancellation and why `targets` stole `ebx`:** the old WIP had 6 genuine structural/idiom bugs (`+29 B` in `TRY_DROP` cancelling `-31 B` in the `attempt` tail). Fixing them cleanly (zero `volatile` in `TRY_DROP`) shifts `score_live_ranges.c` live-through loop-depth penalties (`-N * (1 << loop_depth)`) so **`n` automatically beats `targets` for `ebx`** across Loops 2, 3, and 4a, keeping `targets` in `[ebp+0xc]`.
    - **All 6 exact C++ fixes proven (recorded verbatim so work survives `/tmp/` cleanup):**
      1. **Clean 3D `TRY_DROP` (zero `volatile`):** Replace `NormalizeHorizontal` / `NormalizeAndGetLength` with plain 3D `Normalize3(float* v)` (`v[2]*v[2] + v[1]*v[1] + v[0]*v[0]`, `v[0] *= scale; v[1] *= scale; v[2] *= scale;`), `Normalize3Len(float* v)`, `Dot3(a, b)` (`a[0]*b[0] + a[1]*b[1] + a[2]*b[2]`), and inside each `side` branch:
         - `float dir[3] = { dx, dy, 0 };`
         - `point[0] += dx * 40; point[1] += dy * 40;`
         - `toGoal[2] = 0; toGoal[0] = points[0][0] - point[0]; toGoal[1] = points[0][1] - point[1]; Normalize3(toGoal); alignment = Dot3(toGoal, dir);`
         - `outward[0] = point[0] - ledge->origin[0]; outward[1] = point[1] - ledge->origin[1]; outward[2] = 0; length = Normalize3Len(outward);`
         - Both `< 64` and `>= 64` paths do `float d = Dot3(outward, dir); alignment *= d;` (forces `outward[axis] * -1.0f` before `* alignment`, matching `orig` `+0688: fmul -1.0f; fmul st, st(1)`).
         - **Verified `MSVC6-decomp` explanation (`c2/driver/compile_functions.c:190-196` & `c2/globopt/globopt_run.c`):** `Dot3(v, dir)` reads all 3 components of `v` throughout `globopt_run` (where all `globopt_dead_code_elim` passes run), keeping `toGoal[0..2]` and `outward[0..2]` live during DCE; then **`optimize_expression_trees(fn, 2)`** runs *after* `globopt_run` and constant-folds `v[i] * 0.0f -> 0`, leaving the dead stores intact without `volatile`.
      2. **`if (index == -1)`** (not `if (index < 0)`): matches `+0367: cmp [ebp-0x44], 0xffffffff; jne`.
      3. **`if (best > 0) { ... break; } ledge->dropScore = 100000000; if (attempt >= n) break;`** at the bottom of `for (int attempt = 0; attempt < 10; ++attempt)` (not `else if (best <= 0) { ... continue; }` before path search): VC6 threads `if (best < 0 && haveNear) { ... best = 1; }` straight into `++g_nWaypoint_search_gen`, placing `ledge->dropScore = 100000000; if (attempt >= n) break;` at `+0b47..+0b5e` 100% exact.
      4. **Direct `prev->origin` subtraction for `velocity`** (`velocity[0] = point[0] - prev->origin[0]; ...`, instead of `Subtract(velocity, point, prev->origin)` which added `+3 B` `add eax, 0xe8`), followed by `Normalize3(velocity)` in ZYX dot order.
      5. **Separate loop variable `int si`** for the `retryLanding` sample loop (`for (int si = 0; si < g_sBotWaypointGraph.sampleCount; ++si)`): reusing `i` caused `_i$` to pack with `_attempt$` at `-0x24`, shifting `_this$` to `-0x28` and cascading every stack slot. Separating `si` snaps **100% of stack slots** into exact match (`_this$`=`-0x24`, `_chosen$`=`-0x30..-0x28`, `_attempt$`=`-0x34`, `_outward$`=`-0x40..-0x38`, `_index$`/`_fallback$`=`-0x44`, `_n$`/`_limit$`=`-0x48`, `_toGoal$`=`-0x54..-0x4c`, `_ledge$`=`-0x58`, `_landings$`=`-0x68..-0x5c`, `_nearPoint$`=`-0x74..-0x6c`, `_velocity$`=`-0x80..-0x78`, `_i$`=`-0x84`, `_cost$`=`-0x88`, `_generation$`=`-0x90`, `fi`=`+0x10`) and matches `+0000..+022f` (first 560 B) 100% byte-for-byte.
      6. **`found >= 4` insertion sort (`f_rep_all`, matches `+1020..+10b8` 100% byte-for-byte):** Declare `bool replace;` and assign it on all 3 paths (`replace = true` after `for (k = 0; k < 4; ++k)` when `landings[3]->landingScore < node->landingScore`, `replace = false` in inner `else` and outer `else`), followed by `if (replace) { for (m = 2; m >= k; --m) landings[m + 1] = landings[m]; landings[k] = node; }`. VC6 threads away `replace` and places the shift loop after `else` falling into the next iteration.
    - **Exact 3 remaining micro-diffs (out of 4,977 B):**
      1. **`TRY_DROP` cross-jump (`+053c..+0990`, `+22 B` — ONLY size delta left):**
         - Verified `.rdata` constants in `Bin/ShineEng.dll`: `0x10156458 = double 0.2`, `0x101566b8 = double -0.1`, `0x10156658 = double 0.75`, `0x10156368 = float 64.0`, `0x10156370 = float -1.0`.
         - In `orig` (`+053c..+0999`): Case 0 (`+053c`) compares `fcomp 64.0f` and jumps `je` to Case 0xc0's `>= 64` (`+0972`) and `jmp` to Case 0x80's `< 64` `nearPoint` (`+07cc`); Case 0x40 (`+0670..+069f`) does `fcomp 0.2` and `jmp`s to Case 0x80's `+080e` (`fnstsw ax; test ah, 1; jne $L6978; fld; fcomp 0.75; fnstsw ax; test ah, 0x41; jne $L6993; jmp +0999`); Case 0x80 keeps `nearPoint` (`+07cc`) and `>= 64` (`+07fe`); Case 0xc0 jumps to Case 0x80's `nearPoint` and falls into `+0999: CopyPoint(chosen, point); best = 1; jmp +0a2d`.
         - In `/tmp/sep_si.cpp` (`+22 B`): Case 0 jumps to Case 0x80 *before* `fcomp 64.0f`; Case 0xc0 keeps `nearPoint`; and Case 0x40 (`0068e..006ad`, 31 B) does **not** cross-jump into Case 0x80 (`007f7..00816`, identical 31 B) — even when Case 0 is deleted (`s_no0`) or when `+6 B` (`++searchExpansions;`) is inserted before `0.75` (`s_plus`), proving it is NOT the 20-byte speed threshold in `c2/postopt/cross_jump_pair.c`!
         - Note: `nested_all` (`if (alignment >= -0.1) { ... if (length < 64) { ... } else { ... } }`) already moved `nearPoint` into Case 0x80 and matched Case 0x40's and Case 0xc0's `je; fmul -1; jmp nearPoint`, leaving only why Case 0x40's `fnstsw..jmp $L7563` failed to merge into Case 0x80 and why Case 0 kept `>= 64`.
         - **Immediate next diagnostic:** Inspect `s_plus` / `/O1` `.text` around `fcomp 0.2` and check `c2/postopt/tuples_equal.c` + `cross_jump_pair.c` + `cross_jump_label_refs.c` + `jump_optimize.c` (17-sweep cap `iVar2 < 0x11`, `jne` target label mismatch, or `{ ... }` lexical-scope tuples `0x1bc`/`0x1bd` — test expanding `TRY_DROP_D` without `{ ... }`, or as an inline helper function, or checking `HTTTEST` `100a05f4..100a0916`).
      2. **`+039a` (1-byte SIB swap, 0 B delta):** `orig` has `mov al, BYTE PTR [esi+ecx*1+0xda8]` vs our `mov al, BYTE PTR [ecx+esi*1+0xda8]` (`HTTTEST` `100a0514` also has `[i + ledge + disp]`). Next step: check `MSVC6-decomp/c2/lower/` address-mode selection (`pass_select_address_modes.c`).
      3. **`+128e` (2-byte reg-order swap, 0 B delta):** `orig` has `add eax, ecx; mov WORD PTR [ebx+0x52a], ax` vs our `add ecx, eax; mov WORD PTR [ebx+0x52a], cx`. Next step: test `int offset = approach.count;` (since `*out = approach;` precedes it) or `int count = path.count;`.
    - **Disproved approaches (do NOT repeat):** `volatile` in `NormalizeHorizontal`/`NormalizeAndGetLength`/`TRY_DROP`; reversing `if (found >= 4)` to `if (found < 4)`; `switch (side)` (`+188 B`); hoisting `alignment > 0.75` or `alignment > best` after the `if/else if` chain (`-36 B` / `-1 B` breaking stack slots); per-branch `float alignment, length` (`+146 B`); `Subtract(outward, point, ledge->origin)` (`+42 B`); `flags_ptr`/`flags_sub`/`flags_inline` for `+039a`; `out->count = offset + path.count` for `+128e`; 32 `C`/`N` early-`continue` vs nested combos (`+22`/`+30 B`).
    - **Cross-version note:** `Bin/ShineEng_original_CZ_disc.dll` (`push ref_va = 0x100dc00a`) is identical to target; `htttest/Bin/ShineEng.dll` (`push ref_va = 0x100a0df4`) is an earlier version pre-`nearPoint`.
    - **Scratch files currently in `/tmp/`:** `/tmp/sep_si.cpp` (best draft, needs `f_rep_all` applied), `/tmp/sep_si.cod`, `/tmp/ledge_orig.asm` (full objdump of `0x100daad0..0x100dbe41`).

11. **`CServer::GameRulesUpdateMatchStateAndLimits` (`0x100516a0..0x10052c2f`, 5,519 B) — MATCHED 100.0% (0 diffs, integrated into `src/ShineEng/rules_profile.cpp`):**
    - **Root cause:** The original function is structured in **two phases** before the time-limit check:
      1. Phase 1 (score-cvar update): `if (mode == RulesDeathmatch)` (compute `high`, update `g_cvar_sv_DomPoints`) `else if (mode == RulesTeam)` (compute `blueFrags`/`redFrags`, update `g_cvar_sv_ScoreBlue`/`g_cvar_sv_ScoreRed`).
      2. Phase 2 (lead announcements & score limits): `if (mode == RulesTeam)` -> `else if (mode == RulesCTF)` -> `else if (mode == RulesDeathmatch)` (`if (limit) { ... }`) -> `else if (mode == RulesDomination || mode == RulesAssault)`.
      In the deathmatch client limit loop, using `clients[i]` directly without a `CPlayerState* ps` temporary (`frags = clients[i].playerState->frags;`) resolves the final 2-byte diff to **0 diffs (5519/5519 B)** — without needing `#pragma inline_depth(3)` or `volatile`.
    - This naturally places DM's `if (limit)` block between `RulesCTF` and `RulesDomination`; VC6 threads the jump from Phase 1 DM into Phase 2 DM and `block_mover` Pass 1 splits `DM1`/`DM2` at `0x10051b16` (`jmp 0x10052462`), matching `0x10152dd0`/`0x10160078` EH metadata and closing all 4 nonzero `.data` gaps (`0x174624`, `0x174650`, `0x174688`, `0x1746d8`).
    - Registered 13 `.data` string literals + 6 shared COMDATs (`$`, `%s\n`, `TimeLimitHit`, and 3 `__real@4@...` floats) in `shineeng_symbols.json`, removed `?GameRulesUpdateMatchStateAndLimits@CServer@@QAEXXZ` and added `_g_matchStartSounds` + the 5 `g_flComment_*_timer` globals in `shineeng_addresses.json`, deleted `rules_match_update_wip.cpp` + its `manifest.json` entry + `_render_rules`/`"rules"` in `auto_search.py`.

12. **`CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580..0x100d1b1c`, 13,724 B unpadded / `13,728 B` padded):**
    - Against unpadded end `0x100d1b1c`, `ideal_bot_aim_wip.cpp` is **exact size `13,724/13,724 (+0)`**, `10,394 diffs` (`first=+0x37`: `mov byte ptr [ebp-0x31], 0` vs `mov byte ptr [ebp-0x21], cl`).
    - `ideal_bot_aim_exact_size_wip.cpp` (`slow_after_view`) is actually **`+4 B` (`13,728/13,724`, `11,687 diffs`, `first=+0x39`)** — it only appeared exact size against padded `0x100d1b20`.
    - Tested via `wibo`/PCH: `msvc6.4` and `msvc6.5` x (`/O2 /G5 /GX`, `/EHc-`, `/Ob2`, `/Ox`, `/G6`) plus 22 top-declaration/`inline_depth` variants; none improved on `10,394 diffs`.

### 3.2.1 `auto_search.py` Saturation Assessment

Use `python3 scripts/auto_search.py --list` from `decomp/` to see the active profiles. Revisit source structure before repeating a search that has plateaued.

### 3.2.2 `MSVC6-decomp` / `MSVC6-tooling` Assessment & Empirical Checks

Summarized in `decomp/AGENTS.md` alongside the new `auto_search.py` generic template options (`--template <file>` with `/*@AXES {...} @*/` or inline `/*@axis: a | b @*/`, `--dll-target`, `--mode exhaustive`, `--diff-best [N]`, `--quiet`, useful for the 5 WIPs without hardcoded profiles):

- **`../../MSVC6-decomp` (high diagnostic value for `/O2` `ShineEng`):** Ghidra output of `CL`/`C1`/`C1XX`/`C2` directly exposes the exact C2 tie-break and layout rules blocking our WIPs: `c2/frame/` (`order_stack_object.c`, `join_or_create_stack_slot.c`, `pack_stack_slots.c`, `sort_stack_slots_by_density.c`, running **before** `jump_optimize`/`block_mover` per `compile_functions.c:275-309`), `c2/postopt/block_mover.c`, `c2/sched/` (`sched_compute_priorities.c`, `sched_ready_insert.c`, `sched_build_dependency_graph.c`), `c2/regalloc/` (`score_live_ranges.c`, `build_live_ranges.c`, `choose_register_for_live_range.c`, `hoist_candidate_reloads.c`), and `c2/x87/`.
  - **Newly verified C2 rules (from `FindBotLedgeDropPath`):**
    - `c2/driver/compile_functions.c:190-196` & `c2/globopt/globopt_run.c`: `optimize_expression_trees(fn, 2)` runs *after* `globopt_run` (where all `globopt_dead_code_elim` passes live), so constant-folding `Dot3(v, {dx, dy, 0})` folds `v[i]*0.0f -> 0` while preserving dead vector component stores without `volatile`.
    - `c2/regalloc/score_live_ranges.c`: penalizes live-through basic blocks by `-N * (1 << loop_depth)`.
    - `c2/postopt/cross_jump_pair.c` & `tuples_equal.c`: `/O2` speed mode requires `> 20` encoded bytes (`(-(g_opt_favor_speed != 0) & 0x12) + 2`) unless preceded by an unconditional branch/label, and compares tuples via `tuples_equal` (`operand_lists_equal_skipping_memeffects` + `cond_cells` + adjacent-label check).
- **`../../MSVC6-tooling` (low overall value for `/O2` `ShineEng`):**
  - `frameorder.rs` and `probes/c2-od-frame-*` model `/Od` name-hash ordering, **not** `/O2` `pack_stack_slots`.
  - Header context can affect scheduling. Test a minimal set of required headers again after a structural change, even if a previous draft appeared insensitive to declaration order.
  - `bssplan.rs`, `dataseat.rs`, `tuorder.rs`, and `link-*` probes target `.bss`/LINK/IAT ordering (relevant to `link_rendogl.py`), not `ShineEng`'s remaining 9 WIP functions (0 orphan `.rdata` gaps, 0 `.bss` ordering blockers).
  - **Useful exceptions:** `probes/*.expect` for quick verified VC6 rules, and `CL /Bk` IL decoding (`msvc6-il` / `msvc6t il dump|funcs|ids`) + `crates/msvc6-il/src/inline.rs` (`FREE_CB=40`, `RUNNING_CAP=35000`, `root_budget = clamp(2*cb, 1000, 35000)`) for inliner budget questions (`GameRulesUpdateMatchStateAndLimits`, `StepBotNavigationPath`, `UpdateBotMovementAndAimControls`).

### 3.3 Non-Code Gaps

- **3 `.text$x` EH gaps (112 B):**
  - `0x152ff0` (32 B) — `0x10055b10`
  - `0x154210` (16 B) — `0x100ce580`
  - `0x154240` (64 B) — `0x100daad0` / `0x100dbe50`
- **8 `.rdata` gaps (544 B):**
  - `0x1015a7fc..0x1015a81c` (32 B): `CIdeal_AI_World::mfKnockOnKeys`
  - `0x1015a888..0x1015a8e0` (88 B): `CIdeal_AI_World::mfBuildTraceWithDownwardsJumping` / target list
  - `0x1015ab28..0x1015ab40` (24 B), `0x1015ab50..0x1015ab60` (16 B), `0x1015abc0..0x1015abc8` (`double 0.01`)
  - EH data: `0x10160640` (40 B), `0x101637b8..0x10163820` (104 B), `0x101638f0..0x101639d8` (232 B)
- **0 nonzero `.data` gaps** (all 4 gaps previously owned by `0x100516a0` are closed!)
- **3 zero-only `.data` holes (60 B, verified 100% zero in `Bin/ShineEng.dll`; do NOT add artificial padding):**
  - `0x168718..0x168720` (8 B): before `g_discoverySendScheduledCallback` (`0x10168720`) in `network_schedule.cpp` (0 code refs).
  - `0x16e3b4..0x16e3d8` (36 B): between `g_shockDirections[50]` (ends `0x1016e3b4`) in `client_effects.cpp` and `g_effectRing` (`0x1016e3d8`); loop at `0x100183fb` compares `ebp` to `0x1016e3bc` (`&g_shockDirections[50][2]`).
  - `0x16e448..0x16e458` (16 B): between `g_effectRing[14]` (ends `0x1016e448`) in `client_radial_effects.cpp` and `"F:\\prejects\\shine2\\..."` (`0x1016e458`); loops at `0x1001866a` and `0x10018a74` compare to `0x1016e44c` (`&g_effectRing[14][1]`).
- **1 `.reloc` gap (119,080 B):** `0x19e000..0x1bb128` — encoder already verified 1:1 once all 57,762 HIGHLOW sites are assigned.

### 3.4 Sibling Binaries & Earlier `ShineEng.dll` Builds on Disk

Checked all other binaries in `/home/c0rn3j/_MOUNT_AI/HTT/` for PDBs, debug directories (`dbg_sz`), C++ exports, Rich headers, and matching function markers:

- **Not useful for the remaining 12 functions (all `dbg_sz=0`, 0 C++ exports, no PDBs):**
  - `../Bin/interrack.dll` (65 KB): Borland-compiled InterSense head tracker DLL (`TrackerInit`/`TrackerRead`, `@__lockDebuggerData$qv`) — unrelated to Shine engine code.
  - `../Bin/ShineEd.exe`, `../Bin/srad/ShineRadiant/ShineRadiant.exe`, `../Bin/srad/ShineRadiant/ShineMap.exe`: no debug info/PDBs, no C++ exports, none of the 12 server/bot/collision functions (`ShineRadiant`/`ShineMap` only share renderer/effector pieces like `TArray.h` and `Material.cpp`).
  - `../Bin/Shine.exe` / `../htttest/Bin/Shine.exe`: tiny 28 KB launchers (3 C exports).
  - No `.pdb`, `.lib`, or source `.h` files exist outside `shine-rust` (`../Bin/srad/unnamed.map` is a Radiant level map).
  - Installers/patches also present under `../NMG-archive/` (`httdemo.exe`, `HTTPatch.exe`, `GameStar-2001-11/HTTGPatch2_102.EXE`) — not yet unpacked/inspected.
  - **`../2000-12-27/`** (older Dec 2000 DLLs): inspected — no PDBs/debug info, earlier build like `HTTTEST`/`CZ_DISC`, no new exact-match codegen leverage for Nov 2001 `ShineEng.dll`.
- **Two earlier `ShineEng.dll` builds on disk (useful for cross-version diffing vs target `../Bin/ShineEng.dll`, Nov 2001, `ts=0x3bf538f0`, VC6 SP4 `build=8799`):**
  - **`../Bin/ShineEng_original_CZ_disc.dll`** (`1,794,048 B`, March 2001, `ts=0x3aa4d76c`, VC6 SP4 `build=8799`, `D:\MyProj\Engine3D\Shine\MyGame\...`; no `VolumeBuhh` yet).
  - **`../htttest/Bin/ShineEng.dll`** (`1,380,352 B`, July 2000, `ts=0x3969c03c`, VC6 RTM `build=8168`, `D:\MyProj\Engine3D\Shine\MyGame\...`; has extra `SHINE_GUARD` names like `mfCheckObjectives`, `mfCreateProcedure`).
- **Concrete clues extracted from `CZ_DISC` and `HTTTEST`:**
  1. **`CServer::GameRulesUpdateMatchStateAndLimits`** (`CZ_DISC`: `FragHit` xrefs `0x1005cdcc`/`0x1005cfb4`, `BlueCaptureHit` `0x1005cb21`/`0x1005d2ac`): Even before `if (DomPoints != high)` existed, `CZ_DISC` **still** split `RulesDeathmatch` at its first unconditional `jmp` (`0x1005c3fb: jmp 0x1005cd74`, right after `ConsoleVariableSetFloatValue`, *before* `if (limit)` and *before* `NameHandle("FragHit", 0)`), placing `DM2` between `RulesCTF` and `RulesDomination` (and emitting `'FragHit'` in `.data` between `'1flag'` and `'RedCaptureHit'`). This proves the `DM2` split is **unrelated to `NameHandle`/`RuleLocalized`**, and is caused by an invariant structural property present in both March and Nov 2001. `CZ_DISC` also has the identical `mov ecx, [ebp+...]; lea eax, [ecx+idx]; mov ecx, [ecx+idx]` DM client-loop header (`0x1005cd98`). Also ruled out remaining VC6 flags on `rules_match_update_wip.cpp` (`/MD`, `/MT`, `/LD`, `/GR`, `/EHa`, `/Oa`, `/Ow`, `/Op`, `/Oy-`, `/Gf`, `/GF`, `/Zi`, `/Z7`, `/GB`, `/G4`, `/Gy`, `msvc6.5`).
  2. **`AICallback_Walk_GetTargetsFild`** (`HTTTEST` `0x1008d6b8`, `CZ_DISC` `0x100bdc04`): `HTTTEST` lacks the history shift. `CZ_DISC` and Gold both shift history backwards; their loop instructions differ.
  3. **`CIdealWorld::StepBotNavigationPath`** (`CZ_DISC` `0x100d2bf0..0x100d6954`, `sub esp, 0x588` vs target `0x590`): Confirms `_square` at `[ebp-0x14]`, `_bits` at `[ebp-0x1c]`, and `inv` at `[ebp-0x14]` (`float inv = *(float*)&bits;`, NOT `float&`). `CZ_DISC` *did* use `[ebp-0x34]` (for `_midSpeed` and `16.0f`/`10.0f`), isolating the refactored section (`+2c5b..+3113`, `Ideal_AI_World.cpp` lines `4689 -> 4811`) that changed stack coloring between March and Nov 2001.
  4. **`CWorldCollision::WorldClipBoxTraceToBrush`** (`CZ_DISC` `0x10126170..0x101266e9`): Despite `CollisionMaterial` being refactored from a fixed 3-map array to dynamic pointers (yielding different registers and stack slots), `CZ_DISC` (`0x1012660c..0x1012661e`) **still** schedules `xor edx, edx` (`sum = 0`) immediately after `mov [esp+0x40], edx` (`y0`) and *before* storing `x1`/`y1`.
  5. **`MapExtract` / `RL_Deviation` / `TargetList` / `AdvanceBot` / `LedgeDrop`**: Already essentially identical in `CZ_DISC` (`HTTTEST` `MapExtract` `0x10049960` predates `CMapKeyParser`'s EH destructor and confirms `memset(spawns, 0, 128)` + storing/reloading `text` on stack).

## 4. Integration & Verification Playbook

When a function reaches 0 diffs with `try_match.py`:

1. Add/splice into the owning `.cpp` TU under `decomp/src/ShineEng/` (if modifying a shared header like `ideal_object.h`, check for `$T` label renumbering in `cpu_detect.cpp` and rebuild all `ShineEng` units).
2. Register the unit, function (`va`, `end_va`, `symbol`, optional `eh`), and **every** pooled `.rdata`/`.data` symbol emitted by its `.obj` in `decomp/config/shineeng_symbols.json`. Remove any superseded external address entry in `decomp/config/shineeng_addresses.json`.
   - **Bash quoting gotcha:** Never pass decorated names containing `$AA` / `$T` inside double-quoted `python3 -c "..."` — use a single-quoted heredoc `python3 - <<'EOF'`.
3. Remove the matched WIP file and its `decomp/src/ShineEng/wip/manifest.json` entry.
4. Run the full verification suite:
   ```bash
   cd decomp
   python3 scripts/build.py --target ShineEng
   python3 scripts/diff_func.py --target ShineEng --write-progress --only-diffs
   git diff --stat progress.json   # confirm only ShineEng changed
   python3 scripts/verify_shineeng.py
   python3 scripts/link_shineeng.py --partial --gaps /tmp/link-next.json
   python3 scripts/try_match.py --wip --check-regression
   ```
5. Sync updated `decomp/config/shineeng_{symbols,addresses}.json` to `/tmp/opencode/shineeng.VBQ8nA/repo/decomp/config/` if that directory exists.
6. Commit **only** ShineEng files (never `git add -A`, never touch `RendOGL` or unrelated files).
7. Once all 44 gaps are closed, run the independent linker **without** `--partial` and require whole-file byte-for-byte equality and matching SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`:
   ```bash
   python3 decomp/scripts/link_shineeng.py --output /tmp/ShineEng.rebuilt.dll
   sha256sum /tmp/ShineEng.rebuilt.dll ../Bin/ShineEng.dll
   ```

## 5. What We Are Getting Stuck On & What Could Help

Two of the largest remaining functions (`StepBotNavigationPath` 15,700 B + `AICallback_OTHER_Deviation_Think` 5,268 B = **20,968 B, >40% of remaining unmatched code**) are now **solved at 0 diffs (`exact=True`) in-memory** and ready to integrate next session, leaving effectively **7 functions**:

- **Bucket A — 4 tiny tie-breakers (10–19 diffs, 98.1%–99.7%):**
  `WorldClipBoxTraceToBrush` (10), `AICallback_RL_Deviation_Think` (10), `FindBotPathToTargetList` (13/19), `ServerExtractMapNameAndIntermissionSpawn` (19).
  - Algorithm, CFG, and size are already solved; save broad blind sweeps here until after the structural/stack functions below are closed.
  - Blocked on **VC6 SP4 `c2.dll` micro-tie-breaking**: register-coloring (`color()`) / `g_local_rotation_cursor` tie order, Pentium `/G5` instruction scheduler ties (`WorldClipBoxTraceToBrush` `+049a`), and `ADDRTAKEN` / `volatile` trade-offs (`RL_Deviation`, `FindBotPathToTargetList`, `ServerExtractMapNameAndIntermissionSpawn`).

- **Bucket B — 3 remaining structural/stack functions:**
  - `CIdealWorld::AdvanceBotWaypointIndex` (118 diffs, 5,477 B, 97.8%): single loop callee-saved reg-swap (`--i; --target;` already fixes `edi` + loop bottom).
  - `CIdealWorld::FindBotLedgeDropPath` (baseline WIP `3,109 diffs`, **new `/tmp/sep_si.cpp` + `f_rep_all` draft: `4,999/4,977 B`, `+22 B`, 0 regalloc diffs, 0 stack-slot diffs**): only 3 micro-diffs remain (`TRY_DROP` `+22 B` cross-jump, `+039a` SIB swap, `+128e` `add` reg swap).
  - `CIdealWorld::UpdateBotMovementAndAimControls` (10,394 / 11,687 diffs, 13,724 B unpadded): largest remaining structural diff.

### Concrete Ordered Next Steps

1. **Land the 2 verified `0-diff` matches immediately (`20,968 B`, >40% of remaining unmatched code):**
   - Integrate `CIdealWorld::StepBotNavigationPath` (`src/ShineEng/ideal_bot_step.cpp`, add `AdvanceBotWaypointIndex` decl to `src/ShineEng/ideal_object.h`, update `shineeng_symbols.json`/`shineeng_addresses.json`, update `scripts/test-try-match.py:564`).
   - Integrate `AICallback_OTHER_Deviation_Think` + `EvaluateBotDeviationStepCost` (`src/ShineEng/ideal_other_deviation.cpp`, no `FpoContext0`, update `shineeng_symbols.json`, update `scripts/test-try-match.py:579`).
   - Run full verification: `build.py --target ShineEng`, `diff_func.py --target ShineEng --write-progress --only-diffs`, `verify_shineeng.py`, `link_shineeng.py --partial`.
2. **Fix the 2 small `try_match.py` reporting bugs + unit tests:**
   - Trim trailing 4-byte-aligned relocation-covered switch jump tables from `classify_diff` / `score_structural` disassembly.
   - Skip `_mask_reloc_pair` in `stack`/`struct` modes when `spec is not None` (rely on `apply_orig_reloc_mask`).
3. **Apply the proven `stack_slots.py` + `--diff-mode struct` + targeted `MSVC6-decomp` workflow (which cracked 21 KB in minutes) in order:**
   - `FindBotLedgeDropPath` (3 micro-diffs left from `/tmp/sep_si.cpp` + `f_rep_all` — diagnose Case 0x40 cross-jump via `s_plus`/`.text` and `c2/postopt/`, check `pass_select_address_modes.c` for `+039a`, test `int offset = approach.count;` / `int count = path.count;` for `+128e`).
   - `AdvanceBotWaypointIndex` (resolve the single callee-saved swap `i` `ebp↔ebx` / `target->node` `ebx↔ebp`).
   - `UpdateBotMovementAndAimControls` (run `stack_slots.py` + structural diff + PCH structural sweeps).
   - Finally, the 4 tiny tie-breakers (`WorldClipBoxTraceToBrush`, `AICallback_RL_Deviation_Think`, `FindBotPathToTargetList`, `ServerExtractMapNameAndIntermissionSpawn`).

## 6. WIP Drafts in the Repo

All unmatched drafts live unregistered in `decomp/src/ShineEng/wip/` (not in `shineeng_symbols.json`, so the verified 5,705/5,705 build is unaffected) and are indexed in `decomp/src/ShineEng/wip/manifest.json`. Run all drafts and verify against recorded baselines with:

```bash
python3 decomp/scripts/try_match.py --wip --check-regression
```

You can also pass filename/name filters. `wip/include/` stores only the modified `ideal_object.h` override (adding `bool AdvanceBotWaypointIndex();`); `try_match.py -I` overlays it at runtime over live headers so quoted includes resolve transitively without duplicating the header tree. Check `wip/manifest.json` for per-draft baselines and flags. `ai_walk_targets.cpp` uses `/O2 /G5 /GX` without `/EHc-`, while `ai_other_deviation_wip.cpp` requires `/EHc-` and `FpoContext0`.
