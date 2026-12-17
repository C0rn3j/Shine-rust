# Render Portal Recursion and Post-Processing Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTAL-CAMERA-AND-BOT-REFLECTION-HANDOFF.md` have been investigated and updated:
- **Bots & Local Third-Person Player Inside Mirror Reflections (`src/frontend/map_view.rs`)**:
  - Added posed `opts.third_person_player` and `self.bots` (alive and dying) rendering inside the mirror reflection stencil pass in `LoadedMap::render`.
- **Renderer `Shine.ini` Save-Back (`ShutdownWindowsOpenGLRenderer` `0x2007bf50`, `VisitRendererConfigurationWithLocalCallbacks` `0x20055d00`)**:
  - Verified `ShutdownWindowsOpenGLRenderer` invokes `VisitRendererConfigurationWithLocalCallbacks()` when shutting down cleanly (`param_2 != 0`).
  - Added `Sdl3Window::save_render_cvars_to_shine_ini` and the `writeconfig` in-game console command in `src/frontend/sdl3_window.rs` to write `[Render]` cvars to `Shine.ini`.

## Connected Items Still Partial or Unimplemented
1. **Portal-Camera Surfaces (`dwFlags & 0x20 != 0` in `BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`) & Recursive Portals (`opts.portals_recursive`)**
   - Extend the mirror reflection pass in `LoadedMap::render` (`src/frontend/map_view.rs`) to also support portal-camera surfaces (`aOld_origin` / `aOld_angles` + time-based rotation) and recursive portal-inside-portal depth up to 3 when `opts.portals_recursive` is enabled.

2. **Environmental / Underwater View Distortion & Flash Overlay (`DrawViewEnvironmentalOverlay` `0x20058370` callee)**
   - Reverse `DrawViewEnvironmentalOverlay` in `RendOGL.dll` and compare underwater tint/warp and damage/pickup screen flash against `ShineNative`.

3. **2D Orthographic HUD & Console Font Parity (`SetOrthographic2DViewport`)**
   - Reverse `SetOrthographic2DViewport` and `MeasureAndWrapFontText` in `RendOGL.dll` and verify 2D HUD scaling and wrapping in `ShineNative`.
