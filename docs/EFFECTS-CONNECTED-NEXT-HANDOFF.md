# Connected Effects & Entity Polish Handoff

Connected visual, effector, and entity behaviors in `ShineNative` (`shine-rust/src/`) identified for the next reverse/implementation pass:

## 1. Connected Entity & Gameplay Behaviors
- **`func_train` Wait Timers & Teleport Corners (`AdvanceTrainToNextPathCorner` `0x10072630`, `FinishTrainMoveToPathCorner` `0x100727d0`)**: Support `path_corner` `wait` pauses (`waypoint_wait`) and `spawnflags & 1` (instant teleport to corner) in `step_lifts`.
- **`func_door_rotating` Area Portals & `trigger_hurt` Toggle (`SetEntityAreaPortalState` `0x100593a0`, `SpawnTriggerHurtEntity` `0x1011a6d0`)**: Support `trigger_hurt` `spawnflags & 1` (`START_OFF`) and `spawnflags & 2` (`TOGGLE` via `trigger_targets`), and `func_door_rotating` area portal visibility toggling.

## 2. Third-Person & Viewmodel Visual Polish
- **`SonicPreShot.ses` (`ClientDispatchSnapshotEvent` `0x53`)**: Spawn `SonicPreShot.ses` (media `0x59`) at `BarrelEnd` when firing the Elektra/Sonic weapon (first-person and third-person).
- **Third-Person `Waist` Recoil Override (`ClientStartWeaponFireAnimation` `0x10010dc0`)**: Apply `Waist` bone rotation override (`aBone_rotation_overrides`) during third-person bot firing poses (`layered_pose_matrices_with_rotations`).

## 3. Curved Sprite & Decal Completeness
- **Curved Sprite Flicker & RGB/Alpha Split (`ClientUpdateCurvedSpriteEffect` `0x10013670`)**: Support flag `0x4` per-frame flicker and `0x100`/`0x200` separate RGB/alpha fade in `CurvedSpriteEffect`.
- **Moving Brush Decal Projection (`ClientProjectSurfaceMark` `0x10128cd0`)**: Extend `LoadedMap::project_surface_mark` to support `func_door_rotating` and `func_train` moving brush transforms.
