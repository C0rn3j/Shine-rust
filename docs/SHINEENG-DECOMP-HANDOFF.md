# ShineEng.dll 1:1 Decompilation Handoff

## 1. Current Verified State (`HEAD = e61f7488` + uncommitted `VolumeBuhhApplyDamageToObjects` match)

**`CSVolumeBuhhObject::VolumeBuhhApplyDamageToObjects` (`0x10061ee0..0x1006208e`, 430 B) reached a 100.0% 0-diff match (clean, no `volatile`)** via `decomp/scripts/auto_search.py` in **0.7 s** (186 evals, 269.3 var/s across 16 cores) and is integrated into `src/ShineEng/entity_projectiles.cpp` (uncommitted).

- **Target binary:** `../Bin/ShineEng.dll`
  - Size: `1,843,200` bytes
  - SHA-256: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- **Compiler provenance (PE Rich header):**
  - C/C++: `prod=0x000b build=8799` (`count=285`) -> `decomp/tools/msvc6.4` (VC6 SP4 `CL.EXE 12.00.8804`)
  - MASM: `prod=0x000c build=7291` (`count=9`) -> `decomp/tools/msvc6.4/Bin/ml.exe` (MASM 6.15)
  - Other Rich entries: `prod=0x000b build=8797` (3), `prod=0x000e build=7299` (3), `prod=0x000a build=8797` (4), `prod=0x0004 build=8797` (2), `prod=0x001c build=8830` (2), `prod=0x0004 build=8168` (4), `prod=0x0013 build=8034` (17), `prod=0x0005 build=8447` (1), `prod=0x000a build=8799` (1), `prod=0x0006 build=1735` (1), `prod=0x0004 build=8447` (8)
- **Verified metrics (working tree on top of `e61f7488`):**
  - `diff_func.py --target ShineEng --write-progress --only-diffs`: **5,701/5,701** configured functions, **1,275,787/1,275,787 B (100.0%)**
  - `verify_shineeng.py`: `5701 functions, 1275787 bytes identical after 64264 fixups; 13196 unwind code bytes, 263603 data bytes, 5 exports mapped; 450/450 CRT initializers in order; 56162/57762 PE HIGHLOW sites verified`
  - `link_shineeng.py --partial`:
    - `.text`: `1,336,976 / 1,396,736` file bytes
    - `.rdata`: `72,695 / 73,728` file bytes
    - `.data`: `212,848 / 212,992` file bytes
    - `.rsrc`: `8,192 / 8,192` file bytes
    - `.reloc`: `28,376 / 147,456` file bytes (reserved zero-filled space; encoder already verified 1:1 given the original 57,762 site list)
    - **Total:** `1,663,183 / 1,843,200` file bytes (**90.2%**), `56,197 / 57,762` HIGHLOW sites, **43 gaps remaining**
  - `python3 decomp/scripts/try_match.py --wip --check-regression`: **12/12 compiled, 0 ERR, 0 MATCH, 0 regression(s) vs baseline** (11 primary + 1 alt draft)
- **Recent commits** (`origin/main` is at `a2608621`; commits after it are local only, not pushed):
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

## 3. Complete Inventory of All 44 Remaining Linker Gaps

### 3.1 All 11 Remaining C++ Functions (10 `.text` gaps, `59,616` B incl. padding)

Ordered by proximity to exact match (verified live via `try_match.py --wip --check-regression`):

