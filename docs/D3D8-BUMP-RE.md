# RendD3D8.dll Bump Mapping Reverse Engineering

Static findings from `NMG/HTT/Bin/RendD3D8.dll` (same SHA-256 as `Bin/RendD3D8.dll`:
`61ea2d2a7003d635a9269e87a6833f8ca8d45c088b793e6d203ce17950f90d06`, image base `0x20000000`).
Original source file: `F:\prejects\shine2\RenderDll\RendD3D8_dll\D3DRenderBump.cpp`.

## Summary

`RendD3D8.dll` implements **hardware EMBM** (Environment-Mapped Bump Mapping, `D3DTOP_BUMPENVMAP`)
and has an **unfinished/broken DOT3** capability check. It never actually renders DOT3 bump maps.

## Cvars

| Cvar | Struct VA | Value VA | Default | Notes |
|---|---|---|---|---|
| `r_UseBumpmap` | `0x20094c78` | `0x20094c88` | `0` | Master toggle (flags `0x10`, checked in caps detection and `SetEmbmBumpState`). |
| `d3d8_BumpType` | `0x20098418` | `0x20098428` | `0` | `0` = EMBM (`feature_flags \|= 4`), `1` = DOT3 (`feature_flags \|= 2`). Flags `0x20`. |
| `d3d8_BumpMode` | `0x200983f0` | `0x20098400` | `0` | Registered in `FUN_200673d0`, **never read** anywhere in the DLL. |
| `d3d8_MipBump` | `0x20098378` | `0x20098388` | `0` | When `0`, forces `flags \|= 3` (no mipmaps) on `0xa0`/`0xb0` bump/env layers. |

## Feature Detection (`DetectD3D8CapsAndFormats`, `0x2005c4e0`)

At `0x2005d29a..0x2005d349`, bits `0x2` (DOT3) and `0x4` (EMBM) of `CRender3DD3D+0x4300`
(`feature_flags`) are cleared and re-evaluated if `r_UseBumpmap != 0` and multitexture
(`feature_flags & 1`) is enabled:

- **`d3d8_BumpType == 0` (EMBM, default):**
  Requires `D3DTEXOPCAPS_BUMPENVMAP` (`0x200000` in `+0x2e898`) and
  `MaxTextureBlendStages >= 3` (`+0x2e89c >= 3`). Sets `feature_flags |= 4`.
- **`d3d8_BumpType == 1` (DOT3):**
  Requires `D3DTEXOPCAPS_DOTPRODUCT3` (`0x800000`), `D3DPTEXTURECAPS_CUBEMAP`
  (`0x800` in `+0x2e844`), and `D3DFMT_A8R8G8B8` support (`+0x2f0a8 != 0`).
  Sets `feature_flags |= 2`, calls `D3DXCreateCubeTexture(pDevice, 256, D3DX_DEFAULT, 0, D3DFMT_A8R8G8B8, D3DPOOL_MANAGED, &g_pCubeTex)` (`0x2007310e`, storing into `0x2052a484`).
  - **Bug (inverted check at `0x2005d332..0x2005d343`):**
    If `0x2052a484 != NULL` (i.e. cube texture creation **succeeded**), it clears bit `0x2`
    (`and al, 0xfd`)! Furthermore, `0x2052a484` is never read anywhere else in the DLL.

`InitD3D8Renderer` (`0x2005b4a0`) logs:
- `(feature_flags & 6) == 0` -> `"No"`
- `(feature_flags & 2) != 0` -> `"Yes (DOT3)"`
- else -> `"Yes (EMBM)"`

## Rendering Pipeline

### Dispatch (`FUN_20052c50`, `FUN_20052d70`)
When a layer has `layer->mode == 3`, it calls `DrawMeshBump` (`0x20055f50`).

### `DrawMeshBump` (`0x20055f50`, original `CRender3DD3D::mfMTDrawMeshBump`)
1. Calls `FUN_20066f50(layer->state_flags)` and resets `this[0xbd3a] = 0`.
2. Binds stage 0 base texture (`FUN_200654e0(0, -1)`).
3. Binds stage 1 (`0xa0`) bump/height texture (`FUN_20065570(layer, (*(uint*)(g_pCurEffector + 8) >> 1) & 1)`).
4. Binds stage 2 (`0xb0`) environment map (`FUN_200654e0(0xb0, -1)`).
5. Calls vtable `+0x15c` (`SetEmbmBumpState`, `0x200560a0`) with mode `cVar1 != 0 ? 2 : 1` (enable).
6. Calls `IDirect3DDevice8::DrawIndexedPrimitive(D3DPT_TRIANGLELIST, 0, nVerts, 0, nIndices / 3)`.
7. Calls vtable `+0x15c` (`SetEmbmBumpState`) with mode `0` (disable).

