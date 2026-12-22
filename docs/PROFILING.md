# Rendering & Performance Profiling Guide (`ShineNative` / `ShineWeb`)

This document captures verified profiling methods, headless benchmarking rules, measured baselines, and optimization notes for the OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 rendering backend in `shine-rust`.

---

## 1. Built-in Live Profiler (`SHINE_GL_STATS=1`)

The modern GL shim (`src/frontend/gl_backend/modern.rs`) includes a zero-overhead (single boolean check when unset) per-second frame profiler enabled via environment variable:

```sh
SHINE_GL_BACKEND=modern SHINE_GL_STATS=1 ./target/release/ShineNative
```

Once per second on `stderr` and `shine-native.log`, it logs:

```text
SHINE_GL_STATS: 74.1 fps | uploads/f=3.0 | draws/f=836.0 | verts/f=70052 | cmds/f=2951
```

| Field | Meaning | Target / Healthy Range |
|---|---|---|
| `fps` | Average frames/sec over the last ~1s window | Hardware GPU: monitor refresh (120+); Mesa `llvmpipe` (800×600 `enter.SLV`): ~70+ |
| `uploads/f` | VBO uploads (`glBufferData` + `glBufferSubData`) per frame | **2–4** (1 per barrier: clear, swap, optional FBO/readback). If this jumps into the hundreds, something is calling `execute_queue()` inside a draw loop! |
| `draws/f` | `glDrawArrays` calls per frame | **< 1,000** on `enter.SLV` (menu: ~25). Critical for Firefox WebGL 2.0 IPC overhead. |
| `verts/f` | Total vertices uploaded per frame (56 bytes/vertex) | ~70k on `enter.SLV` (~3.9 MiB/frame) |
| `cmds/f` | Total replayed GL state + uniform + draw commands per frame | ~3,000 on `enter.SLV` (menu: ~60) |

---

## 2. Safe Headless Xvfb Benchmarking (Linux)

Always test against a **staged copy** of `NMG/HTT` (never mutate the original installation).

> **CRITICAL PROCESS-CLEANUP WARNING:**
> SDL3 intercepts `SIGINT` (`kill -INT`), which can cause `ShineNative` to ignore Ctrl-C / `SIGINT` in automated scripts and stay running in the background eating 200–300% CPU!
> **Always wrap headless runs with `timeout -s KILL <seconds>` and clean up with `kill -9` in a `trap`.**

### Reproducible Benchmark Script