| # | Function | VA Range (True Len) | Diffs / Match% | Best Draft (`decomp/src/ShineEng/wip/`) | Flags / EH |
|---|---|---|---|---|---|
| 1 | `CWorldCollision::WorldClipBoxTraceToBrush` | `0x10129c00..0x1012a179` (1,401 B) | **10** (99.3%) | `world_trace_brush_wip.cpp` | `/O2 /G5` |
| 2 | `AICallback_RL_Deviation_Think` | `0x100ab380..0x100abf7c` (3,068 B) | **10** (99.7%) | `ai_rl_deviation_wip.cpp` | `/O2 /G5 /GX /EHc-` |
| 3 | `CIdealWorld::FindBotPathToTargetList` | `0x100dbe50..0x100dc4a8` (1,624 B) | **13** (99.2%) vol; **19** plain | `ideal_bot_target_list_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154260`/`0x10163968` |
| 4 | `ServerExtractMapNameAndIntermissionSpawn` | `0x10055b10..0x10055ef7` (999 B) | **19** (98.1%) | `server_map_extract_wip.cpp` | `/O2 /G5 /GX`, EH `0x10152ff0`/`0x10160640` |
| 5 | `AICallback_Walk_GetTargetsFild` | `0x100bb610..0x100bbcc8` (1,720 B unpadded; padded end `0x100bbcd0`) | **33** (98.1%) | `ai_walk_targets_wip.cpp` | `/O2 /G5 /GX` (**no** `/EHc-`), EH `0x10153db0`/`0x10162c50` |
| 6 | `CIdealWorld::StepBotNavigationPath` | `0x100d2a20..0x100d6774` (15,700 B) | **44** (99.7%) | `ideal_bot_step_wip.cpp` (`-I decomp/src/ShineEng/wip/include`) | `/O2 /G5 /GX`, EH `0x10154210` |
| 7 | `AICallback_OTHER_Deviation_Think` | `0x100ac8a0..0x100add34` (5,268 B) | **116** (97.8%, **exact size**) | `ai_other_deviation_wip.cpp` (requires `FpoContext0` helper) | `/O2 /G5 /GX /EHc-`, EH `0x10153c70`/`0x10162430` |
| 8 | `CIdealWorld::AdvanceBotWaypointIndex` | `0x100de9f0..0x100dff55` (5,477 B) | **121** (97.8%) | `ideal_bot_advance_wip.cpp` (`-I decomp/src/ShineEng/wip/include`) | `/O2 /G5 /GX` |
| 9 | `CIdealWorld::FindBotLedgeDropPath` | `0x100daad0..0x100dbe41` (4,977 B) | **3,109** (37.5%, **exact size**) | `ideal_bot_ledge_drop_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154240`/`0x101638f0` |
| 10 | `CServer::GameRulesUpdateMatchStateAndLimits` | `0x100516a0..0x10052c2f` (5,519 B) | **3,222** (41.6%, `-15 B`) | `rules_match_update_wip.cpp` (uses `#pragma inline_depth(3)`) | `/O2 /G5 /GX /EHc-`, EH `0x10152dd0`/`0x10160078` |
| 11 | `CIdealWorld::UpdateBotMovementAndAimControls` | `0x100ce580..0x100d1b1c` (13,724 B unpadded; `0x100d1b20` incl. 4 `0x90` pad bytes) | **10,394** (24.3%, **exact size** unpadded); **11,687** (14.9%, `+4 B` alt) | `ideal_bot_aim_wip.cpp`; `ideal_bot_aim_exact_size_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154210` |

Note: `FindBotLedgeDropPath` (`0x100daad0`) and `FindBotPathToTargetList` (`0x100dbe50`) share `.text` gap `0x0daad0..0x0dc4b0` (6,624 B).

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

3. **`AICallback_RL_Deviation_Think` (`0x100ab380..0x100abf7c`, 3,068 B, 10 diffs):**
   - `ai_rl_deviation_wip.cpp` (`rl30.cpp`) matches 3,058/3,068 B; only prologue `+0004..+000d` differs (`mov ebx, [esp+0x60]; ...; push edi` vs `push edi; mov ebx, [esp+0x6c]`). The `+0bd0` diff reported by `try_match.py` is the already-verified 11-entry jump table data.
   - Removing `static_cast<CIdealObject* volatile&>(obj)` at line 142 (`plain_head.cpp`) fixes the prologue 100%, but yields 32 diffs (`first=+0x377`) because VC6 hoists `mov ebx, [esp+0x6c]` right before `cmp ebp, 1` at `+07d7` (whereas original loads `[esp+0x70]` inside the `if`/`else` branches).
   - Exhausted: `msvc6.5`, `rl36.py` (2,049 variants), 24 variants in `rl_b1`, and 22 variants in `rl_b2` (inline/forceinline helpers with/without volatile, `action != 1`, delayed `volatile` inside `if (list)`, `delay = 2` after counter).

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

5. **`ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10..0x10055ef7`, 999 B, 19 diffs):**
   - `server_map_extract_wip.cpp` (`999/999 B`, 19 diffs, improved `32 -> 26 -> 20 -> 19`).
   - Exact positions matched: `+004f lea ecx, [esp+0xb0]`, `+0056 types=0`, `+005a..+0066 counts[3,0,1,2]=0`, `+006e g_allowMapCvarOverrides=0`. Only 5 hunks remain (`text` load/store swapped with `found=0`, plus `ebp<->edi` on `counts[0]` and `esi<->ebx` on `__$EHRec$` in `+0043..+007d`).
   - **Important correction to prior `volatile text` conclusion:**
     - Sibling map-entity parsers by the same author (`ListMapsCommand` in `engine_commands.cpp:1226`, `ParseMapEntitiesForServerWindow` in `client_console_ui.cpp:1606`) literally write `while (1) { if (!data) break; CEntity* entity = ServerAllocateGenericIndexedObject(); parser.Reset(); data = parser.Parse(data); entity->ApplyMapKeyValuePairs(&parser); ... }` with **NO `volatile` and NO `ReadMapEntity`**.
     - `text` at `+006a` in `orig` was **non-volatile**: `volatile text` blocks hoisting `lea ecx, [esp+0xb0]` above `+0063`, whereas `orig` has `lea ecx` at `+004f` above `+006a` (matching non-volatile `map_w1vc_ftmx.cpp`).
     - 2x2x2 matrix between `wip` (19 diffs, 999 B) and `map_w1vc_ftmx.cpp` (282 diffs, 995 B): `ReadMapEntity` + `char* volatile&` keeps `counts[3]=esi, current/_stricmp=edi` (`999 B`), while `while(1)` or non-volatile `text` swaps `esi<->edi` (`995 B`). Non-volatile `while (text)` reproduces `orig`'s exact `counts[0]=ebp` and `__$EHRec$` sharing `counts[3]`'s zero reg, plus callee-saved `text`, but inverts the loop test to the bottom (`991 B`).
   - Confirmed `memset(counts, 0, sizeof(counts))` is genuine (explicit `counts[0..3]=0` shrinks `-8 B` to `991 B`).
   - Exhausted: `msvc6.5`, all 24 `TYCF` decl/init perms, `split_text_*`, `allow_before_T_*`, `ReadMapEntity` pointer/ref/bool variants (`rme4_*`), `MapCursor`, `ReadNext`, `while(1)`/`for(;;)`/`do..while`/`while(char* cur=text)`/`register`, `vfound`/`vtypes`, splicing into `server_map_lifecycle.cpp`, `/EHc-`.

