# OpenGL Improvements & Modern Rendering Architecture

## Current vertex layout

The Modern backend streams 44 bytes per vertex: position, base UV, float
RGBA and lightmap UV at locations 0–3. This saves 12 bytes per submitted
vertex (21.4%) compared with the previous layout. Both backends receive
explicit chrome coordinates computed from entity axes (`RendOGL` `20043de0`).
Normals remain available to the CPU for lighting and UV generation. The
normal attribute and fixed-function texture generation described in the
original proposal below have been retired.

## Current lighting behavior

The original shim proposal below predates the Enter catwalk comparison. Its DOT3
and vertex-alpha detail examples are obsolete. The following addresses are in
`RendOGL.dll`:

- `2005f020` requires `UseBumpmap`, multitexture, NV register combiners and cube
  maps. Without them, `200398a0` skips `_bump` lookup and `2003ced0` rejects
  bump layers. Both native backends use this fallback. The staged original
  logged `Bump mapping: disabled` with the High preset on llvmpipe.
- `200460b0` and `200461b0` select `NoLightStylesFlare` for indices 128–255.
  The shipped setting disables those contributions independently of regular
  light styles. To enable them, set `NoLightStylesFlare = false` under `[render]`.
- `20073ce0` and `20074260` finish the material stages before `20073200` reads
  UV set 0 for detail. On the catwalk pipe this is the scaled chrome reflection
  (`20043bc0`, `20043f90`). Mode 5 in `20080c80` blends detail RGB with
  `127/255` using the RGB mask from `Lens/dot_r`. The mask coordinates are
  `0.5 + (local_eye.xy - position.xy) / radius`.

Run `python3 scripts/test-gl-parity.py --suite enter_catwalk` locally with the
private installation to check the gradient and the direction of the pipe detail.
This compares native backends; verification against the original requires a
separate fixed-camera demo capture.

## Diagnosing bump mapping in the original OpenGL renderer

The workspace capture `dejaime_shinelog.txt` (RTX 4060 Ti, NVIDIA 581.29)
reports **using** `GL_ARB_multitexture`, `GL_NV_register_combiners` and
`GL_EXT_texture_cube_map`, followed by `Bump mapping: disabled`. For the
baseline DLL, `2007b610` clears the flags, calls `2005f020` and prints the
result. With those three checks passed, the remaining failed check is the
integer `r_UseBumpmap` at `200a4cc8` (default zero) at detection time.
The capture does not establish which setting or preset supplied that value.
The local `NMG/HTT/Bin/Shine.ini` has both `[Render] UseBumpmap` and
`[OpenGL] NV_register_combiners` off; it differs from the captured run.

The Dec 24 `captures/ShineLog.txt` (RTX 4090, NVIDIA 620.85.02) repeated the same
result across six renderer initializations (lines 1529, 3072, 4574, 6075,
7575, 9074). All six accept the three extensions, report four active ARB
texture units, use NV vertex programs, ignore NV texture shaders and select
GF2. There is no enabled bump pass in those startup reports. The AMD
`captures/crash_requiem_ShineLog (1).txt` also reports both system HW
effector failures with `Hardware Effectors not supported`, so these messages
are poor evidence of a fault specific to the NVIDIA path.

### Original bump pass reads the wrong UV stride

`screenshots/Enter_Forced_Bumpmap.jpg` shows long dark wedges across the
room with the floor grille and weapon still visible. The Dec 26 20:58
`captures/ShineLog.txt` predates the 21:02 image and reports AMD Renoir
with no NV register combiners in both initializations. It cannot confirm
that the screenshot exercised the following bug.

`2006fbc0` selects an interleaved layout from `200ab3f8`. The five
(stride, UV offset) pairs in bytes are (24,16), (32,16), (40,16),
(36,28), (32,24). Ordinary single-texture drawing at `2007286e` passes
the batch stride to `glTexCoordPointer`. In contrast `20075f80` modes
0–4 select client unit 0 and use the same UV base but push zero at
`2007605f` for `glTexCoordPointer(2, GL_FLOAT, 0, base + uv_offset)`.
OpenGL advances 8 bytes. For the 24-byte layout vertex 1 samples bytes
24–31 (its X/Y position) instead of 40–47 (its UV). This can stretch
texture samples even on a cold start. It does not change vertex positions.
The tangent calculation at `20075580` also assumes UV offset 16; check
the actual layout before attributing a second failure to that assumption.

`Shine.exe` redirects only `20076068` to pass the active batch stride.
Compare the same view with `SHINE_FIX_BUMP_STRIDE=0` and with the default.
Look for `RendOGL first bump UV draw` in the default run's `shine-rust.log`;
installation alone does not establish that the draw ran. The hooks-only
test invokes the DLL with mock GL callbacks, including unit 1's unchanged
16-byte vector stride. Visual results on NVIDIA remain unverified.

### RTX 3060: UV generation can overwrite positions before the draw

The Dec 26 21:11 `captures/ShineLog.txt` reports `enabled (DOT3)` twice
on the RTX 3060 Laptop GPU. `captures/shine-rust.log` records a first
corrected draw with stride 32 and UV offset 16. The user still observed
stretched surfaces (`screenshots/Enter_Forced_Bumpmap2.jpg`).

Before drawing, `20074136` and `20074699` call `2004a040`. It generates
coordinates and applies modifiers at `vertex + uv_offset + 8 * set`.
For that 32-byte layout, sets 0 and 1 fit. A write to set 2 replaces the
next vertex's X/Y and runs past the batch on its last vertex. The DLL
dispatches three-texture layers to its bump routine, which sources unit
1 from separate light and half-vector arrays. The launcher limits only
the generator's view of the layer count, leaving draw dispatch unchanged.
`RendOGL bounded UV generation` logs the first limit; this does not
establish which texgen or modifier would have written the excess set.

`20055a80` creates the normalization cube map as texture 128 on unit 1.
`2006eafa` and `2006ee20` attempt to bind that same object as `GL_TEXTURE_2D`,
an invalid target change. The launcher uses `GL_TEXTURE_CUBE_MAP` at both.
`SHINE_FIX_BUMP_LAYERS=0` disables these changes and the generation limit
while retaining the separate stride correction.

### Blinking and black surfaces after correcting the vertex overwrite

The Dec 26 21:18 RTX 3060 run logged `layers=3 slots=2 stride=32 offset=16`
and the corrected draw. The user reported stable geometry but blinking
and black surfaces (`screenshots/Enter_Forced_Bumpmap3.jpg`). Compiled
vertex arrays were enabled. Two state changes are under test:

- `20073ce0` and `20074260` can lock enabled client arrays before UV
  and color generation. The DOT3 routine switches pointers and enables
  tangent arrays within that interval. The launcher skips the paired
  EXT lock/unlock for batches containing a three-texture layer, keeping
  the original indexed draw selection. The decision assumes the DLL's
  single global batch and non-nested lock intervals.
- `20075f80` finishes on client unit 0 with unit 1's tangent array enabled.
  `2006e9a0` switches **server** units only, so its client-array disable
  targets unit 0. The launcher selects client unit 1 around the reset at
  `20075e91`, then restores client unit 0 before the DLL re-enables it.

`SHINE_FIX_BUMP_STATE=0` disables this pair for comparison. The first
skipped lock is logged. DLL tests with mock GL cannot determine if the
driver was reusing stale data or if these changes resolve the flicker.

The 21:27 run confirmed the lock skip and the user reported no change.
The next candidate hooks the format store at `2003860a`. For world
materials starting with a three-texture layer, it requests the normal
stream read by `20075580` from `204ff55c`. For packed formats 5/7 with
both generators optimized to 6 and a marked second lightmap pass, it
selects 0x38/0x3a and restores generators 2 and 1. This lets `2004a040`
populate slot zero from each separate source in turn. Wine tests cover
the selection helper and actual generator with synthetic data. The
`RendOGL bump format:` samples show whether these cases occur on hardware
(second_texgen=255 means no single-texture second pass was inspected).

Both Bumpmap4 runs stopped blinking, but the black floor and corrupted
panels remained with lighting draws omitted. Of 24 logged samples, 21
showed `0xe->0x2e second_texgen=6`. Face emitter `200314f0` writes lightmap
UVs at +24 for 0x2e, while `20072800` reads +16 and generator 6 leaves it
unchanged. For 0x2c/0x2e with a solo second pass using generator 6, select
0x38/0x3a and generator 1 for that pass, preserving the base generator.

`SHINE_FIX_BUMP_FORMAT=0` disables this candidate. `SHINE_BUMP_BASE_ONLY=1`
omits lighting geometry calls at 20075dde, 20075e0b and 20075e6f while
retaining state setup, cleanup and separate lightmap passes. Diagnostic only.

### Enter pipe and wall stripes

`Enter_Forced_Bumpmap5.jpg` shows improved world surfaces with a dark pipe
and striped wall. The earlier log recorded `EnvN03 0x2c->0x2c`. Its script
in `Vicont/Lena_Bump.ses` follows the lightmap with chrome, so the format
hook now checks the second pass even when more passes follow.

At `2007e157` the DLL extracts a single channel, saves it at `[esp+54h]`
after stack cleanup, then reads `[esp+4ch]` (original pixel stream) at
`2007e1db`, advancing one byte per sample with Y varying fastest. This can
turn repeating RGBA components into stripes. `SHINE_FIX_BUMP_HEIGHT`
copies the extracted bytes in row order into the existing grid and resumes
at `2007e212`. The DLL retains ownership of both allocations. Set the switch
to 0 for comparison. The visual cause remains unconfirmed.

### DOT3 and EMBM

DOT3 computes a three-component dot product between a sampled normal and
a light direction. `2006ea10` uses NV register combiners to do this and
also supports specular passes. `2005f020` checks the extension and user
settings; generic ARB/EXT texture-env DOT3 support alone is insufficient.
The AMD Renoir `crash_requiem_ShineLog (1).txt` capture lists both
`GL_ARB_texture_env_dot3` and `GL_EXT_texture_env_dot3` but lacks
`GL_NV_register_combiners`. A portable
implementation would need another rendering path, such as a shader.

