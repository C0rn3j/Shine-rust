# Remaining UI Localization and Credits/Scoreboard Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `LOCALIZATION-PACKS-AND-TAUNT-MENU-HANDOFF.md` have been investigated and implemented:
- **Localized Audio, Script, and INI Path Resolution (`docs/LOCALIZATION-PACKS.md`)**:
  - Added `SfxPlayer::set_language` in `src/frontend/sdl3_window/audio.rs` so sound lookups check `Data/Localization/<Language>/Sounds/` before falling back to `Data/Sounds/`, wired into `mod.rs` and `input.rs`.
  - Added `read_localized_bin_file`, `read_script_file_ci_for_language`, `parse_single_missions_for_language`, and `load_menu_layout_for_language` in `src/frontend/sdl3_window/settings.rs` so `Interface.ini`, `Strings.ini`, `SingleRules.scr`, and mission briefings resolve from `Data/Localization/<Language>/` first.
- **In-Game Taunt Menu (`ClientDrawAndHandleTauntMenu` `0x10025980`)**:
  - Wired `TAU_STR1`..`TAU_STR5` and `COM_Cancel` from `LocalizationTable` into both the taunt menu overlay (`src/frontend/sdl3_window/render.rs`) and taunt key dispatch (`src/frontend/sdl3_window/input.rs`).
- **Additional `Strings.ini` UI Coverage**:
  - Wired `Desktop`, `Single`, `Multi`, `Setup`, `Prof`, `Quit`, `Yes`, and `No` fallbacks through `LocalizationTable::get_or`.

## Connected Items Still Partial or Unimplemented
1. **`credits.ini` & About/Credits Screen (`UIBuildAboutWindow` / `credits.ini`)**
   - Load `credits.ini` via `read_localized_bin_file("credits.ini", language)` and display the credits/about view from the About/Profile submenu.

2. **Remaining `Strings.ini` HUD & Menu Labels (`SB_*`, `MOD1`..`MOD21`, `GameType_*`, `GameMode_*`)**
   - Wire remaining hardcoded English strings in `src/frontend/sdl3_window/render.rs` and `player_loop.rs` (`TimeLimitHit`, `FragLimitHit`, `SB_Score`, `SB_Ping`, `SB_Time`, `SB_Name`, `SB_AI`, `SB_Status`, `QuitC`, `QuitMes`) through `LocalizationTable::get_or`.

3. **Taunt Audio Precache/Fallback (`taunts/taunt1..5.wav`)**
   - Check `taunts/taunt{1..5}.wav` (`PrecacheWorldspawnResources` `0x10111f9b`) before falling back to `pain100.wav` when a player triggers a taunt in `src/frontend/sdl3_window/input.rs`.
