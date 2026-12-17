# Remaining Waterline and Visual Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-MAP3-LIGHT-AND-WATER-HANDOFF.md` have been investigated and implemented:
- **Mirror Portal GL State & Alpha-Test Fix (`src/frontend/map_view/render.rs`)**:
  - Reset `GL_BLEND`, `GL_ALPHA_TEST`, and `GL_DEPTH_FUNC` (`GL_LEQUAL`) on entry to `render_portal_surfaces_recursive` (previously Pass 2 left `GL_BLEND` with `GL_DST_COLOR, GL_ZERO` enabled into the portal opaque/model passes).
  - Disabled `GL_TEXTURE_2D`, `GL_ALPHA_TEST`, `GL_BLEND`, and `GL_CULL_FACE` before the stencil-masked NDC depth-clear quad.
  - Enabled `GL_ALPHA_TEST` for `SurfaceBlend::Cutout` surfaces inside portal reflections.
- **Dynamic Light Wall-Bleed PVS Culling (`src/frontend/map_view/render.rs`, `docs/TODO.md`)**:
  - Added `self.clusters_visible_with_portals(lpos, surf.center, opts.portals)` to `dlights` surface projection so dynamic lights do not shine through walls into unconnected PVS clusters.

## Connected Items Still Partial or Unimplemented
1. **Map 3 Waterline Boundary Pixels (`loader.rs`, `render.rs`)**
   - Inspect Map 3 (`G_COD` / `Refinery` / `Mining`) water/air boundary surfaces and texture clamp/wrap or mipmap settings to fix the brown pixels where the water level meets the air.

2. **Visual Verification of `Enter` Mirror & Map 3 Lighting (`render.rs`)**
   - Launch `ShineNative` on `Enter` and Map 3 to visually verify that the mirror GL state fix and PVS dlight culling resolve the mirror and wall-bleed issues in-game.
