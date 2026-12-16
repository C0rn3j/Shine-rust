# Final Connected Effects & Visual Parity Gaps Handoff (Completed)

All four sections from this handoff were reversed in Ghidra (`ShineEng.dll` / `RendOGL.dll`) and implemented in `ShineNative` at commit `d33cc6d`:

## 1. Curved `PulserRibbon` Bezier Mesh & `ShockWave` Ring Expansion — Done
- **Curved Ribbon Segments (`ClientSpawnRandomCurvedSpriteAndMark` `0x10017ef0`, `ClientDrawCurvedSpriteSegments` `0x10013ad0`)**: `PulserRibbon.ses` (`100`) now spawns a `CurvedSpriteEffect` with randomized midpoint/quarter-point control velocities (`0.15s` duration, `1.5` radius + `1.5` rate) rendered as a 16-segment view-facing cubic Bezier ribbon strip.
- **`ShockWave` Ring (`ClientSpawnDirectionalMovingEffectObjects` `0x100182d0`)**: `ShockWave.ses` (`0x41`) now spawns 50 moving `MovingWorldEffect` instances from the `DAT_1016e15c..DAT_1016e3b4` (`SHOCKWAVE_DIRS`) table at `1250.0` u/s over `1.0s`.

## 2. `SLightGrid` + `dlights` on `Cartridge` / `DebrisFragment` / `CtfFlag` & Decal Clipping on Movers/Patches — Done
- **Remaining SMD Entities (`SampleWorldAndDynamicLightingAtPoint` `0x20049420`)**: `dlights` is hoisted before `ctf_flag_models` and `torches`, and `ctf_flag_models`, `torches`, and `debris_fragments` (`Debris` + `Cartridge`) are shaded via `sample_light_grid_and_dlights(..., &dlights)`.
- **Patch & Mover Decal Clipping (`ProjectClippedDecalOntoWorld` `0x10128cd0`)**: `LoadedMap::project_surface_mark` now clips against unbroken `breakable` surfaces, `mover` (`Lift`) surfaces translated by `direction * offset`, `rotator` (`RotatingBrush`) surfaces rotated by `rot.angle(time_now)`, and uses a `0.1` normal dot threshold so decals wrap onto curved patch surfaces.

## 3. Additional `TriggerTargetEntitiesUse` Callers & Shootable `func_button` — Done
- **Shootable `func_button` / `func_door` / `func_breakable` Targets**:
  - `LoadedMap::damage_breakable_ray` calls `self.trigger_targets(&target)` on break (`CSMGMBreakableObjectDie` `0x1006c990`), and `trigger_targets_depth` toggles matching `light_styles`.
  - `LoadedMap::step_lifts` fires `self.trigger_targets(&target)` at door open/close endpoints matching `0x8000 / 0x4000 / 0x1000 / 0x2000` spawnflags (`0x10070330`, `0x10070500`, `0x100706e0`, `0x10070850`).
  - `LoadedMap::damage_button_ray` (`ButtonKilledCallback` `0x1006d190`) damages shootable `func_button` (`health > 0`) triggers from hitscan and projectile rays in `sdl3_window.rs`.

## 4. `BarrelEnd` Attachment & First-Person Muzzle `dlight` — Done
- **First-Person Muzzle `dlight` (`ClientQueueWeaponModelAndEffect` `0x100149b0`, `ClientAddDynamicLight` `0x100078a0`)**: `LoadedMap::render` emits a pulsing `200..249` radius `dlight` at `cam_pos` using per-weapon `aMuzzle_flash_color` (`ClientInitializeWeaponMediaEntry` `0x10016c80`) during weapon fire.
- **`BarrelEnd` Tag (`ClientDispatchSnapshotEvent` `0x26`/`0x53`)**: `LoadedMap::view_weapon_barrel_world_pos` looks up the `BarrelEnd` bone in `view.mesh.skeleton` (with fallback to the forward-and-down offset) for machinegun/pulser beam & `PulserRibbon` origins.

## Ghidra & Verification State
- Renamed `ClientAppendRecord38` (`0x100078a0`) -> `ClientAddDynamicLight`, `ClientMuzzleFlashShotgun` (`0x100163d0`) -> `ClientEjectShotgunShellCasing`, `ClientMuzzleFlashBulletWeapon` (`0x10016810`) -> `ClientEjectBulletShellCasing`, and created `ButtonKilledCallback` (`0x1006d190`) / `ButtonUseCallback` (`0x1006d0b0`) in `/ShineEng.dll`; saved via `save_all_programs`.
- Verified `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib` (`521 passed; 0 failed`), `cargo test --test native_launch` (`1 passed`), `cargo build --release --bin ShineNative`, and `bash scripts/update_progress.sh`.
