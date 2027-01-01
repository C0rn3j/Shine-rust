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
  - `diff_func.py --target ShineEng --write-progress --only-diffs`: **5,711/5,711** configured functions, **1,321,540/1,321,540 B** after relocation masking.
  - `verify_shineeng.py`: `5711 functions, 1321540 bytes identical after 65776 fixups; 13326 unwind code bytes, 264523 data bytes, 5 exports mapped; 450/450 CRT initializers in order; 57432/57762 PE HIGHLOW sites verified`
  - `link_shineeng.py --partial`:
    - `.text`: `1,382,992 / 1,396,736` file bytes
    - `.rdata`: `73,552 / 73,728` file bytes
    - `.data`: `212,932 / 212,992` file bytes (**0 nonzero gaps remaining!** only the 3 zero-only holes = 60 B)
    - `.rsrc`: `8,192 / 8,192` file bytes
    - `.reloc`: `28,376 / 147,456` file bytes (reserved zero-filled space; encoder already verified 1:1 given the original 57,762 site list)
    - **Total:** `1,710,140 / 1,843,200` file bytes (**92.8%**), `57,467 / 57,762` HIGHLOW sites, **10 gaps remaining**
  - `python3 decomp/scripts/try_match.py --target ShineEng --wip --check-regression`: **2/2 compiled, 0 regressions** (1 primary + 1 alternate).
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
  - `python3 decomp/scripts/try_match.py --wip --check-regression` runs all drafts in `decomp/src/ShineEng/wip/manifest.json` and checks against recorded baselines.
  - `try_match.py --flags` **replaces** default flags — always pass the full flag string (e.g., `--flags "/nologo /c /O2 /G5 /GX /EHc-"`).
  - `try_match.py -I <override-dir>` overlays modified headers on `decomp/src/ShineEng` so quoted includes resolve transitively.
  - **Structural/stack diff & `/FAcs` slot tooling (`9cfbb341`):**
    - `try_match.py --score-mode {raw,stack,struct}` and `--diff-mode {raw,stack,struct}` normalize stack displacements, branch targets, and GP registers with offset-independent original PE HIGHLOW + `call rel32` + tail `jmp rel32` + `fs:0x0` masking (scores all 9 WIPs structurally in ~0.62s via `wibo`).
    - `scripts/stack_slots.py` (also `try_match.py --stack-report [--all-slots]`) parses VC6 `/FAcs` listings, aligns compiled vs original stack slots, classifies `MATCH`/`PERM`/`SPLIT`/`MERGE`/`ONLY_COMP`/`ONLY_ORIG`, reports `Sz`/`Refs`/`Dens`/`Span`, and prints per-variable breakdowns (~0.2s/func).
    - Trailing 4-byte-aligned relocation-covered switch jump tables in `.text` (e.g. `+3d1c..+3d53` in `ideal_bot_step`, `+1468..+1493` in `ideal_other_deviation`, `+0bd0..+0bfa` in `ai_rl_deviation`) are trimmed via `trim_trailing_jump_table` in `disassemble_bytes`, `eval_variants`, `run_wip_manifest`, `score_structural`, `classify_diff`, and `stack_slots.compare_stack_slots`.
    - `classify_diff` clones `orig_insns` (non-mutating) and skips `_mask_reloc_pair` in `stack`/`struct` modes so shifted compiled relocation offsets cannot corrupt non-relocated `orig` instructions (relying on `apply_orig_reloc_mask` when `spec is not None`).
    - `disassemble_bytes` now passes `--insn-width=16` to `objdump` and defensively merges empty-text continuation lines into the preceding `Insn.raw`, fixing wrapped >7-byte x86 instructions (e.g. 10-byte `mov DWORD PTR [ebp-0xac], 0xbf800000`) (`21/21` tests in `test-try-match.py`).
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

## 3. Remaining Linker Gaps (10)

### 3.1 Remaining C++ Functions (1 left)

Ordered by proximity to exact match (verified live via `try_match.py --wip --check-regression`):

| # | Function | VA Range (True Len) | Diffs / Match% | Best Draft (`decomp/src/ShineEng/wip/`) | Flags / EH |
|---|---|---|---|---|---|
| 1 | `CIdealWorld::UpdateBotMovementAndAimControls` | `0x100ce580..0x100d1b1c` (13,724 B unpadded; `0x100d1b20` incl. 4 `0x90` pad bytes) | **10,394** (24.3%, **exact size** unpadded, `StrDiff=540` / 90.5%); **11,431** (unpadded `StrDiff=202` / 96.45%, **exact size** alt) | `ideal_bot_aim_wip.cpp`; `ideal_bot_aim_exact_size_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154210` |

*(Matched & integrated: `AICallback_RL_Deviation_Think` `0x100ab380..0x100abf7c` 3,068 B in `src/ShineEng/ideal_evasion.cpp`; `CIdealWorld::StepBotNavigationPath` `0x100d2a20..0x100d6774` 15,700 B in `src/ShineEng/ideal_bot_step.cpp`; `AICallback_OTHER_Deviation_Think` `0x100ac8a0..0x100add34` 5,268 B in `src/ShineEng/ideal_other_deviation.cpp`.)*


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

1. **`WorldClipBoxTraceToBrush` (`0x10129c00..0x1012a179`, 1,401 B, matched):**
   - `decomp/src/ShineEng/world_trace_brush.cpp` uses flat texture projection sums and `h *= v - floor(v)`. The three eliminated x87 markers let VC6 schedule the column subtraction with the bounds stores. See [the VC6 notes](../decomp/MSVC6-BEHAVIOR.md) for the 81-tuple window and [the physics reference](PHYSICS-RE.md#texture-dependent-brush-hits-across-builds) for alpha sampling.

3. **`AICallback_RL_Deviation_Think` (`0x100ab380..0x100abf7c`, 3,068 B) — MATCHED (0 diffs, zero `volatile`s):**
   - Integrated into `src/ShineEng/ideal_evasion.cpp` directly between `AICallback_GL_Deviation_Think` and `AICallback_RL_Deviation_EventEntry`. Removing both `volatile` casts, matching sibling `GL_Deviation_Think`'s `goto apply;` on `action = 3`, and writing explicit `if (blast > 200 && closest > 64) { action = 0; goto apply; }` eliminates the `+0x37b` reload hoist and matches all 3,068 B byte-for-byte.

4. **`FindBotPathToTargetList` (`0x100dbe50..0x100dc4a8`, matched):**
   - In `src/ShineEng/ideal_descent_search.cpp`, use `landingGeneration = ++g_nWaypoint_search_gen;` followed by `targets[0]->searchGeneration = landingGeneration;` and plain `frontier[current][p]`. Taking the generation from a local temporary instead of the member changed register allocation in the later index computation (19 differing bytes). Compiling after the ledge routine alone did not resolve it.
   - With SP4 `/O2 /G5 /GX`, the third scaled LEA writes ECX, leaving EAX for the copy of `p` from EDI and the neighbor count. Verified all 1,624 bytes and 52 fixups, the 21-byte EH thunk at `0x10154260`, and 112 bytes of unwind data at `0x10163968`. `FindBotEscapePath` remains exact in the same unit.

5. **`ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10..0x10055ef7`, 999 B, matched):**
   - `decomp/src/ShineEng/server_map_extract.cpp` initializes `found` before `types`, clears the counts before the spawn pointers, and reads the entity text into a plain pointer. Use `while (1)` with an explicit null check. See `decomp/MSVC6-BEHAVIOR.md` for the register and loop comparisons.
   - The partial linker places the parser cleanup and handler at `0x10152ff0` and the unwind data at `0x10160640`.