6. **`AICallback_Walk_GetTargetsFild` (`0x100bb610..0x100bbcc8`, 1,720 B unpadded, 33 diffs — closes 5 linker gaps!):**
   - `ai_walk_targets_wip.cpp` reproduces `1,720/1,720 B`, **33 diffs** (flags `/O2 /G5 /GX`, **no** `/EHc-`; unpadded end `0x100bbcc8`). Owns `.rdata` `"AIF_OBJ_Walk_GetTargetsFild"` (`0x1015a207`), `1300.0f` (`0x1015a3cc`), and EH `0x10153db0`/`0x10162c50`.
   - **Exact compiler-physics proof:**
     - `orig` at `+0615..+0628` hoists `mov eax, [ebp-0x28]` (`history`) **above** `obj->moveTo = 2; obj->point[2] = dest[2]; obj->waypoint = best;`, then emits `lea esi, [eax-1]`.
     - Taking `&history` anywhere sets `ADDRTAKEN=1`, which makes hoisting `history` above `obj->moveTo = 2` illegal (`-2 B`, `1718 B`) AND excludes `history` from `color()`. Therefore `orig` definitely had **non-volatile `int history`**.
     - `021_vol` (`dest[0]=o[0]; dest[2]=o[2]; dest[1]=o[1];` + volatile `history`) matches `+0000..+05f3` (1,523 B) **100% (0 diffs)**. `vol_h_then_dec` (`n = *(volatile int*)&history; obj->moveTo=2; ...; for (--n; n > 0; --n)`) drops `123 -> 106` diffs (`1718 B, -2 B`, differing only in `eax<->edx` at `+05f4..+061c` and `dec esi` vs `lea esi, [eax-1]`).
     - `021_plain` (non-volatile `history`) gets the exact 15-insn tail (`1720/1720 B`), but adding `history` to `color()` flips `ebx<->edi` (`obj` vs `start/best/n`) at `+004e` and enregisters `count` into `esi` at `+024c` (`179 diffs`; `p_vol_count_rd` fixes `+024c` -> `176 diffs`).
   - Owning TU is `src/ShineEng/ai_weapon_helpers.cpp` (`/O2 /G5 /GX`); splicing `021_plain` into `ai_weapon_helpers.cpp` yields the same `179 diffs`.
   - Exhausted: `walk_s1` (480 sources across `v`/`w`), plus on `021_plain`: all `COPY3` perms, `obj->point` store orders, `n/i/j/k` decl scopes, `while` tail loop, `start` before `if`, `split_getset`, `struct V3`, `source` volatile variants, `dest` brace init, `history` `if/else`, splicing into `ai_weapon_helpers.cpp`.

