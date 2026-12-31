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

## 4. Current State

### Closed / Verified Non-Bugs (Do Not Re-Investigate)
- **`af` CTF `t=1.30s` `weapon_rocketlauncher` vs. flag:** 1-tick startup artifact; OG frame `00004.0` (`t=1.40s`) spawns `CTF_OB_Commander` and switches both bots to enemy flags immediately.
- **2v2 CTF role swap on `af`, `dl`, `Guards`:** `ShineNative` (`ctf.rs::assign_role_with_ratios`) cleanly matches `g_aCtfRolePriorityTable` `[0, 1, 2, 4]`. OG flips roles strictly due to a transient dual-commander race in `t=1.30s..1.90s`.
- **`Requiem` TDM `weapon_railgun` vs. `weapon_hyperblaster` & `Cross` `t=1.30s` `ammo_grenades`:** Caused by OG's lazy initial `C_Nearst_Items` scan leaving unscored items at `fP=-1.0` (`R_BaseGetItem d: 0.0`).
- **`tmm_dom` `#336` DOM point `(-200, 560, -64)` `NO_TRACE`:** `#336` sits in a 7-node disconnected island (`#336,#335,#340,#427,#430,#332,#424`) in `tmm_dom_rmp.map`. OG also aborts it with `result = 1 (NO_TRACE)`.
- **`&JUMP_TO_TRACE_FORWARD1_WEIGTH` typo in `Data/Scripts/*.map`:** `ShineEng.dll` (`0x17befc`) parses `WEIGHT` and falls back to `180.0`, so keeping `WEIGHT` in `src/engine/bot_logic.rs` matches OG.
- **`enter_dm Baster` `4.7s` empty-pad camp (`t=5.60..10.30`):** Verified OG bug (`C_ItemState_Think` `0x100a55b0` only refreshes slot 1 respawn time every `5.0 + jitter` seconds, so OG stays in `OB_TakeItem` until `TAKEITEM_END_ITEMRESPAWN_TOO_FAR` `> 4.0s` fires). Documented in `docs/AI-BEHAVIOR-RE.md` §13; `ShineNative` updates item availability immediately.
- **`Orcstone_dm Baster` default (`823.4u`) vs `--legacy-og-bugs` (`328.5u`):** Reflects our preserved intentional OG bugfix in `check_entity_needs_item_or_ammo` / `R_BaseGetItem`.

### Legacy OG-Bugs Parity Flag (`--legacy-og-bugs` / `SHINE_AI_LEGACY_OG_BUGS=1`)
Normal gameplay keeps intentional OG bugfixes enabled (see [AI-BEHAVIOR-RE.md §13](AI-BEHAVIOR-RE.md)). For strict OG parity testing against `ShineEng.dll`, pass `--legacy-og-bugs` (or `SHINE_AI_LEGACY_OG_BUGS=1`):
```sh
ShineNative --ai-trace --legacy-og-bugs ...
python3 scripts/compare-ai.py --legacy-og-bugs --map af --mode ctf
python3 scripts/ai-benchmark.py --legacy-og-bugs
./scripts/verify-ai.sh --legacy-og-bugs
```

### Current Benchmark Baseline (`--duration 12.0 --dt 0.05 --rng const:16383`)

- **Default mode:** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 438.2u`**, **`lagMean = 261.3u`**.
- **`--legacy-og-bugs` mode:** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 288.6u`**, **`lagMean = 191.8u`**.

