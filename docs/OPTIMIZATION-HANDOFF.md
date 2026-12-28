# Optimization & Code Splitting Handoff

This document captures prioritized performance and build-time optimization opportunities beyond module splitting for `ShineNative` / `ShineWeb`. For verified rendering benchmarks, the `SHINE_GL_STATS=1` profiler, and safe headless Xvfb benchmarking, see [PROFILING.md](PROFILING.md) and [OpenGL_Improvements.md](OpenGL_Improvements.md). For prior line-count simplification notes, see [SIMPLIFICATION-HANDOFF.md](SIMPLIFICATION-HANDOFF.md). For the broader roadmap, see [TODO.md](TODO.md).

---

## Prioritized Optimization Opportunities

### 1. Persistent GPU VBOs for static `.slv` world geometry (Highest impact)
- **Where:** `src/frontend/gl_backend/modern.rs`, `src/frontend/map_view/render.rs`, `docs/PROFILING.md`
- **Problem:** The modern GL 3.3 Core / WebGL 2.0 shim currently re-emits and uploads roughly ~70k vertices (~3 MiB/frame on `enter.SLV`) every frame via the deferred staging VBO (`execute_queue`).
- **Change:** Build immutable GPU VBOs once at map load for static `.slv` surfaces, with index/draw ranges sorted by `(cull_mode, texture_id, lightmap_id)`. Keep dynamic movers, entities, particles, and viewmodel on the existing deferred streaming queue.
- **Expected impact:** Largest framerate win on Firefox/WebGL 2.0 (eliminates WASM→JS→GPU `bufferSubData` copy) and Mesa `llvmpipe`, plus lower CPU frame time on desktop.
- **Verify:** Compare `SHINE_GL_STATS=1` (`uploads/f`, `draws/f`, `verts/f`, `cmds/f`) and run `python3 scripts/test-gl-parity.py`.

### 2. Verified PVS culling in main Pass 1
- **Where:** `src/frontend/map_view/render.rs` (compare with `src/frontend/map_view/render_portals.rs`)
- **Problem:** `render_portals.rs` already calls `surface_pvs_visible_from_leaf(...)`, whereas main Pass 1 relies on frustum AABB culling (`aabb_outside_frustum`) only. On enclosed maps, rooms behind solid walls still emit vertices on CPU and rasterize into the depth buffer.
- **Change:** Enable `surface_pvs_visible_from_leaf` in main Pass 1 after verifying edge cases around area portals, breakables, and camera-inside-solid leaves.
- **Expected impact:** Lower `verts/f` and fragment overdraw on large/enclosed maps (`enter.SLV`, `dem.slv`, `halls.slv`).
- **Verify:** `SHINE_GL_STATS=1` + `python3 scripts/test-gl-parity.py` across all shipped suites, including portal and breakable shots.

### 3. Eliminate per-flare desktop `glReadPixels(GL_DEPTH_COMPONENT)` GPU stalls
- **Where:** `src/frontend/map_view/render_surfaces.rs` (`point_depth_visibility`, line `859`)
- **Problem:** On desktop, every visible lens flare calls `glReadPixels(GL_DEPTH_COMPONENT, GL_FLOAT)`. In the modern backend, `glReadPixels` triggers `execute_queue()` plus a synchronous CPU/GPU pipeline flush, splitting the frame's single upload and causing stalls.
- **Change:** Switch desktop to the `LoadedMap::trace_ray` occlusion check already used on Emscripten/WebGL 2.0, or batch flare depth reads into a single pass after opaque geometry.
- **Expected impact:** Keeps `uploads/f` in the healthy 2–4 range even when many flares are visible and removes mid-frame GPU stalls.
- **Verify:** `SHINE_GL_STATS=1` in high-flare camera views and `python3 scripts/test-gl-parity.py`.