The other label at `2007bb88` is EMBM (environment-mapped bump mapping),
which perturbs environment texture coordinates. This OpenGL initializer
sets bit 2 for DOT3 and does not select bit 4 for EMBM. `20075580` returns
early if bit 4 is present. `gl_BumpMode` controls extra passes depending
on framebuffer alpha; it does not switch this DLL to EMBM.

### Live Apply versus a cold start

`ShineEng.dll` `10032f60` writes the inverted menu choice to `r_UseBumpmap`
along with the other advanced options. If the modified list for mask `0x30`
is nonempty it calls renderer shutdown (slot `+0x34`, argument 1), then
initialization (`+0x2c`) before saving the settings. Thus repeated capability
reports can include live restarts. The log does not identify individual clicks.

`RendOGL.dll` `2007bf50` frees the NVIDIA buffers and calls `2007c460`
with **zero**. This releases texture resources but preserves the model,
program and effector registries. `2007b610` redetects features and reloads
textures. `200367a0` skips script bank construction when already initialized,
though it still visits client effects. Hardware script loading also requires
`r_UseHWEffectors`; the GF2 capability message alone cannot prove use.
`2006f5f0` lays out tangent arrays only with feature bit `0x2` set.
These differences make resource restoration worth testing; no stale pointer
or incorrect texture binding has been observed directly.

First compare a cold start with bump on against applying it live from off
with identical GL settings, map and camera. Save each log before relaunch.
Check the **last** bump status after Apply. If it stays disabled, inspect
the menu write and context restoration before attributing corruption to
the DOT3 pass. As a control, trigger a renderer restart with bump left off.

For a separate controlled test, restart between runs, keep multitexture and cube maps
enabled, and verify the startup messages each time. In a disposable copy try:

```ini
[Render]
UseBumpmap = 1
[OpenGL]
NV_register_combiners = 1
NV_vertex_program = 0
```

Look for `using GL_NV_register_combiners`, `ignoring GL_NV_vertex_program`
and `Bump mapping: enabled`. Compare the same camera and lighting with
`UseBumpmap = 0`, then separately change only `NV_vertex_program` to 1.
`20055e50` registers these GL controls independently. Combiners plus NV
vertex programs select hardware effectors even with bump disabled (GF2
when NV texture shaders are ignored, GF3 otherwise). The built-in bump
pass (`2006ea10`) programs combiners directly. The RTX log selects GF2
and reports `VProgramms` and `PShaders` failures, but `20036b50` attempts
both lookups regardless of mode. Those lines alone cannot identify the
cause of damaged frames. The capture ends during menu initialization.
The launcher's null guard protects bump dispatch when buffers are absent;
it does not implement missing passes. This test remains unverified on RTX.

`ShineNative` is separate: the menu stores the option and `--bump` parses
it, but neither backend currently consumes it to select a bump pass. A
legacy/modern parity run with `--bump 1` can therefore pass with no effect.

## Original proposal

This document is a complete engineering specification and roadmap for modernizing `ShineNative` / `ShineWeb` rendering in `shine-rust`:

- **Part 1 (Immediate Implementation Spec):** Add a zero-dependency **OpenGL 3.3 Core / OpenGL ES 3.0 / WebGL 2.0** translation shim behind a clean backend switch, while keeping the existing **OpenGL 1.1 Compatibility** backend intact for 1:1 reverse-engineering parity. This completely replaces Emscripten's broken `LEGACY_GL_EMULATION` and `web/legacy-gl.js`.
- **Part 2 (Future Architecture Roadmap):** Evaluate a full high-level `Renderer` refactor, **`wgpu` (WebGPU / Vulkan / Metal / DX12 / WebGL2)**, **`SDL_GPU`**, direct native APIs, and retained GL3/GLES3/WebGL2 — including platform coverage, pros/cons, and visual/performance upgrades.

---

# Part 1: OpenGL 1.1 → OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 Shim

## 1. Goals and Non-Goals

### Goals
1. **Keep legacy OpenGL 1.1 untouched as a selectable desktop backend (`legacy`)** so 1:1 reverse-engineering parity with `RendOGL.dll` remains easy and A/B screenshot testing against the new backend is trivial.
2. **Add a modern backend (`modern`) targeting the common subset of OpenGL 3.3 Core (desktop), OpenGL ES 3.0 (mobile/embedded), and WebGL 2.0 (Emscripten/browsers).**
3. **Eliminate Emscripten `LEGACY_GL_EMULATION` and `web/legacy-gl.js`** so `ShineWeb` renders cleanly without legacy emulation artifacts or missing fixed-function stubs.
4. **Zero new Cargo dependencies** — preserve `Cargo.toml`'s minimal dependency footprint (`lewton`, `png`, `sevenz-turbo`).
5. **Minimal churn to existing rendering code** — keep the ~11k lines across `src/frontend/map_view/render*.rs`, `sky.rs`, `particles.rs`, `view_weapon.rs`, and `src/frontend/sdl3_window/render.rs` calling the same GL-style API while removing the temporary `#[cfg(target_os = "emscripten")]` rendering workarounds.

### Non-Goals (Deferred to Part 2)
- Refactoring `render.rs` into persistent GPU buffers / high-level scene draw lists.
- Rewriting the renderer in `wgpu` or `SDL_GPU`.
- Changing gameplay or visual parity behavior of the legacy GL 1.1 path.

---

## 2. Backend Selection & Platform Defaults

Introduce a small backend enum in a new shared module `src/frontend/gl_backend/`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlBackendKind {
    /// Native desktop OpenGL 1.1+ Compatibility Profile (direct FFI passthrough).
    Legacy,
    /// Modern shader/VBO shim targeting OpenGL 3.3 Core (desktop) or GLES 3.0 / WebGL 2.0.
    Modern,
}
```

### Selection Rules
- On `#[cfg(target_os = "emscripten")]`: **always `GlBackendKind::Modern`**.
- On `#[cfg(target_os = "macos")]`: **default `GlBackendKind::Modern`** (macOS does not support OpenGL Compatibility Profiles above 2.1, and 3.3 Core is native). Allow override only if explicitly requested.
- On Linux and Windows:
  - Read environment variable `SHINE_GL_BACKEND`:
    - `"modern"` / `"gl3"` / `"core"` / `"gles3"` → `GlBackendKind::Modern`
    - `"legacy"` / `"gl11"` / `"compat"` → `GlBackendKind::Legacy`
    - Unset → **`GlBackendKind::Legacy`** (preserves current default RE behavior until `modern` has passed full visual parity verification; can later be flipped to `Modern` as default).
- Log the active backend, GL version (`GL_VERSION`), and renderer (`GL_RENDERER`) via `crate::frontend::log_line(...)` at startup right after `SDL_GL_CreateContext`.

---

## 3. Target Module Layout

Create a new shared module `src/frontend/gl_backend/` and expose it from `src/frontend/mod.rs`:

```text
src/frontend/
├── mod.rs                      # Add `pub(crate) mod gl_backend;`
├── gl_backend/
│   ├── mod.rs                  # Public GL constants, backend dispatch, init/shutdown, helpers
│   ├── raw.rs                  # Raw extern "system" GL 1.1 FFI + SDL_GL_GetProcAddress loader for GL 3.3/GLES3 procs
│   ├── math.rs                 # Pure-Rust column-major 4x4 matrix stack, ortho/frustum/rotate/translate, inverse-transpose, normal matrix + unit tests
│   ├── shaders.rs              # GLSL vertex + fragment shaders (#version 330 core / #version 300 es) + compilation/linking helpers
│   └── modern.rs               # ModernGlState: vertex batcher, VAO/VBO, state tracker, texture metadata table, draw flush
├── map_view/
│   └── gl.rs                   # Thin re-export of `crate::frontend::gl_backend::*` (no more duplicate extern "system" block!)
└── sdl3_window/
    ├── ffi.rs                  # Remove duplicate GL extern "system" block (lines 466-520); add SDL_GL_CONTEXT_* constants; re-export GL functions from `crate::frontend::gl_backend`
    ├── mod.rs                  # Request GL 3.3 Core / GLES 3.0 attributes; call `gl_backend::init(...)` after context creation and `gl_backend::shutdown()` before `SDL_GL_DestroyContext`
    └── gl_textures.rs          # Use `gl_backend::has_extension(...)`, notify mip metadata on compressed uploads, update `GammaPostProcess` for Modern mode
```

**Why unify `map_view/gl.rs` and `sdl3_window/ffi.rs`?**
Currently, GL functions are declared twice (`src/frontend/map_view/gl.rs:86-158` and `src/frontend/sdl3_window/ffi.rs:466-520`). Both `map_view` (3D world) and `sdl3_window` (2D menus, HUD, font quads, gamma post-process) share the **same** OpenGL context and matrix stack! If they did not go through the exact same `gl_backend` state, a `glMatrixMode` / `glOrtho` / `glEnable(GL_TEXTURE_2D)` call in `sdl3_window` would be invisible to `map_view` and vice versa.

---

## 4. SDL3 Context Creation Changes

### 4.1 Add verified SDL3 `SDL_GLAttr` constants to `src/frontend/sdl3_window/ffi.rs`
Verified directly against SDL 3.4 headers (`/usr/include/SDL3/SDL_video.h`):

```rust
pub(super) const SDL_GL_CONTEXT_MAJOR_VERSION: c_int = 17;
pub(super) const SDL_GL_CONTEXT_MINOR_VERSION: c_int = 18;
pub(super) const SDL_GL_CONTEXT_FLAGS: c_int = 19;
pub(super) const SDL_GL_CONTEXT_PROFILE_MASK: c_int = 20;

pub(super) const SDL_GL_CONTEXT_PROFILE_CORE: c_int = 0x0001;
pub(super) const SDL_GL_CONTEXT_PROFILE_COMPATIBILITY: c_int = 0x0002;
pub(super) const SDL_GL_CONTEXT_PROFILE_ES: c_int = 0x0004;
```

