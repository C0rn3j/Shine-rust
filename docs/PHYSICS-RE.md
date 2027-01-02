# Server trace result follow-up

`ServerTraceResult` (formerly `ServerTraceResultPartial`) is a 0x3c-byte
observed result layout. In
`ServerTraceBoxAgainstTransformedObject` (`10059530`), the three words are
rotated when a transformed trace hits; `ClientReflectObjectTrajectoryOnCollision`
(`1000dad0`) uses the corresponding trace words in a reflection dot product.
`ServerTraceBoxWorldAndObjects` (`10059a80`) copies 15 words, supporting the
0x3c-byte extent of this trace result.

`WorldClipBoxTraceToBrush` (`10129c00`) copies five words from a collision plane to +0x18, writes
the selected brush-side surface pointer at +0x2c and brush contents at +0x30.
The first two words behave as all-solid and start-solid flags: the routine
sets start-solid when the start is inside a brush, and additionally sets
all-solid if the end is inside. `ServerClipBoxTraceToAreaObjects`
(`10059840`) sets +0x34 to -1 or -2 on respective object paths and writes the
hit object at +0x38. The +0x34 meaning and two plane bytes were initially
unresolved; see the renderer follow-up below.

Further checks: `EntityDispatchCollisionTouchCallbacks` (`1004ac00`) forwards
the plane at +0x18 and the pointer at +0x2c to both objects' touch callbacks,
supporting the surface-pointer interpretation, but does not establish its
concrete type. `WorldInitializeBoxHull` (`10128400`) initializes plane axis
and sign fields at +0x10 and +0x11 but does not independently classify the
two trailing bytes. The special +0x34 path invokes an indirect virtual method
in `ServerClipBoxTraceToAreaObjects`.

## Mover integration and rotation (static analysis)

[Mover physics](../decomp/src/ShineEng/mover_physics.cpp) saves both
velocities before applying force and torque (`100680b0`). With speed limiting
enabled, linear acceleration scales by `4 * (maxSpeed - speed) / maxSpeed`
above three quarters of the limit. Torque is unaffected. Linear and angular
damping each select one of five modes: constant friction, time-dependent
scaling, direct multiplication, or either scaling mode followed by friction.
Friction clamps at zero when a component would change sign.

The sphere sweep (`10068570`) stops at the first zero radius. The indexed
variant (`10068880`) accepts indices 0 through 64 inclusive. Both project the
center twice using the same base angles, advance the rotation around the
normalized axis and add the translation only to the end position.

## Area queries and movement (static analysis)

The [shared movement trace](../decomp/src/ShineEng/player_snapshot.cpp)
(`1011e840`) interprets the ignored object number according to the active
move context. Client prediction looks it up in the client object array and
calls `100122d0`; the server indexes its entity array and calls `10059a80`.
Both paths return the same 60-byte trace by value. `1011e730` registers
25 movement, injury and VirtuSphere cvars once per movement context.

The [server area tree](../decomp/src/ShineEng/server_trace.cpp) at `10059060`
splits the longer horizontal axis at its midpoint, choosing Y on ties.
It stops at depth four, giving 31 nodes with separate trigger and solid
lists. A sphere sweep uses a `0xe8`-byte local workspace; the shared box
workspace adds a player-move flag at `+0xe8`.

For identical endpoints, the [world sweep](../decomp/src/ShineEng/world_trace.cpp)
at `1012a9b0` expands the test bounds by `0.31` on every side, collects up
to 1,024 leaves and stops testing on an all-solid result. Moving sweeps
use recursive BSP traversal. The [push-and-rotate step](../decomp/src/ShineEng/server_movement.cpp)
at `1004c5e0` rounds displacement components to eighths, with halfway
values rounded away from zero, before checking for collision spheres.

## Surface and contents follow-up

The trace's +0x2c pointer now uses `ShineCollisionSurfacePartial` in Ghidra.
`WorldClipBoxTraceToBrush` (`10129c00`) tests surface flags at +0x24, and when bit
`0x00800000` is set follows a pointer at +0x2c through further resource data
while evaluating a possible hit. `EntityMoveTrajectoryWithCollision`
(`1004bb30`) tests surface flag `0x4` and marks its moving object for removal.
The names and overall surface size are not established; the type's 0x30 bytes
represent only the minimum extent seen here. The trace's +0x30 value is copied
from the hit brush's contents mask, which is tested against the trace mask
before the clipping routine is called.

### Texture-dependent brush hits across builds

For `0x00800000` surfaces and a trace radius below 10, the
[Gold brush routine](../decomp/src/ShineEng/world_trace_brush.cpp)
can sample a material's alpha buffer. It projects the entry point onto the
texture axes, wraps normalized coordinates with `u - floor(u)`, and sums
bytes in an inclusive square of integer radius `r`. The inner loop accepts
early above 120; after scanning, only sums below 120 pass through. Exactly
120 therefore counts as a hit. These are static observations.

