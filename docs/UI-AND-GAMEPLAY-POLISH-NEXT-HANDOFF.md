# UI & Gameplay Polish Next Handoff

Connected UI, player setup, and gameplay parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **In-menu Player Setup (model/color/name) & `[Client]` persistence (`UIBuildPlayerSetupWindow` `0x10036b40`, `skins.ini`, `Shine.ini`)**:
   - Reverse `UIBuildPlayerSetupWindow` (`0x10036b40`) and `UIUpdateSkinEffectorPreview` (`0x100367b0`) in `/ShineEng.dll` and add a Player Setup submenu / selector in `ShineNative` that reads `skins.ini` and persists `[Client] name`, `model`, and `color`.

2. **Player corpse entities on non-gib death (`PlayerDie` `0x10116d40`, `CommitPlayerEntityRespawnState` `0x10116c50`)**:
   - Reverse how dead player corpses remain in-world with their final death animation frame until respawn/removal (`CommitPlayerEntityRespawnState`) and render dead player/bot corpses in `ShineNative` instead of disappearing immediately.

3. **Bot water/ladder surface sound emission & drowning (`BotActor`, `ClientUpdateMovementSurfaceSounds` `0x1000d320`)**:
   - Emit spatialized bot footstep/wade/ladder/water-entry sounds and bot drowning damage when bots traverse water or ladders in `ShineNative`.