7. **`CIdealWorld::StepBotNavigationPath` (`0x100d2a20..0x100d6774`, 15,700 B, 44 diffs):**
   - `ideal_bot_step_wip.cpp` requires `-I decomp/src/ShineEng/wip/include` (adds `bool AdvanceBotWaypointIndex();` to `ideal_object.h`).
   - Exact size `15700/15700 (+0)`, 40 hunks (39 `stack-slot` + 1 `codegen` jump table at `+3d1c`).
   - Original DLL has **0 refs** to `[ebp-0x34]`. Slot comparison:
     - orig: `-0x14=inv@376`, `-0x18=midSpeed@303`, `-0x20=inv@306`, `-0x68=down`, `-0x6c=radius`, `-0x70=up`, `-0x74=step`, `-0x34=EMPTY`.
     - `ideal_bot_step_wip.cpp`: `-0x68=midSpeed+up`, `-0x6c=down`, `-0x70=step`, `-0x74=radius`, `-0x18=inv@306`, `-0x20=inv@376`, `-0x34=EMPTY`.
   - **Major breakthrough on `inv@375` (`+11dd..+1206`):**
     - Disassembly of `ShineEng.dll` at `0x100d3bed..0x100d3c29` proved `orig` stores `_square` at `[ebp-0x14]`, `_bits` at `[ebp-0x20]` (`3 x fmul [ebp-0x20]`), and **`inv` at `[ebp-0x14]`** (`fst [ebp-0x14]; fld [ebp-0x14]; fmul [ebp-0x14]`), NOT `float& inv = *(float*)&bits;`.
     - Changing `float& inv = *(float*)&bits;` to `float inv = *(float*)&bits;` (`split_vi`) immediately lands **all three upper slots 100% exact** (`-0x14=_inv$7428`, `-0x18=_midSpeed$6879`, `-0x20=_bits$7403+_bits$7427`), and `{down, radius, step}` in exact relative order.
     - Only 2 remaining issues in `split_vi`:
       1. `_up$7095` packs into `-0x34` alongside `_bits$7314, $T7332, $T7348, _inv$6867` (shifting `_firstPass` from `-0x31` to `-0x35` and `-0x48..-0x74` down 4 B). `mid_local_no_up` keeps them in `-0x18` alongside `_midSpeed$6879` with NO `-0x34`. Verified `case Point:` really wrote `dz < up` (constant-folded to `18.0f`, `ds:0x10157e8c`): replacing `dz < up` with `dz < 18` moves `up = 18` inside `case Environment:` (`-8 B`).
       2. `float inv = *(float*)&bits;` adds `+2 B` (+2 B jump-table align = `+4 B`) ONLY at line 789 (`+38c5`, `case Jump:`), where `orig` emits `fld st(0); fmulp st(2), st; fmul [ebp-0xec]` instead of `fxch st(1); fmul st, st(1); fxch st(1); fld [ebp-0xec]; fmul st, st(1)`.
   - Exhausted: `step_b1` (38 decl perms), `step_b2` (21 local/reuse variants; `mid_eq_down` = 194 diffs), `step_b3` (25 `FastNormalize` variants), all decl orderings of `up/down/radius/step/midSpeed` (`top`/`for`/`before_for`/`at_retry`/`at_wait`/`at_mover`/`inv258_before_if`/`jump_uses_up_down`/`pt_neg_up`), `FastNormalize` without `sum` (`sub esp, 0x58c`, `12337 diffs`).

8. **`AICallback_OTHER_Deviation_Think` (`0x100ac8a0..0x100add34`, 5,268 B, 116 diffs, exact size):**
   - `ai_other_deviation_wip.cpp` (supersedes the old `+196 B` note) achieves **exact `5,268/5,268 B (+0)` and 116 diffs (97.8%)** with `/O2 /G5 /GX /EHc-` (requires the `FpoContext0` helper preceding the function).
   - **Exact root causes:**
     - Only 2 real codegen diffs (`+12d3` and `+138d`, `fld [forward/right[0]]; fmul st, st(1)` vs `orig: fld st(0); fmul [forward/right[0]]`) are in **`case 8` (`0x7bf`) and `case 10` (`0x7d5`)** — the two cases WITH `g_nAiOtherDeviationThinkLine = ...;` before `ScalePoint` (NOT cases 7 and 9).
     - Remaining 72+ hunks are purely 2 stack-slot swaps: `-0x24 <-> -0x28` (`_action` vs `_i/_jump`) and ONE slot `['$T9427', '$T9455', '$T9483', '_weapon$9116']` (plus the 3 `GetIndexedFloat(3/5/4)` spill temps at `+04fc/+051b/+053a`) sorting at `-0x30` instead of `-0x44` (shifting `_side`, `_step[3]`, `_danger` down 4 B).
   - Exhausted: reversing `ScalePoint` (`dir[0]*distance`), `ScaleDir`, moving `g_nAiOtherDeviationThinkLine` after `ScalePoint`/`step[2] += jump`, `NormalizeHorizontal` in cases 4–6 (`-32 B`), `NormalizeInline`, decl orderings of `action/i/step/weapon/danger/side/arrays`, `fpo_plus_invlen`.

9. **`CIdealWorld::AdvanceBotWaypointIndex` (`0x100de9f0..0x100dff55`, 5,477 B, 121 diffs):**
   - `ideal_bot_advance_wip.cpp` (requires `-I decomp/src/ShineEng/wip/include`; improved `4225 -> 129 -> 123 -> 121 diffs`, 97.8%).
   - `{ float t = impulse; velocity[2] = t + velocity[2]; }` fixed all 3 impulse hunks (`+0e7d`, `+113a`, `+13e7`). Plain `center = maxs + mins` fixed `+0829`.
   - Only 15 hunks remain:
     - `[1]..[14]` (`+0280..+0569`): callee-saved reg cycle (orig `ebx=i, edi=target, ebp=node` with `dec ebx; sub edi, 0x14; test ebx, ebx; jl` vs compiled `ebp=i, ebx=target, edi=node` with `sub ebx, 0x14; dec ebp; js`).
     - **New finding (`dowhile_swap_dec`):** swapping `--target; --i;` -> `--i; --target;` immediately fixes **both** `edi = target` AND the exact loop-bottom sequence (`dec <i_reg>; sub edi, 20; test <i_reg>, <i_reg>; jl; jmp SHORT`), leaving only the single 2-way callee-saved swap between `i` (`ebp` vs `orig: ebx`, adding `+1 B` x2 for `[ebp+ebp*4+0]`, hence `5479 B, +2 B`) and `target->node` (`ebx` vs `orig: ebp`).
     - `[15]` (`+0ef4`): single `fadd` operand swap inside 2nd `OverlapMover` (`fld [edx+0x6c]; fadd [edx+0x1c]` vs `0x1c, 0x6c`). `AddPoints` artificially does `float t = b[0]; out[0] = t + a[0];` which matches 2 of the 3 call sites but flips `c[0]` at `+0ef4` (swapping `c` or `d` args worsens diffs `121 -> 135/157` because it perturbs other instructions).
   - Exhausted: `adv_b1` (24), `adv_b2` (21), `adv_b3` (23), **plus 37 fresh PCH variants**: `for` direct/`goto`/`break`/`continue`, `while`, `for_dual_it`, `if_for_dec_swap`, explicit `tnode` (else/outer), `i` hoisted to `if`/function top, `target` before `i`, `register int i`, cmp/branch flips, plain `AddPoints`, swapped `AddPoints(c/d)` args.

