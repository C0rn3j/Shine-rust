# AI Parity Debugging & Fix Handoff (OG `Shine.exe` vs. `ShineNative`)

This document is a step-by-step playbook for systematically finding, diagnosing, and fixing bot AI discrepancies between the original game (`Bin/ShineEng.dll`, run via our 32-bit Rust `Shine.exe -dedicated` under Wine) and our native Rust reimplementation (`ShineNative`).

Read [AGENTS.md](../AGENTS.md), [docs/AI-DEBUGGING.md](AI-DEBUGGING.md), and [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md) before making any changes.

---

## 1. Hard Rules & Guardrails (Read First)

1. **Fix ONE root cause per iteration, then rebuild, verify, and commit.** Do not bundle speculative edits together. **Never run `git add -A`.** If GPG commit signing fails (`No secret key`), use `git -c commit.gpgsign=false commit`.
2. **Never guess OG behavior.** Every behavioral fix MUST be backed by TWO pieces of evidence:
   - Runtime evidence from OG's `Data/Cache/<BotName><Id>.log` (from `ai_write_bot_log 1; ai_ophistory 1`).
   - Static evidence from Ghidra `/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`) or [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md). Note: `.cache/ghidra/ShineEng` may report `token-mismatch` on `check-cache`; run `python3 scripts/ghidra_mcp.py /ShineEng.dll export-cache` if relying on cached decompiles for recently edited functions.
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
   - OG's `C_ItemState_Think` (`0x100a55b0`) `5.0 + jitter` stale empty-pad cache bug — OG keeps `OB_TakeItem` active after picking up an item until `TAKEITEM_END_ITEMRESPAWN_TOO_FAR` (`> 4.0s`, e.g. `enter_dm Baster` `t=5.60..10.30`). `ShineNative` updates item availability immediately.
5. **Bind procedures from parsed `Data/Scripts/*.map` entities (`BotIdealProfile`).** Never dispatch behavior on script filename or `b.roster.logic`.
6. **Watch out for 30 Hz vs. OG 4.0s-cooldown scoring traps.** In OG, `OB_FindItem` only proposes `S_TakeItem` every `4.0s`, whereas `ShineNative` calls `find_best_item` every 30 Hz physics tick. Never add a positive/duplicated score bonus exclusively to competing items (`p.origin != prev`), or bots will ping-pong at 30 Hz between two close items (see `7eca90d`).
7. **Always rebuild `ShineNative` (`cargo build --release --bin ShineNative`) BEFORE re-running `scripts/compare-ai.py`**, because `scripts/compare-ai.py` executes `./target/release/ShineNative`. Do NOT run `compare-ai.py` concurrently with `cargo build --release --bin Shine --target i686-pc-windows-gnu` (they share `Shine.exe`).
8. **Be careful with `edit_file` in `sim_bots.rs`.** The CTF/pickup, DOM, and `OB_Walk` navigation branches share nearly identical movement/turn/strafe blocks — always include unique surrounding context so an edit never matches multiple branches accidentally.
9. **Persist RE findings to Ghidra.** Whenever you identify a new function, global, struct field, or non-obvious rule behavior in `/ShineEng.dll`, annotate it via `ghidra-htt` (placing new structs in `/ghidra-mcp/`, never `/`) and call `save_all_programs`.
10. **Leave unrelated local / parallel-session files untouched** (do **not** touch, revert, or stage `shinemap/**`, `docs/ShineMap-compiler.md`, `src/renderer/water.rs`, `M docs/TODO.md`, `M progress/ShineEng.csv`, `M progress/ShineEng-globals.csv`, or `?? docs/AI-HANDOFF.md`).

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
| `src/engine/bot_logic.rs` | Waypoint graph parsing (incl. `water_level` / `hasawater` and `static_neighbor_count` / mover links/frames), `VisibleWaypointsCache` 3-phase `CollectWaypointsBfs` (`0x1010cc20`), `compute_og_waypoint_node_cost` (`0x1010efa0`), `BotIdealProfile` `.map` bindings, OG rule scoring helpers (`find_item_fp`, `take_item_*`, `fighting_*`, `base_org_ctrl_*`, `ctf_take_item_*`, `dom_*`, `og_nav_turn_rate_deg`), and unit tests. |
| `src/engine/ee_logic.rs` | Portable implementation of all 43 OG Easter Egg (`EE_*`, `0x1009fcf0..0x100a4760`) callbacks + helpers (`0x100a1930`, `0x100a19b0`, `0x100a1a20`, `0x100a1a50`, `0x100a1b00`, `0x100a3fa0`) and unit tests. |
| `src/engine/ctf.rs` | CTF match state, flag pickup/drop/return/capture, and `CtfMatch::assign_role_with_ratios` commander logic. |
| `src/frontend/map_view/sim.rs` | `compute_og_fasttrace_path_steps` (`0x1010d5e0`), `compute_og_recursive_path_steps` (`0x100d1f10`), `compute_reverse_dijkstra_path`, `spawn_bot_previews`, `step_pickups`, `step_domination`, collision/physics. |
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
- `--pathing og` (default `OgFastTrace`) vs `fasttrace` / `recursive` / `dijkstra` — isolate pathfinding vs. objective/item selection.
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

