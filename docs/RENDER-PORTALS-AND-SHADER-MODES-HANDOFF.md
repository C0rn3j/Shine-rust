# Render Portals and Shader Modes Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-DEBUG-AND-SHADER-STAGES-HANDOFF.md` have been investigated and updated:
- **Debug Render Modes (`g_cvar_r_ShowLines` `0x200a4678`, `g_cvar_r_ShowNormals` `0x200a46a0`, `g_cvar_r_LockPVS` `0x200a4f60`, `g_cvar_r_NoVis` `0x200a43a8`)**:
  - Reversed and annotated `DrawMeshUntexturedWhite` (`0x200723b0`), `DrawMeshNormalLines` (`0x20072510`), and `UpdateBspPotentialVisibility` (`0x20048720`).
  - Wired `RenderOptions.{show_lines, show_normals, no_vis}` in `src/frontend/map_view.rs` and `[Render] {ShowLines, ShowNormals, NoVis}` in `src/frontend/sdl3_window.rs`.
- **Effector `rgb_style_mode` & Texture Animation Sequence Timing (`EndEffectorRenderBuffers` `0x20074260`)**:
  - Verified `EndEffectorRenderBuffers` (`0x20074260`) advances `pOVar1->current_texture` via `ftol() % frame_count` when `render_flags & 0x100` is set and overwrites vertex RGB with `rgb_style_color` when `flags & 0x4000 && rgb_style_mode == 3`.

## Connected Items Still Partial or Unimplemented
1. **Live Mirror / Portal View Pass (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00` + `RenderPortalViewAndSurfaces` `0x20075380`)**
   - Implement stencil-masked reflected/portal camera rendering with oblique clip plane (`GL_CLIP_PLANE0`) in `LoadedMap::render` for portal-class surfaces (`MirrorN03`, etc.) gated by `opts.portals` and `opts.portals_recursive` (max depth 3).

2. **PVS Locking (`r_LockPVS` `0x200a4f60`)**
   - Wire `RenderOptions.lock_pvs` (`[Render] LockPVS`) to freeze the active camera PVS cluster in `LoadedMap::render` instead of updating `cam_pos` cluster every frame.

3. **Effector `rgb_style_mode == 3` & `r_ShowLightInfo` (`0x200a54dc`)**
   - Reverse `r_ShowLightInfo` (`0x200a54dc`) and `GenerateShaderStageVertexColors` in `RendOGL.dll` to check remaining per-stage vertex color / lightstyle modes against `ShineNative`.
