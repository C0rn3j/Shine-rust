# Remaining Map 3 Light and Water Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The `Enter` mirror portal fixes from `REMAINING-MAP3-AND-MIRROR-HANDOFF.md` have been investigated and implemented:
- **Mirror Occlusion & Depth Restoration (`src/frontend/map_view/render.rs`)**:
  - Moved `render_portal_surfaces_recursive` after Pass 1 (opaque surfaces) + Pass 2 (lightmaps) and skipped `surf.is_portal_surface()` in Pass 1/2 so world walls in front of a mirror occlude mirror stencil writes instead of rendering through walls.
  - Restored the mirror surface's own depth into the depth buffer after rendering the reflected scene so Pass 3 models, translucent surfaces, and particles depth-test cleanly against the mirror plane.
- **Mirror Animations & Culling (`src/frontend/map_view/render.rs`, `mod.rs`, `sdl3_window/render.rs`)**:
  - Added `RenderOptions.mirror_player` and `mirror_player_fire_age` so the local player and weapon firing animations render in mirrors even in first-person.
  - Disabled `GL_CULL_FACE` before reflected SMD model draws and added a translucent/additive animated surface pass inside `render_portal_surfaces_recursive`.

## Connected Items Still Partial or Unimplemented
1. **Map 3 Light Bleed Through Walls (`loader.rs`, `render.rs`)**
   - Inspect Map 3 (`G_COD` / Map 3 `.slv`) lightmaps, PVS, and dynamic light / corona occlusion in `ShineNative` vs `RendOGL.dll` to determine why light shines through walls.

2. **Map 3 Waterline Boundary Pixels (`loader.rs`, `render.rs`)**
   - Inspect Map 3 water/air boundary surfaces and texture clamp/wrap or mipmap settings to fix the brown pixels where the water level meets the air.

3. **In-Game `Enter` Mirror Verification (`render.rs`)**
   - Verify the updated `Enter` mirror rendering visually in `ShineNative` (animations, wall occlusion, and edge smoothness).
