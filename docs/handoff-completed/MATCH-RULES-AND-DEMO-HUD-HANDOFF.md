# Match Rules and Demo/HUD Polish Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `SCOREBOARD-AND-GAMEPLAY-HUD-HANDOFF.md` have been investigated and implemented:
- **In-Game Tab Scoreboard Overlay (`ClientDrawScoreboardAndRequestScores` `0x100202e0`)**:
  - Wired `SB_Score`, `SB_Ping`, `SB_Time`, `SB_Name`, `SB_AI`, `SB_Red`, `SB_Blue`, `SB_Lead`, `SB_Deuce`, `IAmHuman`, and `IAmBot` from `LocalizationTable` into the Tab scoreboard in `src/frontend/sdl3_window/render.rs`.
- **Localized Death & Frag Feed Announcements (`MOD1`..`MOD21`)**:
  - Routed player death feed messages in `src/frontend/sdl3_window/player_loop.rs` (`MOD1`, `MOD2`, `MOD12`, `MOD19`) through `LocalizationTable::get_or`.
- **Quit Confirmation Dialog (`UIShowQuitConfirmation` `0x10028af0`)**:
  - Added `quit_confirm_open` in `src/frontend/sdl3_window/mod.rs`, `draw_quit_confirm_dialog` (`440x90`, `QuitC`, `QuitMes`, `Yes`, `No`) in `src/frontend/sdl3_window/render.rs`, and keyboard (`Enter`/`Escape`) + mouse click handling in `src/frontend/sdl3_window/input.rs`.

## Connected Items Still Partial or Unimplemented
1. **Localized Match-End Limit & Team Win Announcements (`TimeLimitHit`, `FragLimitHit`, `BlueTeamWins`, `RedTeamWins`, `HeWins`)**
   - Display the localized limit-hit and winner announcement in `src/frontend/sdl3_window/render.rs` when `match_result` is set.

2. **Localized GameType & GameMode Labels (`GameType_*`, `GameMode_*`, `DA`..`CTFT`)**
   - Map `SingleMission.task_type` and tactical/arcade mode labels in the Single Player mission window (`src/frontend/sdl3_window/render.rs`) through `LocalizationTable::get_or`.

3. **In-Game HUD `MOD3`..`MOD11` Weapon-Specific Kill Feed**
   - Distinguish weapon-specific kill messages (`MOD3`..`MOD11`, `NMODC1`..`NMODC9`) when bots kill the player or each other in `src/frontend/sdl3_window/player_loop.rs`.
