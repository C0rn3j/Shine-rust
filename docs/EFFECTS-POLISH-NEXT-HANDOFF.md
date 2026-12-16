# Connected Effects & Entity Next Handoff (Completed State)

All items from this handoff have been reversed in Ghidra (`/ShineEng.dll`, `/RendOGL.dll`) and implemented in `ShineNative` (`shine-rust/src/`):

## 1. Completed in Ghidra (`/ShineEng.dll` & `/RendOGL.dll`)
- **Area Portal Connectivity (`WorldChangeAreaConnectionState` `0x10128080`, `WorldResetAreaConnections` `0x10128200`, `WorldAreAreasConnected` `0x101282d0`, `RebuildWorldAreaPortalConnections` `0x1012bf20`, `ServerWorldLinkObject` `0x10059c40`, `LoadBspLeaves` `0x20011ba0`)**: Verified that `.slv` `SLeafs` (`0x30` bytes) stores `area` (`i32` at `+0x04`), `ServerWorldLinkObject` assigns `nAreanum`/`nAreanum2` (`+0x3f4`/`+0x3f8`) from leaves overlapping the expanded entity AABB, and `SetEntityAreaPortalState` (`0x100593a0`) updates the `num_areas x num_areas` ref-count matrix and floods connected areas. Annotated `SetEntityAreaPortalState` plate comment and saved `/ShineEng.dll`.
- **Crouch-Move `Waist` Override (`ClientSelectWeaponAnimationForMovement` `0x100110f0`, `ClientResetWaistBoneOverride` `0x10010800`)**: Verified `dwAnim_flags & 4` applies `g_afWaist_fire_rotation_angles` (`[32.76, 0.0, 0.0]`) while moving and resets `Waist` to `[0.0, 0.0, 0.0]` when idle.

## 2. Completed in `ShineNative` (`shine-rust/src/`)
- **Area Portal Culling (`src/frontend/map_view.rs`)**: Added `AreaPortalGraph` and `collect_box_areas` using `SLeafs::area`, wired `portal_areas` / `portal_open` onto `func_door` (`Lift`) and `func_door_rotating` (`RotatingBrush`), and enforced `area_portals.areas_connected` in `LoadedMap::clusters_visible`.
- **Third-Person Crouch-Move `Waist` Override (`src/frontend/map_view.rs`)**: Added `BotActor::crouching` and applied the `Waist` `[32.76, 0.0, 0.0]` override when firing or crouch-moving.
- **`func_door_rotating` & `func_train` Sound Events (`src/frontend/map_view.rs`)**: Emitted `MoverSoundSet` `sound_start`, `sound_stop`, `sound_run`, and `sound_idle` for `func_train` waypoint transitions/waits (`step_lifts`) and `func_door_rotating` (`take_rotator_sounds` already emits `sound_run`/`sound_idle` for rotators).
- **Viewmodel `SonicPreShot.ses` (`1.5s` `BarrelEnd` Attachment) (`src/frontend/map_view.rs`, `src/frontend/sdl3_window.rs`)**: Replaced the `0.35s` `ImpactEffect` tie-in with `LoadedMap::trigger_sonic_preshot` (`sonic_preshot_start`), rendering `SonicPreShot.ses` at the live posed `view_weapon_barrel_world_pos(8, ...)` for `1.5s`.
- **`func_train` Visual Mesh Translation (`src/frontend/map_view.rs`)**: Added `Lift::initial_bounds_min` and `Lift::translation()`, so `func_train` brush surfaces, additive env layers, and moving decals translate cumulatively across waypoints.