| DLL (PE timestamp date) | Early / final comparisons (VA) | Upper edge correction |
|---|---|---|
| `Shine-DLLs/2000-07-10/ShineEng.dll` | `100dcddf` / `100dcdfe` | extent minus coordinate (`100dcda5`, `100dcdc5`) |
| `NMG-archive/Trial-LT/Bin/ShineEng.dll` (2000-10-19) | `100f3231` / `100f3254` | extent minus coordinate (`100f31f7`, `100f3217`) |
| `Bin/ShineEng.dll` (2001-11-16) | `1012a10b` / `1012a12e` | coordinate minus extent (`1012a0cd`, `1012a0f3`) |

Two precedents illustrate different parts of the technique. Descent's
[weapon physics](https://github.com/videogamepreservation/descent/blob/master/MAIN/PHYSICS.C#L736)
uses [one palette index at the impact point](https://github.com/videogamepreservation/descent/blob/master/MAIN/FVI.C#L1430).
Quake III's [offline light tracer](https://github.com/id-Software/Quake-III-Arena/blob/master/q3map/light_trace.c#L446)
uses the same dot-plus-offset and fractional wrapping pattern for normalized
UVs, then tests one alpha byte against 128. Neither establishes the origin
of Shine's neighborhood scan. The July 2000 build already has the cutoff
(`100dcbe8`, float at `101020f4`) and both comparisons against 120.

## Renderer follow-up: model hit and plane direction

The renderer supplying the model objects is loaded by
`LoadAndInitializeRenderDriver` (`1013ba10`). In `Bin/RendOGL.dll`
(SHA-256 `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`,
preferred image base `20000000`), the type-4 model constructor at `200135c0`
installs vtable `2008fbe0`. Its +0x34 slot points to `2001bcf0`, the virtual
slot used by `ServerClipBoxTraceToAreaObjects`. The renderer loops over model
entries through +0x14c/+0x150, tests their collision shapes and records the
nearest hit's loop index in trace +0x34 at `2001c1b6`; on failure it writes
-1 at `2001c303`. The engine also uses -1 and -2 in other branches. The field
is therefore `model_collision_part_index`; whether every entry corresponds
directly to a source bone or hitbox is not established.

The renderer's BSP plane loader (`2000ffb0`) reads `SPlanes` in 0x14-byte
records, zeroes the destination array, loads normal, distance and axis type,
computes sign bits and stores a direction-table index at +0x12
(`20010120`). Helper `20001a20` selects the maximum dot product against 162
three-float directions starting at `2009c0dc`. Consequently the trace's
embedded plane contains a **normal direction index**, not two padding bytes.
Plane +0x13 is not otherwise written by this loader and is modeled as a likely
reserved byte; its original declaration and other producers are unverified.
This closes the observed trace representation, not the complete surface-object
layout or every semantic detail of the model index.

## Player movement and gravity (static analysis)

The selected `Bin/ShineEng.dll` has SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
The original executable has not been run as an oracle for these findings.

* [Player movement](../decomp/src/ShineEng/player_move.cpp) at `10122960`
  ignores commands older than the current simulation time. It limits catch-up
  to one second and divides the interval into steps of at most 66 ms.
  `ExecutePlayerMoveStep` then clamps the integration delta to 1–200 ms
  and advances `commandTime` to the step timestamp.
  Its attack render flag (`0x8000`) checks `ammo[stats[Stat::Weapon]]`
  directly. For example, the shotgun has [weapon index 2](../decomp/src/ShineEng/item_defs.cpp),
  so the flag checks cells (slot 2), while the [weapon callback](../decomp/src/ShineEng/weapon_callbacks.cpp)
  checks shells (slot 0) through the weapon's `ammoType`.
* `ServerSpawnMap` (`10055f00`) resets `sv_gravity` to 800 before loading
  entities. The playable maps' `SObjects` worldspawn specifies 170 for
  `leonova.slv` and 800 for `enter.SLV`.
* The [gravity trigger](../decomp/src/ShineEng/map_effects.cpp) has a `gravity`
  field, defaulting to 400 when zero (`1014bb10`). Its touch callback
  (`1014bb70`) skips movement types 0, 1, 2, 7, 9 and 11–14, sets flag
  `0x02000000`, and adds `(sv_gravity - trigger_gravity)` times
  the server frame duration to the touched object's vertical velocity.
  `ServerProcessClientMoveCommand` (`1004d940`) copies that velocity to and
  from player state and dispatches trigger touches after movement. Its toggle
  callback at `1014bbd0` toggles the `run` state; the constructor defaults it
  to 1 (`1014b9d0`), and the field descriptor at `1019adec` names `run` at
  offset `0x7a4`. Exact tick ordering and entity filtering still
  require runtime verification.
* `PlayerAccelerateAirVelocity` (`10123a90`) limits wish speed by
  `pl_maxairspeed`, subtracts velocity projected onto the wish direction, and
  adds at most `pl_AirAccelerate * frame_time * wish_speed` along it. This
  caps the directional component, not total horizontal speed.
* `PlayerApplyMovementFriction` (`1011f9f0`) separates ground-normal and
  tangent velocity, applying speed-dependent friction to the tangent while
  preserving the normal component. It uses `pl_StopSpeed` at low tangent
  speed and also accounts for water, flight and surface flags.
* `PlayerTryGroundJump` (`101204d0`) adds `pl_jump_speed` to vertical velocity
  and latches the jump until the input is released. The default is 300.
* `PlayerSlideMoveWithGravity` (`1011eb00`) integrates airborne displacement
  using average vertical velocity and clips against multiple collision planes.
  The [movement code](../decomp/src/ShineEng/player_move.cpp) allows six
  trace attempts per pass and keeps up to five clipping planes. On the first
  all-solid result it tries stepping up and restarts the pass. A second
  all-solid result clears vertical velocity and returns 1.
  `PushPlayerStateEvent` (`1011f8e0`) stores the event and parameter at
  `eventSequence & 1` before incrementing the sequence.
  `PlayerCategorizeGroundTrace` (`10121e00`) uses a short downward trace and
  considers a surface walkable at normal Z >= 0.7.
  The ground movement path (`10121200`) clips velocity into the ground plane,
  then normalizes it back to its pre-clip speed before step-slide.
* `PlayerStepSlideMove` (`1011f300`, inferred name) tries the slide first. If
  blocked, it checks below the starting point and tests a position 18 units
  above it, retries from there, and traces down. If the down-trace is all-solid,
  it can retry at the midpoint or restore the original slide position. The
  raised test is a stationary trace, not an upward sweep; this is not the
  axis-separated native step.
* `WorldClipBoxTraceToBrush` (`10129c00`) clips against convex brush planes
  with a 0.0125 interval tolerance; it also applies surface-specific rules
  not modeled by the native preview.

The `ShineNative` preview reads initial worldspawn gravity and movement
variables, uses dry-ground tangent friction, directional air acceleration and
held-space repeat jumping (a deliberate native usability choice, not a claim
of original input parity). Live collision now uses the candidate swept multi-plane slide and
step path, with a sampled axis-separated fallback when traces fail or the
final ground probe is all-solid.
The sampled fallback's approximate step-up samples the vertical ascent before moving across
and down, preventing teleportation through obstructions encountered at those
sample positions. Two-unit vertical sampling can still miss thinner geometry;
this is a native robustness fix, not a reconstruction of the original step.
Standalone swept world-brush and approximate patch traces are combined with
translated lifts and conservative rotated-brush bounds in `trace_player_box`,
which is now used by live movement. Exact patch facet
bevels, exact rotating-box traces, dynamic cvars, water,
ladders and full input processing remain incomplete. The unit tests verify
individual preview paths and shipped map data, not original runtime parity.
`slide_move_candidate` implements a trace-callback-based multi-plane candidate
with gravity and synthetic wall/corner tests. It does not implement the
original stuck recovery or collision callbacks, and has not been compared
against the original runtime.
`step_slide_candidate` adds the slide-first step retry, tested with scripted
traces and simple swept convex brushes. Live movement inherits the slide and
trace limitations.
Walkable-ground velocity now receives the speed-preserving slope projection
before the native sweep. Dry-ground friction uses a short trace for its slope
normal, falling back to flat ground on a failed or unsuitable trace.
Ground-relative wish direction, water and surface friction and
the original ground-state transitions remain incomplete.
Gravity triggers now apply the recovered additive velocity correction after
the native movement step, using initial world gravity and AABB overlap. This
is a preview: it honors initial `run` and toggles on entry into a targeting
`trigger_multiple`, using submodel bounds rather than exact volumes. Other
activation sources, trigger timing and dynamic cvars remain incomplete; it has
not been compared against the original runtime.

## Damage and knockback

[`ApplyEntityDamageAndKnockback`](../decomp/src/ShineEng/player_frame.cpp)
(`101131e0`) handles knockback before damage absorption. It passes the
integer part of the damage to power armor, subtracts the saved amount,
then passes the integer part of the remainder to regular armor with the
hit location. The fractional part survives both subtractions. The call
to regular armor at `101135f6` still uses an external address binding.

## Player versus player box traces

Static inspection of the selected engine shows `ServerTraceBoxWorldAndObjects`
(`10059a80`) traces the world first, then `ServerClipBoxTraceToAreaObjects`
(`10059840`) tests eligible solid objects, excluding the moving object and
owner relationships. `ServerObjectGetCollisionModel` (`100594d0`) constructs a
six-plane box hull from non-BSP object bounds; `WorldClipBoxTraceToBrush`
applies the 0.0125 entry tolerance. Player movement uses the `0x2010103`
mask. These are static observations, not an original runtime comparison.

The native preview now includes living bots in local-player sweeps and the
local player and other living bots in bot sweeps. Bot positions are updated
sequentially; no reciprocal impulse is applied. It reuses the native standing
box and its existing one-unit moving-box vertical inset. Dead-player solidity,
crouching, original entity filtering, collision touch callbacks, dynamic actor
updates and multiplayer networking are not established or fully implemented.
