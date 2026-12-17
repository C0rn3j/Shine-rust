# Scoreboard Overlay and Gameplay HUD Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-UI-LOCALIZATION-AND-CREDITS-HANDOFF.md` have been investigated and implemented:
- **`credits.ini` & About/Credits Screen (`UIBuildCreditsWindow` `0x10037390`)**:
  - Added `CreditEntry` and `parse_credits_ini` in `src/frontend/sdl3_window/settings.rs` loading `credits.ini` via `read_localized_bin_file("credits.ini", language)` (and reloading on Language switch in `input.rs`).
  - Rendered cycling `Name` / `J1` / `J2` credits entries inside the About/Profile submenu (`sub_win == 4`) in `src/frontend/sdl3_window/render.rs`.
- **Remaining `Strings.ini` UI Coverage**:
  - Wired the Display/Renderer `Yes`/`No` checkboxes in `src/frontend/sdl3_window/render.rs` through `LocalizationTable::get_or`.
- **Taunt Audio Precache/Fallback (`PrecacheWorldspawnResources` `0x10111f9b`)**:
  - Added `SfxPlayer::has_sound` in `src/frontend/sdl3_window/audio.rs` and updated taunt key dispatch in `src/frontend/sdl3_window/input.rs` to play `taunts/taunt{1..5}.wav` if present before falling back to `pain100.wav`.

## Connected Items Still Partial or Unimplemented
1. **In-Game Tab Scoreboard Overlay (`ClientDrawScoreboardAndRequestScores` `0x100202e0`)**
   - Render the Tab-held scoreboard showing player & bot names, frags, deaths, ping/AI status, and team totals (`SB_Score`, `SB_Ping`, `SB_Time`, `SB_Name`, `SB_AI`, `SB_Status`, `SB_Red`, `SB_Blue`, `SB_Deuce`, `SB_Lead` from `LocalizationTable`).

2. **Localized Frag/Death & Match-End Announcements (`MOD1`..`MOD21`, `TimeLimitHit`, `FragLimitHit`)**
   - Route frag/death feed messages and match-end limit announcements through `LocalizationTable::get_or` instead of hardcoded English strings.

3. **Quit Confirmation Dialog (`UIShowQuitConfirmation` `0x10028b10`, `QuitC`, `QuitMes`)**
   - Add an optional localized quit confirmation prompt (`QuitC` / `QuitMes` / `Yes` / `No`) matching the original menu behavior.
