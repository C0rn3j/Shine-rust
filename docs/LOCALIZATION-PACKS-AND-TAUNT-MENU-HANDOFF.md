# Localization Packs and Taunt/Audio Wiring Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `STRINGS-LOCALIZATION-AND-BOT-GIBS-HANDOFF.md` (plus the console font effector mapping fix and localization pack analysis) have been investigated and implemented:
- **Console Font Effector Texture Mapping (`LoadRendererFontsAndGlyphMetrics` `0x20044f90`, `Data/Effectors/RudyBear/font.ses`)**:
  - Updated `load_all_renderer_fonts` in `src/frontend/sdl3_window/gl_textures.rs` and `src/frontend/sdl3_window/mod.rs` to resolve each font slot's effector (`Font_medium` -> `interface/font_menu`, `Font_large` -> `interface/font_large`, `Font_menu` -> `interface/stfont1`, `Font_boldmenu` -> `interface/stfont2`) via `EffectorScriptIndex` instead of loading `interface/font_medium` (which had mismatched glyphs/layout).
- **`Strings.ini` Runtime Key Lookup (`LocalizationLoadFile` `0x101279f0`)**:
  - Added `LocalizationTable` and `resolve_localized_data_subpath` in `src/frontend/sdl3_window/settings.rs` to parse `[<Language>]` (with `[English]` fallback) from `Data/Localization/<Language>/Strings.ini` or `Bin/Strings.ini`, reload on Language switch in `src/frontend/sdl3_window/input.rs`, and resolve bot-skill and command-menu strings in `src/frontend/sdl3_window/render.rs`.
  - Documented the full localization pack structure and required text/audio/video asset inventory in `docs/LOCALIZATION-PACKS.md`.
- **Bot Gibs & Death Blood Splatter (`src/frontend/map_view/sim.rs`)**:
  - Added `splatter_blood_nearby` calls across all bot death paths (`damage_bot_ray_with_rules`, `damage_bot_blaster_kind`, `damage_bots_splash_with_rules`, `apply_sonic_cloud_damage`, and `step_bots_with_rules_and_projectiles` bleed/drown/bot-vs-bot deaths) plus explosive gibbing (`amount >= 50` in `damage_bots_splash_with_rules`).

## Connected Items Still Partial or Unimplemented
1. **Localized Audio, Script, and Credits Path Resolution (`docs/LOCALIZATION-PACKS.md`)**
   - Wire `resolve_localized_data_subpath` into announcer/voice sound loading (`Sounds/coment/*.wav`, `Sounds/player/<char>/*.wav`), mission script loading (`Data/Scripts/*.txt`), `Interface.ini`, and `credits.ini` so dropping a `Data/Localization/<Language>/` pack overrides all text and audio cleanly.

2. **In-Game Taunt Menu (`ClientDrawAndHandleTauntMenu` `0x10025980`)**
   - Implement the 5-entry taunt menu (`TAU_STR1`..`TAU_STR5` from `LocalizationTable`) bound to the taunt key, displaying the localized taunts and posting the selected taunt to the HUD feed/console.

3. **Remaining `Strings.ini` UI Coverage (`UIBuild*` / `Scoreboard`)**
   - Wire remaining hardcoded English labels in `src/frontend/sdl3_window/render.rs` and `settings.rs` (`Desktop`, `Setup`, `Single`, `Multi`, `Quit`, `Yes`, `No`, `Ok`, `Cancel`, `SB_*`, `MOD1`..`MOD21`) through `LocalizationTable::get_or`.
