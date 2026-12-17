# Remaining Submenu and Audio Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `TELEFRAG-WIRING-AND-MISSION-BRIEFING-HANDOFF.md` have been investigated and implemented:
- **Telefrag Wiring (`src/frontend/sdl3_window/player_loop.rs`, `src/frontend/map_view/sim.rs`)**:
  - Wired `map.telefrag_bots_at(feet)` into all player respawn sites in `player_loop.rs` (incrementing `sess.frags`) and bot respawn overlap telefrags in `sim.rs`.
- **Target ID Teammate Health Display (`src/frontend/sdl3_window/render.rs`)**:
  - Displayed `[<health> HP]` beside friendly teammate names in team modes when `game_options.target_id` is enabled.
- **Mission Victory Briefing (`src/frontend/sdl3_window/render.rs`)**:
  - Loaded `winMission1.txt` / `winMission2.txt` via `read_script_file_ci_for_language` on campaign completion (`Win` on the final mission).

## Connected Items Still Partial or Unimplemented
1. **Telefrag `MOD16` Kill Feed Notification (`player_loop.rs`)**
   - Emit localized `MOD16` kill feed messages into `hud_feed` when a player respawn telefrags a bot in `src/frontend/sdl3_window/player_loop.rs`.

2. **Localized `Pause` Menu & `Single Player` Start/Back Labels (`settings.rs`)**
   - Check `Interface.ini` / `Strings.ini` keys for the remaining `Single Player` and `Pause` menu labels (`Start`, `Resume`, `Quit`) and ensure `LocalizationTable::get_or` fallbacks are used.

3. **Remaining `TODO.md` Single-Player Audit**
   - Audit `docs/TODO.md` to verify which single-player `ShineNative` items remain unimplemented (excluding multiplayer) and update `TODO.md` accordingly.
