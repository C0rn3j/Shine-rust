# Render LOD and Graphics Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
All `AdvancedGraphicsSettings` toggles (`sky_texture`, `lens_flares`, `coronas`, `bump_mapping`, `portals`, `light_styles`, `tex_procedures`, `show_fog`, `detail_textures`, `dynamic_lights`, `model_lighting`, `mip_mapping`, `compressed_textures`, `enhanced_shadows`, `anisotropic_filtering`, `particles`, `trees`, `hw_lights`) and all 6 bottom quality rows (`mipmap_quality_high`, `texture_quality_high`, `trilinear_filter`, `world_detail`, `fog_quality_high`, `sky_quality_high`) are wired into `ShineNative`.

## Connected Items Still Partial or Unimplemented
1. **Runtime Curve Patch LOD (`r_CurveLodBias` -> `0x200a4ee8`)**
   - `SubdivideCurvePatchToRenderElement` (`0x2004d330`) records `1.0 / error` per subdivided row/column, and `RenderCurvePatchElement` (`0x2002b380`) filters vertices at draw time by `lod_error <= r_CurveLodBias / max(1.0, abs(forward_dot) - radius)` (`200.0` High, `300.0` Medium, `350.0` Low).
   - `ShineNative` currently tessellates patches statically per `r_CurveSubdivisions` (`world_detail`) without runtime distance-based LOD filtering.

2. **Sky Render State Mode (`r_SkyRendType` -> `0x200a4bc8`)**
   - `DrawSkyAndCloudLayers` (`0x20070250`) switches packed OpenGL render state (`0x165` vs `0x40000100`) based on `r_SkyRendType`.

3. **Detail-Texture Dynamic Light Pass & DDS/DXT Upload Parity**
   - `RenderDynamicLightPassesForCurrentMesh` (`0x20073200`) has a detail-texture dynamic light branch (`local_position + 0xc` bit `1` / `uVar7 & 2`) that modulates detail textures across `g_nDetail_texture_max_layers`.
   - `CreateOrUpdateTextureFromPixels` (`0x2007d6a0`) supports pre-compressed DDS/DXT1/DXT3/DXT5 (`0x83f1`/`0x83f2`/`0x83f3`) uploads when `r_CompressTextures != 0` (`feature_flags & 0x40`), whereas `ShineNative` currently uses `GL_COMPRESSED_RGBA` (`0x84EE`) for RGBA uploads.
