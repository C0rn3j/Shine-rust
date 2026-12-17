# AI Weapon Cooldowns and Breakable Screen Damage Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `GIVE-ALL-AND-WEAPON-AUTOSWITCH-HANDOFF.md` have been investigated and implemented:
- **`give all` Debug Command & Weapon Auto-Switch on Empty (`GrantPlayerFullWeaponsAndAmmo` `0x100a1a20`, `SwitchToBestAvailableWeaponOnEmpty` `0x1011ad90`)**:
  - Updated `give all` in `src/frontend/sdl3_window/console.rs` to also grant a medipack and clear tactical organ damage/bleed state.
  - Removed the incorrect `auto_switch_weapon` (`cl_autoswitch`, which governs weapon pickup) gate on `best_available_weapon_on_empty` in `src/frontend/sdl3_window/player_loop.rs` and wired empty Hyperblaster auto-switch to match `SwitchToBestAvailableWeaponOnEmpty`.
- **Closed-Console Notify Lines (`RenderConsoleOverlay` `0x101466b0`)**:
  - Added `console_notify` timed line buffer in `src/frontend/sdl3_window/mod.rs` and `console.rs`, and rendered active lines (`< 3.0s`) at the top-left of the HUD when `!self.console_open` in `src/frontend/sdl3_window/render.rs`.

## Connected Items Still Partial or Unimplemented
1. **AI Weapon Cooldown Parity (`TODO.md`: AI firing rate)**
   - Reverse the bot weapon-firing cooldown logic in `ShineEng.dll` (e.g. `AICallback_RLAUNCHER_Fire_Check_3`, shotgun/rifle/pistol bot fire intervals) and ensure `ShineNative` bots respect per-weapon fire cooldowns in `src/frontend/map_view/sim.rs`.

2. **Breakable Screen / Glass Damage Calculation (`TODO.md`: Shooting out screens)**
   - Reverse `func_breakable` / screen entity damage handling in `ShineEng.dll` and ensure `ShineNative` applies actual weapon damage against entity health rather than breaking on any single bullet.
