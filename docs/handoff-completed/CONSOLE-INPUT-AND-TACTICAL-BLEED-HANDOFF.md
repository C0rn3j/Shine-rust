# Console Input Editing and Tactical Bleed Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `CONSOLE-HISTORY-AND-HUD-POLISH-HANDOFF.md` have been investigated and implemented:
- **Console Command History & Scrollback (`HandleConsoleKeyInput` `0x101469b0`, `RenderConsoleOutputLines` `0x10146340`, `RenderConsoleInputPrompt` `0x101464a0`)**:
  - Added `SDLK_PAGEUP` / `SDLK_PAGEDOWN` constants in `src/frontend/sdl3_window/ffi.rs` and wired `Up`/`Down` history recall (plus autocomplete list navigation when the popup has multiple matches) and `PageUp`/`PageDown` console scrollback in `src/frontend/sdl3_window/console.rs`, `input.rs`, and `mod.rs`.
  - Updated `draw_console_overlay` to scroll the 8-row autocomplete popup window to keep `console_ac_index` visible and display a scrollback offset indicator when scrolled up.
- **Tactical Per-Limb Damage Tracking (`ClientDrawHudAtlasIcon` `0x10022ff0`, `GetEntityInventoryItemFlags` `0x1005c320`, `ApplyEntityDamageAndKnockback` `0x101131e0`)**:
  - Removed the duplicate health-based body diagram and medipack icon in `src/frontend/sdl3_window/render.rs` so `draw_tactical_body_diagram_hud` (`tactical_organ_state_bits` from `tactical_organ_damage` and `tactical_bleed`) is the single source of truth.
  - Added height-based hitgroup selection (`legs`/`torso`/`head`) for splash damage in `src/frontend/sdl3_window/player_loop.rs`.

## Connected Items Still Partial or Unimplemented
1. **Console In-Line Cursor Editing (`HandleConsoleKeyInput` `0x101469b0`, `RenderConsoleInputPrompt` `0x101464a0`)**
   - Support `Left`/`Right`/`Home`/`End`/`Delete` cursor movement and mid-line insertion/deletion (`CConsole +0x48`), plus `Escape` dismissing the autocomplete popup before closing the console.

2. **Tactical Auto-Heal & Limb Damage Parity (`ApplyMedipackTacticalHealing` `0x101187d0`, `ApplyEntityDamageAndKnockback` `0x101131e0`)**
   - Verify `nOrgan_state & 0x4000` (`bAuto_heal_active`) semantics vs held medipack count, and audit bot hitscan/hazard damage paths in `src/frontend/sdl3_window/player_loop.rs` for height-based hitgroup assignment parity.