### 4.2 Configure attributes in `src/frontend/sdl3_window/mod.rs` (around lines 203–225)
Before `SDL_CreateWindow(...)`:

```rust
let backend = crate::frontend::gl_backend::requested_backend();
SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, depth_bits.max(16));
SDL_GL_SetAttribute(SDL_GL_STENCIL_SIZE, stencil_bits.max(8));

match backend {
    GlBackendKind::Legacy => {
        // Leave default compatibility context on Linux/Windows (exact existing behavior).
    }
    GlBackendKind::Modern => {
        #[cfg(target_os = "emscripten")]
        {
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_ES);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 0);
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
        }
    }
}
```

### 4.3 Initialize and shut down the backend
- **Immediately after `SDL_GL_CreateContext(window)` succeeds** (replacing lines 223–227 `shine_web_init_legacy_gl()`):
  ```rust
  if let Err(err) = crate::frontend::gl_backend::init(backend, |name| {
      SDL_GL_GetProcAddress(name.as_ptr().cast())
  }) {
      SDL_GL_DestroyContext(gl_context);
      SDL_DestroyWindow(window);
      SDL_Quit();
      return Err(format!("gl_backend::init failed: {err}"));
  }
  ```
- **Immediately before `SDL_GL_DestroyContext(self.gl_context)`** in `src/frontend/sdl3_window/mod.rs` (around line 1112, right after `self.gamma_post.destroy()`):
  ```rust
  crate::frontend::gl_backend::shutdown();
  ```

---

## 5. Complete GL API Audit & Exact Dispatch Specification

Every single GL function used anywhere in `src/frontend/` is listed below. **Do not forward legacy-only functions or enums to a GL 3.3 Core / GLES 3.0 / WebGL 2.0 context** — doing so raises `GL_INVALID_ENUM` / `GL_INVALID_OPERATION` or crashes on missing symbols.

### 5.1 Functions that pass directly through to GPU in BOTH backends (with minor state mirroring)

| Function | Legacy Mode | Modern Mode (GL 3.3 Core / GLES 3.0 / WebGL 2.0) |
|---|---|---|
| `glViewport(x, y, w, h)` | Direct FFI | Call GPU `glViewport` **AND** store `state.viewport = [x, y, w, h]` |
| `glClearColor(r, g, b, a)` | Direct FFI | Direct GPU call |
| `glClear(mask)` | Direct FFI | Direct GPU call |
| `glClearStencil(s)` | Direct FFI | Direct GPU call |
| `glGenTextures(n, out)` | Direct FFI | Direct GPU call |
| `glDeleteTextures(n, ids)` | Direct FFI | Direct GPU call **AND** remove each id from `state.tex_meta` |
| `glBindTexture(target, id)` | Direct FFI | Direct GPU call **AND** if `target == GL_TEXTURE_2D`, store `state.bound_tex_2d = id` |
| `glTexParameteri(target, pname, param)` | Direct FFI | Direct GPU call |
| `glTexParameterf(target, pname, param)` | Direct FFI | Direct GPU call |
| `glTexImage2D(...)` | Direct FFI | Call GPU `glTexImage2D` (see §7.4 format note) **AND** record `(level, width, height)` for `state.bound_tex_2d` in `state.tex_meta` |
| `glTexSubImage2D(...)` | Direct FFI | Direct GPU call |
| `glCopyTexImage2D(...)` | Direct FFI | Direct GPU call |
| `glCopyTexSubImage2D(...)` | Direct FFI | Direct GPU call |
| `glDepthFunc(func)` | Direct FFI | Direct GPU call |
| `glDepthMask(flag)` | Direct FFI | Direct GPU call |
| `glPolygonOffset(f, u)` | Direct FFI | Direct GPU call |
| `glColorMask(r, g, b, a)` | Direct FFI | Direct GPU call |
| `glStencilFunc(func, r, m)` | Direct FFI | Direct GPU call |
| `glStencilOp(f, zf, zp)` | Direct FFI | Direct GPU call |
| `glStencilMask(mask)` | Direct FFI | Direct GPU call |
| `glCullFace(mode)` | Direct FFI | Direct GPU call |
| `glFrontFace(mode)` | Direct FFI | Direct GPU call |
| `glBlendFunc(s, d)` | Direct FFI | Direct GPU call |
| `glGetString(name)` | Direct FFI | Direct GPU call (never call with `GL_EXTENSIONS` in Core 3.3 — see §7.1!) |
| `glReadPixels(...)` | Direct FFI | Direct GPU call for color; see §7.2 for `GL_DEPTH_COMPONENT`! |

### 5.2 `glEnable(cap)` / `glDisable(cap)` Exact Routing Table

| Enum | Hex | Legacy Mode | Modern Mode |
|---|---|---|---|
| `GL_DEPTH_TEST` | `0x0B71` | Forward to GPU | **Forward to GPU** |
| `GL_BLEND` | `0x0BE2` | Forward to GPU | **Forward to GPU** |
| `GL_STENCIL_TEST` | `0x0B90` | Forward to GPU | **Forward to GPU** |
| `GL_CULL_FACE` | `0x0B44` | Forward to GPU | **Forward to GPU** |
| `GL_POLYGON_OFFSET_FILL` | `0x8037` | Forward to GPU | **Forward to GPU** |
| `GL_TEXTURE_2D` | `0x0DE1` | Forward to GPU | **INTERCEPT** → `state.texture_2d_enabled = enable` (DO NOT forward!) |
| `GL_ALPHA_TEST` | `0x0BC0` | Forward to GPU | **INTERCEPT** → `state.alpha_test_enabled = enable` (DO NOT forward!) |
| `GL_CLIP_PLANE0` | `0x3000` | Forward to GPU | **INTERCEPT** → `state.clip_plane0_enabled = enable` (DO NOT forward!) |
| `GL_TEXTURE_GEN_S` | `0x0C60` | Forward to GPU | **INTERCEPT** → `state.texgen_s_enabled = enable` (DO NOT forward!) |
| `GL_TEXTURE_GEN_T` | `0x0C61` | Forward to GPU | **INTERCEPT** → `state.texgen_t_enabled = enable` (DO NOT forward!) |
| `GL_POINT_SMOOTH` | `0x0B10` | Forward to GPU | **INTERCEPT** → `state.point_smooth_enabled = enable` (DO NOT forward!) |
| `GL_LINE_SMOOTH` | `0x0B20` | Forward to GPU | **INTERCEPT** → no-op on GLES3/WebGL2; optional forward on desktop Core 3.3 |

> **Warning for implementer:** Notice `src/frontend/map_view/render.rs:3994` and `4121` pass raw hex `0x0B44` (`GL_CULL_FACE`). Because we match on numeric values, `0x0B44` is automatically forwarded correctly. Never silently forward unknown caps in Modern mode — log once in debug/warn if an unhandled cap is seen.

### 5.3 Functions Fully Emulated in Modern Mode (NEVER forwarded to GL 3.3 Core / GLES 3.0 / WebGL 2.0)

#### A. Matrix Stack
- `glMatrixMode(mode)`: switches active stack between `GL_MODELVIEW` (`0x1700`) and `GL_PROJECTION` (`0x1701`).
- `glLoadIdentity()`: sets top of active stack to 4×4 identity matrix.
- `glPushMatrix()`: pushes copy of top onto active stack (support at least depth 32 for ModelView and 8 for Projection).
- `glPopMatrix()`: pops active stack (guard against underflow without panicking).
- `glOrtho(l, r, b, t, n, f)`: post-multiplies top of active stack by orthographic matrix.
- `glFrustum(l, r, b, t, n, f)`: post-multiplies top of active stack by frustum matrix.
- `glTranslatef(x, y, z)`: post-multiplies top of active stack by translation matrix.
- `glRotatef(angle_deg, x, y, z)`: post-multiplies top of active stack by axis-angle rotation matrix.
- `glMultMatrixf(ptr)`: reads 16 column-major `f32` values and post-multiplies: `top = top * M`.
- `glGetFloatv(pname, out)`:
  - `GL_MODELVIEW_MATRIX` (`0x0BA6`): copies 16 `f32` from ModelView top to `out`.
  - `GL_PROJECTION_MATRIX` (`0x0BA7`): copies 16 `f32` from Projection top to `out`.
  - Any other `pname`: forward to GPU `glGetFloatv`.
- `glGetIntegerv(pname, out)`:
  - `GL_VIEWPORT` (`0x0BA2`): copies `state.viewport` (`[i32; 4]`) or forwards to GPU `glGetIntegerv` (GPU `glGetIntegerv(GL_VIEWPORT)` is also valid in Core 3.3 / GLES 3.0 / WebGL 2.0).

#### B. Immediate-Mode Geometry Batching
Track current per-vertex attributes in `ModernGlState`:
- `cur_color: [f32; 4]` — initialized to `[1.0, 1.0, 1.0, 1.0]`
- `cur_uv: [f32; 2]` — initialized to `[0.0, 0.0]`
- `cur_normal: [f32; 3]` — initialized to `[0.0, 0.0, 1.0]`

> **CRITICAL:** In OpenGL 1.1, `glColor4f`, `glTexCoord2f`, and `glNormal3f` persist across subsequent `glVertex*` calls until changed again! For example, `render.rs:4060` calls `glNormal3f` once before 3 `glVertex3f` calls, and `render.rs:2372` calls `glColor4f` once before a loop of 17 `glVertex3f` calls. Do **NOT** reset `cur_color`, `cur_uv`, or `cur_normal` inside `glVertex*` or `glEnd`.

Vertex layout (48 bytes, tightly packed `#[repr(C)]`):
```rust
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct ShimVertex {
    pub pos: [f32; 3],    // location 0, offset 0
    pub uv: [f32; 2],     // location 1, offset 12
    pub color: [f32; 4],  // location 2, offset 20
    pub normal: [f32; 3], // location 3, offset 36
}
```