```bash
#!/usr/bin/env bash
set -euo pipefail

STAGE=/tmp/htt_bench_stage
rm -rf "$STAGE"
mkdir -p "$STAGE/Bin"
ln -s /home/c0rn3j/_MOUNT_AI/HTT/NMG/HTT/Data "$STAGE/Data"
cp /home/c0rn3j/_MOUNT_AI/HTT/NMG/HTT/Bin/*.ini "$STAGE/Bin/"
sed -i -E \
  's/^(fullscreen[[:space:]]*=[[:space:]]*).*/\10/i;
   s/^(width[[:space:]]*=[[:space:]]*).*/\1800/i;
   s/^(height[[:space:]]*=[[:space:]]*).*/\1600/i;
   s/^(Intro_played[[:space:]]*=[[:space:]]*).*/\11/i;
   s/^(WelcomeWin[[:space:]]*=[[:space:]]*).*/\10/i' \
  "$STAGE/Bin/Shine.ini"

Xvfb :98 -screen 0 1024x768x24 -nolisten tcp >/dev/null 2>&1 &
XVFB_PID=$!
GAME_PID=""
trap 'kill -9 $GAME_PID $XVFB_PID 2>/dev/null || true' EXIT
sleep 1

cd "$STAGE/Bin"
unset WAYLAND_DISPLAY
export DISPLAY=:98 SDL_VIDEODRIVER=x11 SDL_AUDIODRIVER=dummy
export LIBGL_ALWAYS_SOFTWARE=1     # Deterministic CPU Mesa llvmpipe baseline; unset to test real GPU
export SHINE_GL_BACKEND=modern     # Or "legacy" for A/B comparison
export SHINE_GL_STATS=1

timeout -s KILL 10s /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/target/release/ShineNative \
  >/tmp/shine_bench.out 2>/tmp/shine_bench.err &
GAME_PID=$!
sleep 2

WIN_ID=$(DISPLAY=:98 xdotool search --onlyvisible --name "Shine" | head -n 1 || true)
if [ -n "$WIN_ID" ]; then
    # Open console, load map enter, wait for steady-state frames
    DISPLAY=:98 xdotool windowfocus "$WIN_ID" key grave
    sleep 0.2
    DISPLAY=:98 xdotool type --delay 15 "map enter"
    DISPLAY=:98 xdotool key Return
    sleep 4
    # Optional screenshot capture for A/B pixel comparison:
    DISPLAY=:98 xwd -silent -id "$WIN_ID" -out /tmp/shine_frame.xwd
    ffmpeg -y -loglevel error -i /tmp/shine_frame.xwd -frames:v 1 /tmp/shine_frame.png
fi

kill -9 $GAME_PID 2>/dev/null || true
wait $GAME_PID 2>/dev/null || true
grep -E "GL backend|SHINE_GL_STATS|error|fail" /tmp/shine_bench.err || true
```

### Tips for Pinpointing Specific Camera Spots
- Enable in-game FPS counter via Settings → Game Options → `Show FPS` (or inspect `SHINE_GL_STATS` stderr output).
- Known stress spot on `enter.SLV`: standing around `(112, 16, -205)` looking into the main hall (brings maximum surface count + multi-layer wall surfaces + portals into the frustum).
- Always run A/B comparisons between `SHINE_GL_BACKEND=legacy` and `SHINE_GL_BACKEND=modern` with identical `Shine.ini` and resolution (`800×600` or native) and visually diff captured PNGs.

---

## 3. Historical Optimization Log & Verified Baselines (`enter.SLV`, 800×600, Mesa `llvmpipe`)

Measured at spawn `(-224, -384, 51)` on `enter.SLV` (3,610 surfaces, 10,735 tris):

| Stage | Backend | `uploads/f` | `draws/f` | `verts/f` | `cmds/f` | `llvmpipe` FPS | Notes |
|---|---|---:|---:|---:|---:|---:|---|
| Reference | Legacy GL 1.1 | n/a | n/a | n/a | n/a | **23 FPS** | Desktop Compatibility Profile |
| 1. Initial shim | Modern GL 3.3 Core | ~5,354 | ~5,354 | ~81k | ~64k+ | ~10–15 FPS | Orphaned 256 KB VBO on **every** `glEnd()` (~1.3 GB/f alloc + Firefox WebGL zero-fill!) |
| 2. Ring VBO + auto-batch | Modern GL 3.3 Core | ~5,354 | ~5,354 | ~81k | ~24k | **32 FPS** | Eliminated per-draw orphans, but interleaved `glBufferSubData` + `glDrawArrays` stalled real GPUs (48 FPS on hardware GPU) & Firefox IPC |
| 3. Deferred single-upload + inline LM | Modern GL 3.3 Core | **3.0** | 5,354 | 81,304 | 23,883 | **46.9 FPS** | Eliminated busy-VBO stalls, but 1,539 `extra_wall_layers` surfaces still ran unbatched 3-pass draws |
| 4. Full Pass 1 + extra/cutout/detail/portal batching (`ac6a918`) | Modern GL 3.3 Core | **3.0** | **836.0** | **70,052** | **2,951** | **74.1 FPS** | **3.2× faster than Legacy GL 1.1** on `llvmpipe`; 6× fewer draws, 7.7× fewer GL commands |

---

