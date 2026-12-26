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
   - Default pathfinding MUST remain `NavPathMode::OgFastTrace` (`SHINE_AI_PATHING=og`, matching `SearchReachableWaypointGraph` `0x1010d5e0` with `ai_fasttrace = 1` and `ai_besttrace = 1`; `OgRecursive` is behind `recursive`, `ReverseDijkstra` behind `dijkstra`). Do NOT switch the default to `ReverseDijkstra`.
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

## 4. Current State (`HEAD = 11fed3c`)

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
- **CTF role persistence & soak/oscillation fixes (`6f0b403`, `903164f`, `c045353`, `a3471da`, `11fed3c`):**
  - `src/engine/ctf.rs::CtfMatch::assign_role_with_ratios` (`6f0b403`): kept dead teammates in the CTF role pool matching `FindNearestTeamItemEntity` (`0x10092b10`), and picked the first *alive* free teammate for dropped-flag `FlagReturn`; added `ctf_roles_remain_sticky_while_teammate_respawns`.
  - `CTF_BaseDefender_Return` (`903164f`): re-evaluate `OB_FindItem` with `base_def_is_main = true` (`-1200.0`) before canceling `active_pickup_target`, eliminating the blind `0.2s` turnaround every `2.0s` (fixes `scf` `22 → 0` flips and restores both `af` `BaseDefender` tests; benchmark `705.0u → 703.8u`).
  - `OB_FightingPros` (`c045353`, `11fed3c`): cached `fighting_pros_target` on `BotActor` for `1.0s` (`Some((Option<[f32; 3]>, f32))`) to stop Voronoi-midpoint oscillation (`konst` `7.4s` freeze → gone; benchmark `703.8u → 702.8u`) and latched arrival (`Some((None, rem))`) to stop `24u` arrival-ring oscillation (`leonova bot=1` `6.1s` freeze → gone).
  - `DOM_OB_OWNER_DEFENDER` (`a3471da`, `11fed3c`): skipped `dom_preempts_take_item` while escorting (`DOM_R_OWNER_DEFENDER` `0x1009bee0` only applies `-800.0`, fixing `dem_dom` `23 → 0` flips), and added `300u` engage / `180u` release hysteresis (`keep_escort`, fixing `tmm_dom bot=2`).
  - `advance_nav_path_cursor` (`11fed3c`): on non-lift jump-pad/teleporter edges (`edge_xy > 400u || edge_dz > 160u`), require reaching the launch node (`d_xy <= 16u && |dz| < 32u`) or crossing halfway to the landing node before advancing (fixing `blade` `#460 → #505` `30 → 0` flips).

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
- **Globals:** `g_sBotWaypointGraph` (`CReferenceMap` at `0x1032c870`), including `nTrajectorySamples` (`0x1032c97c`) and `flMapLoadTime` (`0x10331990`); `g_nCtf_base_defender_check_line` (`0x10341a38`), `g_cvar_sv_RuleTask.string_value` (`0x10173854`), `g_cvar_sv_RuleTaskNum.integer_value` (`0x10173878`).
- **Key plate/pre/eol comments added:** `GameRulesSelectGameTypeAndTask` (`0x1004f040`), `AICallback_R_*_TakeItem`, `AICallback_R_Lr300_BaseOrgCtrl` (`0x1008c500`), `AICallback_R_Fighting` (`0x100c2d4e`), `UpdateBotMovementAndAimControls` (`0x100ce580`), `IsBotAirborneOrFalling` (`0x100da6c0`), `CheckBotStuckAndJump` (`0x100e2820`), `g_cvar_ai_fasttrace` (`0x1017d240`, default string `"1"`; `0x1017d250` on disk is only the uninitialized runtime `integer_value` slot before `ConsoleVariableRegister`), `g_cvar_w_sonic_shot_size.numeric_value` (was `g_flW_sonic_shot_size`, `0x10190774`, default `"20"`, 23 read xrefs), plus plate comments on physics/movement/AI cvars (`pl_AirAccelerate`, `pl_maxairspeed`, `pl_jump_speed`, `sv_gravity`, `w_missile_damage`, `w_missile_size`), `g_nAiAccuracyCorrect` (`0x1017d0e8`), `g_nBotControlsDebugLine` (`0x10346ebc`), `g_flPlayerHullMinX..MaxZ` (`0x10191820..0x10191834`), and `g_nBotHullRadius`/`g_nBotHullMinZ` (`0x1034839c`, `0x103483a0`).

