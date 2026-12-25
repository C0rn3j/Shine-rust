Used tool: enter_plan_mode

# Handoff: Exhaustive Audit, Implementation & Correction of All 322 OG AI Callbacks in `ShineNative`

## 1. Objective & Ground Truth
- **Goal:** Verify all **322** OG `Bin/ShineEng.dll` AI callbacks are implemented in `ShineNative` and match OG behavior. **Phase 1 (Milestones 1–6):** implement all missing callbacks (uncommitted, 1 test left to pass before committing). **Phase 2 (Milestones 7–9):** fix all behavioral/formula bugs in existing callbacks. **Phase 3 (Milestone 10):** full verification, AI benchmark, soak maps, docs update, release build.
- **Workspace:** `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust` (`HEAD = dba95fb`, Rust `edition = "2024"`).
- **Instructions:** Read [AGENTS.md](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/AGENTS.md) first. Commit between milestones (use `git -c commit.gpgsign=false commit -m "..."` if GPG signing fails), always build at the end, and **never run `git add -A`**.
- **Baseline binary:** `../Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`).
- **Cached Ghidra decompiles:** All 322 callbacks are cached under `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust/.cache/ghidra/ShineEng/<va>.c`.
- **Completed research subagent transcripts (full 322-callback audit):**
  - Weapons, Deviation, Circumstances & Sentences: [transcript.jsonl](file:///home/c0rn3j/.gemini/antigravity/brain/4bf7127b-685e-4b68-8477-5cd1b57c3173/.system_generated/logs/transcript.jsonl)
  - Per-Bot Fighting & Control: [transcript.jsonl](file:///home/c0rn3j/.gemini/antigravity/brain/7ddaa623-7dee-4578-8e35-e2638ff0d1c2/.system_generated/logs/transcript.jsonl)
  - CTF, DOM, Assault & EE: [transcript.jsonl](file:///home/c0rn3j/.gemini/antigravity/brain/b2db0acf-42b7-49b0-aa94-a35f790d6046/.system_generated/logs/transcript.jsonl)
  - Rules & FindItem: [transcript.jsonl](file:///home/c0rn3j/.gemini/antigravity/brain/e4d7a029-59ae-462d-a245-82a2a844e9f3/.system_generated/logs/transcript.jsonl)

---

## 2. Hard Constraints & Dirty Working Tree

### Dirty Tree (DO NOT TOUCH parallel session files)
`git status --short` currently has:
- **Our Phase 1 AI files (UNCOMMITTED — stage these explicitly for Phase 1 commit):**
  - [bot_logic.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/engine/bot_logic.rs)
  - [deviation.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/deviation.rs)
  - [loader.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/loader.rs)
  - [mod.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/mod.rs)
  - [sim.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim.rs)
  - [sim_bots.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs)
  - [tests.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/tests.rs)
  - [types.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/types.rs)
- **NEVER touch, revert, or stage:**
  - `src/win32_bridge/projectile_trace.rs` (dirty from parallel session)
  - Anything in `shinemap/` (parallel session committed `dba95fb`)

### Intentional Exclusions & OG Bugfixes to PRESERVE (NEVER revert)
1. **Easter Egg (`EE_*`, 43 callbacks, `1009fcf0..100a4760`):** Only triggers when `sv_GameType == "sex"` and `|Developer - pi| < 0.0001`. Intentionally excluded from runtime; document in Milestone 10.
2. **Trivial OG no-ops (`0x100041f0` `ret`):** `S_CheckCombat`, `S_FindItem`, `Debug_Proc`, `GL_Deviation_Check`, `RL_Deviation_Check`, `C_BotSay`, `EE_Main_event_entry`, `EE_WOMAN_Control_EventEntry`, `EE_MAN_Process_CheckChild`.
3. **Preserved OG bugfixes:**
   - Elektra weapon ID `7` (not `6`) in Generic `EvaluateBotFightingWeaponScores` (`100b9760`) + fixed Elektra/HB ammo/bit slots in `EvaluateEnemyThreatPower` (`100c11e0`).
   - Shotgun eye-height subtraction normalization fix (`100b0050`).
   - Rocket launcher skill-0 cooldown bypass fix (`100b2da0`).
   - Yaw jitter overwrite fix (`100d03d0`).
   - CTF Pass 2 human-closest `BaseDefender` tie-breaker (`src/engine/ctf.rs`) and no dual-commander race bug.
   - No 2× double-count on `R_Lr300_TakeItem` competing items at 30 Hz (`7eca90d`).
   - Clean Rust `match` arms in `CheckEntityNeedsItemOrAmmo` (no OG missing-`break` fallthrough on `0xe..0x11`).
   - Native weapon-index checks in `OTHER_Deviation_Think` (no OG bitmask-vs-index bug).
   - `TakeNearItem_Think` (`100b6c60`) is OG dead code (`nNav_stuck_flag != 0` then `== 0`).
   - Real `item_dist` in `R_*_FightingPros`/`Duel` (no OG stack-slot reuse bug).
4. **Default pathing:** Keep `NavPathMode::OgRecursive` (`SHINE_AI_PATHING=og`) as default (`OgFastTrace` behind `fasttrace`, `ReverseDijkstra` behind `dijkstra`).
5. **Pre-existing unrelated test failure:** `airborne_acceleration_and_gravity_are_applied_to_player` ([tests.rs:1536](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/tests.rs#L1536)) fails pre-existing in `step_player` — **do NOT touch `step_player`**.

---

## 3. Current State of Phase 1 (Milestones 1–6)

### Already Implemented (Uncommitted)
- **Milestones 1–2:** Expanded `BotIdealProfile`; implemented `swimming_should_ascend`, `origin_control_should_land`, `origin_control_anti_stuck_kick`, `select_landing_waypoint`, `polish_nav_path_nodes`, `slim_polish_hurt_escape`, `BotSayBank` (loaded from `<logic>.ini` in `sim.rs`), `score_weapon_range_effectiveness`, `CombatSubMode`, `evaluate_bot_combat_weapons_and_profiles` (Generic + all 5 per-bot `BotSelectCombatWeapons_*`), `fighting_control_think_enemy_score`, `check_combat_submode_valid`, `select_fighting_{evas,duel,pros}_waypoint*`; added `BotAiRuntimeState` on `BotActor` and `bot_chat` on `BotStepResult`; wired in `sim_bots.rs`.
- **Milestone 3:** Special-node guard in `polish_nav_path_nodes`; `enemy_state_update_cadence`, `try_record_enemy_event_position`, `check_attack_awareness`, `nearest_items_fail_skip_prob`, `find_item_event_new_item_fp`, `predict_enemy_position`; `BotEnemyState` and extended `BotItemState`/`BotAiRuntimeState` fields; wired `C_EnemyState`, `S_CheckAttack`, `C_Nearst_Items` (`<= 20.0s` respawn & `fail_count >= 3` skip).
- **Milestone 4:** `base_get_item_respawn_penalty`, `base_get_item_combat_score_delta` (Generic + all 5 personas with exact `_DAT_1015xxxx` constants resolved from `Bin/ShineEng.dll`), `mario_base_get_item_dom_delta`, `ctf_flag_item_goal_score`, `apply_dropped_item_goal_modifier`, `take_item_walk_score_delta`, `take_item_dom_score_delta`, `fighting_walk_score_delta`, `fighting_skill_hysteresis_delta`, `fighting_eff_hp_delta`, `fighting_non_visible_candidate_penalty`, `lr300_fighting_third_party_delta`, `mario_fighting_evas_hp_armor_penalty`, `fighting_submode_other_sentence_penalty`, `mario_find_item_respawn_arrival_boost`, `find_item_walk_sibling_score`, `base_org_ctrl_breakaway_nav_flag_penalty`, updated Generic `fighting_item_score_delta_for_persona`.
- **Milestone 5:** `ctf_main_enemy_score_delta`, `ctf_main_walk_score_delta`, `ctf_carrier_enemy_score_delta`, `ctf_carrier_walk_score_delta`, `ctf_flag_return_enemy_score_delta`, `ctf_base_defender_walk_score_delta`, `ctf_main_event_dropped_flag_boost`, stateful `DomCommanderState` (`DomRole`, `DomActorSnapshot`, `DomRoleAssignment`, stored on `LoadedMap.dom_commander`), `dom_attack_enemy_points_score`, `dom_points_defender_full_score_delta`, `dom_owner_defender_point_in_range`, `ass_main_enemy_score_delta`, `ass_main_walk_score_delta`, `ass_base_defender_enemy_score_delta`, `ass_base_defender_should_return`, `ass_carrier_check_ready`.
- **Milestone 6:** `DeviationState::notify_threat_event`, unseen projectile expiry in `deviation.rs`, `OTHER_Deviation_Think` near-item (`<= 256u`) dodge suppression, `GL/RL` nav-path invalidation on dodge, lateral jitter in `predict_bot_projectile_aim`, weapon Z-offsets + `RL_3` `C_EnemyPredict` blend, `CheckOrRequestBotWeapon` weapon-switch wait tick, `NavPathMode::OgRecursive` default restored, `polish_nav_path_nodes` using `trace_world_box([-16,-16,-24]..[16,16,32])`, `origin_control_anti_stuck_kick` gated on `bot.on_ground` with `=`, `sim.rs:1871` `select_og_fallback_start_nodes(..., true)` restored, and `AdvanceBotWaypointIndex` lookahead converted to `trace_world_box([-16,-16,0]..[16,16,46])`.

### Test Status Right Now
- `bot_logic::tests`: **25 passed**
- `ctf::tests`: **10 passed**
- Targeted 4-test run (`task-546`):
  - `og_fasttrace_path_on_af_matches_og_hop_counts`: **PASS**
  - `bot_gl_hyperblaster_and_weapon_change_sounds_match_og`: **PASS**
  - `ctf_bots_do_not_freeze_on_ramps_or_oscillate_early`: **PASS**
  - `ctf_base_defender_on_af_does_not_oscillate_for_30s`: **FAIL** (`BaseDefender oscillated 3 times over 30s`, down from 4) — **root causes already diagnosed below, edits NOT YET APPLIED**.

---

## 4. Exact Next Steps (Start Here Immediately)

### Step 1: Fix the 3 Diagnosed Bugs in `sim_bots.rs`, Verify & Commit Phase 1
Root causes verified against `100bb610.c`, `10096c60.c`, `10094ef0.c`, `10095130.c`, `100b7c90.c`, and `/tmp/af_def_trace.log`:

1. **[sim_bots.rs:2885-2891](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs#L2885-L2891) (`CTF_BaseDefender_Check` premature release):**
   Change `bot.nav_path_cursor + 1 >= bot.active_nav_path.len()` to `bot.nav_path_cursor >= bot.active_nav_path.len()`.
   *(Previously, `AdvanceBotWaypointIndex` lookahead jumped to the final waypoint `248u` before the flag, prematurely setting `nav_done_or_arrived = true` while `dist3 < 250.0`.)*

2. **[sim_bots.rs:3146-3162](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs#L3146-L3162) & [sim_bots.rs:3462-3478](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs#L3462-L3478) (both `AdvanceBotWaypointIndex` lookahead loops):**
   Change `< 24.0` to `< 64.0` (keep `(wp[2] - (bot.feet[2] + 30.0)).abs() < 64.0` and keep the `trace_world_box` sweep).
   *(Using `< 24.0` blocked lookahead during the `56u` spawn drop on `af` and on ramps, delaying railgun pickup by ~15 ticks.)*

3. **[sim_bots.rs:3588-3765](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs#L3588-L3765) (`OB_Walk` / `Walk_GetTargetsFild`):**
   - **Remove** the sentence-level `S_Walk` deltas (`take_item_walk_score_delta`, `fighting_walk_score_delta`, `ass_main_walk_score_delta`, `ctf_main_walk_score_delta`, `ctf_carrier_walk_score_delta`, `ctf_base_defender_walk_score_delta`, `find_item_walk_sibling_score`) from inside `for (idx, hops) in cands` (keep `score += (pt.env_point_count as f32) * 0.5;`). Putting `-2000.0` inside the per-waypoint loop pushed `best_score < 0`, broke `slot.1 > best_score * 0.5`, and failed to reject `OB_Walk` when `BaseDefender` was `> 200u` from own stand (causing an 850u detour to `y=+623` and into lava).
   - **Instead**, right at entry of `if !nav_handled && !self.bot_patrol_graph.is_empty()` (before `need_new_target`), compute `walk_sentence_score` once:
     ```rust
     let mut walk_sentence_score = 1.0
         + crate::engine::bot_logic::find_item_walk_sibling_score((15.0 - bot.walk_timeout).max(0.0));
     if bot.active_pickup_target.is_some() {
         walk_sentence_score += crate::engine::bot_logic::take_item_walk_score_delta(
             bot.ideal_profile.take_item_proc, 0.0,
         );
     }
     if selected.is_some() {
         walk_sentence_score += crate::engine::bot_logic::fighting_walk_score_delta(
             bot.ideal_profile.fighting_proc,
         );
     }
     if let Some((ctf_ref, (team, role, own_stand))) = ctf.zip(bot_ctf_role_info) {
         let enemy_idx = if team == crate::engine::ctf::Team::Blue { 1 } else { 0 };
         let carrying = matches!(
             ctf_ref.flags[enemy_idx],
             crate::engine::ctf::FlagState::Carried { actor: id, .. } if id == index + 1
         );
         walk_sentence_score += if ctf_ref.assault {
             crate::engine::bot_logic::ass_main_walk_score_delta(carrying, 0)
         } else {
             crate::engine::bot_logic::ctf_main_walk_score_delta(carrying, 0)
         };
         if role == crate::engine::ctf::CtfRole::Carrier {
             walk_sentence_score += crate::engine::bot_logic::ctf_carrier_walk_score_delta(
                 bot.ai.carrier_stuck_count,
             );
         } else if role == crate::engine::ctf::CtfRole::BaseDefender {
             let d_stand = (bot.feet[0] - own_stand[0])
                 .hypot(bot.feet[1] - own_stand[1])
                 .hypot(bot.feet[2] - own_stand[2]);
             walk_sentence_score += crate::engine::bot_logic::ctf_base_defender_walk_score_delta(d_stand);
         }
     }
     ```
   - If `walk_sentence_score <= 0.0`, clear `bot.patrol_target = None; bot.active_nav_path.clear(); bot.nav_path_cursor = 0; bot.nav_path_target = None;` and skip the `OB_Walk` block.

4. **Verify Phase 1 (run `ctf_base_defender_on_af_does_not_oscillate_for_30s` twice to check `HashMap` determinism):**
   ```bash
   SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib -- \
     og_fasttrace_path_on_af_matches_og_hop_counts \
     bot_gl_hyperblaster_and_weapon_change_sounds_match_og \
     ctf_base_defender_on_af_does_not_get_stuck_at_ledge \
     ctf_base_defender_on_af_does_not_oscillate_for_30s \
     ctf_bots_do_not_freeze_on_ramps_or_oscillate_early
   ```
   *(If `ctf_base_defender_on_af_does_not_oscillate_for_30s` still fails, capture trace with `SHINE_AI_TRACE_OUT=/tmp/af_def_trace.log` and inspect why.)*

5. **Commit Phase 1 (AI files ONLY):**
   ```bash
   git add src/engine/bot_logic.rs src/frontend/map_view/deviation.rs src/frontend/map_view/loader.rs \
     src/frontend/map_view/mod.rs src/frontend/map_view/sim.rs src/frontend/map_view/sim_bots.rs \
     src/frontend/map_view/tests.rs src/frontend/map_view/types.rs
   git -c commit.gpgsign=false commit -m "Implement missing OG AI callbacks across combat, nav, modes, and deviation (Phase 1)"
   ```

---

### Step 2: Milestone 7 (Phase 2) — Fix Fighting, Weapon Selection, Fire-Check & Respawn Bugs
Files: [types.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/types.rs), [sim_bots.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs), [bot_logic.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/engine/bot_logic.rs)

- **Weapon selection & inverted `dz`:** Unify `weapon_idx` in `sim_bots.rs` to use `eval_combat.selected_weapon` (fixes inverted `dz` sign). In `types.rs` `select_combat_weapon_with_elevation`: fix `base_close = ((hp - 50.0) * 10.0 + 70.0) as i32 as f32`, pick winner from profile base scores, remove dead `< 150u` Rocket gate, use dynamic `sonic_shot_size`.
- **Supersonic (`8`) ammo-slot bug (ALL 4 sites):**
  1. `sim_bots.rs` `has_usable_weapon` (×2): `ammo[6] >= rules.sonic_shot_size` (NOT `ammo[8]`).
  2. `bot_logic.rs` `Gregor` `usable(8)` & `a[6] < sonic_shot_size`.
  3. `bot_logic.rs` `evaluate_enemy_threat_power`: `ammo[6] > 0`.
- **Weapon fire cooldown (`bot_weapon_fire_cooldown`):**
  - Use `wdef_interval.max(skill_delay * factor)` (parallel timers, NOT `+`).
  - Elektra uses `wdef_interval`.
  - MG/Elektra tier-0 burst/pause durations: burst `1.5 + s * 0.2`, pause `(9 - s) * 0.2`.
- **Skill-tiered aim-dot thresholds:**
  - Shotgun: `0.75` (`s = 0..=4`), `0.85` (`s = 5..=9`).
  - Rocket Launcher: `0.85` (`s = 0..=3`), `0.75` (`s = 4..=9`).
  - Supersonic: Euclidean angle `< 10.0 deg`.
- **Projectile lead, jitter & hit tolerance:**
  - No lead on Supersonic, HB `0..=3`, GL `0..=4`, RL `0..=3`.
  - Jitter: `[0.92, 1.0]` for HB_1/2, GL_1, RL_2/3; `[0.90, 1.0]` and `-10 Z` for RL_1.
  - Hull-clamp predicted target move for GL_1, HB_2, RL_2, RL_3.
  - Fix `lead_dist = (target_dist / speed) * speed` tautology bug.
  - Replace hardcoded `48.0u` hit tolerance with exact vs `R` hit tolerance.
- **Post-LOS suppression durations:** `MG_1`/`ELEKTRA_1`: `0.5s`, `HB_0`: `0.3s`, `HB_1/2`: `0.6s`, `RL_0`: `0.0s`, `RL_1`: `0.6s`, `RL_2`: `1.5s`, `RL_3`: `3.0s`/`32.0s`.
- **`rocket_fire_blocked_for_safety`:** Check ladder on LOS-lost only; remove non-OG `target_dist > 140 && wall < 120` block & pistol fallback switch.
- **Visibility & human targeting:** Remove `1600.0u` visibility cutoff; wire human `targeting_me` from `player_aim`.
- **Complete `S_Respawn` (`0x100c45b0`) state reset:** Reset `active_pickup_target`, `active_nav_path`, `nav_path_cursor`, `nav_path_target`, `find_item_think_timer`, `walk_timeout`, `combat_target`, `combat_target_elapsed`, `fighting_pros_target`, and reset `bot.ai` while preserving `say_bank` and setting `spawn_time = self.rotator_time`.

---

### Step 3: Milestone 8 (Phase 2) — Fix Rules, FindItem, TakeItem, Medipack & Walk Bugs
Files: [bot_logic.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/engine/bot_logic.rs), [sim_bots.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs), [sim.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim.rs)

- **`R_FightingPros`/`R_FightingDuel` dead-code bug:** Drive from `BotEnemyState` `visible_now` and `now - last_visible_time <= 3.0` (`5.0` for Mario).
- **`R_Fighting_Control` Generic:** `+400.0` checks `enemy_visible`, NOT `is_human_target`.
- **`R_Fighting` bugs:**
  - Fix inverted human-player switch (`curr_id.is_some() && cand.0.is_none()`) with per-bot `d1`: Baster `19*d1-100`, Mario `25*d1-100`, Lr300 `5*d1-50`, Ron `22*d1-120`, Gregor `28*d1-100`, Generic `150*d1-200`.
  - Fix `Mario frag_scale = 40.0`, `Lr300 frag_scale = 12.0`.
  - Use per-bot hysteresis; remove non-OG `-cand.2 * 0.1`.
  - Fix `R_Mario_Fighting` RL usable check.
  - Wire `evaluate_enemy_threat_power` for the human player.
- **`R_Baster_BaseOrgCtrl`:** Move airborne `(1, 2)` call to `combat_move_penalty` using `IsBotAirborneOrFalling` ground-probe.
- **`Mario_FindItem_Think` & `FindItem` bugs:**
  - Formula `(85.0 - hops) * urge * 0.02`; `|dz| < 32.0` & `fp *= 5.0` only.
  - Skip `288u` refpoint filter for Mario/Lr300; pass `rp.origin[2]`.
  - Require LOS for `5x fP`.
  - Add `dz * 0.7` and include human player in `find_item_enemy_proximity_score`.
- **`R_*_FightingEvas`:** `enemy_dist > item_dist * 0.7` early return; `!has_medipack`; `owned_weapons == 0`.
- **`R_*_TakeItem`:** Per-bot `evaluate_item_goal`; `0.0` when `cur_d >= 1000`; `direct_path = active_nav_path.len() <= 1 && has_valid_nav`; `64 - rem_hops`; Baster `500` & Ron `500, 8`; Generic `owned == 0`.
- **`pickup_kind_to_og_item_id`:** `Fatality => 0x1f`, `Boomer => 0x20`, `Protector => 0x21`, `Pack => 0x24`, `Armor => 0x1e` if `>= 100` else `0x1d`.
- **Un-nest `Lr300` `case 0x19` `+1400`.**
- **Wire `enemy_unseen_time = (now - bot.ai.spawn_time).max(0.0)`** (also resolves the `spawn_time` unused warning).
- **Unneeded-item handling:** Apply `-100` / `-1000` penalty instead of hard skip (keep `find_item_think_timer = 4.0` keep-alive).
- **Hurt damage:** Pass any `hurt_damage > 0`.
- **`GetItems_Check` medipack threshold:** `1 <= hp < 75 && (hp < 50 || bleed)`.
- **`TakeItem_Check`:** Reset `fail_count = 0` when not stuck; `30.0s` timeout.
- **`Walk_GetTargetsFild` / `Walk_Check`:** Random over `cands` fallback; no dedup in `walk_recent_clusters`; `hurt_damage > 0`; `stuck_time == 0.0` on `AT_TARGET_POI`.

---

### Step 4: Milestone 9 (Phase 2) — Fix CTF, DOM, Assault & Deviation Bugs & Commit Phase 2
Files: [ctf.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/engine/ctf.rs), [bot_logic.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/engine/bot_logic.rs), [sim_bots.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_bots.rs), [deviation.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/deviation.rs), [tests.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/tests.rs)

- **`ctf.rs` CTF Commander:**
  - State index: `own==Home && enemy!=Carried => 0`, `own==Home && enemy==Carried => 1`, `own!=Home && enemy==Home => 2`, `own!=Home && enemy!=Home => 3`.
  - Remove dropped-flag single-actor override hack; do not filter `CarrierDefender`/`FlagReturn` in State 1; do not cap Pass 1.
  - Preserve intentional Pass 2 human-closest `BaseDefender` tie-breaker & single-commander design.
- **`ctf.rs` Assault (`ASS_Commander_Think`):**
  - Blue Home: `ceil(N * 0.1)` Carrier + `ceil(N * 0.9)` CarrierDef.
  - Blue Dropped: all CarrierDef.
  - Red away: `N - 1` FlagRet + `1` BaseDef when `N > 3`, else all FlagRet.
  - Pass 1 stickiness.
- **CTF / DOM / Assault rules:**
  - `ctf_base_defender_enemy_score_delta`: `owned_weapons == 0`.
  - Fix `ctf_take_item_score_delta`, `CTF_Carrier_Check` `dist3 <= radius`, `chasing_flag_within_800`.
  - `DOM_OWNER_DEFENDER_ITEM_PENALTY = -800.0` (keep `-900.0` for `S_Walk`).
  - `dom_free_walker_point_score`: unconditional `(64 - hops) * 180`.
  - `DOM_OWNER_DEFENDER_Think`: 3D distances.
  - Rename `ass_carrier_score_delta` param `flag_count` -> `nav_stuck_count`.
- **`deviation.rs`:**
  - `OTHER_Deviation_Think`: `choice == 3` skips `safe_deviation` & `0.1s`; `2.0s` failed-jump cooldown; `0.2s` failed-danger sleep; `dirs[2]` prefer `wish` unless `nav_stuck`; reject water in `safe_deviation`; `pCurrent_waypoint.has_breakaway`; remove `.max(64.0)` clamp.
  - `GL/RL_Deviation_Think`: 7-move jump/stop set at `300.0 u/s`, `consecutive_stop_count < 3`, `1.1x` jump threshold, `min_explode <= 200 || min_path <= 64` gate, `0.3s`/`0.2s` cooldowns, `t = 0` & `0.025s` rocket sub-sampling, unseen projectiles.
- **Update affected unit tests** whose assertions matched old bugs (cite OG VAs).
- **Verify:** `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib` — expect 0 AI failures (ignore only pre-existing `airborne_acceleration_and_gravity_are_applied_to_player`).
- **Commit Phase 2 (AI files ONLY):**
  ```bash
  git add src/engine/bot_logic.rs src/engine/ctf.rs src/frontend/map_view/deviation.rs \
    src/frontend/map_view/loader.rs src/frontend/map_view/mod.rs src/frontend/map_view/sim.rs \
    src/frontend/map_view/sim_bots.rs src/frontend/map_view/tests.rs src/frontend/map_view/types.rs
  git -c commit.gpgsign=false commit -m "Fix OG AI parity bugs across combat, rules, modes, and deviation (Phase 2)"
  ```

---

### Step 5: Milestone 10 — Final Verification, Benchmark, Docs & Release Build
1. `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`
2. `cargo test --test native_launch`
3. `cargo build --release --bin ShineNative`
4. `python3 scripts/ai-benchmark.py --build` (compare against `705.0u` baseline; investigate if regressed `> +150u`).
5. `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --release --lib ctf_base_defender`
6. `SHINE_SOAK_MAPS=af,Cross,enter,dem_dom,tmm_dom,blade,konst,scf SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --release --lib all_maps_bots_do_not_freeze_or_oscillate -- --ignored --nocapture`
7. Optional Windows cross-build (if toolchain installed): `cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu`
8. Update [AI-BEHAVIOR-RE.md](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/docs/AI-BEHAVIOR-RE.md) and [AI-PARITY-DIFF-HANDOFF.md](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/docs/AI-PARITY-DIFF-HANDOFF.md) with the 322-callback audit summary, implemented callbacks, fixed bugs, preserved OG bugfixes, and `EE_*` exclusion note.
9. Remove temp files: `/tmp/wep_{Baster,Mario,Lr300,Ron,Gregor}.c` and `/tmp/af_def_trace.log`.
10. Commit Milestone 10 docs (explicit `git add docs/AI-BEHAVIOR-RE.md docs/AI-PARITY-DIFF-HANDOFF.md`).

---

## 5. Codebase Pitfalls Discovered This Session
- **`PatrolPoint::origin[2]` is already `floor_z + 30.0`** (`286.0` on a `256.0` floor). Hull traces between `CRefPoint` nodes use `[-16, -16, -24]..[16, 16, 32]`; sweeps from `bot.feet` to `wp` use `[feet.x, feet.y, feet.z + 18.0]` -> `[wp.x, wp.y, wp.z - 12.0]` with `[-16, -16, 0.0]..[16, 16, 46.0]`.
- **`AI_TRACE` env var:** Requires `SHINE_AI_TRACE_OUT=/path/to/log` (not `SHINE_AI_TRACE=1`).
- **`PickupItem::despawn_timer`** (`Option<f32>` in `types.rs`): `Some(_)` identifies dropped items.
- **`BotActor` already has `dom_recent_points` / `dom_recent_cursor` and `stuck_time`** (no `nav_stuck_timer` field).
- **`load_slv_map` does NOT populate `bot_patrol_graph`:** Tests needing patrol points load `BotMaps/<map>_rmp.map` via `patrol_graph`.
- **`bot.visible_wp_cache.hops` is a `HashMap<usize, u8>`:** Tie-breaking in `OB_Walk` can vary slightly across runs unless deterministic; always run `ctf_base_defender_on_af_does_not_oscillate_for_30s` at least twice to confirm stability.
- **Unused-field warnings to clean up in Phase 2:** `BotItemState::{perceived_respawn_time, last_seen_time, last_seen_available, recent_waypoints}`, `BotEnemyState::estimated_armor`, `BotAiRuntimeState::spawn_time` (all in `types.rs:3360..3448`).