## 4. Exact Per-Pass Draw Breakdown (`enter.SLV`, post-`ac6a918`)

Knowing where the **remaining ~836 draws/frame** live saves re-profiling from scratch:

| Render Pass | Draws / Frame | Verts / Frame | Notes & Next Optimization Opportunity |
|---|---:|---:|---|
| **`p1_unbatched`** (`render.rs`) | **~450** | ~6,201 | Breakdown: **248 `mover`/rotator** surfaces, **126 `extra` w/ fog or mover**, 6 cutout movers, 5 no-lightmap. Grouping movers that share the same `(lift_idx / rot_idx, cull, tex, lm)` or transforming static-offset movers on CPU into `batched_opaque` would cut ~300+ more draws. |
| **`trans`** (Pass 4 translucent/additive, `render.rs`) | **~195** | ~6,150 | Back-to-front depth-sorted translucent surfaces. Additive (`GL_ONE, GL_ONE` / `GL_SRC_ALPHA, GL_ONE`) surfaces are order-independent and could be batched by texture if needed; translucent surfaces that also have lightmaps still do 2 passes (`base` + `lightmap`) and could use `set_lightmap_texture`. |
| **`p1_batched`** (`render.rs`) | **~71** | ~29,517 | **2,158 static opaque + cutout + `additive_env_layers` + `extra_wall_layers` surfaces** merged into 71 draws! |
| **`portals`** (`render_portals.rs`) | **~47** | ~17,415 | Mirror/portal reflections already batched via single-pass lightmap + texture-key sort. |
| **HUD / viewmodel / marks / flares** | **~53** | ~4,850 | Includes bitmap font quads, HUD icons, viewmodel + chrome sphere-map pass. |
| **`ent`** (models, bots, pickups, trees) | **~18** | ~4,593 | Low draw count; CPU skinning/vertex emission is tiny unless many bots are active. |
| **`detail`** (`render.rs`) | **~2** | ~1,320 | Already batched per detail layer + AABB distance culled. |
| **`dlight`** (`render.rs`) | **0** *(idle)* | 0 | Spikes during weapon fire/explosions (`for surf in &self.surfaces` per active dlight — check if dynamic light spikes cause drops in combat!). |

### How to Temporarily Measure Per-Pass Draws Again
If you ever need to re-profile a different map (e.g. `dem.slv`, `halls.slv`, `af.slv`), add a temporary `stats_snapshot()` helper on `ModernGlState`:

```rust
pub(crate) fn stats_snapshot(&self) -> (bool, u64, u64) {
    let pending_draws = self.commands.iter().filter(|c| matches!(c, Cmd::Draw { .. })).count() as u64;
    (
        self.stats.enabled,
        self.stats.draws + pending_draws,
        self.stats.verts + self.staged_vertices.len() as u64,
    )
}
```

Sample `(draws, verts)` before and after each pass in `MapView::render_with_options` and log deltas once per second.

---

## 5. Key Performance & Correctness Lessons Learned (Do Not Regress!)

### 1. Never call `glBufferData(..., NULL, GL_STREAM_DRAW)` per draw
- In OpenGL, reallocating a 256 KB buffer 5,000 times/frame thrashes GPU memory allocators.
- In **Firefox / WebGL 2.0**, the WebGL security spec forces the browser to **zero-fill** every newly allocated buffer (`memset(0)`), turning 5,000 orphans into >1 GB/frame of CPU memory writes!
- **Rule:** Keep the deferred single-upload command queue (`execute_queue`), which uploads at most ~2–3 times per frame.

### 2. Never interleave `glBufferSubData` and `glDrawArrays` on the same VBO
- Even at non-overlapping byte offsets, `glBufferSubData` is synchronized by spec. Mesa, NVIDIA, AMD, and ANGLE treat writes to a VBO with pending `glDrawArrays` as busy and insert staging copies / memory barriers on every call.
- **Rule:** Accumulate all vertices in `staged_vertices`, record `Cmd::Draw` in `commands`, and issue **one** orphan + **one** `glBufferSubData` before replaying all `glDrawArrays`.

