# Remaining Single-Player Gameplay Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-HUD-AND-SUBMENU-POLISH-HANDOFF.md` have been investigated and implemented:
- **Localized Settings Buttons (`src/frontend/sdl3_window/settings.rs`)**:
  - Wired `Controls`, `SoundSet`, `Dispset`, `GameOpt`, and `PlSet` fallbacks in `load_menu_layout_for_language` through `LocalizationTable::get_or`.
- **Localized `Advanced Graphics` Quality Options (`src/frontend/sdl3_window/render.rs`)**:
  - Wired `VSmall` (`Low`), `VMed` (`Medium`), and `VHigh` (`High`) in the `Advanced Graphics` sub-panel through `LocalizationTable::get_or`.
- **Splash Kill Attribution Unit Test (`src/frontend/map_view/tests.rs`)**:
  - Added `damage_bots_splash_tracks_bot_vs_bot_kills_and_self_suicide` verifying bot-vs-bot frag increments and self-suicide frag decrements.

## Connected Items Still Partial or Unimplemented
1. **Weapon Rules `DMRules.scr` / `TeamRules.scr` / `CTFRules.scr` Profile Loading**
   - Load mode-specific weapon/rules overrides from `DMRules.scr`, `TeamRules.scr`, and `CTFRules.scr` when launching non-Single-Player or console `map` sessions (`src/frontend/sdl3_window/mod.rs` / `settings.rs`).

2. **Target ID HUD (`game_options.target_id`)**
   - Display the crosshair-targeted bot/teammate name (and health/team color) on the HUD when `target_id` is enabled in `Game Options` (`src/frontend/sdl3_window/render.rs`).

3. **Bot Spawn Protection & Respawn Telefrag Handling**
   - Check if `LoadedMap::select_player_respawn` or bot respawn overlaps another actor and handle telefrag/spawn-protection parity (`PlayerSpawn` / `ClientSpawn`).
