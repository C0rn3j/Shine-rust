# AI / Bot Behavior & Firing Patterns RE (`ShineEng.dll`)

Verified against `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`).

## 1. Key `CIdealWorld` Control Fields

Newly added/verified on `/ghidra-mcp/CIdealWorld` (size `10892` preserved):

| Offset | Field | Type | Meaning |
| --- | --- | --- | --- |
| `+0x13bc` (`5052`) | `aAim_target` | `float[3]` | World-space aim target position `[x, y, z]` |
| `+0x13f4` (`5108`) | `dwAction_buttons` | `uint` | Action/input bitmask (`0x1000` = Fire, `0x8000` = Select Pistol, `0x10000 << (w - 1)` = Select Weapon `1..8`) |
| `+0x1404` (`5124`) | `dwFlags` | `uint` | Bit `0x8000` = aim toward `aAim_target` this tick |

## 2. Weapon Selection (`SelectBotFightingWeapon`, `0x100bbd70`)

- Checks that no other `OB_*_Fire` or `OB_Fighting*` action is active in `CIdealWorld::aType_buckets[7]`.
- Queries `C_Nearst_Enemy` (`0x1017a81c`) and invokes the weapon-scoring callback with 3 candidate `(weapon_id, score)` pairs, picking the highest score.
- Requests weapon switch by OR-ing `1 << (15 + weapon_id)` into `CIdealWorld::dwAction_buttons`:
  - `0`: `0x8000` (Pistol)
  - `1..8`: `0x10000` .. `0x800000` (`Machinegun`, `Shotgun`, `Grenade Launcher`, `Rifle`, `Rocket Launcher`, `Hyperblaster`, `Elektra`, `Supersonic`).

## 3. Shared Precondition Check (`CheckBotWeaponFireConditions`, `0x100af3b0`)

This helper is called by **all 9** AI weapon fire callbacks:
1. Target enemy exists (`param_1[1].pTemplate_obj != NULL`) → else `"NO_ENEMY"` (status `6`).
2. Ammo count `>= 1` → else `"FIGHTING_END_NOT_AMMO"` (status `4`).
3. Objective is not `pWorld->pMain_objective` → else `"IS_MAIN"` (status `6`).
4. `C_EnemyState` exists and `nKey_id != 0` → else `"FIGHTING_END_ENEMY_REMOVED"` (status `13`).
5. Enemy alive (`C_EnemyState[6] >= 1.0`) → else `"FIGHTING_END_ENEMY_DIE"` (status `1`).
6. Not same team in team modes (`gameType > 2 && enemy.team == bot.team`) → else `"FIGHTING_END_ENEMY_IS_NOT_ENEMY"` (status `-1`).
7. No other active `OB_*_Fire` action (checked via `IsWeaponFireActionName`, `0x100af0c0`) → else `"OTHER_FIRE"` (status `6`).

## 4. Per-Weapon AI Firing Patterns (18 Newly Created Callbacks)

Previously undefined code in `ShineEng.dll`, discovered via `AIRegister_*_Fire_Check*` (`0x100af5f0`–`0x100b6320`) and created in Ghidra.

Skill level `s` (`0..9`) is read from `GetIndexedClampedDigitFromAIString(0)`.
Timestamps in object storage slots `0` and `1` are stored as integer tenths of a second (`slot * 0.1f`).

