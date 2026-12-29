# Game Modes & Match Lifecycle (`ShineEng.dll` & `ShineNative`)

> **Status: Stub.** Populate with verified Ghidra findings from `/ShineEng.dll`
> as game-mode RE and implementation work progresses. For Domination specifics,
> see [DOMINATION-RE.md](DOMINATION-RE.md).

## Scope

- Match lifecycle (`GameRulesUpdateMatchStateAndLimits` `0x100516a0`, `GameRulesSelectGameTypeAndTask` `0x1004f040`): pre-match briefing/freeze (`g_nLevel_freeze_players`), warmup, frag/time/capture limits, overtime, intermission, and map rotation (`Maps/maps.txt`)
- **Single Player / Campaign:** `Scripts/SingleRules.scr` mission roster, task rules (`sv_RuleTask` / `sv_RuleTaskNum`), and progression
- **Deathmatch (DM) & Team Deathmatch (TDM):** scoring, team assignment, respawning
- **Capture the Flag (CTF):** flag states (at base, carried, dropped), return timers, captures, scoring, and team spawn selection (`CtfSelectTeamSpawnPoint` `0x10006a80`)
- **Domination (DOM):** control points (`team_cpoint`) and scoring — see [DOMINATION-RE.md](DOMINATION-RE.md)
- **Assault (ASS):** objective stages, attacker/defender roles, and `AICallback_ASS_*` (`0x1009cf00..0x1009fc90`)

## Original Engine (`ShineEng.dll`)

- *TBD:* Document `CGameRules` / mode-specific rule classes, scoring tables,
  team-balancing rules, and single-player briefing/freeze state transitions.

## `ShineNative` Implementation

- [`src/engine/ctf.rs`](../src/engine/ctf.rs) — CTF flag state machine, scoring, and bot role assignment
- [`src/frontend/sdl3_window/session/`](../src/frontend/sdl3_window/session/) — active game session, mission limits, and match loop
- [`src/frontend/sdl3_window/rotation.rs`](../src/frontend/sdl3_window/rotation.rs) — map rotation
- [`src/frontend/map_view/sim/`](../src/frontend/map_view/sim/) — spawns, Domination control points, and combat scoring

## Open Questions & Gaps

- *TBD:* Single-player pre-match spectator/briefing state and `coment/fight.wav` transition.
- *TBD:* Full Assault mode entity/objective rules and AI callbacks.
- *TBD:* Exact CTF drop/return timers, flag models, and overtime tie-breakers.
