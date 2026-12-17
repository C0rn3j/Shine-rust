# Strings Localization and Bot Gibs Splatter Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `BLOOD-SPLATTER-AND-LANGUAGE-MENU-HANDOFF.md` (plus the console font UV fix) have been investigated and implemented:
- **Console Elvish Font UV Fix (`LoadRendererFontsAndGlyphMetrics` `0x20044f90`)**:
  - `font_medium.ofs` (and the other `.ofs` files) use `256x256` virtual atlas coordinates while `interface/font_medium` in `interface.stx` is `128x128`; updated `draw_bitmap_text_colored` in `src/frontend/sdl3_window/gl_textures.rs` to normalize glyph UVs against `256.0` when glyph bounds exceed the texture dimensions.
- **World Blood Splatter Parity (`BloodMark` / `SurfaceMarkKind::Blood`)**:
  - Added `LoadedMap::splatter_blood_nearby` in `src/frontend/map_view/sim.rs` to project blood/oil decals onto walls behind the impact direction and onto the floor below, and wired it into bot-hit, player-hit, and player-gib paths in `src/frontend/sdl3_window/player_loop.rs`.
- **Language Selection Parity (`LocalizationLoadFile` `0x101279f0`, `LoadUILocalizationLanguageConfig` `0x1003ac90`)**:
  - Parsed available `[Language]` sections from `Strings.ini` in `src/frontend/sdl3_window/settings.rs` and made the Language control in `src/frontend/sdl3_window/render.rs` / `input.rs` cycle languages and persist `[Engine] Language` to `Shine.ini`.

## Connected Items Still Partial or Unimplemented
1. **`Strings.ini` Runtime Key Lookup (`LocalizationLoadFile` `0x101279f0`)**
   - Load the selected language section from `Strings.ini` so localized UI/HUD strings can be resolved from the active language rather than hardcoded English labels.

2. **Bot Gibs & Death Blood Splatter (`sim.rs` bot death/gibbing)**
   - Project `splatter_blood_nearby` when bots die or are gibbed inside `LoadedMap::step_bots` (`src/frontend/map_view/sim.rs`) as well as on player hits.