| Scenario | Bot | OG/Nat | Default `mean_dPos` | `lagMean` | `lag` | `max_dPos` | `spd OG/N` | `postDiv` | `--legacy-og-bugs` `mean_dPos` | Legacy `lagMean` | Legacy `lag` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `enter_dm` | Baster | 239/240 | 1098.0u | 813.4u | +3.0s | 2299.7u | 197/296 | 4.7s | 939.4u | 741.3u | +3.0s |
| `enter_dm` | LR300 | 239/240 | 334.6u | 237.8u | -0.7s | 1121.9u | 282/304 | 1.4s | 206.9u | 206.0u | +0.1s |
| `Cross_dm` | Baster | 239/240 | 273.6u | 163.5u | +0.6s | 877.4u | 286/309 | 9.3s | 82.3u | 74.7u | -0.1s |
| `Cross_dm` | LR300 | 239/240 | 285.1u | 203.0u | +1.0s | 564.7u | 191/244 | 1.4s | 222.4u | 168.6u | +0.6s |
| `Requiem_tdm` | Baster | 239/240 | 388.5u | 298.1u | +2.0s | 682.2u | 174/238 | 1.4s | 181.6u | 181.6u | +0.0s |
| `Requiem_tdm` | LR300 | 239/240 | 693.9u | 586.2u | +3.0s | 1245.3u | 106/226 | 1.4s | 437.4u | 436.5u | +0.1s |
| `Orcstone_dm` | Baster | 239/220 | 743.4u | 702.1u | +3.0s | 1406.9u | 126/272 | 1.4s | 132.7u | 131.8u | +0.1s |
| `Orcstone_dm` | LR300 | 239/240 | 253.6u | 147.4u | +0.4s | 1253.8u | 259/285 | 1.4s | 69.9u | 54.0u | -0.1s |
| `af_ctf` | Baster | 239/240 | 311.3u | 81.4u | +1.2s | 439.1u | 322/313 | none | 47.3u | 45.3u | -0.1s |
| `af_ctf` | LR300 | 239/240 | 333.9u | 121.2u | +1.2s | 536.4u | 290/296 | none | 97.4u | 68.9u | +0.3s |
| `dl_ctf_2v2` | KC | 477/480 | 299.4u | 178.0u | +1.9s | 548.0u | 188/232 | 1.4s | 241.2u | 169.1u | +1.4s |
| `dl_ctf_2v2` | LR300 | 477/480 | 615.1u | 344.8u | +1.7s | 1187.4u | 217/296 | 1.7s | 492.4u | 290.9u | +1.2s |
| `dl_ctf_2v2` | Ron | 477/480 | 400.1u | 101.0u | +2.2s | 643.6u | 238/276 | 1.4s | 236.6u | 100.8u | +1.2s |
| `dl_ctf_2v2` | Paul | 477/480 | 295.2u | 295.1u | -0.5s | 481.6u | 274/279 | 1.7s | 177.0u | 113.3u | +0.9s |
| `Guards_ctf_2v2` | KC | 477/480 | 334.6u | 219.0u | -2.3s | 696.8u | 249/290 | 1.4s | 377.3u | 155.6u | -2.6s |
| `Guards_ctf_2v2` | LR300 | 477/480 | 477.1u | 87.5u | +2.2s | 975.9u | 242/295 | 1.7s | 268.6u | 77.5u | +1.4s |
| `Guards_ctf_2v2` | Ron | 477/480 | 320.4u | 310.3u | +0.3s | 860.5u | 236/301 | 1.4s | 346.8u | 346.8u | +0.0s |
| `Guards_ctf_2v2` | Paul | 477/480 | 417.7u | 102.0u | +2.1s | 689.4u | 231/216 | 1.7s | 178.8u | 88.2u | +0.7s |
| `dem_dom` | Baster | 239/240 | 385.1u | 157.6u | +1.3s | 823.4u | 215/245 | 1.6s | 276.7u | 127.6u | +0.9s |
| `dem_dom` | LR300 | 239/240 | 307.2u | 224.7u | +3.0s | 617.8u | 118/240 | 7.6s | 429.0u | 277.8u | +3.0s |
| `tmm_dom` | Baster | 239/240 | 497.9u | 132.4u | +2.1s | 752.0u | 247/286 | 1.7s | 383.2u | 132.7u | +1.7s |
| `tmm_dom` | LR300 | 239/240 | 574.5u | 242.0u | +2.2s | 1317.5u | 239/263 | 1.6s | 524.6u | 230.9u | +1.9s |

(Note: `Orcstone_dm Baster` OG/Nat is `239/240` in `--legacy-og-bugs` and `239/220` in default mode. `dl_ctf_2v2` OG/Nat is `477/480` in both modes.)

