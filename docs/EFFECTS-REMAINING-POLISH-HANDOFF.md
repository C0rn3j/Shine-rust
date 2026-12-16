# Remaining Effects & Runtime Polish Handoff

Connected visual, effector, and entity behaviors in `ShineNative` (`shine-rust/src/`) identified during Ghidra analysis for the next reverse/implementation pass:

## 1. Viewmodel `WeapFlash` Effector & Animated `BarrelEnd` Pose
- **`WeapFlash` Evaluation**: `LoadedMap::render` currently draws `hand.flash_triangles` with a placeholder additive color when `muzzle_flash` is active instead of evaluating the weapon's `WeapFlash` `.ses` effector at `BarrelEnd`.
- **Posed `BarrelEnd` Transform**: `LoadedMap::view_weapon_barrel_world_pos` currently reads bind-pose `skel.positions` instead of evaluating `pose_matrices` for the active fire/reload animation frame.

## 2. Curved Ribbon Surface Marks & Curved Flag Parity
- **`PulserRibbon` Impact Scorch (`ClientSpawnRandomCurvedSpriteAndMark` `0x10017ef0`)**: OG projects a media `0x14` surface mark (`radius = 16.0`, `flags = 0x12`) at the hit point when `g_nEngine_frame_counter % 3 != 0`; `PulserRibbon` in `ShineNative` currently draws only the curved Bezier ribbon.
- **Curved Sprite Flags (`ClientUpdateCurvedSpriteEffect` `0x10013670`, `ClientDrawCurvedSpriteSegments` `0x10013ad0`)**: Support flag `0x1000` (repeating `u` scale along segments) and `0x2` / `0x10` sinusoidal/pulse modulation.

## 3. Third-Person Bot/Player Weapon & Hit Effects
- **Remote/Bot Muzzle Flash & Shell Ejection (`ClientPlayWeaponFireEffects` `0x10015fb0`, `ClientEjectShotgunShellCasing` `0x100163d0`, `ClientEjectBulletShellCasing` `0x10016810`)**: Bots currently fire tracers/projectiles without ejecting `Cartridge.smd` casings or emitting muzzle `dlight` / `SonicPreShot.ses` sprites.
- **Bot Death/Pain Visuals (`ClientDispatchSnapshotEvent` `0x43`/`0x44`)**: Wire third-person pain flinch and death animation states/sound variants matching OG snapshot events.

## 4. Remaining Brush & Trigger Entity Callers
- **Additional Movers & Triggers**: Support `func_door_rotating` (`StartDoorMotionTowardFirstEndpoint` `0x10070330` / `SetEntityAreaPortalState`), `func_plat`, `func_train`, `trigger_hurt`, and `trigger_push` entity classes in `LoadedMap`.
