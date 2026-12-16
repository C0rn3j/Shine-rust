# Final Connected Effects & Visual Parity Gaps Handoff

Connected visual, effector, and gameplay-visual features in `ShineNative` (`shine-rust/src/`) that remain unimplemented or only partially wired after commit `c4aa6ed`.

## 1. Curved `PulserRibbon` Bezier Mesh & `ShockWave` Ring Expansion
- **Curved Ribbon Segments (`ClientSpawnRandomCurvedSpriteAndMark` `0x10017ef0`)**: `PulserRibbon.ses` (`100`) is currently drawn as a straight beam `PolyBlendInstance` rather than a multi-segment Bezier ribbon (`ClientCreateCurvedSpriteEffect` with randomized mid-point control offsets).
- **`ShockWave` Ring (`ClientSpawnDirectionalMovingEffectObjects` `0x100182d0`)**: `ShockWave.ses` (`0x41`) is currently spawned as a single stationary billboard instead of the 32-direction ring/sphere of `1250.0` u/s moving type-10 effector objects from `DAT_1016e15c..DAT_1016e3bc`.

## 2. `SLightGrid` + `dlights` on `Cartridge` / `DebrisFragment` / `CtfFlag` & Decal Clipping on Movers/Patches
- **Remaining SMD Entities**: `DebrisFragment` (`GrenadeDebris.smd`), `Cartridge.smd`, and `ctf_flag_models` are not yet shaded with `sample_light_grid_and_dlights(..., &dlights)`.
- **Patch & Mover Decal Clipping**: `LoadedMap::project_surface_mark` currently clips against static `SurfaceBlend::Opaque` world triangles; `ProjectClippedDecalOntoWorld` (`0x10128cd0`) also clips against curved patch surfaces (`type == 2`).

## 3. Additional `TriggerTargetEntitiesUse` Callers & Shootable `func_button`
- **Shootable `func_button` / `func_door` / `func_breakable` Targets**: `LoadedMap::damage_breakable_ray` and `LoadedMap::step_lifts` do not yet fire `TriggerTargetEntitiesUse` (`LoadedMap::trigger_targets`) when a shootable `func_button` is damaged, a `func_breakable` dies (`CSMGMBreakableObjectDie` `0x1006ca7f`), or a `func_door` opens/closes (`StartDoorMotionTowardFirstEndpoint` `0x10070417`).

## 4. `Cartridge.smd` Player Model-Relative Muzzle & `muzzle_flash` Dynamic Light
- **First-Person Muzzle `dlight` & `BarrelEnd`**: `ClientPlayWeaponFireEffects` (`0x10015fb0`) and `ClientDispatchSnapshotEvent` (`0x26`/`0x53`) attach muzzle flashes/beams to the `BarrelEnd` tag on the viewmodel and emit a brief firing `dlight`; `ShineNative` currently uses a fixed `eye_pos + dir * 14 - [0,0,4]` offset.
