# Gameplay & UI Remaining Handoff

Connected gameplay, UI, and rendering parity items to reverse in `/ShineEng.dll` (and `/RendOGL.dll` where applicable) and implement in `ShineNative`:

1. **Remaining Game Options toggles (`Target ID`, `Bullet Marks`, `Always Run`, `Simple Items`)**:
   - Reverse `[Client] identitytarget` (`cl_identitytarget` HUD target name/health), `[ClientGame] nomarks` (`cg_nomarks` surface mark suppression), `[Client] alwaysrun` (`cl_alwaysrun` + Shift walk/run inversion), and `[ClientGame] iconitems` (`cg_iconitems` 2D icon items) in `/ShineEng.dll` and wire rows `0`, `1`, `3`, `5` in `GameOptionsSettings` (`src/frontend/sdl3_window.rs` and `src/frontend/map_view.rs`).

2. **Remaining Advanced Graphics toggles (`Lens Flares`, `Bump Mapping`, `Portals`, `Dynamic Lights`, `Model Lighting`, `Mip Mapping`, `World Detail`)**:
   - Reverse `[Render] SunFlares`, `UseBumpmap`, `NoPortals`, `DynamicLights`, `nolightcalc`, and `usemipmapping` in `/ShineEng.dll` / `/RendOGL.dll` and wire the remaining `AdvancedGraphicsSettings` rows in `ShineNative`.

3. **Player Setup name editing & skin color (`PSEPN`, `SavePlayerSetupSettings`, `cl_color`)**:
   - Allow editing the player name directly in `settings_sub == Some(4)` (currently only via console `name <val>`) and applying `[Client] color` skin selection/tinting matching `SavePlayerSetupSettings` (`0x10036650`).
