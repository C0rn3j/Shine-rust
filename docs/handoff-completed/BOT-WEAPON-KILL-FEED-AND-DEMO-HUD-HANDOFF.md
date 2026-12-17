# Bot-vs-Bot Kill Feed and Demo/HUD Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `MATCH-RULES-AND-DEMO-HUD-HANDOFF.md` have been investigated and implemented:
- **Localized Match-End Limit Announcements (`TimeLimitHit`, `FragLimitHit`, `GameRulesUpdateMatchStateAndLimits` `0x10051fd5`)**:
  - Wired `FragLimitHit` into the match-over scoreboard banner and match-end modal in `src/frontend/sdl3_window/render.rs`.
- **Localized GameType & GameMode Labels**:
  - Mapped `SingleMission.task_type` (`GameType_Deathmatch`, `GameType_TeamDeathmatch`, `GameType_CTF`, `GameType_Domination`, `GameType_Assault`, `GameType_Single`) and `Map` / `GameMode` labels through `LocalizationTable::get_or` in `src/frontend/sdl3_window/render.rs`.
- **In-Game HUD `MOD2`..`MOD11` Weapon-Specific Kill Feed**:
  - Mapped bot attacker weapon indices (`active_weapon` and `proj.weapon_idx`) to `MOD2`..`MOD11` in `src/frontend/sdl3_window/player_loop.rs`.

## Connected Items Still Partial or Unimplemented
1. **Bot-vs-Bot Kill Feed Events (`sim.rs` -> `hud_feed`)**
   - Emit localized kill feed messages (`<victim> <MOD*> <killer>`) when bots kill other bots in `LoadedMap::step_bots_with_rules_and_projectiles` (`src/frontend/map_view/sim.rs`).

2. **Match Time-Limit Tracking (`TimeLimitHit`)**
   - Track `timelimit` rule in `GameSession` (`src/frontend/sdl3_window/session.rs`) and end the match with `TimeLimitHit` when `match_elapsed >= time_limit`.

3. **Localized Demo Recording / Playback Status (`ClientDrawDemoAndConnectionStatus` `0x10021080`)**
   - Localize the demo recording/playback HUD status lines and `Demo` window labels in `src/frontend/sdl3_window/render.rs`.
