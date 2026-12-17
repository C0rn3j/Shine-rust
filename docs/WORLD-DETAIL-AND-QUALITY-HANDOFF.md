# World Detail and Quality Settings Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The `Advanced Graphics` menu (`src/frontend/sdl3_window.rs`) exposes and persists all 6 bottom quality rows (`Mip-Map Quality`, `Texture Quality`, `Texture Filtering`, `World Detail`, `Fog Quality`, `Sky Quality`), and all 6 rows are now interactive in the UI. However, `world_detail` (`r_CurveSubdivisions`), `texture_quality_high` (`r_TexResolution`), `mipmap_quality_high` (`r_SimpleMipmaps`), and `sky_quality_high` (`r_SkyQuality`) are not yet wired into `src/frontend/map_view.rs` / `src/renderer/formats/slv_geometry.rs`.

## Items to Reverse and Implement
1. **World Detail (`r_CurveSubdivisions` -> `world_detail`)**
   - Reverse `r_CurveSubdivisions` (`0x200a4ec0` in `/RendOGL.dll`) and `r_CurveLodBias` (`0x200a4ee8`) to see exact subdivision counts for High (`6`), Medium (`4`), and Low (`2`) and how bezier patches in SLV surfaces are tessellated at load/render time.
   - Wire `world_detail` into SLV patch tessellation in `src/renderer/formats/slv_geometry.rs` and `src/frontend/map_view.rs` (rebuilding or selecting LOD when changed).

2. **Texture Quality & Mip-Map Quality (`r_TexResolution`, `r_SimpleMipmaps`, `r_Texture_Filter_Anisotropic`)**
   - Reverse `r_TexResolution` (`0x200a4920`), `r_SimpleMipmaps` (`0x200a4560`), and `r_Texture_Filter_Anisotropic` (`0x200a5000`) in `/RendOGL.dll` (texture upload path).
   - Wire texture resolution downsampling (`Low` = half-res / mip level 1), simple mipmap generation, and anisotropic filtering in `ShineNative` texture upload (`map_view.rs` / `sdl3_window.rs`).

3. **Sky Quality (`r_SkyQuality`)**
   - Reverse `r_SkyQuality` (`0x200a4bf0` in `/RendOGL.dll`) and `r_SkyRendType` (`0x200a4bc8`) to see how High vs Low skybox / sky dome tessellation and rendering differ in OG.
   - Wire `sky_quality_high` in `map_view.rs` sky rendering.
