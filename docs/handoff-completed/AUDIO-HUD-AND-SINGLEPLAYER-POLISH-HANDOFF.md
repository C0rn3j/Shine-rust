# Audio, HUD & Singleplayer Polish Handoff (Completed)

## Completed & Verified

1. **In-game Tab Scoreboard & Match Timer / End-of-Match Summary**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientDrawScoreboardAndRequestScores` (`0x1001fc90`) and `ClientDrawScoreboardColumnBars` (`0x1001fb40`); added plate comment on `0x1001fc90`.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Added `match_elapsed` timer to `ActiveGameSession` and rendered `MM:SS` in the top-right score HUD and scoreboard header.
     - Upgraded the `Tab` / end-of-match (`match_result.is_some()`) scoreboard with `SCORE | PING | TIME | NAME | AI/TYPE` columns, team-colored / player-highlighted row bars, team lead banner (`BLUE LEAD` / `RED LEAD` / `DEUCE`), local player name (`player_setup.name`), and end-of-match summary banner.

2. **Audio Settings (`3D Sound`, `Reverse Stereo`, `CD Audio`) & Ambient/3D Spatialization**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `UIBuildSoundOptionsWindow` (`0x10037d60`), `SoundRegisterConsoleVariablesOnce` (`0x100470d0`), `SoundGetBackendTypeIfEnabled` (`0x10047660`), and `UpdateDirectSound3DListener` (`0x101358e0`); added plate comment on `0x101358e0`.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Added `sound_3d`, `reverse_stereo`, and `cd_audio` to `AudioSettings` (persisted in `audio.ini`), added `sound_settings_row` (6 rows) to the Sound Options menu, and wired `SfxPlayer::spatial_pan` (`sound_3d`, `reverse_stereo`) and `AudioSettings::effective_music` (`cd_audio`).

3. **Weapon & Pickup HUD Polish (Weapon Bar Highlight & Damage Direction Indicator)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientDrawStatusHud` (`0x10022430`) and `ClientDrawCurrentWeaponHudIcon` (`0x10023a70`); added plate comments on both.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Added `weapon_bar_highlight_timer` to `ActiveGameSession`, triggered on weapon switch/drop, highlighting the active slot and displaying the weapon name above the `1-9` bar.
     - Added `damage_indicator` to `ActiveGameSession` from directional damage (`compute_directional_damage_kick`), rendering a fading red directional edge flash on screen edges.
