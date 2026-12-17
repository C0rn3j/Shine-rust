# Render Mirror Pass and LOD Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTAL-PASS-AND-STATS-HANDOFF.md` have been investigated and updated:
- **Mesh Model LOD Bias & `r_NoMeshModel` (`SelectCullAndQueueMeshModel` `0x2000e070`, `g_cvar_r_NoMeshModel` `0x200a4e98`, `g_cvar_r_MeshModelLodBias` `0x200a4e70`)**:
  - Renamed `g_cvar_r_NoMeshModel` (`0x200a4e98`, default `"0"`) and annotated `SelectCullAndQueueMeshModel` (`0x2000e070`): skips when `r_NoMeshModel != 0` or viewmodel (`dwFlags & 0x800`) with `g_nRender_hand == 0` or inside a portal/mirror pass (`g_OGLViewState.dwFlags & 1 != 0`); selects LOD via `ftol(dist / r_MeshModelLodBias)`.
  - Wired `RenderOptions.{mesh_model_lod_bias, no_mesh_model}` in `src/frontend/map_view.rs` and `[Render] {MeshModelLodBias, NoMeshModel}` in `src/frontend/sdl3_window.rs`, gating 3D pickup and first-person weapon viewmodel rendering when `opts.no_mesh_model` is enabled.
- **Render Stats (`"****** OpenGL Driver Stats ******"` `0x200ac694`)**:
  - Verified `0x200ac694` is logged once during `InitializeWindowsOpenGLRenderer` (`0x2007b87b`); `ShineNative` exposes `scr_drawfps` and `DisplaySettings.show_fps` in `src/frontend/sdl3_window.rs`.

## Connected Items Still Partial or Unimplemented
1. **Live Mirror / Portal View Pass (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00` + `RenderPortalViewAndSurfaces` `0x20075380`)**
   - Implement stencil-masked reflected/portal camera rendering with oblique clip plane (`GL_CLIP_PLANE0`) in `LoadedMap::render` for portal-class surfaces (`MirrorN03`, etc.) gated by `opts.portals` and `opts.portals_recursive` (max depth 3).

2. **`.smd` LOD Chain Loading (`SelectCullAndQueueMeshModel` `0x2000e070`)**
   - Load secondary `.smd` LOD meshes (`_lod1` / chain at `model + 0x174`) when available and select by `floor(distance / opts.mesh_model_lod_bias)`.

3. **BSP Occlusion & Frustum Culling (`OccludeBspWorld` `0x20048ab8`, `r_NoCull`)**
   - Reverse `r_NoCull` and frustum plane culling in `OccludeBspWorld` (`0x20048ab8`) against `ShineNative`'s per-surface draw loop.
