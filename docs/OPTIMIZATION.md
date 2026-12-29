# Performance Optimization & Code Splitting

Prioritized performance and build-time optimization opportunities for
`ShineNative` / `ShineWeb`. For verified rendering benchmarks, the
`SHINE_GL_STATS=1` profiler, and safe headless Xvfb benchmarking, see
[PROFILING.md](PROFILING.md) and [OpenGL_Improvements.md](OpenGL_Improvements.md).
For the broader roadmap, see [TODO.md](../TODO.md).

---

## Prioritized Optimization Opportunities

### 1. Persistent GPU VBOs for static `.slv` world geometry (Highest impact)
- **Where:** `src/frontend/gl_backend/modern.rs`, `src/frontend/map_view/render.rs`, `docs/PROFILING.md`
- **Problem:** The modern GL 3.3 Core / WebGL 2.0 shim re-emits and uploads roughly ~70k vertices (~3 MiB/frame on `enter.SLV`) every frame via the deferred staging VBO (`execute_queue`).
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
- **Where:** `src/frontend/map_view/render_surfaces.rs` (`point_depth_visibility`)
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
- **Where:** `src/frontend/map_view/render.rs`, `src/frontend/map_view/sim_bots.rs`, `src/frontend/map_view/sim/` (`compute_reverse_dijkstra_path`)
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
  - Extract stable bottom layers (`formats`, `engine`) into separate workspace crates (matching `shinemap`).
- **Expected impact:** Faster runtime hot loops, smaller WASM bundle, and dramatically faster incremental rebuilds/tests.
- **Verify:** Compare release binary size, `ShineWeb` WASM size, `SHINE_GL_STATS=1`, and incremental build times.

### 7. Gate procedural texture `glTexSubImage2D` uploads
- **Where:** `src/frontend/map_view/render.rs`
- **Problem:** Animated fire/water/plasma procedural textures upload via `glTexSubImage2D`. In the modern backend, any `glTexSubImage2D` call forces `execute_queue()`, flushing pending draws early.
- **Change:** Update procedural textures only when actually visible in the current frame, and strictly batch all procedural uploads *before* starting Pass 1 so they never split the deferred command queue mid-pass.
- **Expected impact:** Fewer unnecessary CPU texture updates and guaranteed single-barrier Pass 1+ rendering (`uploads/f` stays 2–4).
- **Verify:** `SHINE_GL_STATS=1` + `python3 scripts/test-gl-parity.py`.

---

## Remaining Large Non-`win32_bridge` Files

`src/win32_bridge/` is excluded from splitting work for now. Outside `src/win32_bridge/`, the largest remaining splitting candidates are:

- `src/frontend/map_view/render.rs`
- `src/engine/bot_logic/item_scoring.rs`
- `src/frontend/map_view/tests/ai_maps.rs`
- `src/frontend/map_view/sim/world_movers.rs`
