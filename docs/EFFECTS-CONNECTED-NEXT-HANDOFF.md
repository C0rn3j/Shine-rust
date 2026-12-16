# Connected Effects & Entity Polish Handoff (Completed State)

All items from this handoff have been reversed in Ghidra (`/ShineEng.dll`) and implemented in `ShineNative` (`shine-rust/src/`):

## 1. Completed in Ghidra (`/ShineEng.dll`)
- **Curved Sprite Flags (`ClientUpdateCurvedSpriteEffect` `0x10013670`)**: Disassembled full update loop (`0x10013670..0x100139a3`), documenting `0x2` sinusoidal pulse, `0x4` per-frame random flicker `(rand() & 0x7fff) / 32767.0`, `0x8` skip `fade_mix` multiplier, `0x10` loop reset at `t > 0.75`, and `0x1000` repeating `u_scale` in `ClientDrawCurvedSpriteSegments` (`0x10013ad0`). (`0x100`/`0x200` do not exist in `ClientUpdateCurvedSpriteEffect`.)
- **Snapshot Event `0x53` (`ClientDispatchSnapshotEvent` `0x10008e40`)**: Documented `SonicPreShot.ses` (`0x59`) spawn at `BarrelEnd` for the local player (`flags=0x8110`, `duration=1.5`, `fps=-1.0`, `radius=2.0`, `color=[0.988235, 0.988235, 0.988235, 1.0]`).
- **`Waist` Bone Rotation Override (`ClientStartWeaponFireAnimation` `0x10010dc0`, `ClientSelectWeaponAnimationForMovement` `0x100110f0`)**: Typed and named `g_afWaist_fire_rotation_angles` (`float[3]` at `0x1016d39c`) = `{32.76, 0.0, 0.0}`.
- **Train & Trigger Hurt (`AdvanceTrainToNextPathCorner` `0x10072630`, `FinishTrainMoveToPathCorner` `0x100727d0`, `SpawnTriggerHurtEntity` `0x1011a6d0`, `ToggleEntitySolidVisibility` `0x1011a5a0`)**: Verified `path_corner` `wait` (`flDmg`) pause, `spawnflags & 1` teleport corner, and `trigger_hurt` `spawnflags & 1` (`START_OFF`) / `spawnflags & 2` (`TOGGLE`).
- **Area Portals (`SetEntityAreaPortalState` `0x100593a0`)**: Verified `func_door` and `func_door_rotating` share `StartDoorMotionTowardFirstEndpoint`/`SecondEndpoint` and `FinishDoorMoveToFirstEndpoint`/`SecondEndpoint` to toggle area portals.

## 2. Completed in `ShineNative` (`shine-rust/src/`)
- **`func_train` Wait & Teleport (`src/frontend/map_view.rs`)**: Added `TrainWaypoint` (`pos`, `wait`, `teleport`) parsed from `path_corner` `wait` and `spawnflags & 1`, and updated `step_lifts` with `waypoint_wait` pauses and instant teleport corners.
- **`trigger_hurt` `START_OFF` & `TOGGLE` (`src/frontend/map_view.rs`)**: Added `active`, `targetname`, and `toggleable` to `HurtTrigger`, wired into `parse_map_triggers`, `trigger_targets_depth`, and `check_hurt`.
- **`SonicPreShot.ses` (`src/frontend/sdl3_window.rs`)**: Updated Sonic (`widx == 8`) firing to spawn `beam_start` at posed `view_weapon_barrel_world_pos` (`BarrelEnd`) so `SonicPreShot.ses` renders at the muzzle.
- **Third-Person `Waist` Recoil Override (`src/frontend/map_view.rs`)**: Passed `Waist` `[32.76, 0.0, 0.0]` rotation override to `layered_pose_matrices_with_rotations` while bots are firing.
- **Curved Sprite `0x4` Flicker & `0x8` RGB/Alpha Fade (`src/frontend/map_view.rs`)**: Added per-frame `0x4` flicker, OG-accurate `0x2` sinusoidal pulse, and `0x8` `fade_mix` bypass in `curved_effects` rendering.
- **Moving Brush Decal Attachment (`src/frontend/map_view.rs`)**: Added `SurfaceMarkPoly` (`mover`, `rotator`, local-space `verts`) so decals projected onto `func_door`, `func_plat`, `func_train`, `func_rotating`, and `func_door_rotating` move and rotate with their brush.
- **Note on Area Portals**: `SlvMap` (`src/renderer/formats/slv.rs`) does not yet parse or cull `.slv` `areaportals`, so `func_door_rotating` area portal visibility toggling is deferred to the next pass.