### 4. Batch Pass 1 movers & Pass 4 additive surfaces + spatially cull dynamic lights
- **Where:** `src/frontend/map_view/render.rs`, `docs/PROFILING.md`
- **Problem:**
  - On `enter.SLV`, `p1_unbatched` accounts for ~450 of ~836 draws/frame (~248 mover/rotator surfaces and ~126 extra-wall-layer surfaces with fog or mover transforms).
  - Pass 4 (`trans`, ~195 draws/frame) sorts translucent surfaces back-to-front even for order-independent additive blends (`GL_ONE, GL_ONE` / `GL_SRC_ALPHA, GL_ONE`), and lightmapped translucent surfaces still run 2 passes instead of `u_lightmap`.
  - Active dynamic lights linearly scan `&self.surfaces` per active light during combat.
- **Change:**
  - Group mover surfaces by `(lift/rot idx, cull, tex, lm)` or transform simple movers on CPU into `batched_opaque`.
  - Separate order-independent additive surfaces into texture-sorted batches and use single-pass dual-texture lightmaps where valid.
  - Add a coarse spatial grid, BSP-leaf filter, or radius-AABB prefilter for dynamic-light surface queries.
- **Expected impact:** Cuts hundreds of draw calls per frame on `enter.SLV` and prevents frame drops during intense weapon fire/explosions.
- **Verify:** `SHINE_GL_STATS=1` (`draws/f`) + `python3 scripts/test-gl-parity.py` (check translucent ordering parity).

### 5. Reuse per-frame scratch buffers & cache static navigation graph data
- **Where:** `src/frontend/map_view/render.rs`, `src/frontend/map_view/sim_bots.rs` (`1143–1160`), `src/frontend/map_view/sim/` (`compute_reverse_dijkstra_path`)
- **Problem:**
  - Render passes allocate fresh `Vec`/`HashMap` collections per frame (e.g., `break_scale`, `uses`, `detail_batch`, `stencil_shadow_volumes`).
  - Bot step ticks allocate ~15+ event/queue `Vec`s per call.
  - `compute_reverse_dijkstra_path` rebuilds `rev_adj: Vec<Vec<usize>>` from the waypoint graph on every call even though the static graph topology does not change after map load.
- **Change:**
  - Store reusable scratch buffers on the renderer/map/step context and `.clear()` them each frame instead of reallocating.
  - Prefer `sort_unstable_by_key` where key ordering is total and stability is unnecessary.
  - Precompute and cache `rev_adj` once when loading/reloading navigation data.
- **Expected impact:** Less allocator churn and lower tail latency during combat with many bots.
- **Verify:** `cargo test --lib` (unit parity) + frame-time checks with `SHINE_GL_STATS=1`.

### 6. Release profile & workspace-crate compile-time tuning
- **Where:** `Cargo.toml`
- **Problem:**
  - `Cargo.toml` currently has no `[profile.release]` tuning block (`lto`, `codegen-units`).
  - Full `cargo test --lib` rebuilds take ~3.5–4 min because `formats`, `engine`, `renderer`, and `frontend` live in one monolithic crate (`shine-launcher`).
- **Change:**
  - Add `[profile.release]` with `lto = "thin"` and benchmark `codegen-units = 1` for CPU math / `llvmpipe` / smaller `ShineWeb` WASM output.
  - Once module splitting settles, extract stable bottom layers (`formats`, `engine`) into separate workspace crates (matching `shinemap`).
- **Expected impact:** Faster runtime hot loops, smaller WASM bundle, and dramatically faster incremental rebuilds/tests.
- **Verify:** Compare release binary size, `ShineWeb` WASM size, `SHINE_GL_STATS=1`, and incremental build times.

### 7. Gate procedural texture `glTexSubImage2D` uploads
- **Where:** `src/frontend/map_view/render.rs` (`1593–1998`)
- **Problem:** Animated fire/water/plasma procedural textures upload via `glTexSubImage2D`. In the modern backend, any `glTexSubImage2D` call forces `execute_queue()`, flushing pending draws early.
- **Change:** Update procedural textures only when actually visible in the current frame, and strictly batch all procedural uploads *before* starting Pass 1 so they never split the deferred command queue mid-pass.
- **Expected impact:** Fewer unnecessary CPU texture updates and guaranteed single-barrier Pass 1+ rendering (`uploads/f` stays 2–4).
- **Verify:** `SHINE_GL_STATS=1` + `python3 scripts/test-gl-parity.py`.

