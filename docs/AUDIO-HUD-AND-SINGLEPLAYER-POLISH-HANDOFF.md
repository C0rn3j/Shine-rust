# Audio, HUD & Singleplayer Polish Handoff

Connected singleplayer, HUD, audio, and rendering parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative` (avoid implementing multiplayer features):

1. **In-game Tab Scoreboard & Match Timer / End-of-Match Summary**:
   - Reverse `ClientDrawScoreboard` / `ClientDrawGameRulesStatus` in `/ShineEng.dll` and wire `Tab` scoreboard overlay + match timer / frag-limit end-of-match summary in `ShineNative`.

2. **Audio Settings (`3D Sound`, `Reverse Stereo`, `CD Audio`) & Ambient/3D Spatialization**:
   - Reverse `UISaveAudioSettings` / `Snd_UpdateListener` in `/ShineEng.dll` and wire the remaining `AudioSettings` toggles (`sound_3d`, `reverse_stereo`, `cd_audio`) and distance/panning attenuation in `ShineNative`.

3. **Weapon & Pickup HUD Polish (Ammo/Weapon Selection Wheel & Damage Direction Indicator)**:
   - Reverse `ClientDrawWeaponBar` / `ClientDrawDamageIndicator` in `/ShineEng.dll` and add the weapon bar highlight on switch plus directional damage flash in `ShineNative`.
