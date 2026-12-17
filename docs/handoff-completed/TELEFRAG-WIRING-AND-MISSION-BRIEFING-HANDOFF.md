# Telefrag Wiring and Mission Briefing Polish Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-GAMEPLAY-PARITY-HANDOFF.md` have been investigated and implemented:
- **Weapon Rules Fallback (`src/frontend/sdl3_window/mod.rs`)**:
  - Updated `rules_name` to match `TeamDeathmatch` -> `TeamRules.scr` and fall back to `DMRules.scr` when a mode-specific rules script is absent.
- **Target ID HUD (`src/frontend/map_view/sim.rs`, `src/frontend/sdl3_window/render.rs`)**:
  - Added `LoadedMap::target_bot_under_crosshair` and rendered the crosshair-targeted bot's name (with team color) below the crosshair when `game_options.target_id` is enabled.
- **Respawn Telefrag Helper & Tests (`src/frontend/map_view/sim.rs`, `tests.rs`)**:
  - Added `LoadedMap::telefrag_bots_at` and unit test `target_bot_under_crosshair_and_telefrag_work_as_expected`.

## Connected Items Still Partial or Unimplemented
1. **Call `telefrag_bots_at` on Player & Bot Respawns**
   - Wire `map.telefrag_bots_at(feet)` into all player respawn sites in `src/frontend/sdl3_window/player_loop.rs` (and bot respawn in `sim.rs`), incrementing killer frags and emitting `MOD16` / telefrag messages when a telefrag occurs.

2. **Target ID Teammate Health Display**
   - In team modes (`Team`, `CTF`, `Domination`, `Assault`), show the targeted teammate's remaining health beside their name when `game_options.target_id` is enabled (`render.rs`).

3. **Mission Victory Briefing (`winMission1.txt` / `winMission2.txt`)**
   - Display `winMission1.txt` / `winMission2.txt` (loaded via `read_script_file_ci_for_language`) on campaign completion (`Win` on the final mission in `render.rs`).