| Weapon (ID) | Callback | Ammo | Aim Offset / Lead | Align Threshold | Skill Firing Gate | Notes / OG Quirks |
| --- | --- | --- | --- | --- | --- | --- |
| **Pistol** (`0`) | `0x100b5b60` | hardcoded `100` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+3` if `dz>200` | `dot > 0.75` (`41.4°`) | `s < 9`: `(9-s)*0.22s` cooldown | Falls back silently if `GetIdealObjectStorageWord1(0xe) != 0` |
| **Machinegun** (`1`) | `0x100af630` | `aAmmo[3]` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+3` if `dz>200` | `dot > 0.75` | `s < 9`: **burst** `1.5 + s*0.2s`, **pause** `(9-s)*0.2s` | At `s == 9`, continuous fire while aligned |
| **Shotgun** (`2`) | `0x100b0050` | `aAmmo[0]` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+8` if `dz>200` | `dot > 0.75` | `s < 9`: `(9-s)*0.20s` cooldown | **OG bug**: subtracts eye height `55.0` *after* normalizing `dir.z` |
| **Shotgun _1** (`2`) | `0x100b0410` | `aAmmo[0]` | `z + 32`, `+(200-d)*0.115` if `d<200`, `+6` if `dz>100` | `dot > 0.85` (`31.8°`) | `s < 9`: `(9-s)*0.20s` cooldown | Fixes eye-height normalization bug |
| **Grenade** (`3`) | `0x100b2440` | `aAmmo[4]` | `z + 32` (direct) | `dot > 0.85` | `s < 9`: `(9-s)*0.35s` cooldown | No prediction |
| **Grenade _1** (`3`) | `0x100b2720` | `aAmmo[4]` | `PredictBotProjectileTargetPos`, `v = max(w_grenade_speed*0.7, 1)`, jitter `[0.92, 1.0]` | `dot > 0.85` | `s < 9`: `(9-s)*0.35s` cooldown | Box-traces enemy hull `(-16,-16,0)..(16,16,64)` and eye-to-pred `(-1..1)` with halfway fallback |
| **Rifle** (`4`) | `0x100b07c0` | `aAmmo[5]` | `z + 32` (direct) | `dot > 0.95` (`18.2°`) | `s < 9`: `(9-s)*0.20s` cooldown | Tight sniper alignment cone |
| **Rifle _1** (`4`) | `0x100b0aa0` | `aAmmo[5]` | `z + 32`, `+(2000-d)*0.003` if `d<2000`, `+3` if `dz>200` | `dot > 0.95` | `s < 9`: `(9-s)*0.20s` cooldown | Range-compensated vertical lift |
| **Rocket** (`5`) | `0x100b2da0` | `aAmmo[1]` | enemy origin (no `+32`) | `dot > 0.85` | **`s != 0`**: `(9-s)*0.35s` cooldown | **OG quirk**: checks `s != 0` instead of `s < 9` (skill 0 ignores gate!) |
| **Rocket _1** (`5`) | `0x100b30a0` | `aAmmo[1]` | linear lead `t = (d / g_flW_missile_speed) * rand[0.9, 1.0]`, `z + 32 - 10` | `dot > 0.85` | `s < 9`: `(9-s)*0.35s` cooldown | Box-traces eye-to-pred with halfway fallback; fires at last-known pos for **`0.6s`** after losing LOS |
| **Hyperblaster** (`6`) | `0x100b0e60` | `aAmmo[2]` | `z + 40` | `dot > 0.65` (`49.5°`) | On LOS-loss branch: burst `1.5 + s*0.2s` / pause `(9-s)*0.2s` | Keeps firing at last-known pos for **`0.3s`** after losing LOS |
| **Elektra** (`7`) | `0x100b5f30` | `aAmmo[3]` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+3` if `dz>200` | `dot > 0.75` | `s < 9`: burst `1.5 + s*0.2s`, pause `(9-s)*0.2s` | Mirrors Machinegun logic verbatim |
| **Supersonic** (`8`) | `0x100b5840` | `aAmmo[2] - w_sonic_shot_size` | origin (`+32` if `enemy.z > bot.z`) | angle error mag `< 10.0°` | **always** `(9-s)*0.35s` cooldown | Uses pitch/yaw delta magnitude instead of dot product |

## 5. Projectile Lead & Random Aim Jitter

