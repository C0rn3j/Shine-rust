# World Entities, Triggers & Movers (`ShineEng.dll` & `ShineNative`)

See [SLV format](file-formats/SLV.md) for `SObjects` lump storage and
[PICKUP-RENDERING-RE.md](PICKUP-RENDERING-RE.md) for item/pickup rendering.

## Scope

- Entity spawn dispatch and `SObjects` key/value parsing (`target`, `targetname`, `spawnflags`, `angle`, `delay`, `wait`, `speed`, `dmg`, `lip`, `height`)
- **Brush movers:** `func_door`, `func_plat`, `func_rotating` (`InitializeRotatingBrushOnSpawn` `0x10071620`, `ToggleRotatingBrushMotion` `0x100717f0`), `func_button`, `func_breakable` (`CSMGMBreakableObjectDie` `0x1006c990`)
- **Mover physics & rider attachment:** `EntityMoveAttachedChildren` (`0x1004bee0`), swept pushing/crushing, and mover-before-actors / triggers-after-actors tick ordering
- **Triggers & volumes:** `trigger_multiple`, `trigger_once`, `trigger_hurt`, `teleport`, `trigger_push`, `trigger_jumppad`, `trigger_gravity`, ladders (`CONTENTS_LADDER`)
- **Spawns & pickups:** `info_player_*` spawn selection (`CheckSpawnPointOccupied` `0x10114600`, `RespawnClientEntity` `0x10117a80`), weapon/ammo/health/armor/powerup respawn timers
- **Ambient & visual entities:** `target_speaker` (`CSSoundEmitter`, see [SOUND-RE.md](SOUND-RE.md)), `client_effect`

## Original Engine (`ShineEng.dll`)

### Map fields and spawn callbacks

The [entity descriptors](../decomp/src/ShineEng/entity_descriptors.cpp)
separate map input (`10175788`) from saved state (`10175990`). The map
keys `angles`, `mangle` and `angle` share a destination; `angle` uses a
different conversion. The save table switches to the player state for
base 2 and lists `ps->origin` twice. In the mover table (`10179e88`),
`sound`, `runsound` and `noise` all select the same field. The floor and
real-lift arrays are identifiable by their keys and nearby class names;
direct use of those two arrays remains unconfirmed.

[Light and portal setup](../decomp/src/ShineEng/misc_spawn.cpp) uses two
registered callbacks. `Spawn_light` (`1011e1b0`) installs `light_use` for
styles 32 and above and broadcasts `|0|` or `|1|` according to spawn flag
bit 0. `SpawnMiscPortalEntity` (`1011e500`) schedules `portal_think` for
0.1 seconds later. `1011e430` checks the first matching destination's
classname, rounds its position to whole units and copies its angles.

### Ammo, armor and powerup pickups

The [ammo and armor spawn callbacks](../decomp/src/ShineEng/item_spawns.cpp)
(`10063920`, `10063e50`) stop motion, set movement type 8 and register
the pickup with the world and waypoint graph. Ammo precaches
`items/am_pickup.wav`, sets the upper Z bound to 16 and uses a 10-second
respawn delay. Its spawn parameter selects the count: 6 gives 10, 8 gives
6, 7 or 10 gives 5, and 5, 9 or 11 gives 50. Other values preserve the
existing count. Armor clears all three angles before the model lookup.

Powerups (`10062e40`) use the same motion and solidity setup as armor.
Parameters 31, 32 and 33 invoke the Fatality, Boomerang and Protector
initializers respectively. The waypoint query starts 30 units above
the center of the model bounds and passes a null parent.

### Creation and class metadata