---

## Codebase Splitting Status

> **Note:** `src/win32_bridge/` is intentionally excluded from splitting work for now.

### Completed — Wave 1
- `src/renderer/formats/resource.rs` (`3,857L` → facade + `textures.rs`, `wall_scripts.rs`, `shader_effects.rs`, `world_specs.rs`, `tests.rs`) — commit `2e5beec0`
- `src/engine/runtime.rs` (`4,218L` → facade + `config_vars.rs`, `platform.rs`, `commands.rs`, `subsystems.rs`, `game_loop.rs`, `tests.rs`) — commits `40ebc930`, `dc62a55a`
- `src/engine/bot_logic.rs` (`7,712L` → facade + `parser.rs`, `profile.rs`, `navigation.rs`, `item_scoring.rs`, `combat.rs`, `mode_scoring.rs`, `tests.rs`) — commit `26be6fa9`

### Completed — Wave 2
- `src/frontend/sdl3_window/gl_textures.rs` (`2,091L` → facade + `upload.rs`, `ui_draw.rs`, `preview_3d.rs`, `gamma.rs`) — commit `7d07a40b`
- `src/frontend/sdl3_window/settings.rs` (`2,391L` → facade + `layout.rs`, `options.rs`, `controls_layout.rs`, `loaders.rs`) — commit `91276d2e`
- `src/frontend/map_view/sim.rs` (`5,958L` → facade + `rotators.rs`, `spawns.rs`, `combat.rs`, `nav_paths.rs`, `world_movers.rs`, `physics_pickups.rs`) — commit `c4ea615f`
- `src/frontend/map_view/types.rs` (`4,452L` → facade + `surface.rs`, `effects.rs`, `world.rs`, `animation.rs`, `bot_actor.rs`) — commit `a772634e`

### Completed — Wave 3
- `src/frontend/sdl3_window/session.rs` (`1,819L` → facade + `weapons.rs`, `springs.rs`, `gameplay.rs`, `tests.rs`) — commits `8bb80d1e`, `3c0cdf32`
- `src/frontend/sdl3_window/render.rs` (`2,632L` → `1,497L` + `pulses.rs`, `sub_windows.rs`) — commits `622977d6`, `3c0cdf32`
- `src/frontend/sdl3_window/mod.rs` (`2,705L` → `962L` + `map_demo.rs`, `movies.rs`, `snapshot.rs`) — commit `0a27c2e0`
- `src/frontend/sdl3_window/tests.rs` (`2,026L` → facade + `staged.rs`, `settings_ui.rs`, `audio_gameplay.rs`) — commit `bf2b7deb`
- `src/frontend/map_view/tests.rs` (`8,660L` → facade + `weapons_pathing.rs`, `movement_physics.rs`, `materials_world.rs`, `movers_portals.rs`, `effects_models.rs`, `ai_maps.rs`) — commit `b8f2fb5b`

### Completed — Wave 4
- `src/frontend/sdl3_window/input.rs` (`1,571L` → `661L` + `menu_actions.rs`) — commit `34948e1b`
- `src/frontend/sdl3_window/console.rs` (`1,509L` → `730L` + `dispatch.rs`) — commit `fb0c8279`
- `src/renderer/formats/sma.rs` (`1,738L` → facade + `slot_state.rs`, `preview_gates.rs`, `clock_parse.rs`, `tests.rs`) — commit `7f7defcd`
- `src/renderer/formats/skeleton.rs` (`1,689L` → facade + `pose.rs`, `skinning.rs`, `parse.rs`, `tests.rs`) — commit `f3d2593e`
- `src/frontend/map_view/loader.rs` (`3,202L` → `2,356L` + `helpers.rs`, `demo_models.rs`) — commit `9c47995c`

