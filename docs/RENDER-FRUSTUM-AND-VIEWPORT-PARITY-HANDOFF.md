# Render Frustum, Clip Planes, and Effector Alpha/Blend Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-BUMP-AND-CULL-PARITY-HANDOFF.md` have been investigated and updated:
- **Corona Fade (`r_CoronaFade` `0x200a4d30`)**: `RenderOptions.corona_fade` reads `[Render] CoronaFade` (default `8.0`, matching `0x200a528c`) and drives `fade_step` in `LoadedMap::render` (`ComputeDepthOccludedSpriteColor` `0x20076e10`).
- **Face Plane Culling (`r_FacePlaneCull` `0x200a4f88`) & Recursive Portals (`r_PortalsRecursive` `0x200a4b78`)**: Verified in `RendOGL.dll` that `r_FacePlaneCull` has 0 runtime reads and `r_PortalsRecursive` defaults to `0` (`ProcessLeadingPortalSurfaces` `0x2004b3a0`), while `ShineNative` uses leaf PVS, `AreaPortalGraph`, and effector `cull_mode`.
- **Hardware Bump Mapping (`r_UseBumpmap` `0x200a4cb8`)**: Verified `BuildAndUploadHeightmapNormalTexture` (`0x2006d6f0`) uses NVIDIA register-combiner (`GL_NV_register_combiners` / `DSDT8_NV`) paths, with `UseBumpmap = 0.000000` in `Shine.ini`.

## Connected Items Still Partial or Unimplemented
1. **Camera Near/Far Clip Planes (`r_ZNear` `0x200a4f10`, `r_ZFar` `0x200a4f38`)**
   - `RendOGL.dll` (`SetPerspectiveProjectionAndViewport`) reads `r_ZNear` and `r_ZFar` for projection frustum setup.
   - `ShineNative` currently uses hardcoded near/far clip distances in `LoadedMap::render`.

2. **Viewmodel Custom Offset (`r_Custom_Offs_Viewmodel` `0x200a4e48`)**
   - `RendOGL.dll` exposes `r_Custom_Offs_Viewmodel` for viewmodel positioning, while `ShineNative` uses fixed viewmodel offsets.

3. **Mesh Model LOD Bias (`r_MeshModelLodBias` `0x200a4e70`)**
   - `RendOGL.dll` exposes `r_MeshModelLodBias` for static/skeletal mesh LOD selection, whereas `ShineNative` renders full-detail `.smd` meshes.
