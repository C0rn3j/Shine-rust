# Remaining Single-Player and HUD Polish Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `BOT-WEAPON-KILL-FEED-AND-DEMO-HUD-HANDOFF.md` have been investigated and implemented:
- **Bot-vs-Bot Kill Feed Events (`sim.rs` -> `player_loop.rs`)**:
  - Added `bot_kills: Vec<(usize, usize, usize)>` to `BotStepResult` (`src/frontend/map_view/types.rs` / `sim.rs`) and emitted localized `<killer> <MOD*> (<victim>)` entries into `hud_feed` in `src/frontend/sdl3_window/player_loop.rs`.
- **Match Time-Limit Tracking (`TimeLimitHit`)**:
  - Parsed `TimeLimit` in `parse_mission_limits` (`src/frontend/sdl3_window/settings.rs`), added `time_limit_secs` and `match_end_reason` to `ActiveGameSession` (`src/frontend/sdl3_window/session.rs` / `mod.rs`), and evaluated time-limit match completion in `src/frontend/sdl3_window/render.rs`.
- **Localized Demo Recording / Playback Status (`ClientDrawDemoAndConnectionStatus` `0x10021080`)**:
  - Routed demo recording/playback HUD status labels through `LocalizationTable::get_or` (`DemoRec`, `DemoSize`, `DemoPlay`, `DemoFrame`) with original `ShineEng.dll` English fallbacks.

## Connected Items Still Partial or Unimplemented
1. **Console `timelimit` / `fraglimit` Runtime Cvar Overrides**
   - Allow `timelimit` and `fraglimit` console variables/commands to override or inspect the active session's `time_limit_secs` and `score_limit` mid-match.

2. **Bot-vs-Bot Splash/Projectile Kill Attribution (`damage_bots_splash_with_rules`)**
   - Propagate `attacker_bot` and `weapon_idx` deaths from `damage_bots_splash_with_rules` (`src/frontend/map_view/sim.rs`) into `bot_kills` so rocket/grenade bot-vs-bot kills also appear in `hud_feed` and increment attacker frags.

3. **Localized `Demos` Submenu & `Single Player` Mode/Skill Labels**
   - Wire remaining hardcoded labels in the `Demos` submenu (`Timedemo`, `Play`, `Delete`) and `Settings` tabs through `LocalizationTable::get_or`.