### Latest Verified Baselines & Test Status (`--duration 12.0 --rng const:16383`, 9/9 0 errors, overall `mean_dPos = 740.5u`, previous baseline `708.1u`)
- **`DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`) Scoring & Cadence Parity (latest):**
  - `src/engine/bot_logic.rs`: updated `dom_attack_enemy_points_score` to match `0x1009b150:151-245` exactly — visible-waypoint branch overwrites base score with `(64 - hops) * 180` + teammate spread (`+250` / `-200 * n`) + recent ring (`-350`); non-visible branch starts at `1000`, applies `-1000` for last-failed point (`DOM_OB_Main` slot 6), `hurt_damage > 10` override (`-dmg * 800`), `+1000` if enemy owns more points, `+500` if neutral, `+2 * dist3` (`<= 1024u`), and `+5800` (`<= 260u`). Unit-tested against OG `tmm_dom` `LR300*.log` frame `00007.0` (`3314.9` and `2500.0`).
  - `src/frontend/map_view/types.rs`, `sim.rs`, `sim_bots.rs`: added `dom_last_failed_point: Option<(usize, [f32; 3])>` (set on `NO_TRACE`, skipped within `96u` if another unowned point exists, cleared on respawn/capture), dispatched `dom_attack_enemy_points_score` inside DOM vs `OB_FindItem` arbitration, and used exact OG think cadences (`1.0s` / `<= 3.0` for `DOM_ATTACK_ENEMY_POINTS_Think`, `1.5s` / `<= 2.5` for `DOM_FREE_WALKER_Think`).
  - Benchmark delta vs `708.1u`: `tmm_dom Baster` improved `886.4u → 817.5u` (`LR300` `1606.1u → 1609.7u`), while `dem_dom` shifted `Baster 458.4u → 993.8u` (after capturing `(1056,160,-592)` at `t=2.55s`, the `1.0s` preemption aborted `weapon_grenadelauncher` mid-drop at `t=3.60s` toward `(-1056,160,-592)`) and `LR300 177.5u → 421.3u` (after falling off the ladder at `t=6.70s`, `dom_last_failed_point` redirected to `(-1056,160,-592)` at `t=6.90s`). Overall `mean_dPos = 740.5u` (`+32.4u`).
  - Verified: `tmm_dom,dem_dom` release soak (`1/1` passed), `native_launch` (`3/3`), `test-compare-projectiles.py`, all `592 + 6` projectile physics regressions, Linux and Windows (`x86_64-pc-windows-gnu`) release builds; `cargo test -p shine-launcher --lib` ran `754 passed; 2 failed; 11 ignored` (pre-existing `airborne_acceleration_and_gravity_are_applied_to_player` plus external `custom_maps_archive_loads_isolated_layers_and_overrides` expecting 28 custom maps vs 29 on disk).
