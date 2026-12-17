# Gameplay & Polish Next Handoff

Connected rendering, UI, and gameplay parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative`:

1. **Remaining Advanced Graphics toggles (`Lens Flares`, `Portals`, `Bump-mapping`, `Texture Quality`, `Mip-Map Quality`, `Texture Filtering`, `Anisotropic Filter`)**:
   - Reverse sun flare config loading (`RenderGlobalSunFlareElements` `0x20071d40`), portal toggling (`ProcessLeadingPortalSurfaces` `0x2004b3c6` / `r_NoPortals`), and texture filtering/detail options in `/RendOGL.dll` and wire the remaining `AdvancedGraphicsSettings` rows in `ShineNative`.

2. **Demo playback & Profiles UI (`Demos [DMWnd]`, `Profiles [AboutWnd]`)**:
   - Reverse `DMWnd` (`.sdm` demo selection/playback launch) and `AboutWnd` / `ProfileWnd` (profile switching/creation/deletion) in `/ShineEng.dll` and wire interactive selection in `ShineNative` (`src/frontend/sdl3_window.rs`).

3. **Client `cg_BrassTrail` & `cl_Predict` / `v_ViewBob` polish**:
   - Reverse `cg_BrassTrail` (`0x10169e98`, shell casing smoke trail gating in `ClientUpdateTrajectoryTrailEffects` `0x10007f60`) and `cl_IdentityTarget` health display (`%i|%s`) in `/ShineEng.dll` and align `ShineNative`.
