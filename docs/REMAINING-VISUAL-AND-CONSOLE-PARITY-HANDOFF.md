# Remaining Visual and Console Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-MAP-AND-RENDER-PARITY-HANDOFF.md` have been investigated and implemented:
- **Post-Landing Lateral Slide (`src/frontend/map_view/sim.rs`)**:
  - Reversed `PlayerApplyMovementFriction` (`0x1011f9f0`) and `ApplyPlayerGroundFriction` (`0x10121710`) in `ShineEng.dll`.
  - Zeroed residual horizontal landing velocity `<= 20.0` when `wish_xy == [0.0, 0.0]` on air-to-ground landing in `step_player_with_actors`.
- **Map 4 (`Archaic Future`) Green Sludge (`src/renderer/formats/resource.rs`, `tests.rs`)**:
  - Updated `lava_wall_preview` to accept `Form = 1` and parse `RgbGen 'Fixed'` tints so `LavaGreen01` receives its green `[0.01, 1.0, 0.01, 1.0]` tint instead of falling back to untinted orange lava.
- **Map 4 Sky Ceiling Rocket Collision (`src/frontend/map_view/sim.rs`, `src/frontend/sdl3_window/player_loop.rs`)**:
  - Added `trace_world_sky_hit` using `trace_world_brush_texture_info` + `sky_texture_infos` so non-bouncing projectiles vanish silently on `SURF_SKY` surfaces instead of exploding.

## Connected Items Still Partial or Unimplemented
1. **Map 3 Light Bleed & Waterline Boundary Pixels (`renderer`, `loader.rs`, `render.rs`)**
   - Investigate Map 3 (`G_COD` / Map 3 `.slv`) lightmap/portal light bleed through walls and brown waterline boundary pixels where water meets air.

2. **`Enter` Mirror & CTF Flag Flicker (`render.rs`, `renderer`)**
   - Reverse `RendOGL.dll` / `ShineEng.dll` mirror portal rendering on `Enter` and CTF flag depth/draw-order handling to fix the `Enter` mirror and CTF flag flickering.

3. **OG Weapon Inaccuracy Toggle & Console Command Documentation (`player_loop.rs`, `console.rs`)**
   - Reverse OG weapon spread/inaccuracy cvars in `ShineEng.dll` (`WeaponSpread` / `cl_spread` / server toggle) and document all implemented `ShineNative` console commands.
