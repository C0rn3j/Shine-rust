# Gameplay & Polish Next Handoff (Completed)

Implemented and verified with Ghidra annotations saved to `/ShineEng.dll` and `/RendOGL.dll`:

1. **Advanced Graphics (`Lens Flares`, `Portals`)**:
   - **Ghidra (`/RendOGL.dll`)**: Reversed `ProcessLeadingPortalSurfaces` (`0x2004b3a0`, returns `0` immediately when `r_NoPortals` `DAT_200a4b60 != 0`) and `RenderGlobalSunFlareElements` (`0x20071d40`); added plate comment and saved `/RendOGL.dll`.
   - **`ShineNative`**: Enabled `Portals` and `Lens Flares` in `AdvancedGraphicsSettings` UI (`src/frontend/sdl3_window.rs`), added `RenderOptions::portals` / `RenderOptions::lens_flares` (`src/frontend/map_view.rs`), and wired `clusters_visible_with_portals(cam_pos, mark.origin, opts.portals)`.

2. **Demo playback & Profiles UI (`Demos [DMWnd]`, `Profiles [AboutWnd]`)**:
   - **Ghidra (`/ShineEng.dll`)**: Created and decompiled `UIOnDemoPlayClicked` (`0x10030be0`, dispatches `play %s` / `timedemo %s`) and `UIOnDemoDeleteClicked` (`0x10030c60`, renamed from `UIOnDemoTimedemoClicked`; deletes selected `.sdm` and calls `UIRefreshDemoFileList`). Added plate comments and saved `/ShineEng.dll`.
   - **`ShineNative`**: Added interactive `.sdm` demo row buttons and click-to-play (`self.start_demo(&path)`) in `Demos [DMWnd]` (`selected_button == Some(3)` in `src/frontend/sdl3_window.rs`); `Profiles [AboutWnd]` (`selected_button == Some(4)`) was already interactive.

3. **Client `cg_BrassTrail` & `cl_IdentityTarget` health display**:
   - **`ShineNative`**: Added `RenderOptions::brass_trail` and `SmokeGrey0_sp` (`radius = 5.0`, `life = 0.5s`, `alpha = 0.4` every `0.06s`) emission for `DebrisKind::Cartridge` in `src/frontend/map_view.rs` matching `ClientUpdateTrajectoryTrailEffects` (`0x10007f60`). Updated `aimed_bot_index` to return `bot.health` and formatted `target_player_hint` as `"{health} | {name}"` matching `ClientDrawTargetPlayerNames` (`0x10022140`).
