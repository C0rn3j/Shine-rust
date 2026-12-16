# Remaining Effects & Runtime Polish Handoff (Completed)

All items from this handoff have been reverse-engineered in Ghidra (`ShineEng.dll` & `RendOGL.dll`), annotated/saved in the Ghidra project, and implemented in `ShineNative` (`shine-rust/src/`):

1. **Viewmodel `WeapFlash` Effector & Animated `BarrelEnd` Pose**:
   - Reversed `UpdateAndQueueSmdModel` (`0x2001ac40`), `ApplySmdMaterialSelections` (`0x20014150`), and `GetSmdBoneWorldPosition` (`0x2001b9c0`) in `/RendOGL.dll`.
   - Resolved `WeapFlash` bone (`Joint3` for `machinegun.smd`, `Joint2` otherwise) texture and `.ses` blend mode onto `HeldWeaponModel` (`flash_texture_id`, `flash_blend`), replacing the solid-color placeholder in `LoadedMap::render`.
   - Added `view_weapon_posed_matrices` and updated `LoadedMap::view_weapon_barrel_world_pos` (and `sdl3_window.rs` call site) to sample the posed `BarrelEnd` transform for the active fire/release/reload animation frame before falling back to bind pose.

2. **Curved Ribbon Surface Marks & Curved Flag Parity**:
   - Reversed `ClientSpawnRandomCurvedSpriteAndMark` (`0x10017ef0`), `ClientUpdateCurvedSpriteEffect` (`0x10013670`), and `ClientDrawCurvedSpriteSegments` (`0x10013ad0`) in `/ShineEng.dll`.
   - Added `LoadedMap::spawn_pulser_ribbon_and_mark` to project media `0x14` (`SurfaceMarkKind::Bullet`, `radius = 16.0`) when `counter % 3 != 0`, wired into `sdl3_window.rs`.
   - Added `flags` and `u_scale` to `CurvedSpriteEffect` supporting `0x10` (0.75-progress loop reset), `0x2` (sinusoidal pulse), and `0x1000` (repeating `u` scale along 16 segments).

3. **Third-Person Bot/Player Weapon & Hit Effects**:
   - Reversed `ClientPlayWeaponFireEffects` (`0x10015fb0`), `ClientEjectShotgunShellCasing` (`0x100163d0`), `ClientEjectBulletShellCasing` (`0x10016810`), `ClientStartWeaponFireAnimation` (`0x10010dc0`), and `ClientStartPlayerDeathAnimation` (`0x10011540`).
   - Tracked `BotActor::active_weapon`, `pain_animation_remaining`, and `death_variant`:
     - Third-person bots now render their active weapon attachment (`hand_models[bot.active_weapon]`), show `WeapFlash` while firing, and emit muzzle `dlight`s (`200..249` radius).
     - `sdl3_window.rs` ejects `Cartridge.smd` shell casings (`spawn_shell_casing`) for bot bullet/shotgun shots.
     - `bot_animation_slots` selects weapon-specific firing actions and layers pain flinch (`pain_chest`/`pain_abdomen`/`pain_head`); `bot_death_slot` selects among the 5 shipped death animation variants.

4. **Remaining Brush & Trigger Entity Callers**:
   - Reversed `InitializeRotDoorEntityOnSpawn` (`0x10071df0`), `InitializePlatEntityOnSpawn` (`0x10070e80`), `InitializeTrainEntityOnSpawn` (`0x100723d0`), `AdvanceTrainToNextPathCorner` (`0x10072630`), `FinishTrainMoveToPathCorner` (`0x100727d0`), `SpawnTriggerHurtEntity` (`0x1011a6d0`), and `SpawnTriggerPushEntity` (`0x1006c280`).
   - Added `func_door_rotating` support in `parse_rotating_brushes` / `step_rotators`, and `func_plat` and `func_train` (`path_corner` waypoint chains) support in `parse_lifts` / `step_lifts` (`trigger_hurt` and `trigger_push` were already parsed and active).

## Verification
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `521 passed; 0 failed`.
- `cargo test --test native_launch`: `1 passed; 0 failed`.
- `cargo build --release --bin ShineNative`: succeeded.
- `bash scripts/update_progress.sh`: exited `0` (`ShineEng.dll`: 4965 functions, 187 structs; `RendOGL.dll`: 1656 functions, 240 structs).
