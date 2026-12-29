# World Entities, Triggers & Movers (`ShineEng.dll` & `ShineNative`)

> **Status: Stub.** Populate with verified Ghidra findings from `/ShineEng.dll`
> as entity and mover RE progresses. See [SLV format](file-formats/SLV.md) for
> `SObjects` lump storage and [PICKUP-RENDERING-RE.md](PICKUP-RENDERING-RE.md)
> for item/pickup rendering.

## Scope

- Entity spawn dispatch and `SObjects` key/value parsing (`target`, `targetname`, `spawnflags`, `angle`, `delay`, `wait`, `speed`, `dmg`, `lip`, `height`)
- **Brush movers:** `func_door`, `func_plat`, `func_rotating` (`InitializeRotatingBrushOnSpawn` `0x10071620`, `ToggleRotatingBrushMotion` `0x100717f0`), `func_button`, `func_breakable` (`CSMGMBreakableObjectDie` `0x1006c990`)
- **Mover physics & rider attachment:** `EntityMoveAttachedChildren` (`0x1004bee0`), swept pushing/crushing, and mover-before-actors / triggers-after-actors tick ordering
- **Triggers & volumes:** `trigger_multiple`, `trigger_once`, `trigger_hurt`, `trigger_teleport`, `trigger_push` (jumppads), ladders (`CONTENTS_LADDER`)
- **Spawns & pickups:** `info_player_*` spawn selection (`CheckSpawnPointOccupied` `0x10114600`, `RespawnClientEntity` `0x10117a80`), weapon/ammo/health/armor/powerup respawn timers
- **Ambient & visual entities:** `target_speaker` (`CSSoundEmitter`, see [SOUND-RE.md](SOUND-RE.md)), `client_effect`

## Original Engine (`ShineEng.dll`)

- *TBD:* Document `CEntity` / `CSObject` class hierarchy, vtables, think/touch/use/blocked
  callbacks, and complete entity classname registry.
- **Door sounds (`func_door`):** Static analysis of `ShineEng.dll` shows the
  same start and run sound fields used for both directions (`0x10070330`,
  `0x10070500`) and the same stop sound field at both endpoints (`0x100706e0`,
  `0x10070850`). With default `g_usedefaultMGMsounds = 1`, initialization
  (`0x1006f970`) selects `fast_platf_start.wav`, `fast_platf_go.wav`, and
  `fast_platf_end.wav` when a map entity specifies no overrides.

## `ShineNative` Implementation

- [`src/frontend/map_view/loader_entities.rs`](../src/frontend/map_view/loader_entities.rs) — `SObjects` entity parsing
- [`src/frontend/map_view/sim/world_movers.rs`](../src/frontend/map_view/sim/world_movers.rs) — lifts, doors, triggers, teleporters, jumppads
- [`src/frontend/map_view/sim/rotators.rs`](../src/frontend/map_view/sim/rotators.rs) — `func_rotating` motion and collision
- [`src/frontend/map_view/sim/spawns.rs`](../src/frontend/map_view/sim/spawns.rs) & [`physics_pickups.rs`](../src/frontend/map_view/sim/physics_pickups.rs) — spawn selection and item pickups

## Open Questions & Gaps

- *TBD:* Swept pushing/crushing parity for rotating brushes and fast doors.
- *TBD:* Complete audit of less-common entity classnames across all 31 shipped `.slv` maps.
- *TBD:* Exact `trigger_multiple` / `func_rotating` activation timing and non-player entity savegame serialization (see [SAVEGAME-RE.md](SAVEGAME-RE.md)).