- **`PredictBotProjectileTargetPos` (`0x100af1b0`)**:
  - Uses Quake III fast inverse square root (`0x5f3759df`).
  - If target is **airborne** (`(flags & 0x200) == 0`): applies gravity drop `vel.z -= g_flSv_gravity * t * 0.5` and lateral velocity jitter proportional to `DAT_10191494 * t * (rand01 - 0.5) * 0.1`.
  - If target is **grounded** (`(flags & 0x200) != 0`): adds ground entity velocity (`ground + 0x28..0x30`) for moving platforms and lateral jitter proportional to `DAT_101914bc * t * (rand01 - 0.5) * 0.1`.
- **`BotGenerateRandomAimOffset` (`0x10066d90`)**:
  - Uniform box jitter: `x ∈ [-13.0, +13.0]`, `y ∈ [-13.0, +13.0]`, `z ∈ [-29.0, +29.0]`.

## 6. Relevance to `ShineNative` `TODO.md`

- The OG game **does** enforce per-weapon AI fire-rate cooldowns for skills `0..8` (`(9 - skill) * {0.20, 0.22, 0.35}s` and MG/Elektra burst/pause cycles) **on top of** the engine weapon cooldowns.
- To fix `ShineNative`'s rapid-firing AI bots (`docs/TODO.md`), gate bot trigger presses by both:
  1. The weapon's own reload/cooldown state (same as human players).
  2. The skill-scaled burst/pause and aim-cone dot-product thresholds above.

## 7. Weapon Scoring (`EvaluateBotFightingWeaponScores`, `0x100b9760`)

Bots evaluate all owned weapons with ammo simultaneously across **3 tactical profiles**:
1. **Long / high-ground profile** (`out1`): favored when `dist > 512` or `dz / dist > 0` (Rifle `4`, Supersonic `8`, Rocket `5`).
2. **Close / healthy profile** (`out2`): favored when `dist < 512` and `health > 50` (Shotgun `2`, Machinegun `1`, Hyperblaster `6`).
3. **Low-health desperation profile** (`out3`): favored when `health <= 50` or `health < 20` (Grenade `3`, Rocket `5`, Supersonic `8`).

- **OG bug**: In the Elektra scoring block (`weapon_bits & 0x80`, ammo at `+0x1f0`), all three winner assignments mistakenly store weapon ID **`6`** (Hyperblaster) instead of **`7`** (Elektra).

## 8. Evasion Strafe Safety (`CheckBotEvasionStrafePosClear`, `0x100bda90`)

Before committing to a strafe direction (e.g., dodging incoming rockets/grenades), bots run a 3-stage hull trace (`(-16,-16,0)..(16,16,64)`, mask `0x2010103`):
1. Step up `18.0` units from bot origin.
2. Trace `64.0` units horizontally along the normalized strafe vector — must be unobstructed (`fraction >= 1.0`).
3. Drop down `80.0` units — must hit solid floor (`fraction < 1.0`) so bots do not strafe off ledges.
4. Reject destinations near any waypoint node marked unreachable (`*(char *)(node + 0xe) == 0`).

Two additional projectile-evasion callbacks were previously undefined in Ghidra and have been created:
- `0x100a8380` → `AICallback_GL_Deviation_Think` (`1950` bytes)
- `0x100ab380` → `AICallback_RL_Deviation_Think` (`2121` bytes)

## 9. Aim Tracking Error, Jitter & Turn Rate (`UpdateBotMovementAndAimControls`, `0x100ce580`)

- **Periodic aim jitter** (when `dwFlags & 0x1` and not `0x800000`): refreshed every `*(float *)(world + 0x13fc)` seconds.
  - **OG bug**: the second `rand()` call writes to `+0x13e0` (pitch jitter) a second time instead of `+0x13e4` (yaw jitter).
- **Skill-scaled angular tracking error** (for `f = 10.0 - skill`, where `skill` is `0..9`):
  - Proportional gain error (biased toward undershooting): `delta[i] *= 1.0 + (rand01 - 0.7) * f * (0.2 * f + 1.0) * 0.008`
  - Additive wobble: `delta[i] += (rand01 - 0.5) * f * (0.1 * f + 1.0) * 0.5`
    - Skill `0`: up to `±10.0°` wobble
    - Skill `5`: up to `±3.75°` wobble
    - Skill `9`: up to `±0.55°` wobble
