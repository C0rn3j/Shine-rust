# ShineEng.dll 1:1 Decompilation Handoff

## 1. Current Verified State (`HEAD = 2d635617`)

No new functions reached 100% match since `a49ef994` (`AICallback_R_Fighting`, 5,700/5,700). The git working tree in `shine-rust/` is clean.

- **Target binary:** `../Bin/ShineEng.dll`
  - Size: `1,843,200` bytes
  - SHA-256: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- **Compiler provenance (PE Rich header):**
  - C/C++: `prod=0x000b build=8799` (`count=285`) -> `decomp/tools/msvc6.4` (VC6 SP4 `CL.EXE 12.00.8804`)
  - MASM: `prod=0x000c build=7291` (`count=9`) -> `decomp/tools/msvc6.4/Bin/ml.exe` (MASM 6.15)
  - Other Rich entries: `prod=0x000b build=8797` (3), `prod=0x000e build=7299` (3), `prod=0x000a build=8797` (4), `prod=0x0004 build=8797` (2), `prod=0x001c build=8830` (2), `prod=0x0004 build=8168` (4), `prod=0x0013 build=8034` (17), `prod=0x0005 build=8447` (1), `prod=0x000a build=8799` (1), `prod=0x0006 build=1735` (1), `prod=0x0004 build=8447` (8)
- **Verified metrics (at `a49ef994` / `2d635617`):**
  - `diff_func.py --target ShineEng --write-progress --only-diffs`: **5,700/5,700** configured functions, **1,275,357/1,275,357 B (100.0%)**
  - `verify_shineeng.py`: `5700 functions, 1275357 bytes identical after 64244 fixups; 13196 unwind code bytes, 263603 data bytes, 5 exports mapped; 450/450 CRT initializers in order; 56146/57762 PE HIGHLOW sites verified`
  - `link_shineeng.py --partial`:
    - `.text`: `1,336,544 / 1,396,736` file bytes
    - `.rdata`: `72,695 / 73,728` file bytes
    - `.data`: `212,848 / 212,992` file bytes
    - `.rsrc`: `8,192 / 8,192` file bytes
    - `.reloc`: `28,376 / 147,456` file bytes (reserved zero-filled space; encoder already verified 1:1 given the original 57,762 site list)
    - **Total:** `1,662,751 / 1,843,200` file bytes (**90.2%**), `56,181 / 57,762` HIGHLOW sites, **44 gaps remaining**
- **Recent commits in this session** (origin/main is at `a2608621`; commits after it are local only, not pushed):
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
- **Tooling reference:** See [decomp/AGENTS.md](../decomp/AGENTS.md) for full details. Key gotchas:
  - `try_match.py --flags` **replaces** default flags — always pass the full flag string (e.g., `--flags "/nologo /c /O2 /G5 /GX /EHc-"`).
  - `try_match.py -I <dir>` takes priority over live `decomp/src/ShineEng` (fixed in `2d635617`).
  - `DECOMP_BUILD_DIR` / `--build-dir` overrides the build output directory.
  - Isolated snapshot: `/tmp/opencode/shineeng.VBQ8nA/repo/decomp/` (sync updated `shineeng_{symbols,addresses}.json` when integrating).
  - Preserved improved drafts from this session: `/tmp/opencode/shineeng-handoff-drafts/`.
  - `decomp/tools/shineeng-crt/msvcrt.lib` is gitignored and present in both live and isolated trees.

## 3. Complete Inventory of All 44 Remaining Linker Gaps

### 3.1 All 12 Remaining C++ Functions (11 `.text` gaps, `60,048` B incl. padding)

Ordered by proximity to exact match:

