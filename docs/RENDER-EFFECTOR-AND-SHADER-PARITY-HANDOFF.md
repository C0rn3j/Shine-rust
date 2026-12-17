# Render Effector and Shader Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-CVARS-AND-EFFECTOR-PARITY-HANDOFF.md` have been investigated and updated:
- **Anisotropic Texture Filtering (`Texture_Filter_Anisotropic` / `r_Texture_Filter_Anisotropic` `0x200a5000`)**:
  - Verified `SetTextureFilterByName` (`0x200805e0`) and `CreateOrUpdateTextureFromPixels` (`0x2007e32d`) set `glTexParameterf(GL_TEXTURE_2D, 0x84FE, anisotropic ? 2.0 : 1.0)` when `feature_flags & 0x100` (`GL_EXT_texture_filter_anisotropic`) is present.
  - Added `GL_EXT_texture_filter_anisotropic` extension check to `set_texture_filter_options` in `src/frontend/map_view.rs`.
- **Recursive Portals (`r_PortalsRecursive` `0x200a4b78`, `r_NoPortals` `0x200a4b50`)**:
  - Verified `ProcessLeadingPortalSurfaces` (`0x2004b3a0`) skips portal-class surfaces when `r_NoPortals != 0`, caps recursion depth at `3`, and skips portal-inside-portal recursion when `r_PortalsRecursive == 0` (default `"0"`).
  - Wired `RenderOptions.portals_recursive` from `[Render] PortalsRecursive` in `src/frontend/sdl3_window.rs`.
- **Simple Mipmaps & Texture Resolution (`r_SimpleMipmaps` `0x200a4560`, `r_TexResolution` `0x200a4920`)**:
  - Verified `downsample_rgba_3x3_weighted` in `src/frontend/sdl3_window.rs` matches `UploadRgbaTextureWithMipmaps` (`0x2007c9b0`) + `g_anMipmap_filter_kernel` (`0x200ac968`, `[1,2,1; 2,4,2; 1,2,1] >> 4`) bit-for-bit, and `half_resolution` matches `r_TexResolution == 0` (`CreateOrUpdateTextureFromPixels` `0x2007d8a3`).

## Connected Items Still Partial or Unimplemented
1. **Portal-Class Surface Mirror/Camera Rendering (`ProcessLeadingPortalSurfaces` `0x2004b3a0`)**
   - `RendOGL.dll` renders portal-class surfaces (`MirrorN03`, etc.) recursively via `ProcessLeadingPortalSurfaces` and `vtable + 0x124`; `ShineNative` currently renders `MirrorN03` with its texture fallback (`t07/glas02e0`) rather than a live mirror/portal view pass.

2. **Gamma / Brightness & Hardware Gamma (`r_NoHWgamma`, `r_Gamma`, `r_Brightness`)**
   - Reverse `RendOGL.dll`'s hardware gamma ramp / brightness application and compare against `ShineNative`'s `DisplaySettings.brightness` (`sdl3_window.rs`).

3. **Texture Environment & Procedural Effector Flags (`r_NoTextures`, `r_TexProcedures`)**
   - Verify `RendOGL.dll`'s `texprocedures` and `r_NoTextures` handling across world surfaces and `.ses` procedural layers against `ShineNative`'s `opts.tex_procedures`.
