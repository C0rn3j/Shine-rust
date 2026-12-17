# Render Overbright, Fog Tessellation, and Sky/Dlight Spot Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-SKY-AND-DDS-PARITY-HANDOFF.md` are now implemented in `ShineNative`:
- `r_SkyRendType` (`0x200a4bc8` in `RendOGL.dll`) is read from `[Render] SkyRendType` (default `true`) and applied in `draw_sky_preview` (`src/frontend/map_view.rs`) for `0x40000100` (opaque + `GL_ALPHA_TEST` `GL_GEQUAL 0.5`) vs `0x165` (`GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA` + alpha test off).
- Detail-texture multi-layer modulation (`r_DetailDistance` `0x200a4b00`, `r_DetailScale` `0x200a4ab0`, `r_DetailNums` `0x200a4ad8` from `OccludeBspWorld` `0x20048ab8` and `RenderDynamicLightPassesForCurrentMesh` `0x20073200`) is implemented in `map_view.rs` (`0.25x` distance and `4.0x` detail UV scale per layer).
- Pre-compressed DXT1/DXT3/DXT5 (`0x400000`/`0x800000`/`0x1000000`) parsing and software decoding (`decode_dxt_to_rgba`) are in `src/renderer/formats/resource.rs`, and `upload_rgba_texture_with_options` (`src/frontend/sdl3_window.rs`) uploads pre-compressed mip chains via `glCompressedTexImage2D`/`glCompressedTexImage2DARB` when `GL_EXT_texture_compression_s3tc` is present or falls back to software-decoded RGBA.

## Connected Items Still Partial or Unimplemented
1. **Lightmap Overbrightening & Intensity (`r_OverbrightBits`, `r_MapOverbrightBits`, `r_Intensity`)**
   - `RendOGL.dll` (`VisitRendererConsoleVariables` at `0x200468f0`) exposes `r_OverbrightBits` (`0x200a4628`), `r_MapOverbrightBits` (`0x200a4600`), and `r_Intensity` (`0x200a4380`) which scale lightmap/texture brightness during upload and blending.
   - `ShineNative` currently uploads lightmaps without overbright bit shifting or `r_Intensity` scaling.

2. **Two-Part / Tessellated World Fog (`r_TwoPartFog`, `r_FogNoTess`)**
   - `ShineNative` reads `[Render] FogNoTess` into `fog_quality_high`, but `map_view.rs` still renders fog with simplified volume/ray passes rather than matching OG's `r_TwoPartFog` (`0x200a4858`) and `r_FogNoTess` (`0x200a48d0`) world fog projection and tessellation paths.

3. **Dynamic Light Spot Texture & `r_SmoothDlights`**
   - `RenderDynamicLightPassesForCurrentMesh` (`0x20073200`) binds the renderer's dlight spot texture (`*(ECX + 0x4380)`) and uses `r_SmoothDlights` (`0x200a4a38`) for light falloff, whereas `map_view.rs` currently uses per-vertex quadratic attenuation over the surface's base texture.
