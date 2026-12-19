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

## 3. Shared Precondition Check (`CheckRocketLauncherFireConditions`, `0x100af3b0`)

Despite its legacy name, this helper is called by **all 9** AI weapon fire callbacks:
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