### Recently Landed Nav/Lift/Portal/Speed/Turn/Cadence Parity Fixes
- **`ad22e369` (3-phase mover-link & frame-exit gating):** Fixed `compute_og_recursive_path_steps` to expand static neighbors, `func_door`-gated `mgmlink` entries, and `state != 1` `mgmframe` exits separately (`ideal_path_search.cpp:89-163`), added `MapWorld::mover_allows_waypoint_link` (`waypoint_graph_search.cpp:106-110`, `waypoint_helpers.cpp:375-400`), and routed ledge-drop/jump sub-searches through fasttrace + live mover checks. Eliminated the `Requiem_tdm` `bsod` bridge retraction pitfall (`Baster` legacy `1110.1u -> 258.8u`).
- **`fb086396` (LOS-aware start-node lookup & DOM stuck abort):** Added `select_og_start_waypoint_index` (`waypoint_graph_extra.cpp:90-221`, `waypoint_helpers.cpp:114-191, 430-460`) to stop snapping through walls (e.g. `tmm_dom` `#344`), plus `dom_stuck_count` to abort unreachable DOM points on repeated nav-stuck or failed jump paths.
- **`d4d8eb83` (OG 3.0s lift-wait timeout & `OriginControl_Think` guard):** Added `lift_wait_time` aborting stopped-lift waits after `3.0s` (`ideal_bot_step_wip.cpp:301`), gated `OriginControl_Think` anti-stuck kicks on `!waiting_on_lift` (`ai_weapon_helpers.cpp:539`), and fixed `lift_ground_vel` to include `lift.displacement()`.
- **`f7e93a9d` (OG `NearDrop`/`MidpointDrop` envpoint portal insertion & drop-jump guard):** Parsed `env_points` (`flags & 4 != 0`) into `PatrolPoint`, added `insert_og_portal_waypoint_if_drop_or_blocked` (`ideal_bot_step_wip.cpp:395-425`, `ideal_bot_obstacle.cpp:62-160`), and guarded `stuck_time >= 0.85` unstuck jumps over open >72u drops. Stopped `Cross_dm` LR300 from walking off the `#391 -> #392` stair chasm and lowered default overall `mean_dPos` from `512.7u -> 495.7u`.
- **`bdcff8cf` (Gate non-OG `advance_nav_los_lookahead` behind `--legacy-og-bugs`):** Suppresses spatial LOS corner-cutting chord lookahead when `legacy_og_bugs_enabled()` is true (matching OG graph-only traversal). Dropped `--legacy-og-bugs` overall `mean_dPos` **`487.6u -> 421.3u`** (`lagMean` **`298.9u -> 252.6u`**).
- **`25f21d53` (Fix `PickupKind::og_classname` armor classification):** Classified `item_armor_jacket` / `item_armor_combat` / `item_armor_body` by `amount` (`25`/`50`/`100`) instead of `max_armor` (all `200` in `loader_entities.rs`), eliminating false `target_cls` divergences in `compare-ai.py`.
- **`031aba4d` (OG `SpeedButton` slow-walk speed):** Added `og_slow_mode_wish_speed` (`201.57 u/s` forward/back, `251.97 u/s` strafe/diagonal at `max_speed = 320.0`, from `cl_forwardspeed=80`, `cl_sidespeed=100`, `PlayerCalculateCommandScale / 127.0`) and `is_waypoint_edge_slow` for `partial_ground`, edge waypoints (`env_points[0].1 & 3 != 0`), and ladder entry. Lowered default overall `mean_dPos` **`495.7u -> 473.1u`** (`lagMean` **`299.1u -> 280.9u`**) and `af_ctf` LR300 legacy **`343.6u -> 205.6u`**.
- **`2a7f3386` (OG `0.8x` turn-step scaling):** Added `og_nav_applied_turn_deg` matching `Turn()` (`* 1600.0`) → `ClientInputConsumeButtonFraction` (`* 0.0005 / frameDelta`) → `UpdateBotViewAnglesAndMove` (`* frameDelta`, or `* 1.5` with `SpeedButton`). Lowered default `lagMean` **`280.9u -> 274.0u`** and `Guards_ctf_2v2` Paul legacy **`511.6u -> 395.5u`**.
- **`5e15aed1` (OG 10 Hz `BotCmd` latching & `0.5` first-press fraction under `--legacy-og-bugs`):** Emulates `CSVPIdealBotObject::OnThink` (`bot_object.cpp:135-156`) 10 Hz command latching and `ClientInputConsumeButtonFraction` (`client_commands.cpp:323`) `0.5f` first-press halving under `legacy_og_bugs_enabled()`. Broke `400u`: `--legacy-og-bugs` overall `mean_dPos` **`423.5u -> 399.4u`** (`lagMean` **`269.0u -> 252.6u`**).
- **`93542745` (Re-latch 10 Hz `BotCmd` immediately on target/stop-state change under `--legacy-og-bugs`):** Matches `CIdealWorld::ThinkIdealWorldFrame` (`ideal_think.cpp:89-94`) running `RunIdealWorldSentences()` before `UpdateBotMovementAndAimControls()` in the same 10 Hz think frame. Fixed the `Cross_dm LR300` legacy bridge-edge oscillation (`590.4u -> 264.5u`, `lagMean` `578.3u -> 260.4u`), improved `Cross_dm Baster` legacy (`131.6u -> 116.6u`), and lowered `--legacy-og-bugs` overall `mean_dPos` **`399.4u -> 386.7u`** (`lagMean` **`252.6u -> 235.2u`**).
- **`2e936726` (OG `mfStayIfAheadHole` velocity guard & partial-ground `TraceAndSlideBotStep` fallback):** Added pure `og_stay_if_ahead_hole_velocity` matching `CIdealWorld::UpdateBotAimAndMovementVectors` (`ideal_bot_steering.cpp:144-252`, called at 10 Hz via `stay_ahead_hole_timer`) plus the `partial_ground && on_ground` horizontal-slide-then-downward fallback in `TraceAndSlideBotStep` (`ideal_jump.cpp:197-214`). Lowered default overall `mean_dPos` **`479.8u -> 466.6u`** (`lagMean` **`274.0u -> 269.1u`**, `Guards_ctf_2v2 Paul` `602.7u -> 403.7u`, `dl_ctf_2v2 LR300` `578.9u -> 492.2u`) and `--legacy-og-bugs` **`386.7u -> 378.6u`** (`lagMean` **`235.2u -> 231.3u`**, `Guards_ctf_2v2 Paul` `436.1u -> 307.7u`, `af_ctf LR300` `144.2u -> 117.6u`).
- **`093f2a49` (OG `DOM_ATTACK_ENEMY_POINTS_Think` 1.0s / `DOM_FREE_WALKER_Think` 1.5s cadence):** Only selects a new DOM control point and compares against `best_dom_score` when `dom_think_fired` is true (`ideal_assault_callbacks.cpp:3240, 3340-3452`), and wakes `OB_FindItem` within `<= 0.2s` when an active DOM point is captured (`GoKuda_Nito_Autorun` `0x100bef70` -> `FindItem_event_entry` `0x100b86b0`). Lowered `--legacy-og-bugs` overall `mean_dPos` **`378.6u -> 349.5u`** (`lagMean` **`231.3u -> 212.5u`**, `tmm_dom Baster` `788.8u -> 339.0u`, `lagMean` `306.6u -> 51.9u`, `tmm_dom LR300` `520.3u -> 420.1u`, `lagMean` `224.4u -> 70.2u`, `dem_dom LR300` `469.6u -> 373.2u`) and default **`466.6u -> 448.6u`** (`lagMean` **`269.1u -> 256.6u`**, `tmm_dom Baster` `844.5u -> 558.6u`, `lagMean` `329.7u -> 96.9u`).
- **`0cd78fa9` (Zero wish when all step-probe candidates are rejected):** Matches `CIdealWorld::UpdateBotMovementAndAimControls` (`ideal_bot_aim_wip.cpp:749-769`): when `TraceAndSlideBotStep` rejects every candidate (`choice == -1 && fallback == -1`), emits `[0.0, 0.0]` instead of falling back to `unprobed_dir` or unprobed 8-way steering. Fixed `cross_dm_stair_climb_does_not_turn_into_railing_and_fall`; updated the outdated assertion in `per_bot_item_goal_scores_match_og_baster_and_lr300_logs`. Benchmarks: legacy `349.5u -> 349.3u` (`lagMean` `212.5u -> 212.6u`), default `448.6u -> 448.5u` (`lagMean` `256.6u -> 256.4u`).
- **`a90eacda` (Deviation cooldown wish release & `160u` drop rejection):** Matches `OTHER_Deviation_Think` (`ai_other_deviation_wip.cpp:350-485`), `GL/RL_Deviation_Think` (`ideal_evasion.cpp:270-335`), and `EvaluateBotDeviationStepCost` (`ideal_actor_callbacks.cpp:1150`): rejects deviation jumps landing more than `160u` below takeoff origin and stops holding `wish` across the `0.3s` cooldown window so normal navigation steering runs in air and on landing. Fixed `af_ctf_baster_does_not_backpedal_via_deviation`; updated `shipped_map_deviation_checks_impacts_fuse_and_hazards`. Benchmarks: legacy `349.3u -> 350.9u` (`lagMean` `212.6u -> 217.6u`), default `448.5u -> 451.4u` (`lagMean` `256.4u -> 256.2u`).
- **`19c0b9a6` (OG `OB_Respawn` `0.35s` spawn-boot idle window under `--legacy-og-bugs`):** Matches `CSVPIdealBotObject::OnSpawn` (`bot_object.cpp:132`) and `AICallback_Respawn_Check` (`ai_weapon_helpers.cpp:32`): holds freshly spawned bots idle in `OB_Respawn` for `0.35s` (skipping combat, objectives, deviation, `stay_ahead_hole`, and `BotCmd` latching) before first movement integrates at `t=1.40s -> 1.50s`. Lowered `--legacy-og-bugs` overall `mean_dPos` **`350.9u -> 328.1u`** (`lagMean` `217.6u -> 242.4u`), snapping 7 bot-tracks to `lag = 0.0s ± 0.1s` (`Cross_dm Baster 90.9u/+0.0s`, `Cross_dm LR300 255.8u/+0.0s`, `Requiem_tdm Baster 186.7u/+0.0s`, `Orcstone_dm Baster 160.3u/+0.1s`, `Orcstone_dm LR300 212.9u/-0.1s`, `af_ctf Baster 47.3u/-0.1s`, `tmm_dom Baster 147.1u/+0.0s`). Default mode unchanged (`451.4u / lagMean 256.2u`).
- **`156ad2b0` (Pass hull center Z `feet + 32` to `FindItem_Think` `fP` scoring):** Matches `AICallback_FindItem_Think` (`ai_weapon_helpers.cpp:1338`), `AICallback_Lr300_FindItem_Think` (`ai_combat.cpp:337`), and `AICallback_Mario_FindItem_Think` (`ai_decisions.cpp:340`). Lowered default overall `mean_dPos` **`451.4u -> 438.4u`** (`lagMean` `256.2u -> 251.9u`, `dem_dom LR300` `594.5u -> 299.7u`).
- **`ae64f986` (Redirect horizontal velocity on `CHANGE_BY_POINT_AND_JUMP` launch):** Matches `StepBotNavigationPath` `case Jump:` (`ideal_bot_step_wip.cpp:768-792`): redirects horizontal velocity along `normalize_xy(next_wp - jp) * max_speed` when launching the jump edge (plus `jump_launch` re-latch under `--legacy-og-bugs`). Added regression test `og_change_by_point_and_jump_redirects_horizontal_velocity`. Benchmarks: default **`438.4u -> 436.6u`** (`lagMean` `251.9u -> 251.6u`, `tmm_dom LR300` `559.1u -> 518.3u`, `max_dPos` `1312.7u -> 972.6u`), legacy **`335.8u / 241.5u`** (`tmm_dom LR300` `528.2u -> 492.1u`, `max_dPos` `1170.8u -> 1006.6u`).
- **`b04f7923` (Swimming `BlockedTrace` portal insertion & `poi_type == 7` ladder-waypoint classification):** Matches `StepBotNavigationPath` (`ideal_bot_step_wip.cpp:336-425`), `CheckBotNavigationObstacleAndTrace` (`ideal_bot_obstacle.cpp:62-160`), and `HasBotReachedPathDescriptor` (`ideal_path_transitions.cpp:160-170`): enables `BlockedTrace` portal insertion while swimming (keeping `NearDrop`/`MidpointDrop` land-only, removing the spurious `player_on_ladder(wp)` early return, and recording `best_blocked_*` fallback for `<= 24u` portals), and classifies ladder waypoints by RMP `poi_type == 7` (`is_ladder_waypoint`) instead of `CONTENTS_LADDER` box overlap. Added `og_swimming_blocked_trace_inserts_env_portal_around_guards_pier`; cleared the `Guards (CTF) bot=3 (Cat2/Mario)` underwater pier/ladder soak freeze (6/6 soak maps now pass with 0 issues). Benchmarks: legacy **`335.8u -> 333.8u`** (`lagMean` `241.5u -> 240.2u`), default **`436.6u -> 437.2u`** (`lagMean` `251.6u`).
- **`11c82e55` (Parse RMP `freewatersurface` and gate `Swimming_Think` jump on it):** Matches `CWaypointNode::navFlags` (`waypoint_nodes.cpp:97, 366, 659`) and `AICallback_Swimming_Think` (`ai_weapon_helpers.cpp:412`: `if (!bot->currentWaypoint || bot->currentWaypoint->navFlags) actionButtons |= 0x800;`). Added `patrol_graph_parses_freewatersurface`. Benchmarks unchanged: legacy `333.8u / 240.2u`, default `437.2u / 251.6u`.
- **`8a74aba8` (`R_BaseOrgCtrl` underwater item scoring penalty):** Matches `ai_item_scoring.cpp:586-596`: switched from `has_breakaway` to `item_has_water` + `!item_free_water_surface` (`-100`, `-300` if dry, `-400` if `!navFlags`, `-50` if `!same_refpoint`, `-(dist.min(500) - 100) * 10`). Per-bot overrides (`Baster`/`Mario`/`Lr300`/`Ron`/`Gregor`) remain unchanged (`ai_decisions.cpp:1767`, `ai_combat.cpp:431, 471`). Benchmarks unchanged (`333.8u / 240.2u` legacy, `437.2u / 251.6u` default).
- **`7b758060` (`CHANGE_BY_POINT_AND_FLY` drop-point tracking & OG `case Fly` speed/probe rules):** Matches `ideal_bot_steering.cpp:173`, `ideal_bot_aim_wip.cpp:643`, `ideal_bot_step_wip.cpp:192-265, 334`, and `ideal_path_transitions.cpp:193-195`: stores `nav_fly_point`, skips step-probe / stay-ahead-hole / portal insertion / LOS lookahead on the active fly point, blends takeoff horizontal velocity toward `next_wp`, and fixes `tmm_dom LR300` falling into the `z = -709` pit (`lagMean` `240.2u -> 238.9u`, `tmm_dom Baster` legacy `lagMean` `118.2u -> 105.4u`). Added `og_ledge_drop_fly_point_disables_step_probe_and_clears_tmm_dom_gap`.
- **`0e4a11e5` (Portal-insertion previous-entry guard):** Matches `CheckBotNavigationObstacleAndTrace` (`ideal_bot_obstacle.cpp:72`): skips re-inserting portals when `active_nav_path[cursor - 1]` is already an off-graph portal (`find_node_near(..., 16.0).is_none()`), eliminating 60-node portal spam (`dl_ctf_2v2 LR300` legacy `578.5u -> 488.9u`, default overall `440.5u -> 440.2u`).
- **`e728e7c0` (`FindItem_Think` `+3.0s` deferral while `OB_TakeItem` is active, `TakeItem_Check` `CheckEntityNeedsItemOrAmmo`, & unconditional `DOM_S_Check_Point` preemption):** Matches `ai_weapon_helpers.cpp:1244-1248`, `ai_combat.cpp:188-192`, `ai_decisions.cpp:210-214`, `ai_weapon_helpers.cpp:140-143`, `ideal_values.cpp:19-25`, and `ideal_weapon_decisions.cpp:192-265`. Dropped `Orcstone_dm LR300` legacy **`211.3u -> 69.9u`** (`lagMean` `190.4u -> 54.0u`, `postDiv` `5.5s -> 11.6s`), `Requiem_tdm LR300` **`656.3u -> 452.3u`**, fixed `Orcstone_dm Baster` legacy `OG/Nat 239/220 -> 239/240`, and lowered legacy overall `337.3u -> 333.8u` (`lagMean` `240.4u -> 235.8u`, default `lagMean` `260.3u -> 259.5u`). Extended `find_item_cooldown_does_not_fall_through_and_clamps_on_take_item_completion`.
- **`84ada192` (`C_EnemyState.points[0]` known-position item-danger scoring):** Matches `AICallback_Lr300_FindItem_Think` (`ai_combat.cpp:249-291`), `AICallback_Mario_FindItem_Think` (`ai_decisions.cpp:265-305`), and `AICallback_C_EnemyState_Init` (`ideal_actor_callbacks.cpp:624-647`). Separates live `enemy->origin` (`distances[i]`) from `C_EnemyState.last_seen_pos` (`item->origin - points[0]`): default mode skips unseen enemies (no wallhack and no `(0,0,0)` ghost danger zone), while `--legacy-og-bugs` emulates OG's zero-initialized `[0, 0, 0]` `points[0]`. Dropped legacy overall **`333.8u -> 300.2u`** (`lagMean` `235.8u -> 211.2u`), `enter_dm LR300` **`638.4u -> 206.9u`** (`postDiv` `1.4s -> 8.3s`), `Cross_dm LR300` **`476.5u -> 222.4u`** (`postDiv` `1.4s -> 6.8s`), and `Requiem_tdm LR300` **`452.3u -> 437.4u`** (`postDiv` `1.4s -> none`). Added `find_item_enemy_proximity_uses_known_pos_matching_og_cross_lr300`.
- **`e7472b5a` (Do not wake `FindItem` early on `DOM_OB_Check_Point` capture):** `AICallback_DOM_CHECK_POINT_Check` (`ideal_assault_callbacks.cpp:469`) returns control to its `parentGoal` (`DOM_OB_ATTACK_ENEMY_POINTS` / `DOM_OB_FREE_WALKER`), which do NOT bind `GoKuda_Nito_Autorun` in `Data/Scripts/*.map` (confirmed in OG `tmm_dom` `Baster*.log` frames `00033..00046`). Removed the spurious `find_item_think_timer.min(0.2)` clamp on capture completion and added `dom_check_point_capture_does_not_wake_find_item_early`. Benchmarks unchanged (`441.2u / 259.5u` default, `300.2u / 211.2u` legacy).
- **`8eebed21` (Keep `visible_wp_cache` populated for `CTF_OB_BaseDefender` on spawn under `--legacy-og-bugs`):** In OG `CTF_Main_Think` (`ideal_assault_callbacks.cpp:2215`), bots start as `CTF_OB_Carrier` on frame 3 while `currentWaypoint == NULL` and demote to `CTF_OB_BaseDefender` at frame 10 after `currentWaypoint` is initialized. Exempted `BaseDefender` from `skip_spawn_wp_cache` so `CTF_R_BaseDefender`'s `-1200` penalty (`ideal_assault_callbacks.cpp:2466`) does not reject spawn-adjacent armor/weapons and sleep `4.0s`. Added `legacy_ctf_base_defender_populates_wp_cache_and_scores_spawn_armor`. Dropped `--legacy-og-bugs` overall **`300.2u -> 288.0u`** (`lagMean` **`211.2u -> 190.7u`**), `dl_ctf_2v2` (`OG/Nat 477/467 -> 477/480`, `KC 333.6u -> 241.2u`, `Ron 299.1u -> 236.6u`, `Paul 315.3u -> 177.0u`), and `Guards_ctf_2v2 LR300` **`443.8u -> 268.6u`** (`lagMean 107.3u -> 77.5u`). Default mode unchanged (`441.2u / 259.5u`).
- **`f4293922` (Suppress `GoKuda_Nito_Autorun` `<= 0.2s` clamp in `patrol.rs` during DOM role objectives):** Confirmed in `ideal_callbacks.cpp:74` and all 5 `Data/Scripts/*.map` files that `autorun` runs only on the active `mainObjective` and none of the 5 DOM role objectives bind `GoKuda_Nito_Autorun`. Guarded `patrol.rs:420` on `!in_dom_role` and removed the `far_wp` workaround from `dom_check_point_capture_does_not_wake_find_item_early`. Improved default overall **`441.2u -> 438.2u`** (`lagMean 259.5u -> 261.3u`), `tmm_dom Baster` default **`551.0u -> 497.9u`**, and `dem_dom Baster` legacy **`346.0u -> 276.7u`** (`lagMean 137.2u -> 127.6u`). Legacy overall shifted **`288.0u -> 288.6u`** (`lagMean 190.7u -> 191.8u`) solely because `dem_dom LR300` climbs faster past the OG ladder-stall (`343.9u -> 429.0u`).