| # | Function | VA Range (True Len) | Diffs / Match% | Best Draft | Flags / EH |
|---|---|---|---|---|---|
| 1 | `CSVolumeBuhhObject::VolumeBuhhApplyDamageToObjects` | `0x10061ee0..0x1006208e` (430 B) | **6** (98.6%) | `decomp/src/ShineEng/wip/server_volume_damage_wip.cpp` (`sub esp, 0x1c`); `decomp/src/ShineEng/wip/server_volume_damage_sub10_wip.cpp` (`sub esp, 0x10`) | `/O2 /G5` |
| 2 | `CWorldCollision::WorldClipBoxTraceToBrush` | `0x10129c00..0x1012a179` (1,401 B) | **10** (99.3%) | `decomp/src/ShineEng/wip/world_trace_brush_wip.cpp` | `/O2 /G5` |
| 3 | `AICallback_RL_Deviation_Think` | `0x100ab380..0x100abf7c` (3,068 B) | **10** (99.7%) | `decomp/src/ShineEng/wip/ai_rl_deviation_wip.cpp` | `/O2 /G5 /GX /EHc-` |
| 4 | `CIdealWorld::FindBotPathToTargetList` | `0x100dbe50..0x100dc4a8` (1,624 B) | **13** (99.2%) | `decomp/src/ShineEng/wip/ideal_bot_target_list_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154260`/`0x10163968` |
| 5 | `ServerExtractMapNameAndIntermissionSpawn` | `0x10055b10..0x10055ef7` (999 B) | **19** (98.1%) | `decomp/src/ShineEng/wip/server_map_extract_wip.cpp` | `/O2 /G5 /GX`, EH `0x10152ff0`/`0x10160640` |
| 6 | `AICallback_Walk_GetTargetsFild` | `0x100bb610..0x100bbcd0` (1,720 B) | **33** (98.1%) | `decomp/src/ShineEng/wip/ai_walk_targets_wip.cpp (reassembled standalone; verify it reproduces 33 diffs — original harness was /tmp/opencode/shine-eight.8ooFizYm/agg.py)` | `/O2 /G5 /GX /EHc-`, EH `0x10153db0`/`0x10162c50` |
| 7 | `CIdealWorld::StepBotNavigationPath` | `0x100d2a20..0x100d6774` (15,700 B) | **44** (99.7%) | `decomp/src/ShineEng/wip/ideal_bot_step_wip.cpp` (`-I decomp/src/ShineEng/wip/include`) | `/O2 /G5 /GX`, EH `0x10154210` |
| 8 | `CIdealWorld::AdvanceBotWaypointIndex` | `0x100de9f0..0x100dff55` (5,477 B) | **121** (97.8%) | `decomp/src/ShineEng/wip/ideal_bot_advance_wip.cpp` (`-I decomp/src/ShineEng/wip/include`) | `/O2 /G5 /GX` |
| 9 | `CIdealWorld::FindBotLedgeDropPath` | `0x100daad0..0x100dbe41` (4,977 B) | **3,109** (37.5%, **exact size**) | `decomp/src/ShineEng/wip/ideal_bot_ledge_drop_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154240`/`0x101638f0` |
| 10 | `CServer::GameRulesUpdateMatchStateAndLimits` | `0x100516a0..0x10052c2f` (5,519 B) | **3,222** (41.6%, `-15 B`) | `decomp/src/ShineEng/wip/rules_match_update_wip.cpp` | `/O2 /G5 /GX /EHc-`, EH `0x10152dd0`/`0x10160078` |
| 11 | `AICallback_OTHER_Deviation_Think` | `0x100ac8a0..0x100add34` (5,268 B) | **+196 B** (19.7%) | `decomp/src/ShineEng/wip/ai_other_deviation_wip.cpp (reassembled standalone; ~+248 B vs documented +196 B, harness in /tmp/opencode/devthink.L0PSmpeA)` | `/O2 /G5 /GX /EHc-`, EH `0x10153c70`/`0x10162430` |
| 12 | `CIdealWorld::UpdateBotMovementAndAimControls` | `0x100ce580..0x100d1b20` (13,728 B) | **10,398** (24.3%, `-4 B`); exact-size `13728` draft saved | `decomp/src/ShineEng/wip/ideal_bot_aim_wip.cpp`; `decomp/src/ShineEng/wip/ideal_bot_aim_exact_size_wip.cpp` | `/O2 /G5 /GX`, EH `0x10154210` |

Note: `FindBotLedgeDropPath` (`0x100daad0`) and `FindBotPathToTargetList` (`0x100dbe50`) share `.text` gap `0x0daad0..0x0dc4b0` (6,624 B).

### 3.2 Per-Function Root Causes & Dead Ends

