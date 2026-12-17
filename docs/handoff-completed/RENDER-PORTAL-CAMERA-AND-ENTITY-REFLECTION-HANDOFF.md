# Render Portal Camera and Entity Reflection Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTAL-CAMERA-AND-PLAYER-REFLECTION-HANDOFF.md` have been investigated and updated:
- **Texture Environment & Multi-Texture Combiner Parity (`SetTextureEnvironmentModeCached` `0x20080c80`)**:
  - Verified `SetTextureEnvironmentModeCached` (`0x20080c80`) mode mapping (`0=GL_MODULATE`, `4/5=GL_COMBINE_EXT GL_ADD`, `6=GL_ADD`, `default=GL_DECAL`) against `ShineNative`'s `GL_MODULATE` and `GL_COMBINE` (`GL_INTERPOLATE`) multi-layer passes in `src/frontend/map_view.rs`.
- **Console Variable Runtime Sync**:
  - Wired 22 `r_*` renderer cvars (`r_nodraw`, `r_drawworld`, `r_nocull`, `r_lockpvs`, `r_showlines`, `r_shownormals`, `r_fullbright`, `r_nobindtextures`, `r_nomeshmodel`, `r_portalsrecursive`, `r_twopartfog`, `r_smoothdlights`, `r_skyalways`, `r_ambientlightscale`, `r_directlightscale`, `r_wavescale`, `r_znear`, `r_zfar`, `r_coronafade`, `r_meshmodellodbias`, `r_detaildistance`, `r_detailscale`) into the in-game console handler in `src/frontend/sdl3_window.rs`.

## Connected Items Still Partial or Unimplemented
1. **Portal-Camera Surfaces (`dwFlags & 0x20 != 0` in `BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`) & Recursive Portals (`opts.portals_recursive`)**
   - Extend the mirror reflection pass in `LoadedMap::render` (`src/frontend/map_view.rs`) to also support portal-camera surfaces (`aOld_origin` / `aOld_angles` + time-based rotation) and recursive portal-inside-portal depth up to 3 when `opts.portals_recursive` is enabled.

2. **Dynamic Entities (Pickups, Bots, Local Player) Inside Mirror Reflections**
   - Draw pickups, bots, and the third-person player model inside the mirror reflection stencil pass in `LoadedMap::render` (`src/frontend/map_view.rs`), while keeping the first-person weapon viewmodel hidden (`g_OGLViewState.dwFlags & 1 != 0` check in `SelectCullAndQueueMeshModel` `0x2000e070`).

3. **Console Cvar Query & `Shine.ini` Save-Back**
   - Support querying bare `r_*` cvar names in the in-game console (printing current values) and persisting runtime cvar changes if needed.
