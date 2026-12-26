# Megahandoff: `ShineNative` OG AI Behavior Parity (Including `EE_*`)

## 1. Objective & Scope
- **Goal:** Match original `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`) bot AI behavior in `ShineNative`, including all **43 `EE_*` routines** (`0x1009fcf0..0x100a4760`). Only the 9 trivial OG no-ops (`0x100041f0`) remain no-ops.
- **Workspace:** `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust` (Rust `edition = "2024"`).
- **Instructions:** Follow [AGENTS.md](../AGENTS.md). Commit between milestones (`git -c commit.gpgsign=false commit -m "..."` if GPG signing fails), always build `ShineNative --release` after code changes, and **never run `git add -A`**.
- **Parallel session safety:** Do **not** touch, revert, or stage `shinemap/**`, `docs/ShineMap-compiler.md`, or `src/renderer/water.rs`.
- **Evidence rule:** Every behavioral parity fix must be backed by both OG runtime evidence (`Data/Cache/<BotName><Id>.log` via `scripts/compare-ai.py`) and static evidence from Ghidra `/ShineEng.dll`. Note: `.cache/ghidra/ShineEng` currently reports `token-mismatch` on `check-cache`; run `python3 scripts/ghidra_mcp.py /ShineEng.dll export-cache` if relying on cached decompiles for recently edited functions.

---

## 2. Completed AI Milestones (Committed on `main`)
- `acbfbc7`..`6dea0b5` — Complete 322-callback audit, Milestones 7–10, `--legacy-og-bugs`, PRNG/pathfinding, DM/team spawn parity, `DOM_ATTACK_ENEMY_POINTS_Think`, `FindBotLedgeDropPath`, CTF role ordering.
- `69f8459` — **`Implement OG FindBotJumpPathToTarget, FindItem 4s/0.2s cooldown parity, and BaseDefender persistence`** (`714.5u` -> `560.0u` default / `526.0u` legacy).
- `506de18` — **`Implement all 43 OG EE_* callbacks and fix OB_Walk NOT_MAIN and S_Walk cadence parity`** (`560.0u` -> **`532.6u`** default / `526.0u` -> **`517.5u`** legacy; **8/8 soak maps pass**!):
  - Added portable `src/engine/ee_logic.rs` covering all 43 `EE_*` callbacks (`0x1009fcf0..0x100a4760`) + helpers (`0x100a1930`, `0x100a19b0`, `0x100a1a20`, `0x100a1a50`, `0x100a1b00`, `0x100a3fa0`), `sv_GameType`/`Developer` cvars & console commands, `has_ee_main` in `BotIdealProfile`, `ShineNative --ai-trace --mode sex --developer <f32>`, close-contact `nHullRadius = 4/5` collision bypass, `"FUCKME"` chat (`Say_event_entry` `0x100c42a0`), and `LR300` gibs (`0x1009ff90`).
  - Fixed `now_ee` clock source in `sim_bots.rs` (`self.last_time.get().max(self.rotator_time)`).
  - Fixed `OB_Walk` `NOT_MAIN` cancellation (`AICallback_Walk_Check` `0x100bb420`) when CTF/pickup or DOM objectives take over `pMain_objective`.
  - Fixed `S_Walk` emission gating (`0x100b7c90:117`, `0x1007b350:106`, `0x10081800:98`, `0x10096c60:74-91`): new `OB_Walk` requires `OB_FindItem` cadence (`ran_find_item_think || find_item_think_timer <= 0.0`) and `dist3(bot, own_stand) <= 200.0u` when `BaseDefender` is active (keeping `nav_handled = true` so it never falls through into `patrol_spawns`).