1. **`VolumeBuhhApplyDamageToObjects` (`0x10061ee0..0x1006208e`, 430 B, 6 diffs):**
   - `damage25.cpp` matches 424/430 B; only `sub esp, 0x1c` vs `0x10`, `add esp, 0x1c` vs `0x10`, and `center` shifted `+0x0c` (`[esp+0x1c..0x24]` vs `[esp+0x10..0x18]`). `_tmp[1]/[2]` are already at `[esp+0x14]/[esp+0x18]`, while `_tmp[0]` stays in `ST(0)`.
   - `dmg_sub10_57diffs.cpp` (`vfloat_add_yz`) achieved exact `sub esp, 0x10` / `add esp, 0x10` / `center` at `[esp+0x10..0x18]` (430/430, 57 diffs, first `+0xb8`, 6 hunks in `+0xb6..+0x10f`).
   - Exhausted: `msvc6.5`, `/Oy-`, `/G6`, `/Ob2`, `/Op`, `/Gr`, `/Os`, `/Ot`, 28 variants in `dmg_b1` (int/uint/vint/double/vfloat_init/Vec3/ComputeCenter/inplace/union), and 18 `vfloat_add_yz` refinements in `dmg_b2`.

2. **`WorldClipBoxTraceToBrush` (`0x10129c00..0x1012a179`, 1,401 B, 10 diffs):**
   - Single scheduling hunk at `+049a`: original emits `xor edx, edx; sub esi, eax; mov [esp+0x1c], ecx; mov [esp+0x14], ebx`; draft swaps the two pairs.
   - Exhausted: `msvc6.5`, `/O2 /G5 /GX`, `/O2 /G6`, `brush37.py` (1,201 variants), and 24 fresh variants in `brush_b1` (`no_x1_y0_y1`, `texel_y`, `sum_before_*`, `x0_y0_x1_y1_sum`, `y0_sum_x1_y1`, `y0_x1_sum_y1`, `vol`/`reg`, `struct_bnds`, `while`/`do_while`, `u_col`).

3. **`AICallback_RL_Deviation_Think` (`0x100ab380..0x100abf7c`, 3,068 B, 10 diffs):**
   - `rl30.cpp` matches 3,058/3,068 B; only prologue `+0004..+000d` differs (`mov ebx, [esp+0x60]; ...; push edi` vs `push edi; mov ebx, [esp+0x6c]`). The `+0bd0` diff reported by `try_match.py` is the 11-entry jump table data already verified.
   - Removing `static_cast<CIdealObject* volatile&>(obj)` at line 142 (`plain_head.cpp`) fixes the prologue 100%, but yields 32 diffs (`first=+0x377`) because VC6 hoists `mov ebx, [esp+0x6c]` right before `cmp ebp, 1` at `+07d7` (whereas original loads `[esp+0x70]` inside the `if`/`else` branches).
   - Exhausted: `msvc6.5`, `rl36.py` (2,049 variants), 24 variants in `rl_b1`, and 22 variants in `rl_b2` (inline/forceinline helpers with/without volatile, `action != 1`, delayed `volatile` inside `if (list)`, `delay = 2` after counter).

4. **`FindBotPathToTargetList` (`0x100dbe50..0x100dc4a8`, 1,624 B, 13 diffs):**
   - Improved from 16 -> **13 diffs (99.2%)** with `be50_13diffs.cpp`:
     ```cpp
     int idx = *(volatile int*)&current * 300 + p;
     CWaypointNode* node = (&frontier[0][0])[idx];
     ```
     That fixed `+0134..+013c` completely. Only 5 instructions remain at `+0120..+012d`:
     - orig: `lea eax,[eax+eax*4]; lea ecx,[eax+eax*4]; mov eax,edi; xor edi,edi; lea ecx,[eax+ecx*4]; mov ebx,[ebp+ecx*4-0xfe8]`
     - ours: `mov ecx,edi; xor edi,edi; lea eax,[eax+eax*4]; lea eax,[eax+eax*4]; lea eax,[ecx+eax*4]; mov ebx,[ebp+eax*4-0xfe8]`
   - Exhausted: `msvc6.5`, `be50_b1` (38 variants), `be50_b2` (31 variants: 1D, mul15/75/3*5*5, ptr_cast/add, reg, const, unsigned, vol_p, shift, 2d_with_idx), `be50_b3` (16 CSE/no-local-node/xor/uint/while variants).