- `glColor4f(r, g, b, a)` → `state.cur_color = [r, g, b, a]`
- `glTexCoord2f(s, t)` → `state.cur_uv = [s, t]`
- `glNormal3f(x, y, z)` → `state.cur_normal = [x, y, z]`
- `glVertex2f(x, y)` → pushes `ShimVertex { pos: [x, y, 0.0], uv: cur_uv, color: cur_color, normal: cur_normal }`
- `glVertex3f(x, y, z)` → pushes `ShimVertex { pos: [x, y, z], uv: cur_uv, color: cur_color, normal: cur_normal }`
- `glBegin(mode)` → clears `raw_vertices`, sets `primitive_mode = mode`, `in_begin = true`.
- `glEnd()` → converts `raw_vertices` into GPU-compatible primitives in `expanded_vertices` and flushes one `glDrawArrays` call:

| Input `mode` | Hex | GPU Draw Mode | Conversion from `raw_vertices` |
|---|---|---|---|
| `GL_POINTS` | `0x0000` | `GL_POINTS` (`0x0000`) | Copy as-is |
| `GL_LINES` | `0x0001` | `GL_LINES` (`0x0001`) | Copy pairs (`len & !1`) |
| `GL_LINE_LOOP` | `0x0002` | `GL_LINE_LOOP` (`0x0002`) | Copy as-is (supported in GL3.3/GLES3/WebGL2) |
| `GL_LINE_STRIP` | `0x0003` | `GL_LINE_STRIP` (`0x0003`) | Copy as-is |
| `GL_TRIANGLES` | `0x0004` | `GL_TRIANGLES` (`0x0004`) | Copy triples (`len - len % 3`) |
| `GL_TRIANGLE_STRIP` | `0x0005` | `GL_TRIANGLE_STRIP` (`0x0005`) | Copy as-is |
| `GL_TRIANGLE_FAN` | `0x0006` | `GL_TRIANGLES` (`0x0004`) | For `i` in `1..len-1`: push `v[0]`, `v[i]`, `v[i+1]` |
| `GL_QUADS` | `0x0007` | `GL_TRIANGLES` (`0x0004`) | For each 4-vertex chunk `[v0, v1, v2, v3]`: push `v0, v1, v2` and `v0, v2, v3` |
| `GL_POLYGON` | `0x0009` | `GL_TRIANGLES` (`0x0004`) | Same fan expansion as `GL_TRIANGLE_FAN` |

> **Why expand `GL_TRIANGLE_FAN` to `GL_TRIANGLES`?** Even though WebGL 2.0 supports `GL_TRIANGLE_FAN`, expanding both `GL_QUADS` and `GL_TRIANGLE_FAN` (used at `render.rs:2368` for smooth dynamic light glow markers) to `GL_TRIANGLES` is 3 lines of code, avoids driver edge cases on ANGLE/Metal, and allows future batch merging.

#### C. Alpha Test
- `glAlphaFunc(func, reference)`: stores `state.alpha_func = func` and `state.alpha_ref = reference`.
- Currently used in codebase: `GL_GEQUAL` (`0x0206`) with `0.5` and `128.0 / 255.0`. Support all 8 GL comparison funcs in the fragment shader (`GL_NEVER = 0x0200` through `GL_ALWAYS = 0x0207`) so future code works automatically.

#### D. Texture Environment Combiners (`glTexEnvi` / `glTexEnvfv`)
Store in `ModernGlState`:
- `tex_env_mode: i32` (default `GL_MODULATE = 0x2100`)
- `combine_rgb: i32` (default `GL_MODULATE = 0x2100`)
- `tex_env_color: [f32; 4]` (default `[0.0, 0.0, 0.0, 0.0]`)

Map to shader uniform `u_tex_env_mode: i32`:
- `0` (`MODULATE`): `out_color = texel * v_color`
- `1` (`DOT3_RGB`): when `tex_env_mode == GL_COMBINE && combine_rgb == GL_DOT3_RGB` (`0x86AE`) — used in `draw_surface_bump_pass` (`render.rs:64–129`):
  ```glsl
  vec3 a0 = texel.rgb - vec3(0.5);
  vec3 a1 = v_color.rgb - vec3(0.5);
  float d = clamp(4.0 * dot(a0, a1), 0.0, 1.0);
  color = vec4(vec3(d), texel.a * v_color.a);
  ```
- `2` (`INTERPOLATE`): when `tex_env_mode == GL_COMBINE && combine_rgb == GL_INTERPOLATE` (`0x8575`) — used in detail microtexture pass (`render.rs:1396–1486`, where `SOURCE0 = TEXTURE`, `SOURCE1 = CONSTANT`, `SOURCE2 = PRIMARY_COLOR` alpha):
  ```glsl
  // Exact GL_INTERPOLATE: Arg0 * Arg2 + Arg1 * (1.0 - Arg2)
  // = texel.rgb * v_color.a + u_tex_env_color.rgb * (1.0 - v_color.a)
  vec3 rgb = mix(u_tex_env_color.rgb, texel.rgb, v_color.a);
  color = vec4(rgb, texel.a * v_color.a);
  ```

> **Double-check `mix(a, b, t)` argument order!** `mix(x, y, a)` computes `x * (1 - a) + y * a`. With `x = u_tex_env_color.rgb` (`[0.5, 0.5, 0.5]`), `y = texel.rgb`, `a = v_color.a` (`dot_r`), this evaluates to `0.5 * (1 - dot_r) + texel.rgb * dot_r`, matching `render.rs:1385` (`Detail * dot_r + 0.5 * (1 - dot_r)`). Do **not** swap `x` and `y`.

#### E. Sphere Map Texture Coordinate Generation (`glTexGeni`)
- `glTexGeni(coord, pname, param)`: stores `texgen_mode_s` / `texgen_mode_t` (only `GL_SPHERE_MAP = 0x2402` is used in `render.rs:4043–4044`).
- When `texgen_s_enabled || texgen_t_enabled`, compute eye-space sphere-map coordinates in the vertex shader (exact OpenGL 1.1 specification, matching `viewmodel_sphere_map_uv` in `view_weapon.rs:544–557`).

#### F. User Clip Plane (`glClipPlane`)
- Used in `src/frontend/map_view/render_portals.rs:270` (`glClipPlane(GL_CLIP_PLANE0, clip_eq.as_ptr())`).
- **CRITICAL OpenGL 1.1 Semantics:** When `glClipPlane(GL_CLIP_PLANE0, eq)` is called, OpenGL transforms the 4-component object-space plane equation `eq = [A, B, C, D]` into **eye space** using the **current ModelView matrix at the moment `glClipPlane` is called**:
  $$\text{plane}_{\text{eye}} = (M_{\text{MV}}^{-1})^T \cdot \text{eq}$$
- Because portal/mirror matrices include a **reflection** (`det(M) = -1`), you **MUST** compute the true 4×4 matrix inverse-transpose (do **not** use a rigid-body transpose shortcut!).
- Store `state.clip_plane0_eye: [f32; 4]`.
- In the vertex shader: `v_clip_dist = dot(eye_pos, u_clip_plane0_eye);`
- In the fragment shader: `if (u_clip_enabled != 0 && v_clip_dist < 0.0) { discard; }`
  *(Using fragment `discard` instead of `gl_ClipDistance[0]` guarantees 100% compatibility on WebGL 2.0 and GLES 3.0 without needing optional `WEBGL_clip_cull_distance`.)*
- **Bonus bug fix to make in `render_portals.rs:299`:** After recursive `self.render_portal_surfaces_recursive(...)` returns, line 299 calls `glEnable(GL_CLIP_PLANE0)` without restoring the parent portal's clip plane! Add `glClipPlane(GL_CLIP_PLANE0, clip_eq.as_ptr());` right before line 299 so recursive mirrors don't inherit the child portal's clip plane.

#### G. Point Size, Smooth Points, and Line Width
- `glPointSize(size)`: store `state.point_size = size.max(1.0)` and pass as uniform `u_point_size`.
  - **CRITICAL DESKTOP GL 3.3 CORE GOTCHA:** On desktop OpenGL 3.3 Core, writing `gl_PointSize` in the vertex shader is **silently ignored** unless `glEnable(GL_PROGRAM_POINT_SIZE)` (`0x8642`) is enabled! Call `raw_gl_enable(0x8642)` **once** during `ModernGlState::init` on `#[cfg(not(target_os = "emscripten"))]` (do **not** call it on Emscripten/GLES 3.0/WebGL 2.0, where `gl_PointSize` is always active and `0x8642` is `GL_INVALID_ENUM`).
- `GL_POINT_SMOOTH`: in the fragment shader, when `u_point_smooth != 0` (set only when drawing `GL_POINTS` and `state.point_smooth_enabled` is true), discard fragments outside the circle `length(gl_PointCoord - vec2(0.5)) > 0.5`.
- `glLineWidth(width)`:
  - On desktop GL 3.3 Core, calling `glLineWidth` with `width > 1.0` can generate `GL_INVALID_VALUE` on strict Core Profile drivers (e.g. macOS, some Mesa/ANGLE configs). On WebGL 2.0, `glLineWidth` > 1.0 is clamped to 1.0.
  - In Modern mode: pass `1.0` to GPU `glLineWidth` (or query `GL_ALIASED_LINE_WIDTH_RANGE` and clamp to `[min, max]`). If thick spark trails (`render.rs:3046`) look too thin in WebGL 2.0, a clean follow-up is expanding `GL_LINES` with `width > 1.0` into screen-space quads inside `glEnd()`.

#### H. Texture Mip-Level Query (`glGetTexLevelParameteriv`)
- Only called once in the entire repo: `src/frontend/map_view/sim.rs:89` to check if mip level 1 exists (`mip1_w > 0`).
- `glGetTexLevelParameteriv` does **not** exist in WebGL 2.0 / GLES 3.0!
- In `ModernGlState`, keep `tex_meta: HashMap<u32, TextureMeta>` where `TextureMeta` records `mip_widths: [i32; 16]` (or `has_mip1: bool`).
- Update `tex_meta` in `glTexImage2D` (and expose `gl_backend::note_texture_level(tex_id, level, width, height)` for `glCompressedTexImage2D` in `gl_textures.rs:206`).
- In `gl_backend::glGetTexLevelParameteriv(target, level, pname, out)`:
  - Legacy mode: direct FFI call.
  - Modern mode: look up `state.bound_tex_2d` in `state.tex_meta` and write the tracked width/height (`pname == 0x1000` is `GL_TEXTURE_WIDTH`, `0x1001` is `GL_TEXTURE_HEIGHT`).
