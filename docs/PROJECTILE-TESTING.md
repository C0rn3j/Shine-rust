# Projectile comparison

See the [testing handoff](PROJECTILE-HANDOFF.md) for the full regression
command, expected results and the separate autonomous AI checks.

Run from `shine-rust/` with the selected `../Bin/ShineEng.dll`, extracted
`../NMG/HTT/Data`, MinGW and Wine. Choose a new output directory for each run.

```sh
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative
python3 scripts/compare-projectiles.py --rates 10,20,30,60,120,240 \
    --repeat 2 --plots --out /tmp/physics-original
```

The runner stages the replacement launcher and selected DLLs in a disposable
directory, links the data assets, isolates Cache, Save and the Wine prefix,
and runs a dedicated Deathmatch server without a display. Repeated original
captures must agree before the runner compares the native simulation.
`--repeat 1` skips the repeatability check. `--native` and `--exe` select
alternate builds.

To recheck a native build against a saved capture without Wine:

```sh
python3 scripts/compare-projectiles.py --reference tests/projectiles/reference \
    --rates 10,20,30,60,120,240 --out /tmp/physics-recheck
```

The map, scenario file, engine SHA-256 and duration must match. Select rates
present in the capture. `identity.json` records these inputs; `run.json`
records the executable hashes, rates and tolerances for the run.
The checked-in compressed CSVs contain 6,510 original samples. Each matched
three additional captures byte for byte. An uncompressed run directory such
as `/tmp/physics-original` works as a reference too.

## Scenarios and results

`--scenarios tests/projectiles/enter.txt --map enter --seconds 4` selects the
default suite. Each line is `id kind x y z vx vy vz` in Z-up world coordinates
and units per second. Use a unique positive integer ID and `grenade`, `rocket`,
`blaster` or `sonic`. The suite covers vertical drops, horizontal flight,
oblique impacts and the ramp near `(430, -360)`. The coordinates are map-specific.

Each `og-HZ.csv` and `native-HZ.csv` contains headerless
`id,tick,dt,event,x,y,z,vx,vy,vz` samples. The original adds `server_time`.
Tick zero records the initial state. The runner passes only each shot's
launch time to the native clock via `launch-HZ.txt`. All later samples are
computed independently. This matters because the server accumulates time in
single precision, and the grenade fuse checks a strict deadline.
Ticks count movement dispatches: `EntityRunMovementByType` (0x1005b3a0)
can split a frame at the next scheduled think. `explode` in the OG capture
means the engine marked the projectile for removal; it cannot distinguish
sky removal or silent expiry from detonation.
`report.json` gives the first differing pair, sample counts and maximum
Euclidean errors over aligned samples. A missing sample appears as `null`.
`--plots` adds per-shot SVGs with XY and XZ projections and error over time.
The default absolute tolerances are `--position 0.01` world units and
`--velocity 0.01` units per second. Event and tick must match exactly.
Any discrepancy or invalid run exits nonzero. Run
`python3 scripts/test-compare-projectiles.py` to test the comparison logic.

## Weapon, actor and moving brush tests

```sh
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/fire.txt \
    --reference tests/projectiles/fire-reference --out /tmp/physics-fire
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/targets.txt \
    --reference tests/projectiles/targets-reference --out /tmp/physics-targets
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/sonic.txt \
    --reference tests/projectiles/sonic-reference --out /tmp/physics-sonic
python3 scripts/compare-projectiles.py --churn --scenarios tests/projectiles/churn.txt \
    --rates 20,30,60,72,120,125,144 \
    --reference tests/projectiles/churn-reference --out /tmp/physics-churn
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/moving.txt \
    --reference tests/projectiles/moving-reference --out /tmp/physics-moving
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/landing.txt \
    --rates 10,20,30,40,60,100,120 \
    --reference tests/projectiles/landing-reference --out /tmp/physics-landing
python3 scripts/compare-projectiles.py --map Refinery --scenarios tests/projectiles/refinery.txt \
    --reference tests/projectiles/refinery-reference --out /tmp/physics-crane
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/rotating.txt \
    --rates 10,20,30,40,60,100,120 \
    --reference tests/projectiles/rotating-reference --out /tmp/physics-mirror
python3 scripts/compare-projectiles.py --map Refinery --scenarios tests/projectiles/waypoints.txt \
    --rates 10,20,30,40,60,100,120 \
    --reference tests/projectiles/waypoints-reference --out /tmp/physics-waypoints
python3 scripts/compare-projectiles.py --map Refinery --scenarios tests/projectiles/cycles.txt \
    --rates 10,20,30,40,60,100,120 \
    --reference tests/projectiles/cycles-reference --out /tmp/physics-cycles
```