### Completed — Wave 5 (15,614L decomposed; `862aa5bd` is unrelated parallel-session commit)
- Wave 4 warning cleanup: fixed `ambiguous_import_visibilities` in `src/frontend/map_view/loader.rs` and removed unused test import in `src/renderer/formats/skeleton/tests.rs` — commit `eb8014db`
- `src/frontend/map_view/sim_bots.rs` (`5,671L` → `488L` + `helpers.rs` `508L`, `nav_helpers.rs` `604L`, `combat.rs` `1,280L`, `objectives.rs` `1,364L`, `patrol.rs` `722L`, `movement.rs` `1,134L`) — commit `d7605a36`
- `src/frontend/map_view/loader.rs` (`2,365L` → `1,043L` + `materials.rs` `607L`, `world_effects.rs` `268L`, `impact_anims.rs` `241L`, `models.rs` `538L`, alongside existing `helpers.rs` `697L` & `demo_models.rs` `172L`) — commits `f48023ab`, `2c1141b8`
- `src/frontend/sdl3_window/player_loop.rs` (`1,961L` → `785L` + `bot_events.rs` `358L`, `combat_weapons.rs` `481L`, `projectiles_explosions.rs` `451L`) — commits `a9e9c165`, `2c1141b8`
- `src/frontend/map_view/particles.rs` (`1,512L` → `452L` + `teleporter.rs` `219L`, `config.rs` `515L`, `tests.rs` `336L`) — commit `3e5e5849`
- `src/engine/demo.rs` (`1,449L` → `18L` facade + `protocol.rs` `356L`, `playback.rs` `362L`, `recorder.rs` `142L`, `tests.rs` `589L`, alongside existing `death.rs`, `fire.rs`, `impact.rs`, `object_state.rs`, `player_state.rs`, `snapshot.rs`) — commit `dd4663d6`
- `src/frontend/gl_backend/modern.rs` (`1,382L` → `844L` + `state.rs` `327L`, `matrix.rs` `240L`) — commits `2b9ad359`, `bfd3b0cb` (also fixed missing `GL_COMBINE_RGB` import in `modern/state.rs`)
- `src/renderer/formats/effector.rs` (`1,274L` → `12L` facade + `cursor.rs` `119L`, `script.rs` `219L`, `ui.rs` `659L`, `tests.rs` `271L`) — commit `63d5cc11`

### Remaining Large Non-`win32_bridge` Files (Wave 6+ Candidates)
Every file outside `src/win32_bridge/` and `src/frontend/map_view/render.rs` is now ≤ `1,740L`:
- `src/frontend/map_view/render.rs` (`6,134L` — skipped in Waves 4–5 due to live concurrent edits)
- `src/engine/bot_logic/item_scoring.rs` (`1,740L`)
- `src/frontend/map_view/tests/ai_maps.rs` (`1,674L`)
- `src/frontend/map_view/sim/world_movers.rs` (`1,641L`)
- `src/engine/bot_logic/combat.rs` (`1,602L`)
- `src/engine/bot_logic/tests.rs` (`1,506L`)
- `src/frontend/map_view/sim/nav_paths.rs` (`1,502L`)
- `src/frontend/sdl3_window/render.rs` (`1,497L`)
- `src/frontend/map_view/tests/{movement_physics,materials_world,weapons_pathing,effects_models,movers_portals}.rs` (`1,323L–1,464L`)
- `src/frontend/map_view/sim_bots/objectives.rs` (`1,364L`)
- `src/frontend/map_view/sim_effects.rs` (`1,357L`)

---

## Operational Note: Build Disk Usage

`/home/c0rn3j/_MOUNT_AI` (`/dev/mapper/ArchVol-root`) previously hit `100%` (`<1 GiB` free), causing `rustc-LLVM ERROR: No space left on device`. Space has since been freed (`~111 GiB` free as of Wave 3); keep an eye on obsolete `target/*` scratch directories if it fills up again.