- Then remove the `#[cfg(not(target_os = "emscripten"))]` workaround in `sim.rs:86–92`!

---

## 6. Exact Math & Shader Specifications

### 6.1 Column-Major 4×4 Matrix Math (`src/frontend/gl_backend/math.rs`)

OpenGL matrices are **column-major**: element at `(row, col)` is at index `col * 4 + row`.

```rust
pub type Mat4 = [f32; 16];

pub const IDENTITY: Mat4 = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] =
                a[0 * 4 + row] * b[col * 4 + 0]
                + a[1 * 4 + row] * b[col * 4 + 1]
                + a[2 * 4 + row] * b[col * 4 + 2]
                + a[3 * 4 + row] * b[col * 4 + 3];
        }
    }
    out
}

pub fn translate(x: f32, y: f32, z: f32) -> Mat4 {
    [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        x,   y,   z,   1.0,
    ]
}

pub fn rotate(angle_deg: f32, x: f32, y: f32, z: f32) -> Mat4 {
    let len = (x * x + y * y + z * z).sqrt();
    if len <= 1e-8 {
        return IDENTITY;
    }
    let (ux, uy, uz) = (x / len, y / len, z / len);
    let (s, c) = angle_deg.to_radians().sin_cos();
    let t = 1.0 - c;
    [
        ux * ux * t + c,      uy * ux * t + uz * s, uz * ux * t - uy * s, 0.0,
        ux * uy * t - uz * s, uy * uy * t + c,      uz * uy * t + ux * s, 0.0,
        ux * uz * t + uy * s, uy * uz * t - ux * s, uz * uz * t + c,      0.0,
        0.0,                  0.0,                  0.0,                  1.0,
    ]
}

pub fn ortho(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) -> Mat4 {
    let rl = r - l;
    let tb = t - b;
    let fn_ = f - n;
    [
        (2.0 / rl) as f32,         0.0,                       0.0,                        0.0,
        0.0,                       (2.0 / tb) as f32,         0.0,                        0.0,
        0.0,                       0.0,                       (-2.0 / fn_) as f32,        0.0,
        (-(r + l) / rl) as f32,    (-(t + b) / tb) as f32,    (-(f + n) / fn_) as f32,    1.0,
    ]
}

pub fn frustum(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) -> Mat4 {
    let rl = r - l;
    let tb = t - b;
    let fn_ = f - n;
    [
        (2.0 * n / rl) as f32,     0.0,                       0.0,                              0.0,
        0.0,                       (2.0 * n / tb) as f32,     0.0,                              0.0,
        ((r + l) / rl) as f32,     ((t + b) / tb) as f32,     (-(f + n) / fn_) as f32,         -1.0,
        0.0,                       0.0,                       (-2.0 * f * n / fn_) as f32,      0.0,
    ]
}
```

#### Inverse-Transpose & Normal Matrix
- Implement `inverse_4x4(m: &Mat4) -> Option<Mat4>` (standard cofactor/adjugate expansion in `f64` for numerical stability, especially with large map coordinates and reflection matrices) and `transpose_4x4(m: &Mat4) -> Mat4`.
- **`transform_plane_to_eye(mv: &Mat4, eq: [f64; 4]) -> [f32; 4]`**:
  1. Compute `inv_t = transpose_4x4(inverse_4x4(mv).unwrap_or(IDENTITY))`.
  2. Multiply `inv_t * eq` (column-major: `out[r] = sum_c inv_t[c*4 + r] * eq[c]`).
- **`normal_matrix_3x3(mv: &Mat4) -> [f32; 9]`** (column-major 3×3):
  - Upper-left 3×3 of `transpose(inverse(mv))` (only needed when `texgen_s_enabled || texgen_t_enabled`).

### 6.2 Unified GLSL Shaders (`src/frontend/gl_backend/shaders.rs`)

Use one shared shader body with a target-specific header prefix:
- Desktop GL 3.3 Core: `"#version 330 core\n"`
- GLES 3.0 / WebGL 2.0: `"#version 300 es\nprecision highp float;\nprecision highp int;\n"`

#### Vertex Shader Body
```glsl
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec3 a_normal;

uniform mat4 u_modelview;
uniform mat4 u_projection;
uniform mat3 u_normal_mat;
uniform int u_texgen_s;
uniform int u_texgen_t;
uniform int u_clip_enabled;
uniform vec4 u_clip_plane_eye;
uniform float u_point_size;

out vec2 v_uv;
out vec4 v_color;
out float v_clip_dist;

void main() {
    vec4 eye_pos = u_modelview * vec4(a_pos, 1.0);
    gl_Position = u_projection * eye_pos;
    gl_PointSize = u_point_size;

    vec2 uv = a_uv;
    if (u_texgen_s != 0 || u_texgen_t != 0) {
        vec3 u = normalize(eye_pos.xyz);
        vec3 n = normalize(u_normal_mat * a_normal);
        vec3 r = reflect(u, n);
        float m = 2.0 * sqrt(r.x * r.x + r.y * r.y + (r.z + 1.0) * (r.z + 1.0));
        vec2 sphere_uv = r.xy / max(m, 1e-6) + vec2(0.5);
        if (u_texgen_s != 0) uv.x = sphere_uv.x;
        if (u_texgen_t != 0) uv.y = sphere_uv.y;
    }

    v_uv = uv;
    v_color = a_color;
    v_clip_dist = (u_clip_enabled != 0) ? dot(eye_pos, u_clip_plane_eye) : 1.0;
}
```

#### Fragment Shader Body
```glsl
uniform sampler2D u_tex;
uniform int u_tex_enabled;
uniform int u_tex_env_mode;     // 0 = MODULATE, 1 = DOT3_RGB, 2 = INTERPOLATE
uniform vec4 u_tex_env_color;
uniform int u_alpha_test;
uniform int u_alpha_func;       // 0x0200..0x0207 (GL_NEVER..GL_ALWAYS)
uniform float u_alpha_ref;
uniform int u_clip_enabled;
uniform int u_point_smooth;
uniform float u_inv_gamma;      // 1.0 normally; 1.0/gamma during GammaPostProcess quad

in vec2 v_uv;
in vec4 v_color;
in float v_clip_dist;

out vec4 frag_color;

bool alpha_passes(float a, int func, float ref_val) {
    if (func == 0x0200) return false;             // GL_NEVER
    if (func == 0x0201) return a < ref_val;       // GL_LESS
    if (func == 0x0202) return a == ref_val;      // GL_EQUAL
    if (func == 0x0203) return a <= ref_val;      // GL_LEQUAL
    if (func == 0x0204) return a > ref_val;       // GL_GREATER
    if (func == 0x0205) return a != ref_val;      // GL_NOTEQUAL
    if (func == 0x0206) return a >= ref_val;      // GL_GEQUAL
    return true;                                  // GL_ALWAYS (0x0207)
}

void main() {
    if (u_clip_enabled != 0 && v_clip_dist < 0.0) {
        discard;
    }
    if (u_point_smooth != 0) {
        vec2 d = gl_PointCoord - vec2(0.5);
        if (dot(d, d) > 0.25) {
            discard;
        }
    }

    vec4 color = v_color;
    if (u_tex_enabled != 0) {
        vec4 texel = texture(u_tex, v_uv);
        if (u_tex_env_mode == 1) {
            // GL_DOT3_RGB (bump-mapping pass)
            vec3 a0 = texel.rgb - vec3(0.5);
            vec3 a1 = v_color.rgb - vec3(0.5);
            float d = clamp(4.0 * dot(a0, a1), 0.0, 1.0);
            color = vec4(vec3(d), texel.a * v_color.a);
        } else if (u_tex_env_mode == 2) {
            // GL_INTERPOLATE (detail microtexture pass)
            vec3 rgb = mix(u_tex_env_color.rgb, texel.rgb, v_color.a);
            color = vec4(rgb, texel.a * v_color.a);
        } else {
            // GL_MODULATE
            color = texel * v_color;
        }
    }

    if (u_alpha_test != 0 && !alpha_passes(color.a, u_alpha_func, u_alpha_ref)) {
        discard;
    }

    if (abs(u_inv_gamma - 1.0) > 1e-4) {
        color.rgb = pow(max(color.rgb, vec3(0.0)), vec3(u_inv_gamma));
    }

    frag_color = color;
}
```

> **Note on GLSL ES 3.00 hex literals:** Hex integer literals like `0x0206` are valid in GLSL 330 and GLSL ES 300, **but** to avoid any picky browser ANGLE shader compiler quirks, prefer small integer enum codes `0..7` (e.g., pass `u_alpha_func = (alpha_func - 0x0200) as i32` from Rust and compare `0..7` in GLSL).

---

## 7. Critical Gotchas Discovered in `shine-rust` (Read Carefully!)

These are real bugs waiting to happen in this specific repository. **Handle every single one of these explicitly:**

### 7.1 `glGetString(GL_EXTENSIONS)` is REMOVED in OpenGL 3.3 Core!
Two places currently call `glGetString(0x1F03)`:
- `src/frontend/map_view/sim.rs:57` (checks `"GL_EXT_texture_filter_anisotropic"`)
- `src/frontend/sdl3_window/gl_textures.rs:90` (checks `"GL_EXT_texture_compression_s3tc"`)

In OpenGL 3.3 Core, `glGetString(GL_EXTENSIONS)` returns `NULL` and sets `GL_INVALID_ENUM`.
**Fix:** Add `pub fn has_extension(name: &str) -> bool` to `gl_backend`:
- In **Legacy** mode or **Emscripten (WebGL 2.0 / GLES 3.0)**: call `glGetString(GL_EXTENSIONS)` and split on whitespace. Also accept WebGL aliases:
  - `"GL_EXT_texture_compression_s3tc"` should also match `"WEBGL_compressed_texture_s3tc"` and `"EXT_texture_compression_s3tc"`.
  - `"GL_EXT_texture_filter_anisotropic"` should also match `"EXT_texture_filter_anisotropic"`.
