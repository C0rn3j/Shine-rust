# Assault & World Interaction Next Handoff

Connected gameplay/HUD/rendering parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Assault mode (`item_assault`, `assault_flagtouch` `0x100065c0`, `0x100063d0`)**:
   - Reverse `0x100063d0` and `0x100065c0` in `/ShineEng.dll` and implement Assault objective touch/capture, team scoring, and announcements in `ShineNative`.

2. **Domination 3D control-point markers & bot AI (`TeamControlPointHandleTouch` `0x1006bc80`)**:
   - Render `level/bluemark.smd` / `level/redmark.smd` + team dynamic lights (`radius = 300.0`) at `team_cpoint` locations and steer Domination bots toward uncaptured/enemy points.

3. **Directional damage camera roll (`ClientComputeDirectionalViewResponse` `0x100118f0`)**:
   - Apply `damage_view_kick.1` (`flDamage_roll`) to the OpenGL camera roll matrix in `LoadedMap::render` alongside the pitch kick.