### `SetEmbmBumpState` (`0x200560a0`, vtable `+0x15c` at `0x20081820`)
Unregistered in the initial Ghidra auto-analysis; created as a 1,306-byte function.
Checks `(feature_flags & 4) != 0 && r_UseBumpmap != 0`.

- **Disable (`mode == 0`, `0x20056535`):**
  Unbinds textures `0xa0` and `0xb0`, resets stage 0 `COLOROP = D3DTOP_MODULATE` (`4`) and
  stage 1 `COLOROP = D3DTOP_DISABLE` (`1`), and disables stage 1 and 2 texgen/transforms.
- **Enable (`mode != 0`):**
  Computes the 2×2 EMBM rotation/scale matrix `[m00, m01, m10, m11]` (default identity):
  - `effector->bump_eval_mode` (`+0xbc`):
    - `1` (`Shine`): derives yaw/pitch angles from the directional light vector at `0x2052aa14..0x2052aa1c`.
    - `2` (`Eye`): derives angles from camera angles (`0x2052adf0`, `0x2052adf4`).
    - `3` (`Wave`): uses `bump_eval_wave` (`+0xc0..+0xd0`) over time (`0x2052a4e8`) with `sin`/`cos` lookup tables (`0x204a1f74`, `0x204a2f74`).
  - Sets D3D8 texture stage states (`SetTextureStageState`, vtable `+0xfc`):
    - **Stage 0:** `COLOROP = D3DTOP_SELECTARG1` (`2`) (base diffuse).
    - **Stage 1:** `COLOROP = D3DTOP_BUMPENVMAP` (`0x16` = 22), `COLORARG1 = D3DTA_TEXTURE` (`2`), `COLORARG2 = D3DTA_CURRENT` (`1`).
      - `D3DTSS_BUMPENVMAT00` (`7`) = `m00`
      - `D3DTSS_BUMPENVMAT01` (`8`) = `-m01`
      - `D3DTSS_BUMPENVMAT10` (`9`) = `m10`
      - `D3DTSS_BUMPENVMAT11` (`10`) = `m11`
      - `D3DTSS_BUMPENVLSCALE` (`22`) = `bump_scale != 0 ? bump_scale : 1.0` (`+0xd8`)
      - `D3DTSS_BUMPENVLOFFSET` (`23`) = `bump_offset` (`+0xdc`)
      - `D3DTSS_TEXCOORDINDEX` (`11`) = `0`
    - **Stage 2:** `TEXCOORDINDEX` (`11`) = `1`, `COLOROP` from `TexColorOp` (`0..10`), `COLORARG1 = D3DTA_TEXTURE`, `COLORARG2 = D3DTA_CURRENT`.

## Bump Texture Formats & Surface Fillers

`DetectD3D8CapsAndFormats` checks:
- `D3DFMT_V8U8` (`0x3c` = 60, `"BumpU8V8"`) stored at `CRender3DD3D+0x2f1a0`
- `D3DFMT_L6V5U5` (`0x3d` = 61, `"BumpU5V5L6"`) stored at `CRender3DD3D+0x2f1d4`

`InitTextureFormatFillers` (`0x20063920`) prefers `BumpU8V8` (`0x2052a530`) over
`BumpU5V5L6` (`0x2052a52c`) in the texture filler table (`0x2052a4fc..0x2052a523`).

### Signed Gradient Formula
Both `FillBumpU8V8Surface` (`0x200646d0`) and `FillBumpU5V5L6Surface` (`0x20064b70`)
convert an 8-bit heightmap `H(x, y)` into 2-byte signed `(du, dv)` deltas:

```c
du = H(x - 1, y) - H(x + 1, y);
if (H(x, y) < H(x - 1, y) && H(x, y) < H(x + 1, y)) {
    du = max(H(x - 1, y) - H(x, y), H(x, y) - H(x + 1, y));
}
dv = H(x, y - 1) - H(x, y + 1);
dst[0] = (int8_t)du;
dst[1] = (int8_t)dv;
```

- `FillBumpU8V8Surface` (`0x200646d0`) wraps borders using `& (width - 1)` / `& (height - 1)`.
- **Bug in `FillBumpU5V5L6Surface` (`0x20064b70`):** It writes raw 8-bit `(du, dv)` bytes
  instead of packing 5/5/6-bit `L6V5U5` fields, and reads `pbVar12[-1]` at `x == 0` without
  bounds/wrap handling.

### Heightmap Mipmaps (`UploadHeightmapWithMipmaps`, `0x2005fdd0`)
Generates 8-bit heightmap mipmaps when `d3d8_MipBump != 0` using either a 2×2 box filter
(`DAT_20094530 != 0`) or a 3×3 weighted kernel (`DAT_20097a90`, `>> 4`).