10. **`CIdealWorld::FindBotLedgeDropPath` (`0x100daad0..0x100dbe41`, 4,977 B, exact size, 3,109 diffs):**
    - `ideal_bot_ledge_drop_wip.cpp` improved from `3,770 -> 3,109 diffs` (24.3% -> 37.5%, `-661 B`) by splitting `if (!owner) return false; if (!owner->currentWaypoint) return false;` — completely fixing the `return false` tail-merge at `0x100dad45` (3 B shy of `0x100dad48`).
    - Remaining root cause: VC6 allocates `targets` (`[ebp+0xc]`) to `ebx` at `+0040`, stealing `ebx` from `int n = 0;` (`xor esi, esi` instead of `xor ebx, ebx`).
    - Exhausted: `aad0_b1` (29), `aad0_b2` (20), `aad0_b3` (27 clean variants incl. `(*(CWaypointNode** volatile*)&targets)` casts at all 4 sites — confirmed `targets` is non-volatile), plus `wibo`/PCH sweep: `msvc6.4`/`msvc6.5` x (`/O2 /G5 /GX`, `/EHc-`, `/Ob2`, `/Ox`, `/G6`) and 26 loop/decl/`inline_depth` variants (none stopped `targets` from stealing `ebx` at `+0040`).

11. **`CServer::GameRulesUpdateMatchStateAndLimits` (`0x100516a0..0x10052c2f`, 5,519 B, `-15 B`, 3,222 diffs — owns all 4 `.data` gaps!):**
    - Compile with `--flags "/nologo /c /O2 /G5 /GX /EHc-"`. Owning TU is `src/ShineEng/rules_profile.cpp` (splicing gives identical `3222 diffs, 5504 B`). Verified EH FuncInfo at `0x10160078`: `magic=0x19930520, maxState=2, pUnwind=0x10160098, nTryBlocks=0` (only states 0 and 1, for the two `NameHandle("FragHit", 0)` temporaries).
    - **Exact section-by-section byte count proof:**
      - Prologue (`0x0000..0x034e`): **`846 / 846 B (+0 B)`** (100% exact bytes; hunks 1–7 are only later jump-target displacements).
      - `RulesTeam` (`orig 0x047b..0x08b8` vs `ours 0x0758..0x0b95`): **`1,085 / 1,085 B (+0 B)`**.
      - `TimeLimit_head` (`orig 0x08b8..0x09cd` vs `ours 0x0b95..0x0caa`): **`277 / 277 B (+0 B)`**.
      - `RulesCTF` (`orig 0x09cd..0x0db6` vs `ours 0x0caa..0x1093`): **`1,001 / 1,001 B (+0 B)`**.
      - `DM2` (`orig 0x0db6..0x10a2` = `748 B`): **`748 / 748 B (+0 B)`**.
      - `RulesDom/Assault + TimeLimit_tail` (`orig 0x10a2..0x158f` vs `ours 0x1093..0x1580`): **`1,261 / 1,261 B (+0 B)`**.
      - `DM1` (`orig 0x034e..0x047b` = `301 B` vs `ours 286 B`): **`-15 B`** — literally 4 SHORT vs NEAR jumps (`+4+4+4+3`) caused by `DM2` NOT splitting out-of-line between `RulesCTF` and `RulesDomination`.
    - **Exact split mechanism in `orig`:**
      - `orig` splits **right in the middle of `RuleLocalized(NameHandle("FragHit", 0))`** inside the DM client loop: `0x10051b16: jmp 0x10052462` is the first unconditional `jmp` in `RulesDeathmatch`, targeting `0x10052462` which has unplaced fall-through predecessor `0x10052456` (`name.Text()`). This terminates VC6 `c2.dll`'s basic-block trace, so `orig` emits `RulesTeam -> TimeLimit_head -> RulesCTF -> DM2 (0x10052456..0x1005273d) -> RulesDomination`, whereas our draft emits `DM2` immediately.
    - **Only pre-split codegen diff (`+03fb..+042a`, exact same 41 B):**
      - `orig` has NO `jmp SHORT; xor ebx, ebx` pre-header; it keeps `ebx == 0` before the loop (`10051a89: mov [esp+0x20], ebx; cmp eax, ebx`), then inside the loop emits `mov ecx, [ebp+0x10]; lea eax, [ecx+edi]; mov ecx, [ecx+edi]; test ecx, ecx; je; mov ecx, [eax+4]; test ecx, ecx; je; mov edx, [eax+0x2048]; mov eax, [g_cvar_FragLimit+0x10]; mov ebx, [edx]`.
      - Removing `CPlayerState* ps` (`cont_no_ps`) matches `mov ecx, [eax+0x2048]; mov eax, [FragLimit+0x10]; mov ebx, [ecx]` (`5505 B, -14 B`). Positive `if (state && active)` (`pos_no_ps`) drops `xor ebx, ebx` but loses `ebx == 0` before the loop (`5512 B, -7 B`).
    - Exhausted: `rules_b1` (26), `rules_b2` (16), **plus 35+ fresh PCH variants**: positive/nested/separate `if`, `clients[i]` vs `state.clients[i]`, `CClient* cl`, `indep_ifs`, `RuleLocalized` nested/ternary/else/const-ref/2-level/3-level `FlagMessageText`/static method, inline `RuleOneLeft`, late `i`, separate `j`, `goto check_time`, `switch(mode)` (both valid case orders `DM/TM/CT/DA`, `DM/CT/TM/DA`, `TM/CT/DM/DA`, `DA/CT/TM/DM` and `task_sw`), flags `/O2 /G5 /GX`, `/Ox`, `/G6`, `/Ob2`, `/O1`, `/MD`, `/MT`, `/LD`, `/GR`, `/EHa`, `/Oa`, `/Ow`, `/Op`, `/Oy-`, `/Gf`, `/GF`, `/Zi`, `/Z7`, `/GB`, `/G4`, `/Gy`, and `msvc6.5`.