- In **Desktop Modern (GL 3.3 Core)**: call `glGetIntegerv(GL_NUM_EXTENSIONS /* 0x821D */, &mut count)` and iterate `0..count` calling `glGetStringi(GL_EXTENSIONS /* 0x1F03 */, i)`.
- Update both `sim.rs:57` and `gl_textures.rs:90` to call `gl_backend::has_extension(...)`.

### 7.2 `glReadPixels(..., GL_DEPTH_COMPONENT, GL_FLOAT)` is ILLEGAL in WebGL 2.0 / GLES 3.0!
In `src/frontend/map_view/render_surfaces.rs:559–603`, `is_point_depth_visible(...)` reads 1 pixel from the depth buffer using `glReadPixels(sx, sy, 1, 1, GL_DEPTH_COMPONENT, GL_FLOAT, ...)` for lens flare and `PolyBlend` visibility (`render.rs:2675` and `render.rs:2792`).
- In **WebGL 2.0 / GLES 3.0**, reading `GL_DEPTH_COMPONENT` with `glReadPixels` is **forbidden** (`GL_INVALID_OPERATION`).
- **Fix:** When running on `emscripten` (or GLES 3.0), perform the frustum bounds check already in `is_point_depth_visible`, and replace the `glReadPixels` depth test with `MapView::trace_ray(cam_pos, dir_to_point, dist - 24.0).is_none()` (already implemented in `src/frontend/map_view/sim.rs:2757`!). This also eliminates a synchronous GPU pipeline stall per flare per frame.
- On desktop GL 3.3 Core and GL 1.1, `glReadPixels(GL_DEPTH_COMPONENT, GL_FLOAT)` remains valid and can stay as-is (or optionally share the `trace_ray` path if verified visually).

### 7.3 `GammaPostProcess` (`src/frontend/sdl3_window/gl_textures.rs:1157–1488`) conflicts with Modern Mode!
Currently `GammaPostProcess` compiles a `#version 110` fragment shader using `gl_TexCoord[0]` and `gl_FragColor`, calls `(procs.use_program)(self.program)`, and then draws a quad using `glBegin(GL_QUADS)`!
Under Modern mode:
1. `#version 110` fails to compile in GL 3.3 Core / GLES 3.0 / WebGL 2.0.
2. Calling `glBegin(GL_QUADS)` triggers the shim, which binds the **shim's** shader program, overriding `self.program`!
3. The FBO color attachment uses `GL_RGB8` + `GL_RGB`, whereas **`GL_RGBA8` (`0x8058`) + `GL_RGBA`** is universally color-renderable across all WebGL 2.0 / ANGLE / GLES 3.0 implementations.

**Fix:**
- Keep the existing `#version 110` path unchanged when `gl_backend::is_legacy()`.
- When `gl_backend::is_modern()`:
  - `GammaPostProcess::ensure_init()` skips compiling the `#version 110` shader and only creates `self.tex_id` (always succeeds).
  - `GammaPostProcess::ensure_fbo()` creates the FBO texture with `GL_RGBA8` / `GL_RGBA` instead of `GL_RGB8` / `GL_RGB`.
  - `GammaPostProcess::draw_gamma_quad()` simply calls:
    ```rust
    gl_backend::set_gamma_override(1.0 / gamma);
    // existing glBegin(GL_QUADS) ... glEnd() draws through the shim with u_inv_gamma!
    gl_backend::set_gamma_override(1.0);
    ```
  - This reuses the shim's VAO, VBO, matrix stack, and shader cleanly with zero duplicate GLSL!

### 7.4 `glTexImage2D` Internal Formats in GL 3.3 Core / WebGL 2.0
- Currently `gl_textures.rs`, `loader.rs`, and `loader_materials.rs` pass `internalformat = GL_RGBA`, `format = GL_RGBA`, `type = GL_UNSIGNED_BYTE`.
- This combination IS valid in OpenGL 3.3 Core, GLES 3.0, and WebGL 2.0 (`GL_RGBA` unsized internalformat with `GL_RGBA`/`GL_UNSIGNED_BYTE` is explicitly allowed by the WebGL 2.0 spec Table 3.3).
- However, in `GammaPostProcess` (and anywhere `glCopyTexImage2D` or FBO attachment is used), use sized `GL_RGBA8` (`0x8058`) with `GL_RGBA` + `GL_UNSIGNED_BYTE` for guaranteed FBO completeness on WebGL 2.0.
- Verify `GL_TEXTURE_MIN_FILTER` on every non-mipmapped texture! In WebGL 2.0, if a texture only has mip level 0 uploaded and `GL_TEXTURE_MIN_FILTER` is set to a mipmap filter (`GL_LINEAR_MIPMAP_*`), WebGL treats the texture as **incomplete and samples solid black `(0, 0, 0, 1)`**! Because our CPU `tex_meta` table accurately answers `glGetTexLevelParameteriv` for `sim.rs:89`, non-mipmapped textures will properly receive `mag_filter` instead of a mipmap filter.

### 7.5 Windows `opengl32.dll` Only Exports OpenGL 1.1!
- On Windows (`x86_64-pc-windows-gnu`), static `#[link(name = "opengl32")]` can ONLY resolve GL 1.1 symbols.
- **ALL** GL 2.0 / 3.0 / 3.3 functions needed by the modern shim MUST be loaded dynamically via `SDL_GL_GetProcAddress` inside `gl_backend::init(...)`:
  - Shaders/Programs: `glCreateShader`, `glShaderSource`, `glCompileShader`, `glGetShaderiv`, `glGetShaderInfoLog`, `glDeleteShader`, `glCreateProgram`, `glAttachShader`, `glLinkProgram`, `glGetProgramiv`, `glGetProgramInfoLog`, `glUseProgram`, `glDeleteProgram`, `glGetUniformLocation`, `glUniform1i`, `glUniform1f`, `glUniform4fv`, `glUniformMatrix3fv`, `glUniformMatrix4fv`
  - Buffers/VAOs: `glGenVertexArrays`, `glDeleteVertexArrays`, `glBindVertexArray`, `glGenBuffers`, `glDeleteBuffers`, `glBindBuffer`, `glBufferData`, `glBufferSubData`, `glEnableVertexAttribArray`, `glVertexAttribPointer`, `glDrawArrays`
  - Textures/Extensions: `glActiveTexture`, `glGetStringi` (optional on GLES 3.0/WebGL 2.0 where `glGetString(GL_EXTENSIONS)` is used)
- Note: `glDrawArrays` IS in GL 1.1, so it can either be loaded via `SDL_GL_GetProcAddress` (note: on Windows `wglGetProcAddress` returns `NULL` for GL 1.1 core functions! Always fall back to the linked GL 1.1 symbol for `glDrawArrays`, `glEnable`, `glViewport`, etc., OR only load post-1.1 functions via `SDL_GL_GetProcAddress`!).
- **CRITICAL WINDOWS RULE:** On Windows, `SDL_GL_GetProcAddress` wraps `wglGetProcAddress`, which returns **`NULL` for GL 1.1 functions** (`glDrawArrays`, `glBindTexture`, `glEnable`, `glViewport`, `glGetString`, etc.)! Always call GL 1.1 functions through the static `extern "system"` block, and only use `SDL_GL_GetProcAddress` for GL 1.2+ / 2.0+ / 3.0+ functions!

### 7.6 Emscripten Static Symbol vs `SDL_GL_GetProcAddress`
- On `target_os = "emscripten"`, check whether `SDL_GL_GetProcAddress` resolves every GLES 3.0 / WebGL 2.0 symbol above (especially `glGenVertexArrays`, `glBindVertexArray`, `glDeleteVertexArrays`). In SDL3 + Emscripten WebGL 2.0, `emscripten_webgl_get_proc_address` resolves all standard WebGL 2.0 symbols; however, if any symbol returns `NULL`, you can also declare direct `#[cfg(target_os = "emscripten")] unsafe extern "C"` bindings for standard `<GLES3/gl3.h>` functions as a fallback (zero indirection overhead too!).
- Also log the exact missing symbol name in `gl_backend::init` if any function pointer is `NULL` so debugging takes 1 second instead of guessing.

### 7.7 VAO Binding & Streaming VBO Orphaning
- OpenGL 3.3 Core **requires** a non-zero VAO to be bound before calling `glVertexAttribPointer` or `glDrawArrays` (otherwise `GL_INVALID_OPERATION` and nothing draws!). Create 1 VAO + 1 VBO in `ModernGlState::init`, configure vertex attribute pointers (`0..3`) once on that VAO, and bind it before drawing.
- On every `glEnd()` flush:
  - Bind the shim VAO, VBO, and shader program; call `glActiveTexture(GL_TEXTURE0)`.
  - Upload `expanded_vertices`:
    - If `byte_len > vbo_capacity`, grow `vbo_capacity = byte_len.next_power_of_two().max(64 * 1024)` and call `glBufferData(GL_ARRAY_BUFFER, vbo_capacity, null, GL_STREAM_DRAW)`.
    - Otherwise call `glBufferData(GL_ARRAY_BUFFER, vbo_capacity, null, GL_STREAM_DRAW)` (buffer orphaning to prevent GPU sync stalls) or `glBufferSubData(GL_ARRAY_BUFFER, 0, byte_len, ptr)` (benchmark/test both; buffer orphaning + `glBufferSubData` is safest across drivers; alternatively a ring buffer if draw count is high).
  - Set uniforms (you can skip redundant `glUniform*` calls via dirty flags if desired, though setting ~12 uniforms per `glEnd` is already very fast for a 2001 game).
  - Call `glDrawArrays(gpu_mode, 0, vertex_count)`.

### 7.8 `GL_PROGRAM_POINT_SIZE` on Desktop Core 3.3
- Remember §5.3.G: enable `0x8642` (`GL_PROGRAM_POINT_SIZE`) once at `ModernGlState::init` on desktop (`#[cfg(not(target_os = "emscripten"))]`), and **never** on Emscripten/GLES 3.0.

