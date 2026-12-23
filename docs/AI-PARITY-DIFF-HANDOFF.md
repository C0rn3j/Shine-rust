# AI Parity Debugging & Fix Handoff (OG `Shine.exe` vs. `ShineNative`)

This document is a step-by-step playbook for systematically finding, diagnosing, and fixing bot AI discrepancies between the original game (`Bin/ShineEng.dll`, run via our 32-bit Rust `Shine.exe -dedicated` under Wine) and our native Rust reimplementation (`ShineNative`).

Read [AGENTS.md](../AGENTS.md), [docs/AI-DEBUGGING.md](AI-DEBUGGING.md), and [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md) before making any changes.

---

## 1. Hard Rules & Guardrails (Read First)

1. **Fix ONE root cause per iteration, then re-run `scripts/compare-ai.py` and commit.** Do not bundle speculative edits together.
2. **Never guess OG behavior.** Every behavioral fix MUST be backed by TWO pieces of evidence:
   - Runtime evidence from OG's `Data/Cache/<BotName><Id>.log` (from `ai_write_bot_log 1; ai_ophistory 1`).
   - Static evidence from Ghidra `/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`) or [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md).
3. **Preserve authentic OG defaults:**
   - Default pathfinding MUST remain `NavPathMode::OgRecursive` (`SHINE_AI_PATHING=og`, matching `SearchWaypointPathRecursive` `0x100d1f10`). Do NOT switch the default to `ReverseDijkstra`.
   - Do NOT mutate `../NMG/HTT/` or `../Bin/` on disk. Always let `scripts/compare-ai.py` use a disposable staged directory.