Omit `--reference` to capture again. `id fire kind x y z yaw pitch [tx ty tz]`
uses standing feet positions, yaw in degrees from +X toward +Y and positive
pitch upward. The server calls the weapon firing callback on a controlled
bot. Native uses the player launch path. Both compute the muzzle and velocity
independently. The server waits for Sonic wind to expire between shots.

At 20, 60 and 120 Hz all 36 launches and trajectories matched, as did
18 target tests and six Refinery crane impacts. Target `.hits.csv` rows are
`id,tick,health,armor,vx,vy,vz`. The stationary target starts with 500 health
and zero armor. Direct rocket, HyperBlaster and grenade impacts left 411,
484 and 391 health. Three lateral rocket offsets left 418, 439 and 500.
The comparator checks health and armor exactly and velocity within tolerance
through removal.

### Rotating and translating brushes

`rotating.txt` fires across Enter's rotating mirror from three directions.
`waypoints.txt` runs sequentially on Refinery. The crane descends, waits at
the lower corner, then returns. Preserve shot order: each launch inherits the
level clock. At 20 Hz the return-leg grenade (shot 9) rebounds at Z=105.98846
with vertical velocity -329.34338. At 120 Hz shot 2 also exercises the
descending train pushing into a grenade before its next sweep.

The original crane reached Z=25 exactly at 10 Hz. At 20 Hz the integrated
origin was 25.000172, causing `StepMoverTowardTarget` to schedule one more
0.1 s correction before the five-second wait. The difference shifts the
return leg by four units. The mirror and first turnaround suites passed
all 91 comparisons over 7,618 dispatch samples. Maximum position
and velocity errors were 0.007533 and 0.006777 respectively.

`cycles.txt` fires 24 consecutive grenades through the third ascent.
Two dedicated-server captures agreed byte for byte at each rate. All 168
comparisons passed over 21,972 samples (maximum position error 0.005083,
velocity error 0.005880). The crane uses absolute single-precision deadlines.
When a wait ends inside a frame, the remaining time advances the next leg.
The small correction velocity at a corner contributes to grenade rebound.
At 120 Hz, shot 24 bounces on dispatch 46 at Z=211.97269 with Vz=-271.2639.

Live play and the tester call `step_brush_frame` before projectile movement.
Enter's mirror has rotated for 0.3 seconds at server time 1.1. Rendering and
collision use the same simulation pose between steps. The continuous-frame
Rust test varies wall time independently and checks the 20 Hz mirror rebound
and 120 Hz crane rebound without resetting lift state or warming from a shot
timestamp. This tests brush transforms and physics without opening a window.

`report.json` lists each side's contacts with the dispatch tick, elapsed
seconds, position and outgoing velocity. Time is summed over dispatches,
including split frames. It identifies the end of the contact dispatch,
not the fractional time inside it.

### Post-impact movement

Append a command count (1–2000) after `vx vy vz armor` for a non-Sonic
target. The actor drifts until explosion, then receives one neutral movement
command per frame. The dedicated server calls `ServerProcessClientMoveCommand`
and preserves movement flags and timer between commands. Native uses the
shared player/bot movement solver. Each side resolves terrain independently.

`landing.txt` covers grounded rocket knockback, an armored fall, a blaster
impact, diagonal splash and a wall collision. Each shot runs 60 follow-up
commands. Two original runs agreed at each of seven rates. Across 2,345
target samples (2,100 after explosion), maximum position error was 0.001890
units and maximum velocity error was 0.004360 units/s. The suite uses
standing actors on Enter with no directional input or AI decisions.