### 7.9 Clean Up Old Emscripten Workarounds After Shim Works
Once the shim is active on `target_os = "emscripten"`, remove these temporary hacks:
1. `scripts/build-web.sh:58–59`: remove `-C link-arg=-sLEGACY_GL_EMULATION=1` and replace `web/legacy-gl.js` with `web/shine-web.js` (keeping only the browser WebM video bridge, dropping `shine_web_init_legacy_gl`, and keeping `-sMIN_WEBGL_VERSION=2 -sMAX_WEBGL_VERSION=2`).
2. Replace `web/legacy-gl.js` with `web/shine-web.js`.
3. `src/frontend/sdl3_window/mod.rs:223–227`: remove `shine_web_init_legacy_gl()`.
4. `src/frontend/map_view/gl.rs`: remove `#[cfg(not(target_os = "emscripten"))]` guards on `GL_TEXTURE_GEN_*` and `glTexEnvi` / `glTexEnvfv` / `glTexGeni` / `glGetTexLevelParameteriv`.
5. `src/frontend/map_view/render.rs`:
   - Lines 49 & 133: enable `draw_surface_bump_pass` on all targets (remove `emscripten` no-op stub).
   - Lines 1393 & 1484: enable detail microtexture `glTexEnvi`/`glTexEnvfv` on all targets.
   - Lines 4033–4075: use `glTexGeni`/`GL_TEXTURE_GEN_S/T` on all targets (remove `emscripten` CPU `viewmodel_sphere_map_uv` branch).
6. `src/frontend/map_view/sim.rs:86–92`: remove `#[cfg(target_os = "emscripten")] let has_mips = true;` branch now that `glGetTexLevelParameteriv` is emulated via `tex_meta`.
7. `src/frontend/map_view/view_weapon.rs:541`: keep `viewmodel_sphere_map_uv` under `#[cfg(test)]` (or remove if no longer needed after verifying existing unit test `viewmodel_sphere_map_uv_centers_camera_facing_normal`).

---

## 8. Step-by-Step Implementation Plan (Milestone Checklist)

Follow `AGENTS.md` — build and test after each change, and **git commit between milestones**:

### Milestone 1: Pure-Rust Matrix Math + Unit Tests
1. Create `src/frontend/gl_backend/math.rs` with `Mat4`, `IDENTITY`, `mul`, `translate`, `rotate`, `ortho`, `frustum`, `inverse_4x4`, `transpose_4x4`, `transform_plane_to_eye`, `normal_matrix_3x3`, and `MatrixStack`.
2. Add comprehensive unit tests in `math.rs`:
   - `mul` associativity & identity
   - `translate` + `rotate(90°, 1, 0, 0)` transforming known Z-up points to Y-up
   - `ortho` mapping `(l, b, -n)` → `(-1, -1, -1)` and `(r, t, -f)` → `(1, 1, 1)`
   - `frustum` mapping near/far corners to NDC `[-1, 1]`
   - `inverse_4x4` on both rigid transforms AND mirror reflection matrices (`det = -1`), verifying `M * M^-1 ≈ I`
   - `transform_plane_to_eye` verifying `dot(plane_eye, MV * p) == dot(plane_obj, p)` for a reflected + translated camera matrix
   - `push` / `pop` stack depth & underflow safety
3. Run `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`. Commit.

### Milestone 2: Unified `gl_backend` Passthrough (Legacy Mode Only)
1. Create `src/frontend/gl_backend/raw.rs` and `src/frontend/gl_backend/mod.rs` with `GlBackendKind::Legacy` passthroughs for every function in `map_view/gl.rs` and `sdl3_window/ffi.rs:466–520`.
2. Replace `map_view/gl.rs` and `sdl3_window/ffi.rs` raw GL `extern "system"` blocks with re-exports from `crate::frontend::gl_backend`.
3. Add `gl_backend::has_extension(...)` and switch `sim.rs:57` and `gl_textures.rs:90` to use it.
4. Build `ShineNative` (Linux), `ShineNative` (Windows `x86_64-pc-windows-gnu`), `Shine` (`i686-pc-windows-gnu`), and run tests. Verify zero regressions in legacy mode. Commit.

### Milestone 3: Modern GL 3.3 Core Backend on Desktop Linux
1. Create `src/frontend/gl_backend/shaders.rs` and `src/frontend/gl_backend/modern.rs`.
2. Implement `ModernGlState`: dynamic proc loading, shader compile/link with error log reporting (`glGetShaderInfoLog`/`glGetProgramInfoLog`), VAO/VBO creation, `GL_PROGRAM_POINT_SIZE` on desktop, matrix stack, `glEnable`/`glDisable` routing, immediate-mode batching (`GL_POINTS`, `GL_LINES`, `GL_LINE_LOOP`, `GL_LINE_STRIP`, `GL_TRIANGLES`, `GL_TRIANGLE_STRIP`, `GL_TRIANGLE_FAN`, `GL_QUADS`, `GL_POLYGON`), `glAlphaFunc`, `glTexEnv*`, `glTexGeni`, `glClipPlane`, `glPointSize`, `glLineWidth`, `tex_meta` mip tracking, and `set_gamma_override`.
3. Wire `SDL_GL_CONTEXT_*` attributes, `gl_backend::init`, and `gl_backend::shutdown` in `src/frontend/sdl3_window/mod.rs`.
4. Update `GammaPostProcess` in `src/frontend/sdl3_window/gl_textures.rs` for Modern mode (§7.3) and notify `tex_meta` on compressed texture uploads.
5. Add `glClipPlane` restore after recursive portal rendering in `render_portals.rs:299`.
6. Test on Linux with `SHINE_GL_BACKEND=legacy` vs `SHINE_GL_BACKEND=modern`! Capture screenshots of:
   - Main menu / 2D UI / fonts / console overlay
   - Map 1 (`enter.SLV`) — standard surfaces, lightmaps, viewmodel + chrome sphere map, particles, HUD
   - Map with mirrors/portals — verify clip planes, front-face winding, recursive reflections, stencil masks
   - Map with water/acid/lava/fire procedural textures & detail microtextures (`GL_INTERPOLATE`)
   - Bump-mapped surfaces (`GL_DOT3_RGB`)
   - Alpha-cutout grates/ladders (`GL_ALPHA_TEST`)
   - Non-1.0 gamma setting (verify `GammaPostProcess` FBO + `u_inv_gamma`)
   - Smooth dynamic light glows (`GL_TRIANGLE_FAN`) and spark/point sprays (`GL_POINT_SMOOTH`, `GL_POINTS`, `GL_LINES`)
7. Fix any visual differences until `legacy` and `modern` screenshots match. Commit.

### Milestone 4: Emscripten / WebGL 2.0 Cutover
1. Handle `is_point_depth_visible` (`render_surfaces.rs:559`) via `trace_ray` fallback on `emscripten` / GLES 3.0 (§7.2).
2. Remove all temporary `emscripten` GL workarounds (§7.9), update `scripts/build-web.sh`, and delete `web/legacy-gl.js`.
3. Build with `./scripts/build-web.sh`.
4. Serve `target/wasm32-unknown-emscripten/release` over local HTTP and test in a browser with DevTools console open:
   - Confirm **zero** WebGL warnings/errors (`GL_INVALID_ENUM`, `GL_INVALID_OPERATION`, shader compile errors, incomplete textures).
   - Verify menus, gameplay, water/acid, mirrors/portals, chrome viewmodels, detail textures, bump maps, alpha cutouts, lens flares, and gamma.
5. Build all native targets (`ShineNative` Linux, `Shine` Windows x86, `ShineNative` Windows x64) and run the full test suite from `AGENTS.md`. Commit.

---

# Part 2: Future Modern Renderer Rewrite (`wgpu`, `SDL_GPU`, Native APIs & Retained GL)

Once reverse-engineering parity is substantially complete and the single-file monoliths (`render.rs` at ~4,184 lines, `sdl3_window/render.rs` at ~1,823 lines) are ready to be restructured (as tracked in `docs/TODO.md`), moving **beyond** the GL 1.1 shim to a real retained, high-level renderer unlocks major architectural, performance, and visual improvements.

## 1. Prerequisite: High-Level `Renderer` Trait & Scene Split

Before picking *any* future GPU API (`wgpu`, `SDL_GPU`, or retained GL3/GLES3), separate **what to draw** from **how the GPU draws it**:

```text
Game / MapView / UI
  │  (submits high-level commands & persistent resource handles)
  ▼
trait RenderBackend
  ├── LegacyGl11Backend        (optional; keep for 1:1 OG reference if desired)
  ├── RetainedGl3Backend       (OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0)
  └── WgpuBackend (or SdlGpu)  (Vulkan / Metal / DX12 / WebGPU / WebGL 2.0)
```

### Key High-Level Resources & Passes
1. **Static World Geometry (`WorldBuffers`):** Upload `.slv` vertices, indices, and curve Bezier patch meshes into persistent GPU VBOs/IBOs once on map load (rebuild only when `world_detail` changes). Dynamic movers/rotators just pass a per-object `mat4` transform uniform instead of re-emitting vertices on the CPU.
2. **Unified Material / Surface Shader:** Replace 4–5 multi-pass overdraws per surface (diffuse + lightmap + detail microtexture + bump map + fog) with a **single-pass** (or 2-pass) shader using multiple texture bindings (`u_diffuse`, `u_lightmap`, `u_detail`, `u_bump`).
3. **True Offscreen Render Targets (FBOs / Render Passes):** Render portals, mirrors, and cameras into dedicated color+depth textures instead of screen-scraping or complex main-framebuffer stencil hacks.
4. **Batched/Instanced Dynamic Geometry:**
   - One dynamic instance buffer for all particles, sparks, flares, casings, blood sprays, and decals.
   - One dynamic vertex buffer for all 2D HUD, menus, fonts, and console quads (1–5 draw calls total for the entire UI).
5. **Skinned/Animated Models:** Upload `.smd` static meshes once and update vertex buffers (or pass bone transforms to the vertex shader for GPU skinning).

