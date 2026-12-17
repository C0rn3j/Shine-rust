# Advanced Graphics Remaining Features Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
All 6 bottom quality rows in `Advanced Graphics` (`src/frontend/sdl3_window.rs`) and `anisotropic_filtering` / `mip_mapping` are now wired into `slv_geometry.rs`, `map_view.rs`, and `sdl3_window.rs`:
- `world_detail` (`r_CurveSubdivisions`: `2.0`=High, `4.0`=Medium, `6.0`=Low) uses adaptive quadratic Bezier patch tessellation (`Geometry::tessellate_patch_adaptive`) and rebuilds live via `LoadedMap::set_world_detail`.
- `texture_quality_high` (`r_TexResolution`) and `sky_quality_high` (`r_SkyQuality`) downsample world/model and sky textures by 2x (`downsample_rgba_2x2`) at upload time when set to Low.
- `mipmap_quality_high` (`r_SimpleMipmaps`) generates full mipmap chains using either the 3x3 `[1,2,1; 2,4,2; 1,2,1]/16` weighted kernel (`g_anMipmap_filter_kernel` at `0x200ac968`) or 2x2 box averaging.
- `mip_mapping`, `trilinear_filter`, and `anisotropic_filtering` (`r_Texture_Filter_Anisotropic`, 2.0 vs 1.0) are applied via `LoadedMap::set_texture_filter_options`.

## Connected Items Still Unimplemented or Partial
1. **Distance-Based Curve Patch LOD (`r_CurveLodBias` -> `0x200a4ee8`) & Sky Render State (`r_SkyRendType` -> `0x200a4bc8`)**
   - `RenderCurvePatchElement` (`0x2002b380` in `/RendOGL.dll`) stores `1.0 / error` per subdivided row/col and filters vertices at render time by `lod_error <= r_CurveLodBias / max(1.0, abs(forward_dot) - radius)`. Currently `ShineNative` tessellates with `r_CurveSubdivisions` only, without runtime `r_CurveLodBias` culling.
   - `DrawSkyAndCloudLayers` (`0x20070250`) switches packed render state (`0x165` vs `0x40000100`) on `r_SkyRendType`.

2. **Remaining `[unimplemented]` `AdvancedGraphicsSettings` Toggles (`src/frontend/sdl3_window.rs`)**
   - **Lens Flares (`r_SunFlares` -> `lens_flares`)**: Gate sun/corona lens flare drawing in `map_view.rs` (currently always drawn when present).
   - **Dynamic Lights (`r_DynamicLights` -> `dynamic_lights`) & HW Lights (`r_HWLights` -> `hw_lights`)**: Reverse dynamic lightmap/vertex lighting passes in `/RendOGL.dll` and wire `dynamic_lights` / `hw_lights` toggles.
   - **Model Lighting (`r_NoLightCalc` -> `model_lighting`)**: Gate or implement dynamic/grid lighting on character and pickup models (`BspLightGrid`).
   - **Bump Mapping (`r_UseBumpmap` -> `bump_mapping`) & Compressed Textures (`r_CompressTextures` -> `compressed_textures`)**: Reverse bump-map effector pass and S3TC/DXT upload flags in `/RendOGL.dll`.
   - **Portals (`r_NoPortals` -> `portals`), Trees (`r_Trees` -> `trees`), and Enhanced Shadows (`r_Shadows` -> `enhanced_shadows`)**: Reverse corresponding `r_*` cvars in `/RendOGL.dll` and wire them into `map_view.rs`.