### Moving and armored actors

Append `vx vy vz armor` after the target feet coordinates to enable free drift.
Each harness advances the target by its own velocity times elapsed simulation
time before each projectile dispatch and subsequent Sonic think. Both retain
health, armor, velocity and the grounded flag after each callback. Target rows
add `x,y,z,grounded` after velocity and before any Sonic metadata.
The target starts grounded. Only the impact handlers can change that flag;
this isolates cumulative impulses from gravity, terrain, friction and AI.
Positions can therefore pass through walls or leave the map. This suite does
not verify full character locomotion or landing after a blast.

Eight Arcade cases passed at 20, 30, 60, 72, 120, 125 and 144 Hz. Among
1,406 target samples, armor and grounded state agreed exactly. The largest
position and velocity errors were under 0.00054 and 0.00033 respectively.
The fixtures include the last point of armor, a moving grenade contact,
and Sonic pulses with armor both depleted and retained. The server applies
Arcade absorption whenever armor is positive, clamps the remaining balance,
and truncates each Sonic pulse before calculating armor consumption.

### Delayed Sonic effects

The Sonic suite keeps sampling until `VolumeBuhhAdvanceEffectStages` removes
the cloud. The original impact target row appends projectile and volume slot
numbers. These are assertions only. The launch clock contains IDs and times.
Before firing, the server records the ordered free indices and release times
through the second eligible entry in `og-HZ.slots.txt`. Native allocates the
projectile at launch and the volume at impact, using `ServerAllocateObjectIndex`
(`10056920`): swap the first entry freed before `max(1, now - 2)` with the
head, then consume the head. An entry can become eligible during flight.
The comparator checks both IDs in `report.json` against the original.
A lower volume slot has already run this frame. Its first dispatch waits
until the next frame, retaining the original deadline. A split can leave
only a rounding residual before the deadline. Each subsequent target row appends think time and
effective frame delta in seconds. In `sonic.txt` both simulations reset the target to a
stationary grounded pose before each think, preserving health. This measures
individual impulses, not the subsequent motion of an airborne actor.

The native game uses integer health and carries fractional damage between
pulses. The tester subtracts that pending damage from health for comparison
with server floats (tolerance 0.001 HP). Think times must agree within
0.00001 s and frame deltas within 0.000001 s. The three Enter cases passed
at 20, 30, 60, 72, 120, 125 and 144 Hz, covering 688 post-impact samples.
The stationary and moving fixtures cover all seven rates. Across both suites,
28 immediate and 14 deferred allocations matched in two repeated server runs.
The map owns the live pool. Dropped weapons allocate on creation and release
on collection or expiry. Projectiles and clouds release at frame end. Static
pickups keep their existing respawn behavior.

### Sonic allocation with unrelated entities

`--churn` runs each shot in a fresh dedicated process to isolate prior blasts,
door triggers and background spawns. After three seconds the server rebuilds
the ordered free list (`10058ea0`), creates three generic indexed objects
(`1005ad30`) and destroys the first (`1005ad50`). Native starts an independent
ordered pool, drops three weapons and expires the first via pickup processing.
Only launch times are passed to native. No free-list snapshots are used.

The original target row at impact records projectile, cloud and released
indices. The static map occupies different indices, so the comparator checks
both offsets from the released index, including exact reuse:

| Delay before firing | Projectile offset | Cloud offset | First update |
|---|---:|---:|---|
| 0.50 s | 3 | 4 | Immediate |
| 1.85 s | 3 | 0 | Deferred |
| 2.20 s | 0 | 3 | Immediate |

Two captures agreed byte for byte at each rate. All 21 comparisons passed
across 1,249 target rows. This covers controlled churn. In an exploratory
continuous 60 Hz run an additional temporary server object at (864,703,-256)
occupied index 51 and shifted the next projectile to 52. The cloud still
reused index 48.

### Continuous Sonic churn

```sh
python3 scripts/compare-projectiles.py --churn --continuous \
    --scenarios tests/projectiles/churn.txt --rates 20,30,60,72,120,125,144 \
    --reference tests/projectiles/continuous-reference --out /tmp/physics-continuous
```