---

## 2. Backend Options & Platform Coverage

### Platform Matrix

| Backend | Windows | Linux | macOS | iOS | Android | Web (WASM) | Extra Rust Crates |
|---|---|---|---|---|---|---|---|
| **Retained GL 3.3 Core / GLES 3.0 / WebGL 2.0** | OpenGL 3.3 | OpenGL 3.3 / GLES 3.0 | OpenGL 3.3 *(deprecated by Apple)* | Needs ANGLE | GLES 3.0 | WebGL 2.0 | **None (0)** |
| **`wgpu` (Rust WebGPU)** | DX12 / Vulkan | Vulkan / GLES 3.0 | **Metal (native)** | **Metal (native)** | Vulkan / GLES 3.0 | **WebGPU** + WebGL 2.0 fallback | **Heavy (~100–200 transitive)** |
| **`SDL_GPU` (SDL3 built-in)** | DX12 / Vulkan | Vulkan | **Metal (native)** | **Metal (native)** | Vulkan | Experimental / weak (no WebGL2 path) | **None (0)** *(already link SDL3)* |
| **Raw Native (`ash` + `windows-rs` + `objc2-metal`)** | DX12 | Vulkan | Metal | Metal | Vulkan | None (still need WebGL2/WebGPU) | Medium–Heavy (3 separate backends) |

---

### Option A: `wgpu` (WebGPU API across Desktop, Mobile, and Web)

`wgpu` is the Rust implementation of the WebGPU standard. On native platforms it translates directly to **Vulkan (Linux/Android/Windows)**, **Metal (macOS/iOS)**, and **Direct3D 12 (Windows)**. On WASM it targets **WebGPU** and can automatically fall back to **WebGL 2.0** (via `wgpu`'s GLES backend) on browsers without WebGPU.

#### Benefits
- **True first-class modern API everywhere:** Native Metal on macOS/iOS (future-proof if Apple ever drops OpenGL 4.1), native Vulkan on Linux/Android, native DX12 on Windows, native WebGPU on modern browsers, plus WebGL 2.0 fallback.
- **Much lower CPU/driver overhead:** Command buffers + pre-validated immutable `RenderPipeline` objects avoid GL's per-draw state validation overhead.
- **Compute shaders unlocked:** Enables GPU particle simulation, procedural fire/water/lava generation on GPU, frustum/occlusion culling, and modern post-processing.
- **Memory & API safety:** Strong Rust type safety, built-in validation layers, no global mutable GL state machine bugs.
- **Unified shader language (WGSL):** One shader language compiled to SPIR-V, MSL, DXIL, and GLSL automatically by `naga` (bundled with `wgpu`).

#### Cons & Engineering Costs
- **Massive dependency footprint:** `shine-rust/Cargo.toml` currently has only **3** cross-platform crates (`lewton`, `png`, `sevenz-turbo`). Adding `wgpu` pulls in `naga`, `wgpu-core`, `wgpu-hal`, `ash`, `metal`, `windows`, `glow`, etc. — significantly increasing clean build times, `Cargo.lock` size, and WASM binary size (+1–3 MB uncompressed).
- **Pipeline state permutation complexity:** Unlike OpenGL where `glBlendFunc` / `glDepthFunc` / `glDepthMask` / `glStencilOp` / `glCullFace` can be flipped freely between any two draws, WebGPU bakes all of those into **immutable `RenderPipeline` objects**. You must build a `PipelineCache` keyed by `(shader, blend_mode, depth_func, depth_write, cull_mode, stencil_state, topology)` to avoid recreating pipelines per frame.
- **Async initialization on Web:** `request_adapter()` and `request_device()` are `async` (especially in browsers), which requires adapting `ShineWeb`'s startup flow (`wasm-bindgen` vs Emscripten — **important:** `wgpu`'s web backend primarily targets `wasm32-unknown-unknown` + `wasm-bindgen`, NOT `wasm32-unknown-emscripten`, so migrating `ShineWeb` to `wgpu` would likely mean moving off Emscripten/SDL3-static to `wasm-bindgen` + `winit` or wiring custom Emscripten WebGPU bindings!).
- **Windowing glue:** Needs `raw-window-handle` bridging from `SDL_Window` (or replacing SDL3 windowing with `winit`).
- **Overkill for 2001 geometry alone:** A 2001 shooter has tiny draw counts and vertex budgets; you won't notice raw FPS differences on desktop unless you add modern effects (shadows, bloom, high-density particles).

---

### Option B: `SDL_GPU` (SDL3's Built-in Cross-Platform GPU API)

Since `shine-rust` **already links SDL3**, `SDL_GPU` (introduced in SDL 3.2) provides a Vulkan / Metal / DX12 abstraction directly inside `SDL3` with zero new Rust crates.

#### Benefits
- **Zero extra Rust dependencies** and tiny binary size.
- Native Vulkan (Linux/Android/Windows), Metal (macOS/iOS), and DX12 (Windows).
- Much simpler C API than raw Vulkan/DX12, integrated directly with `SDL_Window` and swapchains.

#### Cons
- **Weak browser story today:** `SDL_GPU` does not provide a universal WebGL 2.0 backend for browsers, so you would *still* need to maintain the WebGL 2.0 backend for `ShineWeb`.
- **External shader compilation pipeline:** Requires compiling shaders to multiple bytecode formats (SPIR-V for Vulkan, DXIL for DX12, MSL for Metal) either offline at build time or via `SDL_shadercross`.
- Less idiomatic Rust FFI (manual C structs/pointers, similar to `sdl3_window/ffi.rs`).

---

### Option C: Retained OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 (Upgrading Part 1 Without Changing APIs)

Instead of switching APIs at all, you can evolve Part 1's shim into a **real retained GL 3.3 Core / GLES 3.0 / WebGL 2.0 renderer** behind the `RenderBackend` trait.

#### Benefits
- **Zero new dependencies**, fast builds, tiny binaries, keeps Emscripten + SDL3 working cleanly.
- **Eliminates 90%+ of the performance overhead of the shim** (persistent VBOs/IBOs for maps & models, single-pass shaders, FBOs, instanced particles) — easily runs *Hired Team: Trial Gold* at hundreds/thousands of FPS on desktop and smooth 60–120+ FPS in browsers.
- **No pipeline permutation explosion** — dynamic blend/depth/stencil toggles stay cheap and simple.
- **One shader codebase (GLSL 330 / 300 es)** covers Windows, Linux, macOS, Android, and every browser (WebGL 2.0).

#### Cons
- **macOS deprecation risk:** Apple deprecated OpenGL at 4.1; while 3.3 Core still works today on macOS (including Apple Silicon via Apple's Metal-backed OpenGL layer), Apple could eventually remove it in a future macOS release.
- **No compute shaders** in GL 3.3 / GLES 3.0 / WebGL 2.0.
- **Browser/ANGLE overhead** is slightly higher than WebGPU for very large draw-call counts (though negligible once geometry is batched into persistent VBOs).

---

### Option D: Direct Native APIs (`ash` Vulkan + `objc2-metal` + DX12)
- **Not recommended.** Writing and maintaining three verbose low-level GPU backends manually for a 2001 game port multiplies engineering effort by 3–4× while still leaving Web unaddressed. If you want Vulkan + Metal + DX12, use `wgpu` or `SDL_GPU`.

---

## 3. Concrete Improvements Unlocked by a Full Modern Renderer (Regardless of Retained GL3 vs `wgpu`)

Once you move past the GL 1.1 immediate-mode shim to a high-level `RenderBackend`:

1. **Single-Pass World Shading:**
   - Combine diffuse texture + lightmap + dynamic lights + detail microtextures + DOT3 bump map + BSP fog volume in one shader pass instead of re-drawing world triangles 4–5 times with multiplicative/additive blend passes.
   - Fixes subtle overdraw/z-fighting artifacts and cuts fragment bandwidth dramatically.
2. **Real Offscreen FBO Portals, Mirrors & Screens:**
   - Render portals/mirrors to dedicated textures (or clean nested render passes) with proper clipping, eliminating stencil/depth buffer fights on complex maps.
3. **Better Shadows (Addresses `docs/TODO.md`):**
   - Replace or optionally upgrade the "hella fucky" OG shadows with clean shadow maps (or soft PCF shadow maps) while keeping OG shadows as a classic toggle.
4. **Accurate & Optional Enhanced Water / Acid / Lava / Fire:**
   - Move ripple distortion, caustics, and procedural textures to shaders (optional toggle alongside exact CPU-procedural parity mode), fixing the Map 3 waterline pixels and Map 4 acid rendering issues cleanly.
5. **Proper Linear-Space Gamma & Post-Processing:**
   - Render into an sRGB / HDR offscreen target with optional MSAA, FXAA, bloom, and accurate gamma curve without extra backbuffer copies.
6. **Batched/Instanced Effects & HiDPI Crisp UI:**
   - Draw all blood fog, smoke, sparks, casings, and decals in a handful of instanced draw calls.
   - Crisp resolution-independent HUD/console text rendering at 4K / Retina displays.

---

## 4. Recommended Long-Term Roadmap

1. **Phase 1 (Now):** Implement **Part 1** (thin GL 3.3 Core / GLES 3.0 / WebGL 2.0 shim behind `SHINE_GL_BACKEND=legacy|modern`). Unbreaks `ShineWeb` completely while keeping `legacy` GL 1.1 intact for ongoing RE work.
2. **Phase 2 (During/After File Cleanup in `TODO.md`):** Split `map_view/render.rs` and `sdl3_window/render.rs` behind a clean high-level `RenderBackend` trait and upgrade the `modern` backend to **Retained GL 3.3 Core / GLES 3.0 / WebGL 2.0** (persistent VBOs, single-pass shaders, FBOs, instanced particles).
3. **Phase 3 (Optional Endgame):** If macOS drops OpenGL or you want native Metal/Vulkan/DX12/WebGPU + compute shaders, implement a **`WgpuBackend`** against the same `RenderBackend` trait — with zero changes required to gameplay, physics, networking, or map simulation.
