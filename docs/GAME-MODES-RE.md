# Game Modes & Match Lifecycle (`ShineEng.dll` & `ShineNative`)

## Scope

- Match lifecycle (`GameRulesUpdateMatchStateAndLimits` `0x100516a0`, `GameRulesSelectGameTypeAndTask` `0x1004f040`): pre-match briefing/freeze (`g_nLevel_freeze_players`), warmup, frag/time/capture limits, overtime, intermission, and map rotation (`Maps/maps.txt`)
- **Single Player / Campaign:** `Scripts/SingleRules.scr` mission roster, task rules (`sv_RuleTask` / `sv_RuleTaskNum`), and progression
- **Deathmatch (DM) & Team Deathmatch (TDM):** scoring, team assignment, respawning
- **Capture the Flag (CTF):** flag states (at base, carried, dropped), return timers, captures, scoring, and team spawn selection (`CtfSelectTeamSpawnPoint` `0x10006a80`)
- **Domination (DOM):** control points (`team_cpoint`) and scoring — see [DOMINATION-RE.md](DOMINATION-RE.md)
- **Assault (ASS):** objective stages, attacker/defender roles, and `AICallback_ASS_*` (`0x1009cf00..0x1009fc90`)

## Original Engine (`ShineEng.dll`)

### Selecting the rules

The [server rules implementation](../decomp/src/ShineEng/rules_profile.cpp)
initializes six rule sets (`1004e8e0`). `GameRulesSelectGameTypeAndTask`
(`1004f040`) compares `sv_GameType` case-insensitively. `Deathmatch` and
`DM` select deathmatch; `CTF`, `Domination` and `Assault` require full
matches. Anything beginning with `Team` selects team deathmatch. The
fallback is single player. Domination resets control points and Assault
resets the flag globals before selecting the active rules.

The [script loader](../decomp/src/ShineEng/rules_match.cpp) (`1004f560`)
uses `CTFRules.scr` for CTF, Domination and Assault. Team deathmatch,
deathmatch and single player use `TeamRules.scr`, `DMRules.scr` and
`SingleRules.scr` respectively. The loader sets the active parser before
opening the file. An allocation failure leaves the file open. A short
read frees the buffer and closes the file. A parse failure deletes each
profile and clears the profile array.

Both team scores reset to `"0"`. A nonempty `sv_RuleTask` other than
`None` selects by name; otherwise `sv_RuleTaskNum` selects by index.
`1004f1e0` applies `sv_RuleProfile`, sets the task flag if the task has a
description pointer, and announces Tactical only when the profile's
tactical field equals 1. The custom mode reader (`1004f280`) treats any
string except `Arcade` as tactical.

### Starting a map

[`CServer::ServerSpawnMap`](../decomp/src/ShineEng/server_map_lifecycle.cpp)
(`0x10055f00`) broadcasts `reconnect` if the server is already active,
resets gravity to 800, clamps skill to 0–3, then selects the rules and
profile. The server enters load state 1 before precaching. If the requested
`.slv` fails to load, it clears the BSP pointer and deactivates the server.

After spawning the entities, the server copies the BSP bounds into entity
zero and enters state 2. It sets the frame delta to 0.1 seconds and runs
two object frames before capturing the baselines. Body queue setup and
client initialization follow. The final step publishes the master status
and records the simulation time.

### Flag pickups, captures and returns

The [pickup handlers](../decomp/src/ShineEng/game_flags.cpp) both award
five frags to the carrier and broadcast the capture. In Assault (`10005ef0`)
only the red flag can be taken and a blue capture adds 25 team points.
In CTF (`10006cb0`) either side can capture for one team point. A capture
clears both flag powerups and rebuilds the player's powerup mask. Both
handlers return zero after a capture and one after taking the enemy flag.

The [flag pickup method](../decomp/src/ShineEng/item_spawns.cpp)
(`10065110`) rejects a missing definition or a picker of type 42. It
then calls the item table's pickup callback and returns whether the
result was nonzero. The flag destructor (`10064db0`) installs its
vtable and calls the item base destructor under an exception frame.
The source-level model helper with a null argument is inferred; no
model change survives compilation.

The [dropped flag handlers](../decomp/src/ShineEng/game_flags.cpp) for
Assault (`100069e0`) and CTF (`10007820`) clear both carrier powerups on
a successful drop. They schedule a return after 30 seconds, reduced to
one second if the carrier died from `MOD_TRIGGER_HURT`. In CTF, a teammate
touch restores the base flag; an opponent takes the powerup. Both paths
mark the dropped entity for removal.

Despite its name, `StartCtfFlagReturnTimer` (`10005dd0`) runs on the
Assault base flag. If the red flag is visible, the callback awards red
10 points and schedules another check 60 seconds later.

### Leaving intermission

`10051640` sets up the camera once and respawns active players there.
`10051470` counts connected, active clients. With no players it finishes
immediately. Otherwise:

- Single player finishes when any player is ready or more than ten
  seconds have elapsed since the first readiness check.
- Multiplayer builds a ready mask for slots 0–31 and writes its low
  16 bits to player stat 9. Players wait at least seven seconds. Once
  everyone is ready, intermission ends. If some players are ready and
  others are waiting, a ten-second countdown begins. Losing all ready
  votes cancels the countdown.

`10051290` clears readiness and sends reliable opcode 22 with an empty
string and a 16-bit value. With a task this is 16 for a nonzero result
and 32 otherwise. Without a task it sends 257 and queues `nextmap`.

## `ShineNative` Implementation

- [`src/engine/ctf.rs`](../src/engine/ctf.rs) — CTF flag state machine, scoring, and bot role assignment
- [`src/frontend/sdl3_window/session/`](../src/frontend/sdl3_window/session/) — active game session, mission limits, and match loop
- [`src/frontend/sdl3_window/rotation.rs`](../src/frontend/sdl3_window/rotation.rs) — map rotation
- [`src/frontend/map_view/sim/`](../src/frontend/map_view/sim/) — spawns, Domination control points, and combat scoring

## Open Questions & Gaps

- Trace the single-player briefing and `coment/fight.wav` transition.
- Verify Assault objective progression and team balancing.
- Check CTF flag models and overtime tie-breakers.