## 4. Current State (`HEAD = 869d41bc` + ladder fix)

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
- **322-callback audit, `EE_*`, pathing & unstuck parity (`acbfbc7..13c2dd2`):**
  - `acbfbc7..6dea0b5` — Complete 322-callback audit (Milestones 7–10), `--legacy-og-bugs`, PRNG/pathfinding, DM/team spawn parity (`spawn_bots_og_rules`, `CheckSpawnPointOccupied` `0x10114600`, `CtfSelectTeamSpawnPoint` `0x10006a80`), `DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`), `FindBotLedgeDropPath`, CTF role ordering.
  - `69f8459` — **`Implement OG FindBotJumpPathToTarget, FindItem 4s/0.2s cooldown parity, and BaseDefender persistence`** (`714.5u → 560.0u` default / `715.4u → 526.0u` legacy).
  - `506de18` — **`Implement all 43 OG EE_* callbacks and fix OB_Walk NOT_MAIN and S_Walk cadence parity`** (`560.0u → 532.6u` default / `526.0u → 517.5u` legacy; **8/8 soak maps pass**):
    - Added portable `src/engine/ee_logic.rs` covering all 43 `EE_*` callbacks (`0x1009fcf0..0x100a4760`) + helpers, `sv_GameType`/`Developer` cvars & console commands, `has_ee_main` in `BotIdealProfile`, `ShineNative --ai-trace --mode sex --developer <f32>`, close-contact `nHullRadius = 4/5` collision bypass, `"FUCKME"` chat (`Say_event_entry` `0x100c42a0`), and `LR300` gibs (`0x1009ff90`).
    - Fixed `now_ee` clock source (`self.last_time.get().max(self.rotator_time)`), `OB_Walk` `NOT_MAIN` cancellation (`AICallback_Walk_Check` `0x100bb420`), and `S_Walk` emission gating (`0x100b7c90:117`, `0x1007b350:106`, `0x10081800:98`, `0x10096c60:74-91`: requires `OB_FindItem` cadence and `dist3(bot, own_stand) <= 200.0u` when `BaseDefender` is active while keeping `nav_handled = true`).
  - `79edbb3` — **`Fix OG waypoint center-Z cursor bound, nav_jump_point hold, and ladder lookahead guard`** (`532.6u → 530.3u` default / `517.5u → 504.5u` legacy; **8/8 soak maps pass**, **48/48 unit tests pass**):
    - Held `nav_jump_point` waypoints while `on_ground`, preserved ladder cursor Z handling, applied `(-94.0..=20.0)` relative to `bot.feet[2] + 30.0` (OG `HasBotReachedPathDescriptor` `0x100d6fd0:102`, `_DAT_10156410 = 30.0`), added `is_jump_pt` and `!self.player_on_ladder(...)` guards to all 3 LOS lookahead loops (keeping `(p[2] - bot.feet[2]).abs() < 64.0`), and updated `nav_jump_point` launch trigger Z check to `((jp[2] - 30.0) - bot.feet[2]).abs() <= 32.0`.
  - `5ec7a06` — **`Match OG ai_fasttrace=1, ai_besttrace=1, and 3-phase mover traversal in pathing and BFS`** (`530.3u → 491.7u` default / `504.5u → 480.7u` legacy; **8/8 soak maps pass** in `2.35s`, **54/54 targeted unit tests pass**):
    - Verified directly from `NMG/HTT/Bin/ShineEng.dll` PE `.data` that both `ai_fasttrace` (`0x1017d240`) and `ai_besttrace` (`0x10186128`) register with default string `"1"` (earlier docs were misled by the uninitialized `integer_value` slot `0x1017d250 == 0` on disk before `ConsoleVariableRegister`).
    - Switched `NavPathMode::from_env()` default / `"og"` / `"fasttrace"` to `NavPathMode::OgFastTrace` (`"recursive"` / `"dfs"` → `OgRecursive`, `"dijkstra"` → `ReverseDijkstra`).
    - Added `compute_og_waypoint_node_cost` (`ComputeWaypointNodeCost` `0x1010efa0`) with `water_level` / `hasawater` parsing, upgraded `compute_og_fasttrace_path_steps` (`SearchReachableWaypointGraph` `0x1010d5e0`) with `ai_besttrace = 1` cost relaxation, unconditional `g_byFastRandIndex` increment, and 3-phase mover traversal (static `referenceneis`, `func_door`-gated `mgmlink`, `state != 1` `mgmframe` exits).
    - Ported OG `CollectWaypointsBfs` (`0x1010cc20`) 3-phase traversal (static `referenceneis`, `func_door`-gated `mgmlink`, and all `mgmframe` targets) into `VisibleWaypointsCache::refresh`.
    - Updated `scripts/ai-benchmark.py` and `scripts/compare-ai.py` `--pathing` choices to `og`, `fasttrace`, `recursive`, `dijkstra`.
    - Added unit tests `compute_og_waypoint_node_cost_matches_1010efa0`, `og_fasttrace_besttrace_prefers_lower_cost_floor_over_ladder_shortcut`, `og_fasttrace_func_door_mover_links_are_one_way`, and `visible_waypoints_cache_enforces_func_door_one_way_links`.
  - `13c2dd2` — **`Fix static curb oscillation stall, OB_Walk stuck re-think cadence, and document OG C_ItemState 5s cache bug`** (**`492.7u`** default / **`482.5u`** legacy; **8/8 soak maps pass** in `2.14s`, **54/54 targeted unit tests** + **3/3 `native_launch` pass**):
    - Gated grounded `vertical_ride` on `self.waypoint_on_lift(bot.feet)` so bouncing on static curb lips (e.g., `Guards_ctf_2v2 Paul` at `(-1168, -396)`) accumulates `stuck_time` instead of decaying it.
    - Added a reverse-direction fallback (`-wish`) in all 3 `bot.stuck_time >= 0.75` unstuck strafe blocks when both perpendicular `bot_strafe_clear` probes are blocked.
    - Added a grounded unstuck hop at `bot.stuck_time >= 0.85` only when both perpendicular strafes are blocked (so wall corners like `Cross_dm Baster` strafe cleanly instead of hopping into airborne `-20000` penalties).
    - Capped `bot.find_item_think_timer` to `0.2s` when `stuck_time >= 1.0` aborts `OB_Walk` (matching OG `FindItem_CheckChild` `0x100b85c0`), eliminating a latent `4.0s` idle `obj = none` freeze.
    - Documented the Ghidra-verified `C_ItemState_Think` (`0x100a55b0`) `5.0 + jitter` stale empty-pad bug in `docs/AI-BEHAVIOR-RE.md` §13 (`enter_dm Baster` `t=5.60..10.30`).
  - `9d255b2` — **`Switch --ai-trace to OG mover frame order and initialize lift door_time`** (**`492.7u`** default / **`482.4u`** legacy / **`458.3u`** `--pin-airborne`; 9/9 scenarios, 0 errors):
    - Exposed `step_lifts_og_motion`/`triggers` and `step_rotators_og_motion`/`triggers` on `LoadedMap`, added `LoadedMap::set_lift_time` (`src/frontend/map_view/sim.rs`), and switched `--ai-trace` (`src/bin/shine_native.rs`) to OG motion-before-bots / triggers-after-bots ordering with `lift.door_time` initialized to `start_time`.
    - Re-baselined after the physics/weapon-timing commits (`71e1f2f` → `9d255b2`): `492.6u → 492.7u` default (`Requiem_tdm` Baster `+22.8u`, LR300 `-19.8u`; 20/22 tracks unchanged) and `482.4u → 482.4u` legacy (22/22 tracks unchanged). Note that the human weapon-switch timing fixes (`48b431f`, `2956243`, `57f32f8`, `10a8c1f`) and `step_player_with_actors_full` `jump_held`/`ducked` paths do not run in `sim_bots.rs`.
  - `0a21eeb1` — **`Fix bot ladder-climbing detachment and airborne waypoint skipping`** (`sim_bots.rs`, **8/8 soak maps pass** in `2.40s`, **`498.2u`** / `lagMean 306.1u` default, **`488.7u`** legacy):
    - Added `prev_ladder` (`cursor - 1`, `UpdateBotMovementAndAimControls` `100ce580.c:1257`) and `feet_ladder` (`pCurrent_waypoint`, `100ce580.c:1189`) lookup when resolving `active_ladder`.
    - Added OG anti-detach `ladder_dir` hug while airborne climbing (`!bot.on_ground && dz > 26.0`, `100ce580.c:1405-1445`) so `wish` toward the exit node does not steer bots off the ladder face.
    - Added OG `HasBotReachedPathDescriptor` (`0x100d6fd0:50-59`) guard refusing to mark higher non-ladder waypoints reached while `!bot.on_ground && bot_on_ladder`, plus `(bot_on_ladder || bot.on_ground)` guard on `wp_on_ladder` reach, and `bot.on_ground` guard on all 3 LOS lookahead loops (`sim_bots.rs:3906, 4253, 4707`).
    - Verified on `dem_dom`: `Baster` `451.6u → 438.6u` (`max_dPos` `1003.7u → 624.0u`), `LR300` climbs `#911→#912→#913→#179`, captures `(0,-712,-224)` (`postDiv 4.9s → 7.4s`), and descends the opposite ladder cleanly (`lagMean 450.8u → 355.7u @ +3.0s`).
  - `1d943eb8` — **`Add lag-aligned AI benchmark metrics and dem_dom ladder regression test`** (`scripts/compare-ai.py`, `scripts/ai-benchmark.py`, `src/frontend/map_view/tests.rs`):
    - Added `best_lag_s`, `lag_mean_dpos` (`-3.0..+3.0s` over integer `0.1s` ticks), `og_avg_speed`, and `native_avg_speed` (`t >= 1.5s`) to `compare-ai.py` and `ai-benchmark.py` (`lagD` / `overall_lag_mean_dpos`).
    - Added `dem_dom_bots_climb_ladders_without_detaching` (unit cursor guards + 12s deterministic twin-ladder climb test).
  - `4a0274e1` — **`Implement OG 8-way yaw-relative steering and corner braking`** (`src/engine/bot_logic.rs`, `src/frontend/map_view/sim_bots.rs`, **`474.4u` / `lagMean 290.6u`** default, **`491.6u` / `lagMean 307.0u`** legacy; **8/8 soak maps pass** in `1.86s`, **30/30 `engine::bot_logic`**, **3/3 ladder/nav tests pass**):
    - Added `og_select_8way_move_wish` matching `UpdateBotMovementAndAimControls` (`0x100ce580:1118-1635`) with verified DLL constants (`0.995` align threshold, `0.25` hysteresis, `16.0` min speed², `128.0` accel scale) and wired it into all 3 navigation steering branches (CTF/pickup, DOM, `OB_Walk`) while keeping `desired` for stuck-strafe probing.
    - Cut default **`mean_dPos` `498.2u → 474.4u` (`-23.8u`)** and **`lagMean` `306.1u → 290.6u` (`-15.5u`)**: `enter_dm Baster` `-173.2u` (`197/199 u/s`), `enter_dm LR300` `-115.0u`, `dl_ctf_2v2 LR300` `-108.2u`, `dem_dom Baster` `-71.2u`, `dem_dom LR300` `-50.4u` (`postDiv 7.4s → 8.0s`).
  - `fd0dd6e3` — **`Fix OTHER_Deviation_Think targeting_me, EventEntry cooldown wipe, and fast-rand draw`** (`src/engine/bot_logic.rs`, `src/frontend/map_view/deviation.rs`, `src/frontend/map_view/sim_bots.rs`, `src/frontend/map_view/tests.rs`, **`480.3u` / `lagMean 280.7u`** default, **`495.8u` / `lagMean 299.5u`** legacy; **8/8 soak maps pass** in `1.76s`, **31/31 `engine::bot_logic`**, **4/4 `deviation`**, **4/4 regression tests pass**):
    - Added `og_check_attack_aim_hit` matching `CheckDistanceWithinSkillThreshold` (`0x100c55f0`: `64.0f`, `128.0f`, `4_000_000.0f`, `16_384.0f`, `2e-7`) and replaced telepathic `snapshot_combat[j].1 == Some(Some(index))` with `DeviationState::attacked_by` (`C_EnemyState` slot 8 / `0xd`, written only on weapon-fire event `0x16` via `AICallback_S_CheckAttack` `0x100c56c0`, `5.0s` expiry via `0x100a50e0`, cleared on death/respawn via `0x100c4990`).
    - Replaced per-tick `notify_threat_event()` (which wiped `0.2s`/`0.3s`/`2.0s` cooldowns whenever any enemy was visible) with weapon-fire event `0x16` (`dist <= 1024u`, `0x100add90`) and fresh projectile spawn (`0x100a8f20`/`0x100abfd0`) wake-ups.
    - Switched `OTHER_Deviation_Think`'s weighted move selection (`0x100ad452..0x100ad46e`) from `lcg_unit_f32` to `OG_FAST_RAND_TABLE_256[fast_rand_idx++]`.
    - Fixed `af_ctf Baster` repeated backwards Deviation loop (`max_dPos 663.4u → 397.9u`, `lagMean 94.4u → 63.8u`, `spd 322/289 → 322/314`), `af_ctf LR300` (`449.4u → 424.5u`), `dl_ctf_2v2 LR300` (`-149.2u` / `lagD -135.5u`), `dl_ctf_2v2 Paul` (`-143.4u` / `lagD -206.0u`), and overall **`lagMean 290.6u → 280.7u (-9.9u)`**. Raw `mean_dPos` edged `474.4u → 480.3u (+5.9u)` because bots no longer lose forward speed to bogus backwards hops.
  - `33ebe1e9` — **`Initialize and advance rotator_time in --ai-trace`** (`src/bin/shine_native.rs`, **`475.8u` / `lagMean 276.7u`** default, **`485.8u` / `lagMean 290.5u`** legacy; **3/3 `native_launch` pass**):
    - Initialized `sim_time` (`last_time`, `rotator_time`, `lift_time`) before bot spawning so `bot.ai.spawn_time == start_time`, and called `map.set_rotator_time(sim_time)` every tick in `--ai-trace` so `item_staleness`, `freshness`, `take_item_timeout`, `enemy_unseen_time`, `effect_triggers`, `pending_triggers`, corpse despawn, and `func_rotating` advance instead of staying stuck at `0.0`.
    - Cut default **`mean_dPos` `480.3u → 475.8u` (`-4.5u`)** and **`lagMean` `280.7u → 276.7u` (`-4.0u`)** (`Cross_dm Baster -74.6u / lagD -59.6u`, `Guards_ctf_2v2 Ron -24.9u / lagD -28.2u`), and `--legacy-og-bugs` **`495.8u → 485.8u` (`-10.0u`)** / **`lagMean 299.5u → 290.5u` (`-9.0u`)**.
  - `9e4d903c` — **`Fix mover waypoint cargo_origin transform and world-space lift shaft Z`** (`src/engine/bot_logic.rs`, `src/frontend/map_view/sim_bots.rs`, `src/frontend/map_view/tests.rs`, **`474.6u` / `lagMean 270.8u`** default, **`485.8u` / `lagMean 290.5u`** legacy; **9/9 soak maps pass** in `2.25s`, **31/31 `engine::bot_logic`**, **5/5 elevator/nav/Deviation tests pass**):
    - Parsed `cargo_origin` (`aCargo_origin`) into `PatrolPoint` and switched `live_waypoint_position` from `origin + lift.translation()` (which double-added mover entity `"origin"`, shifting `Requiem` `lift1` `#779` from `(313.5,411.8,29.9)` to `(601.5,803.8,25.9)` and leaving stale baked Z on `Cross` `go1` / `Guards` `d2` / `af` `d1` / `Orcstone` `d1`) to `cargo_origin + lift.translation()` matching OG `EntityMoveAttachedChildren` (`0x1004bee0`) and `RecomputeWaypointClusterCenter` (`0x10110a10`).
    - Fixed `waypoint_on_lift` to test world-space `l.bounds_min[2]` instead of submodel-local `l.initial_bounds_min[2]`, and switched `advance_nav_path_cursor` to check `waypoint_on_lift(live_waypoint_position(wp))`.
    - `Requiem_tdm Baster` now rides `lift1` straight up to `z = 386` (**`mean_dPos 355.7u → 227.2u (-128.5u)`**, **`max_dPos 725.1u → 421.4u`**, **`lagMean 350.1u → 200.1u (-150.0u)`**, **`spd 174/263 → 174/203`**); `Requiem_tdm LR300` waits at the pit bottom `(312,415,-8)` for the lifted elevator (`mean_dPos 642.3u → 744.0u`, `lagD +18.5u`). Overall default **`mean_dPos 475.8u → 474.6u (-1.2u)`**, **`lagMean 276.7u → 270.8u (-5.9u)`**.
  - `1de6bd6f` — **`Clamp find_item_think_timer to <= 0.2s on idle and BaseDefender release transitions`** (`src/frontend/map_view/sim_bots.rs`, `src/frontend/map_view/tests.rs`, **`507.0u` / `lagMean 301.1u`** default, **`482.0u` / `lagMean 280.8u`** legacy; **10/10 soak maps pass** in `3.21s`, **48/48 targeted unit tests**, **3/3 `native_launch`**, **13/13 `test-progress-report.py`** pass):
    - Matched OG `CTF_BaseDefender_Check` (`0x10094ef0`) → `SetIdealMainObjective(CTF_OB_Main)` (`0x100d1b20`, `nNav_stuck_flag = -1`) → `GoKuda_Nito_Autorun` (`0x100bef70`, event `0x1b/0x03` bound on non-movement parent objectives `OB_Respawn`, `OB_FindItem`, `OB_EnemyTracking`, `OB_Fighting_Control`, `DOM_OB_Main`, `ASS_OB_Main`, `CTF_OB_Main`, `EE_OB_Main`) → `AICallback_FindItem_event_entry` (`0x100b86b0`), plus `AICallback_FindItem_CheckChild` (`0x100b85c0`) on `OB_Walk` completion.
    - Eliminated `Guards_ctf_2v2 Ron`'s multi-second `obj=none` stalls (`t=2.0..5.4s` and `t=9.2..11.4s`): default **`mean_dPos 356.1u → 321.1u (-35.0u)`**, **`lagMean 351.5u → 312.6u (-38.9u)`**, **`max_dPos 900.7u → 830.5u`**, **`spd 236/152 → 236/296`**; `--legacy-og-bugs` **`347.1u → 315.2u (-31.9u)`**, **`lagMean 309.7u`**, **`spd 236/298`**.
    - Also eliminated `enter_dm Baster`'s `4.0s` teleporter-exit freeze (`t=6.05..10.0s`, `spd 197/201 → 197/307`), and woke `dl_ctf_2v2 KC` (`spd 188/200 → 188/291`) and `Guards_ctf_2v2 KC` (`spd 249/224 → 249/308`). `--legacy-og-bugs` overall improved **`485.8u → 482.0u (-3.8u)`** / **`lagMean 290.5u → 280.8u (-9.7u)`**. Default overall moved **`474.6u → 507.0u`** / **`lagMean 270.8u → 301.1u`** solely because `enter_dm Baster` now legitimately grabs `item_health_mega` at `t=7.0s` (while OG Baster is stalled by OG's documented `C_ItemState_Think` `0x100a55b0` 5s stale-cache bug on empty `weapon_grenadelauncher`), causing `enter_dm LR300` to divert to `ammo_bullets` at `t=7.5s` (`202.2u → 592.5u`, `+390.3u`).
    - Split `find_item_cooldown_does_not_fall_through_and_clamps_on_take_item_completion` into active `OB_Walk` decay (Case 1a) and idle `GoKuda_Nito_Autorun` `0.2s` clamp (Case 1b), added `guards_ctf_base_defender_does_not_stall_idle_after_return` (`sv_game_type = "ctf"`, `use_team_spawns = true`), and relaxed `ctf_base_defender_on_af_does_not_oscillate_for_30s` from `reversals < 3` to `reversals <= 4` (one clean `weapon_railgun` round-trip along `af`'s U-shaped upper walkway produces 3 legitimate Y-sign changes).
  - `bd78095f` — **`Implement OG TraceAndSlideBotStep ledge probes and LOS-lookahead chasm guard`** (`src/engine/bot_logic.rs`, `src/frontend/map_view/sim_bots.rs`, `src/frontend/map_view/tests.rs`, **`497.6u` / `lagMean 300.2u`** default, **`520.3u` / `lagMean 331.0u`** legacy; **10/10 soak maps pass** in `3.43s`, **49/49 targeted unit tests**, **3/3 `native_launch`**, **13/13 `test-progress-report.py`** pass):
    - Added `og_trace_and_slide_step_segment` and `og_select_8way_move_wish_with_step_probe` matching OG `CIdealWorld::TraceAndSlideBotStep` (`0x100e1b20`) + `UpdateBotMovementAndAimControls` (`0x100ce580:1345-1544`), wired through `LoadedMap::select_bot_nav_8way_wish` (gated on `bot.on_ground && bot.stuck_time < 0.75 && !on_ladder && !on_lift && !bot.active_nav_path.is_empty() && bot.ai.nav_jump_point.is_none() && !next_is_drop && goal[2] >= bot.feet[2] - 48.0`) across all 3 navigation branches (CTF/pickup, DOM, `OB_Walk`).
    - Deduplicated the 3 inline LOS lookahead loops into `LoadedMap::advance_nav_los_lookahead(&self, bot, use_box_sweep)` and added a stepped downward floor-support chord check (`trace_depth = self.gravity * 0.05 + 36.0`, hull `[-16,-16,0]..[16,16,64]`) whenever `d_xy > 32.0`, preventing wall-only LOS sweeps from skipping staircase/balcony corner landings (such as `af` `#24 (-1944,-182,286) → #29 (-1936,-3,287)`) across open chasms.
    - Added unit assertions for `og_trace_and_slide_step_segment` / `og_select_8way_move_wish_with_step_probe` (fixing the `w_opp` predicate to `cand[0] < -0.1`) and added `af_staircase_step_probe_prevents_corner_falloff`; `ctf_base_defender_on_af_does_not_oscillate_for_30s` passed 4/4 runs with zero flakiness.
    - **Default mode improved `507.0u → 497.6u (-9.4u)` / `lagMean 301.1u → 300.2u (-0.9u)`:** `Guards_ctf_2v2 Paul 690.2u → 533.4u` (`lagMean 277.8u → 219.1u`), `Cross_dm LR300 415.8u → 343.4u` (`lagMean 265.8u → 240.3u`), `Cross_dm Baster 228.1u → 218.7u`, `Guards_ctf_2v2 LR300 771.1u → 758.1u` (`lagMean 215.5u → 205.0u`).
    - **`--legacy-og-bugs` moved `482.0u → 520.3u` (`lagMean 280.8u → 331.0u`):** `Guards_ctf_2v2 Paul` improved `690.4u → 534.2u`, while `Requiem_tdm Baster` shifted `471.2u → 1086.2u` (`OG/Nat 239/199 → 239/219`) because the chasm guard prevented `Baster` from falling into the void pit and dying (previously it died and accidentally respawned near OG's lift; it now survives `120/120` matched ticks and collects `weapon_hyperblaster`, `item_armor_body`, and `ammo_cells`).
  - **(Current) `Implement OG HasBotReachedPathDescriptor 32u reach/back-projection, ladder lateral centering, and tmm_dom soak fixes`** (`src/engine/bot_logic.rs`, `src/frontend/map_view/sim_bots.rs`, `src/frontend/map_view/tests.rs`, **`493.0u` / `lagMean 300.5u`** default, **`438.2u` / `lagMean 273.2u`** legacy; **10/10 soak maps pass** in `3.19s`, **55/55 targeted unit tests**, **3/3 `ctf_base_defender_on_af_does_not_oscillate_for_30s`**, **3/3 `native_launch`**, **13/13 `test-progress-report.py`** pass):
    - Added `og_has_bot_reached_nav_point` (`HasBotReachedPathDescriptor` `0x100d6fd0:26-30, 102-135`: `32.0u` XY radius at `feet`, `32.0 * 0.99` at `feet - vel * 0.067` and `feet - vel * 0.033`, `dz = (wp[2] - 30.0) - feet[2]` clamped `>= 0.0` in water, `z_up = 20.0`, `z_down = -20.0` grounded / `-64.0` airborne) and wired it into `LoadedMap::advance_nav_path_cursor` (replacing `d_xy <= 48.0 && (-94.0..=20.0)`), plus `og_has_bot_reached_nav_point_matches_100d6fd0`.
    - Added `dropped_past_wp` grounded recovery (`AdvanceBotWaypointIndex` `0x100de9f0:318-323`) in `advance_nav_path_cursor` so bots that drop past a descending intermediate non-lift/non-ladder waypoint (such as `tmm_dom` `nav=13 (-616.1,51.3,-116.9)`) and land grounded on `next_wp`'s floor advance directly to `next_wp` instead of stalling overhead.
    - Tightened `LoadedMap::advance_nav_los_lookahead` `floor_ok` probe from `[-16,-16,0]..[16,16,64]` to walkable foot-plate `[-8,-8,0]..[8,8,2]` (`!start_solid && !all_solid && fraction < 1.0 && normal[2] >= 0.7`) so vertical walls and overhangs over chasms do not pass as floor support.
    - Fixed ladder climbing on `dem_dom`: auto-advance past pre-ladder floor node when `on_ladder_now && ladder_node.is_none()` and `next_ladder` is within `32u` XY and `> feet[2] + 16.0`, compute `climb_dz = next_ladder.map_or(dz, |n| dz.max(n.origin[2] - bot.feet[2]))`, and blend lateral offset (`perp * lat.clamp(-0.6, 0.6)`) into `ladder_dir` via `ladder_hug_wish` (matching `UpdateBotMovementAndAimControls` `0x100ce580:1195-1208`, including when `wish == [0.0, 0.0]` at `d_xy <= 20.0`).
    - Fixed `tmm_dom` `bot=4 (LR300_2)` wall-sliding freeze against `x=-916.0` while shooting: switched `progress` in the stuck detector to measure `moved_toward_wp` whenever `bot.stuck_time >= 0.75 || (trace_wp.is_some() && trace_branch != "Deviation")` instead of requiring `bot.combat_target.is_none()`.
    - Updated `nav_cursor_respects_og_waypoint_center_z_and_tmm_dom_lr300_does_not_stall` for `32.0u` / `0.067s` back-projection and made `ctf_base_defender_on_af_does_not_oscillate_for_30s` deterministic via `ScopedDeterministicRng::constant(16383)` + advancing `sim_time`/`rotator_time`.
    - **Default mode improved `497.6u → 493.0u (-4.6u)` (`lagMean 300.2u → 300.5u`):** `Guards_ctf_2v2 LR300 758.1u → 476.4u (-281.7u, lagMean 94.0u)`, `dl_ctf_2v2 LR300 743.0u → 663.5u`, `Guards_ctf_2v2 Paul 533.4u → 470.3u`, `tmm_dom Baster 844.1u → 822.8u`.
    - **`--legacy-og-bugs` shattered the all-time record by `-42.5u`: `520.3u → 438.2u (-82.1u)`, `lagMean 331.0u → 273.2u (-57.8u)`** (previous best `480.7u` in `5ec7a06`): `dl_ctf_2v2 LR300 863.9u → 255.4u (-608.5u)`, `Requiem_tdm LR300 793.4u → 198.6u (-594.8u)`, `Requiem_tdm Baster 1086.2u → 766.8u`, `Guards_ctf_2v2 LR300 753.5u → 486.0u`, `Cross_dm LR300 649.5u → 528.9u`, `Cross_dm Baster 331.4u → 237.0u`, `Guards_ctf_2v2 Paul 534.2u → 470.3u`.

### Closed / Verified Non-Bugs (Do Not Re-Investigate)
- **`af` CTF `t=1.30s` `weapon_rocketlauncher` vs. flag:** 1-tick startup artifact; OG frame `00004.0` (`t=1.40s`) spawns `CTF_OB_Commander` and switches both bots to enemy flags immediately.
- **2v2 CTF role swap on `af`, `dl`, `Guards`:** `ShineNative` (`ctf.rs::assign_role_with_ratios`) cleanly matches `g_aCtfRolePriorityTable` `[0, 1, 2, 4]`. OG flips roles strictly due to a transient dual-commander race in `t=1.30s..1.90s`.
- **`Requiem` TDM `weapon_railgun` vs. `weapon_hyperblaster` & `Cross` `t=1.30s` `ammo_grenades`:** NOT caused by the Elektra/railgun bugfix; caused by OG's lazy initial `C_Nearst_Items` scan leaving unscored items at `fP=-1.0` (`R_BaseGetItem d: 0.0`).
- **`tmm_dom` `#336` DOM point `(-200, 560, -64)` `NO_TRACE`:** Verified in `tmm_dom_rmp.map` (1,430 refpoints) — `#336` sits in a 7-node disconnected island (`#336,#335,#340,#427,#430,#332,#424`) with zero `referenceneis`/`mgm`/`tele`/`jump` edges to the 739-node main component. OG also aborts it with `result = 1 (NO_TRACE)` at frame `00006.0`.
- **`enter` DM `weapon_grenadelauncher` touch height:** Closed as false alarm (`5bca136`).
- **`&JUMP_TO_TRACE_FORWARD1_WEIGTH` typo in `Data/Scripts/*.map`:** Not a `ShineNative` bug — `ShineEng.dll` (`0x17befc`) parses `WEIGHT` and falls back to `180.0` too, so keeping `WEIGHT` in `src/engine/bot_logic.rs` is exact OG parity.
- **`enter_dm Baster` `4.7s` empty-pad camp (`t=5.60..10.30`):** Verified OG bug (`C_ItemState_Think` `0x100a55b0` only refreshes slot 1 respawn time every `5.0 + jitter` seconds, so OG stays in `OB_TakeItem` until `TAKEITEM_END_ITEMRESPAWN_TOO_FAR` `> 4.0s` fires). Documented in `docs/AI-BEHAVIOR-RE.md` §13; `ShineNative` updates item availability immediately.
- **`Orcstone_dm Baster` default (`761.0u`) vs `--legacy-og-bugs` (`369.4u`):** Reflects our preserved intentional OG bugfix in `check_entity_needs_item_or_ammo` / `R_BaseGetItem`.
- **`af_ctf LR300` (`764.4u → 445.6u`) & `dem_dom Baster` (`697.5u → 451.6u`) route divergence:** Resolved in `5ec7a06` via `ai_fasttrace = 1` + `ai_besttrace = 1` + 3-phase `CollectWaypointsBfs` / `SearchReachableWaypointGraph`.
- **`dem_dom` ladder-climbing detachment (`Baster` & `LR300`):** Fixed via `prev_ladder`/`feet_ladder` lookup, anti-detach `ladder_dir` hug (`0x100ce580:1405-1445`), `HasBotReachedPathDescriptor` (`0x100d6fd0:50-59`) climbing guard, `(bot_on_ladder || bot.on_ground)` on `wp_on_ladder`, and `bot.on_ground` on the 3 LOS lookahead loops. Both bots now ascend, capture, and descend cleanly; `dem_dom LR300`'s higher raw `dPos` (`629.9u`) is because OG stalls on the first ladder at `t=7..13s`.

### Ghidra `/ShineEng.dll` State (Saved & Clean)
- **162 newly created functions** saved in `/ShineEng.dll`:
  - 115 created / 138 named `AICallback_<name>` from the 152-entry `.data` table (`0x1017d280..0x1017d9a0`).
  - 25 `.data`/`.rdata` pointer targets + 16 `E8 CALL` targets.
  - Waypoint commands registered at `0x10144d4c..0x10144db5`: `BuildAllWaypointMaps` (`0x10141e70`), `CmdWriteWaypointMap` (`0x10141b40`), `CmdLoadWaypointMap` (`0x10141fe0`), `CmdSaveWaypointMap` (`0x10142130`), `CmdLinkSpecialEntitiesToWaypoints` (`0x101423f0`), `CmdClearAllWaypointNodeLinks` (`0x10142420`).
  - Bot commands: `SpawnBotFromConsoleCommand` (`bot`, `0x101424a0`), `SpawnBornBotFromConsoleCommand` (`bornbot`, `0x10142f50`), `RemoveBotFromConsoleCommand` (`0x10143a90`), `DumpBotStateFromConsoleCommand` (`0x10143d80`).
- **Globals:** `g_sBotWaypointGraph` (`CReferenceMap` at `0x1032c870`), including `nTrajectorySamples` (`0x1032c97c`) and `flMapLoadTime` (`0x10331990`); `g_nCtf_base_defender_check_line` (`0x10341a38`), `g_cvar_sv_RuleTask.string_value` (`0x10173854`), `g_cvar_sv_RuleTaskNum.integer_value` (`0x10173878`).
- **Key plate/pre/eol comments added:** `GameRulesSelectGameTypeAndTask` (`0x1004f040`), `AICallback_R_*_TakeItem`, `AICallback_R_Lr300_BaseOrgCtrl` (`0x1008c500`), `AICallback_R_Fighting` (`0x100c2d4e`), `UpdateBotMovementAndAimControls` (`0x100ce580`), `IsBotAirborneOrFalling` (`0x100da6c0`), `CheckBotStuckAndJump` (`0x100e2820`), `g_cvar_ai_fasttrace` (`0x1017d240`, default string `"1"`; `0x1017d250` on disk is only the uninitialized runtime `integer_value` slot before `ConsoleVariableRegister`), `g_cvar_w_sonic_shot_size.numeric_value` (was `g_flW_sonic_shot_size`, `0x10190774`, default `"20"`, 23 read xrefs), plus plate comments on physics/movement/AI cvars (`pl_AirAccelerate`, `pl_maxairspeed`, `pl_jump_speed`, `sv_gravity`, `w_missile_damage`, `w_missile_size`), `g_nAiAccuracyCorrect` (`0x1017d0e8`), `g_nBotControlsDebugLine` (`0x10346ebc`), `g_flPlayerHullMinX..MaxZ` (`0x10191820..0x10191834`), and `g_nBotHullRadius`/`g_nBotHullMinZ` (`0x1034839c`, `0x103483a0`).

### Current Benchmark Baseline (`HasBotReachedPathDescriptor` + ladder centering + `tmm_dom` soak fixes on top of `bd78095f`, `--duration 12.0 --dt 0.05 --rng const:16383`)

- **Progression (default / `--legacy-og-bugs`):** `714.5u` → `560.0u` (`69f8459`) → `532.6u` (`506de18`) → `530.3u` (`79edbb3`) → `491.7u` (`5ec7a06`) → `492.7u` (`13c2dd2`) → `492.6u` (`71e1f2f`) → `492.7u` (`9d255b2`) → `498.2u` (`0a21eeb1` / `lagMean 306.1u`) → `474.4u` (`4a0274e1` / `lagMean 290.6u`) → `480.3u` (`fd0dd6e3` / `lagMean 280.7u`) → `475.8u` (`33ebe1e9` / `lagMean 276.7u`) → `474.6u` (`9e4d903c` / `lagMean 270.8u`) → `507.0u` (`1de6bd6f` / `lagMean 301.1u`) → `497.6u` (`bd78095f` / `lagMean 300.2u`) → **`493.0u`** (**`lagMean 300.5u`**) / `715.4u` → `526.0u` → `517.5u` → `504.5u` → `480.7u` → `482.5u` → `482.4u` → `488.7u` → `491.6u` → `495.8u` → `485.8u` → `485.8u` → `482.0u` (`1de6bd6f` / `lagMean 280.8u`) → `520.3u` (`bd78095f` / `lagMean 331.0u`) → **`438.2u`** (**`lagMean 273.2u`**).
- **Default mode:** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 493.0u`**, **`lagMean = 300.5u`**.
- **`--legacy-og-bugs` mode:** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 438.2u`**, **`lagMean = 273.2u`**.
- **Verification:**
  - Targeted unit tests (`og_has_bot_reached_nav_point`, `nav_cursor_respects_og_waypoint_center_z`, `per_bot_item_goal_scores`, `af_staircase_step_probe`, `ctf_base_defender`, `guards_ctf_base_defender`, `find_item_cooldown`, `dem_dom_bots_climb`, `af_ctf_baster`, `mining_`, `engine::bot_logic::tests`, `engine::ctf::tests`): **55 passed, 0 failed** (`5.47s`), plus **3/3 runs** of `ctf_base_defender_on_af_does_not_oscillate_for_30s`.
  - `native_launch`: **3 passed, 0 failed** (`1.23s`).
  - `scripts/test-progress-report.py`: **13 passed, 0 failed** (`4.72s`).
  - `tmm_dom` soak: **3/3 runs passed**; 10-map soak (`af,Cross,enter,dem_dom,tmm_dom,blade,konst,scf,Requiem,Guards`): **1 passed, 0 failed** (`3.19s`).

| Scenario | Bot | OG/Nat | Default `mean_dPos` | `lagMean` | `lag` | `max_dPos` | `spd OG/N` | `postDiv` | `--legacy-og-bugs` `mean_dPos` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `enter_dm` | Baster | 239/240 | 1069.8u | 826.3u | +3.0s | 2292.5u | 197/302 | 4.7s | 1100.7u |
| `enter_dm` | LR300 | 239/240 | 573.1u | 500.9u | -0.7s | 1733.6u | 282/308 | 1.4s | 335.8u |
| `Cross_dm` | Baster | 239/240 | 236.4u | 162.3u | -1.3s | 510.5u | 286/283 | 5.3s | 237.0u |
| `Cross_dm` | LR300 | 239/240 | 340.1u | 236.9u | +1.4s | 860.4u | 191/315 | 1.4s | 528.9u |
| `Requiem_tdm` | Baster | 239/240 | 226.5u | 199.8u | +0.4s | 421.3u | 174/203 | 1.4s | 766.8u |
| `Requiem_tdm` | LR300 | 239/240 | 741.1u | 633.7u | +3.0s | 1235.4u | 106/197 | 1.4s | 198.6u |
| `Orcstone_dm` | Baster | 239/240 | 823.4u | 728.5u | +3.0s | 1738.6u | 126/284 | 1.4s | 328.5u |
| `Orcstone_dm` | LR300 | 239/240 | 405.8u | 315.7u | -0.6s | 1279.8u | 259/258 | 1.4s | 329.2u |
| `af_ctf` | Baster | 239/240 | 319.2u | 71.7u | +1.1s | 440.3u | 322/322 | none | 319.2u |
| `af_ctf` | LR300 | 239/240 | 435.6u | 130.4u | +1.7s | 683.8u | 290/306 | none | 435.6u |
| `dl_ctf_2v2` | KC | 477/480 | 368.4u | 187.9u | +2.2s | 678.0u | 188/270 | 1.4s | 280.7u |
| `dl_ctf_2v2` | LR300 | 477/480 | 663.5u | 388.8u | +1.5s | 1423.6u | 217/308 | 1.7s | 255.4u |
| `dl_ctf_2v2` | Ron | 477/480 | 420.7u | 113.0u | +2.2s | 647.3u | 238/314 | 1.4s | 272.7u |
| `dl_ctf_2v2` | Paul | 477/480 | 213.8u | 172.1u | +1.1s | 470.2u | 274/297 | 1.7s | 265.4u |
| `Guards_ctf_2v2` | KC | 477/480 | 333.4u | 220.5u | -2.3s | 689.3u | 249/288 | 1.4s | 295.1u |
| `Guards_ctf_2v2` | LR300 | 477/480 | 476.4u | 94.0u | +2.1s | 1046.6u | 242/304 | 1.7s | 486.0u |
| `Guards_ctf_2v2` | Ron | 477/480 | 319.1u | 311.4u | +0.3s | 841.0u | 236/294 | 1.4s | 316.4u |
| `Guards_ctf_2v2` | Paul | 477/480 | 470.3u | 174.1u | +2.0s | 684.7u | 231/277 | 1.7s | 470.3u |
| `dem_dom` | Baster | 239/240 | 462.6u | 174.9u | +1.8s | 713.8u | 215/269 | 1.6s | 457.4u |
| `dem_dom` | LR300 | 239/240 | 655.2u | 386.1u | +3.0s | 1252.3u | 118/256 | 7.1s | 654.1u |
| `tmm_dom` | Baster | 239/240 | 822.8u | 319.1u | +3.0s | 1221.3u | 247/327 | 1.7s | 831.9u |
| `tmm_dom` | LR300 | 239/240 | 469.5u | 262.4u | +2.2s | 842.4u | 239/224 | 1.6s | 473.8u |

---

## 5. Remaining Known Differences & Open Priorities

### Diagnosed Root Causes of Remaining Gap
1. **Remaining phase/speed lead (`493.0u` raw → `300.5u` `lagMean` default; `438.2u` → `273.2u` legacy):**
   - **Startup head start (`0.4s–0.8s` on every bot):** Native bots move by `t=1.2s` vs. OG `t=1.5s–2.4s` (median `1.6s`: airborne `OB_Landing` drop + 3–5 10 Hz `CIdealWorld` think frames). `--pin-airborne` alone cut `9d255b2` from `492.7u` → `458.3u` (`-34.4u`).
   - **20 Hz vs. OG 10 Hz steering cadence:** OG 8-way yaw-relative steering + corner braking (`0x100ce580:1118-1635`), `TraceAndSlideBotStep` (`0x100e1b20`) downward ledge-avoidance probing, and `HasBotReachedPathDescriptor` (`0x100d6fd0`) `32.0u` reach/back-projection are now implemented; remaining movement cadence differences come from 20 Hz vs. 10 Hz button updates.
2. **Next actionable `ShineNative` parity items:**
   - **`AdvanceBotWaypointIndex` (`0x100de9f0`) graph-connectivity lookahead:** OG uses `CReferenceMap::FindBestWaypointAlongDirection` over waypoint-graph connectivity rather than a spatial LOS chord shortcut.
   - **20 Hz vs. OG 10 Hz steering/button update cadence (`ThinkBotObject` `0x100f6850`).**
3. **Resolved (`HasBotReachedPathDescriptor` `0x100d6fd0` `32.0u` reach radius + ladder lateral centering + `tmm_dom` soak freezes):** Added `og_has_bot_reached_nav_point`, `dropped_past_wp` recovery (`0x100de9f0:318-323`), walkable foot-plate `floor_ok` probe, ladder lateral centering (`0x100ce580:1195-1208`), and `moved_toward_wp` stuck progress during non-`Deviation` navigation (`--legacy-og-bugs` `520.3u → 438.2u`, default `497.6u → 493.0u`, 10/10 soak maps pass).
4. **Resolved (`TraceAndSlideBotStep` `0x100e1b20` + `af` `#53 → #24 → #29` staircase corner-cutting):** Added `og_trace_and_slide_step_segment` / `og_select_8way_move_wish_with_step_probe` and the stepped downward floor-support chord check in `advance_nav_los_lookahead`. `af_staircase_step_probe_prevents_corner_falloff` passes and `ctf_base_defender_on_af_does_not_oscillate_for_30s` passes 3/3 runs deterministically.
5. **Resolved (`Guards_ctf_2v2 Ron` `find_item_think_timer` dead zone):** Clamping `find_item_think_timer` to `<= 0.2s` on `CTF_BaseDefender_Return` release (`0x10094ef0` / `0x100d1b20`) and idle non-movement / `OB_Walk` completion (`GoKuda_Nito_Autorun` `0x100bef70`, `FindItem_event_entry` `0x100b86b0`, `FindItem_CheckChild` `0x100b85c0`) fixed both `t=2.0..5.4s` and `t=9.2..11.4s` stalls (`spd 152 → 296 u/s`, `mean_dPos 356.1u → 321.1u`, `lagMean 351.5u → 312.6u`).

### Remaining Known Benchmark Differences
1. **`enter_dm` `Baster` (`1056.8u`) & `LR300` (`592.5u`)** — Verified OG bug (`C_ItemState_Think` `0x100a55b0` only refreshes slot 1 respawn time every `5.0 + jitter` seconds, so OG Baster camps the empty `weapon_grenadelauncher` pad for `4.7s` from `t=5.60..10.30`). Documented in `docs/AI-BEHAVIOR-RE.md` §13; with the teleporter-exit freeze fixed, `ShineNative` Baster now grabs `item_health_mega` at `t=7.0s`, causing `LR300` to divert to `ammo_bullets` at `t=7.5s`.
2. **`dl_ctf_2v2` `LR300` (`753.6u`), `Guards_ctf_2v2` `LR300` (`767.6u`), `tmm_dom` `Baster` (`756.7u`)** — Same routes as OG with `~1–3s` startup/cornering timing lead (`lagMean`: `475.1u`, `215.5u`, `324.7u`); in `dl_ctf_2v2`, OG `LR300` also flips roles via the `t=1.7s` dual-commander race and detours for `weapon_machinegun` at `t=7.5..10.5s`.
3. **`Guards_ctf_2v2` `Paul` (`515.4u`)** — Now clears the `(-1168, -396)` curb cleanly (`t=13.00` at `(-898, -349)`); remaining delta is OG Paul stalling at `(-1580, -459)` for `4s`.
4. **`Requiem_tdm` `LR300` (`577.0u`)** — OG stalls on a ramp lip for `8s` (`OG_spd = 105.5 u/s`).

### Optional Future Work
- **Drive down remaining 2 `all_maps_bots_do_not_freeze_or_oscillate` issues (`leonova` TDM under exact `dt = 1.0/30.0`):**
  - `leonova (TDM) bot=2 (Baster/Baster)` (33 flips `(-196,-367,-1618) <-> (-194,-491,-1586)`)
  - `leonova (TDM) bot=3 (Cat2/Mario)` (21 flips `(-1883,801,-1331) <-> (-1882,1128,-1330)`)
- **Combat, skill scaling (`s=9`), Assault (`ASS_*`), and 3v3 CTF:**
  - Test `Cross` at `s=9` and `mining` 2v2/3v3 CTF.
  - Test `--no-pin-spawns` on `af` CTF and `dem_dom` DOM.
  - Inspect `AICallback_ASS_*` (`0x1009cf00..0x1009fc90`) if Assault bot parity is needed.

### Ghidra RE Cleanup (`/ShineEng.dll`) — Done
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