- **Turn-rate clamp**: both pitch and yaw deltas are clamped to `±local_74` degrees per tick (`32.0°` in the common combat branch), then converted into virtual mouse turn inputs (`delta * 1600.0`).

## 10. CTF AI Role & Commander Architecture

- **`AICallback_CTF_Main_Think` (`0x10093090`)**:
  - Active only when `GameRulesGetCurrentType() == 3` (otherwise deletes all `CTF_*` ideal objects).
  - Reads role from storage dword slot `2`:
    - `0` → `CTF_OB_Carrier`
    - `1` → `CTF_OB_BaseDefender`
    - `2` → `CTF_OB_CarrierDefender`
    - `4` → `CTF_OB_FlagReturn`
  - Spawns `CTF_OB_Commander` when storage dword slot `1 != 0`.
  - When carrying the enemy flag (`CTFPlayerHasOwnTeamFlagInventory`), dispatches `CTF_S_Carrier` (`0x10097600`) to force `CTF_OB_Carrier`.
- **`AICallback_CTF_Commander_Think` (`0x10093ea0`, newly created & named in Ghidra)**:
  - Runs every `0.2s` when `slot 1 == 1`.
  - Determines team state (`1..4`) from `(GetCtfFlagCarryStatus(own), GetCtfFlagCarryStatus(enemy))`.
  - Forces enemy-flag carriers to role `0` (`0x13/0xc`), reads role ratios from indexed floats `1..16` (`ceil(free_bots * ratio)`), and assigns remaining alive teammates using the priority table at **`0x1017aab8`**:

| State | Own Flag | Enemy Flag | Role Priority Order (`0=Carrier, 1=BaseDef, 2=CarrierDef, 4=FlagRet`) |
| --- | --- | --- | --- |
| `0`/`1` | Not carried | Not carried | `[0, 1, 2, 4]` |
| `2` | Not carried | Carried | `[1, 2, 0, 4]` |
| `3` | Carried | Not carried | `[4, 0, 1, 2]` |
| `4` | Carried | Carried | `[4, 1, 2, 0]` |

- **`AICallback_CTF_Carrier_Check` (`0x10094650`)**:
  - Empty-handed: emits `S_TakeItem` (`+1700.0` score) targeting the enemy flag entity.
  - Carrying enemy flag: sets `CTF_OB_Carrier` as `pMain_objective` toward own base flag stand (`spawnflags & 0x8000` ignored). If own flag is also carried, opportunistically stays on `OB_TakeItem` within `400.0u` (`+100` if no usable weapons, `+2*(100-health)` if `health < 55`).
- **`AICallback_CTF_BaseDefender_Check` (`0x10094ef0`)**: requires `slot 2 == 1`, priority byte `2`, flags `0x10200`; resets main objective if stuck within `250.0u` of own base flag stand.
- **`AICallback_CTF_CarrierDefender_Check` (`0x10095410`)** / **`AICallback_CTF_R_CarrierDefender` (`0x10097280`)**: requires `slot 2 == 2`, escorts teammate carrying enemy flag (`+600` for assigned carrier, `-300` otherwise).
- **`AICallback_CTF_FlagReturn_Check` (`0x10095880`)** / **`AICallback_CTF_R_FlagReturn` (`0x10097460`)**: requires `slot 2 == 4`, prioritizes returning own dropped flag (`+14000.0` score when `spawnflags & 0x8000`).

## 11. Waypoint Graph & `BotMaps/*_rmp.map` Pathfinding

