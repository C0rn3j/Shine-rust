# Remaining Map 3 and Mirror Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-PORTAL-AND-LIGHTING-HANDOFF.md` have been investigated and implemented:
- **Portal Stencil Depth-Clear Fix (`src/frontend/map_view/render.rs`)**:
  - Reversed `BuildPortalOrMirrorCoordinateFrames` (`0x2004aa00`) and `RenderPortalViewAndSurfaces` (`0x20075380`) in `RendOGL.dll`.
  - Added `glDisable(GL_CULL_FACE)` before the NDC stencil-masked depth-clear quad in `render_portal_surfaces_recursive` so `mirror.cull_mode` cannot cull the depth-clear pass.
- **`Ultra` World Detail Preset (`src/renderer/formats/slv_geometry.rs`, `settings.rs`, `sdl3_window/render.rs`, `input.rs`)**:
  - Added `world_detail = 3` (`Ultra`, `CurveSubdivisions = 1.0`, `lod_bias = 100.0`) as a 4th option on the `World Detail` row in `Advanced Graphics`, persisted via `[Render] CurveSubdivisions` / `[AdvancedGraphics] WorldDetail`.

## Connected Items Still Partial or Unimplemented
1. **Map 3 Light Bleed Through Walls (`renderer`, `loader.rs`, `render.rs`)**
   - Inspect Map 3 (`G_COD`) lightmap / PVS / dynamic light attenuation in `ShineNative` vs `RendOGL.dll` to determine why light shines through walls.

2. **Map 3 Waterline Boundary Pixels (`renderer`, `loader.rs`, `render.rs`)**
   - Inspect Map 3 water/air boundary surfaces and texture clamp/wrap or mipmap settings to fix the brown pixels along the waterline.

3. **In-Game `Enter` Mirror Visual Verification (`render.rs`)**
   - Verify `Enter`'s mirror rendering visually in `ShineNative` against `RendOGL.dll` (`RenderPortalViewAndSurfaces` `0x20075380`) and check whether any remaining clip-plane or reflected-entity orientation issue persists.