12. **`CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580..0x100d1b1c`, 13,724 B unpadded / `13,728 B` padded):**
    - Against unpadded end `0x100d1b1c`, `ideal_bot_aim_wip.cpp` is **exact size `13,724/13,724 (+0)`**, `10,394 diffs` (`first=+0x37`: `mov byte ptr [ebp-0x31], 0` vs `mov byte ptr [ebp-0x21], cl`).
    - `ideal_bot_aim_exact_size_wip.cpp` (`slow_after_view`) is actually **`+4 B` (`13,728/13,724`, `11,687 diffs`, `first=+0x39`)** — it only appeared exact size against padded `0x100d1b20`.
    - Tested via `wibo`/PCH: `msvc6.4` and `msvc6.5` x (`/O2 /G5 /GX`, `/EHc-`, `/Ob2`, `/Ox`, `/G6`) plus 22 top-declaration/`inline_depth` variants; none improved on `10,394 diffs`.

### 3.2.1 `auto_search.py` Saturation Assessment

All 6 existing `auto_search.py` profiles plateaued after generation 1 (`brush` 1,598/1,890 evals at 10 diffs, `map_extract` 1,586/2,400 at 19 diffs, `target_list` 2,496 at 13 diffs, `walk` 2,886 at 33 diffs, `advance` 1,993 at 120 diffs, `rules` 1,495 — its gen-1 `2,493 diffs / 5,519 B` result was a coincidental `+4 B` stack-frame growth `sub esp, 0x1c` + extra loop code, NOT the `DM2` split). Additional targeted `wibo`/PCH sweeps on `StepBotNavigationPath` (108 variants), `GameRulesUpdateMatchStateAndLimits` (97 + 21 variants), `OTHER_Deviation_Think` (40+ variants), `RL_Deviation_Think` (23 variants), `Walk_GetTargetsFild` (35 variants with `CZ_DISC` `while (--n > 0)`), `FindBotLedgeDropPath` (26 variants + flags), and `UpdateBotMovementAndAimControls` (22 variants + flags) produced no new 0-diff matches. Blindly re-running the current `auto_search.py` axes is not productive; further progress requires deeper structural/idiom/TU-context recovery first.

### 3.3 Non-Code Gaps

- **6 `.text$x` EH thunks (192 B):**
  - `0x152dd0` (32 B) — `0x100516a0`
  - `0x152ff0` (32 B) — `0x10055b10`
  - `0x153c70` (16 B) — `0x100ac8a0`
  - `0x153db0` (16 B) — `0x100bb610`
  - `0x154210` (32 B) — `0x100ce580` / `0x100d2a20`
  - `0x154240` (64 B) — `0x100daad0` / `0x100dbe50`