- **OG DM/Team Spawn Selection Parity (latest):**
  - `src/frontend/map_view/mod.rs` & `loader.rs`: added raw entity-order `og_dm_spawns` (`SelectFallbackPlayerSpawnPoint` `0x10114790` priority chain, `z + 1.0`, no floor snapping) and `og_team_spawns`.
  - `src/frontend/map_view/types.rs`: added `lcg_rand_i32` (backed by `msvc_lcg_next_i32` with zero float round-trip) honoring `SHINE_AI_DETERMINISTIC` and `ScopedDeterministicRng`.
  - `src/frontend/map_view/sim.rs`: added `spawn_bots_og_rules` / `spawn_bots_og_rules_with_layers` matching `CheckSpawnPointOccupied` (`0x10114600`, `[-15,-15,0]..[15,15,64]`), `CtfSelectTeamSpawnPoint` (`0x10006a80`, first never-used else least-recently-used unoccupied), and the exact 2-pass DM sequence (`SpawnBotFromConsoleCommand` `0x101424a0:721` → `RespawnClientEntity` `0x10117a80` excluding Pass 1 self-occupancy).
  - Wired into `src/frontend/map_view/projectile_target.rs` (eliminating the `~1210u` `bot-sonic` `frame == 1` spawn snap: `first_difference` dropped to `7.14u / 4.35u / 3.95u`) and `src/bin/shine_native.rs` when `--pin-spawns` is not supplied (`--no-pin-spawns` on `enter dm` and `Cross dm` now matches OG initial spawns: `25.3u` at `t=1.30s` on `enter`, `69.4u` at `t=1.50s` / `7.9u` at `t=4.00s` on `Cross`).
  - Verified: `og_dm_spawn_selection_on_enter_matches_shineeng`, `og_ctf_team_spawn_selection_uses_first_unused_order`, full `cargo test -p shine-launcher --lib` (`755 passed; 1 pre-existing failed`, `11 ignored`), `native_launch` (`3/3`), `test-compare-projectiles.py`, all `592 + 6` projectile physics regressions, `ai-benchmark.py` (`9/9`, `708.1u`), Linux and Windows (`x86_64-pc-windows-gnu`) release builds.
- **PRNG & Pathfinding Parity Update (latest):**
  - `src/frontend/map_view/types.rs`: added `DeterministicRngMode::{Off, Const(f32), MsvcLcg}` with exact MSVC LCG (`state * 214013 + 2531011`, matching `src/win32_bridge/deterministic.rs`), `SHINE_AI_DETERMINISTIC=const[:N]|lcg[:seed]`, and thread-local `ScopedDeterministicRng`.
  - `scripts/compare-ai.py` & `scripts/ai-benchmark.py`: fixed `SHINE_AI_DETERMINISTIC` to pass through `lcg:...` instead of coercing to `const:16383`, and updated `--pathing` choices to `og` (default `OgFastTrace`), `fasttrace`, `recursive`, `dijkstra`.
  - `src/frontend/map_view/sim.rs`: added OG `FindBotPathToTargetList` (`0x100dbe50:202-218`) `env_point_count` & `!has_breakaway` radius terms to `select_og_fallback_start_nodes`; added `depth_of` reconstruction (`ReconstructWaypointPathDescriptors` `10108610.c`) and the `100d1f10.c:125-145` teleporter one-way guard to `compute_og_recursive_path_steps`. Kept `require_in_bfs = true` on `best_path.len() > 20` fallback because the pure-graph helper lacks OG's `CheckWaypointLineOfSightToPoint` filter (verified 3/3 passes on `ctf_base_defender_on_af_does_not_oscillate_for_30s`).
  - `src/frontend/map_view/sim_bots.rs`: applied `polish_nav_path_nodes` to `OB_Walk` path creation to match main/DOM path builders.
  - Benchmark (`9/9`, 0 errors, 22 bot-tracks, overall `mean_dPos = 708.1u`): `af_ctf` (`Baster=303.4u`, `LR300=764.4u`, `postDiv=none` for both), `Guards_ctf_2v2` (`KC=722.0u`, `LR300=662.4u`, `Ron=314.3u`, `Paul=212.5u`), `dem_dom` (`Baster=458.4u`, `LR300=177.5u`), `enter_dm` (`Baster=915.0u`, `LR300=317.9u`), `Cross_dm` (`Baster=310.3u`, `LR300=641.1u`), `Requiem_tdm` (`Baster=342.0u`, `LR300=576.2u`), `Orcstone_dm` (`Baster=306.5u`, `LR300=770.3u`), `dl_ctf_2v2` (`KC=1646.4u`, `LR300=621.2u`, `Ron=1424.0u`, `Paul=1599.7u`), `tmm_dom` (`Baster=886.4u`, `LR300=1606.1u`).
  - Verified: `cargo test -p shine-launcher --lib` (`753 passed; 1 pre-existing failed` `airborne_acceleration_and_gravity_are_applied_to_player`, `11 ignored`), `native_launch` (`3/3`), `test-compare-projectiles.py`, all `592 + 6` projectile physics regressions, `--rng lcg:1` smoke test (`enter dm`), Linux and Windows (`x86_64-pc-windows-gnu`) release builds.
