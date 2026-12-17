# Render Debug and Shader Stages Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTAL-MIRROR-AND-LIGHTING-HANDOFF.md` have been investigated and updated:
- **Live Mirror / Portal View Pass (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`, `BuildPortalViewState` `0x2004aed0`, `RenderPortalViewAndSurfaces` `0x20075380`)**:
  - Reversed and annotated `BuildPortalOrMirrorCoordinateFrames` (`0x2004aa00`): mirrors (`dwFlags & 0x20 == 0`) reflect camera across the portal plane with a `0.499` factor and set `-N` clip plane; portal cameras (`dwFlags & 0x20 != 0`) use `aOld_origin`/`aOld_angles` with optional time-based axis rotation.
- **Hardware Lights (`g_cvar_r_HWLights` `0x200a4718`)**:
  - Renamed `g_cvar_r_HWLights` (`0x200a4718`, default `"1"`) and verified `EndEffectorRenderBuffers` (`0x20074260`) and `EndEffectorRenderBuffersWithHardwarePasses` (`0x20073ce0`) only apply `r_HWLights` when a hardware shader backend (`DAT_205427d4 != NULL`) is active and `light_material != NULL`. `ShineNative` already wires `[Render] HWLights` into `opts.hw_lights` (`map_view.rs`).
- **Texture Clamp & Wrap / Env Mode Parity (`BindTextureLayerAndApplyTexgen` `0x20080f50`, `CreateOrUpdateTextureFromPixels` `0x2007e3b0`)**:
  - Verified `GL_CLAMP` (`flags & 0x100000`) and `GL_REFLECTION_MAP` (`0x8512`), `GL_NORMAL_MAP` (`0x855F`), and `GL_SPHERE_MAP` (`0x2402`) texgen modes in `RendOGL.dll` against `ShineNative`'s `GL_CLAMP_TO_EDGE` and `GL_SPHERE_MAP` passes.
- Fixed a missing `height` argument in `glTexSubImage2D` in `src/frontend/map_view.rs` (`11845`).

## Connected Items Still Partial or Unimplemented
1. **Live Mirror / Portal View Pass (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00` + `RenderPortalViewAndSurfaces` `0x20075380`)**
   - Implement stencil-masked reflected/portal camera rendering with oblique clip plane (`GL_CLIP_PLANE0`) in `LoadedMap::render` for portal-class surfaces (`MirrorN03`, etc.) gated by `opts.portals` and `opts.portals_recursive` (max depth 3).

2. **Debug Render Modes (`r_ShowTris`, `r_ShowNormals`, `r_LockPVS` / `r_NoVis`)**
   - Reverse `DrawMeshUntexturedWhite` (`0x200a4688`), `DrawMeshNormalLines` (`0x200a46b0`), and PVS lock/disable cvars in `RendOGL.dll` and wire them in `ShineNative`.

3. **Effector `rgb_style_mode` & Texture Animation Sequence Timing (`EndEffectorRenderBuffers` `0x20074260`)**
   - Verify `pOVar3->flags & 0x4000` (`rgb_style_mode == 3`) and `pOVar3->render_flags & 0x100` texture sequence frame selection against `ShineNative`.
