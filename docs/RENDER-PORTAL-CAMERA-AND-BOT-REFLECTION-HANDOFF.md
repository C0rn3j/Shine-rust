# Render Portal Camera and Bot Reflection Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTAL-CAMERA-AND-ENTITY-REFLECTION-HANDOFF.md` have been investigated and updated:
- **View State & Mirror Viewmodel Suppression (`RenderViewAndCollectVisibleScene` `0x20057030`)**:
  - Verified `RenderViewAndCollectVisibleScene` (`0x20057030`) preserves `g_OGLSavedViewState` only when `(dwFlags & 5) == 0` (outside mirror/portal `& 1` and secondary `& 4` views).
- **Dynamic Entities Inside Mirror Reflections (`src/frontend/map_view.rs`)**:
  - Added torch (`self.torch_model`) and spinning 3D pickup (`self.pickup_models` when `!opts.no_mesh_model && !opts.simple_items`) rendering inside the mirror reflection stencil pass in `LoadedMap::render`, while keeping the first-person weapon viewmodel hidden per `SelectCullAndQueueMeshModel` (`0x2000e070`).
- **Console Cvar Query (`src/frontend/sdl3_window.rs`)**:
  - Added `Sdl3Window::query_renderer_cvar` so entering any bare `r_*` cvar name in the in-game console prints `"<cvar>" is "<value>"`.

## Connected Items Still Partial or Unimplemented
1. **Portal-Camera Surfaces (`dwFlags & 0x20 != 0` in `BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`) & Recursive Portals (`opts.portals_recursive`)**
   - Extend the mirror reflection pass in `LoadedMap::render` (`src/frontend/map_view.rs`) to also support portal-camera surfaces (`aOld_origin` / `aOld_angles` + time-based rotation) and recursive portal-inside-portal depth up to 3 when `opts.portals_recursive` is enabled.

2. **Bots & Local Third-Person Player Inside Mirror Reflections**
   - Draw bots (`self.bots`) and `opts.third_person_player` inside the mirror reflection stencil pass in `LoadedMap::render` (`src/frontend/map_view.rs`).

3. **Renderer `Shine.ini` Save-Back on Exit / Console Change**
   - Persist modified `[Render]` cvars back to `Shine.ini` when changed via the in-game console if `Shine.ini` is writable.
