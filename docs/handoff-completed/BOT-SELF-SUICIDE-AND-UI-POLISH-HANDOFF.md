# Bot Self-Kill Attribution and Remaining UI Polish Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-SINGLEPLAYER-AND-HUD-POLISH-HANDOFF.md` have been investigated and implemented:
- **Console `timelimit` / `fraglimit` Runtime Cvar Overrides (`src/frontend/sdl3_window/console.rs`)**:
  - Added `fraglimit` and `timelimit` to `CONSOLE_AUTOCOMPLETE_ITEMS` and `execute_console_line` so users can inspect or override `score_limit` and `time_limit_secs` mid-match.
- **Bot-vs-Bot Splash/Projectile Kill Attribution (`src/frontend/map_view/sim.rs`, `player_loop.rs`)**:
  - Updated `LoadedMap::damage_bots_splash_with_rules` to return `(attacker_bot, victim_bot)` kill pairs, increment `bots[att].frags`, and emit localized `<killer> <MOD6/MOD8/MOD2> (<victim>)` entries into `hud_feed`.
- **Localized `Demos` Submenu & `Settings` Labels (`src/frontend/sdl3_window/render.rs`)**:
  - Wired `GameOpt` (`Game Options`), `Cancel` (`Back`), `Ok` (`Play`), and `DelP` (`Delete`) through `LocalizationTable::get_or`.

## Connected Items Still Partial or Unimplemented
1. **Bot Self-Kill / Environmental Death Feed (`MOD19`, `MOD1`)**
   - Emit localized `MOD19` / `MOD1` messages into `hud_feed` (and decrement `bot.frags` on suicide matching `PlayerDie`) when a bot dies from its own splash or environmental hazard/drowning in `sim.rs`.

2. **Localized `Pause` Menu & `Single Player` Button Labels (`Start`, `Back`)**
   - Wire remaining hardcoded `Single Player` / `Controls` / `Display` button labels (`Advanced...`, `Bindings...`, `Start Mission`) through `LocalizationTable::get_or`.

3. **Console `fraglimit` / `timelimit` Persistence & Unit Tests**
   - Add unit tests covering `fraglimit` / `timelimit` console command parsing and `damage_bots_splash_with_rules` bot-vs-bot kill attribution.
