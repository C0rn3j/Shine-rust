# Render Cvars and Effector Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-TERRAIN-AND-VERTEX-LIGHT-HANDOFF.md` have been investigated and updated:
- **Terrain Rendering (`r_Terrains` `0x200a4808`)**: Reversed `CullAndQueueTerrainElement` (`CRETerrain::mfCull` at `0x20023f60`), which skips terrain culling/queuing when `r_Terrains == 0`. Verified `Data/Terrains` does not exist in shipped HTT data.
- **Vertex Lighting & Fullbright Modes (`r_VertexLight` `0x200a44c0`, `r_FullBright` `0x200a4448`)**:
  - `r_VertexLight` (`0x200a44d0`) only skips RGB->RGBA lightmap conversion in `LoadAndConvertBspStaticLightmaps` (`0x20010524`).
  - `r_FullBright` (`0x200a4458`) forces surface lightmap index to `-2` (`0xfffffffe`) in `LoadBspSurfaces` (`0x20011051`) and `ResolveBspSurfaceMaterials` (`0x20012772`), disabling static lightmap modulation. Wired `RenderOptions.full_bright` from `[Render] FullBright` in `Shine.ini`.
- **Sun Flare Occlusion & Lens Flare Screen Scaling (`r_SunFlares` `0x200a4d80`)**: Verified `ShineNative` (`map_view.rs`) already matches `RenderGlobalSunFlareElements` (`0x20071d40`) line-for-line (`dot > 0.2`, `2000.0` ray trace with `fraction >= 0.99` or sky flag, `5.0` projection plane scaling, additive `GL_ONE, GL_ONE` quads).

## Connected Items Still Partial or Unimplemented
1. **Anisotropic Texture Filtering (`Texture_Filter_Anisotropic`)**
   - `AdvancedGraphicsSettings.anisotropic_filtering` is parsed from `[Render] Texture_Filter_Anisotropic` in `Shine.ini`, but verify how `RendOGL.dll` applies `GL_TEXTURE_MAX_ANISOTROPY_EXT` during texture upload/binding and wire it in `sdl3_window.rs` / `map_view.rs`.

2. **Recursive Portals (`r_PortalsRecursive` `0x200a4b78`, `r_NoPortals`)**
   - Verify `RendOGL.dll`'s recursive portal traversal depth, mirror/clip-plane setup, and scissor/stencil handling against `ShineNative`'s `opts.portals` pass.

3. **Simple Mipmaps & Texture Resolution (`r_SimpleMipmaps`, `r_TexResolution`)**
   - Verify `RendOGL.dll`'s mipmap generation and texture downsampling path against `TextureUploadOptions` (`half_resolution`, `simple_mipmaps`) in `sdl3_window.rs`.
