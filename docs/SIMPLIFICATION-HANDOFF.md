# Simplification Handoff

## Scope & Constraints

- Continue **simplification rewrites only** (reduce verbosity, duplication, and line count without changing behavior).
- **Do not split modules further** — the module splits under `src/frontend/map_view/` are already done.
- Per `AGENTS.md`:
  - Commit cleanly between passes.
  - Always verify after changes from `shine-rust/`:
    ```sh
    SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
    cargo build --release --bin ShineNative
    ```
  - Keep zero compiler warnings on Linux.
  - Do not claim Windows cross-builds (`i686-pc-windows-gnu`, `x86_64-pc-windows-gnu`) or runtime checks passed unless actually run.

## Current State

- Repository: `shine-rust/` on branch `main`, clean working tree.
- `HEAD`: `1561eb0` (18 commits ahead of `origin/main` at `2300a59`).
- Latest verification: `587 passed; 0 failed`, `cargo build --release --bin ShineNative` succeeded with **0 warnings**.
- Windows cross-builds were **not** run for these passes.

## Shared Helpers Introduced

Reuse these instead of writing inline copies:

- `src/frontend/map_view/types.rs` (re-exported via `map_view::*`):
  - `pub fn lcg_next(seed: &mut u32) -> u32`
  - `pub fn lcg_unit_f32(seed: &mut u32) -> f32`
  - `pub(super) fn push_capped<T>(items: &mut Vec<T>, cap: usize, item: T)`
  - `PolyBlendInstance::simple(origin, spec, frames, start_time)`
  - `pub(super) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32`
  - `pub(super) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3]`
  - `pub(super) fn len3(v: [f32; 3]) -> f32`
  - `pub(super) fn normalize3_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3]`
- `src/frontend/map_view/loader_entities.rs` (re-exported in `loader.rs` via `pub(super) use super::loader_entities::*;`):
  - `pub(super) fn ent_f32(ent, key, default, valid) -> f32`
  - `pub(super) fn ent_u32(ent, key) -> u32`
  - `fn ent_lower_nonempty(ent, key) -> Option<String>`
- `src/frontend/sdl3_window/console.rs`:
  - `Sdl3Window::persist_player_setup(&self)`
  - `step_console_autocomplete(&mut self, forward: bool) -> bool`
  - Local `cmd_arg` closure inside `execute_console_line`

## Completed Commits (`origin/main..HEAD`)

| Commit | Summary |
| --- | --- |
| `941a01a` | Group high-arity `map_view` render and barrel query params into structs |
| `a4e2cd3` | Replace complex tuples with `MissionLimits`, button defs, and sound/pose aliases |
| `c6f3560` | Split `map_view/render.rs` into `render_portals.rs` and `render_surfaces.rs` |
| `32c27c2` | Split `map_view/types.rs` into `particles.rs` and `sky.rs` |
| `765642d` | Split `map_view/types.rs` into `weapon_rules.rs` and `view_weapon.rs` |
| `ea9bdbf` | Split `map_view/sim.rs` into `sim_bots.rs` and `sim_effects.rs` |
| `2171192` | Split `map_view/loader.rs` into `loader_entities.rs` and `loader_materials.rs` |
| `90b47b1` | Simplify `weapon_rules`, `recognized_wall_uses_lightmap`, and mission parsing |
| `d72141c` | Simplify `loader_entities` parsing/`RotatingBrush` and `sim_effects` math/puffs |
| `d92f4cd` | Simplify `render_surfaces` fog/wave/depth math and `sim_effects` debris push |
| `d80e4f3` | Reuse `draw_smd_triangles`/`build_perp_basis` in `render.rs` and simplify bot cooldowns |
| `a04e6e2` | Add `PolyBlendInstance::simple` and deduplicate 10 struct literals |
| `61fb374` | Add generic `push_capped` helper and deduplicate `draw_held_weapon` loops |
| `817b086` | Simplify console command parsing, weapon drop, and autocomplete stepping |
| `4c5afdd` | Share `lcg_next`/`lcg_unit_f32` and `ent_f32`/`ent_u32` helpers across `map_view` and `player_loop` |
| `c09cf93` | Add `dot3`/`cross3`/`len3`/`normalize3_or` helpers and deduplicate sim/particle vector math |
| `51ed9f2` | Reuse `dot3`/`cross3`/`len3`/`normalize3_or` across render, portals, sim, and weapon modules |
| `1561eb0` | Reuse `ent_u32` for remaining `spawnflags` parses in `loader.rs` |

