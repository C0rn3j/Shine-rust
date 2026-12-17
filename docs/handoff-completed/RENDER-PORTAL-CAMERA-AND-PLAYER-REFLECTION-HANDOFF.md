# Render Portal Camera and Player Reflection Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTAL-CAMERA-AND-CULL-HANDOFF.md` have been investigated and updated:
- **BSP Frustum Culling & `r_NoCull` (`TraverseVisibleBspWithoutDynamicLights` `0x200483b0`, `g_cvar_r_NoCull` `0x200a43f8`)**:
  - Implemented world-space 4-plane frustum AABB culling (`frustum_planes_world`, `aabb_outside_frustum`) on static opaque/cutout world surfaces in `LoadedMap::render` (`src/frontend/map_view.rs`), with unit test `frustum_aabb_culling_rejects_behind_and_outside_bounds`.
  - Wired `RenderOptions.no_cull` (`[Render] NoCull` in `src/frontend/sdl3_window.rs`) to bypass frustum culling when enabled.
- **Renderer Debug & Profile Cvars (`g_cvar_r_DrawWorld` `0x200a4420`, `g_cvar_r_NoDraw` `0x200a47b8`)**:
  - Renamed `g_cvar_r_DrawWorld` (`0x200a4420`, default `"1"`) and `g_cvar_r_NoDraw` (`0x200a47b8`, default `"0"`); verified `RenderWorldFrame` (`0x20058370`) skips 3D world rendering when `r_DrawWorld == 0` and `EndEffectorRenderBuffers` (`0x2007450d`) skips batch submission when `r_NoDraw != 0`.
  - Wired `RenderOptions.{draw_world, no_draw}` from `[Render] {DrawWorld, NoDraw}` in `src/frontend/sdl3_window.rs` and `src/frontend/map_view.rs`.
- **Mirror Reflection Lighting**:
  - Added static lightmap modulation (`Pass 2`) inside the mirror reflection stencil pass in `src/frontend/map_view.rs`.

## Connected Items Still Partial or Unimplemented
1. **Portal-Camera Surfaces (`dwFlags & 0x20 != 0` in `BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`) & Recursive Portals (`opts.portals_recursive`)**
   - Extend the mirror reflection pass in `LoadedMap::render` to also support portal-camera surfaces (`aOld_origin` / `aOld_angles` + time-based rotation) and recursive portal-inside-portal depth up to 3 when `opts.portals_recursive` is enabled, plus dynamic entities (pickups/bots/local third-person player) inside mirror reflections.

2. **Texture Environment & Multi-Texture Combiner Parity (`SetTextureEnvironmentModeCached` `0x20080c80`)**
   - Verify `GL_MODULATE` / `GL_ADD` / `GL_DECAL` / `GL_REPLACE` env mode transitions across multi-layer `.ses` shaders in `LoadedMap::render`.

3. **Console Variable Runtime Sync (`VisitRendererConsoleVariables`)**
   - Allow runtime console commands (`r_NoDraw`, `r_DrawWorld`, `r_NoCull`, `r_LockPVS`, `r_ShowLines`, `r_ShowNormals`, `r_FullBright`) in `ShineNative`'s in-game console (`sdl3_window.rs`), not only via `Shine.ini` at startup.
