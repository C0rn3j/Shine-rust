# Give All, Weapon Auto-Switch, and Console Notify Feed Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `CONSOLE-INPUT-AND-TACTICAL-BLEED-HANDOFF.md` have been investigated and implemented:
- **Console In-Line Cursor Editing (`HandleConsoleKeyInput` `0x101469b0`, `RenderConsoleInputPrompt` `0x101464a0`)**:
  - Added `SDLK_HOME`, `SDLK_END`, and `SDLK_DELETE` in `src/frontend/sdl3_window/ffi.rs` and `console_cursor` / `console_ac_dismissed` in `src/frontend/sdl3_window/mod.rs`.
  - Implemented `Left`/`Right`/`Home`/`End`/`Delete`, mid-line insert/backspace, blinking cursor positioning, and `Escape` dismissing the autocomplete popup before closing the console in `src/frontend/sdl3_window/console.rs` and `input.rs`.
- **Tactical Auto-Heal & Limb Damage Parity (`ApplyMedipackTacticalHealing` `0x101187d0`, `GetEntityInventoryItemFlags` `0x1005c320`, `AICallback_GetItems_Check` `0x100b6ab0`)**:
  - Verified `nOrgan_state & 0x4000` (`bAuto_heal_active`) reflects held medipack availability (`sess.medipacks > 0`) and clears when `ApplyMedipackTacticalHealing` runs.
  - Added tactical organ damage tracking for rotator (`torso [0]`) and floor hazard (`legs [2]`) damage paths in `src/frontend/sdl3_window/player_loop.rs`.

## Connected Items Still Partial or Unimplemented
1. **`give all` Debug Command & Weapon Auto-Switch on Empty (`GrantPlayerFullWeaponsAndAmmo` `0x100a1a20`, `SwitchToBestAvailableWeaponOnEmpty` `0x1011ad90`)**
   - Reverse `GrantPlayerFullWeaponsAndAmmo` and the `give` command in `ShineEng.dll` to verify whether `give all` restores max health/armor/medipacks/ammo, and match `ShineNative` in `src/frontend/sdl3_window/console.rs`.
   - Reverse `SwitchToBestAvailableWeaponOnEmpty` (`0x1011ad90`) to verify auto-switching to pistol / best available weapon when the active weapon runs out of ammo, and wire it in `src/frontend/sdl3_window/player_loop.rs`.

2. **Closed-Console Notify Lines (`RenderConsoleOverlay` `0x101466b0`)**
   - When `!self.console_open`, render recent timed console lines at the top-left of the HUD (`g_flEngine_raw_time_sec < line_time + con_notifytime`) matching `RenderConsoleOverlay`.
