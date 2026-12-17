# Render Terrain, Vertex Lighting, and Fullbright Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-WATER-AND-SHADOW-PARITY-HANDOFF.md` have been investigated and updated:
- **Wave Deformation Scale (`r_WaveScale` `0x200a47e0`)**: `RenderOptions.wave_scale` reads `[Render] WaveScale` (default `1.0`) from `Shine.ini` and scales `w.amp * wave_scale` in `wave_deformed_position_scaled` (`src/frontend/map_view.rs`), matching `DeformVerticesAlongNormalsWave` (`0x200432f0`).
- **Stencil Shadow Volumes (`BuildAndRenderStencilShadowVolume` `0x200762a0`)**: Verified `ShineNative` already matches OG's `512.0` shadow extrusion along `-local_shadow_light_dir`, `GL_ALWAYS` + `GL_INCR`/`GL_DECR` front/back stencil passes, and `GL_DST_COLOR, GL_ZERO` fullscreen shadow overlay.
- **MotModel Cvars (`r_MotModelNoDeform` `0x200a4da8`, `r_MotModelRenderType` `0x200a4dd0`)**: Annotated in Ghidra (`0x200a4da8` default `"0"`, `0x200a4dd0` default `"1"` matching `Shine.ini`).

## Connected Items Still Partial or Unimplemented
1. **Terrain Rendering (`r_Terrains` `0x200a4808`)**
   - `RendOGL.dll` exposes `r_Terrains` (`0x200a4808`) for terrain mesh rendering; verify whether `.slv` maps contain terrain elements and how `RendOGL.dll` renders them.

2. **Vertex Lighting & Fullbright Modes (`r_VertexLight` `0x200a44c0`, `r_FullBright` `0x200a4448`)**
   - `RendOGL.dll` exposes `r_VertexLight` and `r_FullBright` for disabling/replacing lightmap passes with vertex colors or unlit base textures.
   - `ShineNative` currently only toggles `DisplaySettings.lightmaps`.

3. **Sun Flare Occlusion & Lens Flare Screen Scaling (`r_SunFlares` `0x200a4d80`)**
   - Verify `RendOGL.dll` sun flare visibility ray/depth checks and screen-space fade against `ShineNative`'s `opts.lens_flares` pass.