Each rate runs three shots in one server process. Both sides reorder free
indices before each group of drops, preserving cooldowns. The actor input
file contains only server time and callback source (1: player reset, 2:
death, 3: corpse). It supplies no index, lifetime or free-list snapshot.
The live pool reserves a temporary entity for gib events independently
of sound and blood settings. Expiry occurs on the first frame past 300 ms;
the normal two-second reuse cooldown starts then.

The object at (864,703,-256) was event 47, parameter 0, emitted by
`CommitPlayerEntityRespawnState` via `SpawnPlayerGibVoiceEvent` at
11.483331 s. At 60 Hz the second shot's projectile/cloud offsets are
4/0. At 72 Hz the same callback occurs before the rebuild, at 9.933367 s,
and offsets are 3/0. Two captures per rate agreed byte for byte. All 21
comparisons passed over 1,250 target rows. This tests scheduling given
actor callbacks; it does not predict when autonomous bots cause them.

### Post-impact steering and actor-triggered events

```sh
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/steering.txt \
    --rates 10,20,30,40,60,100,120 \
    --reference tests/projectiles/steering-reference --out /tmp/physics-steering
```

An optional integer after the follow-frame count selects a command policy.
`1` and `-1` hold forward and backward at full input. `2` and `3` steer
toward X=128 and X=96 respectively, using each engine's own position each
frame. Mode 3 creates one temporary event on the first crossing of X=96.
Its post-impact target rows append `0` before creation, `1` while the
event exists, and `2` after removal. The original checks the entity table;
native advances its own allocator. No event timestamps are imported.
These are deterministic test controllers, independent of production bot AI.

At 60 Hz the event appears at tick 15 and disappears at tick 33. At the
wall, the blaster target retains 320 units/s horizontal velocity on tick
23 while its position is constrained. `PlayerCategorizeGroundTrace` sets a
250 ms landing timer when prior vertical velocity was below -200 units/s.
Two captures per rate agreed byte for byte; 28 comparisons passed across
1,832 target samples, including event creation and removal at all seven rates.

### Production bot trials

Each case starts a fresh server. Mode 4 keeps the LR300 target's original
think deadline and releases its pose at impact. Native runs the production
bot loop with the shooter's launch position as the opponent. Mode 5 starts
at 30 HP and observes the temporary gib entity generated by damage. Its
follow rows use the same event phases as mode 3. Neither mode reads a
free-list snapshot or actor callback file. The first rocket follow sample
is the end of the impact frame, before the next bot movement command.

```sh
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/bot-gib.txt \
    --rates 20,30,40,60,72,100,120 \
    --reference tests/projectiles/bot-gib-reference --out /tmp/physics-bot-gib
```

All seven lethal rocket trials match through event removal. The original
continues moving the dead bot after its model disappears. Ground friction
(`10121710`) subtracts 20 units/s per dead movement command. At 72 Hz the
1.2 s bot think splits a command, applying friction twice. At 60 Hz the
event is present on tick 6 and gone on tick 25.

These two diagnostic suites currently return failure for surviving bots:

```sh
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/bot-rocket.txt \
    --rates 20,60,120 --reference tests/projectiles/bot-rocket-reference --out /tmp/physics-bot-rocket
python3 scripts/compare-projectiles.py --scenarios tests/projectiles/bot-sonic.txt \
    --rates 20,60,120 --reference tests/projectiles/bot-sonic-reference --out /tmp/physics-bot-sonic
```

Each original capture was repeated byte for byte. All six projectile tracks
match, including contacts. `report.json` checks `cloud_schedule` over all
33 thinks per rate independently of the first movement difference. The
cloud uses the slot immediately after the projectile in both engines.
At 60 Hz native adds lateral acceleration on rocket tick 7 while the
original retains the horizontal impulse. On Sonic tick 21 the original
target is near the (-160,64,32) spawn; native is near (72,-233,4).
Native starts the bot simulation at impact without the server's earlier AI
history, and does not simulate the shooter as a second autonomous bot.

### Isolating movement from bot decisions

