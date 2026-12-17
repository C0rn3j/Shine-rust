# Render Wave Scale, Stencil Shadows, and Particle/Tree Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-FRUSTUM-AND-VIEWPORT-PARITY-HANDOFF.md` have been investigated and updated:
- **Camera Near/Far Clip Planes (`r_ZNear` `0x200a4f10`, `r_ZFar` `0x200a4f38`)**: `RenderOptions.{z_near, z_far}` read `[Render] ZNear` (default `4.0`, matching `0x200a50c0`) and `[Render] ZFar` (default `8192.0`, matching `0x200a5094`) from `Shine.ini` and drive the perspective frustum in `LoadedMap::render` (`SetPerspectiveProjectionAndViewport` `0x20056660`).
- **Viewmodel Custom Offset (`r_Custom_Offs_Viewmodel` `0x200a4e48`) & Mesh Model LOD Bias (`r_MeshModelLodBias` `0x200a4e70`)**: Verified in `RendOGL.dll` that `r_Custom_Offs_Viewmodel` is a dev key-nudge toggle in `UpdateAndQueueSmdModel` (`0x2001af47`) and `r_MeshModelLodBias` (default `250.0`) walks `.smm` LOD chains in `SelectCullAndQueueMeshModel` (`0x2000e070`).

## Connected Items Still Partial or Unimplemented
1. **Wave Deformation Scale (`r_WaveScale` `0x200a47e0`)**
   - `RendOGL.dll` exposes `r_WaveScale` (`0x200a47e0`) to scale vertex wave deformations (`ApplyEffectorVertexDeformations`).
   - `ShineNative` currently applies `wave_deform` in `map_view.rs` without reading `[Render] WaveScale`.

2. **Stencil Shadow Volume Parity (`r_Shadows` `0x200a46f0` / `BuildAndRenderStencilShadowVolume`)**
   - `ShineNative` implements `opts.enhanced_shadows`, but `BuildAndRenderStencilShadowVolume` in `RendOGL.dll` should be verified for shadow extrusion length, cap/z-fail handling, and light-grid shadow direction.

3. **Tree & Motion-Model LOD / Deform (`r_MotModelNoDeform` `0x200a4da8`, `r_MotModelRenderType` `0x200a4dd0`)**
   - `RendOGL.dll` exposes `r_MotModelNoDeform` and `r_MotModelRenderType` for skeletal `.smd` deformation and rendering modes.