- `enter` DM (`Baster`, `LR300`): `Baster mean_dPos=309.8u`, `LR300 mean_dPos=195.8u`.
- `Cross` DM (`Baster`, `LR300`): `Baster mean_dPos=152.2u` (`postDiv=10.7s`!), `LR300 mean_dPos=717.2u`.
- `Requiem` TDM: `Samples 239/240`, `Baster mean_dPos=354.8u`, `LR300 mean_dPos=628.9u`.
- `Orcstone` DM: `Samples 239/240`, `Baster mean_dPos=329.5u`, `LR300 mean_dPos=867.8u`.
- `af` CTF: `Samples 239/198`, `Baster mean_dPos=599.1u`, `LR300 mean_dPos=764.8u`.
- `dl` 2v2 CTF (`KC`/`LR300` vs `Ron`/`Paul`): `Samples 477/480`, `KC=1392.2u`, `LR300=582.6u`, `Ron=1134.8u`, `Paul=1500.2u`.
- `Guards` 2v2 CTF (`KC`/`LR300` vs `Ron`/`Paul`): `Samples 477/480`, `KC=835.1u`, `LR300=711.2u`, `Ron=890.2u`, `Paul=953.4u`.
- `dem_dom` DOM: `Samples 239/240`, `Baster mean_dPos=353.9u`, `LR300 mean_dPos=427.1u`.
- `tmm_dom` DOM: `Samples 239/240`, `Baster mean_dPos=841.1u`, `LR300 mean_dPos=968.3u`.
- **Tests:** Both `ctf_base_defender_on_af_does_not_get_stuck_at_ledge` and `ctf_base_defender_on_af_does_not_oscillate_for_30s` pass (`--release` verified at `903164f`). Note: at `11fed3c`, a parallel session was mid-refactor on bump-normal maps (`loader.rs`/`types.rs`), so full `cargo test --lib` and `native_launch` need a re-run once that refactor lands.
- **Known failing ignored soak test:**
  - `all_maps_bots_do_not_freeze_or_oscillate` (ignored): **2 issues** (down from 19 → 14 → 11 → 10 → 6 → 4 → **2** — all 4 prior failures `blade`, `dem_dom`, `konst`, `scf` plus `tmm_dom` and `leonova bot=1` are resolved):
    - `leonova (TDM) bot=2 (Baster/Baster)` (33 flips `(-196,-367,-1618) <-> (-194,-491,-1586)`)
    - `leonova (TDM) bot=3 (Cat2/Mario)` (21 flips `(-1883,801,-1331) <-> (-1882,1128,-1330)`)

---

## 5. Open Priorities (Work Top-Down)

