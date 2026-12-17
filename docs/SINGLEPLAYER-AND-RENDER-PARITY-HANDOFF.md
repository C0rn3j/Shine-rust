# Singleplayer & Render Parity Handoff

Connected singleplayer, rendering, and UI parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative` (excluding multiplayer features):

1. **Remaining Advanced Graphics backend effects (`Bump-mapping`, `Compressed Textures`, `Enhanced Shadows`, `Hardware Lights`)**:
   - Reverse `r_UseBumpmap`, `r_CompressTextures`, `r_StencilShadows` / `Enhanced Shadows`, and `r_HWLights` in `/RendOGL.dll` and wire their visual effects or hardware capability gates in `ShineNative`.

2. **Demo playback HUD & `DMWnd` delete/timedemo checkbox**:
   - Add a `Timedemo` toggle and `Delete` action to `Demos [DMWnd]` (`selected_button == Some(3)` in `src/frontend/sdl3_window.rs`), matching `UIBuildDemoWindow` (`0x10030cb0`) and `UIOnDemoDeleteClicked` (`0x10030c60`), plus a demo playback HUD indicator.

3. **Multiplayer LAN/Master server browser & connect (`MultiWnd`, `connect <host:port>`) [Deferred]**:
   - Deferred until multiplayer work is requested.
