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
- *(Current commit)* — **`Implement all 43 OG EE_* callbacks and fix OB_Walk NOT_MAIN and S_Walk cadence parity`** (`560.0u` -> **`532.6u`** default / `526.0u` -> **`517.5u`** legacy; **8/8 soak maps pass**!):
  - Added portable `src/engine/ee_logic.rs` covering all 43 `EE_*` callbacks (`0x1009fcf0..0x100a4760`) + helpers (`0x100a1930`, `0x100a19b0`, `0x100a1a20`, `0x100a1a50`, `0x100a1b00`, `0x100a3fa0`), `sv_GameType`/`Developer` cvars & console commands, `has_ee_main` in `BotIdealProfile`, `ShineNative --ai-trace --mode sex --developer <f32>`, close-contact `nHullRadius = 4/5` collision bypass, `"FUCKME"` chat (`Say_event_entry` `0x100c42a0`), and `LR300` gibs (`0x1009ff90`).
  - Fixed `now_ee` clock source in `sim_bots.rs` (`self.last_time.get().max(self.rotator_time)`).
  - Fixed `OB_Walk` `NOT_MAIN` cancellation (`AICallback_Walk_Check` `0x100bb420`) when CTF/pickup or DOM objectives take over `pMain_objective`.
  - Fixed `S_Walk` emission gating (`0x100b7c90:117`, `0x1007b350:106`, `0x10081800:98`, `0x10096c60:74-91`): new `OB_Walk` requires `OB_FindItem` cadence (`ran_find_item_think || find_item_think_timer <= 0.0`) and `dist3(bot, own_stand) <= 200.0u` when `BaseDefender` is active (keeping `nav_handled = true` so it never falls through into `patrol_spawns`).
  - Verified: **11/11** targeted AI & `EE_*` tests passed, **8/8** release soak maps (`af,Cross,enter,dem_dom,tmm_dom,blade,konst,scf`) passed with 0 issues.

---

## 3. Current Benchmark Baseline (`--duration 12.0 --dt 0.05 --rng const:16383`)

- **Default mode (`/tmp/ai-base-ee.json`):** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 532.6u`** (down from `560.0u` / `714.5u`!).
- **`--legacy-og-bugs` mode:** 9/9 scenarios (0 errors), 22 bot-tracks, **overall `mean_dPos = 517.5u`** (down from `526.0u` / `715.4u`!).

| Scenario | Bot | OG/Nat | Default `mean_dPos` | `max_dPos` | `postDiv` | `--legacy-og-bugs` `mean_dPos` |
|---|---|---:|---:|---:|---:|---:|
| `enter_dm` | Baster | 239/240 | 1098.9u | 2333.3u | 4.6s | 1089.8u |
| `enter_dm` | LR300 | 239/240 | 314.6u | 1078.0u | 1.4s | 324.2u |
| `Cross_dm` | Baster | 239/240 | 369.2u | 737.6u | 5.2s | 369.2u |
| `Cross_dm` | LR300 | 239/240 | 579.5u | 1191.8u | 1.4s | 580.7u |
| `Requiem_tdm` | Baster | 239/240 | 342.0u | 664.9u | 1.4s | 492.1u |
| `Requiem_tdm` | LR300 | 239/240 | 576.2u | 1044.7u | 1.4s | 601.1u |
| `Orcstone_dm` | Baster | 239/240 | 334.6u | 514.2u | 1.4s | 289.3u |
| `Orcstone_dm` | LR300 | 239/240 | 736.6u | 1402.6u | 1.4s | 441.7u |
| `af_ctf` | Baster | 239/240 | 303.4u | 714.4u | none | 303.4u |
| `af_ctf` | LR300 | 239/240 | 764.4u | 1377.0u | none | 764.4u |
| `dl_ctf_2v2` | KC | 477/480 | 352.8u | 688.7u | 1.4s | 306.8u |
| `dl_ctf_2v2` | LR300 | 477/480 | 712.9u | 1402.8u | 1.7s | 712.9u |
| `dl_ctf_2v2` | Ron | 477/480 | 368.8u | 677.0u | 1.4s | 358.9u |
| `dl_ctf_2v2` | Paul | 477/480 | 461.0u | 1035.9u | 1.7s | 437.5u |
| `Guards_ctf_2v2` | KC | 477/480 | 667.6u | 1168.1u | 1.4s | 563.6u |
| `Guards_ctf_2v2` | LR300 | 477/480 | 625.0u | 955.7u | 1.7s | 625.0u |
| `Guards_ctf_2v2` | Ron | 477/480 | 399.1u | 1529.3u | 1.4s | 410.4u |
| `Guards_ctf_2v2` | Paul | 477/480 | 256.2u | 548.4u | 1.7s | 256.2u |
| `dem_dom` | Baster | 239/240 | 697.5u | 1637.5u | 1.6s | 697.5u |
| `dem_dom` | LR300 | 239/240 | 520.0u | 1009.5u | 5.1s | 520.0u |
| `tmm_dom` | Baster | 239/240 | 770.6u | 1187.6u | 1.7s | 770.6u |
| `tmm_dom` | LR300 | 239/240 | 466.1u | 885.9u | 1.6s | 469.7u |

---

## 4. Prioritized Next Parity Fixes (Step 4)
1. **Confirmed real `.map` typo bug in `src/engine/bot_logic.rs:1090`:** All 5 `Data/Scripts/*.map` files spell `"&JUMP_TO_TRACE_FORWARD1_WEIGTH"` (`WEIGTH`), so `bot_logic.rs` silently fell back to default `180.0` instead of `Gregor=15`, `Lr300=30`, `Baster=150`, `Ron=250`, `Mario=180`.
2. **`tmm_dom` `LR300` ledge stall (`(-207.2, 1008.0, -112.0)` -> `wp=(-207.0, 949.0, -50.0)`, `+62u` above feet)** and `Baster` (`770.6u`).
3. **`af_ctf` `Baster` backward-jump loop at `t=10.60/11.50/12.30`** (`baster.map` has `"&JUMP_BACKWARD_WEIGHT" "350"`; also inspect `LR300` north 52-hop vs south 54-hop route choice `0x100d1f10` / `0x100dbe50`).
4. **`enter_dm` `Baster` (`1098.9u`) & `dem_dom` (`Baster=697.5u`, `LR300=520.0u`)**.
5. **`Guards_ctf_2v2`, `dl_ctf_2v2`, `Orcstone_dm`, and `leonova` TDM soak / `s=9` combat parity**.

---

## 5. Preserved Intentional OG Bugfixes (Default Mode)
All 8 verified OG bugs remain fixed in default mode and toggleable via `--legacy-og-bugs` / `SHINE_AI_LEGACY_OG_BUGS=1`. Default pathfinding remains `NavPathMode::OgRecursive` (`SHINE_AI_PATHING=og`). Pre-existing unrelated test failure: `airborne_acceleration_and_gravity_are_applied_to_player` in `step_player`.

## 6. Key References
- [AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md) — `ShineEng.dll` AI subsystem reference & 322-callback audit summary.
- [AI-PARITY-DIFF-HANDOFF.md](AI-PARITY-DIFF-HANDOFF.md) — step-by-step `compare-ai.py` / `ai-benchmark.py` / Ghidra workflow.
- [AI-DEBUGGING.md](AI-DEBUGGING.md) — `Shine.exe -dedicated` headless mode and deterministic hooks.
