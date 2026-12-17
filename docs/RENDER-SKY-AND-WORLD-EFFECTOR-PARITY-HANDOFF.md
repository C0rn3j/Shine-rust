# Render Sky Color/Always/Cull, Ambient/Direct Light Scale, and Bump/Effector Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-LIGHTMAP-FOG-AND-EFFECTOR-HANDOFF.md` are now implemented in `ShineNative`:
- **Lightmap & LightGrid Overbrightening**: `BspLightGrid::apply_overbright_shift` (`src/renderer/formats/slv.rs`) and `load_slv_map_with_sky_uploader_and_shift` (`src/frontend/map_view.rs`) apply `r_MapOverbrightBits` (`[Render] MapOverbrightBits` in `Shine.ini`, default `2` matching `0x200a4600`) to both `SLightmaps` and `SGridPoints` with OG's color-preserving normalization.
- **Two-Part World Fog**: `RenderOptions.two_part_fog` (`[Render] TwoPartFog` in `Shine.ini`) splits the fog pass in `LoadedMap::render` into `GL_DST_COLOR, GL_ZERO` (`0x13`) + `GL_ONE, GL_ONE` (`0x22`) matching `BeginEffectorRenderBuffersWithLightmap` (`0x2006fbc0`), and uses `surface_lod_indices` so fogged curve patches match LOD.
- **Dynamic Light Spot Texture & Blend**: `LoadedMap::render` uses a 64x64 procedural radial `dlight_spot_texture` with `GL_DST_COLOR, GL_ONE` (`0x100023`), projected 2D UVs, Z-band attenuation, and UV outcode triangle culling matching `RenderDynamicLightPassesForCurrentMesh` (`0x20073200`).

## Connected Items Still Partial or Unimplemented
1. **Sky Color, Always-Draw, and Culling Modes (`r_SkyColor` `0x200a4c18`, `r_SkyAlways` `0x200a4c40`, `r_SkyCull` `0x200a4c68`)**
   - `DrawSkyAndCloudLayers` (`0x20070250`) checks `r_SkyAlways` (`DAT_200a4c50`), `r_SkyColor` (`DAT_2049de9c..0x2049dea8`), and `r_SkyCull` (`IsBoundsOutsideViewFrustum`).
   - `ShineNative` currently only gates on `sky_texture` (`r_SkyFlat`) and `sky_rend_type` (`r_SkyRendType`).

2. **Ambient / Direct Light Scale Cvars (`r_AmbientLightScale` `0x200a44e8`, `r_DirectLightScale` `0x200a4510`)**
   - `sample_light_grid_and_dlights` in `map_view.rs` currently hardcodes `0.5` ambient and `1.0` direct scale instead of reading `[Render] AmbientLightScale` / `DirectLightScale`.

3. **Hardware Bump Mapping (`r_UseBumpmap` `0x200a4cb8`) & `r_SmoothDlights` Debug/Smooth Spheres**
   - `[Render] UseBumpmap` is parsed into `RenderOptions.bump_mapping`, and `r_SmoothDlights` (`0x200a4a38`) draws `DrawDynamicLightDebugMarker` in `RenderViewAndCollectVisibleScene` (`0x20057030`), neither of which is wired in `ShineNative`.
