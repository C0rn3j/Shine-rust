# Remaining HUD and Submenu Polish Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `BOT-SELF-SUICIDE-AND-UI-POLISH-HANDOFF.md` have been investigated and implemented:
- **Bot Self-Kill / Environmental Death Feed (`PlayerDie` `0x10116d40`, `MOD19`, `MOD1`)**:
  - Updated `LoadedMap::damage_bots_splash_with_rules` (`src/frontend/map_view/sim.rs`) to decrement `bot.frags` on suicide (`att == index`) and emit `MOD19` in `hud_feed` (`src/frontend/sdl3_window/player_loop.rs`).
  - Added `bot_env_deaths: Vec<usize>` to `BotStepResult` (`src/frontend/map_view/types.rs` / `sim.rs`) so bot bleed/drown deaths emit `MOD1` into `hud_feed`.
- **Localized UI Button Labels**:
  - Wired `Advanced...` (`VCustom`) in `src/frontend/sdl3_window/render.rs` through `LocalizationTable::get_or`.
- **Unit Tests**:
  - Added `console_autocomplete_includes_fraglimit_and_timelimit` in `src/frontend/sdl3_window/tests.rs`.

## Connected Items Still Partial or Unimplemented
1. **Localized `Pause` Menu & `Single Player` Start/Back Buttons**
   - Wire `Single Player` (`Start`), `Controls` (`Controls`), `Sound` (`SoundSet`), and `Display` (`Dispset`) sub-panel headers/buttons through `LocalizationTable::get_or` in `src/frontend/sdl3_window/settings.rs` and `render.rs`.

2. **Remaining `Display` / `Game Options` Localization**
   - Localize `VSmall` / `VMed` / `VHigh` (`Low` / `Medium` / `High`) in the `Advanced Graphics` sub-panel (`src/frontend/sdl3_window/render.rs`).

3. **Splash Kill Attribution Unit Test**
   - Add a `sim.rs` / `map_view::tests` unit test verifying `damage_bots_splash_with_rules` increments attacker frags on bot-vs-bot kills and decrements frags on self-kill.