6. **`AICallback_Walk_GetTargetsFild` (`0x100bb610..0x100bbcc8`, matched):**
   - `decomp/src/ShineEng/ai_walk_targets.cpp` selects the waypoint pointer inside each random-choice branch. Merging the branches on an integer index instead changes register allocation as early as `+0x4f`.
   - Copy the chosen origin through a three-float temporary, set `moveTo`, then copy to `point` and assign `waypoint`. Both copies use X/Y/Z order. The history shift uses ordinary integer locals. With `ideal_classes.h` and `guard.h`, VC6 also orders the fallback loads at `+0x2a5` and `+0x2a8` correctly.

7. **`CIdealWorld::StepBotNavigationPath` (`0x100d2a20..0x100d6774`, 15,700 B) — SOLVED 0 DIFFS (saved in `ideal_bot_step_wip.cpp`, ready to integrate!):**
   - `ideal_bot_step.cpp` matches `15700/15700 B, 0 diffs, exact=True` (`145/145` stack slots exact, zero `volatile`, `/nologo /c /O2 /G5 /GX`).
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

8. **`AICallback_OTHER_Deviation_Think` (`0x100ac8a0..0x100add34`, 5,268 B) — SOLVED 0 DIFFS (saved in `ai_other_deviation_wip.cpp`, ready to integrate!):**
   - `ai_other_deviation_wip.cpp` now matches `5268/5268 B, 0 diffs, exact=True` (standalone retains `FpoContext0`; real TU replaces it with `EvaluateBotDeviationStepCost` `748/748 B, 0 diffs, exact=True`, zero `volatile`, `/nologo /c /O2 /G5 /GX /EHc-`).
   - **Applied 0-diff recipe:**
     1. In `NormalizeProjectileDirection(float* dir)`, stage `float sq = dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]; float scale = InverseLength(sq);` — eliminates all 108 stack-slot diffs (`116 → 8 diffs`, `first=+0x12d4`).
     2. In `cases 7, 8, 9, 10`, replace `ScalePoint(step, forward/right, gravity * ±300);` with `CopyPosition(step, forward/right); ScaleVelocity(step, gravity * ±300);` — eliminates the remaining 8 x87 diffs (`8 → 0 diffs`, `exact=True`).
     3. Move `EvaluateBotDeviationStepCost` (`0x100ac560..0x100ac84c`, keeping `g_cvar_ai_trace_stats` and `RecordStringAndValueOccurrence` decls in `ideal_actor_callbacks.cpp` for `ScoreGrenadeDeviationDirection`) into a new TU `src/ShineEng/ideal_other_deviation.cpp` directly before `AICallback_OTHER_Deviation_Think` (matching their adjacent order in original `DeviationFromRocketsOProcs.cpp`), compiled with `/nologo /c /O2 /G5 /GX /EHc-`. Delete `FpoContext0`, register both in `config/shineeng_symbols.json`, and update `scripts/test-try-match.py:579` (which currently references `ai_other_deviation_wip.cpp`).

9. **`CIdealWorld::AdvanceBotWaypointIndex` (`0x100de9f0..0x100dff55`, 5,477 B, matched):**
   - [ideal_bot_advance.cpp](../decomp/src/ShineEng/ideal_bot_advance.cpp) scans `path.targets[i]` backward with a guarded `do/while`. Neighbor hits advance the cursor directly. Exact hits jump past the exhaustion test and apply the type-4 velocity correction before advancing.
   - VC6 shares the two cursor updates at `+0x55c`. Preserve the duplicate C++ and the post-loop `if (i < 0) goto searchDir;` together. An unconditional jump gives 5,507 B. Sharing the update via `goto reached` gives 5,475 B with either exhaustion form (different scratch registers at `+0x301`, missing `mov edi,eax` at `+0x5bf`).

