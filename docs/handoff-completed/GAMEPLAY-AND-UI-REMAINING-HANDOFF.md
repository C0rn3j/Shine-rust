# Gameplay & UI Remaining Handoff (Completed)

Implemented and verified with Ghidra annotations saved to `/ShineEng.dll` and `/RendOGL.dll`:

1. **Remaining Game Options toggles (`Target ID`, `Bullet Marks`, `Always Run`, `Simple Items`)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientDrawTargetPlayerNames` (`0x10022140`, `cl_IdentityTarget` at `DAT_1016e730`), `ClientProjectSurfaceMark` (`0x1000ad30`, `cg_NoMarks` at `DAT_1016a6c8`), `ClientRenderAndExpireMarks` (`0x1000b200`, `cg_NoMarks` at `DAT_1016a6c8`), `ClientQueueWeaponMediaObject` (`0x1000a0c0`, `cg_IconItems` at `DAT_1016a5b0`), and `ClientInputBuildUserCommand` (`0x1001c340`, `cl_alwaysrun`). Added plate comments and saved `/ShineEng.dll`.
   - **`ShineNative`**: Enabled rows `0`, `1`, `3`, `5` in `GameOptionsSettings` (`src/frontend/sdl3_window.rs`); gated `target_player_hint` on `self.game_options.target_id`; wired `always_run` via `self.game_options.always_run ^ shift_held`; gated `surface_marks` rendering on `RenderOptions::bullet_marks`; and added 2D billboarded pickup icons for `RenderOptions::simple_items` (`src/frontend/map_view.rs`).

2. **Advanced Graphics toggles (`Dynamic Lights`, `Model Lighting`, `Mip-mapping`, `World Detail`)**:
   - **Ghidra (`/RendOGL.dll`)**: Reversed `RenderGlobalSunFlareElements` (`0x20071d40`, `r_SunFlares` / `g_nEnable_sun_flare`), added plate comment, and saved `/RendOGL.dll`.
   - **`ShineNative`**: Enabled `Dynamic Lights`, `Model Lighting`, `Mip-mapping`, and `World Detail` (`High`/`Medium`/`Low`) in `AdvancedGraphicsSettings` UI (`src/frontend/sdl3_window.rs`), wired `RenderOptions::model_lighting` for pickup shading (`src/frontend/map_view.rs`), and wired `Mip-mapping` to `map.set_texture_filter(...)`. (`Lens Flares`, `Bump-mapping`, `Portals`, `Compressed Textures`, `Anisotropic Filter`, `Trees`, `Enhanced Shadows`, and `Hardware Lights` remain for the next pass.)

3. **Player Setup name editing & skin color (`PSEPN`, `SavePlayerSetupSettings`, `cl_color`)**:
   - Added clickable `Name:` inline editing (`player_name_editing` with Backspace, printable ASCII, Enter/Escape commit to `player.ini`) in `settings_sub == Some(4)` and `cl_color <int>` console command in `src/frontend/sdl3_window.rs`.
