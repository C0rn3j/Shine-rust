# Render Portal Mirror and Lighting Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-EFFECTOR-AND-SHADER-PARITY-HANDOFF.md` have been investigated and updated:
- **Portal-Class Surface Mirror/Camera Rendering (`ProcessLeadingPortalSurfaces` `0x2004b3a0`, `RenderPortalViewAndSurfaces` `0x20075380`, `BuildPortalViewState` `0x2004aed0`)**:
  - Reversed `RenderPortalViewAndSurfaces` (`0x20075380`) and `BuildPortalViewState` (`0x2004aed0`), which construct a derived `OGLViewState` with an oblique portal clip plane (`+0xdc` flag `1`, plane at `+0xe0..+0xec`), invoke `RenderViewAndCollectVisibleScene` recursively (up to depth 3 when `r_PortalsRecursive != 0`), restore `g_OGLViewState`, and draw portal surfaces via `BeginEffectorRenderBuffersWithLightmap(eff, 0)`.
- **Gamma / Brightness & Hardware Gamma (`r_NoHWgamma` `0x200a4498`, `vid_gamma` `0x200a6c1c`)**:
  - Reversed `UpdateRendererGammaTables` (`0x20079da0`) and `SetDeviceGammaRampFromByteTables` (`0x20079cd0`): `vid_gamma` (`[0.5, 3.0]`, default `1.0`) builds a 256-byte LUT shifted by overbright bits and applies `SetDeviceGammaRamp` when `r_NoHWgamma == 0`. `ShineNative` uses `DisplaySettings.brightness` (`50..150%`) via portable fullscreen overlay in `sdl3_window.rs`.
- **Texture Environment & Procedural Effector Flags (`r_NoBindTextures` `0x200a43d0`, `r_TexProcedures` `0x200a4948`)**:
  - Annotated `BindTextureLayerAndApplyTexgen` (`0x20080fb7`): `r_TexProcedures == 0` skips `UpdateAndApplyTextureProcedure` and binds the static texture; `r_NoBindTextures != 0` binds default texture `0x100` unless `(flags & 0x5000) != 0`.
  - Wired `RenderOptions.no_bind_textures` from `[Render] NoBindTextures` in `src/frontend/sdl3_window.rs` and `src/frontend/map_view.rs` (`Pass 1` and `Pass 3` world surfaces).

## Connected Items Still Partial or Unimplemented
1. **Live Mirror / Portal View Pass (`BuildPortalViewState` `0x2004aed0` & `RenderPortalViewAndSurfaces` `0x20075380`)**
   - Implement oblique portal clip plane + reflected/portal camera `LoadedMap::render` pass for portal-class surfaces (`MirrorN03`, etc.) gated by `opts.portals` and `opts.portals_recursive` (max depth 3), instead of drawing only the `t07/glas02e0` fallback texture.

2. **Hardware Lights (`r_HWLights` `0x200a4xx` / `[Render] HWLights`)**
   - `AdvancedGraphicsSettings.hw_lights` is parsed from `[Render] HWLights` in `sdl3_window.rs`, but `ShineNative` does not yet wire OpenGL `GL_LIGHT0..GL_LIGHTn` hardware lighting vs software light-grid + dlight vertex shading. Reverse `RendOGL.dll`'s `r_HWLights` path to verify exact behavior.

3. **Texture Clamp & Wrap / Env Mode Parity (`BindTextureLayerAndApplyTexgen` `0x20080f50`)**
   - Verify `GL_CLAMP` / `GL_CLAMP_TO_EDGE` (`flags & 0x100000` in `CreateOrUpdateTextureFromPixels` `0x2007e3b0`) and cubemap/sphere/eye-linear texgen (`bVar1 == 8, 9, 10` in `BindTextureLayerAndApplyTexgen` `0x20080f50`) across `.ses` shaders in `ShineNative`.