---

## 5. Remaining Known Differences & Open Priorities

### Diagnosed Root Causes of Remaining Gap
1. **Remaining phase/divergence gap (`438.2u` raw → `261.3u` `lagMean` default; `288.6u` → `191.8u` legacy):**
   - **Multi-bot CTF `CTF_OB_Main` commander-election startup delay (`dl_ctf_2v2`, `Guards_ctf_2v2`):** In OG, all bots start as `CTF_OB_Carrier` (`t=1.20s`), run `CTF_OB_Commander` role election at frames 6–9 (`t=1.50..1.80s`), demote `KC`/`Ron` to `CTF_OB_BaseDefender` at frame 10 (`t=1.90s`), abort `OB_TakeItem` (`TAKEITEM_END_NOT_MAIN`) at frame 11 (`t=2.00s`), and only wake `OB_FindItem` at frame 14 (`t=2.30..2.40s`). Exempting `BaseDefender` from `skip_spawn_wp_cache` (`8eebed21`) fixed the `4.0s` idle rejection on spawn armor/weapons (`dl_ctf_2v2` `KC/Ron/Paul` and `Guards LR300` improved sharply), leaving mainly the `~1.0s` carrier/defender startup phase lead.
   - **Reverted experiment — `ComputeBotAvoidanceSteering` actor sidestep (`ideal_bot_steering.cpp:338-455`):** A tested sidestep fixed the `Guards KC` vs `LR300` head-on bump (`KC` legacy `377.3u -> 204.4u`/`250.3u`, lag `-2.6s -> +0.8s`/`+1.1s`), but exposed the `~1.0s` multi-bot CTF startup phase lead on `Guards LR300` and `dl LR300`, regressing overall benchmarks both proactively (`96u`: `446.3u / 261.2u` default, `304.1u / 199.8u` legacy) and tightened (`stuck_time > 0.0`, `48u`: `448.9u / 265.8u` default, `298.9u / 196.7u` legacy). Revisit only after multi-bot CTF startup phase lead is aligned (or when wiring `ComputeBotAvoidanceSteering` directly into a full `BlockedTrace` step handler).
   - **`Cross_dm` catwalk `subIndex`/`envFlags & 3` slow-walk (`LR300` `222.4u` legacy):** OG walks at `201.57 u/s` (`SpeedButton`) across `#215` and `#164` (`t=6.00..7.80s`) where `envFlags[desc.subIndex] & 3 != 0`, whereas `ShineNative`'s `is_waypoint_edge_slow` currently checks only `env_points[0]` (leaving `#164` at full sprint).
   - **`tmm_dom LR300` (`524.6u` legacy / `574.5u` default):** The `z = -709` pit fall is fixed by `7b758060`; the remaining delta is route direction divergence after landing cleanly on the `-208` deck (OG turns West, `ShineNative` routes South-East).
   - **Default-mode startup head start (`0.35s`):** Default mode intentionally skips the `OB_Respawn` boot idle delay (`438.2u` vs. `288.6u` legacy).