10. **`CIdealWorld::FindBotLedgeDropPath` (`0x100daad0..0x100dbe41`, matched):**
    - `src/ShineEng/ideal_descent.cpp`, SP4 `/O2 /G5 /GX /EHc-`. Keep the four independent best-point updates and compile immediately after `PredictBotDescentAtHeight`. Both disputed jumps now agree: `+0x547 → +0x972` and `+0x69e → +0x80e`. Verified 4,977 bytes, 140 body fixups, the 32-byte thunk at `0x10154240` and 120 bytes of unwind data at `0x101638f0`.
    - From `decomp/`, run `python3 scripts/shineeng_ledge_unit.py --emit /tmp/opencode/ledge-order`, then `python3 scripts/vc6_trace.py /tmp/opencode/ledge-order/*.cpp --top 5 --min-tuples 1250 --va 0x100daad0 --phases --out /tmp/opencode/ledge-traces` with fresh directories. The full unit and adjacent pair both match. Compiling the identical method alone adds 30 bytes. The two older drafts each retain their original two-byte mismatch.
    - Live SP4 traces show `esp_params=esp_locals=1` in both exact builds, zero in isolation. The first size scan counts tuples 434–438 at four bytes each instead of 434–440 at three. The first merge changes from `(433,869)` to `(442,878)` and the exact build later merges `(572,715)`. This explains why changing only the isolated method was misleading.

    **Historical experiments on the isolated fixtures** (`scripts/fixtures/`):
    - **Primary credit search:** after the four-draft `--phases` capture, run `python3 scripts/shineeng_ledge_credit.py /tmp/opencode/ledge-phases/1.jsonl --search` from `decomp/`. The probe relaxes SP4's anchor order at the first visit to 905, trying all 144 schedules of three directed merges among 896, 747, 604 and 589. Near paths resume under ordinary optimization. Five schedules produce `(557,715)`; each consumes 878 to earn credit, losing the fourth success exit needed by 442. No schedule matches the full target.
    - The diagnostic sequence `604 → 747`, `589 → 747`, `747 → 896` gives the desired 1,375 emitting tuples and DLL targets `+0x547 → +0x972` and `+0x69e → +0x80e` if 747 receives even one credit byte before the second pair. The first pair actually earns zero at the unconditional boundary, so the second pair scores exactly 20 and falls back to `(574,732)`. This sequence also requires a surviving anchor to become a candidate within the same visit. SP4's ordinary anchor order does not do that; a fresh visit resets credit.
    - `--search` also redistributes the four best-point comparisons among the four success exits at the first 905 visit (35 distributions × 24 assignments). Of 142,528 directed pair attempts, 24 paths reach `(557,715)` while retaining 442 and 878. All use a previous anchor as a candidate. Even allowing that, all 24 later merge `(709,856)` at 932, folding the third projection into the fourth and leaving 1,361 emitting tuples. This excludes these particular tail rearrangements as a solution. A different graph would need to keep the third projection distinct at the success exit as well as earn credit at the loop exit.
    - **Branch origins (SP4):** from `decomp/`, run `python3 scripts/vc6_trace.py scripts/fixtures/ideal_bot_ledge_drop*wip.cpp --allocation --min-tuples 1000 --va 0x100daad0 --top 4 --out /tmp/opencode/ledge-allocation`. Use the outer draft's last JSONL event. Its late branch indices 402, 566, 654, 709, 827 and 865 trace to indices 408, 548, 626, 670, 776 and 805 before machine lowering. All 113 late conditional branches have pre-lowering origins. The other three drafts also retain all their conditionals (113, 112 and 113 respectively).
    - The old `--early` global-color breakpoint at `0x10765bac` preceded live-range construction. At the corrected call `0x10765bd2` two inserted jumps are already present. Global coloring adds nine more from the same entry-copy edge splitter (return PC `0x10720108`) and 19 from x87 stack allocation (`0x10778f64`). Local allocation adds none in these drafts. The first early cleanup leaves only 11 inserted jumps, all x87; in the outer draft those in the direction loop are 352, 458, 605, 748, 895, 898, 901 and 904. None supplies the missing projection reference. Of two additional routing examples, one produced two more surviving x87 jumps, both to the loop continuation. Varying projection and score temporaries in 2,112 source variants yielded 56 distinct bodies, no improvement. Look for an independent incoming path before lowering; the traces give no evidence for a new conditional guard from allocation.
    - **Independent third-arm test:** share the first and fourth arms' multiply, and dispatch the third far arm to two equivalent projections with separate acceptance paths. In paired `--allocation` and `--phases` captures, `flags & 4`, `haveNear`, `slot == index` and `length < 128` all reached late optimization. In each, sweep 1 hoisted six common instructions through `FNSTSW AX`, stopping before the integer flags changed. The extra branch survived layout in every case (+84, +194, +195, +206 bytes respectively). For `flags & 4`, pre-lowering 653 became 677 → 688 and retained that target throughout. Controls `side == 128` and `length < 64` had already lost the extra test before lowering. This verifies that an independent branch can survive, but fails the required cleanup. All six live replays and all four WIP replays matched after correcting marker handling, flag overlap and clone IDs.
    - **Ordinary branch simulation:** run `python3 scripts/shineeng_ledge_probe.py /tmp/opencode/ledge-phases/2.jsonl --search` after the capture below. Redirect 402 to the multiply at 819. Route 654 through an unconditional jump to a second `JE 828; JMP 672` that reads the flags already tested by 654. Insert both blocks immediately before 866. Sweep 1 redirects the intermediate label, sweep 2 threads 654 and folds the two positive projections, then sweep 3 redirects 654 to 828. No fixed label is needed. The replay matches all 1,375 emitting tuples of the desired simulation including operands and resolved branch positions. Across 13 insertion sites and both condition orientations, direct guards matched 0/26 and delayed guards 208/338. With corrected hoisting, the search uses the measured width of identical `FNSTSW AX` tuple 535 for 540 and needs no guessed branch widths.
    - **Source reachability is unresolved.** The extra `JE` is redundant on entry. The search starts *after* final lowering and assumes this test and intermediate jump survived earlier passes. In 5,040 C++ variants routing the third far arm through a second length, saved boolean, or direction test, VC6 produced 14 distinct bodies and no match. In the inspected `length < 64` examples, the extra decision was already absent at `before_lowering`. Use `--early` instead of `--phases` to check this first. Investigate branches introduced during lowering or register allocation before testing more redundant C++ conditions.
    - **Counterfactual matching both destinations:** after the four-draft capture below, run `python3 scripts/shineeng_ledge_probe.py /tmp/opencode/ledge-phases/2.jsonl`. In the outer draft, redirect 402 to a label before 819 (after the fourth arm's sign multiply). This removes 828's only incoming edge. Without protection, unreachable cleanup after 827 removes 22 then 14 tuples; protecting 828 for one sweep still loses 14. Both leave 1,383 emitting tuples. Protecting 828 through sweep 2 allows `(826,670)` and `(534,677)` to merge. Label 828 moves beside 672 before 673 and acquires the incoming edge from 654 in sweep 3. All 1,375 emitting tuples then match the outer simulation except the destination of 402. Both targets agree with the DLL using branch ordinals and local instruction counts. The probe temporarily sets a simulator label flag; this demonstrates a sufficient lifetime, **not** a source match. A real incoming edge must also avoid changing hoisting or suffix matching. In particular, inserting a guard directly before 673 can lose the matching unconditional jump at 671. Splitting threshold checks, sharing the multiply explicitly, and forking the third path (4,320 + 6,912 + 5,184 experimental builds) yielded no exact source.
    - **Whole-function replay:** from `decomp/`, run `python3 scripts/vc6_trace.py scripts/fixtures/ideal_bot_ledge_drop*wip.cpp --top 4 --min-tuples 1000 --va 0x100daad0 --phases --out /tmp/opencode/ledge-phases` with a fresh directory, then `python3 scripts/vc6_optimizer.py /tmp/opencode/ledge-phases/{1,2}.jsonl`. All four drafts reproduced every observed phase boundary (13 sweeps, four layouts, 1,058 width observations). The primary merges after 557 into 861 and after 419 into 856 in sweep 1. The outer alternate defers the crucial merges to sweep 2: `826 → 670` earns 21, enabling `534 → 677` with credit 62. Both layouts move one range and clone seven blocks. Focus on the references entering the alternate's second sweep; the two jumps already differ before layout.
    - [Outer-case alternate](../decomp/scripts/fixtures/ideal_bot_ledge_drop_outer_wip.cpp): reproduces `+0x69e → +0x80e`. After all 140 relocations only `+0x549..+0x54a` differ: `+0x547` goes to `+0x7fe` instead of `+0x972`. The 32-byte EH thunk and 120-byte unwind data match. Keep the third arm's explicit `continue`. The first and fourth arms regroup twice, before the far dot product and again after the threshold. In an ordinary SP4 trace, label 907 merges the acceptance tails first. On a later sweep label 899 has references `[709,865,566]`. Merging 865 into 709 earns 21 bytes but sends the first far path to the third. Then 566 merges into 709 with score 41 and credit 62, producing the correct second jump. Preserve that credit when separating the first path.
    - **Why swapping references alone falls short:** add `--model-label 905` to the four-variant run below. Run `Sweep` on the snapshot, then pass its surviving chain to a second `Sweep` for 932, filtering the original reference order `[924,878,732,574,442]` to surviving jumps still targeting 932. The recorded order reproduces `442 → 878` after tuple 856. Swapping 747 and 896 gives `589 → 747` after 715 with credit 62, but deletes 878. The second sweep then predicts `442 → 732` after 709, sending the first path to the third too. Across all 24 permutations of `[896,747,604,589]` in their original slots, neither of the two orders yielding `(557,715)` also yielded `(419,856)`. This is a two-pass model experiment with the near references fixed and widths for the seven matching copy instructions taken from 724–730. It excludes intervening optimizations and final layout.
    - From `decomp/`: `python3 scripts/vc6_trace.py scripts/fixtures/ideal_bot_ledge_drop_wip.cpp --va 0x100daad0 --min-tuples 1000 --ledge --top 4 --out /tmp/opencode/ledge-order`. Repeat with `--watch 896` in place of `--ledge --top 4` and a fresh output directory. In the primary, `cross_jump_into_fallthrough` frees `[893 (jmp), 895 (x87 cleanup)]` before 896, which now follows 892. The first size-tested merge scores 21 and the second comparison scores 41, storing 62. Check `--diff --diff-mode struct` for the separate branch-target report.
    - [Primary](../decomp/scripts/fixtures/ideal_bot_ledge_drop_wip.cpp): 4,977 B. Only `+0x69f..+0x6a0` differ after resolving all 140 code relocations. The 32-byte exception handler and 120-byte unwind data match. The jump at `+0x69e` targets `+0x982` (fourth direction) instead of `+0x80e` (third). Both destinations start with `fnstsw ax` and check the same conditions. Use the raw diff; structural comparison reports zero hunks.
    - [Exact-size alternate](../decomp/scripts/fixtures/ideal_bot_ledge_drop_exact_size_wip.cpp): 4,977 B, 614 masked byte differences confined to `+0x4e3..+0x971`. Continuing after the near path and testing `side != 0x80` before `side == 0xc0` puts the negative Y case first. This reverses the last two bodies (205 structural differences), but restores the suffix position. The jump at `+0x69e` goes to `+0x7fe` instead of `+0x80e`. Use the primary for instruction order and the alternate for checking offsets outside the direction loop.
    - Keep a separate `int slot` for the second environment scan. Reusing `i` swaps the base and index at `+0x39a` (`[esi+ecx+0xda8]` in the DLL). The concatenation at `+0x128e` already matches (`add eax,ecx`).
    - **Frame packing:** the two X cases converge and split again on `!side`. VC6 SP4 counts both copies of the update before merging them. At `c2.dll` VA `0x10744416` the `point`, `chosen` and `outward` slots have 81, 30 and 28 references per 12 bytes. A single shared update drops the first two counts to 78 and 27, displacing `chosen`, `attempt`/`j` and `outward`. Inspect the sorted slots at `0x1074441b` via the pointer at `0x1079f228` (20-byte stride, size at +8, references at +12).
    - **VC6 SP4 trace under GDB/wibo:** at `0x10765cc9` the four directions are in source order. At `0x1073067a` the common x87 prefix counts `2,3,6,3,6` bytes. The old primary failed the strict cutoff at `0x107306c3` with 20. The new primary reaches 41 after the third direction merges its update into the fourth. The remaining problem is which destination survives.
    - **Live reference order:** number tuples from zero at `0x10765cc9`, starting with `fn->cfg->first->head`. At the first call to `0x1072f529` for label 905, the unconditional references are `896, 709, 550, 419, 747, 854, 604, 589`. Jump 893 is gone; 896 now follows instruction 892 of the fourth update. At `0x1073070b`, `(ESI, EBP, EDI, EBX)` mapped back to tuple numbers gives `(723,747,869,896)` then `(589,604,878,896)` then `(557,589,861,896)`. Moving the third update behind the X updates in the reference list loses the 21-byte credit before the second comparison. Splitting the second and third thresholds into a separate phase can reach the third direction, but leaves `fnstsw; test; jne` before the jump (+11 B) and lands after the third direction's corresponding test.
    - [Shared-store alternate](../decomp/scripts/fixtures/ideal_bot_ledge_drop_shared_store_wip.cpp): 4,977 B, 419 masked byte differences, 27 structural differences in two hunks. The `0x80` case jumps back to the `0x40` case's store after its own `alignment > best` test. This preserves direction order and `+0x547 → +0x972`, but `+0x54d` jumps to `+0x800` instead of `+0x7cc`. At `+0x69e` it still emits `fnstsw ax`. Stack offsets differ starting at `+0x112`.
    - **Merge credit:** in the 614-difference alternate, an earlier 21-byte merge gives the surviving jump enough credit to pass the next 20-byte test (41 at `0x107306c3`). That merge also sends the first far path to the third direction. Changing the successful exits independently between `break`, the scan end, `best > 0` and the search did not reproduce the DLL layout. Grouping `chosen`, the counter and `outward` in a struct restored those slots but displaced `velocity`, `nearPoint`, `generation` and `vz`.
    - **Fall damage:** use `--flags "/nologo /c /O2 /G5 /GX /EHc-"` for standalone comparisons. All three drafts emit `fst [ebp-0x20]; fcomp [ebp-0x48]` after `CalculateFallDamageFromSpeed` with a plain `float damage`. Omitting `/EHc-` drops the store at DLL offset `+0xe0a`.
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
    - **Disproved approaches (do NOT repeat):** `volatile` in `NormalizeHorizontal`/`NormalizeAndGetLength`/`TRY_DROP`; reversing `if (found >= 4)` to `if (found < 4)`; `switch (side)` (`+188 B`); hoisting `alignment > 0.75` or `alignment > best` after the `if/else if` chain (`-36 B` / `-1 B` breaking stack slots); per-branch `float alignment, length` (`+146 B`); `Subtract(outward, point, ledge->origin)` (`+42 B`); `flags_ptr`/`flags_sub`/`flags_inline` for `+039a`; `out->count = offset + path.count` for `+128e`; 32 `C`/`N` early-`continue` vs nested combos (`+22`/`+30 B`).
    - **Cross-version evidence:** offsets below are relative to each function entry, located via the `CIdeal_AI_World::mfBuildTraceWithDownwardsJumping` guard. The two disputed destinations recur across changes to the compiler and normalization math.

      | Build | Entry | +X far | −X far | Observation |
      |---|---|---|---|---|
      | `htttest` / July 2000 | `0x100a0090` | `+56d → +747` | `+65e → +747` | Both enter +Y's multiply. All four initial tests and both surviving far tests use `0.2`. Short distances skip the point. |
      | `NMG-archive/Trial-LT`, Oct 2000 | `0x100b39a0` | `+4e5 → +818` | `+5f1 → +70f` | Eight `fsqrt` instructions in the direction loop. Already uses the near fallback, −X's distinct `0.2` far threshold and the target's two different destinations. |
      | `Shine-DLLs/2000-12-27/Bin` | `0x100d3770` | `+55c → +987` | `+6b3 → +823` | Fast normalization; dispatch starts at `+42f`. |
      | `Bin/ShineEng_original_CZ_disc.dll` | `0x100daca0` | `+55c → +987` | `+6b3 → +823` | Same direction layout as December 2000. Earlier claim of identity to the target was too strong: node origin offsets are four bytes lower and the loop header moved. |
      | `Bin` / `NMG/HTT/Bin`, Nov 2001 | `0x100daad0` | `+547 → +972` | `+69e → +80e` | Target. The two files have equal SHA-256. |
      | `Shine-DLLs/2001-12-06` | `0x100daa50` | `+547 → +972` | `+69e → +80e` | Same normalized direction instructions and targets. |

      **July loop matched:** run `python3 scripts/shineeng_ledge_july.py` from `decomp/` (RTM) and repeat with `--compiler msvc6.4`. Both compile `scripts/fixtures/shineeng_ledge_july.cpp` and verify **1,253/1,253 bytes** at `0x100a047c..0x100a0961` (function `+3ec..+8d1`, exclusive end), including the environment-point loop header and all 35 dispatch-region branches. The probe checks the July image hash, verifies the seven constant values and resolves 37 COFF literal relocations before comparing all bytes. The fixture dispatch is ten bytes earlier within its function; only the indicated loop is verified. The provisional July types and surrounding code are compile-only.

      The fixture uses July's 40-byte path descriptors, 84-byte trajectory samples and 32 goal points. It does a BFS, chooses the minimum-scoring ledge and searches for the approach **before** testing directions (`+e4..+2bd`); it uses the final approach node for the environment scan. Both point-selection actions are repeated in every arm. +Y multiplies by `Dot3` directly, the others use a float temporary. This gives +Y's reload before the shared multiply. Explicit component copies in the stationary waypoint path restore the loop header length. The later `candidateCount <= 0` guard at July `+ac4` moves the goal array from `[ebp-1e4h]` to `[ebp-1e8h]`. The fixture sets the approach flag inside `best > 0` to keep the post-loop copy together; the DLL sets it after the negative check. July scores are either −2 or positive here. This source choice does not establish historical spelling.

      **July → October changes:** run `python3 scripts/shineeng_ledge_july.py --stages /tmp/opencode/july-stages` and `python3 scripts/vc6_trace.py /tmp/opencode/july-stages/*.cpp --top 4 --min-tuples 850 --va 0x100daad0 --phases --out /tmp/opencode/july-traces` with fresh directories. The VA is for ranking only. The first digit switches thresholds, the second adds the near-point path. The probe verifies `j00` independently against July. These are control-flow experiments with July's search order; they do not reconstruct October's retry loop.

      - `j00`: after sharing best updates, the −X and +Y pair `548 → 648` earns 23 at `(513,613)` (`3+3+6+2+3+6`), then +X scores 46. `j10` has the same pair order but a different literal in the −X far comparison. The first common instruction is now `fnstsw`; `2+3+6+3+6 = 20` fails the fresh-pair test. +X still scores 23. Thus the threshold change alone removes the merge in this source.
      - `j01` adds near-path merges, including `(538,658)` scoring 21. In `j11` that merge remains, but the far pair `592 → 712` reaches `(560,...)` with both credits zero and scores 20. All four live SP4 traces replayed (18 transitions). The nearby 21-byte merge does not supply the missing credit.
      - Transplanting July's repeated updates into the later context with the new thresholds and near path did not reproduce Trial-LT. The best of 128 tested variants matched just 5/39 branch positions, mnemonics and widths in the aligned trial window. Across all 256 direct-vs-temporary choices for the eight projections in each of the primary and repeated-update release drafts, the closest remained two bytes off. A direct +Y far multiply alone in the primary still emits `+69e → +982`. July's source is useful for explaining the lost merge, but does not restore it in the later graph.

      **SP4 global optimization and cross-jump audit.** From `decomp/`, after generating the July stages above, use fresh output paths:

      ```sh
      python3 scripts/shineeng_ledge_trial.py --compiler msvc6.4 --emit /tmp/opencode/oct.cpp
      python3 scripts/vc6_trace.py /tmp/opencode/july-stages/*.cpp /tmp/opencode/oct.cpp scripts/fixtures/ideal_bot_ledge_drop{,_outer}_wip.cpp --top 7 --min-tuples 650 --va 0x100daad0 --globopt --out /tmp/opencode/ledge-global
      python3 scripts/vc6_trace.py /tmp/opencode/oct.cpp scripts/fixtures/ideal_bot_ledge_drop{,_outer}_wip.cpp --top 3 --min-tuples 650 --va 0x100daad0 --phases --out /tmp/opencode/ledge-late
      ```

      - `--globopt` captures `[kind, opcode, type, target]` and direct x87 source literals before tree optimization, around global optimization, around redundant-branch removal and before lowering. `after_globopt.threaded` records calls at `1070db83` as `[branch, new label]` in pre-pass indices. Null means missing or incompatible; addresses may be recycled even with matching kind/opcode. Check the surrounding rows. The trace compares the resulting object body against a separate ordinary compilation.
      - `j00` vs `j10` and `j01` vs `j11` have identical rows and threading records at all six stops. Exactly seven and eleven literal sites respectively change. The distance comparisons use `0x40058000000000000000` (64). The following branch in both later primary drafts skips 23 tuples from the comparison before global optimization and 24 afterwards in each arm. In the outer release draft the +X successor already contains a jump (`541 → 563`, `564 → 1026`). The SP4 counterpart of `c2/globopt/thread_jumps_at_block_end.c` at `1070d799` calls `tuple_retarget` at `1070db83` with `541 → 1044`, bypassing the side test at 1028. A write watch on the branch source independently hit the operand update at `10702266`. Before lowering, +X goes `408 → 778` in outer vs `408 → 425` in primary. The later redundant-branch pass also collapses eight threshold destinations to one in primary and two in outer.
      - In the October primary reconstruction the late pair `547 → 812` merges after `(515,777)`; release `589 → 896` merges after `(557,861)`. Both score **20 + 21 = 41**, retaining credit 62 on −Y. Outer instead pairs `566 → 709` after `(534,677)` with the same score on +Y. The 20-byte rejection in the July control does not occur at these successful merges. All 14 transitions and 770 measured widths replayed for these three drafts.
      - SP4 `cross_jump_pair` (`1073049c`) agrees with the 8168 decompilation on scoring and fallback. SP4 additionally calls `1072fe83` before creating the destination label. It walks the two ranges backwards and transfers memory-effect information for operand kinds 6/11 onto the survivor. The simulator does not model this metadata transfer; no observed phase mismatch or direct change to jump targets or credit here. REA/Ghidra evidence IDs: `ev_b126ea49db2f690b9a54c329d8d48bef6e5b5b274eb7646464e3e3911cd55558`, `ev_c70a90163c0fa21f2e352f5bc52d310be042c0324ffc6ab44abff640f714e715`.
      - Follow-up to the redundant +Y test: 576 variants with intermediate score, projection or length copies produced 20 distinct bodies, none exact. In a paired control, `score = alignment; goto testFar;` followed by `if (length < 64)` lost the fifth distance test during global optimization. `size = length; goto testFar;` followed by `if (size < 64)` kept it through lowering. The latter emitted a second x87 comparison (late tuples 646–649, following 621–624) and retained both branches through layout. This does not produce the simulated second jump reusing flags.

      **Taken-edge flag reuse (SP4).** Run the late capture above again to include tuple flag bit 4, then `python3 scripts/shineeng_ledge_probe.py /tmp/opencode/ledge-late/2.jsonl --reuse` (select the outer draft). Repeat the capture with `--reuse` in place of `--phases` and a fresh output directory for actual `eliminate_redundant_compare_across_branch` probes. `1072f3a4` records the candidate after the optional paired-instruction skip; `1072f47d` records a successful bypass. The counts include repeated visits. The simulator covers direct equality and the matching instruction pair on taken edges; swapped operands and fallthrough elimination remain outside this model.

      - Positive control: compile `int test(int x,int y) { if (x<y) return x+3; int z=x; if (z==y) return y-6; return x*y; }` with `--min-tuples 10`. One bypass in four probes: branch 6 skips CMP 10, retaining the flags from CMP 5. All three phase transitions replay. In the release primary and outer drafts, respectively, 0/330 and 0/433 probes bypassed a comparison.
      - The copied-length variant above reaches the pass with `TEST AH,1` at 653, but the first candidate on the taken edge of 654 is `FLD` 674. It cannot reach the second `TEST` 678. The additional paired-instruction rule requires bit 4 on all four tuples; neither `FNSTSW` 652 nor `TEST` 653 has it. See `c2/lower/lower_x87_tuple.c` (compare emits `6e` then `ae`) and `c2/postopt/eliminate_redundant_compare_across_branch.c`.
      - Repeating only `TEST AH,1` before the delayed JE in the simulator preserves all 1,375 emitting tuples and both DLL targets. Including `FNSTSW`, the floating comparison, then the reload leaves 1,381, 1,382 and 1,383 emitting tuples respectively. The TEST-only case is synthetic. No C++ source producing it was found.
      - Saving the `length < 64` result and copying it again before the second branch (bool/int/unsigned char, direct and ternary forms, four retests, 36 control-flow layouts) produced ten distinct bodies in 1,728 builds. A plain bool lost the extra decision; the bool conversion of `? -1 : 0` emitted explicit integer materialization and tests. Neither representative bypassed a comparison. No release draft changed.

      **Earlier release-context controls:** the same probe also compiles temporary direction loops in the release function. Compare offsets relative to `and eax,0xc0`.

      With hardware sqrt, uniform `0.2` and no near fallback, sharing both selection actions (score above `0.75`, or compare against best) gives 1,094 bytes and 306 instructions on both compilers, exactly the July counts. VC6 independently merges both X projections into +Y's `fmul [ebp+10h]`. The two jump sites agree at dispatch-relative `+e2` and `+1d3`, but the destination is `+2b8` vs DLL `+2bc`. The draft keeps +Y's operand on the x87 stack, whereas the DLL reloads it. The draft also places the best comparison before −Y. Only 19/35 branch positions, mnemonics and widths agree (15 including target); 34 branches emitted. Keeping the primary's selection actions instead gives 1,153 bytes and 321 instructions. Neither changing the thresholds alone nor adding the near path alone preserves the shared draft's two +Y multiply jumps. With both changes the shared draft fails the October pattern; the primary still comes closer. These tests establish a way to produce July's common multiply, but do not identify the original source or solve the release displacement.

      From `decomp/`, run `python3 scripts/shineeng_ledge_trial.py` and repeat with `--compiler msvc6.4`. The probe replaces only the two direction normalization operations with a shared hardware-sqrt helper in a temporary primary draft. Align `and eax,0xc0` at trial `+414` and draft `+40e`: both windows contain 333 instructions and agree on all 39 branch positions and encodings by mnemonic and length. Two jumps go back to the same loop-header comparison at different offsets (`+37e` vs `+382`). The remaining discrepancy is precisely −X jumping to −Y's `fnstsw` (`+822` in draft) instead of +Y's (`+70f` in trial). Other instructions differ in scheduling and operands. The outer alternate fails this alignment (336 instructions). Use this as an independent control-flow check, not a byte-match requirement for the trial.
    - **Related coding patterns:** `CWaypointNode::FindValidWorldWaypointOffset` (`0x101098c0`) has four separate trace sequences in +X, −X, +Y, −Y order and a dense jump table. `RelaxAndRepositionWorldWaypoints` (`0x10109c10`) encodes these as `3/43h/83h/c3h`. `FindBotJumpPathToTarget` and `FindBotRocketJumpShortcut` test the combined mask `0xc3` at `0x100e066d` and `0x100e2cd2` and track the nearest point. Neither dispatches by side. The ledge loop consistently masks `0xc0`, branches on zero and compares `40h/80h/c0h` in order. A test `switch(side)` over these sparse values produced an indexed dispatch under both VC6 RTM and SP4; the conditional chain reproduces the observed dispatch. The progression from uniform `0.2` to a lone −X `0.2` suggests separately edited arms. Assembly alone cannot distinguish hand duplication from macro expansion.

11. **`CServer::GameRulesUpdateMatchStateAndLimits` (`0x100516a0..0x10052c2f`, 5,519 B) — MATCHED 100.0% (0 diffs, integrated into `src/ShineEng/rules_profile.cpp`):**
    - **Root cause:** The original function is structured in **two phases** before the time-limit check:
      1. Phase 1 (score-cvar update): `if (mode == RulesDeathmatch)` (compute `high`, update `g_cvar_sv_DomPoints`) `else if (mode == RulesTeam)` (compute `blueFrags`/`redFrags`, update `g_cvar_sv_ScoreBlue`/`g_cvar_sv_ScoreRed`).
      2. Phase 2 (lead announcements & score limits): `if (mode == RulesTeam)` -> `else if (mode == RulesCTF)` -> `else if (mode == RulesDeathmatch)` (`if (limit) { ... }`) -> `else if (mode == RulesDomination || mode == RulesAssault)`.
      In the deathmatch client limit loop, using `clients[i]` directly without a `CPlayerState* ps` temporary (`frags = clients[i].playerState->frags;`) resolves the final 2-byte diff to **0 diffs (5519/5519 B)** — without needing `#pragma inline_depth(3)` or `volatile`.
    - This naturally places DM's `if (limit)` block between `RulesCTF` and `RulesDomination`; VC6 threads the jump from Phase 1 DM into Phase 2 DM and `block_mover` Pass 1 splits `DM1`/`DM2` at `0x10051b16` (`jmp 0x10052462`), matching `0x10152dd0`/`0x10160078` EH metadata and closing all 4 nonzero `.data` gaps (`0x174624`, `0x174650`, `0x174688`, `0x1746d8`).
    - Registered 13 `.data` string literals + 6 shared COMDATs (`$`, `%s\n`, `TimeLimitHit`, and 3 `__real@4@...` floats) in `shineeng_symbols.json`, removed `?GameRulesUpdateMatchStateAndLimits@CServer@@QAEXXZ` and added `_g_matchStartSounds` + the 5 `g_flComment_*_timer` globals in `shineeng_addresses.json`, deleted `rules_match_update_wip.cpp` + its `manifest.json` entry + `_render_rules`/`"rules"` in `auto_search.py`.

12. **`CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580..0x100d1b1c`, 13,724 B unpadded / `13,728 B` padded):**
    - Against unpadded end `0x100d1b1c`, `ideal_bot_aim_wip.cpp` is **exact size `13,724/13,724 (+0)`**, `10,394 diffs` (`StrDiff=540` / `90.5%`, `first=+0x37`: `mov byte ptr [ebp-0x31], 0` vs `mov byte ptr [ebp-0x21], cl`).
    - **Updated alt WIP (`ideal_bot_aim_exact_size_wip.cpp`):** Now exact unpadded size **`13,724/13,724 (+0)`**, `raw=11,431` (padded `0x100d1b20`: `11,435`, down from `11,683`), **`StrDiff=202` (`96.45%`, down from `539` / `90.6%`)**, zero `volatile`, with regions **`+1c00..+1fff`, `+2400..+27ff`, `+3000..+37ff` all at 0 hunks**! Key verified fixes applied:
      1. `Normalize(float* v, bool flat = false, bool dbl = false)` without upfront `v[2] = 0;` and `double inv = 1.0f / length;` at 4 sites (`side`, RJ `correction`, `outgoing`, `incoming`).
      2. Fresh local `Vector3 cand;` in the `rate < g_cvar_pl_AirAccelerate.numericValue * 12.0` block (scalar-replaces `cand[0]` in `st(0)`).
      3. Struct-pointer copy helpers (`CopyEnt`, `CopyNode`, `CopyObjPt`) inside `switch (mainObjective->moveTo)` eliminating `add reg, 0x1c`.
      4. `InvSqrtSq(direction)` (`float sq = Dot(v, v); return InvSqrt(sq);`) for `direction` normalization (matching `fstp [ebp-0x14]; fld [ebp-0x14]`), plus RJ 2D `correction`, `case 4` `position[2]` reload, `proj_only` ordering, `i > 1`, `& 1` bit tests, and `if (!TraceAndSlideBotStep(stepDir)) supported = false;`.
    - Tested via `wibo`/PCH: `msvc6.4` and `msvc6.5` x (`/O2 /G5 /GX`, `/EHc-`, `/Ob2`, `/Ox`, `/G6`) plus 22 top-declaration/`inline_depth` variants; none improved on `10,394 diffs` for the primary draft.

    - **Structural experiments on the alternate** (SP4, same flags, unpadded): use `CopyEnt(target, owner->enemy)` for the enemy pursuit copy and move the first `Copy(offset, owner->velocity); offset[2] = 0;` just before the projection test, leaving the second copy intact. This gives `StrDiff=174`, `raw=11,750`, `+0 B`. Prepending `ideal_frame.cpp` through `RunIdealObjectThinkBucket` left these scores unchanged.
    - For `StrDiff=163`, `raw=11,814`, `+16 B`, additionally stage `CopyNode` and a second `CopyEnt` helper in the order **load X, load Y, store X, load Z, store Y, store Z** using the same unsigned copies. Use the second entity helper only for `owner` (both sites), `mainObjective->enemy` and `mainObjective->defended` in the objective switch. This still allocates `0x11c` instead of `0x124` and branches to the wrong shared copy in the switch. Keep both exact-size drafts as controls. Static Ghidra reference: REA `ev_c789ba6f18d3329a7b24d6e9417a2a270befe8ce0e86e3ab7d7403dc9add9f5e`.

    - **Best structural candidate: `StrDiff=147` (97.5%), `raw=11,298`, `13,724 B` (+0)**. Reproduce all 512 combinations from `decomp/`: `python3 scripts/auto_search.py ideal_bot_aim --end-va 0x100d1b1c --mode exhaustive --score-mode struct --runner wibo`. Use all nine non-default choices. The CLI override leaves the padded WIP regression baselines intact.
    - Clearing `travel[2]` and `correction[2]` before ordinary 3D normalization restores two missing zero stores (also on zero length). With the staged copies above this gives `StrDiff=158`, `raw=11,799`, `+0 B`. Using `SquareXY` for the ladder sum before `InvSqrt` gives `StrDiff=154`, `raw=11,804`, `-4 B`. Assigning `needed` in the condition and writing the rocket-jump Z coordinate before X/Y gives `StrDiff=148`, `raw=11,852`, `-4 B`. Finally, declaring `slow` and `enteringLadder` immediately after `Copy(view, ps->viewAngles)` restores both immediate zero stores at `+0x37` and `+0x41`. The frame remains `0x11c` (first difference `+0x1a`).
    - **Frame controls:** changing `needed` to `double` on the 154-difference version gives `StrDiff=144`, `+56 B` and the desired `0x124` frame, but spills a QWORD where the original at `+0xbac` stores a DWORD. Reject this shortcut. Check the two distinct `fabs` spills instead: the release uses `-0x3c` at `+0x3039` and `-0xe0` at `+0x3183`, while the 154-difference version shares `-0x20`. Explicit double locals in both loops can reach `0x124` but introduced extra stores. The release also uses `-0x94` for the look-ahead `next` vector (`+0x16f7`); the draft uses `-0xb4`.

    - **Live allocator control** (`vc6_trace.py --frame --va 0x100ce580 --min-tuples 1000`): the 147-difference candidate packs 135 objects in 35 slots. Its two sample loops share a single anonymous 8-byte object with seven references. A separate `int j` for the second loop splits it into 4- and 3-reference objects (`0x120` frame). Also limiting `offset` to the block from the airborne test through the view calculation, with `keepView` and `turnLimit` declared outside, frees `offset` to share with `desired` and restores the `0x124` frame (136 objects in 35 slots). This control gives `StrDiff=146`, `+180 B`, `raw=12,028`; the two double offsets still differ. The exact-size candidate remains useful for byte comparisons.

    - **Frame search:** `python3 scripts/auto_search.py ideal_bot_aim_frame --end-va 0x100d1b1c --mode exhaustive --score-mode struct --runner wibo` starts at the 147-difference exact-size result. All 128 combinations compiled. Separate loop indices, `next` reuse of `offset`, repeated landing deltas, the `ideal_bot_step.cpp` square-root helper and separate inverse-square-root helpers gave `StrDiff=136`, `+52 B`, `raw=11,418`, frame `0x124`. Enabling all seven axes gave `raw=10,027`, `-12 B`, `StrDiff=161`, frame `0x120`. Both are experimental; retain the exact-size drafts.

    - **Descent search:** run the same command with `ideal_bot_aim_descent` (48/48 compiled). Staging the grounded waypoint sub-index and returning the horizontal normalization length through an inline `double` helper while keeping `needed` a `float` gives `StrDiff=123`, `+4 B`, `raw=11,443`. The helper return type is a codegen hypothesis. With `loop=separate` this becomes `+32 B`, `raw=11,467`, frame `0x124`; both `fabs` spills are present at `-0x38/-0xe0` versus release `-0x3c/-0xe0`, with no QWORD store for `needed`. All five axes set to their last choices give an exact-size control (`StrDiff=128`, `raw=11,256`, frame `0x120`). The extra four bytes of the first candidate cannot be counted against manifest padding.

    - **Missile point:** extending `ideal_bot_aim_descent` with `missile=point` brings the exhaustive search to 96/96 compiled. Keep the preceding five-axis controls with `missile=original`. Using scalar `vx`, `vy` and a separate predicted point with `loop=separate`, `scope=original`, `next=offset`, `descriptor=index`, `correction=xyz` gives `StrDiff=111`, `-32 B`, `raw=11,359`, first difference `+0x33`. SP4 packs 139 objects into 35 slots, frame `0x124`; the two double spills move to `-0x38/-0xd0`. This improves the predicted point arithmetic; the earlier velocity update still spills its Y component.

    - **Button writes and cursor:** `ideal_bot_aim_controls` starts from the 111-difference missile point. All 32 compiled. Writing the four button assignments directly at the rocket turn fixes the store order at `+0x1518/+0x1538`. Reading `path.cursor` in the non-direct branch before testing `path.count` fixes the load at `+0x1b3d`. With the cached waypoint node and byte sub-index this gives `StrDiff=103`, `+4 B`, `raw=11,297`. Moving the flags just before the view copy (all last choices) gives **13,724 B, `StrDiff=104`, `raw=11,056`**. Both have frame `0x124`; the exact-size control still spills doubles at `-0x38/-0xd4`.

    - **Vector lifetimes:** `python3 scripts/auto_search.py ideal_bot_aim_vectors --end-va 0x100d1b1c --mode exhaustive --score-mode struct --runner wibo` compiled 64/64. With only `point=reuse`, the output is **13,724 B, `StrDiff=97`, `raw=11,035`, first `+0x33`, frame `0x124`**. The grounded index is `int`; `correction` also holds the candidate velocity, incoming segment and missile point. The current waypoint and reverse step have separate buffers. All last choices give `+32 B`, `StrDiff=125`, `raw=11,221` but match the frame and both release QWORD store displacements (`-0x3c/-0xe0`). In that control the frequent `-0x4c` and `-0x50` scalar slots largely trade places, `-0x5c` maps mostly to `-0x58`, and the landing vector starts at `-0xb4` instead of `-0xb8`. Compare aligned operands before using raw byte counts to judge allocation.

    - **Vertical jump velocity:** adding `vertical=vector` expands that grid to 128/128 compiled, retaining the 97-difference exact-size result. The preceding 64-case controls use `vertical=original`. With `velocity_y=original` and every other axis set to its last choice, `jump[2]` holds the pre-call velocity and the first masked difference advances to **`+0x9a`**, the displacement of the `ebx` save at `+0x98` (`-0x5c` vs release `-0x50`). This control matches the frame and both QWORD store offsets, `StrDiff=122`, `+24 B`, `raw=11,212`. The landing and right vectors now begin at `-0xb8` and `-0xd8`. Focus on the descriptor spill and scalar slot ordering before changing more vectors.

    - **Waypoint loads:** `python3 scripts/auto_search.py ideal_bot_aim_waypoint --end-va 0x100d1b1c --mode exhaustive --score-mode struct --runner wibo` compiled 96/96. `node=branch flags=local vertical=vector` gives **`StrDiff=89`, +24 B, raw=11,306**, frame `0x124`. Load the node separately inside each movement branch and name the flags word in cases 5/6. All last choices retain both double spill offsets and the `+0x9a` prefix, `StrDiff=113`, +36 B. Keep the 97-difference exact-size result separately.
    - **Inverse replay:** render the waypoint profile with all last choices except `node=original flags=original`. `turn=scaled` keeps the product across the second `rand` call and restores the release `fst`/`fstp` sequence and `_range=-0x4c`, `_distance=-0x50`. Trace the rendered file with `python3 scripts/vc6_trace.py FILE.cpp --va 0x100ce580 --frame-refs --min-tuples 1000 --out DIR`. On this 141-object frame, `python3 scripts/vc6_frame.py DIR/1.jsonl --start 16 --change 32:1 --want 44:-0x50 --want 32:-0x58 --want 26:-0x50 --want 34:-0x4c --want 13:-0x54 --want 4:-0x59 --want 21:-0x58` predicts that a sixth descriptor reference (32) moves the `EBX` save (44) to `-0x50` but leaves a density tie. One additional edit, e.g. `13:+1` or `25:-1`, resolves it in simulation. The actual generated default arm lacks the release reload at `+0x60f`; source changes may alter interference. Recheck indices on each new trace.

    - **Airborne speed checks:** `python3 scripts/auto_search.py ideal_bot_aim_air_speed --end-va 0x100d1b1c --mode exhaustive --score-mode struct --runner wibo` compiled 24/24. `velocity=local` restores both horizontal copy schedules (`+0xc6f` and `+0xd41`) for **`StrDiff=78`, +140 B, raw=11,299**. SP4 traces show `_flat` and `_offset` interfere, giving 36 slots and frame `0x130`. `velocity=xy vertical=vector` matches the first schedule and retains frame `0x124` for **`StrDiff=82`, +24 B, raw=11,384**. Moving the waypoint buffer declaration to `chooseView` and separating the airborne buffer still grew the frame. Neither result supersedes the exact-size or long-prefix controls.

    - **New exact-size baseline:** expanding `ideal_bot_aim_air_speed` to 128/128 compiled retains the 78-difference result. Select the last choice of each axis (`velocity=both index=byte jump=local vertical=vector flags=original order=before_view`) for **13,724 B, `StrDiff=89`, raw=9,532, first `+0x37`, frame `0x124`**. Both speed checks use explicit horizontal components and compare zero with both limits. QWORD stores are at `-0x34/-0xe0`; the first should be `-0x3c`. The search ranks the longer 78-difference result first, so render this genome explicitly for frame tracing.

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

