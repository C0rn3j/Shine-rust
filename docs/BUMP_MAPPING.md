# Bump Mapping in *Hired Team: Trial Gold* (`RendD3D8.dll` & `RendOGL.dll`)

Comprehensive static reverse-engineering reference for bump mapping across both
original renderers and effector script loading.

---

## Executive Summary

The game ships **two completely different hardware bump-mapping backends**, selected
by which renderer DLL is loaded:

| Renderer | Technique | Status in OG Binary | Cvars |
|---|---|---|---|
| `RendD3D8.dll` | **EMBM** (`D3DTOP_BUMPENVMAP`) | Implemented (`D3DRenderBump.cpp`) | `r_UseBumpmap`, `d3d8_BumpType=0`, `d3d8_MipBump` |
| `RendD3D8.dll` | **DOT3** (`D3DTOP_DOTPRODUCT3`) | **Unfinished / broken** (inverted cube-map check disables it whenever `D3DXCreateCubeTexture` succeeds) | `d3d8_BumpType=1`, `d3d8_BumpMode` (unused) |
| `RendOGL.dll` | **DOT3** (`GL_NV_register_combiners` + `GL_EXT_texture_cube_map`) | Implemented (`GLRenderBump.cpp`), disabled without NVIDIA register combiners; has wrong UV stride bug | `r_UseBumpmap`, `gl_BumpMode`, `gl_BumpShadowing` |

