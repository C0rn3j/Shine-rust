# Render Bump Mapping, Face Plane Cull, and Corona Fade Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-SKY-AND-WORLD-EFFECTOR-PARITY-HANDOFF.md` are now implemented in `ShineNative`:
- **Sky Color & Always-Draw (`r_SkyColor`, `r_SkyAlways`)**: `RenderOptions.{sky_color, sky_always}` read `[Render] SkyColor` and `[Render] SkyAlways` from `Shine.ini`, driving `glClearColor` and skybox rendering even without visible sky BSP faces.
- **Ambient / Direct Light Scale (`r_AmbientLightScale`, `r_DirectLightScale`)**: `sample_light_grid_and_dlights_scaled` applies `[Render] AmbientLightScale` (default `0.5`) and `[Render] DirectLightScale` (default `1.0`) matching `SampleWorldAndDynamicLightingAtPoint` (`0x20049420`).
- **Smooth Dlights (`r_SmoothDlights`)**: `LoadedMap::render` draws 16-segment additive `GL_TRIANGLE_FAN` glow markers for active dlights when `[Render] SmoothDlights` is enabled, matching `DrawDynamicLightDebugMarker` (`0x20056280`).

## Connected Items Still Partial or Unimplemented
1. **Hardware Bump Mapping (`r_UseBumpmap` `0x200a4cb8`)**
   - `[Render] UseBumpmap` is parsed into `RenderOptions.bump_mapping`, and `RendOGL.dll` (`OpenGLDetectExtensionsAndHardwareEffectorModes` `0x2005f920` / `BuildAndUploadHeightmapNormalTexture`) builds heightmap normal textures and dot3 combiner passes when enabled.
   - `ShineNative` currently does not upload heightmap normal maps or run bump-mapped surface passes.

2. **Face Plane Culling (`r_FacePlaneCull` `0x200a4f88`) & Portal Culling (`r_PortalsRecursive` `0x200a4b78`)**
   - `RendOGL.dll` supports `r_FacePlaneCull` and recursive portal traversal (`r_PortalsRecursive`) in BSP/world occlusion, whereas `ShineNative` uses leaf PVS and effector `cull_mode`.

3. **Corona Fade (`r_CoronaFade` `0x200a4d30`) & Sun Flare Occlusion**
   - `RendOGL.dll` exposes `r_CoronaFade` (`0x200a4d30`) for smooth corona alpha fade-in/out across visibility occlusion checks, whereas `ShineNative` renders coronas with instantaneous trace visibility.
