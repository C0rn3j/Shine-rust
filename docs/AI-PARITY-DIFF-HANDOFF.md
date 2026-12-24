# AI Parity Debugging & Fix Handoff (OG `Shine.exe` vs. `ShineNative`)

This document is a step-by-step playbook for systematically finding, diagnosing, and fixing bot AI discrepancies between the original game (`Bin/ShineEng.dll`, run via our 32-bit Rust `Shine.exe -dedicated` under Wine) and our native Rust reimplementation (`ShineNative`).

Read [AGENTS.md](../AGENTS.md), [docs/AI-DEBUGGING.md](AI-DEBUGGING.md), and [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md) before making any changes.

---

## 1. Hard Rules & Guardrails (Read First)

1. **Fix ONE root cause per iteration, then rebuild, verify, and commit.** Do not bundle speculative edits together. If GPG commit signing fails (`No secret key`), use `git -c commit.gpgsign=false commit`.
2. **Never guess OG behavior.** Every behavioral fix MUST be backed by TWO pieces of evidence:
   - Runtime evidence from OG's `Data/Cache/<BotName><Id>.log` (from `ai_write_bot_log 1; ai_ophistory 1`).
   - Static evidence from Ghidra `/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`) or [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md).
3. **Preserve authentic OG defaults:**
   - Default pathfinding MUST remain `NavPathMode::OgRecursive` (`SHINE_AI_PATHING=og`, matching `SearchWaypointPathRecursive` `0x100d1f10`). Do NOT switch the default to `ReverseDijkstra`.
   - Do NOT mutate `../NMG/HTT/` or `../Bin/` on disk. Always let `scripts/compare-ai.py` use a disposable staged directory.