### Priority 1: `af` CTF pathfinding route divergence (`SearchWaypointPathRecursive` `0x100d1f10` & `FindBotPathToTargetList` `0x100dbe50`)
- `LR300`: OG takes a **52-hop** north/ramp route (`#569 -> #563 -> #525 -> #488 -> #487 -> #461 -> #462 -> #500 -> #541 -> #548 -> #549`), while `ShineNative` goes south (`54` hops).
- `Baster`: OG takes a **49-hop** north route (`#52 -> #54 -> #55 -> #57 -> #56 -> #38 -> #13 -> #37 -> #12 -> #40 -> #41 -> #44`); `ShineNative` goes east (`52` hops).
- **Verified static evidence (`Bin/ShineEng.dll` + Ghidra):**
  - Exact x86 bytes at `0x100d1f10` confirm `0x10156390 = 0.5` (double) and `16383 * 3.051851e-5 = 0.499985 < 0.5`, so `rev=False` is 100% authentic for `const:16383`.
  - **Corrected:** `g_cvar_ai_fasttrace` (`0x1017d240`) and `g_cvar_ai_besttrace` (`0x10186128`) BOTH register with default string `"1"` in PE `.data`; `0x1017d250 == 0` on disk was only the uninitialized runtime `integer_value` slot before `ConsoleVariableRegister`.
  - `0x10109f90` keeps `apNeighbors` in raw `referenceneis` order (no sorting on load).
  - Exact Python replica of `100d1f10.c` (`rev=False`, `lat=False`) matches **both** OG hop counts (`Baster`: `49`, `LR300`: `52`), yet diverges on early prefix (`[52,54,28,26,...]` vs `[52,54,55,57,...]`; `[569,532,526,563,...]` vs `[569,563,525,488,...]`). Interestingly, sorting neighbors by `dist_desc` matched `9/16` of `LR300` (`[569,563,525,488,487,461,462,500,541]`), while not matching `Baster`. Check `ReconstructWaypointPathDescriptors` (`0x10108610`), `pred` overwrites, and `t=1.40 -> 1.50` (`nav=0/26 -> 0/52` on `LR300`, `RL #246` is 19 BFS hops away).
- **Also found in `src/frontend/map_view/sim.rs:1429`:** `compute_og_recursive_path_steps` passes `require_in_bfs = true` for `best_path.len() > 20` fallback candidates, whereas `FindBotPathToTargetList` (`0x100dbe50`) only uses the 10-hop BFS for a score bonus (`(15 - hops) * 40`), not exclusion. On `af` (`(-1872,-209.7,231.9) -> #78 (-1486.1,7.6,286.0)`), `#22`, `#53`, `#21`, `#51` are 11–12 hops from `#78` (just outside the 10-hop BFS) and get discarded.
- **Note on `af` 4u step-down airborne suppression:** In `sim.rs:3233`, `step_slide_candidate` probes only `z - 0.25` with no step-down snap, so stepping down a 4u lip sets `!bot.on_ground` (`vel.z = -53.3`) and triggers `-20000.0` airborne item penalty for ~2 ticks.

### Priority 2: Drive down remaining 2 `all_maps_bots_do_not_freeze_or_oscillate` issues
- `leonova (TDM) bot=2 (Baster/Baster)` (33 flips `(-196,-367,-1618) <-> (-194,-491,-1586)`)
- `leonova (TDM) bot=3 (Cat2/Mario)` (21 flips `(-1883,801,-1331) <-> (-1882,1128,-1330)`)
- Both surfaced only after `leonova bot=1` freeze was fixed (and did not reproduce under `--ai-trace --dt 0.033333`, only under exact `dt = 1.0/30.0` in the soak test).

### Priority 3: Combat, skill scaling (`s=9`), Assault (`ASS_*`), and 3v3 CTF
- Test `Cross` at `s=9` and `mining` 2v2/3v3 CTF.
- Test `--no-pin-spawns` on `af` CTF and `dem_dom` DOM.
- Inspect `AICallback_ASS_*` (`0x1009cf00..0x1009fc90`) if Assault bot parity is needed.

### Priority 4: Ghidra RE cleanup (`/ShineEng.dll`) — Done
- Audited and documented remaining physics/movement/AI globals in `UpdateBotMovementAndAimControls` (`0x100ce580`), `PlayerWalkMoveCandidate` (`0x10121200`), `PlayerAccelerateAirVelocity` (`0x10123a90`), `PlayerTryGroundJump` (`0x101204d0`), and `SetPlayerMovementBounds` (`0x101221a0`):
  - Converted `0x10190768` (`g_cvar_w_sonic_shot_size`) to `ShineConsoleVariable` (replacing standalone `g_flW_sonic_shot_size` at `0x10190774`, default `"20"`, 23 read xrefs).
  - Documented `pl_AirAccelerate` (`0x10191758`), `pl_maxairspeed` (`0x10191488`), `pl_jump_speed` (`0x10191460`), `sv_gravity` (`0x10173410`), `w_missile_damage` (`0x10176eb8`), `w_missile_size` (`0x10176f08`), `g_nAiAccuracyCorrect` (`0x1017d0e8`), `g_nBotControlsDebugLine` (`0x10346ebc`), `g_flPlayerHullMinX..MaxZ` (`0x10191820..0x10191834`), and `g_nBotHullRadius`/`g_nBotHullMinZ` (`0x1034839c`, `0x103483a0`).
  - Saved `/ShineEng.dll` and updated stale `DAT_` names in `docs/AI-BEHAVIOR-RE.md`.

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

