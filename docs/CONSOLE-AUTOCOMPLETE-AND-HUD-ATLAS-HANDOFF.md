# Console Autocomplete and HUD Atlas Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `RENDER-HUD-AND-2D-PARITY-HANDOFF.md` have been investigated and implemented:
- **4-Font Registry & Selection (`LoadRendererFontsAndGlyphMetrics` `0x20044f90`, `SelectRendererFontIndex` `0x20058bd0`)**:
  - Added `load_all_renderer_fonts` in `src/frontend/sdl3_window/gl_textures.rs` and `fonts: [Option<BitmapFont>; 4]` in `src/frontend/sdl3_window/mod.rs` (`font_medium`, `font_large`, `font_menu`, `font_boldmenu`).
  - Wired `font_medium` (slot 0) to the console overlay and `font_boldmenu` (slot 3) to window titlebars.
- **HUD Numeric Atlas & Console Prompt (`ClientDrawFormattedLargeHudNumber` `0x10023580`, `ClientDrawFormattedSmallHudNumber` `0x100237c0`, `RenderConsoleInputPrompt` `0x101464a0`)**:
  - Recovered exact `Interface/iface` large (`19x16`) and small (`14x12`) digit subrects (`'0'..'9'`, `'-'`) and added `draw_iface_hud_number` in `src/frontend/sdl3_window/gl_textures.rs`.
  - Updated `src/frontend/sdl3_window/render.rs` to draw the bottom-left `Interface/iface` HUD panel `(1, 144, 155, 110)` and large atlas digits for Health and Armor.
  - Updated `src/frontend/sdl3_window/console.rs` to use the `sh> ` prompt with a 333ms blinking cursor.
- **Progress Manifest Path Sync (`progress/opengl.json`, `progress/shineeng.json`)**:
  - Updated stale `src/frontend/map_view.rs::*` and `src/frontend/sdl3_window.rs::*` references so `python3 scripts/test-progress-report.py` passes (13/13).

## Connected Items Still Partial or Unimplemented
1. **Console Autocomplete Popup & Logo Backdrop (`RenderConsoleAutocompletePopup` `0x101459e0`, `GetConsoleAutocompleteItemColor` `0x10145950`, `RenderConsoleBackgroundPanel` `0x10145880`)**
   - Add Tab-completion candidate popup to `src/frontend/sdl3_window/console.rs` with original item color coding (yellow commands, green/cyan/light-green cvars) and optional `Interface/` console logo backdrop.

2. **Remaining `Interface/iface` Small Digits & Body Diagram (`ClientDrawStatusHud` `0x10022430`, `ClientDrawHudAtlasIcon`)**
   - Reverse `ClientDrawHudAtlasIcon` in `ShineEng.dll` and wire small `Interface/iface` digits (`draw_iface_hud_number(..., large=false)`) for weapon slots `1..9`, ammo count, and FPS counter, plus the body diagram.
