# Bot & Multiplayer Parity Next Handoff

Connected gameplay/model/audio parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Player model & skin selection (`UILoadSkinDefinitions` `0x10036490`, `skins.ini`, `Shine.ini`)**:
   - Reverse how `skins.ini` (`TotalSkins`, `Skin%i`, `Model`, `Color`, `Effector`) and `[Player]` in `Shine.ini` persist and select the local player's character model (`baster`, `lr300`, `cat`, `ron`, etc.) and team/color, and expose selection in `ShineNative` instead of hardcoding `b"baster"`.

2. **Player gibs & corpse physics on death (`PlayerDie` `0x10116d40`, `SpawnPlayerCorpseAndResetModel` `0x10117567`, `gibs/gib1..9.smd`)**:
   - Reverse `ClientSpawnRandomizedModelFragments` and `SpawnPlayerCorpseAndResetModel` (`0x10117567`) in `/ShineEng.dll`, and spawn gib fragments / death corpses on `health <= -40` or normal death in `ShineNative`.

3. **Water entry/exit/underwater & ladder sound parity (`ClientPrecacheGameMedia` `0x31`-`0x34`, `0x3d`, `0x24`-`0x26`)**:
   - Reverse `CCObject::mfUpdateStepSound` / water-level transition audio triggers in `/ShineEng.dll` and wire `water_in.wav`, `water_out.wav`, `player_underwater.wav`, `stepladder.wav`, and `stepslosh.wav` consistently in `ShineNative`.
