# Render Portal Camera and Culling Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-MIRROR-PASS-AND-LOD-HANDOFF.md` have been investigated and updated:
- **Live Mirror Reflection Pass (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00` + `RenderPortalViewAndSurfaces` `0x20075380`)**:
  - Implemented stencil-masked planar mirror reflection in `LoadedMap::render` (`src/frontend/map_view.rs`) for `Mirror*` surfaces (`is_mirror: true`, e.g. `MirrorN03`), clearing depth inside the mirror stencil mask, applying the world-space reflection matrix (`refl`), flipping `glFrontFace(GL_CW)`, enabling `GL_CLIP_PLANE0` on the mirror plane, and drawing opaque/cutout world geometry before restoring state.
- **`.smd` LOD Chain Loading (`SelectCullAndQueueMeshModel` `0x2000e070`)**:
  - Verified shipped `NMG/HTT/Data` contains no `*lod*` model files; `.smd` LOD chains (`+0x174`) are unused in shipped HTT assets.
- **BSP Occlusion & Frustum Culling (`OccludeBspWorld` `0x200489f0`, `TraverseVisibleBspWithoutDynamicLights` `0x200483b0`, `g_cvar_r_NoCull` `0x200a43f8`)**:
  - Renamed `g_cvar_r_NoCull` (`0x200a43f8`, default `"0"`) and verified `TraverseVisibleBspWithoutDynamicLights` tests BSP node `bounds_min`/`bounds_max` against the 4 frustum planes (`g_OGLViewState.aFrustum_planes[0..3]`) unless `r_NoCull != 0`.

## Connected Items Still Partial or Unimplemented
1. **Portal-Camera Surfaces (`dwFlags & 0x20 != 0` in `BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`) & Recursive Portals (`opts.portals_recursive`)**
   - Extend the mirror reflection pass in `LoadedMap::render` to also support portal-camera surfaces (`aOld_origin` / `aOld_angles` + time-based rotation) and recursive portal-inside-portal depth up to 3 when `opts.portals_recursive` is enabled, plus lightmap/player/pickup rendering inside mirrors.

2. **BSP Frustum Culling & `r_NoCull` (`TraverseVisibleBspWithoutDynamicLights` `0x200483b0`)**
   - Wire `RenderOptions.no_cull` (`[Render] NoCull`) and per-surface/BSP-node frustum culling in `LoadedMap::render` (`src/frontend/map_view.rs`).

3. **Renderer Debug & Profile Cvars (`r_NoDraw`, `r_Clear`, `r_DrawWorld`)**
   - Reverse `r_NoDraw` (`0x200a53xx`), `r_DrawWorld` (`0x200a55xx`), and `r_Clear` in `RendOGL.dll` and verify `ShineNative` world/clear pass parity.