Simplification passes (`90b47b1`..`1561eb0`): **-324 net lines**.

## Current File Sizes

- `src/frontend/map_view/tests.rs`: 3,954 lines
- `src/frontend/map_view/render.rs`: 3,854 lines
- `src/frontend/map_view/sim.rs`: 2,758 lines
- `src/frontend/map_view/types.rs`: 2,650 lines
- `src/frontend/map_view/loader.rs`: 2,636 lines
- `src/frontend/sdl3_window/player_loop.rs`: 1,956 lines
- `src/frontend/map_view/loader_entities.rs`: 959 lines
- `src/frontend/sdl3_window/console.rs`: 863 lines
- `src/frontend/map_view/sim_effects.rs`: 843 lines
- `src/frontend/map_view/sim_bots.rs`: 809 lines
- `src/frontend/map_view/particles.rs`: 756 lines
- `src/frontend/map_view/loader_materials.rs`: 710 lines
- `src/frontend/map_view/render_portals.rs`: 707 lines
- `src/frontend/map_view/view_weapon.rs`: 640 lines
- `src/frontend/map_view/render_surfaces.rs`: 615 lines
- `src/frontend/map_view/weapon_rules.rs`: 516 lines
- `src/frontend/map_view/mod.rs`: 397 lines
- `src/frontend/map_view/sky.rs`: 224 lines
- `src/frontend/map_view/gl.rs`: 157 lines

## Good Next Targets

1. **Remaining inline `dot3`/`len3`/`normalize3_or` sites** in `map_view/`:
   - `render.rs`: lines 385, 2347, 2690 (and nearby `glNormal3f` / ray-plane math).
   - `render_portals.rs`: lines 238+, and verify any remaining manual plane dots.
   - `sim_bots.rs`: line 744 (`speed = len3(bot.velocity)`).
   - `loader_materials.rs`: line 702 (`nlen = len3(nsum)`).
   - `loader_entities.rs`: line 385 (`distance = len3(delta).max(1.0)`).
   - `loader.rs`: line 1853 (`d = len3(dir) * tr.fraction`), line 1250 (`sun_dir` normalization).
   - `types.rs`: lines 805, 812 (vector length in billboard/effect helpers) and line 176 (`length` in `alpha`).
2. **Remaining entity parse boilerplate**:
   - `loader_entities.rs`: lines 446 (`height`), 502 (`dmg`), 591 (`rotate`/`speed`) — reuse `ent_f32` where exact semantics match.
   - `loader.rs`: lines 114/126 (`style`/`lightstyle`), 321/326/331 (`inithealth`/`respawntime`/`ndebris`), 387 (`angle`).
3. **`src/frontend/sdl3_window/player_loop.rs`** (1,956 lines, mostly untouched by simplification passes so far):
   - Scan for repeated hitscan/projectile impact handling, duplicate `normalize`/vector math (can reuse `map_view` helpers if made `pub`), and repeated `native_*_path().ok_or_else(...).and_then(...)` persistence blocks.
4. **`src/frontend/map_view/render.rs`** (3,854 lines):
   - Look for repeated `draw_projectiles_and_effects` / `LoadedMap::render` GL state/quad setup, duplicate dlight sampling, or repeated bounds/distance checks.
5. **`src/frontend/map_view/sim.rs`** (2,758 lines):
   - Look for repeated trace-and-lerp hit patterns, duplicate entity-activation loops, or manual array-by-index arithmetic.

## Intentionally Left Alone

- `draw_tinted_textured_rect` / `draw_solid_rect` in `gl_textures.rs` (high-frequency OpenGL UI helpers).
- `step_player` / `step_player_with_actors` in `sim.rs` (25+ call sites with clear physics args).
- `parse_weapon_rules_from_script` in `weapon_rules.rs` (already a clean declarative `match` table).
- `skeleton.rs:61-63` clippy `suspicious_assignment_formatting` (purely `r[2]=-s;` spacing).