5. **`ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10..0x10055ef7`, 999 B, 19 diffs) — hottest near-term win:**
   - Improved steadily `32 -> 26 -> 20 -> 19 diffs (98.1%)` in `map55_19diffs.cpp`:
     - Confirmed `char* volatile text` is genuine (non-volatile grows `+9 B` to `1008 B`).
     - Confirmed `memset(counts, 0, sizeof(counts))` is genuine (explicit `counts[0..3]=0` shrinks `-8 B` to `991 B`).
     - Exact positions matched in `map55_19diffs.cpp`: `+004f lea ecx, [esp+0xb0]`, `+0056 types=0`, `+005a..+0066 counts[3,0,1,2]=0`, `+006e g_allowMapCvarOverrides=0`.
     - Only remaining diffs (5 hunks): `text` load/store (`+0041/+0047` vs `+0049/+006a`) swapped with `found=0` (`+006a` vs `+0045`), plus `ebp<->edi` on `counts[0]` and `esi<->ebx` on `__$EHRec$` in `+0043..+007d`.
     - Key untested pattern observed: whichever statement sits immediately after `memset(counts)` lands at `+006a` (`ms_tx_f_mc_t_ov_pr` put `types` at `+006a`; `tx_t_mc_f_ov_pr` put `found` at `+006a`). Test `found`/`types` with macro/helper or `volatile` or placing `text` right after `memset(counts)` / `g_allowMapCvarOverrides = 0` while keeping `lea ecx, [esp+0xb0]` at `+004f`.
   - Note: `msvc6.5` stayed at 31 diffs.
   - Same author's sibling map parser is in `decomp/src/ShineEng/client_console_ui.cpp` lines 1602–1626 (for style cues).

6. **`AICallback_Walk_GetTargetsFild` (`0x100bb610..0x100bbcd0`, 1,720 B, 33 diffs — closes 5 linker gaps!):**
   - Best main: `decomp/src/ShineEng/wip/ai_walk_targets_wip.cpp (reassembled standalone; verify it reproduces 33 diffs — original harness was /tmp/opencode/shine-eight.8ooFizYm/agg.py)` (`1720 B, 33 diffs`: 1 byte before `+0x5f4`, 32 in tail).
   - Best tail: `('v', 'h_plain', '021', '01m2w', 'plain')` in `/tmp/opencode/shine-eight.8ooFizYm/tail_try2.tail` (`1720 B`, **exact 15-insn tail shape** at `0x100bbc04..0x100bbc35`, only `ebx<->edi` and `eax<->edx` reg swap, 9 B diff in tail, 147 before).
   - Swept `walk_s1` (480 unique sources across both `v` and `w`, `history` volatile placements at line 3/57/decl, `else` loop tweaks, `world` local, `{021, c3, 012, 120} x {01m2w, 012mw, m012w} x {plain, vol98}`).
   - Owns `.rdata` `"AIF_OBJ_Walk_GetTargetsFild"` (`0x1015a207`), `1300.0f` (`0x1015a3cc`), and EH `0x10153db0`/`0x10162c50`.

7. **`CIdealWorld::StepBotNavigationPath` (`0x100d2a20..0x100d6774`, 15,700 B, 44 diffs):**
   - `s44.cpp` requires `-I decomp/src/ShineEng/wip/include` (adds `bool AdvanceBotWaypointIndex();` to `ideal_object.h`, overlaid at runtime by `try_match.py`).
   - Exact size `15700/15700 (+0)`, 40 hunks (39 `stack-slot` + 1 `codegen` jump table at `+3d1c`).
   - Original DLL has **0 refs** to `[ebp-0x34]`. Slot comparison:
     - orig: `-0x14=inv@376`, `-0x18=midSpeed@303`, `-0x20=inv@306`, `-0x68=down`, `-0x6c=radius`, `-0x70=up`, `-0x74=step`, `-0x34=EMPTY`.
     - `s44.cpp`: `-0x68=midSpeed+up`, `-0x6c=down`, `-0x70=step`, `-0x74=radius`, `-0x18=inv@306`, `-0x20=inv@376`, `-0x34=EMPTY`.
     - Splitting `midSpeed@303` from `up@607` (`step_b1`) immediately put `_midSpeed` at `-0x18` exact, `_bits@306` at `-0x20` exact, and `{down, radius, step}` in exact order (`-0x6c, -0x70, -0x74`), **but** VC6 colored `_up` into `-0x34` alongside `_bits$7314` and `_inv$6867`, shifting `_firstPass` from `-0x31` to `-0x35` (`221 diffs`).
   - Exhausted: `step_b1` (38 decl perms), `step_b2` (21 local/reuse variants; `mid_eq_down` = 194 diffs), `step_b3` (25 `FastNormalize` union/reuse_sq/no_ref/if-scope variants).