- **19 `.rdata` gaps (1,033 B, zero orphans — all belong to the 12 functions above):**
  - `0x10159ef4..0x10159f14` (32 B): `AIF_OBJ_OTHER_Deviation_Think`
  - `0x10159f60..0x10159f6c` (12 B): literals for `0x100ac8a0`
  - `0x1015a207..0x1015a224` (29 B): `AIF_OBJ_Walk_GetTargetsFild`
  - `0x1015a3cc..0x1015a3d0` (4 B): `1300.0f` (`0080a244`, `0x100bb610`)
  - `0x1015a7fc..0x1015a83c` (64 B): `CIdeal_AI_World::mfKnockOnKeys` / `mfCheckTrace`
  - `0x1015a888..0x1015a8e0` (88 B): `CIdeal_AI_World::mfBuildTraceWithDownwardsJumping` / target list
  - `0x1015ab28..0x1015ab40` (24 B), `0x1015ab50..0x1015ab60` (16 B), `0x1015ab70` (`62500.0f`), `0x1015ab7c` (`double 0.00020996...`), `0x1015ab88` (`54.0f`), `0x1015ab90` (`86.0f`), `0x1015abc0` (`double 0.01`)
  - EH data: `0x10160078` (48 B), `0x10160640` (40 B), `0x10162430` (104 B), `0x10162c50` (104 B), `0x101637b8` (208 B), `0x101638f0` (232 B)
- **4 nonzero `.data` gaps (84 B, all owned by `0x100516a0`):**
  - `0x174624` (24 B), `0x174650` (36 B), `0x174688` (16 B), `0x1746d8` (8 B)
  - Strings: `RedCaptureHit`, `1flag`, `BlueCaptureHit`, `\n\n\n\n\n\n%s`, `1frag`, `RedHit`, `BlueHit`, `FragHit`.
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
- **Two earlier `ShineEng.dll` builds on disk (useful for cross-version diffing vs target `../Bin/ShineEng.dll`, Nov 2001, `ts=0x3bf538f0`, VC6 SP4 `build=8799`):**
  - **`../Bin/ShineEng_original_CZ_disc.dll`** (`1,794,048 B`, March 2001, `ts=0x3aa4d76c`, VC6 SP4 `build=8799`, `D:\MyProj\Engine3D\Shine\MyGame\...`; no `VolumeBuhh` yet).
  - **`../htttest/Bin/ShineEng.dll`** (`1,380,352 B`, July 2000, `ts=0x3969c03c`, VC6 RTM `build=8168`, `D:\MyProj\Engine3D\Shine\MyGame\...`; has extra `SHINE_GUARD` names like `mfCheckObjectives`, `mfCreateProcedure`).
- **Concrete clues extracted from `CZ_DISC` and `HTTTEST`:**
  1. **`CServer::GameRulesUpdateMatchStateAndLimits`** (`CZ_DISC`: `FragHit` xrefs `0x1005cdcc`/`0x1005cfb4`, `BlueCaptureHit` `0x1005cb21`/`0x1005d2ac`): Even before `if (DomPoints != high)` existed, `CZ_DISC` **still** split `RulesDeathmatch` at its first unconditional `jmp` (`0x1005c3fb: jmp 0x1005cd74`, right after `ConsoleVariableSetFloatValue`, *before* `if (limit)` and *before* `NameHandle("FragHit", 0)`), placing `DM2` between `RulesCTF` and `RulesDomination` (and emitting `'FragHit'` in `.data` between `'1flag'` and `'RedCaptureHit'`). This proves the `DM2` split is **unrelated to `NameHandle`/`RuleLocalized`**, and is caused by an invariant structural property present in both March and Nov 2001. `CZ_DISC` also has the identical `mov ecx, [ebp+...]; lea eax, [ecx+idx]; mov ecx, [ecx+idx]` DM client-loop header (`0x1005cd98`). Also ruled out remaining VC6 flags on `rules_match_update_wip.cpp` (`/MD`, `/MT`, `/LD`, `/GR`, `/EHa`, `/Oa`, `/Ow`, `/Op`, `/Oy-`, `/Gf`, `/GF`, `/Zi`, `/Z7`, `/GB`, `/G4`, `/Gy`, `msvc6.5`).
  2. **`AICallback_Walk_GetTargetsFild`** (`HTTTEST` `0x1008d6b8`, `CZ_DISC` `0x100bdc04`): `HTTTEST` predates the `history` array (shows plain `dest` copy -> `obj->point`). `CZ_DISC` has the `history` shift loop with its back-edge jumping directly to `dec ecx; test ecx, ecx; jle` (`0x100bdba6`) and `history` hoisted above `obj->moveTo = 2`, proving a pre-decrement loop (`while (--i > 0)` / `for (; --i > 0; )`) with non-volatile `history`.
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

The remaining 11 functions fall into two distinct buckets:

