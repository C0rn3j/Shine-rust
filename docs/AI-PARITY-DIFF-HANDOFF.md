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

## 4. Prioritized Discrepancy Backlog

Start from **Item 1** and work down. Items 1–3 are **already confirmed live** by `scripts/compare-ai.py`!

### Priority 1 (CONFIRMED): CTF `CTF_Carrier_GetWeapon` overrides enemy flag pursuit for too long (`af` CTF)

- **Reproduce:**
  ```sh
  python3 scripts/compare-ai.py --map af --mode ctf --duration 10.0 --keep-dir /tmp/ai-diff-af
  ```
- **Observed discrepancy:**
  - At `t = 1.30s` (frame 3), OG's `LR300` evaluates `OB_FindItem` and scores `weapon_rocketlauncher` (`plus = 4609.4`, with `CTF_R_Carrier` adding `+4000.0`) and `weapon_grenadelauncher` (`plus = 4544.2`). Notice OG did **not** pick `weapon_railgun`.
  - At `t = 1.40s` (frame 4, one tick later!), OG's `Baster` and `LR300` BOTH switch `main_objective` to `OB_TakeItem:team_ctf_redflag` / `team_ctf_blueflag` and immediately run toward the enemy flag!
  - Meanwhile, `ShineNative` puts both bots into `CTF_Carrier_GetWeapon` ([sim_bots.rs:1750-1765](../src/frontend/map_view/sim_bots.rs#L1750-L1765)) chasing `weapon_railgun` (and then `weapon_shotgun`) for `4.5s` to `7.5s` before ever heading toward the enemy flag!
- **Where to investigate:**
  1. Read `/tmp/ai-diff-af/Data/Cache/Baster*.log` and `LR300*.log` across frames `3, 4, 5, 6` (`t = 1.30..1.60s`) to see *why* OG picked `weapon_shotgun`/`weapon_rocketlauncher` on frame 3 and switched to `team_ctf_*flag` on frame 4!
  2. Check Ghidra:
     - `AICallback_CTF_Carrier_Check` (`0x10094650`) — when does it emit `S_TakeItem(enemy_flag)` (`+1700.0`) vs. let `OB_FindItem` (`+4000.0` weapon) win? Does `OB_TakeItem` fail/re-evaluate when `BTrace` builds a path or when `CTF_R_Carrier` `slot 1` changes?
     - `AICallback_CTF_R_Carrier` (`0x100967d0`) — check exact conditions for the `+4000.0` weapon bonus and how `carrier_slot1` works.
     - `AICallback_FindItem_Think` (`0x100b7c90`) & `AICallback_R_BaseOrgCtrl` — why did OG score `weapon_rocketlauncher` (`4609.4`) and `weapon_grenadelauncher` (`4544.2`) above `weapon_railgun` for `LR300`?
  3. Compare against `src/frontend/map_view/sim_bots.rs` lines `1675-1770` (`CTF_Carrier_GetWeapon` and `find_best_item`).

### Priority 2 (CONFIRMED): DM item selection diverges on `enter` (`LR300` picks `weapon_machinegun` in Native vs `ammo_grenades` in OG)

- **Reproduce:**
  ```sh
  python3 scripts/compare-ai.py --map enter --mode dm \
    --bots "Baster s=0 n=Baster;LR300 s=0 n=LR300" \
    --duration 10.0 --keep-dir /tmp/ai-diff-enter-dm
  ```
- **Observed discrepancy:**
  - At `t = 1.30s`, `LR300` spawns at `(-160, 64, 4)`.
  - OG's `LR300` picks `ammo_grenades` (`target=(1408,176,-256)`, `fP=-0.3`, `In: 2.6 -> R_BaseOrgCtrl: 54.8 -> R_BaseGetItem: 100.9`). Its rejected alternatives are `item_armor_combat` (`67.8`), `ammo_bullets` (`60.3`), `item_health` (`-45.1`). Notice `weapon_machinegun` at `(-320, 64, 34)` (only 160u away!) is **not** chosen by OG.
  - `ShineNative`'s `LR300` picks `opportunistic_pickup:weapon_machinegun` at `(-320, 64, 34)`, then `weapon_shotgun`, drifting `2280u` away from OG by `t = 9.0s`.
- **Where to investigate:**
  1. Read `/tmp/ai-diff-enter-dm/Data/Cache/LR300*.log` around frames `2..8`! Check EVERY `S_TakeItem` candidate listed under `отброшенные альтернативы` — is `weapon_machinegun` even in `C_Nearst_Items`? Why was `fP = -1.0` for `item_armor_combat` / `ammo_bullets` / `item_health` while `fP = -0.3` for `ammo_grenades`?
  2. Check Ghidra:
     - `AICallback_C_NearstItems` (`0x100a57d0`) — how many items does it return, how does it filter by `refpoint` distance/Z/visibility, and does it skip `weapon_machinegun` on `enter` because of `refpoint` linkage (`> 288u` or missing `pCurrent_waypoint`)?
     - `AICallback_FindItem_Think` (`0x100b7c90`) & `AICallback_R_BaseOrgCtrl` & `AICallback_R_BaseGetItem` (`0x100c1be0`) — check why `R_BaseGetItem` gave `d = 0.0` for `item_armor_combat` (`fP = -1.0`, so `(fP + 1.0) * score == 0.0`!!) and `d = +46.1` for `ammo_grenades` (`fP = -0.3`, so `0.7 * 54 = 37.8`?).
     - **HUGE CLUE:** Look at that math right in OG's log! When `fP == -1.0`, `(fP + 1.0) * EvaluateBotItemGoalScore` is **`0.0`**! Check `src/frontend/map_view/sim_bots.rs::find_best_item` (`lines 1379-1660`) and `src/engine/bot_logic.rs::find_item_fp` to see if `ShineNative` is computing a different `fP`, missing `R_BaseOrgCtrl`, or including items OG filters out!

### Priority 3 (CONFIRMED): Item pickup height / touch-box reachability (`enter` DM `Baster` at `t = 4.5s..9.0s`)

- **Reproduce:** Same `enter` DM run (`/tmp/ai-diff-enter-dm`).
- **Observed discrepancy:**
  - Both OG and `ShineNative` send `Baster` to `weapon_grenadelauncher` at `(1408, 640, -33)` and reach `(1382, 840, -64)` vs `(1408, 834, -65)` at `t = 5.00s` (only `26.9u` apart!).
  - `ShineNative` picks up the Grenade Launcher at `t = 4.50s` while walking on the `z = -64` walkway, whereas OG's `Baster` reaches `(1408, 626, -64)` and hovers underneath it through `t = 9.00s` without picking it up (or takes longer because the item sits at `z = -33` vs bot feet at `-64`).
- **Where to investigate:**
  - Compare OG's item entity drop-to-floor (`DropItemToFloorAndLink` `0x10118e50`) and touch-box collision (`aMins`/`aMaxs` of `weapon_grenadelauncher`) vs. `ShineNative`'s `step_pickups` radius/Z-check in `src/frontend/map_view/sim.rs`.

### Priority 4: Multi-bot CTF roles & Commander behavior (2v2 / 3v3)

- **Test commands:**
  ```sh
  # 2v2 CTF on af (same roster style as SingleRules.scr)
  python3 scripts/compare-ai.py --map af --mode ctf \
    --bots "LR300 t=1 s=0 n=KC;LR300 t=1 s=0 n=LR300;Baster t=2 s=0 n=Ron;Mario t=2 s=0 n=Paul" \
    --duration 20.0 --keep-dir /tmp/ai-diff-af-2v2

  # Additional CTF maps with tricky geometry / disconnected waypoint islands
  python3 scripts/compare-ai.py --map dl --mode ctf --duration 15.0 --keep-dir /tmp/ai-diff-dl
  python3 scripts/compare-ai.py --map Guards --mode ctf --duration 15.0 --keep-dir /tmp/ai-diff-guards
  python3 scripts/compare-ai.py --map mining --mode ctf --duration 15.0 --keep-dir /tmp/ai-diff-mining
  ```
- **What to check:**
  - Do both engines assign the same number of `Carrier`, `BaseDefender`, `CarrierDefender`, and `FlagReturn` roles as flags are taken/dropped/returned?
  - Does `CTF_OB_BaseDefender` stay near own base and release to `OB_FindItem` inside `250u` / re-engage past `450u` identically to OG?
  - Does `CTF_OB_Carrier` switch straight to returning home once carrying the enemy flag, ignoring non-flag pickups (`-32000.0`)?

### Priority 5: Domination (`dom`) AI parity

- **Test commands:**
  ```sh
  python3 scripts/compare-ai.py --map dem_dom --mode dom \
    --bots "Baster t=1 s=0 n=Baster;LR300 t=1 s=0 n=LR300;Mario t=2 s=0 n=Mario;Ron t=2 s=0 n=Ron" \
    --duration 20.0 --keep-dir /tmp/ai-diff-dem-dom

  python3 scripts/compare-ai.py --map tmm_dom --mode dom \
    --bots "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300" \
    --duration 20.0 --keep-dir /tmp/ai-diff-tmm-dom

  python3 scripts/compare-ai.py --map rng --mode dom \
    --bots "Baster t=1 s=0 n=Baster;LR300 t=2 s=0 n=LR300" \
    --duration 20.0 --keep-dir /tmp/ai-diff-rng
  ```
- **What to check:**
  - Control point selection order (`DOM_FREE_WALKER`, `DOM_OWNER_DEFENDER`, `DOM_ATTACK_ENEMY_POINTS`).
  - Reaction when a control point flips team ownership.
  - Note: double-check whether `lev <map> Domination` + `sv_GameType Dom` keeps `DOM_OB_Main` alive (check `DOM_` lines in `Data/Cache/*.log` — if `mfUnProtect used at: DOM_OB_Main` appears, verify the exact string `sv_GameType` expects in Ghidra!).

### Priority 6: Combat, weapon choice, skill scaling, and dodging (`tdm` / `dm` with `s=0`, `s=5`, `s=9`)

- **Test commands:**
  ```sh
  # Small arena / fast combat encounters across skill levels
  for skill in 0 5 9; do
    python3 scripts/compare-ai.py --map Cross --mode dm \
      --bots "Baster s=${skill} n=Baster;LR300 s=${skill} n=LR300;Mario s=${skill} n=Mario" \
      --duration 20.0 --keep-dir "/tmp/ai-diff-cross-s${skill}"
  done

  python3 scripts/compare-ai.py --map Requiem --mode tdm \
    --bots "Baster t=1 s=5 n=Baster;LR300 t=2 s=5 n=LR300" \
    --duration 20.0 --keep-dir /tmp/ai-diff-requiem

  python3 scripts/compare-ai.py --map Orcstone --mode dm \
    --bots "Baster s=5 n=Baster;LR300 s=5 n=LR300" \
    --duration 20.0 --keep-dir /tmp/ai-diff-orcstone
  ```
- **What to check:**
  - When two bots gain line-of-sight, do both enter combat (`OB_Fighting` / `OB_FightingDuel` / `OB_FightingPros` / `OB_FightingEvas`) at the same tick?
  - Do both switch to the same weapon (`weap=` in `[AI_TRACE]`) when owning multiple weapons?
  - Do HP/damage/kill rates roughly match across `s=0`, `s=5`, `s=9`?
  - Check projectile dodging (`AICallback_GL_Deviation_Think` `0x100a8380`, `AICallback_RL_Deviation_Think` `0x100ab380`, `AICallback_OTHER_Deviation_Think` `0x100ac8a0`) if combat strafing diverges.

### Priority 7: Movement speed, turn rate, ladders, jump pads, lifts, and pathing

- **Watch for these specific motion diffs in the `[AI_TRACE]` timeline:**
  - **Turn rate:** In our initial `af` CTF trace, OG turned yaw smoothly (`90.0 -> 82.0 -> 74.0`, i.e., `8°` per `0.1s` tick in non-combat navigation, or up to `32°/tick` in combat per `UpdateBotMovementAndAimControls` `0x100ce580`), whereas `ShineNative` snaps `bot.yaw` instantly toward `wish` in some branches.
  - **Run speed & acceleration:** OG ground velocity in `af` CTF was `~320 u/s` (`sqrt(312^2 + 72^2) ≈ 320`). Check if `ShineNative` moves faster/slower on flats, stairs, ramps, or water.
  - **Waypoints (`wp=#<id>` vs `wp=(x,y,z)`):** When both bots target the exact same item from the same start point, compare OG's `nav=cur/len wp=#id` against `ShineNative`'s `nav=cur/len wp=(x,y,z)`! If path lengths differ wildly on the same target under `SHINE_AI_PATHING=og`, inspect `compute_og_recursive_path` (`src/frontend/map_view/sim.rs`) vs `SearchWaypointPathRecursive` (`0x100d1f10`).
  - **Think cadence:** OG runs `ThinkBotObject` (`0x100f6850`) at **10 Hz (`+0.1s`)** while stepping movement/physics every server frame (`dt = 0.05s`). `ShineNative` runs `step_bots` on every `dt`. If a timer or re-evaluation triggers twice as fast in `ShineNative`, check whether OG gates it by a cooldown or `0.1s` think interval.

### Priority 8: Unpinned spawn comparison (`--no-pin-spawns`)

- Run `compare-ai.py --no-pin-spawns` on `af` (CTF), `enter` (DM), and `dem_dom` (DOM) to check whether initial spawn point selection order matches OG (`CtfSelectTeamSpawnPoint` `0x10006a80`, `PickRandomSpawnPointByClassName` `0x101146c0`).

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