The [factory registrations](../decomp/src/ShineEng/registration/) map names
and numeric pairs to the [server creators](../decomp/src/ShineEng/factories/entities.cpp).
The [class inventory](../progress/ShineEng-classes.csv) records their addresses
and parent nodes. The first 28 creators, starting with `player_start` at
`100484f0`, allocate the same 0x468-byte `CEntity` (`CSObject` in the
hierarchy). This includes `trigger_multiple`, `trigger_once`, `trigger_hurt`,
and `trigger_delay`. Other creators allocate derived types. All 101 server
creators check the field at +0x39c after construction. A nonzero value
causes deletion via virtual slot +0x50 and a null result. Otherwise the
creator stores the borrowed classname pointer, type and spawn parameter.
The [five AI creators](../decomp/src/ShineEng/factories/ideal_data.cpp)
use a different object layout and store the first argument at +0x68.

The [entity constructor](../decomp/src/ShineEng/entity.cpp) at `1005ba90`
starts the list, child and attachment links as circular heads. It leaves
both area links null until placement. Two bulk clears cover the 176-byte
snapshot and the 436-byte model state. The constructor also clears the
four damage, timer and bleeding entries individually.

`GetEntityOrganStateFlags` (`1005c320`) packs each damage entry into
three bits. Damage below 15 gives 0, from 15 to below 50 gives 1, and
50 or more gives 2. Bleeding above the critical threshold sets the third
bit independently. Auto-healing sets bit 14. `GetEntityJumpSpeed`
(`1005c410`) uses damage entry 2 to interpolate from the integer jump
speed to the configured minimum between the two leg-damage thresholds.
See the [state methods](../decomp/src/ShineEng/entity_state.cpp).

### Spawn dispatch, targets and removal

[Spawn dispatch](../decomp/src/ShineEng/entity_spawn.cpp) at `1005aee0`
checks the counted item definitions before the null-terminated spawn table.
Both searches ignore case and stop at the first match. `ServerDestroyIndexedObject`
(`1005ad50`) detaches links and clears both client pointers that alias the
player state before deleting it. Only indices above the reserved client
range go back on the free list.

[Target dispatch](../decomp/src/ShineEng/entity_targets.cpp) at `10112500`
searches for the source's `+0x38` string in other entities' `+0x90` field.
It skips removed entries, warns on self-use, and stops if a callback removes
the source. `PickRandomEntityByTargetName` samples from the first eight
matches; `BuildTargetNameEntityChain` links all matches in index order.
The [death callback](../decomp/src/ShineEng/entity_damage.cpp) at `101130a0`
stores the attacker before dispatch. Movement types 0, 7 and 12 go straight
to the death handler after the kill-counter check, bypassing touch removal
and target activation.

### Worldspawn and wall torches

[`CWorldspawn`](../decomp/src/ShineEng/worldspawn.cpp) resets fog and gravity
before precaching (`10111610`). It always loads `players/soldier.smd`;
`sv_PrecacheModels` gates the additional player models. Its first think
runs ten seconds after spawn. The think routine (`10111440`) queues mover
events, optionally builds navigation links, sorts bots by deadline and
spaces their next updates over 0.1 seconds starting at the earliest deadline.

`CSTorchObject::OnSpawn` (`10110f50`) skips wall placement when spawn flag
`0x1000` is set. Otherwise `10110ff0` checks for a stuck entity, then traces
four axial and four diagonal directions. It compares distances in world
units because the trace lengths differ. The closest hit sets the origin
and yaw; flag `0x2000` also copies pitch. Spawn then broadcasts the ambient
sound and links the torch into the world.

### Map fields and movement dispatch

`ServerParseObjectKeyAndRecordMapCvar` (`0x1005b210`) tries the entity's
case-insensitive field table first. For an unhandled key, `0x1005b250` can
record a known console variable as a map override. The first value wins:
later matches against the canonical name return success without replacing
the saved pair. Unknown keys produce a diagnostic when overrides are enabled.

`EntityRunMovementByType` (`0x1005b3a0`) can split the frame at a pending
think time. It temporarily adjusts both the server time and frame delta,
updates model animation, checks removal, and dispatches player-state entities
separately from the movement-type switch. The [C++ reconstruction](../decomp/src/ShineEng/entity_fields.cpp)
includes the eight switch targets and the mapping of 26 type values to them.

### Trigger callbacks