- **Bucket A — 8 near-exact functions (10–121 diffs, 97.8%–99.7%):**
  `WorldClipBoxTraceToBrush` (10), `AICallback_RL_Deviation_Think` (10), `FindBotPathToTargetList` (13/19), `ServerExtractMapNameAndIntermissionSpawn` (19), `AICallback_Walk_GetTargetsFild` (33), `StepBotNavigationPath` (44), `AICallback_OTHER_Deviation_Think` (116), `AdvanceBotWaypointIndex` (121).
  - Algorithm, CFG, and size (except `StepBotNavigationPath`'s `float inv` `+2 B` trade-off) are already solved.
  - We are stuck on **VC6 SP4 `c2.dll` micro-tie-breaking**: register-coloring (`color()`) tie order, Pentium `/G5` instruction scheduler ties (e.g., `WorldClipBoxTraceToBrush` `+049a`), stack-slot coloring/packing order (`StepBotNavigationPath`, `OTHER_Deviation`), and `ADDRTAKEN` / `volatile` trade-offs (`Walk_GetTargetsFild`, `RL_Deviation`, `FindBotPathToTargetList`, `ServerExtractMapNameAndIntermissionSpawn`).

- **Bucket B — 3 larger structural/layout functions:**
  - `CServer::GameRulesUpdateMatchStateAndLimits` (3,222 diffs, `-15 B`, owns all 4 `.data` gaps): every single section is byte-for-byte identical in length (`+0 B`); stuck strictly on triggering `c2.dll`'s basic-block layout trace split at `0x10051b16: jmp 0x10052462` plus the 41 B loop header at `+03fb..+042a`.
  - `CIdealWorld::FindBotLedgeDropPath` (3,109 diffs, exact size): stuck on `targets` (`[ebp+0xc]`) stealing `ebx` at `+0040`.
  - `CIdealWorld::UpdateBotMovementAndAimControls` (10,398 / 11,683 diffs, 13,724 B unpadded): largest untouched structural diff.

### Concrete Levers That Could Help the Next AI Break Through

1. **Attack concrete structural levers first (highest expected ROI):**
   - `GameRulesUpdateMatchStateAndLimits`: focus on what C++ source construct produces the exact 41 B loop header at `+03fb..+042a` (`ebx == 0` entering the loop, `mov ecx, [ebp+0x10]; lea eax, [ecx+edi]; mov ecx, [ecx+edi]; test ecx, ecx; je`, then `mov edx, [eax+0x2048]; mov eax, [FragLimit+0x10]; mov ebx, [edx]`) and causes `c2.dll` to break its trace at `0x10051b16`.
   - `StepBotNavigationPath`: keep `split_vi` (`float inv = *(float*)&bits;`, which matches `-0x14`, `-0x18`, `-0x20` exact) and solve how to keep `_up$7095` out of `-0x34` AND recover the `fld st(0); fmulp st(2), st; fmul [ebp-0xec]` form at `case Jump:` (`+38c5`).
   - `FindBotLedgeDropPath` & `UpdateBotMovementAndAimControls`: neither has been deeply swept with PCH yet; large surface area for real structural/CFG fixes.
2. **Recover exact original C++ idioms & TU/class context:**
   - Replace synthetic out-param helpers with real `Vector3` value-returning operators, `TArray<T>`/`TList<T>` templates or macros, member methods vs free functions, and exact class definitions — prior breakthroughs came from discovering missing TU-level context like `FpoContext0` in `OTHER_Deviation` and `#pragma inline_depth(3)` + `ServerRulesLoadScript` in `rules_profile.cpp`.
   - Check sibling functions in the owning TUs (e.g., `engine_commands.cpp`, `client_console_ui.cpp`, `ai_weapon_helpers.cpp`, `rules_profile.cpp`, `ideal_descent_search.cpp`).
3. **Use `.rdata`/`.data` string & float pool ordering in `Bin/ShineEng.dll`** to constrain exact lexical statement and inlining order (especially in `GameRulesUpdateMatchStateAndLimits`, `OTHER_Deviation`, and `Walk_GetTargetsFild`).
4. **Verify `msvc6.5` and exact `/O2` component flags** (`/Og /Oi /Ot /Oy /Ob1 /Gs /GF /Gy`) on functions where they haven't been tested cleanly (`UpdateBotMovementAndAimControls`, `FindBotLedgeDropPath`, `StepBotNavigationPath`, `AdvanceBotWaypointIndex`).
5. **Run AST-guided automated search over clean C++ patterns with `pch_stop`:** now that `try_match.eval_variants(..., pch_stop=...)` compiles 100+ variants in seconds, systematically sweeping combinations of real C++ constructs (loop shape, operand order, temporary scoping, helper inlining, expression factoring) scored by `(len_delta, masked_diffs)` is far more productive than hand-guessing isolated single-line edits for the 6–33 diff tie-breakers.

## 6. WIP Drafts in the Repo

All unmatched drafts live unregistered in `decomp/src/ShineEng/wip/` (not in `shineeng_symbols.json`, so the verified 5,701/5,701 build is unaffected) and are indexed in `decomp/src/ShineEng/wip/manifest.json`. Run all drafts and verify against recorded baselines with:

```bash
python3 decomp/scripts/try_match.py --wip --check-regression
```

You can also pass filename/name filters. `wip/include/` stores only the modified `ideal_object.h` override (adding `bool AdvanceBotWaypointIndex();`); `try_match.py -I` overlays it at runtime over live headers so quoted includes resolve transitively without duplicating the header tree. All 12 remaining drafts compile cleanly with 0 regressions vs baseline: `ai_walk_targets_wip.cpp` (1,720/1,720 B, 33 diffs; `/O2 /G5 /GX`, **no** `/EHc-`, unpadded end `0x100bbcc8`) and `ai_other_deviation_wip.cpp` (5,268/5,268 B, 116 diffs; `/O2 /G5 /GX /EHc-`, needs `FpoContext0`).
