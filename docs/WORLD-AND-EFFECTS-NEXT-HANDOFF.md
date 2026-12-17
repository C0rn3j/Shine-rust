# World & Effects Next Handoff

Connected gameplay/camera/audio parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Weapon drop on death (`SpawnDroppedItemEntity` / `DropWeapon`)**:
   - Reverse player/bot weapon drop on death in `/ShineEng.dll` and spawn dropped weapon pickups in `ShineNative`.

2. **Third-person held weapon & death camera (`ClientCalculateThirdPersonCamera` `0x10014cf0`, `aStats[8]`)**:
   - Attach the held weapon model to the player's `weapon_bone` in third-person rendering and add a brief death-cam delay looking toward the killer (`aStats[8]`) before respawning.

3. **Player footstep cadence & tactical stealth (`ClientDispatchPlayerStateSnapshotEvents` / `nBob_cycle`)**:
   - Align footstep triggers with `nBob_cycle` half-cycle crossings and tactical walk/crouch silence in `/ShineEng.dll`.
