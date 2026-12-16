# Connected Effects & Entity Next Handoff

Connected behaviors in `ShineNative` (`shine-rust/src/`) identified for the next reverse/implementation pass:

## 1. Area Portal Culling (`func_door` & `func_door_rotating`)
- **`.slv` Area Portals (`WorldChangeAreaConnectionState`, `SetEntityAreaPortalState` `0x100593a0`)**: Parse the `.slv` area portal lump/records in `src/renderer/formats/slv.rs` and track open/closed portal state per `func_door` / `func_door_rotating` in `LoadedMap::clusters_visible` (`src/frontend/map_view.rs`) so closed doors occlude clusters behind them.

## 2. Third-Person Bot Movement & Recoil Polish
- **Third-Person Crouch-Move `Waist` Override (`ClientSelectWeaponAnimationForMovement` `0x100110f0`)**: Apply `g_afWaist_fire_rotation_angles` (`[32.76, 0.0, 0.0]`) to `Waist` when `dwAnim_flags & 4` (crouching) and moving, and reset via `ClientResetWaistBoneOverride` when idle.
- **Third-Person `func_door_rotating` & `func_train` Sound Events**: Emit `MoverSoundSet` `sound_start`, `sound_run`, `sound_stop`, and `sound_idle` positional audio for `func_train` waypoints and `func_door_rotating` open/close transitions (`AdvanceTrainToNextPathCorner` `0x10072630`, `FinishTrainMoveToPathCorner` `0x100727d0`).

## 3. Viewmodel & Effect Polish
- **Viewmodel `SonicPreShot.ses` Duration & `BarrelEnd` Attachment (`ClientDispatchSnapshotEvent` `0x53`)**: Track `SonicPreShot.ses` as an independent `1.5s` `BarrelEnd`-attached sprite effect rather than tying its lifetime to the `0.35s` `ImpactEffect::ttl`.
- **`func_train` Visual Mesh Translation Across Waypoints (`src/frontend/map_view.rs`)**: Track cumulative waypoint translation on `Lift` so `func_train` brush surfaces render at their current `waypoint_idx` position rather than resetting relative to spawn origin each segment.