### 3. Watch out for silent `execute_queue()` triggers inside hot loops
Any call to these functions forces a GPU barrier (`execute_queue()`):
- `glClear`, `glReadPixels`, `glCopyTexImage2D`, `glCopyTexSubImage2D`
- `glTexImage2D`, `glTexSubImage2D`, `glTexParameteri`, `glTexParameterf`, `glDeleteTextures`
- `gl_backend::flush()` (used before `glCompressedTexImage2D`, FBO binds, and `SDL_GL_SwapWindow`)

If `SHINE_GL_STATS=1` ever shows `uploads/f` jumping above ~5, look for one of those calls happening inside a per-surface or per-entity loop! *(Common culprit on desktop: `is_point_depth_visible` calling `glReadPixels(GL_DEPTH_COMPONENT)` for every visible lens flare — each flare forces a flush + synchronous GPU pipeline stall! Consider switching desktop to `trace_ray` or batching occlusion checks if flares ever cause stutters.)*

### 4. `extra_wall_layers` and `additive_env_layers` dominate Pass 1 on shipped maps
- On `enter.SLV`, **1,539 of ~2,300 visible surfaces** carry `extra_wall_layers` (mostly `WallEffectBlend::Alpha` / `VertDecay` / `Additive`).
- All `WallEffectBlend` modes (`Additive`, `AdditiveAlpha`, `Alpha`, `VertDecay`, `Opaque`) are **linear with respect to lightmap multiplication**:
  $$\text{blend}(D, E, \alpha) \cdot L = \text{blend}(D \cdot L,\; E \cdot L,\; \alpha)$$
- Batching them via `u_lightmap` (`GL_TEXTURE1`) sorted by `(layer_idx, cull_mode, blend_kind, tex_id, lightmap_id)` preserves exact layer order and visual parity while eliminating ~4,200 draws/frame.

### 5. Pass 1 currently lacks PVS culling
- Notice `render_portals.rs` calls `self.surface_pvs_visible_from_leaf(...)`, whereas main Pass 1 (`render.rs:1061`) only runs `aabb_outside_frustum(...)`.
- When standing in a corner facing into the rest of the map (e.g. `(112, 16, -205)` on `enter.SLV`), walls behind solid rooms still pass frustum culling and get emitted on the CPU and rasterized into the depth buffer.
- Enabling verified PVS culling in Pass 1 (once edge cases around area portals / breakables / camera-inside-solid are confirmed safe) would cut CPU vertex emission (`verts/f`) and overdraw even further on large maps.

### 6. WebGL 2.0 / Firefox-Specific Notes
- **Opaque canvas (`SDL_GL_ALPHA_SIZE = 0`):** Required so subtractive blend modes (`GL_ZERO, GL_ONE_MINUS_SRC_COLOR` on bullet decals) don't zero out canvas alpha and bleed the HTML background through the scene.
- **No unbound sampler warnings:** `ModernGlState::init` binds a 1×1 white `fallback_white_tex` to both `GL_TEXTURE0` and `GL_TEXTURE1` so Firefox/Chrome never emit `"texture bound to texture unit N is not renderable"` warnings (which also tank WebGL FPS via console spam).
- **WebGL `glGetError()` / console check:** Always check the browser DevTools console when testing `ShineWeb` — even a single per-frame WebGL warning severely degrades Firefox framerate.
- **Next big win for WebGL / 60–120 FPS everywhere:** Move static `.slv` surface geometry into **persistent GPU VBOs** created once at map load (Part 2 of `docs/OpenGL_Improvements.md`), eliminating the ~3–4 MiB/frame CPU vertex assembly and WASM→JS→GPU-process `bufferSubData` copy altogether.
