# Remaining Gameplay Bugs Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-SUBMENU-AND-AUDIO-PARITY-HANDOFF.md` have been investigated and implemented:
- **Telefrag `MOD16` Kill Feed Notification (`src/frontend/sdl3_window/player_loop.rs`)**:
  - Added `apply_player_respawn_telefrags` to handle `map.telefrag_bots_at(feet)`, credit `sess.frags`, and emit localized `MOD16` kill feed notifications across all player respawn sites (including `death_cam` respawn).
- **Localized `Pause` Menu & `Single Player` Labels (`src/frontend/sdl3_window/settings.rs`)**:
  - Verified `UIBuildSinglePlayerMissionWindow` (`0x1002ccd0`) and `UIBuildInGameMenuWindow` (`0x10031580`) in Ghidra (`ShineEng.dll`).
  - Wired `LocalizationTable::get_or` fallbacks for `PauseMenuLayout` (`IGWnd`, `IGRB`, `IGRL`, `IGRC`, `IGRQ`) and `SinglePlayerLayout` (`PM`, `NM`, `SGSB`, and `Quit` for `close_btn`).
- **`TODO.md` Single-Player Audit (`docs/TODO.md`)**:
  - Marked implemented single-player items (`Language selection`, `OG blood splatter`, `AI weapon cooldowns`).

## Connected Items Still Partial or Unimplemented
1. **`give all` Health/Armor Caps (`console.rs`)**
   - Reverse the original `give all` / max health & armor caps in `ShineEng.dll` (whether max health/armor is 100 or 200) and update `console.rs` accordingly.

2. **Armor Pickup Cap Edge Case (`player_loop.rs` / `sim.rs`)**
   - Check why picking up armor near its cap (e.g. 197 toward 200) could be ignored or fail to clamp properly in original `ShineEng.dll` vs `ShineNative`, and ensure parity.

3. **Auto-Switch Weapon on Empty Ammo (`player_loop.rs`)**
   - Reverse whether the original game automatically switches to another weapon (such as pistol) when running out of SMG/current weapon ammo, and implement matching behavior in `ShineNative`.