Add `--bot-inputs` to the surviving rocket or Sonic commands above and use a
fresh output directory. This diagnostic replays the target spawn, command
times, axes, yaw and arrival-braking counts from `og-<rate>.bot-moves.txt`.
The original records both actors, including before/after positions, fallback
origin and velocity for inspection. Only the selected inputs go into
`launch-<rate>.commands`. Autonomous runs ignore this file.

The spawn calculation assumes two 100 ms free-fall commands on Enter. For
the pinned Sonic target the original repeatedly falls back to the saved
origin during movement; there is only one spawn. At 60 Hz the first pinned
command starts at (80, -224, 4) and ends at (-160, 64, 21.866488).
Arrival braking (`100dcaa0`) reduces 3D speed by up to 120 before movement.
The diagnostic reproduces the effect when requested by the capture; native
navigation still needs to predict those requests independently.

At 0.01 tolerance all six input replays pass. These diagnostics are counted
separately from autonomous results. At 20 Hz, Sonic damage starts a 50 ms
movement timer even without a directional kick. At sample 20 the first wall
slide retains the incoming horizontal velocity because the command leaves
about 48 ns on that timer. At 120 Hz, sample 57 depends on vertical rebound
after ground friction stops horizontal drift. Native preserves this response
within the 0.25-unit ground probe; the cutoff is an approximation to keep
stationary falls from rebounding indefinitely.

Fresh production captures also write `og-<rate>.controls.txt`: entity,
command time, control bits masked by `0x12200` (hex), airborne bit, path
cursor and count, command axes, pre-command position, then `none` or the
main objective name, movement mode and item, enemy or objective position. This file is
diagnostic only. The first nonzero masked controls for the rocket target
occur at 1.8, 1.5 and 1.4 seconds at 20, 60 and 120 Hz, with path counts
3, 21 and 0 respectively. At 120 Hz the bot brakes with neutral axes.
Sonic has 21 path entries at 1.4 seconds at all three rates.

## What the comparison caught

The original native motion failed 48 of the 84 standard comparisons. The
five grenade and three rocket shots diverged at every tested rate. For
example, at 20 Hz the first grenade fell from Z=100 to 98 in one step;
the original reached 99. The horizontal rocket stopped at X=103 in native
and X=123.9875 in the original.

After correction, all 84 standard comparisons and 56 additional comparisons
at 72, 125, 144 and 165 Hz passed. Across 13,455 samples the maximum position
error was below 0.00044 units and the maximum velocity error was below
0.00052 units/s. The additional rates require a live capture:

```sh
python3 scripts/compare-projectiles.py --rates 72,125,144,165 \
    --out /tmp/physics-extra
```

An initial Wine process reported a stack overflow during a concurrent run.
Serial reruns completed, including the repeatability check. If a capture
fails, inspect `og-HZ.log` and any `og-HZ.partial.csv` in the output directory.

- `ClientEvaluateTrajectory` (0x1000d8b0) evaluates a ballistic arc from its
  launch or last bounce. `EntityMoveTrajectoryWithCollision` (0x1004bb30)
  reflects velocity evaluated at the fractional hit time, then starts the
  next arc at the end of the dispatch.
- `GrenadeFuseThink` (0x1005ec70) reschedules at 0.1 s intervals. It checks
  for time strictly beyond the delay. The original 20 Hz shots lasted
  between 2.2 and 2.3 seconds. Settling skips that dispatch's think.
- Rockets sweep a box with four-unit half-extents in the shipped DM profile.
  `EntityTraceMoveAndDispatchTouches` (0x1004ad70) uses the trace endpoint
  even on a start-solid touch.
- `TraceBspNodeRecursive` (0x1012a5e0) uses hull extents at BSP partitions.
  At 60 Hz the first grenade still clears the floor at dispatch 109
  (Z=8.003658); entering a leaf early caused a premature bounce.

For controlled velocity scenarios alone the launcher uses a botless server,
using worldspawn as owner and restoring the requested position and velocity
after weapon initialization. Later shots inherit the running server's clock
and any map changes. Use separate runs for scenarios that modify the map.
The native trace resets lift state for each shot and advances it to launch time.
Compare the same rules and initial geometry when adding scenarios.
