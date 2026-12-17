# Render Sky State, Detail Dlights, and DDS Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
Runtime distance-based curve patch LOD (`r_CurveLodBias`) is now implemented in `src/renderer/formats/slv_geometry.rs` (`PatchMesh::{row_lod_errors, col_lod_errors}`, `Geometry::world_detail_curve_lod_bias`, `Geometry::filter_patch_lod_indices`) and wired into `LoadedMap::render` (`src/frontend/map_view.rs`), matching `RenderCurvePatchElement` (`0x2002b380`) and `EmitIndexedCurveGridVertices` (`0x20029ec0`).

## Connected Items Still Partial or Unimplemented
1. **Sky Render State Mode (`r_SkyRendType` -> `0x200a4bc8`)**
   - `DrawSkyAndCloudLayers` (`0x20070250`) calls `OpenGLApplyPackedRenderState` (`0x20055670`) with `0x165` (`GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA` + `glDepthMask(1)` + `GL_GEQUAL 0.5`) when `r_SkyRendType == 0`, or `0x40000100` (opaque + `glDepthMask(1)` + `GL_GEQUAL 0.5`) when `r_SkyRendType != 0`.
   - `draw_sky_preview` in `src/frontend/map_view.rs` should match these skybox face blend/alpha-test states.

2. **Detail-Texture Dynamic Light Pass (`RenderDynamicLightPassesForCurrentMesh` -> `0x20073200`)**
   - `RenderDynamicLightPassesForCurrentMesh` has a secondary branch when `local_position + 0xc` bit `1` is set (`uVar7 & 2` / `detail_texture != 0`), modulating detail textures across `g_nDetail_texture_max_layers` with `0.25x` radius and `4.0x` detail UV scale per layer.
   - `map_view.rs` currently applies `dlights` only as additive passes over base geometry without the detail-texture dlight modulation branch.

3. **DDS/DXT Pre-Compressed Texture Uploads (`CreateOrUpdateTextureFromPixels` -> `0x2007d6a0`, `DecodeCompressedTextureViaDdsMemory` -> `0x20059a10`)**
   - `ShineNative` currently passes `GL_COMPRESSED_RGBA` (`0x84EE`) for RGBA textures when `compressed_textures` is enabled.
   - OG also supports pre-compressed `0x1c00000` (`0x400000` DXT1 `0x83f1`, `0x800000` DXT3 `0x83f2`, `0x1000000` DXT5 `0x83f3`) mipmap uploads via `glCompressedTexImage2DARB` or software DDS fallback decoding.
