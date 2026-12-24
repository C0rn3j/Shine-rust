# Domination in ShineEng.dll

Static analysis of the x86 baseline `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Addresses are virtual addresses at image base `0x10000000`. Start with the
`Domination` function tag in Ghidra. Names and types are reconstructed.

## Score clock

`TeamControlPointThink` (`10007910`) counts the linked entities at `101a3394`.
Every entry contributes to the total, including neutral points. Blue is team 1,
Red team 2. Each team has one absolute float deadline (`101a3398`, `101a339c`).
The following describes ordinary finite server times in seconds:

```text
if scoreLimitHit or timeLimitHit or list empty: return
count total, blueOwned, redOwned via CEntity::pTarget_obj
for team in [Blue, Red]:
    if deadline[team] < now and owned[team] > 0:
        if deadline[team] != 0:
            set team score cvar to its integer value + 1
            deadline[team] = 0
        deadline[team] = now + (total + total) / owned[team]
scheduledPoint.flNext_think_time = now + 0.1
```

`1006bb30` prepends each new point, cancels the previous head's think and
schedules the new head for five seconds later. `1004aba0` accepts positive
think times up to `now + 0.001`, clears the time, then calls slot 33
(`1006bc70`). That slot reads the callback from the head and passes the
scheduled entity. An early return from scoring therefore stops polling.
The scheduler's tolerance does not apply to the strict score comparison.

### Cases for parity tests

| State at a poll | Expected result |
|---|---|
| At 5 s, Blue owns 1 of 3, deadline zero | Arm for 11 s; no award. |
| Blue takes all three before 11 s | Keep 11 s. Equality still gives no award. |
| Next poll at 11.1 s with all three | Award one and arm for about 13.1 s. |
| Blue loses every point through 14 s | Preserve the expired 13.1 s deadline. |
| Blue regains one and the next poll is at 20 s | Award one and arm for 26 s. |
| Both teams are due and own points | Award one each before the separate match-limit check. |

ShineNative's `DominationClock` implements these cases, covered by
`domination_scoring_uses_total_over_owned_interval`. `step_domination`
uses the marker mesh bounds and standing actor bounds. For simultaneous
overlaps the local player takes priority, followed by roster order.

## Ownership and replication

- `1006ba60` registers `team_cpoint` (type `0x42`, spawn parameter `0x29a`).
  `1006bab0` sets team zero. Slot 32 (`1006bb30`) rejects points outside
  mode 5, sets trigger solidity and a white marker, increments `sv_DomPoints`
  and searches for a waypoint at the bounds center plus 30 along Z.
- In `1004d940`, both bot and human commands can reach `1004dcab` when
  `pm_type == 0` and movement type differs from 8. `10112590` queries
  overlapping triggers using absolute bounds and calls slot 31 with null
  contact arguments. Unique movement contacts also dispatch slot 31 (`1004d770`).
- `1006bc80` checks `0x29a` and player state, then copies the toucher's
  team. Blue and Red request AI event `0x25` and refresh their model and
  color even on repeated touches. Event allocation failure still permits
  capture. Only an owner change plays `teamplay/flagcapture.wav` at 0.8.
  Touch awards no points.
- `1006bd8d` finds the point's index starting at the newest spawn.
  With `s = (2 * index) & 31`, the new `sv_DomStat` is
  `(old & ~(3 << s)) | (team << s)` in 32-bit arithmetic. The signed
  result passes through float, so large masks can lose low bits. Index
  16 aliases index 0. Server scoring reads entity owners directly.
- Score cvars are at `101738b8` and `101738e0`; ownership and count at
  `10173908` and `10173930`. Initial and modified cvar strings are built at
  `10053cdb` and `100552d6`. See `1001ecc0` for client application and
  `10023e20` for local-team-dependent HUD ordering.

## Rules and match end

The server menu maps choices 8/9 to filter 4 (`1002ef0b`), which requires
`team_cpoint` (`1002d9e0`). `1004f040` matches the full name `Domination`
case-insensitively and resets both team scores at `1004f17a`.
`ResetDominationControlPoints` (`10007ad0`) clears the list, both deadlines,
`sv_DomStat` and `sv_DomPoints`. The indexed task path calls it at `1004f540`;
named task selection (`1004f470`) only selects a task.

Modes 3, 5 and 6 load `CTFRules.scr` (`1004f560`). `1004f310` applies
Arcade/Tactical mode variables before profile overrides. `SingleRules.scr`
also selects Domination for Mission14 (`rng`) and Mission17 (`tmm_dom`).
ShineNative resolves each task's `Profile` to the corresponding `Vars`
in `SingleRules.scr`. Both shipped profiles set `TimeLimit = 20` (minutes)
and `PointsOfVictory = 100`. An explicit zero disables that limit. The
Domination HUD and scoreboard header show the remaining time when timed.
Console loads of these maps inherit the profile without mission unlocks.
The native point announcement uses `BlueHit`/`RedHit` because the shipped
`BlueCaptureHit`/`RedCaptureHit` messages refer to flags.

`100516a0` uses the selected task's type when present. Modes 5/6 share
lead announcements and a signed `PointsOfVictory` check (`100528c1`,
default 100, zero disables). Blue `>=` wins first, then Red (`10052975`).
Otherwise a nonzero `TimeLimit` expires at elapsed seconds `>= minutes * 60`.
A time-limit draw yields zero. On a point win, the result records whether
the first active client's team matches the winner (`100519dd`, `10052962`,
`10052a09`). `100513a0` queues the announcement. Intermission follows
after one second. `10051290` sends task result flags `0x10` for success
or `0x20` for zero; without a task it sends `0x101` and queues `nextmap`.

## Bot and radio entry points

`100978b0` manages the main objective. `10098000` handles election and
role messages. The commander (`100983e0`) issues role assignments via
event `0x13`, subtype `0x20`. Role indices 0–4 are free walker, points
defender, owner defender, other attacker and attack enemy points.
`10024ff0` uses the four radio rows at `1016f988`: defend point (11),
free hunt (12), attack points (13) and cover me (14).

The complete AI event payload size, some soldier state fields and factory
argument meanings remain uncertain. Simultaneous touches, frame timing
and HUD behavior on large point sets have not been tested in the original game.