- **1 `.text$x` EH gap (16 B):**
  - `0x154210` (16 B) — `0x100ce580`
- **4 `.rdata` gaps (176 B):**
  - `0x1015a7fc..0x1015a81c` (32 B): `CIdeal_AI_World::mfKnockOnKeys`
  - `0x1015ab28..0x1015ab40` (24 B), `0x1015ab50..0x1015ab60` (16 B)
  - EH data: `0x101637b8..0x10163820` (104 B)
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
7. Once all gaps are closed, run the independent linker **without** `--partial` and require whole-file byte-for-byte equality and matching SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`:
   ```bash
   python3 decomp/scripts/link_shineeng.py --output /tmp/ShineEng.rebuilt.dll
   sha256sum /tmp/ShineEng.rebuilt.dll ../Bin/ShineEng.dll
   ```

## 5. What We Are Getting Stuck On & What Could Help

Only `CIdealWorld::UpdateBotMovementAndAimControls` remains unmatched. The drafts have 10,398 / 11,435 differences against the padded range. Both compile to the unpadded 13,724 B. Compare stack slots and structural differences before further source sweeps.

## 6. WIP Drafts in the Repo

All unmatched drafts live unregistered in `decomp/src/ShineEng/wip/` (not in `shineeng_symbols.json`, so the verified 5,705/5,705 build is unaffected) and are indexed in `decomp/src/ShineEng/wip/manifest.json`. Run all drafts and verify against recorded baselines with:

```bash
python3 decomp/scripts/try_match.py --wip --check-regression
```

You can also pass filename/name filters. Check `wip/manifest.json` for per-draft baselines and flags. No remaining draft needs a header override.