The [base item touch method](../decomp/src/ShineEng/entity_objects.cpp)
(`10064370`) gives an installed touch callback first refusal: it returns
immediately after the call. Otherwise, for `spawnFlags & 0x8000`, a surface
with flag 4 and a plane normal whose Z component differs from −1 marks
the item for removal. The remaining path skips dead entities and type 42.
It calls `Pickup` only for entities with player state.

The [trigger code](../decomp/src/ShineEng/triggers.cpp) gives these static
conditions and timing rules. Actual firing times also depend on frame scheduling.

- `TouchTriggerMultipleByPlayer` (`1011a300`) accepts classname `player`
  or type 0x29 unless spawn flag 2 is set. Other entities need server flag
  4 and trigger spawn flag 1. The null check covers only the player test.
- `ActivateTriggerRelayOrMessage` (`1011a160`) ignores activation while
  `nextThinkTime` is nonzero. It fires targets with the stored activator.
  A positive interval at +0xec schedules `ClearEntityNextThinkTime` for
  game time plus the interval. Otherwise it disables touch and schedules
  `MarkEntityState39cActive` for game time plus 0.1 seconds.
- `DelayTriggerUse` (`1011a800`) schedules only when the time is zero.
  `FireTriggerRelayTargets` (`1011a780`) fires with a null activator and
  clears both the time and think callback.
- `TouchTriggerHurtEntity` (`1011a630`) uses one cooldown on the trigger:
  one second with spawn flag 16, otherwise 0.1 seconds. Spawn flag 8 selects
  damage flag 0x20. The float at +0x18 supplies damage and its integer
  conversion supplies knockback. The means of death is 0x17.

### Projectiles and sonic impulses

The [projectile classes](../decomp/src/ShineEng/entity_projectiles.cpp)
share the base touch and spawn slots at `+0x7c` and `+0x80`. The blaster's
think callback (`1005e670`) invokes the detonation slot at `+0xa0`. The
sonic projectile inherits blaster touch and supplies its own spawn and
detonation methods. Grenades inherit the missile layout and add fuse state.

The sonic volume (`10060bf0`) traces 26 directions with a box extending
one unit in each direction and mask `0x103`. `10060e30` saves the normalized
vector from each trace endpoint back to the volume origin. The point
evaluator (`10060f70`) combines direct and reflected contributions. The
optional diagnostic writer (`100616d0`) draws three projections into a
600×600 image. Damage application at `10061ee0` remains unmatched.

### Movement triggers

The [teleporter factory](../decomp/src/ShineEng/registration/CS_Teleport_Trigger_Object.cpp)
registers `teleport`, `misc_teleporter` and `teleporter` as the same type.

[Teleporters, jump pads and push triggers](../decomp/src/ShineEng/mover_extra.cpp)
(`1006b420`, `1006ad80`, `1006c150`) and [gravity triggers](../decomp/src/ShineEng/map_effects.cpp)
(`1014bb70`) share a [movement-type filter](../decomp/src/ShineEng/movement_triggers.h).
All four set `FL_EXTERIOR_GAIN` (`0x2000000` in `CEntity::flags`).
[Trajectory physics](../decomp/src/ShineEng/server_movement.cpp) (`1004bb30`)
consumes that bit by copying velocity to `positionDelta`, origin to
`netOrigin` and `lastTeleportTime` to `positionTime`, then clearing the bit.
Only teleporters and jump pads update `lastTeleportTime` here.

Jump pads replace velocity and clear `FL_ONGROUND`. Push triggers adjust
the component along the push direction over time. Gravity triggers add
the difference between server and local gravity, scaled by frame time,
to vertical velocity. Teleporters redirect the incoming speed horizontally,
capped by destination speed, or stop the entity if the cap is nonpositive.

The [map and save descriptors](../decomp/src/ShineEng/entity_descriptors.cpp)
put `mangle` in the vector that becomes velocity at spawn. A zero vector
selects vertical launch for a jump pad. A push trigger instead uses vertical
launch if any component is still `-1313`. Push spawn (`1006c280`) stores
`-log(1 - gamma)` in `exp_factor` at `+0x7a8`; touch multiplies that factor
by frame time to calculate how much of the velocity difference to apply.

