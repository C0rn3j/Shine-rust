# Console History and HUD Polish Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `CONSOLE-AUTOCOMPLETE-AND-HUD-ATLAS-HANDOFF.md` have been investigated and implemented:
- **Console Autocomplete Popup & Logo Backdrop (`RenderConsoleAutocompletePopup` `0x101459e0`, `GetConsoleAutocompleteItemColor` `0x10145950`, `ConsoleLoadInterfaceLogo` `0x10145850`)**:
  - Loaded `Interface/logo` into `console_logo_tex` (`src/frontend/sdl3_window/mod.rs`) and rendered it behind the console overlay (`src/frontend/sdl3_window/console.rs`).
  - Added `ConsoleItemKind` color coding, `console_autocomplete_matches`, `Tab` cycling (`complete_console_input` in `src/frontend/sdl3_window/input.rs`), and the autocomplete popup in `draw_console_overlay`.
- **Small `Interface/iface` Digits & Tactical Body Diagram (`ClientDrawStatusHud` `0x10022430`, `ClientDrawHudAtlasIcon` `0x10022ff0`)**:
  - Wired small `Interface/iface` digits for weapon slots `1..9`, ammo count, and FPS counter in `src/frontend/sdl3_window/render.rs`.
  - Added the 7-region tactical body-health diagram (`(w - 60, 100)`) and medipack icon (`(21, h - 130)`) using exact `Interface/iface` subrects and `0.3s` bleed blink.

## Connected Items Still Partial or Unimplemented
1. **Console Command History & Scrollback (`RenderConsoleOutputLines` `0x10146340`)**
   - Add `Up`/`Down` command-history recall and `PageUp`/`PageDown` console scrollback (`CConsole +0xa4/+0xa8`) in `src/frontend/sdl3_window/console.rs` and `input.rs`.

2. **Tactical Per-Limb Damage Tracking (`nOrgan_state` in `ClientDrawHudAtlasIcon` `0x10022ff0`)**
   - Currently the 7 body diagram regions derive their yellow/red/blink state from overall `health`; track per-region damage/bleed bits (`torso`, `arms`, `legs`, `head`) when hit in `GameSession`.
