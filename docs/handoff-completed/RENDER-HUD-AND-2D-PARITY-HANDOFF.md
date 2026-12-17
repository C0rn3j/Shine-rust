# Render HUD and 2D Font Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-PORTAL-RECURSION-AND-POST-HANDOFF.md` have been investigated and implemented:
- **Portal-Camera Surfaces & Recursive Portals (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`, `ProcessLeadingPortalSurfaces` `0x2004b3a0`, `SpawnMiscPortalEntity` `0x1011e500`)**:
  - Added `PortalCamera` and `parse_portal_cameras` (`func_portal` -> `target_portal` origin/angles/rotate speed) in `src/frontend/map_view/types.rs` and `src/frontend/map_view/loader.rs`.
  - Replaced the single-level mirror loop in `LoadedMap::render` with `LoadedMap::render_portal_surfaces_recursive` in `src/frontend/map_view/render.rs`, supporting both mirrors and portal-camera surfaces with stencil nesting up to depth 3 when `opts.portals_recursive` is enabled.
- **Environmental / Underwater Tint & Sun-Flare Blinding Overlay (`DrawViewEnvironmentalOverlay` `0x20056b90`)**:
  - Added `DrawViewEnvironmentalOverlay` parity in `src/frontend/map_view/render.rs`: traces `+500.0` Z upward when `cam_pos` is inside `CONTENTS_LIQUID_MASK` (`0x38`) to sample the hit liquid surface tint (`alpha = 0.4`), and blends/adds the sun-flare blinding flash when `sun_flare_dot >= 0.75` (`alpha = 2 * dot - 1.5`).
- **2D Orthographic Font Wrapping & Formatting (`SetOrthographic2DViewport` `0x20056180`, `MeasureAndWrapFontText` `0x20045550`, `DrawFormattedFontText` `0x20045990`)**:
  - Updated `src/frontend/sdl3_window/gl_textures.rs` to use `FONT_SPACE_ADVANCE = 4.0` and `FONT_GLYPH_SPACING = 2.0`, added `measure_and_wrap_font_text` (pixel-width wrapping, `\n`/`\r`/`\tN|`/`\b...|`/`\c...|` handling), and added `\b`/`\c`/`\t` escape support in `draw_bitmap_text_colored` and `measure_bitmap_text_width`.
  - Wired `measure_and_wrap_font_text` into `src/frontend/sdl3_window/console.rs` and `src/frontend/sdl3_window/render.rs`.

## Connected Items Still Partial or Unimplemented
1. **4-Font Registry & `font_large` / `font_boldmenu` Selection (`LoadRendererFontsAndGlyphMetrics` `0x20044f90`, `SelectRendererFontIndex` `0x20058bd0`)**
   - `ShineNative` currently only loads `font_menu.ofs` (`interface/font_menu`) into `self.font`. Load all 4 renderer fonts (`Font_medium`, `Font_large`, `Font_Menu`, `Font_BoldMenu`) and select the matching font for large HUD numbers, console, and menu headers.

2. **HUD & Console Overlay Layout Parity (`ClientDrawStatusHud` `0x10022430`, `RenderConsoleOverlay` `0x101466b0`, `RenderConsoleInputPrompt` `0x101464a0`)**
   - Verify `ClientDrawStatusHud` numeric glyph atlas (`ClientDrawFormattedLargeHudNumber` / `ClientDrawFormattedSmallHudNumber`), console slide height, blinking prompt (`sh> `), and autocomplete popup (`RenderConsoleAutocompletePopup` `0x101459e0`) against `ShineNative`.

3. **Progress Manifest Path Sync (`progress/opengl.json`, `progress/shineeng.json`, `scripts/test-progress-report.py`)**
   - Update stale `src/frontend/map_view.rs::*` references in `progress/*.json` to their current `src/frontend/map_view/*` module paths so `python3 scripts/test-progress-report.py` passes cleanly.