### Pickups and team flags

[Item registrations](../decomp/src/ShineEng/item_types.h) use entity type
55 and a separate `spawnParam`. For example, `item_health_mega` appears
in both the [health factory](../decomp/src/ShineEng/registration/CS_HealthItem_Object.cpp)
with parameter 4 and the [medical pack factory](../decomp/src/ShineEng/registration/CS_MedicalPack_Object.cpp)
with parameter 0. The [respawn estimate](../decomp/src/ShineEng/entity_objects.cpp)
(`10064760`) used by [item tracking](../decomp/src/ShineEng/ideal_actor_callbacks.cpp)
omits weapon Elektra (16), which falls through to 30 seconds. Supersonic
(15) uses the generic weapon estimate even though [weapon pickup](../decomp/src/ShineEng/item_spawns.cpp)
(`10066b60`) uses the Sonic respawn cvar.

[Pickup reporting](../decomp/src/ShineEng/item_reporting.h) sends event 59
with the index into `g_items`. Clients with `predictItems` enabled get a
player-state event; the other path adds a network event. [Client prediction](../decomp/src/ShineEng/client_models.cpp)
stops predicting armor pickups at the [definition's](../decomp/src/ShineEng/item_defs.cpp)
`maxQuantity` (50 for combat armor, 100 for body armor). The server's
`PickupArmorItem` in [items.cpp](../decomp/src/ShineEng/items.cpp) accepts
both types below 200 armor, or 500 when `new_game_test == 0x1d9e2`.
It checks the limit again after reporting the pickup and adding the armor.

[AI item events](../decomp/src/ShineEng/item_events.h) use event 29.
The item is the target; the source is the picker for `Take` and the
previous owner for `Drop`. A null source leaves the queued source number
and type intact.

Fatality, Boomerang and Protector [activation](../decomp/src/ShineEng/items.cpp)
sets the corresponding [powerup slot](../decomp/src/ShineEng/player_powerups.h)
to the current time plus 20 seconds, replacing any remaining duration.
The [timer update](../decomp/src/ShineEng/player_frame.cpp) (`10118190`)
keeps a powerup active at the exact expiration time. Protector adds five
armor and five health at most once per second while health exceeds one.
Both values cap at 200, or 500 in the same test mode as armor pickups.
The loop looks up each powerup sound even for expired slots, then clears
`ps->weapon` if all 16 slots expired.

The [game-mode dispatcher](../decomp/src/ShineEng/items.cpp) selects
`CtfHandleFlagPickupOrCaptureAlternate` for CTF (`10006cb0`) and
`CtfHandleFlagPickupOrCapture` for Assault (`10005ef0`). Both
[capture handlers](../decomp/src/ShineEng/game_flags.cpp) clear both flag
slots, rebuild the entity powerup mask and award five frags. CTF adds one
team point. Assault awards Blue 25 points for a capture; a visible Red
flag earns Red 10 points every 60 seconds (`10005dd0`).

Dropping a flag (`100069e0`, `10007820`) clears the two slots without
rebuilding the mask. Return is scheduled after 30 seconds, or after one
second if the owner is dead and the means of death is `MOD_TRIGGER_HURT`.

### Domination control points

[Trigger spawn](../decomp/src/ShineEng/mover_extra.cpp) (`1006bb30`) handles
spawn parameter 666 only in Domination. Each new point becomes the list
head and takes over the [scoring timer](../decomp/src/ShineEng/game_flags.cpp)
(`10007910`). Its waypoint search starts 30 units above the
[bounds center](../decomp/src/ShineEng/entity_center.h). Touch (`1006bc80`)
stores two bits per point in `sv_DomStat`, starting with the head in the
low bits. A blue or red player queues AI event 37 even on a repeat touch;
the capture sound plays only when ownership changes.

The timer checks Blue, then Red, every 0.1 seconds. Each team holding
points waits `2 * total / held` seconds between scores, counting neutral
points in `total`. A zero deadline starts the timer without scoring.
Only a deadline strictly earlier than the current time is due. Losing
all points leaves the deadline intact, so a team that regains a point
after its deadline can score on the next check.

### Movers

The [path corner descriptors](../decomp/src/ShineEng/entity_descriptors.cpp)
give ten 12-byte entries starting at `+0x470`. `atarget` and `aweight`
alias slot zero. [Ordinary path corners](../decomp/src/ShineEng/entity_objects.cpp)
(`1006a630`) clear each name, select entries with nonzero weight and
reset the count at `+0x4e8` before compaction. [Air-car corners](../decomp/src/ShineEng/mover_extra.cpp)
(`100694f0`) require both a name and a nonzero weight, leaving the count
unchanged if nothing qualifies. Both [copy only the name and weight](../decomp/src/ShineEng/path_corner.h);
the middle word stays in place.

The [crane path selectors](../decomp/src/ShineEng/mover_extra.cpp) walk
both directions from the target and accept both `kran_path_corner` and
`cran_path_corner`. Each linked stack with cargo qualifies for pickup;
each stack below capacity qualifies for delivery. Pickup (`1006e160`)
checks for 64 corners per direction and tests the 256-choice limit after
adding a stack. Delivery (`1006e510`) omits both checks. Pickup can
redraw twice when the selected
stack matches `lastStack` at `+0x7a0`. A successful selection records
the chosen link index at `+0x8fc` and updates `lastStack` on both routes.

The [crane dispatcher](../decomp/src/ShineEng/mover_extra.cpp) (`1006daa0`)
reads [crane states](../decomp/src/ShineEng/crane.h) directly. State 9
calls `KranAdvanceState11To12` (`1006f040`), which advances to 12 on
arrival, skipping the timed transitions through 10 and 11. State 20
returns directly to 0 on arrival. The [map fields](../decomp/src/ShineEng/entity_descriptors.cpp)
`speed_free` and `speed_full` select the route speeds. The `speed_tp*`
and `speed_ap*` slots control individual pickup and delivery movements.

The [hook routines](../decomp/src/ShineEng/entity_objects.cpp) remove
the top box at `1006ecf0` and place it at `1006ed80`. Each box adds 64
units of height, with its center 32 units above its base. The crane
subtracts `pausize` (`+0x7a4`, default 12) from the stack height when
lowering the hook. Delivery includes the incoming box in that height.

[`DispatchMoverPendingState`](../decomp/src/ShineEng/entity_movers.cpp)
(`10074420`) copies the completion ID from `moveDone` to `thinkFunctionId`
and calls the virtual `OnThink`. The [IDs](../decomp/src/ShineEng/mover_think.h)
are separate from `moveState`. The base dispatcher (`10074240`) has no
case for ID 8, even though `StepMoverTowardTarget` (`10073870`) schedules
it when more than one step remains and the mover has not reversed.

The [door dispatcher](../decomp/src/ShineEng/entity_objects.cpp) (`1006fe90`)
uses ID 101 for the end of opening (`100706e0`) and 102 for the end of
closing (`10070850`). The motion toward `pos2` schedules 101; the return
to `pos1` schedules 102. The [door flags](../decomp/src/ShineEng/mover_spawn_flags.h)
allow firing targets independently at the start and end of both motions.

The [platform think dispatcher](../decomp/src/ShineEng/entity_movers.cpp)
at `10071330` uses IDs 16 and 17 to start travel toward `pos1` and `pos2`.
IDs 14 and 15 tail-jump to the completion routines at `100712f0` and
`100712d0`. Arrival at `pos1` schedules ID 17 three seconds later. Arrival
at `pos2` sets state 1 without scheduling a return. Both paths refresh
mover navigation links if the waypoint count is positive. Ghidra includes
both tail targets in the dispatcher's body; VC6 emits three separate functions.

[Mover link construction](../decomp/src/ShineEng/waypoint_linking.cpp)
(`10104bb0`) requests exact frame matching at the top and bottom endpoints.
Trains request it only during the temporary state 10 set at a path corner
(`100727d0`); `func_rotating` always uses the relaxed check.
[Frame matching](../decomp/src/ShineEng/waypoint_helpers.cpp) (`1010ca80`)
then allows a distance of up to 48 units, with vertical separation strictly
below 18 and each angle difference strictly below 10 degrees.

At `1006cf00`, a button reaching its destination switches to idle sound,
checks the activator against the server object hash, and clears a stale
activator before firing targets. A message requires a surviving activator
with a client. A nonnegative `wait` schedules think function 51 at game
time plus `wait`.

- **Door sounds (`func_door`):** Static analysis of `ShineEng.dll` shows the
  same start and run sound fields used for both directions (`0x10070330`,
  `0x10070500`) and the same stop sound field at both endpoints (`0x100706e0`,
  `0x10070850`). With default `g_usedefaultMGMsounds = 1`, initialization
  (`0x1006f970`) selects `fast_platf_start.wav`, `fast_platf_go.wav`, and
  `fast_platf_end.wav` when a map entity specifies no overrides.

- **OG `func_rotating` 2x speed bug:** `CSMovedGeomModelObject::ToggleRotatingBrushMotion`
  (`0x100717f0`) starts a `TR_LINEAR` angle trajectory (`nRot_tr_type = 3`,
  `flRot_tr_time = g_flServer_game_time`, `aNet_angles = aAngles`,
  `aNet_avelocity = aAvelocity`), but at `0x10071985` executes `or al, 0x08`
  (`SVF_NO_NET_ORIGIN_SYNC`) without `0x10` (`SVF_NO_NET_ANGLES_SYNC`). While
  `g_nLevel_freeze_players` (`0x102a83f8`) is nonzero (SP pre-start briefing),
  `CEntity::RunMovement` (`0x1005b3a0`) skips non-player entities so server
  `aAngles` stays zero and client evaluation runs at 1.0x speed. Once unfrozen
  (and from frame 0 in MP), `ServerCollectVisibleSnapshotObjects` (`0x10054720`,
  guard at `0x10054999`) overwrites `aNet_angles = aAngles` every frame while
  leaving `flRot_tr_time` pinned at start time, doubling client rotation speed
  (e.g., Enter fan `*4` `500` → `1000` deg/s, Refinery grinder `*17`/`*18`
  `130` → `260` deg/s). `Shine.exe` patches RVA `0x71986` from `0x08` to `0x18`
  by default (`SHINE_FIX_ROTATING_BRUSH_SPEED`; see
  [WIN32-BRIDGE.md](WIN32-BRIDGE.md) and
  [ANIMATION-SPEED-BUG-HANDOFF.md](ANIMATION-SPEED-BUG-HANDOFF.md)).

## `ShineNative` Implementation

- [`src/frontend/map_view/loader_entities.rs`](../src/frontend/map_view/loader_entities.rs) — `SObjects` entity parsing
- [`src/frontend/map_view/sim/world_movers.rs`](../src/frontend/map_view/sim/world_movers.rs) — lifts, doors, triggers, teleporters, jumppads
- [`src/frontend/map_view/sim/rotators.rs`](../src/frontend/map_view/sim/rotators.rs) — `func_rotating` motion and collision
- [`src/frontend/map_view/sim/spawns.rs`](../src/frontend/map_view/sim/spawns.rs) & [`physics_pickups.rs`](../src/frontend/map_view/sim/physics_pickups.rs) — spawn selection and item pickups

## Open Questions & Gaps

- Swept pushing/crushing parity for rotating brushes and fast doors.
- Coverage of less-common entity classnames across all 31 shipped `.slv` maps.
- Frame scheduling for `func_rotating` and non-player entity savegame serialization (see [SAVEGAME-RE.md](SAVEGAME-RE.md)).
