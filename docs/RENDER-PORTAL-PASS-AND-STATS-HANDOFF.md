# Render Portal Pass and Stats Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTALS-AND-SHADER-MODES-HANDOFF.md` have been investigated and updated:
- **PVS Locking (`g_cvar_r_LockPVS` `0x200a4f60`)**:
  - Verified `UpdateBspPotentialVisibility` (`0x20048720`) freezes PVS cluster stamp updates when `r_LockPVS != 0`.
  - Wired `RenderOptions.lock_pvs` (`[Render] LockPVS` in `src/frontend/sdl3_window.rs`) and `LoadedMap::locked_pvs_pos` in `src/frontend/map_view.rs`.
- **Light Sampling Debug Info (`g_cvar_r_ShowLightInfo` `0x200a4538`) & Shader Stage Vertex Colors (`GenerateShaderStageVertexColors` `0x2004a2d0`)**:
  - Renamed `g_cvar_r_ShowLightInfo` (`0x200a4538`) and annotated `SampleWorldAndDynamicLightingAtPoint` (`0x20049a8a`): logs `"Ambient: %d, Direct: %d"` when `r_ShowLightInfo != 0` and `(entity->dwFlags & 0x800) != 0`.
  - Verified `GenerateShaderStageVertexColors` (`0x2004a2d0`) stage `rgb_gen_mode` and `alpha_gen` modes are documented in Ghidra.

## Connected Items Still Partial or Unimplemented
1. **Live Mirror / Portal View Pass (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00` + `RenderPortalViewAndSurfaces` `0x20075380`)**
   - Implement stencil-masked reflected/portal camera rendering with oblique clip plane (`GL_CLIP_PLANE0`) in `LoadedMap::render` for portal-class surfaces (`MirrorN03`, etc.) gated by `opts.portals` and `opts.portals_recursive` (max depth 3).

2. **Mesh Model LOD Bias & Cull Distance (`r_MeshModelLodBias` `0x200a4e70`)**
   - Wire `RenderOptions.mesh_model_lod_bias` from `[Render] MeshModelLodBias` (default `250.0`) into `LoadedMap::render` (`SelectCullAndQueueMeshModel` `0x2000e070` parity) so `.smd` LOD selection respects `Shine.ini`.

3. **Render Stats & Batch Counters (`r_Stats`, `renderer->batch_counters`)**
   - Reverse `RendOGL.dll`'s `r_Stats` overlay/logging (`submitted_batches`, `submitted_vertices`, `submitted_indices`, BSP leaf/surface counts) and check `ShineNative` debug HUD stats parity.