`RendD3D8.dll` SHA-256: `61ea2d2a7003d635a9269e87a6833f8ca8d45c088b793e6d203ce17950f90d06` (base `0x20000000`).  
`RendOGL.dll` SHA-256: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493` (base `0x20000000`).

See also [D3D8-BUMP-RE.md](D3D8-BUMP-RE.md) and [OpenGL_Improvements.md](OpenGL_Improvements.md).

---

## Shared Effector Script Syntax

All bump parameters are parsed identically in `RendD3D8.dll` (`FUN_2003aa10`,
`FUN_2003cdd0`, `FUN_200397a0`) and `RendOGL.dll`.

### `_bump` Variant Lookup (`FUN_200397a0`)
When `(renderer->feature_flags & 6) != 0`, the effector loader first tries to
load `<name>_bump` before falling back to `<name>`. When neither DOT3 (`0x2`)
nor EMBM (`0x4`) is active, `_bump` scripts are skipped completely.

### Effector-Level Parameters (`FUN_2003aa10`)

| Key | Offset in `SEffector` | Values / Type | Behavior |
|---|---|---|---|
| `BumpEval` | `+0xbc` (`int`) | `Shine` (`1`), `Eye` (`2`), `Wave` (`3` + waveform at `+0xc0..+0xd0`) | Controls how the 2×2 EMBM matrix is computed each draw. Missing argument sets `0`. |
| `BumpScale` | `+0xd8` (`float`) | float | Written to `D3DTSS_BUMPENVLSCALE`. Value `0.0` defaults to `1.0` at draw time. |
| `BumpOffset` | `+0xdc` (`float`) | float | Written to `D3DTSS_BUMPENVLOFFSET`. |

### Layer-Level Parameters (`FUN_2003cdd0`)

| Key | Values | Behavior |
|---|---|---|
| `TexType = Bump` | internal stage tag `0xa0` | Gated by `(feature_flags & 6) != 0`. Uses stage 1 (`0xa0`). |
| `TexType = Environment` | internal stage tag `0xb0` | Gated by `(feature_flags & 6) != 0`. Uses stage 2 (`0xb0`). |
| `BumpDetect` | `Green`, `Red`, `Blue`, `Intensity`, `Alpha` | **Validated and discarded.** Neither `RendD3D8.dll` nor `RendOGL.dll` stores or uses the selected channel. |
| `TexColorOp` | `0..10` | Stage 2 blend op (see D3D8 mapping table below). |

### Procedural Water (`WaterPhong`, `FUN_20005c70`)
`BumpMapLight`, `BumpMapAngle`, and `BumpOnly` are separate software-water
parameters used by `WaterPhong::*_bump` procedures, unrelated to hardware
EMBM/DOT3 surface passes. See [WATER-ANIMATION-AND-FOUNTAIN-HANDOFF.md](WATER-ANIMATION-AND-FOUNTAIN-HANDOFF.md).

---

## `RendD3D8.dll` — Hardware EMBM Pipeline

### Cvars

| Cvar | Struct VA | Value VA | Default | Flags | Notes |
|---|---|---|---|---|---|
| `r_UseBumpmap` | `0x20094c78` | `0x20094c88` | `0` | `0x10` | Master toggle checked in caps detection and `SetEmbmBumpState`. |
| `d3d8_BumpType` | `0x20098418` | `0x20098428` | `0` | `0x20` | `0` = EMBM (`feature_flags \|= 4`), `1` = DOT3 (`feature_flags \|= 2`). |
| `d3d8_BumpMode` | `0x200983f0` | `0x20098400` | `0` | `0x00` | Registered in `FUN_200673d0`, **never read** anywhere in the DLL. |
| `d3d8_MipBump` | `0x20098378` | `0x20098388` | `0` | `0x00` | When `0`, forces `flags \|= 3` (no mipmaps) on `0xa0`/`0xb0` layers. |

### Capability Detection (`DetectD3D8CapsAndFormats`, `0x2005c4e0`)

At `0x2005d29a..0x2005d349`:
1. Clears `feature_flags` (`+0x4300`) bits `0x2 | 0x4`.
2. Requires `r_UseBumpmap != 0` and multitexture (`feature_flags & 1`).
3. **`d3d8_BumpType == 0` (EMBM, default):**
   - Requires `D3DTEXOPCAPS_BUMPENVMAP` (`0x200000` in `+0x2e898`).
   - Requires `MaxTextureBlendStages >= 3` (`+0x2e89c >= 3`).
   - Sets `feature_flags |= 4`.
4. **`d3d8_BumpType == 1` (DOT3):**
   - Requires `D3DTEXOPCAPS_DOTPRODUCT3` (`0x800000`).
   - Requires `D3DPTEXTURECAPS_CUBEMAP` (`0x800` in `+0x2e844`).
   - Requires `D3DFMT_A8R8G8B8` support (`+0x2f0a8 != 0`).
   - Sets `feature_flags |= 2`, calls `D3DXCreateCubeTexture(pDevice, 256, D3DX_DEFAULT, 0, D3DFMT_A8R8G8B8, D3DPOOL_MANAGED, &g_pCubeTex)` (`0x2007310e` -> `0x2052a484`).
   - **Bug (`0x2005d332..0x2005d343`):** Checks `if (g_pCubeTex != NULL) feature_flags &= ~2;` — **inverted!** Creation succeeding immediately disables DOT3, and `0x2052a484` is never read anywhere else.

`InitD3D8Renderer` (`0x2005b4a0`) logs `"No"`, `"Yes (DOT3)"`, or `"Yes (EMBM)"`.

### Draw Sequence (`DrawMeshBump`, `0x20055f50`)

Dispatched by `FUN_20052c50` and `FUN_20052d70` when `layer->mode == 3`:

1. `FUN_20066f50(layer->state_flags)`; `this[0xbd3a] = 0`.
2. Bind stage 0 base diffuse (`FUN_200654e0(0, -1)`).
3. Bind stage 1 (`0xa0`) bump map (`FUN_20065570(layer, (*(uint*)(g_pCurEffector + 8) >> 1) & 1)`).
4. Bind stage 2 (`0xb0`) env map (`FUN_200654e0(0xb0, -1)`).
5. Enable EMBM via vtable `+0x15c` (`SetEmbmBumpState`, `0x200560a0`) with mode `cVar1 != 0 ? 2 : 1`.
6. `IDirect3DDevice8::DrawIndexedPrimitive(D3DPT_TRIANGLELIST, 0, nVerts, 0, nIndices / 3)`.
7. Disable EMBM via vtable `+0x15c` (`SetEmbmBumpState(0, ...)`).

### `SetEmbmBumpState` (`0x200560a0`, vtable `+0x15c` at `0x20081820`)

Requires `(feature_flags & 4) != 0 && r_UseBumpmap != 0`.

#### Disable (`mode == 0`)
- Unbinds textures `0xa0` and `0xb0` (`FUN_20064d00(0, 0xa0/0xb0)`).
- Resets `D3DTSS_COLOROP`: stage 0 = `D3DTOP_MODULATE` (`4`), stage 1 = `D3DTOP_DISABLE` (`1`).
- Disables stage 1 & 2 texture coordinate transforms (`FUN_20053470(0, 1/2)`).

#### Enable (`mode != 0`)
Computes 2×2 matrix `[m00, m01, m10, m11]` (default identity `[1, 0, 0, 1]`):

- **`BumpEval = 1` (`Shine`):**
  Reads directional light vector `L = (x, y, z)` at `0x2052aa14..0x2052aa1c`:
  - `azimuth = atan2(y, x) * (180 / π)` (wrapped `+360` if `< 0`; special case `90°` if `z >= 0` else `270°` when `x == y == 0`).
  - `elevation = -atan2(z, sqrt(x² + y²)) * (180 / π)` (wrapped `+360` if `< 0`).
  - `m00 = cos(elev)`, `m01 = sin(elev)`, `m10 = sin(azim)`, `m11 = cos(azim)` (all angles converted to radians via `* π * (1/180)`).
- **`BumpEval = 2` (`Eye`):**
  Uses camera angles at `0x2052adf0` (pitch/elev) and `0x2052adf4` (yaw/azim) in degrees:
  - `m00 = cos(pitch)`, `m01 = sin(pitch)`, `m10 = sin(yaw)`, `m11 = cos(yaw)`.
- **`BumpEval = 3` (`Wave`):**
  Uses `bump_eval_wave` (`+0xc0..+0xd0`) and time (`0x2052a4e8`):
  - `idx = (int)((time * freq + phase) * 1024.0) & 0x3ff`.
  - `c = cos_lut[idx] * amp + base` (`0x204a2f74`), `s = sin_lut[idx] * amp + base` (`0x204a1f74`).
  - `m00 = 1.0` (unchanged), `m01 = c` (negated to `-c` in `BUMPENVMAT01`), `m10 = c`, `m11 = s`.

D3D8 Texture Stage State setup (`SetTextureStageState`, vtable `+0xfc`):

| Stage | State | Value |
|---|---|---|
| 0 | `COLOROP` | `D3DTOP_SELECTARG1` (`2`) |
| 1 | `COLOROP` | `D3DTOP_BUMPENVMAP` (`0x16` = 22) |
| 1 | `COLORARG1` / `COLORARG2` | `D3DTA_TEXTURE` (`2`) / `D3DTA_CURRENT` (`1`) |
| 1 | `BUMPENVMAT00` (`7`) | `m00` |
| 1 | `BUMPENVMAT01` (`8`) | `-m01` |
| 1 | `BUMPENVMAT10` (`9`) | `m10` |
| 1 | `BUMPENVMAT11` (`10`) | `m11` |
| 1 | `BUMPENVLSCALE` (`22`) | `bump_scale != 0.0 ? bump_scale : 1.0` |
| 1 | `BUMPENVLOFFSET` (`23`) | `bump_offset` |
| 1 | `TEXCOORDINDEX` (`11`) | `0` |
| 2 | `TEXCOORDINDEX` (`11`) | `1` |
| 2 | `COLOROP` | Mapped from `TexColorOp` (table below) |
| 2 | `COLORARG1` / `COLORARG2` | `D3DTA_TEXTURE` (`2`) / `D3DTA_CURRENT` (`1`) |

#### `TexColorOp` → `D3DTOP_*` Jump Table (`0x200565bc`)

| `TexColorOp` | `D3DTOP` value | Name |
|---|---|---|
| `0` | `1` | `D3DTOP_DISABLE` |
| `1`, `5`, `8` | `4` | `D3DTOP_MODULATE` |
| `2` | `5` | `D3DTOP_MODULATE2X` |
| `3` | `6` | `D3DTOP_MODULATE4X` |
| `4` | `12` (`0xc`) | `D3DTOP_BLENDDIFFUSEALPHA` |
| `6` | `7` | `D3DTOP_ADD` |
| `7` | `8` | `D3DTOP_ADDSIGNED` |
| `9` | `22` (`0x16`) | `D3DTOP_BUMPENVMAP` |
| `10` | `2` | `D3DTOP_SELECTARG1` |

### Bump Texture Formats & Surface Fillers

`DetectD3D8CapsAndFormats` checks `D3DFMT_V8U8` (`0x3c`, `"BumpU8V8"`) at `+0x2f1a0`
and `D3DFMT_L6V5U5` (`0x3d`, `"BumpU5V5L6"`) at `+0x2f1d4`.
`InitTextureFormatFillers` (`0x20063920`) prefers `BumpU8V8` over `BumpU5V5L6`.
Textures are created via `D3DXCreateTexture` (`FUN_200636a0` -> `0x20073080`) with
`MipLevels = ((flags & 3) != 0) ? 1 : D3DX_DEFAULT (-1)`.

Both `FillBumpU8V8Surface` (`0x200646d0`) and `FillBumpU5V5L6Surface` (`0x20064b70`)
compute signed `(du, dv)` from an 8-bit heightmap `H(x, y)`:

```c
du = H(x - 1, y) - H(x + 1, y);
if (H(x, y) < H(x - 1, y) && H(x, y) < H(x + 1, y)) {
    du = max(H(x - 1, y) - H(x, y), H(x, y) - H(x + 1, y));
}
dv = H(x, y - 1) - H(x, y + 1);
dst[0] = (int8_t)du;
dst[1] = (int8_t)dv;
```

- `FillBumpU8V8Surface` wraps border coordinates with `& (width - 1)` / `& (height - 1)`.
- **Bug in `FillBumpU5V5L6Surface` (`0x20064b70`):** Writes raw 8-bit `(du, dv)` bytes
  instead of packing 5/5/6-bit `L6V5U5`, and reads `pbVar12[-1]` at `x == 0` without
  wrap/bounds checking.

### Heightmap Mipmaps (`UploadHeightmapWithMipmaps`, `0x2005fdd0`)
When `d3d8_MipBump != 0`, generates 8-bit heightmap mipmaps using either:
- 2×2 box average (`DAT_20094530 != 0`), or
- 3×3 weighted kernel `[1, 2, 1; 2, 4, 2; 1, 2, 1] >> 4` (shift array `0x20097a90`: `[0, 1, 0, 1, 2, 1, 0, 1, 0]`).

---

## `RendOGL.dll` — Hardware DOT3 Pipeline

### Cvars & Gating (`OpenGLDetectExtensionsAndHardwareEffectorModes`, `0x2005f020`)

| Cvar | Value VA | Default | Notes |
|---|---|---|---|
| `r_UseBumpmap` | `0x200a4cc8` | `0` | Master toggle checked at detection time. |
| `gl_BumpMode` | (read in `0x20075580`) | `0` | `1` enables specular DOT3 passes when `this->alpha_bits != 0`. |
| `gl_BumpShadowing` | (read in `0x20075580`) | `0` | `0` -> mode `1` (full `SPARE0.rgb`); non-zero -> mode `2` (`0.3 * SPARE0.rgb`). |

Enabling `OGL_FEATURE_BUMP_DOT3` (`0x2`) requires **all four**:
- `r_UseBumpmap != 0`
- `GL_ARB_multitexture`
- `GL_NV_register_combiners` (generic `ARB`/`EXT_texture_env_dot3` alone is **not** accepted)
- `GL_EXT_texture_cube_map`

Without them, `EffectorLoadAndCompileByName` (`0x200398a0`) skips `_bump` lookup and
`0x2003ced0` rejects bump/env layers. `RendOGL.dll` never sets bit `0x4` (EMBM).

### Tangent-Space Pass (`OGLRenderer::OpenGLRenderBumpMappedSurface`, `0x20075580`)

Dispatched by `EffectorDrawCb_20072800` when `pLayer->texture_layer_count == 3`:

1. Applies `pLayer->state_flags`; returns early if `(this->feature_flags & 4) != 0`.
2. Builds inverse entity transform (or identity for world geometry) and transforms:
   - Sun position: `g_aGlobal_sun_dir * 2000.0 + g_OGLViewState.aOrigin`
   - Camera origin: `g_OGLRenderFrameInput.aOrigin`
   - Up to **3 active dynamic lights** from `g_OGLRenderFrameInput.pDlights` (`g_dwActive_dlight_mask`).
3. For each triangle in `g_render_batch_indices`:
   - Computes tangent `T` from edges and `du` (`uv.x`), using fast inverse sqrt (`0x5f3759df`).
   - Gram-Schmidt orthogonalizes `T` against per-vertex normal `N` from `g_pBatch_vertex_buffer_base`.
   - Computes bitangent `B = T × N`.
   - Writes tangent-space light vectors to `g_apBump_tangent_light_vecs[light]` (stride `0x10`) and
     half-vectors `normalize(L_ts + V_ts)` to `g_apBump_tangent_half_vecs[light]` (stride `0x10`).
4. Multi-pass draw sequence:
   - **Pass 0 (base diffuse):** `OpenGLConfigureBumpCombinerPass(0)` + `OpenGLDrawBumpPassGeometry(BUMP_PASS_BASE_UV, 0)`.
   - **Pass 1/2 (diffuse DOT3):** `glDepthFunc(GL_EQUAL)`, `glBlendFunc(GL_DST_COLOR, GL_ZERO)`,
     mode `1` (`gl_BumpShadowing == 0`) or `2` (`gl_BumpShadowing != 0`).
   - **Pass 4 (specular DOT3, only when `gl_BumpMode == 1 && alpha_bits != 0`):**
     For each light `0..nLightCount-1`: `glBlendFunc(GL_DST_ALPHA, GL_ONE)` + mode `4` (`BUMP_PASS_HALF_VEC_2`).
   - Restores `GL_LEQUAL`, disables blending, resets multitexture state and client arrays.

### NV Register Combiner Equations (`OpenGLConfigureBumpCombinerPass`, `0x2006ea10`)

Uses normalization cubemap texture `0x80` on TMU1 and normal map `pLayer->texture_layers[1]` on TMU0:

- **Mode 0:** Disables `GL_REGISTER_COMBINERS_NV` (`0x8522`) and TMU1; binds `pLayer->texture_layers[0]` on TMU0.
- **Modes 1 & 2 (diffuse DOT3, 1 stage):**
  - Stage 0 RGB: `SPARE0.rgb = dot(expand(N_ts), expand(L_ts))`
  - Stage 0 Alpha: `SPARE0.a = clamp(8 * L_ts.z, 0, 1)` (horizon self-shadow mask)
  - Final combiner (`CONSTANT_COLOR0 = (0.5, 0.5, 0.5, 1.0)`):
    - Mode 1: `out = clamp(SPARE0.a * SPARE0.rgb + CONSTANT_COLOR0, 0, 1)`
    - Mode 2: `out = clamp(SPARE0.a * (0.3 * SPARE0.rgb) + CONSTANT_COLOR0, 0, 1)`
  - Final alpha: `SPARE0.a`.
- **Modes 3 & 4 (specular DOT3, 2 stages):**
  - Computes `SPARE0 = (H_ts.z >= 0) ? (N_ts · H_ts) * ((N_ts · H_ts) - 0.5) : 0`.
  - Final combiner outputs `SPARE0^4` blended additively with `GL_DST_ALPHA, GL_ONE`.
- **Mode 5:** 2-stage secondary combiner blend pass.

### Normal Map Generation & Upload

- **`BuildHeightmapNormalVectorMipChain` (`0x2006cd80`):**
  - If any input scale is `0.0`: `sx = max(1, w/h)`, `sy = max(1, h/w)`, `sz = 1.0`.
  - Interior texels: `dx = (h[x+1,y] - h[x-1,y]) / 255 * -2.0 * sx`, `dy = (h[x,y+1] - h[x,y-1]) / 255 * -2.0 * sy`, `dz = 4.0 * sz`, normalized when length `> 1e-5`.
  - Copies border rows/columns from nearest interior neighbor; builds 2×2 renormalized mip grids.
  - **Leak note:** nonsquare/non-power-of-two inputs take a one-level allocation path then overwrite the output pointer without releasing.
- **`BuildAndUploadHeightmapNormalTexture` (`0x2006d6f0`):**
  Uploads as `GL_RGB8` (`0x8051`), `DSDT8_NV` (`0x86fa`, byte or short HILO), or `SIGNED_RGB8_NV` (`0x86ff`).

### Known OG `RendOGL.dll` Bump Bugs (and `Shine.exe` Fixes)

1. **Wrong UV stride (`0x20075f80`):** `glTexCoordPointer(2, GL_FLOAT, 0, base + uv_offset)` passes stride `0` instead of the active batch stride (`24/32/36/40`). Fixed by `SHINE_FIX_BUMP_STRIDE` (`src/win32_bridge/bump_stride.rs`).
2. **UV generation overwrites positions (`0x2004a040`):** Writing UV set 2 on a 32-byte layout clobbers the next vertex's X/Y. Fixed by `SHINE_FIX_BUMP_LAYERS`.
3. **Cubemap bound as `GL_TEXTURE_2D` (`0x2006eafa`, `0x2006ee20`):** Normalization cubemap `0x80` is bound with the wrong target instead of `GL_TEXTURE_CUBE_MAP`. Fixed by `SHINE_FIX_BUMP_LAYERS`.
4. **CVA lock & client-unit reset (`0x20073ce0`, `0x20074260`, `0x2006e9a0`):** Locks client arrays across pointer switches; disables client array on server-only unit switch. Fixed by `SHINE_FIX_BUMP_STATE`.
5. **World format `0x2e` lightmap UV offset (`0x2003860a`):** Reads `+16` instead of `+24`. Fixed by `SHINE_FIX_BUMP_FORMAT`.
6. **Heightmap extraction pointer bug (`0x2007e1db`):** Reads original pixel stream instead of the extracted single-channel buffer, turning repeating RGBA bytes into stripes. Fixed by `SHINE_FIX_BUMP_HEIGHT`.

### Existing Ghidra Types in `/RendOGL.dll` (`/ghidra-mcp/`)

| Kind | Name | Size | Notes |
|---|---|---|---|
| Enum | `OGLBumpPassMode` | 4 | `BUMP_PASS_BASE_UV=0`, `LIGHT_VEC_1=1`, `LIGHT_VEC_2=2`, `HALF_VEC_1=3`, `HALF_VEC_2=4` |
| Enum | `OGLCombinerInputMapping` | 4 | `GL_UNSIGNED_IDENTITY_NV` .. `GL_SIGNED_NEGATE_NV` |
| Enum | `OGLCombinerOpKind` | 4 | `NV_COMB_OP_MUL=0`, `DOT3=1`, `MUX=2`, `SUM=3` |
| Enum | `OGLEffectorBumpEvalMode` | 4 | `BUMPEVAL_NONE=0`, `SHINE=1`, `EYE=2`, `WAVE=3` |
| Enum | `OGLRendererFeatureBits` | 4 | `MULTITEXTURE=1`, `BUMP_DOT3=2`, `BIT_4_UNRESOLVED=4`, `CUBE_MAP=1024`, `NV_REGISTER_COMBINERS=0x200000`, `NV_TEXTURE_SHADER=0x800000` |
| Enum | `OGLTextureEnvMode` | 1 | `TEXENV_REPLACE=0` .. `TEXENV_BUMPENVMAP=9`, `SELECTARG1=10` |
| Struct | `OGLStride12Grid` | `0x0c` | Heightmap/normal vector grid (`width`, `height`, `items`) |
| Struct | `OGLEffector` | `0x130` | Full effector including `bump_eval_mode`, `bump_eval_wave`, `bump_scale`, `bump_offset` |
| Struct | `OGLEffectorLayer` | — | Layer record including `texture_layers[]`, `state_flags` |

See [OpenGL_Improvements.md](OpenGL_Improvements.md) for the full diagnostic history.

---

## Ghidra Types in `/RendD3D8.dll` (`/ghidra-mcp/`)

### Enums
| Enum | Size | Values |
|---|---|---|
| `D3DBumpEvalMode` | 4 | `BUMP_EVAL_NONE=0`, `BUMP_EVAL_SHINE=1`, `BUMP_EVAL_EYE=2`, `BUMP_EVAL_WAVE=3` |
| `D3D8BumpType` | 4 | `BUMP_TYPE_EMBM=0`, `BUMP_TYPE_DOT3=1` |
| `D3D8LayerRenderMode` | 4 | `LAYER_RENDER_STANDARD=0`, `LAYER_RENDER_SPECIAL=2`, `LAYER_RENDER_BUMP=3` |
| `D3DTexColorOp` | 1 | `TEX_COLOR_OP_DISABLE=0`, `MODULATE=1`, `MODULATE2X=2`, `MODULATE4X=3`, `BLEND_DIFFUSE_ALPHA=4`, `MODULATE_5=5`, `ADD=6`, `ADDSIGNED=7`, `MODULATE_8=8`, `BUMPENVMAP=9`, `SELECTARG1=10` |
| `D3DTextureOp` | 4 | `D3DTOP_DISABLE=1` .. `BLENDDIFFUSEALPHA=12`, `BUMPENVMAP=22`, `BUMPENVMAPLUMINANCE=23`, `DOTPRODUCT3=24` |
| `D3DTextureStageStateType` | 4 | `D3DTSS_COLOROP=1` .. `BUMPENVMAT00..11=7..10`, `TEXCOORDINDEX=11`, `BUMPENVLSCALE=22`, `BUMPENVLOFFSET=23` |
| `D3DTextureArg` | 4 | `D3DTA_DIFFUSE=0`, `CURRENT=1`, `TEXTURE=2`, `TFACTOR=3`, `SPECULAR=4` |
| `D3DFORMAT` | 4 | `A8R8G8B8=0x15` .. `P8=0x29`, `V8U8=0x3c`, `L6V5U5=0x3d`, `DXT1/3/5` |
| `D3DRenderFeatureFlags` | 4 | `FEAT_MULTITEXTURE=0x1`, `FEAT_BUMP_DOT3=0x2`, `FEAT_BUMP_EMBM=0x4`, `FEAT_PALETTED_TEX=0x8`, `FEAT_HW_GAMMA=0x10`, `FEAT_DXT=0x40`, `FEAT_ANISOTROPY=0x100`, `FEAT_DETAIL_TEX=0x1000`, `FEAT_HW_EFFECTORS_GF1=0x10000`, `FEAT_HW_EFFECTORS_GF2=0x20000`, `FEAT_NO_MIPMAPPING=0x2000000`, `FEAT_ZBUFFER_LOCK=0x4000000` |
| `D3DTextureStageTag` | 4 | `TEX_STAGE_BASE=0x0`, `TEX_STAGE_BUMP=0xa0`, `TEX_STAGE_ENVIRONMENT=0xb0` |
| `D3DBumpFormat` | 4 | `D3DFMT_V8U8=0x3c`, `D3DFMT_L6V5U5=0x3d` |

### Structs
| Struct | Size | Purpose |
|---|---|---|
| `D3DRenderer` | `0x2f4ec` (193,772) | Partial `CRender3DD3D` layout: `feature_flags` (`+0x4300`), `d3d8`/`device` (`+0x2e800`/`+0x2e804`), caps (`+0x2e814..+0x2e8a0`), all 11 `D3DTextureFormatDesc` slots (`+0x2f09c..+0x2f2a4`, including `fmt_bump_u8v8` `+0x2f1a0` and `fmt_bump_u5v5l6` `+0x2f1d4`), `packed_render_state` (`+0x2f4e4`), `active_texture_stage` (`+0x2f4e8`). |
| `D3DTextureFiller` | `0x08` (8) | Texture format filler wrapper (`vtable`, `D3DTextureFormatDesc *`). |
| `D3DEffectorWaveform` | `0x18` (24) | `BumpEval Wave` parameters (`type`, `base`, `amplitude`, `phase`, `frequency`, `reserved`). |
| `D3DTextureFormatDesc` | `0x34` (52) | Format descriptor linked list node in `CRender3DD3D` (`+0x2f09c..+0x2f2a4`; `BumpU8V8` at `+0x2f1a0`, `BumpU5V5L6` at `+0x2f1d4`). |
| `D3DMipLevel` | `0x24` (36) | Heightmap/texture mipmap level record (`width`, `height`, `log2_width`, `log2_height`, `data`, `num`, `max`). |
| `D3DEffectorLayerOps` | `0x10` (16) | Layer blend op (`tex_color_op` at `+0x0c`, `bump_mode_flag` at `+0x0e`). |
| `D3DEffectorLayerHeader` | `0x10` (16) | Layer texture stage pointers and `layer_ops` at `+0x08`. |
| `D3DRenderPass` | `0x28` (40) | Render pass node (`layer_ptr`, `render_mode` where `3` = bump, `state_flags` at `+0x24`). |
| `D3DEffector` | `0xe0` (224) | Partial effector view covering `flags` (`+0x08`), `sort_order`, `name`, `draw_routine`, `layers`, `bump_eval_mode` (`+0xbc`), `bump_eval_wave` (`+0xc0`), `bump_scale` (`+0xd8`), `bump_offset` (`+0xdc`). |
| `D3DTextureInfo` | `0x128` (296) | Texture record (`flags` `+0x48`, `width_alt`/`height_alt` `+0x6c/+0x70`, `raw_pixels` `+0x80`, `width`/`height` `+0x90/+0x94`, `stage_handles` `+0xe4`, `dirty_stage_mask` `+0xf4`, `mip_*` `+0x100`, `bump_mip_*` `+0x10c`, `d3d_texture` `+0x124`). |

### Typed Functions
| VA | Function | Role |
|---|---|---|
| `0x20055f50` | `DrawMeshBump` | `CRender3DD3D::mfMTDrawMeshBump` |
| `0x200560a0` | `SetEmbmBumpState` | Vtable `+0x15c` EMBM matrix & TSS setup (newly created) |
| `0x2005b0b0` | `InitializeTextureFormatDesc` | Populates `0x34`-byte `D3DTextureFormatDesc` nodes |
| `0x2005b4a0` | `InitD3D8Renderer` | Logs `"No"`, `"Yes (DOT3)"`, `"Yes (EMBM)"` |
| `0x2005c4e0` | `DetectD3D8CapsAndFormats` | Caps & format detection (contains inverted DOT3 check bug) |
| `0x2005fdd0` | `UploadHeightmapWithMipmaps` | 8-bit heightmap mip generator (`d3d8_MipBump`) |
| `0x200636a0` | `CreateD3DTexture` | `D3DXCreateTexture` wrapper |
| `0x20063920` | `InitTextureFormatFillers` | Prefers `BumpU8V8` over `BumpU5V5L6` |
| `0x20064690` | `EnsureBumpU8V8TextureObject` | Allocates `D3DFMT_V8U8` texture object |
| `0x200646d0` | `FillBumpU8V8Surface` | Signed `(du, dv)` filler with border wrap |
| `0x20064b30` | `EnsureBumpU5V5L6TextureObject` | Allocates `D3DFMT_L6V5U5` texture object |
| `0x20064b70` | `FillBumpU5V5L6Surface` | Signed `(du, dv)` filler (**bug**: writes raw 8-bit bytes, no wrap) |
| `0x20064d00` | `SetTextureStageBinding` | Binds/uploads textures for stages `0`, `0xa0`, `0xb0` |
| `0x20065570` | `SetBumpTextureStage` | Stage 1 (`0xa0`) dynamic/static bump texture bind |