- **`LoadWaypointReferenceMap` (`0x100ffe40`)** loads `BotMaps/<level>_rmp.map`, calls `ParseWaypointReferenceMapEntities` (`0x10100050`), and calls `RebuildWaypointSpatialGrid` (`0x10106f50`).
- **`SearchWaypointPathRecursive` (`0x100d1f10`)** runs recursive hop-count search (max depth `0x40`, max `0x2000` expansions, randomized neighbor order via `rand()`).
- **Shipped CTF `BotMaps` connectivity** (many small disconnected components — reverse search from `goal_idx` is required so bots do not snap to an unreachable cluster):
  - `af`: `597` nodes, `71` components (largest `424`; Blue base `29` ↔ Red base `532` in `38` hops)
  - `mining`: `514` nodes, `111` components (largest `314`)
  - `dl`: `600` nodes, `206` components (largest `284`)
  - `guards`: `853` nodes, `162` components (largest `507`)
  - `locust`: `881` nodes, `379` components (largest `198`)
  - `celestial`: `411` nodes, `106` components (largest `224`)
  - `scf`: `1058` nodes, `289` components (largest `628`)
- **Trigger annotations across all shipped `BotMaps/*.map`**: `trigger_hurt` (`1867`), `trigger_multiple` (`191`), `trigger_jumppad` (`125`), `teleport` (`111`), `door_trigger` (`7`), `team_cpoint` (`6`), `path_corner` (`1`).

## 12. Domination Scoring & Rocket Jumping

- **`AICallback_DOM_FREE_WALKER_Think` (`0x100995b0`)**: neutral bonus `+300`, proximity bonuses (`+1200` within `512u`, `+5800` within `260u`), `trigger_hurt` avoidance (`-800 * dmg` for `dmg > 1`), outnumbered bonuses (`+500`/`+1500`), waypoint routing.
- **`AICallback_DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`)**: 3-slot ring buffer of recently visited points (`slots 0..2`, cursor `slot 7`, `-350.0` penalty), spreading attackers (`+250` if 0 assigned, `-200` per teammate).
- **`CheckBotCanRocketJump` (`0x100e1a30`)**: requires weapon `5`, ammo `>= 1`, grounded, not crouching/frozen, `health >= 40`, arcade mode, `skill >= 5`, `tct_self_radius_damage_factor <= 0.7`, and `effective_hp - 15 >= missile_damage * self_factor` (`effective_hp = armor ? health * 3.333 : health`).

## 13. `ShineNative` Parity Status

