# Remaining Weapon and Pickup Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-GAMEPLAY-BUGS-HANDOFF.md` have been investigated and implemented:
- **`give all` Health Cap (`src/frontend/sdl3_window/console.rs`)**:
  - Reversed `CmdGiveItem` (`0x10140540`) in `ShineEng.dll`: OG `give all` tops up health to `100` only if `< 100.0` and does not grant armor. Updated `console.rs` to `sess.health = sess.health.max(100)`.
- **Armor Pickup Cap (`src/frontend/map_view/loader.rs`, `tests.rs`)**:
  - Reversed `PickupArmorItem` (`0x10119220`) in `ShineEng.dll`: all armor pickups (`item_armor_combat`, `item_armor_body`, `item_armor_jacket`) cap at `200` (`199 < armor` rejects; otherwise adds `CItemDef+0x44` and clamps to `200`). Updated `item_armor_jacket` and `item_armor_combat` `max_armor` in `loader.rs` to `200`.
- **Auto-Switch Weapon on Empty Ammo (`src/frontend/sdl3_window/player_loop.rs`)**:
  - Reversed `SwitchToBestAvailableWeaponOnEmpty` (`0x1011ad90`) in `ShineEng.dll`: plays `weapon/noammo.wav` and selects the highest-index owned weapon with ammo. Wired `trigger_empty_weapon_switch` into SMG (`1`) and Elektra (`7`) empty-ammo fire attempts in `player_loop.rs`.

## Connected Items Still Partial or Unimplemented
1. **Pickup Respawn Times & Ammo/Weapon Values (`loader.rs`, `sim.rs`, `player_loop.rs`)**
   - Reverse `CItemDef` / `FinishSpawnItemEntity` (`0x10118ff0`) and weapon/ammo pickup callbacks in `ShineEng.dll` to verify exact respawn durations and ammo quantities for weapons and ammo boxes vs `ShineNative`.

2. **Weapon Pickup Switch Animation (`player_loop.rs`)**
   - Check in `ShineEng.dll` whether picking up a new weapon triggers the holster/draw switch animation (`WeaponSwitchState`) or switches instantly (`player_loop.rs` currently sets `sess.active_weapon = weapon_idx` immediately).

3. **Breakable Screen Damage Calculation (`sim.rs`, `player_loop.rs`)**
   - Reverse breakable / screen entity damage in `ShineEng.dll` to verify why screens currently break in one bullet in `ShineNative` instead of using their configured health/damage calculation.