---

## 8. 322-Callback Audit Complete & Milestone 10 Status

All **322** AI callbacks in `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`) have been audited against `.cache/ghidra/ShineEng/<va>.c` and brought to parity across two phases:

### Commits
- `acbfbc7` — `WIP(ai): implement missing OG AI callbacks (Phase 1) and add handoff doc`
- `73021f9` — `Fix OB_Walk sentence gating, BaseDefender arrival, and lookahead Z-band (Phase 1)`
- `a43ab83` — `Fix OG AI combat, weapon selection, fire-check, and respawn parity bugs (Milestone 7)`
- `d989162` — `Fix OG AI rules, FindItem, TakeItem, medipack, and walk parity bugs (Milestone 8)`
- `04cc052` — `Fix OG AI CTF/DOM/Assault/Deviation and trigger_hurt pathing parity bugs (Milestone 9)`

### Implemented Callbacks Note (Updated)
- **All 43** ambient Easter Egg (`EE_*`, `0x1009fcf0..0x100a4760`) callbacks are **now implemented** in `src/engine/ee_logic.rs` and wired into `sim_bots.rs` (only the **9** trivial OG no-ops at `0x100041f0` remain no-ops).
- **Latest `OB_Walk` `NOT_MAIN` + `S_Walk` cadence + `EE_*` verification (`--duration 12.0 --rng const:16383`):**
  - 11/11 targeted AI & `EE_*` unit/integration tests passed.
  - 8/8 release soak maps (`af,Cross,enter,dem_dom,tmm_dom,blade,konst,scf`) passed with **0 issues**.
  - Default benchmark: **overall `mean_dPos = 532.6u`** (down from `560.0u` / `714.5u`!).
  - `--legacy-og-bugs` benchmark: **overall `mean_dPos = 517.5u`** (down from `526.0u` / `715.4u`!).

### Preserved Intentional OG Bugfixes
- Elektra weapon ID `7` (not `6`), HB/Elektra slots in `evaluate_enemy_threat_power`.
- Shotgun eye-height normalization fix (`0x100b0050`).
- RL skill-0 cooldown fix (`0x100b2da0`).
- Yaw jitter overwrite fix (`0x100d03d0`).
- CTF Pass 2 human-closest `BaseDefender` tie-breaker & single-commander design.
- No 2× double-count on `R_Lr300_TakeItem`.
- Clean match in `check_entity_needs_item_or_ammo`.
- Native weapon-index checks in `OTHER_Deviation_Think`.
- Real `item_dist` in `R_*_FightingPros`/`Duel`.
- `NavPathMode::OgFastTrace` (`SHINE_AI_PATHING=og`, `ai_fasttrace = 1`, `ai_besttrace = 1`) default.

### Milestone 10 Verification (2026-12-26)
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test -p shine-launcher --lib`: **748 passed, 1 failed** (pre-existing unrelated `airborne_acceleration_and_gravity_are_applied_to_player` in `step_player`), **11 ignored**.
- `cargo test -p shine-launcher --test native_launch`: **3 passed, 0 failed**.
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test -p shine-launcher --release --lib ctf_base_defender`: **3 passed, 0 failed** (plus 3/3 debug runs of `ctf_base_defender_on_af_does_not_oscillate_for_30s`).
- `SHINE_SOAK_MAPS=af,Cross,enter,dem_dom,tmm_dom,blade,konst,scf ... all_maps_bots_do_not_freeze_or_oscillate -- --ignored --nocapture`: **1 passed, 0 failed** (`12.38s`).
- Release builds: Linux (`ShineNative`) and Windows (`x86_64-pc-windows-gnu`) both succeeded.