### Implemented in `ShineNative`
- [x] Per-weapon skill-scaled fire cooldowns, MG/Elektra burst-pause cycles, and aim-cone dot thresholds (`sim_bots.rs::bot_weapon_fire_cooldown`, `bot_weapon_aim_dot_threshold`).
- [x] Skill-scaled additive wobble, proportional undershoot tracking error, and `32°`/tick yaw turn-rate clamp (`sim_bots.rs::bot_apply_og_aim_and_spread`, `bot_turn_toward_yaw`).
- [x] Uniform projectile target aim jitter `x,y ∈ [-13, 13], z ∈ [-29, 29]` for skills `< 9` (`sim_bots.rs::bot_random_aim_offset`).
- [x] Projectile lead prediction for Grenade Launcher (`0.7 * speed`, jitter `[0.92, 1.0]`) and Rocket Launcher (`speed`, jitter `[0.90, 1.0]`, `-10` Z splash bias) with airborne gravity drop (`sim_bots.rs::predict_bot_projectile_aim`).
- [x] Post-LOS suppression fire memory at last-known enemy position for Rocket Launcher (`0.6s`) and Hyperblaster (`0.3s`) (`sim_bots.rs`).
- [x] Low-health escape retreat (`hp < 25`, no medipack) backing away along clear directions (`sim_bots.rs`, `FindBotEscapePath` `0x100dc4b0`).
- [x] 3-profile combat weapon scoring (`types.rs::select_combat_weapon_with_elevation`, matching `0x100b9760` without the OG Elektra→Hyperblaster bug).
- [x] 3-stage evasion strafe safety, ledge avoidance, and incoming projectile dodge (`sim_bots.rs::bot_strafe_clear`).
- [x] CTF role assignment using OG `0x1017aab8` priority table (`ctf.rs::assign_role`, `goal_for_team`).
- [x] `CTF_BaseDefender` stuck-reset within `250.0u` of own flag stand (`sim_bots.rs`, `0x10094ef0`).
- [x] Opportunistic CTF carrier pickup within `400u` (`+100` if unarmed, `+2*(100-hp)` if `hp < 55`) when both flags are carried (`sim_bots.rs`).
- [x] Full OG item goal scoring table (`sim_bots.rs::evaluate_bot_item_goal_score`, `pickup_kind_to_og_item_id`) wired into active item seeking (free-roam, low health, unarmed).
- [x] Waypoint routing for CTF, Domination, and Patrol using reverse Dijkstra over `BotMaps/*_rmp.map` (`sim.rs::domination_next_waypoint_goal_with_los`), preferring connected start nodes with LOS and matching floor height (`|dz| < 96u`), safe routes around `trigger_hurt` nodes (`cost 50`), and gently favoring flat routes over `hasabreakaway` ledge drops (`cost 2` vs `1`).
- [x] Parsed `refpoint.radius`, `hasabreakaway`, trigger annotations (`trigger_hurt`, `teleport`, `trigger_jumppad`, `door_trigger`), and `refpointcluster` entries (`bot_logic.rs::PatrolPoint`, `refpoint_clusters`). `radius` governs patrol arrival and waypoint advance thresholds.
- [x] Active stuck recovery (perpendicular `bot_strafe_clear` sidestep when `stuck_time >= 0.75s`) and smooth non-combat yaw turning (`32°`/tick clamp) for CTF & Domination.
- [x] Domination neutral bonus (`+300`), outnumbered bonuses (`+500`/`+1500`), proximity bonuses (`+1200`/`+5800`), `trigger_hurt` avoidance (`-800*dmg`), crowding spread (`+250`), and 3-slot recent-point ring buffer (`-350`).
- [x] Shared `maybe_rocket_jump` helper matching `CheckBotCanRocketJump` (`0x100e1a30`) across CTF, Domination, and Patrol.

### Remaining Gaps
1. **CTF Commander script ratios**
   - [ ] Read per-role ratio ceilings from `CTF_OB_Commander` (`indexed floats 1..16`) instead of round-robin distribution.
2. **Navigation & `BotMaps/*_rmp.map` hierarchy**
   - [ ] Traverse parsed `refpointcluster` / `neighbor_clusters` for hierarchical long-range routing and cluster/jump links (`SearchWaypointPathRecursive` `+0x0c/+0x10` and `+0x0d/+0x1c`).
   - [ ] Incorporate `teleport`, `trigger_jumppad`, and `door_trigger` links directly as graph edges during pathfinding.
   - [ ] Avoid `environmentpoints*` / `envpoiflags*` hazards.
3. **Combat & Prediction**
   - [ ] Add moving-platform ground velocity to `predict_bot_projectile_aim`.
   - [ ] Implement `AICallback_GL_Deviation_Think` (`0x100a8380`) and `AICallback_RL_Deviation_Think` (`0x100ab380`) full projectile evasion behaviors.
4. **Domination completeness**
   - [ ] Port `AICallback_DOM_OWNER_DEFENDER_Think` (`0x1009a580`) bodyguard role (follow assigned teammate when `> 300u` away, capture unowned/enemy points within `500u`).
   - [ ] Port visible waypoint distance bonus `(64 - wp_dist) * 180`.
5. **Full `AI_Ideal_*` Script Graph Interpreter**
   - [ ] Execute `AI_Ideal_Rule`, `AI_Ideal_Objective`, `AI_Ideal_Sentence`, and `AI_Ideal_Instruction` graphs parsed from `Scripts/*.map` (`mario.map`, `baster.map`, `Gregor.map`, `Lr300.map`, `ron.map`).
