# Singleplayer & Render Parity Handoff (Completed)

## Completed & Verified

1. **Remaining Advanced Graphics backend effects (`Bump-mapping`, `Compressed Textures`, `Enhanced Shadows`, `Hardware Lights`)**:
   - **Ghidra (`/RendOGL.dll`)**:
     - Named `g_nCvar_r_HWLights` (`0x200a4728`), `g_nCvar_r_CompressTextures` (`0x200a4750`), and `g_nLast_stencil_shadow_frame` (`0x204bded8`).
     - Added plate comments on `DrawStencilShadowFullscreenOverlay` (`0x20076670`) and `EndEffectorRenderBuffersWithHardwarePasses` (`0x20073ce0`).
     - Reversed `OpenGLDetectExtensionsAndHardwareEffectorModes` (`0x2005f020`), `BuildAndRenderStencilShadowVolume` (`0x200762a0`), and `QueueSmdBoneRenderElements` (`0x2001a6e0`).
   - **`ShineNative`**:
     - Requested stencil buffer (`SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, stencil_bits.max(8))`) in `src/frontend/sdl3_window.rs`.
     - Added `enhanced_shadows`, `bump_mapping`, `compressed_textures`, and `hw_lights` to `RenderOptions` (`src/frontend/map_view.rs`), enabled all 4 toggles in `AdvancedGraphicsSettings` UI and click handler, and implemented two-pass stencil shadow volumes (`collect_stencil_silhouette_edges` + `GL_INCR`/`GL_DECR` + `0.6` fullscreen `GL_NOTEQUAL` darkening overlay) plus `hw_lights` and `bump_mapping` model lighting modulation.

2. **Demo playback HUD & `DMWnd` delete/timedemo checkbox**:
   - **Ghidra (`/ShineEng.dll`)**:
     - Reversed `ClientDrawDemoAndConnectionStatus` (`0x10021080`), `ClientTimeDemoCommand` (`0x1001bb30`), `UIBuildDemoWindow` (`0x10030cb0`), `UIOnDemoPlayClicked` (`0x10030be0`), and `UIOnDemoDeleteClicked` (`0x10030c60`).
     - Named `g_nDemo_recording` (`0x101ec598`), `g_nDemo_playing` (`0x101ec59c`), `g_nDemo_timedemo` (`0x101ec5a0`), `g_nTimedemo_frame_count` (`0x101ec5ac`), `g_pUI_demo_list` (`0x1029cb94`), `g_pUI_demo_timedemo_checkbox` (`0x1029ca54`), `g_pUI_demo_play_button` (`0x1029cbb4`), and `g_pUI_demo_delete_button` (`0x1029cbb0`); added plate comments on `0x10021080` and `0x10030cb0`.
   - **`ShineNative`**:
     - Updated `DMWnd` (`selected_button == Some(3)` in `src/frontend/sdl3_window.rs`) with selectable demo rows, `Timedemo` checkbox, `Play` button, and `Delete` button (`std::fs::remove_file` + list refresh).
     - Added `ClientDrawDemoAndConnectionStatus` HUD lines during demo recording (`Recording demo file "..."...` / `File size: ... kb`) and demo/timedemo playback (`Playback demo file "..."...` / `Current frame: ... Avg. FPS: ...`).