4. **Do NOT "revert" intentional OG bugfixes** listed in [docs/AI-BEHAVIOR-RE.md §13](AI-BEHAVIOR-RE.md#13-shinenative-parity-notes--fixed-og-bugs):
   - Elektra weapon ID typo (OG writes `6` Hyperblaster instead of `7` Elektra in `EvaluateBotFightingWeaponScores`, and uses the wrong ammo/bit slots in `EvaluateEnemyThreatPower` `0x100c11e0`).
   - Shotgun eye-height subtraction after normalizing `dir.z` (`0x100b0050`).
   - Rocket launcher skill-0 cooldown bypass (`0x100b2da0`).
   - Yaw jitter overwriting pitch jitter (`0x100d03d0`).
   - CTF Pass 2 human-closest `BaseDefender` tie-breaker (`src/engine/ctf.rs`) — only applies when a human player (`id == 0`) is alive.
   - OG's transient 2v2 CTF dual-commander race (`t=1.30s..1.90s` on `af`/`dl`/`Guards`) — do NOT copy that race bug into `ctf.rs`.
5. **Bind procedures from parsed `Data/Scripts/*.map` entities (`BotIdealProfile`).** Never dispatch behavior on script filename or `b.roster.logic`.
6. **Watch out for 30 Hz vs. OG 4.0s-cooldown scoring traps.** In OG, `OB_FindItem` only proposes `S_TakeItem` every `4.0s`, whereas `ShineNative` calls `find_best_item` every 30 Hz physics tick. Never add a positive/duplicated score bonus exclusively to competing items (`p.origin != prev`), or bots will ping-pong at 30 Hz between two close items (see `7eca90d`).
7. **Always rebuild `ShineNative` (`cargo build --release --bin ShineNative`) BEFORE re-running `scripts/compare-ai.py`**, because `scripts/compare-ai.py` executes `./target/release/ShineNative`. Do NOT run `compare-ai.py` concurrently with `cargo build --release --bin Shine --target i686-pc-windows-gnu` (they share `Shine.exe`).
8. **Be careful with `edit_file` in `sim_bots.rs`.** The CTF/pickup, DOM, and `OB_Walk` navigation branches share nearly identical movement/turn/strafe blocks — always include unique surrounding context so an edit never matches multiple branches accidentally.
9. **Persist RE findings to Ghidra.** Whenever you identify a new function, global, struct field, or non-obvious rule behavior in `/ShineEng.dll`, annotate it via `ghidra-htt` (placing new structs in `/ghidra-mcp/`, never `/`) and call `save_all_programs`.
10. **Leave unrelated local files untouched** (`M docs/TODO.md`, `M progress/ShineEng.csv`, `M progress/ShineEng-globals.csv`, `?? docs/AI-HANDOFF.md`).

---

## 2. Environment & Key Files

Working directory for all commands below: `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust`.

```sh
cargo build --release --bin ShineNative
# Only needed if you touch src/win32_bridge/ (or for final checklist):
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu
```

| File | Role |
| --- | --- |
| `scripts/compare-ai.py` | Runs OG `Shine.exe -dedicated` (Wine) + `ShineNative --ai-trace` deterministically, aligns 10 Hz `[AI_TRACE]` logs, caches OG runs (`--cache-og`), validates scripts, warns on stale binaries (`--build`), dumps decoded OG logs (`--dump-og-log`), and emits JSON summaries (`--json-out`). |
| `scripts/ai-benchmark.py` | Multi-map parity scorecard across 9 scenarios (DM/TDM/CTF/DOM) using cached OG traces (~2–4s warm) with `--save-baseline` / `--diff-baseline` / `--fail-on-regression`. |
| `scripts/inspect-rmp.py` | Offline `Data/BotMaps/<map>_rmp.map` waypoint graph inspector: BFS vs. OG DFS (`0x100d1f10`), nearest-node reachability, connected components, and `--audit-all` island report. |
| `scripts/extract-og-rule-tests.py` | Parses decoded CP1251 OG `Data/Cache/*.log` rule evaluations (`История оценивания:`) into per-rule summaries (`--summary`) or JSON (`--json-out`) for golden Rust unit tests. |
| `scripts/verify-ai.sh` | One-command pre-commit verification (unit tests + `ShineNative` release build + cached `ai-benchmark.py`; `--full` adds Windows cross-builds and release soak sweep). |
| `src/frontend/map_view/sim_bots.rs` | Main `ShineNative` bot AI stepping (`step_bots_with_rules_and_projectiles`, `find_best_item`, `evaluate_bot_item_goal_score`, CTF/DOM/combat/walk branches, movement, aiming, firing, stuck recovery). |
| `src/engine/bot_logic.rs` | Waypoint graph parsing, `VisibleWaypointsCache` BFS, `BotIdealProfile` `.map` bindings, OG rule scoring helpers (`find_item_fp`, `take_item_*`, `fighting_*`, `base_org_ctrl_*`, `ctf_take_item_*`, `dom_*`, `og_nav_turn_rate_deg`), and unit tests. |
| `src/engine/ctf.rs` | CTF match state, flag pickup/drop/return/capture, and `CtfMatch::assign_role_with_ratios` commander logic. |
| `src/frontend/map_view/sim.rs` | `compute_og_recursive_path`, `compute_reverse_dijkstra_path`, `spawn_bot_previews`, `step_pickups`, `step_domination`, collision/physics. |
| `src/frontend/map_view/types.rs` | `BotActor`, `PickupItem`, `PickupKind`, `lcg_unit_f32` (`SHINE_AI_DETERMINISTIC`), combat weapon scoring (`select_combat_weapon_with_elevation`). |
| `src/bin/shine_native.rs` | `--ai-trace` headless runner (mirrors `player_loop.rs` without SDL/OpenGL). |
| `src/win32_bridge/deterministic.rs` | `Shine.exe` opt-in deterministic RNG/dt/startup/trace hooks (only touch if extra OG trace fields are needed). |

---

## 3. Fast Diagnostic Workflow

### A. Side-by-side OG vs. `ShineNative` parity check (`compare-ai.py`)

> **Important bot roster rule:** Only 5 AI logic scripts ship in `Data/Scripts/*.map`: `Baster`, `Gregor`, `LR300`, `Mario`, `Ron`. Always put one of those 5 as the first token and pass player models/names via `m=` and `n=` (e.g. `LR300 t=1 s=0 m=kc_301f n=KC`). Passing `KC` or `Paul` as the script token silently drops the bot in `ShineNative` and misaligns `--pin-spawns`!

```sh
python3 scripts/compare-ai.py \
  --map af --mode ctf \
  --bots "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300" \
  --duration 12.0 --dt 0.05 \
  --keep-dir /tmp/ai-diff-af
```

Useful flags:
- `--cache-og` — cache deterministic OG Wine traces + `Data/Cache/*.log` in `/tmp/shine-og-ai-cache/` (re-runs take ~1s).
- `--build` — rebuild `ShineNative` (`--release`) upfront; without it, `compare-ai.py` warns if `src/` is newer than the binary.
- `--dump-og-log <BOT> <LO:HI>` — print decoded CP1251 `CIdealWorld` log frames directly (e.g. `--dump-og-log Baster 3:6`).
- `--timeline-every 0.1` — print every 10 Hz tick instead of every 0.5s.
- `--no-pin-spawns` / `--pin-airborne` — compare unpinned spawns or pin to OG's initial `t=1.10s` airborne pose.
- `--pathing og` (default) vs `--pathing dijkstra` — isolate pathfinding vs. objective/item selection.
- `--rng const:16383` (default, neutral midpoint `rand01 ≈ 0.499985`) vs `--rng lcg:1` (statistical non-constant check for OG against itself).

For a full multi-map regression check (after `cargo build --release --bin ShineNative`):

```sh
python3 scripts/ai-benchmark.py --save-baseline /tmp/ai-base.json
# ...make changes and rebuild...
python3 scripts/ai-benchmark.py --build --diff-baseline /tmp/ai-base.json
```

**Always fix the EARLIEST meaningful divergence in `t`.** Ignore harmless `t=1.10s..1.30s` startup artifacts:
- OG spawns bots 24–53u airborne (`OB_Respawn` / `OB_Landing`) for 0.1–0.3s, whereas `--pin-spawns` starts `ShineNative` on the ground (~50u head start at `t=1.30s`).
- OG's `OB_FindItem` runs lazily on frame `00002..00003` (`fP=-1.0`, `R_BaseGetItem d: 0.0`) before scoring full item lists, and CTF/DOM commanders take 1 tick (`00004.0`) to supersede an initial `S_TakeItem`.

### B. Fast 1-second local trace for freezes/oscillations (skip Wine & 2-min soak while iterating)

When chasing a freeze, target flip, or unit-test failure reported by `all_maps_bots_do_not_freeze_or_oscillate` or `ctf_base_defender`:

```sh
# Standalone headless ShineNative trace (~1s):
SHINE_AI_TRACE=1 ./target/release/ShineNative --ai-trace \
  --data ../NMG/HTT/Data --map Cross --mode tdm \
  --bots "Mario t=1 s=0 m=Cat n=Cat;LR300 t=1 s=0 m=LR300 n=LR300;Baster t=2 s=0 m=Baster n=Baster;Mario t=2 s=0 m=Cat2 n=Cat2;Gregor t=2 s=0 m=LR300 n=LR300_2" \
  --duration 30.0 --dt 0.033333 --start-time 0.0 > /tmp/trace.log 2>&1

# Filter the soak test to specific maps (<1s in --release) with top oscillation pairs printed:
SHINE_SOAK_MAPS=Cross,scf SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data \
  cargo test --release --lib all_maps_bots_do_not_freeze_or_oscillate -- --ignored --nocapture

# Or trace a single failing Rust unit test directly:
SHINE_AI_TRACE=1 SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data \
  cargo test --lib ctf_base_defender_on_af_does_not_oscillate_for_30s -- --nocapture
```

Check `stuck=`, `nav=cur/len`, `obj=`, `target=`, `wp=`, `wish=`, and `top=[id=...:tot=...(r=...,fp=...,c=...)]` — that immediately separates scoring bugs (`top=` double-counts), empty-path bugs (`nav=0/0`), overhead/underhead stalls (`d_xy <= 20` with large `|dz|`), and stuck-decay issues.

### C. Offline waypoint graph & OG rule-log tools

```sh
# Compare BFS vs. OG DFS (0x100d1f10) and inspect nearest-node reachability:
python3 scripts/inspect-rmp.py --map af --from -1921.6,-222.0,255.0 --to -1408.0,-32.0,293.0
# Audit all Data/BotMaps/*_rmp.map files for disconnected islands and dead-ends:
python3 scripts/inspect-rmp.py --audit-all
# Extract per-rule In/Out/d summaries or JSON fixtures from OG Data/Cache/*.log:
python3 scripts/extract-og-rule-tests.py /tmp/ai-diff-af/Data/Cache --summary
```

### D. Inspect full OG `CIdealWorld` `.log` and cross-check in Ghidra

```sh
python3 - <<'EOF'
from pathlib import Path
p = next(Path("/tmp/ai-diff-af/Data/Cache").glob("Baster*.log"))
for i, line in enumerate(p.read_bytes().decode("cp1251", errors="replace").splitlines(), 1):
    if i <= 220:
        print(f"{i:4d}: {line}")
EOF
```

Reading OG's `<BotName><Id>.log`:
- `00003.0|...` — AI frame `3` (`hosttime ≈ 1.0 + 0.1 * frame`).
- `Create objective <Name> (<prio>)` / `Completion of the objective <Name>, result = <N> (<REASON>)` (e.g. `NO_TRACE`, `FIGHTING_END_ENEMY_LOST`).
- `Run sentence :<Sentence>; Ty=<cat>; ST=<subcat>; fP=<float>; Subj=<ent>; plus=<score>;` — winning action.
- `История оценивания:` — exact rule-by-rule `In/Out/d` score breakdown; `отброшенные альтернативы` — all losing candidates.

Cross-checking in Ghidra (`ghidra-htt`):
1. `connect_instance(project="Hired team trial gold")` and `load_tool_group` (`"xref"`, `"comment"`, `"datatype"` as needed).
2. Always pass `program="/ShineEng.dll"`.
3. Decompile with `get_functions(functions="...", fields="signature,decompiled_code", include_call_context=false)`.
4. Put pure math in `src/engine/bot_logic.rs` or `src/engine/ctf.rs` with unit tests matching the exact OG numbers, and comment `sim_bots.rs` with the verified `ShineEng.dll` function name and address.

---

## 4. Current State (`HEAD = 4946fd6`)

### Completed & Committed Milestones (Do Not Re-Do)

- **`.map`-driven AI persona binding (`e69703e`, `9bf20c1`, `c9332f1`):** All per-bot rule/think callbacks (`BaseGetItem`, `BaseOrgCtrl`, `FindItem_Think`, `Fighting_Control`, `Fighting`, `FightingEvas`, `FightingPros`, `FightingDuel`, `TakeItem`) are parsed from `Data/Scripts/*.map` into `BotIdealProfile` (`*_proc` fields).
- **Item & combat rule scoring (`ed82bda`, `7d8785d`, `469c389`, `c915820`, `b1fda5a`, `d9e5aea`, `c0ffca2`, `c7893ec`, `9bf20c1`, `c9332f1`, `d3cc179`, `9ae7a81`, `7eca90d`):**
  - All 5 personas (`Baster`, `Mario`, `LR300`, `Ron`, `Gregor`) + `Generic` ported for `BaseGetItem`, `BaseOrgCtrl`, `FindItem_Think`, `Fighting_Control`, `Fighting` (cat 6 items + cat 1 enemies + `EvaluateEnemyThreatPower` `0x100c11e0`), `FightingEvas`, `FightingPros`, `FightingDuel`, and `TakeItem`.
  - Fixed `PickupKind::Armor` (`0x24 → 0x1d`), missing-model fallback (`b"soldier"` in `2877104`), and `LR300` `R_TakeItem` 2x competing-item double-count (`7eca90d`, eliminating 267-flip 30 Hz ping-ponging on `Cross` and cutting `scf` `261 → 34`).
- **Airborne `R_*_BaseOrgCtrl` suppression (`f2c2947`, `ab42a82`):**
  - `CheckBotStuckAndJump` (`0x100e2820`) writes `CIdealWorld::dwMotion_flags` bit 3 from `IsBotAirborneOrFalling` (`0x100da6c0`).
  - Ported `-20000.0` category-6 item suppression (all 5 non-`Generic` personas) and `Baster`'s `-10000.0` combat/movement suppression (`0x1007a100`).
- **CTF & Domination parity (`d9269c7`, `44dc7c5`, `7603024`, `4796640`, `77025dc`, `9fd6c13`):**
  - `CTF_OB_Carrier` enemy flag override over unarmed weapon detour (`0x10094650`); removed unreachable `bot.stuck_time > 1.5` from `BaseDefender` (`ab42a82`).
  - Fixed `compare-ai.py` `sv_GameType` `"Domination"` (`0x1004f040`), `DOM_R_CHECK_POINT` (`0x1009be30`) item suppression, `DOM_FREE_WALKER_Think` (`0x100995b0`) `-1000.0` recent-point penalty & reachable-only `wp_bonus`, and `DOM_OB_Check_Point` `NO_TRACE` abort with `nav_handled` fallthrough into routed `OB_Walk` (`tmm_dom` `LR300` `723.6u → 654.2u`).
- **Movement, turn rate, tracing, and stuck recovery (`9873f8a`, `dce4ae4`, `e18a253`, `24a38a7`, `5c86dfd`, `8219ba1`):**
  - Full 240/240 10 Hz `AI_TRACE` coverage including active combat evasion (`OB_Fighting`).
  - OG non-combat yaw turn rate clamp `((s + 2.0)^2 * 0.5 + 8.0)` deg/tick (`UpdateBotMovementAndAimControls` `0x100ce580`).
  - `moved_toward_wp` progress + `dt * 0.5` `stuck_time` decay (`dce4ae4`), same-floor `|dz| <= 96u` check on empty nav path (`24a38a7`, fixes `leonova bot=2` 19.7s freeze), and `d_xy <= 20u` overhead/underhead waypoint unstuck nudge in both CTF/pickup and DOM branches (`5c86dfd`, `8219ba1`, fixes `dl` 2v2 `Paul` oscillation).

- **BaseDefender, rule scorers, weapon fire checks, megahealth & `PONR` nav fixes (`59250e4`, `e539228`, `caf198e`, `5e15475`, `1c1a102`):**
  - `CTF_R_BaseDefender` (`0x10096c60`): `-1200.0` main-objective penalty (`base_defender_is_main`), allowing `OB_FindItem` to preempt for nearby weapons; `800u` flag-chase guard (`0x10095130`); `FindItem_CheckChild` (`0x100b85c0`) `0.2s` re-think when canceling `OB_TakeItem`.
  - `FindBotPathToTargetList` (`0x100dbe50`): top-4 10-hop BFS fallback start nodes tried deterministically (forward then reverse) when primary DFS fails or detours `> 20` hops.
  - Wired `ctf_base_defender_enemy_score_delta`, `ctf_carrier_defender_enemy_score_delta` (`0x10097280`), `dom_other_attacker_score_delta` (`0x1009c080`), and `r_landing_score_delta` (`0x100c3370`, falling `vel.z < -100`).
  - `HYPERBLASTER_Fire_Check_1/2` (`0x100b1370`/`0x100b1b40`) & `RLAUNCHER_Fire_Check_2/3` (`0x100b3840`/`0x100b40c0`): lead-LOS fallback (full lead → midpoint → direct), rocket target-move wall clamp, ladder & `120u` self-splash safety gate.
  - Fixed committed-item keep-alive in `find_best_item` to use the bot's own `base_get_item_proc.evaluate_item_goal` instead of generic `evaluate_bot_item_goal_score` (fixes Megahealth ping-pong on `Refinery`, `Summoning`, `enter`, `leonova`).
  - Preserved active `OB_Walk` path when a higher-level CTF/DOM target returns `NO_TRACE` (fixes all 3 `PONR` 30 Hz path-thrashing freezes).

### Closed / Verified Non-Bugs (Do Not Re-Investigate)
- **`af` CTF `t=1.30s` `weapon_rocketlauncher` vs. flag:** 1-tick startup artifact; OG frame `00004.0` (`t=1.40s`) spawns `CTF_OB_Commander` and switches both bots to enemy flags immediately.
- **2v2 CTF role swap on `af`, `dl`, `Guards`:** `ShineNative` (`ctf.rs::assign_role_with_ratios`) cleanly matches `g_aCtfRolePriorityTable` `[0, 1, 2, 4]`. OG flips roles strictly due to a transient dual-commander race in `t=1.30s..1.90s`.
- **`Requiem` TDM `weapon_railgun` vs. `weapon_hyperblaster` & `Cross` `t=1.30s` `ammo_grenades`:** NOT caused by the Elektra/railgun bugfix; caused by OG's lazy initial `C_Nearst_Items` scan leaving unscored items at `fP=-1.0` (`R_BaseGetItem d: 0.0`).
- **`tmm_dom` `#336` DOM point `(-200, 560, -64)` `NO_TRACE`:** Verified in `tmm_dom_rmp.map` (1,430 refpoints) — `#336` sits in a 7-node disconnected island (`#336,#335,#340,#427,#430,#332,#424`) with zero `referenceneis`/`mgm`/`tele`/`jump` edges to the 739-node main component. OG also aborts it with `result = 1 (NO_TRACE)` at frame `00006.0`.
- **`enter` DM `weapon_grenadelauncher` touch height:** Closed as false alarm (`5bca136`).

### Ghidra `/ShineEng.dll` State (Saved & Clean)
- **162 newly created functions** saved in `/ShineEng.dll`:
  - 115 created / 138 named `AICallback_<name>` from the 152-entry `.data` table (`0x1017d280..0x1017d9a0`).
  - 25 `.data`/`.rdata` pointer targets + 16 `E8 CALL` targets.
  - Waypoint commands registered at `0x10144d4c..0x10144db5`: `BuildAllWaypointMaps` (`0x10141e70`), `CmdWriteWaypointMap` (`0x10141b40`), `CmdLoadWaypointMap` (`0x10141fe0`), `CmdSaveWaypointMap` (`0x10142130`), `CmdLinkSpecialEntitiesToWaypoints` (`0x101423f0`), `CmdClearAllWaypointNodeLinks` (`0x10142420`).
  - Bot commands: `SpawnBotFromConsoleCommand` (`bot`, `0x101424a0`), `SpawnBornBotFromConsoleCommand` (`bornbot`, `0x10142f50`), `RemoveBotFromConsoleCommand` (`0x10143a90`), `DumpBotStateFromConsoleCommand` (`0x10143d80`).
- **Globals:** `g_sBotWaypointGraph` (`CReferenceMap` at `0x1032c870`), including `nTrajectorySamples` (`0x1032c97c`) and `flMapLoadTime` (`0x10331990`); `g_nCtf_base_defender_check_line` (`0x10341a38`), `g_szSv_game_task` (`0x10173854`), `g_nSv_default_task_index` (`0x10173878`).
- **Key plate/pre/eol comments added:** `GameRulesSelectGameTypeAndTask` (`0x1004f040`), `AICallback_R_*_TakeItem`, `AICallback_R_Lr300_BaseOrgCtrl` (`0x1008c500`), `AICallback_R_Fighting` (`0x100c2d4e`), `UpdateBotMovementAndAimControls` (`0x100ce580`), `IsBotAirborneOrFalling` (`0x100da6c0`), `CheckBotStuckAndJump` (`0x100e2820`), `g_nUseReachableTargetListSearch` (`0x1017d250`, verified `0`).

### Latest Verified Baselines & Test Status (`--duration 12.0 --rng const:16383`, 9/9 0 errors, overall `mean_dPos = 705.0u`)
- `enter` DM (`Baster`, `LR300`): `Baster mean_dPos=313.6u`, `LR300 mean_dPos=195.8u`.
- `Cross` DM (`Baster`, `LR300`): `Baster mean_dPos=152.2u` (`postDiv=10.7s`!), `LR300 mean_dPos=717.3u`.
- `Requiem` TDM: `Samples 239/240`, `Baster mean_dPos=336.3u`, `LR300 mean_dPos=634.2u`.
- `Orcstone` DM: `Samples 239/240`, `Baster mean_dPos=379.0u`, `LR300 mean_dPos=831.4u`.
- `af` CTF: `Samples 239/198`, `Baster mean_dPos=599.1u`, `LR300 mean_dPos=764.8u`.
- `dl` 2v2 CTF (`KC`/`LR300` vs `Ron`/`Paul`): `Samples 477/480`, `KC=1392.0u`, `LR300=582.6u`, `Ron=1134.8u`, `Paul=1526.5u`.
- `Guards` 2v2 CTF (`KC`/`LR300` vs `Ron`/`Paul`): `Samples 477/480`, `KC=835.1u`, `LR300=711.2u`, `Ron=890.2u`, `Paul=922.9u`.
- `dem_dom` DOM: `Samples 239/240`, `Baster mean_dPos=353.9u`, `LR300 mean_dPos=427.1u`.
- `tmm_dom` DOM: `Samples 239/240`, `Baster mean_dPos=841.1u`, `LR300 mean_dPos=968.3u`.
- **Tests:** At `4946fd6`, `cargo test --lib` ran **694/695 passed, 1 failed** (`ctf_base_defender_on_af_does_not_oscillate_for_30s` regressed after `5e15475` with `BaseDefender oscillated 4 times over 30s`, traced in `/tmp/bd-osc4.txt`). `cargo test --test native_launch` was not yet run at `4946fd6`. (At `caf198e` before `5e15475`, all 695/695 lib tests passed.)
- **Unrelated local file:** `src/win32_bridge/deterministic.rs` has local uncommitted edits from another session — never `git add -A` or revert it.
- **Known failing ignored soak test:**
  - `all_maps_bots_do_not_freeze_or_oscillate` (ignored): **4 issues** (down from 19 → 14 → 11 → 10 → 6 → **4**):
    - `blade (TDM) bot=4 (LR300_2/Gregor)` (29 flips)
    - `dem_dom (DOM) bot=2 (Baster/Baster)` (23 flips)
    - `konst (TDM) bot=4 (LR300_2/Gregor)` (7.4s freeze, `stuck=0.00`)
    - `scf (CTF) bot=1 (LR300/LR300)` (22 flips `Armor <-> blue_flag`)

---

## 5. Open Priorities (Work Top-Down)

### Priority 1 (READY TO APPLY): Fix `ctf_base_defender_on_af_does_not_oscillate_for_30s` via OG CTF role persistence across death/respawn (`src/engine/ctf.rs`)
- **Verified root cause (`/tmp/bd-osc4.txt` + Ghidra `/ShineEng.dll`):**
  - Commit `5e15475` fixed `find_best_item` committed-item keep-alive to use `base_get_item_proc.evaluate_item_goal` instead of generic `evaluate_bot_item_goal_score` (which returned `0.0` for `item_armor_body` `0x1d` at `sim_bots.rs:347`). That let `LR300` legitimately pick up armor + railgun, shifting timing so all 4 Y-reversals in `ctf_base_defender_on_af_does_not_oscillate_for_30s` exposed a separate OG parity bug in `src/engine/ctf.rs`.
  - In `/tmp/bd-osc4.txt`, every reversal happened when teammate `KC` (`Carrier`) died in the acid pit (3 times in 30s): `src/engine/ctf.rs:281-293` filters `free_actors` with `.filter(|a| a.alive && a.team == actor.team)`, which drops `KC` while dead, shrinks `free_actors.len()` to `1`, overwrites `LR300` from `BaseDefender` -> `Carrier` (sprinting toward Red Base), and flips `LR300` back to `BaseDefender` 2s later when `KC` respawns.
  - **Ghidra proof:** OG does NOT remove dead teammates waiting to respawn from the CTF role pool:
    - `FindNearestTeamItemEntity` (`0x10092b10`): includes all connected same-team bots (`nRemoved_or_invalid == 0 && nEntity_type == 0x29`) and non-observer human clients (`(dwFlags & FL_OBSERVER) == 0`) with **no `health > 0` / `alive` check**.
    - `AICallback_C_EnemyState_Think` (`0x100a50e0`): keeps `nKey_id != 0` valid while `nRemoved_or_invalid == 0` and `nUnique_id` matches.
    - `ValidateIdealXDataEntitySlot` (`0x100c6bb0`): preserves `CTF_TeamInfo` role slots across death/respawn.
- **Exact fix to apply next session:**
  1. In `src/engine/ctf.rs::CtfMatch::assign_role_with_ratios` (lines 281–293), change `.filter(|a| a.alive && a.team == actor.team)` to `.filter(|a| a.team == actor.team)` so dead teammates keep their team slot and sticky `team_roles` entry.
  2. In the `FlagState::Dropped` fast-path right below, match the first *alive* free actor (`free_actors.iter().find(|a| a.alive).is_some_and(|a| a.id == actor.id)`).
  3. Add a unit test in `src/engine/ctf.rs` (`ctf_roles_remain_sticky_while_teammate_respawns`) verifying `b2` stays `BaseDefender` while `b1` (`Carrier`) temporarily has `alive = false`.
  4. Verify with `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`, `cargo test --test native_launch`, `cargo build --release --bin ShineNative`, `python3 scripts/ai-benchmark.py --diff-baseline /tmp/ai-base-m2.json`, and `all_maps_bots_do_not_freeze_or_oscillate -- --ignored`.
- **Verified non-bug (do NOT change):** `evaluate_bot_item_goal_lr300` (`src/engine/bot_logic.rs:1237-1238`) armor precedence `(s.armor < 10 && ow[5]) || a[5] > 0` and `(s.armor < 200 && ow[5]) || a[5] > 0` is **exact OG behavior** confirmed in `.cache/ghidra/ShineEng/10085450.c` lines 315–322 (and Ron `1008ab50.c` lines 295–298).
- **Also noted:** `sim_bots.rs:347` (`evaluate_bot_item_goal_score`, generic `0x100c0d20` fallback) matches `0x1f | 0x20 | 0x21 | 0x24`, matching `.cache/ghidra/ShineEng/100c0d20.c` lines 173–178 (all 5 named personas now use `base_get_item_proc.evaluate_item_goal`).

### Priority 2: `af` CTF pathfinding route divergence (`SearchWaypointPathRecursive` `0x100d1f10` & `FindBotPathToTargetList` `0x100dbe50`)
- `LR300`: OG takes a **52-hop** north/ramp route (`#569 -> #563 -> #525 -> #488 -> #487 -> #462`), while `ShineNative` goes south (`54` hops).
- `Baster`: OG takes a **49-hop** north route; `ShineNative` goes east (`52` hops).
- **Ghidra finding (`0x100dbe50`):** `FindBotPathToTargetList` picks the start refpoint using a 10-hop reverse BFS from the goal node + `(15 - hops) * 40` bonus + `ScanNearbyNavigationTargets` + `CheckWaypointLineOfSightToPoint` + neighbor/cluster weights. (Top-4 10-hop BFS fallback start-node selection was added in `59250e4`/`e539228`. Note: a simplified Euclidean-only Python prototype without `ScanNearbyNavigationTargets` + LOS shifted `LR300` off `#569` to `#574`, so any port must preserve LOS/proximity weighting.)
- Also note `SearchWaypointPathRecursive` (`0x100d1f10`) has a 1-step lateral tie-break branch (`node.hops == curr.hops && nUnk6 < 1`); a naive `lateral_run < 1` branch was tried and reverted in `e539228` (it broke `tmm_ctf #974->#1269` by burning 8,193 expansions and mutating shared `pred`).

### Priority 3: Drive down remaining 4 `all_maps_bots_do_not_freeze_or_oscillate` issues
- Remaining 4 issues (down from 11): `blade bot=4` (29 flips), `dem_dom bot=2` (23 flips), `konst bot=4` (7.4s freeze), `scf bot=1` (22 flips `Armor <-> blue_flag`).

### Priority 4: Combat, skill scaling (`s=9`), Assault (`ASS_*`), and 3v3 CTF
- Test `Cross` at `s=9` and `mining` 2v2/3v3 CTF.
- Test `--no-pin-spawns` on `af` CTF and `dem_dom` DOM.
- Inspect `AICallback_ASS_*` (`0x1009cf00..0x1009fc90`) if Assault bot parity is needed.

### Priority 5: Ghidra RE cleanup (`/ShineEng.dll`)
- Check remaining physics/movement globals (e.g. `0x10191764` in `UpdateBotMovementAndAimControls` / `PlayerWalkMoveCandidate`).

---

## 6. Useful Extra Diagnostics

- **Full OG AI error/output logs:** Temporarily add `ai_write_bot_output 1` or `ai_write_bot_errors 1` to `cmds` in `scripts/compare-ai.py::run_og` to capture `Data/Cache/<BotName><Id>.out` and `.err` (including `BTrace` path logs).
- **Full `CIdealWorld` snapshot:** Inject `ai_botsdump` via `SHINE_STARTUP_CMDS` or `src/win32_bridge/deterministic.rs` to write `Data/Cache/<BotName><Id>.aidump`.
- **Non-constant deterministic RNG (`lcg:1`):**
  ```sh
  python3 scripts/compare-ai.py --map af --mode ctf --rng lcg:1 --duration 20.0
  ```
  Use `const:16383` for tick-by-tick diffing and `lcg:<seed>` for realistic statistical behavior checks.

---

## 7. Final Verification & Commit Checklist

Run from `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust`:

```sh
# One-command fast check (unit tests + ShineNative build + cached multi-map benchmark):
./scripts/verify-ai.sh

# Full check (+ Windows cross-builds + release all-maps soak sweep):
./scripts/verify-ai.sh --full
./scripts/build-web.sh   # if you touched shared src/engine/ or src/frontend/map_view/ code
```

- Commit each verified fix with a clear message citing the `ShineEng.dll` function/address and before/after metrics.
- Save Ghidra programs (`save_all_programs`) after any RE annotations.
- Keep [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md) and [docs/AI-PARITY-DIFF-HANDOFF.md](AI-PARITY-DIFF-HANDOFF.md) up to date before ending a session.