### Legacy OG-Bugs Parity Flag (`--legacy-og-bugs` / `SHINE_AI_LEGACY_OG_BUGS=1`)
For strict OG parity testing against `ShineEng.dll`, normal gameplay keeps all intentional bugfixes enabled, while passing `--legacy-og-bugs` (or `SHINE_AI_LEGACY_OG_BUGS=1`) re-enables the 8 verified OG bugs (see [AI-BEHAVIOR-RE.md §13](AI-BEHAVIOR-RE.md)):
```sh
ShineNative --ai-trace --legacy-og-bugs ...
python3 scripts/compare-ai.py --legacy-og-bugs --map af --mode ctf
python3 scripts/ai-benchmark.py --legacy-og-bugs
./scripts/verify-ai.sh --legacy-og-bugs
```
Verified on the 9-scenario cached benchmark (`--duration 12.0 --rng const:16383`): **overall `mean_dPos = 715.4u`** (vs `714.5u` default; `Orcstone_dm` `LR300`: `770.3u -> 671.1u`, `Cross_dm` `LR300`: `641.1u -> 636.7u`, `Requiem_tdm` `Baster`/`LR300`: `342.0u -> 366.3u` / `576.2u -> 623.3u`).

### Latest Multi-Map Benchmark (`scripts/ai-benchmark.py --build`, `const:16383`, 9/9 0 errors, overall `mean_dPos = 714.5u` vs `705.0u` baseline)
| Scenario | Bot | OG/Nat | mean_dPos | max_dPos | postDiv |
|---|---|---:|---:|---:|---:|
| `enter_dm` | Baster | 239/240 | 915.0u | 1667.3u | 4.6s |
| `enter_dm` | LR300 | 239/240 | 317.9u | 1196.3u | 1.4s |
| `Cross_dm` | Baster | 239/240 | 310.3u | 594.2u | 9.1s |
| `Cross_dm` | LR300 | 239/240 | 641.1u | 1772.7u | 1.4s |
| `Requiem_tdm` | Baster | 239/240 | 342.0u | 664.9u | 1.4s |
| `Requiem_tdm` | LR300 | 239/240 | 576.2u | 1044.7u | 1.4s |
| `Orcstone_dm` | Baster | 239/240 | 306.5u | 506.3u | 1.4s |
| `Orcstone_dm` | LR300 | 239/240 | 770.3u | 1708.7u | 1.4s |
| `af_ctf` | Baster | 239/240 | 303.4u | 714.4u | none |
| `af_ctf` | LR300 | 239/240 | 764.4u | 1377.0u | none |
| `dl_ctf_2v2` | KC | 477/480 | 1646.4u | 2943.0u | 1.6s |
| `dl_ctf_2v2` | LR300 | 477/480 | 621.2u | 1203.8u | 1.4s |
| `dl_ctf_2v2` | Ron | 477/480 | 1424.0u | 3083.5u | 1.6s |
| `dl_ctf_2v2` | Paul | 477/480 | 1601.3u | 3042.1u | 1.4s |
| `Guards_ctf_2v2` | KC | 477/480 | 722.0u | 997.5u | 1.6s |
| `Guards_ctf_2v2` | LR300 | 477/480 | 662.4u | 1506.6u | 1.4s |
| `Guards_ctf_2v2` | Ron | 477/480 | 314.3u | 839.7u | 1.6s |
| `Guards_ctf_2v2` | Paul | 477/480 | 376.3u | 850.6u | 1.4s |
| `dem_dom` | Baster | 239/240 | 458.4u | 834.5u | 1.6s |
| `dem_dom` | LR300 | 239/240 | 177.5u | 463.7u | 6.8s |
| `tmm_dom` | Baster | 239/240 | 862.2u | 1501.2u | 1.7s |
| `tmm_dom` | LR300 | 239/240 | 1606.1u | 3330.4u | 1.4s |