8. **`CIdealWorld::AdvanceBotWaypointIndex` (`0x100de9f0..0x100dff55`, 5,477 B, 121 diffs):**
   - Improved from `4225 -> 129 -> 123 -> 121 diffs (97.8%)` in `advance_121diffs.cpp` (requires `-I decomp/src/ShineEng/wip/include`).
   - `{ float t = impulse; velocity[2] = t + velocity[2]; }` fixed all 3 impulse hunks (`+0e7d`, `+113a`, `+13e7`). Plain `center = maxs + mins` fixed `+0829`.
   - Only 15 hunks left:
     - `[1]..[14]` (`+0280..+0569`): callee-saved reg cycle (orig `ebx=i, edi=target, ebp=node` with `dec ebx; sub edi, 0x14; test ebx, ebx; jl` vs compiled `ebp=i, ebx=target, edi=node` with `sub ebx, 0x14; dec ebp; js`; `dec_i_first` gave `+2 B`).
     - `[15]` (`+0ef4`): single `fadd` operand swap inside 2nd `OverlapMover` (`fld [edx+0x6c]; fadd [edx+0x1c]` vs `0x1c, 0x6c`).
   - Exhausted: `adv_b1` (24), `adv_b2` (21), `adv_b3` (23), plus earlier `achit.cpp` sweeps.

9. **`CIdealWorld::FindBotLedgeDropPath` (`0x100daad0..0x100dbe41`, 4,977 B, exact size, 3,109 diffs):**
   - `aad0_owner_split_3109diffs.cpp` improved from `3,770 -> 3,109 diffs (24.3% -> 37.5%, -661 B)` by splitting `if (!owner) return false; if (!owner->currentWaypoint) return false;` — completely fixing the `return false` tail-merge at `0x100dad45` (3 B shy of `0x100dad48`).
   - Remaining root cause: VC6 allocates `targets` (`[ebp+0xc]`) to `ebx` at `+0040`, stealing `ebx` from `int n = 0;` (`xor esi, esi` instead of `xor ebx, ebx`).
   - Exhausted: `aad0_b1` (29), `aad0_b2` (20), `aad0_b3` (27 clean variants incl. valid `(*(CWaypointNode** volatile*)&targets)` casts at all 4 sites — confirmed `targets` is non-volatile).

10. **`CServer::GameRulesUpdateMatchStateAndLimits` (`0x100516a0..0x10052c2f`, 5,519 B, `-15 B`, 3,222 diffs):**
    - Compile with `--flags "/nologo /c /O2 /G5 /GX /EHc-"`.
    - Matches `+0000..+03fa` (>1 KB). Owns all 4 remaining nonzero `.data` gaps (84 B).
    - Remaining root cause: original splits Deathmatch right after `RuleLocalized(NameHandle("FragHit", 0))`'s first branch (`jmp 0x10052462`), emits `RulesTeam/CTF/Dom/Assault`, and places the rest of Deathmatch (`0x10052456..0x100525e0`) afterward.
    - Exhausted: `rules_b1` (26: `switch(mode)`, `task_switch`, DM loop variants, `RuleLocalized` forms), `rules_b2` (16: `#pragma inline_depth` 0/4/8/255/none, `__forceinline`, ref vs value — confirmed `int&` refs for `blue`/`red`/`limit`).

11. **`AICallback_OTHER_Deviation_Think` (`0x100ac8a0..0x100add34`, 5,268 B, `+196 B`, 19.7%):**
    - Draft: `decomp/src/ShineEng/wip/ai_other_deviation_wip.cpp (reassembled standalone; ~+248 B vs documented +196 B, harness in /tmp/opencode/devthink.L0PSmpeA)` (`/O2 /G5 /GX /EHc-`). Not revisited in this session.

12. **`CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580..0x100d1b20`, 13,728 B, 24.3%):**
    - `baseline.cpp` is `13724/13728 (-4 B, 10,398 diffs, first=+0x37)`.
    - `aim3_exact_size.cpp` (`slow_after_view`) hits exact size `13728/13728 (+0, 11,683 diffs, first=+0x39)`.
    - Note: `/O2 /G5 /GX /EHc-` and `msvc6.5` were NOT yet tested cleanly on `aim3`.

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

## 4. Integration & Verification Playbook

When a function reaches 0 diffs with `try_match.py`:

