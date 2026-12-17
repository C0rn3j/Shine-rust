# Network & Advanced Render Handoff

Connected rendering, demo, and multiplayer parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative`:

1. **Remaining Advanced Graphics rows (`Bump-mapping`, `Compressed Textures`, `Anisotropic Filter`, `Enhanced Shadows`, `Hardware Lights`, `Trees`, `Mip-Map Quality`, `Texture Quality`, `Texture Filtering`, `Sky Quality`)**:
   - Reverse `r_Trees`, `r_Texture_Filter_Anisotropic` (`0x200a5030`), `r_BumpMapping`, and `r_SkyQuality` in `/RendOGL.dll` and wire the remaining `AdvancedGraphicsSettings` rows in `ShineNative`.

2. **Demo recording (`record` / `recordclient` / `stop`)**:
   - Reverse `ClientRecordDemoCommand` (`0x1001b2b0`), `recordclient` (`0x1001b520`), and `ClientStopDemoRecording` in `/ShineEng.dll` and implement `.sdm` demo recording in `ShineNative`.

3. **Multiplayer LAN/Master server browser & connect (`MultiWnd`, `connect <host:port>`)**:
   - Reverse `UIBuildMultiplayerWindow` / server query packet handling in `/ShineEng.dll` and wire interactive server connect in `ShineNative`.