2. **Next actionable `ShineNative` parity items:**
   - Investigate/align `desc.subIndex` / `envFlags & 3` selection (`Cross_dm` `#215`/`#164` and `Polish1B_Check`).
   - Align `Guards_ctf_2v2` `KC`/`Ron` `BaseDefender` startup item order (`railgun -> armor` vs `armor -> railgun`) and `~1.0s` CTF startup cadence behind `--legacy-og-bugs`.
   - Combat, skill scaling (`s=9`), Assault (`ASS_*`), and 3v3 CTF parity.

### Remaining Known Benchmark Differences
1. **`enter_dm` `Baster` & `LR300`** — Verified OG bug (`C_ItemState_Think` `0x100a55b0` 5s stale-cache bug on empty `weapon_grenadelauncher`); `ShineNative` Baster grabs `item_health_mega` at `t=7.0s`, causing `LR300` to divert to `ammo_bullets` at `t=7.5s`.
2. **`dl_ctf_2v2` `LR300`, `Guards_ctf_2v2` `LR300`, `tmm_dom` `Baster`** — Same routes as OG with `~1–3s` startup/cornering timing lead; in `dl_ctf_2v2`, OG `LR300` also flips roles via the `t=1.7s` dual-commander race.
3. **`Guards_ctf_2v2` `Paul`** — Remaining delta is OG Paul stalling at `(-1580, -459)` for `4s`.
4. **`Requiem_tdm` `LR300`** — OG stalls on a ramp lip for `8s` (`OG_spd = 105.5 u/s`).
5. **`dem_dom` `LR300`** — OG stalls on the first ladder at `t=7..13s`, whereas `ShineNative` climbs and descends cleanly.

### Optional Future Work
- **Combat, skill scaling (`s=9`), Assault (`ASS_*`), and 3v3 CTF:**
  - All shipped maps pass `all_maps_bots_do_not_freeze_or_oscillate` with 0 issues.
  - Test `Cross` at `s=9` and `mining` 2v2/3v3 CTF.
  - Test `--no-pin-spawns` on `af` CTF and `dem_dom` DOM.
  - Inspect `AICallback_ASS_*` (`0x1009cf00..0x1009fc90`) if Assault bot parity is needed.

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