1. Add the `.cpp` TU under `decomp/src/ShineEng/` (if modifying a shared header like `ideal_object.h`, check for `$T` label renumbering in `cpu_detect.cpp` and rebuild all `ShineEng` units).
2. Register the unit, function (`va`, `end_va`, `symbol`, optional `eh`), and **every** pooled `.rdata`/`.data` symbol emitted by its `.obj` in `decomp/config/shineeng_symbols.json`. Remove any superseded external address entry in `decomp/config/shineeng_addresses.json`.
   - **Bash quoting gotcha:** Never pass decorated names containing `$AA` / `$T` inside double-quoted `python3 -c "..."` — use a single-quoted heredoc `python3 - <<'EOF'`.
3. Run the full verification suite:
   ```bash
   python3 decomp/scripts/build.py --target ShineEng
   python3 decomp/scripts/diff_func.py --target ShineEng --write-progress --only-diffs
   git diff --stat decomp/progress.json   # confirm only ShineEng changed
   python3 decomp/scripts/verify_shineeng.py
   python3 decomp/scripts/link_shineeng.py --partial --gaps /tmp/link-next.json
   ```
4. Sync updated `decomp/config/shineeng_{symbols,addresses}.json` to `/tmp/opencode/shineeng.VBQ8nA/repo/decomp/config/`.
5. Commit **only** ShineEng files (never touch `RendOGL` or unrelated files).
6. Once all 44 gaps are closed, run the independent linker **without** `--partial` and require whole-file byte-for-byte equality and matching SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`:
   ```bash
   python3 decomp/scripts/link_shineeng.py --output /tmp/ShineEng.rebuilt.dll
   sha256sum /tmp/ShineEng.rebuilt.dll ../Bin/ShineEng.dll
   ```

## 5. Recommended Next Moves

1. **`ServerExtractMapNameAndIntermissionSpawn` (`0x10055b10`, 19 diffs)** — closest active breakthrough (`32 -> 26 -> 20 -> 19`), small 999 B function.
2. **`FindBotPathToTargetList` (`0x100dbe50`, 13 diffs)** — only 5 instructions left at `+0120..+012d`.
3. **`VolumeBuhhApplyDamageToObjects` (`0x10061ee0`, 6 diffs)**, **`WorldClipBoxTraceToBrush` (`0x10129c00`, 10 diffs)**, **`AICallback_RL_Deviation_Think` (`0x100ab380`, 10 diffs)** — small isolated diffs needing a fresh compiler/aliasing insight.
4. **`AICallback_Walk_GetTargetsFild` (`0x100bb610`, 33 diffs)** — closes 5 linker gaps including `1300.0f` and `AIF_OBJ_Walk_GetTargetsFild`.
5. **`StepBotNavigationPath` (`0x100d2a20`, 44 diffs)** & **`AdvanceBotWaypointIndex` (`0x100de9f0`, 121 diffs)** — largest near-match code wins (21,177 B combined).
6. **`UpdateBotMovementAndAimControls` (`0x100ce580`, 13,728 B)** — try `--flags "/nologo /c /O2 /G5 /GX /EHc-"` and `--compiler msvc6.5` (not yet run).

## 6. WIP drafts in the repo

All unmatched drafts live unregistered in `decomp/src/ShineEng/wip/` (not in `shineeng_symbols.json`, so the verified 5,700/5,700 build is unaffected) and are indexed in `decomp/src/ShineEng/wip/manifest.json`. Run all drafts and verify against recorded baselines with `python3 decomp/scripts/try_match.py --wip --check-regression` (or pass filename/name filters). `wip/include/` now stores only the modified `ideal_object.h` override (adding `bool AdvanceBotWaypointIndex();`); `try_match.py -I` overlays it at runtime over live headers so quoted includes resolve transitively without duplicating the header tree. Smoke results: all compile; step 44 diffs, advance 121, others as tabled. Both previously reassembled drafts are now recovered and reproduce their numbers: `ai_walk_targets_wip.cpp` (1,720/1,720 B, 33 diffs; flags `/nologo /c /O2 /G5 /GX` with **no** `/EHc-`; `--end-va 0x100bbcc8`) and `ai_other_deviation_wip.cpp` (5,268/5,268 B, **116 diffs**, `/GX /EHc-`; needs the `FpoContext0` helper preceding the function). The OTHER entry in section 3 (`+196 B`) is superseded by this exact-size 116-diff draft.