4. **Do NOT "revert" intentional OG bugfixes** listed in [docs/AI-BEHAVIOR-RE.md §13](AI-BEHAVIOR-RE.md#13-shinenative-parity-notes--fixed-og-bugs):
   - Elektra weapon ID typo (OG writes `6` Hyperblaster instead of `7` Elektra in `EvaluateBotFightingWeaponScores`).
   - Shotgun eye-height subtraction after normalizing `dir.z` (`0x100b0050`).
   - Rocket launcher skill-0 cooldown bypass (`0x100b2da0`).
   - Yaw jitter overwriting pitch jitter (`0x100d03d0`).
   - CTF Pass 2 human-closest `BaseDefender` tie-breaker (`src/engine/ctf.rs`) — note this only applies when a human player (`id == 0`) is alive, which is not the case in bots-only `--ai-trace` runs.
5. **Do NOT break existing tests or freeze-sweep guarantees.** After any fix in `sim_bots.rs`, `bot_logic.rs`, `ctf.rs`, or `sim.rs`, verify unit tests and check `all_maps_bots_do_not_freeze_or_oscillate` on affected maps so you don't reintroduce bot freezes or oscillations.
6. **Leave unrelated local files untouched** (for example, do not overwrite or delete `docs/AI-HANDOFF.md` or unrelated edits in `docs/TODO.md`).
7. **Always rebuild `ShineNative` (`cargo build --release --bin ShineNative`) BEFORE re-running `scripts/compare-ai.py`**, because `scripts/compare-ai.py` executes `./target/release/ShineNative`!

---

## 2. Environment & Tooling Quick Check

Working directory for all commands below: `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust`.

Verify binaries exist (rebuild if missing or after code edits):

```sh
cargo build --release --bin ShineNative
# Only needed if you ever touch src/win32_bridge/:
cargo build --release --bin Shine --target i686-pc-windows-gnu
```

Key files you will read and edit:

| File | Role |
| --- | --- |
| `scripts/compare-ai.py` | Runs OG `Shine.exe -dedicated` (Wine) + `ShineNative --ai-trace` deterministically, aligns 10 Hz `[AI_TRACE]` logs, prints side-by-side timeline + decoded OG `CIdealWorld` rule log excerpt. |
| `src/frontend/map_view/sim_bots.rs` | Main `ShineNative` bot AI stepping (`step_bots_with_rules_and_projectiles`, `find_best_item`, `evaluate_bot_item_goal_score`, CTF/DOM/combat branches, movement, aiming, firing). |
| `src/engine/bot_logic.rs` | Waypoint graph parsing, `VisibleWaypointsCache` BFS, OG rule scoring helpers (`find_item_fp`, `ctf_take_item_score_delta`, `dom_*`, `base_org_ctrl`, etc.), `BotIdealProfile`. |
| `src/engine/ctf.rs` | CTF match state, flag pickup/drop/return/capture, and `CtfMatch::assign_role_with_ratios` commander logic. |
| `src/frontend/map_view/sim.rs` | `compute_og_recursive_path`, `compute_reverse_dijkstra_path`, `step_pickups`, `step_domination`, collision/physics. |
| `src/frontend/map_view/types.rs` | `BotActor`, `PickupItem`, `PickupKind`, `lcg_unit_f32` (`SHINE_AI_DETERMINISTIC`), combat weapon scoring (`select_combat_weapon_with_elevation`). |
| `src/bin/shine_native.rs` | `--ai-trace` headless runner (mirrors `player_loop.rs` without SDL/OpenGL). |
| `src/win32_bridge/deterministic.rs` | `Shine.exe` opt-in deterministic RNG/dt/startup/trace hooks (only touch if you need extra fields logged from OG). |

---

## 3. Exact Diagnostic Loop (Follow Every Time)

### Step 1: Run a deterministic comparison and save the logs

```sh
python3 scripts/compare-ai.py \
  --map af --mode ctf \
  --bots "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300" \
  --duration 12.0 --dt 0.05 \
  --keep-dir /tmp/ai-diff-af
```

Useful flags:
- `--timeline-every 0.1` — print every single 10 Hz tick instead of every 0.5s.
- `--no-pin-spawns` — also compare initial spawn selection (by default, `ShineNative` spawns are pinned to OG's landed positions so spawn order differences don't mask AI decisions).
- `--pathing og` (default) vs `--pathing dijkstra` — test whether a divergence is caused by pathfinding vs. objective/item selection.
- `--rng const:16383` (default, neutral midpoint `rand01 ≈ 0.499985`).

### Step 2: Find the EARLIEST meaningful divergence

Always fix the **earliest** divergence in time (`t`), because later divergences (`t = 5s..12s`) are usually downstream cascades from an earlier decision or position mismatch!

Ignore these **known harmless startup artifacts** at `t = 1.10s..1.30s`:
- OG spawns bots ~24–53u above the floor and spends `0.1–0.3s` falling in `OB_Respawn` / `OB_Landing` before picking its first real objective (`t = 1.30s` or `1.40s`).
- Because `--pin-spawns` starts `ShineNative` already at OG's landed coordinates, `ShineNative` starts moving ~0.2s earlier (`dPos ~ 50u` at `t = 1.30s`). Look at **what objective/target/weapon/waypoint** each engine picked at the same starting state, not a 0.2s landing offset.
- *(Optional improvement you can make to `src/bin/shine_native.rs` / `scripts/compare-ai.py` if you want even tighter position alignment: pin to OG's `t=1.10` airborne position or delay `ShineNative` bot thinking until OG's first non-`OB_Respawn` tick!)*

### Step 3: Read the FULL OG `CIdealWorld` `.log` around that tick

`compare-ai.py` prints a 35-line excerpt, which may cut off lower-ranked candidates or the next tick. Inspect the full decoded CP1251 log with Python:

```sh
python3 -c '
from pathlib import Path
p = next(Path("/tmp/ai-diff-af/Data/Cache").glob("Baster*.log"))
text = p.read_bytes().decode("cp1251", errors="replace")
for i, line in enumerate(text.splitlines(), 1):
    if i <= 220:
        print(f"{i:4d}: {line}")
'
```

How to read OG's `<BotName><Id>.log`:
- `00003.0|...` is AI frame `3` (`hosttime ≈ 1.0 + 0.1 * frame`).
- `Create objective <Name> (<prio>)` — new objective activated (e.g. `CTF_OB_Carrier`, `OB_Fighting`, `OB_TakeItem`).
- `Run sentence :<Sentence>; Ty=<type>; ST=<subtype>; fP=<float>; Subj=<entity>; plus=<score>;` — **the winning action** OG executed this tick.
- `История оценивания:` — **exact rule-by-rule score trace** (`In: X; Out: Y; d: Z; Rule: <RuleName>; Rule->Parent: <ParentObj>`). This tells you *exactly* which rule added or subtracted how many points!
- `----------- отброшенные альтернативы -----------` — **all losing candidates** and their exact rule-by-rule scores!
- Periodic header block (`main_objective = ...`, `BTrace.CurTracePos`, `BTrace.TraceLength`, `Objectives:`, `Circumstances:`, `MailBox`) — full snapshot of what the bot knows.

### Step 4: Cross-check the exact OG rule in Ghidra (`ghidra-htt`)

If a rule's `d:` delta in OG's `.log` doesn't match `ShineNative`, verify the exact formula in Ghidra:
1. Call `connect_instance(project="Hired team trial gold")` and `load_tool_group(group="xref")` (and `"datatype"` if needed).
2. Always pass `program="/ShineEng.dll"`.
3. Look up the rule/callback by name with `find_functions` (e.g. `AICallback_CTF_Carrier_Check`, `AICallback_R_BaseOrgCtrl`, `AICallback_FindItem_Think`, `AICallback_R_BaseGetItem`) and decompile with `get_functions(functions="...", fields="signature,decompiled_code", include_call_context=false)`.
4. Compare the decompiled C line-by-line against `src/frontend/map_view/sim_bots.rs`, `src/engine/bot_logic.rs`, and `src/engine/ctf.rs`.

### Step 5: Implement the minimal fix & add a targeted unit test

- Prefer putting pure scoring/decision math in `src/engine/bot_logic.rs` or `src/engine/ctf.rs` with unit tests that assert the exact numeric values observed in OG's `.log`!
- Keep `src/frontend/map_view/sim_bots.rs` clean and commented with the verified `ShineEng.dll` function name and hex address (e.g. `0x10094650`).

### Step 6: Rebuild, re-diff, test, and commit

```sh
cargo build --release --bin ShineNative
python3 scripts/compare-ai.py --map <map> --mode <mode> --bots "<bots>" --duration 12.0
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib engine::bot_logic
cargo test --lib engine::ctf
cargo test --test native_launch
```

If you changed navigation, stuck-handling, or CTF/DOM roles, also run the targeted soak/regression tests:

```sh
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib ctf_base_defender
# Full all-maps freeze sweep (takes ~1-2 min; run before finishing a batch of fixes):
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib all_maps_bots_do_not_freeze_or_oscillate -- --ignored --nocapture
```

---

## 4. Current State (HEAD `9fd6c13`) & Prioritized Discrepancy Backlog

### Completed & Committed (do not re-do)

| Commit | Summary |
| --- | --- |
| `d9269c7` | Match OG `CTF_OB_Carrier` enemy flag pursuit over unarmed weapon detour (`0x10094650`). |
| `5bca136` | Update handoff with Priorities 1–3 findings (Priority 3 `enter` DM `weapon_grenadelauncher` touch height closed as false alarm). |
| `ed82bda` | Port OG `R_Baster_BaseGetItem` (`0x100790a0` → `0x100786e0`), `R_Lr300_BaseGetItem` (`0x10085e60` → `0x10085450`), `CheckEntityNeedsItemOrAmmo` (`0x100b7260`); fix `PickupKind::Armor` mapping (`0x24 → 0x1d`). `LR300` `enter` DM `mean_dPos`: `1252.7u → 233.7u`. |
| `4f8e4a3` | Document hidden 152-entry AI callback table (`0x1017d280..0x1017d9a0`) and 30-entry spawn table (`0x10173148..0x10173238`) in `docs/AI-BEHAVIOR-RE.md §14`. |
| `7d8785d` | Port OG `Mario`/`Ron`/`Gregor` `BaseGetItem` (`0x1007ec00`, `0x1008ab50`, `0x10090640`) and per-bot `BaseOrgCtrl` (`0x1007a100`, `0x10080620`, `0x1008c500`). |
| `2877104` | Fix missing-model bot drop (`Mario`/`Gregor` fallback to `b"soldier"` in `sim.rs`) + per-bot `FindItem_Think` drop slopes. `af` 2v2 spawns 4/4, `enter` 5-bot spawns 5/5. |
| `469c389` | Match OG `Lr300_FindItem_Think` (`0x10081800`) and `Mario_FindItem_Think` (`0x1007b350`) `fP` formulas. |
| `c915820` | Port OG per-bot `R_*_Fighting_Control` (`0x1007a380`, `0x10080850`) and `Mario`/`Lr300` 1024u enemy-proximity item scoring; carry `frags` in `snapshot_combat`; switch `Mario`/`Lr300` `fail_count` penalty to `-30.0`. |
| `b1fda5a` / `d9e5aea` | Port OG per-bot `R_*_FightingEvas` item scoring (`0x1007a510`, `0x100809e0`, `0x10087110`, `0x1008c740`, `0x10092160`). |
| `c0ffca2` | Port OG per-bot `R_*_FightingPros` item scoring (`0x1007a900`..`0x10092550`). |
| `e69703e` | Bind per-bot AI rule/think callbacks directly from parsed `Data/Scripts/*.map` entities (`BotIdealProfile` `*_proc` fields via `proc_name_to_persona`). Switched all `sim_bots.rs` call sites off `b.roster.logic`. |
| `c7893ec` | Bind and port OG per-bot `R_*_FightingDuel` item scoring (`0x1007abe0`..`0x10092830`). |
| `9bf20c1` | Wire `FightingPros` / `FightingDuel` into `sim_bots.rs` (state-selected vs `FightingEvas`); bind and port OG `R_*_Fighting` item scoring (`0x10079850`..`0x10091900`, `fighting_proc` in `BotIdealProfile`). |
| `44dc7c5` | Fix `compare-ai.py` `sv_GameType` for Domination (`"Domination"`, not `"Dom"`) per `GameRulesSelectGameTypeAndTask` (`0x1004f040`). `dem_dom` now produces full 120-tick OG `[AI_TRACE]` and `CIdealWorld` logs. |
| `7603024` | Match OG `DOM_R_CHECK_POINT` (`0x1009be30`) item suppression in Domination (`-36000.0` on category-6 actions, `-6000.0` on movement). `dem_dom` `Baster` `mean_dPos`: `579.2u → 397.9u` (`max 884.4u → 562.9u`), `LR300`: `480.8u → 241.5u` (`max 1297.0u → 771.1u`). |
| `c9332f1` | Bind and port OG `R_*_TakeItem` category-6 competing-item scoring (`0x10079460`..`0x10091550` / `0x100c23e0`, `take_item_proc` in `BotIdealProfile`). Label DOM `trace_branch`/`trace_role` as `DOM_OB_Check_Point` / `DOM_OB_OWNER_DEFENDER`. |
| `d3cc179` | Port OG `R_*_Fighting` enemy-target scoring branch (`iVar5 == 1`, `0x10079850`..`0x10091900` / `0x100c26d0`). |
| `9ae7a81` | Port OG `EvaluateEnemyThreatPower` (`0x100c11e0`) and relative delta (`0x100c2d22`..`0x100c2d6b`) into `R_*_Fighting` (with HB `0x40` and Elektra `ammo[7]` bugfixes). |
| `9873f8a` | Move `if trace_on` outside `if wish == [0.0, 0.0]` in `sim_bots.rs` and label active evasion ticks `OB_Fighting`. Restores full 240/240 10 Hz samples on `Orcstone` (was `64`), `Requiem` (was `97`), and `dem_dom` (was `158`). |
| `dce4ae4` | Measure `moved_toward_wp` during navigation without a combat target and decay `stuck_time` at `dt * 0.5` (was `dt * 2.0`) so micro-oscillation cannot keep `stuck_time` pinned at `0.00`. `all_maps_bots_do_not_freeze_or_oscillate`: **19 → 14 issues** (fixes `Cross bot=3`, `Refinery bot=3`, `blade bot=4`, `rng bot=1`, `tmm_dom bot=1`). |
| `e18a253` | Match OG non-combat yaw turn rate clamp (`UpdateBotMovementAndAimControls` `0x100ce580`, `((s + 2.0)^2 * 0.5 + 8.0)` deg per 10 Hz tick) in `bot_logic.rs` and the 3 non-combat branches of `sim_bots.rs`. |
| `f2c2947` | Port OG `R_*_BaseOrgCtrl` airborne category-6 item suppression (`-20000.0`, `0x1007a100`/`0x10080620`/`0x1008c500`). Verified in Ghidra: `CheckBotCanJump` (`0x100da6c0`, actually an airborne/falling check) sets `CIdealWorld+0x56c` bit 3 via `CheckBotStuckAndJump` (`0x100e2820`). Annotated both functions in `/ShineEng.dll`. |
| `ab42a82` | Port `R_Baster_BaseOrgCtrl` (`0x1007a100`) airborne `-10000.0` penalty on combat/movement rules (`base_org_ctrl_airborne_action_penalty`) and remove unreachable `bot.stuck_time > 1.5` from `BaseDefender` return check (`0x10094ef0`). |
| `24a38a7` | Require same-floor `|dz| <= 96.0` before straight-line fallback when `compute_og_recursive_path` returns no path (fixes `leonova bot=2` 19.7s `wp=None` freeze and `enter bot=4` 37 oscillations). |
| `7eca90d` | Fix `LR300` `R_TakeItem` 2x competing-item double-count (`take_item_score_delta_for_persona` was re-adding `(cand_fp + 1.0) * cand_pickup_score` on top of `base_score` only for competing items, causing 30 Hz ping-ponging). `all_maps_bots_do_not_freeze_or_oscillate`: **15 → 14 issues** (fixes `Cross bot=0` 22 flips, `Cross bot=1` 7.9s freeze + 267 flips, `Summoning bot=2` 38 flips; `scf bot=1` 261 → 34 flips). |
| `4796640` | Match OG `DOM_FREE_WALKER_Think` (`0x100995b0`) `-1000.0` recent-point penalty and reachable-only `wp_bonus`. |
| `77025dc` | Abort `DOM_OB_Check_Point` with `NO_TRACE` (`None`) on unreachable distant/different-floor DOM point (verified on `tmm_dom` `LR300*.log` frame `00006.0`). |
| `9fd6c13` | Replace nested `if / else if` navigation chain with `nav_handled` so `DOM_OB_Check_Point` `NO_TRACE` falls through to waypoint-graph-routed `OB_Walk` (`tmm_dom` `LR300 mean_dPos`: `723.6u → 654.2u`). |

### Ghidra `/ShineEng.dll` State (saved & clean)
- **156 previously missing functions** created and saved:
  - 115 created / 138 named `AICallback_<name>` from the 152-entry `.data` table (`0x1017d280..0x1017d9a0`; skipped shared no-op `0x100041f0` `SPI_jnmInit`).
  - 25 `.data`/`.rdata` pointer targets (`0x100103a0`, `0x101150f0`, `0x10115110`, `0x10115320`, `0x101191e0`, `0x1011ae50..0x1011d850`).
  - 16 `E8 CALL` targets (`0x100a6cc0`..`0x1011aeb0`).
- **Already decompiled & inspected (no need to re-read):**
  - `AICallback_R_*_BaseGetItem`, `AICallback_R_*_BaseOrgCtrl` (`Baster` `0x1007a100`, `Mario` `0x10080620`), `AICallback_R_*_TakeItem` (`Mario` `0x1007f990`, `Ron` `0x1008b8b0`, `Gregor` `0x10091550`), `AICallback_R_*_Fighting` (all 5), `AICallback_R_*_FightingEvas` (all 5), `AICallback_R_*_FightingPros` (all 5), `AICallback_R_*_FightingDuel` (all 5).

### Current `compare-ai.py` Baselines (at `9873f8a`, `--duration 12.0 --rng const:16383`)
- `enter` DM (`Baster`, `LR300`): `Baster` `mean_dPos=319.0u`, `LR300` `mean_dPos=237.4u` (`matched_ticks=119/110`).
- `Cross` DM (`Baster`, `LR300`): `Baster` matched OG target until **`t=9.30s`** (`mean_dPos=273.7u`, `117` ticks), `LR300` `mean_dPos=592.0u` (`107` ticks).
- `Requiem` TDM (`Baster`, `LR300`): `Samples: OG=239, Native=240`; `Baster` `mean_dPos=298.0u` (`120` ticks), `LR300` `mean_dPos=602.5u` (`110` ticks).
- `Orcstone` DM (`Baster`, `LR300`): `Samples: OG=239, Native=240`.
- `af` CTF (`Baster`, `LR300`): `Baster` `mean_dPos=607.9u` (`max=944.4u`), `LR300` `mean_dPos=766.4u` (`max=1415.6u`).
- `dem_dom` DOM (`Baster`, `LR300`): `Samples: OG=239, Native=240`; `Baster` `mean_dPos=402.9u` (`max=941.6u`, `120` ticks), `LR300` `mean_dPos=450.3u` (`max=1231.5u`, `110` ticks).
- **`tmm_dom (DOM) bot=4` (23.5s `wp=None` freeze):** `tmm_dom_rmp.map` loads normally (1,430 refpoints), but DOM point `(-200, 560, -64)` snaps to `#336`, which lies in a **7-node disconnected island** with zero `referenceneis` / `mgm` / `tele` / `jump` edges to the 739-node main component around `bot=4`'s spawn (`#490`).
- Soak test (`all_maps_bots_do_not_freeze_or_oscillate`, ignored): **14 issues** (down from 19 after `dce4ae4` and 15 after `7eca90d`; remaining: `Refinery bot=3`, `Site667`, `dem`, `dem_dom`, `dl`, `enter bot=4`, `leonova bot=1`, `ruiner bot=3`, `scf bot=1` 34 flips, `tmm_dom bot=4`, `trial`).
- Last test status: `engine::bot_logic` **20/20 passed**, `engine::ctf` **9/9 passed**, `native_launch` **1/1 passed**, `test-progress-report.py` **13/13 OK**, all 3 release builds (`ShineNative`, `Shine.exe`, `ShineNative.exe`) **succeeded**.

### Key Rule: `.map`-Driven Binding
When OG dispatches a procedure from `Data/Scripts/*.map` (`evaluation_procedure` / `think_procedure`), bind it from the parsed `.map` entities into `BotIdealProfile` in `src/engine/bot_logic.rs` — never hardcode or dispatch on script filename / `b.roster.logic`.

---

### Next Priorities (Work Top-Down)

#### Priority 1: `af` CTF pathfinding route divergence (`SearchWaypointPathRecursive` `0x100d1f10`)
- ~~`t=1.30s` `weapon_rocketlauncher` vs `team_ctf_blueflag`~~ — **closed as 1-tick startup artifact:** in OG's `Data/Cache/LR300*.log` and `Baster*.log`, frame `00004.0` (`t=1.40s`) spawns `CTF_OB_Commander` and immediately switches both bots to `team_ctf_blueflag` (`plus=2812.6`) / `team_ctf_redflag` (`plus=2354.0`).
- Real divergence is waypoint path selection on `af` CTF (`compute_og_recursive_path_steps` vs `0x100d1f10`):
  - `LR300`: OG finds a **52-hop** path (`#569 -> #563 -> #525 -> #488` ramp down `z=219.5` -> `#487` -> `#462`); Native finds a **54-hop** path (`#563 -> (1964.5,-290.2,286.0) -> (1987.4,-352.3,286.0)` staying on the upper ledge).
  - `Baster`: OG finds a **49-hop** path going north (`-1742,107 -> -1847,196 -> -1929,305`); Native finds a **52-hop** path going east (`-1742,107 -> -1602,58 -> -1488,100 -> -1379,127`).
  - Note: `SearchWaypointPathRecursive` (`0x100d1f10`) includes a 1-step lateral tie-break branch (`node.hops == curr.hops && nUnk6 < 1`) that is not yet in `compute_og_recursive_path_steps` (`src/frontend/map_view/sim.rs`). Also check why `ShineNative` emits fewer ticks than OG (`Native=197` on `af`, `Native=158` on `dem_dom` vs `OG=239`).

#### Priority 2: ~~`R_*_BaseOrgCtrl` main-objective suppression flag (`pWorld->field_0x56c & 8`)~~ (IMPLEMENTED in `f2c2947`!)
- Verified in Ghidra: `CheckBotCanJump` (`0x100da6c0`, actually an airborne/falling check) sets `CIdealWorld+0x56c` bit 3 (`0x8`) via `CheckBotStuckAndJump` (`0x100e2820`).
- Wired `base_org_ctrl_airborne_item_penalty` (`-20000.0` on category-6 items for non-`Generic` personas when `!b.on_ground && b.water_level == 0 && (b.active_pickup_target.is_some() || b.ctf_defend_returning)`).
- Remaining minor gap: none (`Baster`'s `-10000.0` airborne penalty on combat/movement rules implemented in `ab42a82`).

#### Known open test failure: `ctf_base_defender_on_af_does_not_oscillate_for_30s`
- Verified via `SHINE_AI_TRACE=1`: **not** caused by `dce4ae4` or `e18a253` (`stuck=0.00` the entire time).
- Root cause: `LR300` releases `BaseDefender` at `dist3 < 250.0` (note OG `AICallback_CTF_BaseDefender_Check` `0x10094ef0` requires `nNav_stuck_flag != 0 && dist3 < 250.0`, and `sim_bots.rs` also has dead `bot.stuck_time > 1.5`), picks `weapon_railgun` (`(-1408, -32, 293)`, 576u straight-line but 11-hop / ~1200u walk via BFS, or 54-hop detour via DFS), then gets pulled back by `CTF_BaseDefender_Think`'s `2.0s` timer before arriving (`reversals=5` with `og`, `reversals=12` with `dijkstra`).

#### Priority 3: ~~`R_*_TakeItem` & `R_*_Fighting` enemy-target scoring (`iVar5 == 1`)~~ (COMPLETE!)
- `R_*_Fighting` item scoring (`iVar5 == 6`) ported (`9bf20c1`), `R_*_TakeItem` category-6 competing-item scoring ported (`c9332f1`), `R_*_Fighting` enemy-target scoring (`iVar5 == 1`) ported (`d3cc179`), and `EvaluateEnemyThreatPower` (`0x100c11e0`) + relative delta (`0x100c2d22`..`0x100c2d6b`) ported (with HB bit `0x40` and Elektra `ammo[7]` bugfixes).

#### Priority 4: ~~Multi-bot CTF roles & Commander behavior (2v2 / 3v3)~~ (`af` 2v2 verified!)
- Verified in `/tmp/ai-diff-af-2v2` (`KC`, `LR300` Blue; `Ron`, `Paul` Red):
  - **ShineNative** (`src/engine/ctf.rs::assign_role_with_ratios`) matches `g_aCtfRolePriorityTable` `[0, 1, 2, 4]` cleanly: `KC` (`id=1`) = `Carrier`, `LR300` (`id=2`) = `BaseDefender`, `Ron` (`id=3`) = `Carrier`, `Paul` (`id=4`) = `BaseDefender`. (The old note about base-proximity swapping was outdated — base proximity is only used for human `id == 0`.)
  - **OG** assigned `KC`/`Ron` to `BaseDefender` and `LR300`/`Paul` to `Carrier` strictly because of a transient dual-commander race in `t=1.30s..1.90s`: both bots on each team sent `CTF_SetAmplua IC=1` to their teammate and `IC=0` to themselves, and the last message processed (`339` on Blue, `341` on Red) won. Do **not** copy that race bug into `ctf.rs`.
  - Still worth testing 3v3+ on `dl`, `Guards`, and `mining`.

#### Priority 5: ~~Investigate `dem_dom` DOM `0` OG `[AI_TRACE]` lines~~ (FIXED in `44dc7c5` / `7603024`)
- Root cause: `GameRulesSelectGameTypeAndTask` (`0x1004f040`) compares `sv_GameType` against `"Domination"` (not `"Dom"`), so `compare-ai.py` fell through to Single Player and froze bots at frame 0.
- Also fixed `DOM_R_CHECK_POINT` (`0x1009be30`) item suppression in `sim_bots.rs` (`7603024`).
- Follow-up: label `trace_branch = "DOM_OB_Check_Point"` in `sim_bots.rs` DOM branch and test `tmm_dom` and `rng`.

#### Priority 6: Combat, weapon choice, skill scaling, and Assault (`ASS_*`)
- Test `Cross` (`s=0`, `5`, `9`), `Requiem` (`tdm`), `Orcstone` (`dm`).
- Check `AICallback_ASS_*` (`0x1009cf00..0x1009fc90`) if Assault parity is needed.

#### Priority 7: Movement speed, turn rate, ladders, jump pads, lifts, and pathing
- Watch for turn rate (`8°/tick` non-combat, `32°/tick` combat per `0x100ce580`), ground speed (`~320 u/s`), waypoint path length (`compute_og_recursive_path` vs `0x100d1f10`), and 10 Hz think cadence (`0x100f6850`).

#### Priority 8: Unpinned spawn comparison (`--no-pin-spawns`)
- Run `compare-ai.py --no-pin-spawns` on `af` (CTF), `enter` (DM), and `dem_dom` (DOM).

### Working Tree Notes
- Leave these unrelated local changes untouched: `M docs/TODO.md`, `M progress/ShineEng-globals.csv`, `M progress/ShineEng.csv`, `?? docs/AI-HANDOFF.md`.
- Pre-existing warnings on `x86_64-pc-windows-gnu` (30 warnings in `src/frontend/sdl3_window/ffi.rs` and 3 unused imports): leave alone unless requested.
- Save Ghidra programs (`save_all_programs`) after any function creation/rename.

---

## 5. Useful Extra Diagnostics You Can Enable If Needed

- **Full OG AI error/output logs:** If you suspect a bot script error or want trace-building logs (`BTrace`), temporarily add `ai_write_bot_output 1` or `ai_write_bot_errors 1` to `cmds` in `scripts/compare-ai.py::run_og` — OG will write `Data/Cache/<BotName><Id>.out` and `.err`.
- **Full `CIdealWorld` dump at a specific moment:** Add `ai_botsdump` to `SHINE_STARTUP_CMDS` or inject it at a target time in `src/win32_bridge/deterministic.rs` to get `Data/Cache/<BotName><Id>.aidump`.
- **Test non-constant deterministic RNG (`lcg:1`)** after constant-RNG diffs are fixed:
  ```sh
  python3 scripts/compare-ai.py --map af --mode ctf --rng lcg:1 --duration 20.0
  ```
  Note: `lcg:1` is only deterministic *for OG against itself* (not aligned with `ShineNative`'s per-site LCG), so use `const:16383` for tick-by-tick diffing and `lcg:<seed>` for realistic statistical behavior checks (e.g., whether OG bots still get stuck or behave similarly across 10 seeds).

---

## 6. Final Verification & Commit Checklist (Before Ending Your Session)

Run from `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust`:

```sh
# 1. Targeted AI & launch tests
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib engine::bot_logic
cargo test --lib engine::ctf
cargo test --test native_launch
python3 scripts/test-progress-report.py

# 2. Required release builds
cargo build --release --bin ShineNative
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu
./scripts/build-web.sh   # if you touched shared src/engine/ or src/frontend/map_view/ code

# 3. Re-run compare-ai.py on every map/mode you fixed and record before/after metrics
```

- Commit after each verified fix with a clear message citing the `ShineEng.dll` function/address and the `compare-ai.py` before/after behavior (e.g., `"Match OG CTF_OB_Carrier flag override over unarmed weapon detour (0x10094650)"`).
- Update [docs/AI-BEHAVIOR-RE.md](AI-BEHAVIOR-RE.md) if you uncover any new verified `ShineEng.dll` formulas or quirks, and update [docs/AI-PARITY-DIFF-HANDOFF.md](AI-PARITY-DIFF-HANDOFF.md) (checking off completed items or adding newly discovered ones) so the next run picks up cleanly.
