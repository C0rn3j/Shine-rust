# Player Models & Audio Next Handoff

Connected gameplay/model/audio parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Third-person local player model & team skins (`player_model`, `player_team_texture_name`)**:
   - Load the player's selected `sess.player_model` (`baster`, `lr300`, etc.) for third-person rendering instead of falling back to the first bot model, with team skin selection in Team/CTF/Domination/Assault.

2. **Robotic vs human footsteps & death/gib sounds (`SpawnPlayerFootstepOrModelEvent` `0x10116c00`, `ClientDispatchSnapshotEvent` `0x56`)**:
   - Emit robotic vs human footsteps (`0x60`/`0x61`) for `lr300` players/bots and play `gib_sound` / death variants on player death/gib.

3. **Manual weapon drop & holster (`DropAndHolsterPlayerWeapon` `0x10114ab0`)**:
   - Reverse `DropAndHolsterPlayerWeapon` (`0x10114ab0`) in `/ShineEng.dll` and wire a keybind/command to drop the active weapon with remaining ammo in `ShineNative`.