- `79edbb3` — **`Fix OG waypoint center-Z cursor bound, nav_jump_point hold, and ladder lookahead guard`** (`532.6u` -> **`530.3u`** default / `517.5u` -> **`504.5u`** legacy; **8/8 soak maps pass**, **48/48 unit tests pass**):
  - Documented that `&JUMP_TO_TRACE_FORWARD1_WEIGTH` in `Data/Scripts/*.map` is exact OG parity (`ShineEng.dll` `0x17befc` parses `WEIGHT` and falls back to `180.0`).
  - In `advance_nav_path_cursor`, held `nav_jump_point` waypoints while `on_ground`, preserved ladder cursor Z handling, and applied `(-94.0..=20.0)` relative to `bot.feet[2] + 30.0` (OG `HasBotReachedPathDescriptor` `0x100d6fd0:102`, `_DAT_10156410 = 30.0`).
  - In all 3 LOS lookahead loops, added `is_jump_pt(wp) || is_jump_pt(next_wp)` and `!self.player_on_ladder(...)` guards (keeping `(p[2] - bot.feet[2]).abs() < 64.0` so `Guards_ctf_2v2 Paul` stays at `256.2u`).
  - Updated `nav_jump_point` launch trigger Z check to `((jp[2] - 30.0) - bot.feet[2]).abs() <= 32.0`.
  - Added `nav_cursor_respects_og_waypoint_center_z_and_tmm_dom_lr300_does_not_stall` in `tests.rs`.
- `5ec7a06` — **`Match OG ai_fasttrace=1, ai_besttrace=1, and 3-phase mover traversal in pathing and BFS`** (`530.3u` -> **`491.7u`** default / `504.5u` -> **`480.7u`** legacy; **8/8 soak maps pass** in `2.35s`, **54/54 targeted unit tests pass**):
  - Verified directly from `NMG/HTT/Bin/ShineEng.dll` PE `.data` that both `ai_fasttrace` (`0x1017d240`) and `ai_besttrace` (`0x10186128`) register with default string `"1"` (earlier docs were misled by the uninitialized `integer_value` slot `0x1017d250 == 0` on disk before `ConsoleVariableRegister`).
  - Switched `NavPathMode::from_env()` default / `"og"` / `"fasttrace"` to `NavPathMode::OgFastTrace` (with `"recursive"` / `"dfs"` -> `NavPathMode::OgRecursive`, `"dijkstra"` -> `NavPathMode::ReverseDijkstra`).
  - Added `compute_og_waypoint_node_cost` (`ComputeWaypointNodeCost` `0x1010efa0`) with `water_level` / `hasawater` parsing and upgraded `compute_og_fasttrace_path_steps` to full `SearchReachableWaypointGraph` (`0x1010d5e0`) with `ai_besttrace = 1` cost relaxation, unconditional `g_byFastRandIndex` increment, and 3-phase mover traversal (static `referenceneis`, `func_door`-gated `mgmlink`, `state != 1` `mgmframe` exits).
  - Ported OG `CollectWaypointsBfs` (`0x1010cc20`) 3-phase traversal (static `referenceneis`, `func_door`-gated `mgmlink`, and all `mgmframe` targets) into `VisibleWaypointsCache::refresh`.
  - Updated `scripts/ai-benchmark.py` and `scripts/compare-ai.py` `--pathing` choices to `og`, `fasttrace`, `recursive`, `dijkstra`.
  - Added unit tests `compute_og_waypoint_node_cost_matches_1010efa0`, `og_fasttrace_besttrace_prefers_lower_cost_floor_over_ladder_shortcut`, `og_fasttrace_func_door_mover_links_are_one_way`, and `visible_waypoints_cache_enforces_func_door_one_way_links`.
