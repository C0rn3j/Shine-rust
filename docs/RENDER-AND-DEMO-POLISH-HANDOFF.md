# Render & Demo Polish Handoff

Connected rendering, demo, and gameplay parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative`:

1. **Sun flare rendering & remaining Advanced Graphics rows (`Bump-mapping`, `Compressed Textures`, `Anisotropic Filter`, `Enhanced Shadows`, `Hardware Lights`, `Trees`, `Mip-Map Quality`, `Texture Quality`, `Texture Filtering`, `Sky Quality`)**:
   - Reverse sun flare geometry/effector parsing (`CEffector::mfCompileSunFlares`, `RenderGlobalSunFlareElements` `0x20071d40`) in `/RendOGL.dll` and implement 3D sun flare rendering gated by `RenderOptions::lens_flares` in `src/frontend/map_view.rs`.

2. **Demo recording (`record` / `stop`) & timedemo (`timedemo`)**:
   - Reverse `ClientStartDemoRecording` / `ClientStopDemoRecording` (`0x1001b2b0` / `0x1001b520` / `ClientPlayDemoCommand` in `ClientInitialize` `0x1001a080`) in `/ShineEng.dll` and add `timedemo` / demo HUD progress in `ShineNative`.

3. **Console `cg_brassTrail`, `cg_nomarks`, `cg_noshadows`, `cg_nosplash`, `cg_smoketrail`, `cl_autoswitch`, `cl_identitytarget` cvars**:
   - Expose console commands/cvar setters in `execute_console_line` (`src/frontend/sdl3_window.rs`) for runtime toggling and persisting `game_options.ini`.
