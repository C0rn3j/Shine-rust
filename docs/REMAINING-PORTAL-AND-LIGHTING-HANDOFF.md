# Remaining Portal and Lighting Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-VISUAL-AND-CONSOLE-PARITY-HANDOFF.md` have been investigated and implemented:
- **OG Weapon Inaccuracy Toggle (`src/frontend/map_view/types.rs`, `player_loop.rs`, `console.rs`, `tests.rs`)**:
  - Reversed `ServerFireHitscanAndSpawnImpact` (`0x1011b060`) and `w_pistol_hspread` / `w_pistol_vspread` (`600`) in `ShineEng.dll`.
  - Added `WeaponRulesOverrides.og_inaccuracy` (default `true`), `pistol_hspread`/`vspread`, `machinegun_hspread`/`vspread`, and the `og_inaccuracy [0|1]` console cvar + autocomplete entry.
- **Console Command Documentation (`docs/CONSOLE-COMMANDS.md`)**:
  - Documented all `ShineNative` console commands and cvars.
- **CTF Flag Chrome Layer (`src/frontend/map_view/render.rs`)**:
  - Switched `draw_loaded_flag`'s chrome overlay pass from `GL_EQUAL` to `GL_LEQUAL` to prevent depth-invariance flicker.

## Connected Items Still Partial or Unimplemented
1. **Map 3 Light Bleed & Waterline Boundary Pixels (`renderer`, `loader.rs`, `render.rs`)**
   - Investigate Map 3 lightmap/portal light bleed through walls and brown waterline boundary pixels where water meets air.

2. **`Enter` Mirror Portal Rendering (`render.rs`, `renderer`)**
   - Reverse `RendOGL.dll` / `ShineEng.dll` mirror portal rendering on `Enter` (`render_portal_surfaces_recursive`) to fix mirror camera/clip-plane orientation.

3. **Ultra Texture/Renderer Detail Option (`settings.rs`, `render.rs`, `loader.rs`)**
   - Add an optional `Ultra` graphics/texture-detail mode beyond the original 3-tier (`VSmall`/`VMed`/`VHigh`) presets as noted in `TODO.md`.