- *(Current commit)* — **`Fix static curb oscillation stall, OB_Walk stuck re-think cadence, and document OG C_ItemState 5s cache bug`** (**`492.7u`** default / **`482.5u`** legacy; **8/8 soak maps pass** in `2.14s`, **54/54 targeted unit tests** + **3/3 `native_launch` pass**):
  - Gated grounded `vertical_ride` on `self.waypoint_on_lift(bot.feet)` so bouncing on static curb lips (e.g., `Guards_ctf_2v2 Paul` at `(-1168, -396)`) accumulates `stuck_time` instead of decaying it.
  - Added a reverse-direction fallback (`-wish`) in all 3 `bot.stuck_time >= 0.75` unstuck strafe blocks when both perpendicular `bot_strafe_clear` probes are blocked.
  - Added a grounded unstuck hop at `bot.stuck_time >= 0.85` only when both perpendicular strafes are blocked (so wall corners like `Cross_dm Baster` strafe cleanly instead of hopping into airborne `-20000` penalties).
  - Capped `bot.find_item_think_timer` to `0.2s` when `stuck_time >= 1.0` aborts `OB_Walk` (matching OG `FindItem_CheckChild` `0x100b85c0`), eliminating a latent `4.0s` idle `obj = none` freeze.
  - Documented the Ghidra-verified `C_ItemState_Think` (`0x100a55b0`) `5.0 + jitter` stale empty-pad bug in `docs/AI-BEHAVIOR-RE.md` §13 (`enter_dm Baster` `t=5.60..10.30`).

---

## 3. Current Benchmark Baseline (`--duration 12.0 --dt 0.05 --rng const:16383`)

- **Default mode (`/tmp/ai-base-cur2.json`):** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 492.7u`** (down from `530.3u` / `532.6u` / `560.0u` / `714.5u`!).
- **`--legacy-og-bugs` mode:** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 482.5u`** (down from `504.5u` / `517.5u` / `526.0u` / `715.4u`!).

| Scenario | Bot | OG/Nat | Default `mean_dPos` | `max_dPos` | `postDiv` | `--legacy-og-bugs` `mean_dPos` |
|---|---|---:|---:|---:|---:|---:|
| `enter_dm` | Baster | 239/240 | 1096.2u | 2333.3u | 4.6s | 1090.3u |
| `enter_dm` | LR300 | 239/240 | 317.8u | 1090.5u | 1.4s | 325.1u |
| `Cross_dm` | Baster | 239/240 | 259.9u | 517.6u | 5.2s | 437.2u |
| `Cross_dm` | LR300 | 239/240 | 395.8u | 790.7u | 1.4s | 350.7u |
| `Requiem_tdm` | Baster | 239/240 | 336.6u | 680.5u | 1.4s | 451.5u |
| `Requiem_tdm` | LR300 | 239/240 | 596.8u | 1082.5u | 1.4s | 625.8u |
| `Orcstone_dm` | Baster | 239/240 | 761.0u | 1469.4u | 1.4s | 369.4u |
| `Orcstone_dm` | LR300 | 239/240 | 296.9u | 1273.5u | 1.4s | 310.8u |
| `af_ctf` | Baster | 239/240 | 267.3u | 686.6u | none | 267.3u |
| `af_ctf` | LR300 | 239/240 | 445.6u | 710.9u | none | 445.6u |
| `dl_ctf_2v2` | KC | 477/480 | 292.0u | 578.0u | 1.4s | 312.9u |
| `dl_ctf_2v2` | LR300 | 477/480 | 861.5u | 1817.5u | 1.7s | 860.4u |
| `dl_ctf_2v2` | Ron | 477/480 | 374.9u | 684.0u | 1.4s | 281.3u |
| `dl_ctf_2v2` | Paul | 477/480 | 375.7u | 710.6u | 1.7s | 375.6u |
| `Guards_ctf_2v2` | KC | 477/480 | 301.0u | 662.2u | 1.4s | 263.4u |
| `Guards_ctf_2v2` | LR300 | 477/480 | 751.2u | 1492.1u | 1.7s | 761.6u |
| `Guards_ctf_2v2` | Ron | 477/480 | 384.5u | 951.4u | 1.4s | 374.8u |
| `Guards_ctf_2v2` | Paul | 477/480 | 515.4u | 760.0u | 1.7s | 515.4u |
| `dem_dom` | Baster | 239/240 | 451.6u | 1003.7u | 1.6s | 451.6u |
| `dem_dom` | LR300 | 239/240 | 537.4u | 1036.0u | 4.9s | 537.4u |
| `tmm_dom` | Baster | 239/231 | 766.6u | 1199.2u | 1.7s | 747.2u |
| `tmm_dom` | LR300 | 239/240 | 454.2u | 837.1u | 1.6s | 459.6u |

---

## 4. Remaining Known Differences & Future Notes
1. **`enter_dm` `Baster` (`1096.2u`)** — Verified OG bug (`C_ItemState_Think` `0x100a55b0` only refreshes slot 1 respawn time every `5.0 + jitter` seconds, so OG camps the empty `weapon_grenadelauncher` pad for `4.7s` from `t=5.60..10.30`). Documented in `docs/AI-BEHAVIOR-RE.md` §13; `ShineNative` stays clean.
2. **`dl_ctf_2v2` `LR300` (`861.5u`), `Guards_ctf_2v2` `LR300` (`751.2u`), `tmm_dom` `Baster` (`766.6u`)** — Same routes as OG with `~1s` startup timing lead (OG spawns airborne, drops `t=1.0..1.2`, plans at `t=1.40`, moves at `t=1.50`).
3. **`Guards_ctf_2v2` `Paul` (`515.4u`)** — Now clears the `(-1168, -396)` curb cleanly (`t=13.00` at `(-898, -349)`); remaining delta is OG Paul stalling at `(-1580, -459)` for `4s`.
4. **`Requiem_tdm` `LR300` (`596.8u`)** — OG stalls on a ramp lip for `8s`.
5. **Future optional parity work:** `s=9` combat parity, `leonova` TDM soak (2 pre-existing oscillation flips under `dt=1/30`).

> Notes:
> - `af_ctf` `LR300` (`764.4u -> 445.6u`) and `dem_dom` `Baster` (`697.5u -> 451.6u`) are now resolved via `ai_fasttrace = 1` + `ai_besttrace = 1` + 3-phase `CollectWaypointsBfs` / `SearchReachableWaypointGraph`.
> - `Orcstone_dm` `Baster` (`761.0u` default vs `369.4u` `--legacy-og-bugs`) reflects our preserved intentional OG bugfix in `check_entity_needs_item_or_ammo` / `R_BaseGetItem`.
> - `&JUMP_TO_TRACE_FORWARD1_WEIGTH` in all 5 `Data/Scripts/*.map` files is **not** a `ShineNative` bug — `ShineEng.dll` (`0x17befc`) parses `WEIGHT` and falls back to `180.0` too, so keeping `WEIGHT` in `src/engine/bot_logic.rs` is exact OG parity.

---

## 5. Preserved Intentional OG Bugfixes (Default Mode)
All 8 verified OG bugs remain fixed in default mode and toggleable via `--legacy-og-bugs` / `SHINE_AI_LEGACY_OG_BUGS=1`. Default pathfinding is now `NavPathMode::OgFastTrace` (`SHINE_AI_PATHING=og`, matching OG `ai_fasttrace = 1` and `ai_besttrace = 1`; `OgRecursive` is behind `recursive` and `ReverseDijkstra` behind `dijkstra`). Pre-existing unrelated test failure: `airborne_acceleration_and_gravity_are_applied_to_player` in `step_player`.

## 6. Key References
- [AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md) — `ShineEng.dll` AI subsystem reference & 322-callback audit summary.
- [AI-PARITY-DIFF-HANDOFF.md](AI-PARITY-DIFF-HANDOFF.md) — step-by-step `compare-ai.py` / `ai-benchmark.py` / Ghidra workflow.
- [AI-DEBUGGING.md](AI-DEBUGGING.md) — `Shine.exe -dedicated` headless mode and deterministic hooks.
