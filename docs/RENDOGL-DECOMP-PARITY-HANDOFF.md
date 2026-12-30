# RendOGL Decomp → Rust Parity Handoff

- **Date:** 2026-12-30
- **Decomp baseline:** `Bin/RendOGL.dll` at **1,395 / 1,493** matched functions (`233,491 B` exact, `0` failed, `98` pending; partial link `420,030 / 868,352 B`).
- **Purpose:** Track concrete discrepancies and unimplemented specifications in `shine-rust` surfaced by exact VC6 decompilation matches in `decomp/src/RendOGL/`.

---

## 1. Concrete Discrepancies to Fix in `shine-rust`

### 1.1 Procedural Bump-Map Normal Generation (`BumpOnly` / `type == 0xa0`)

- **Decomp:**
  - `decomp/src/RendOGL/texture_state.cpp` (`OGLRenderer::UpdateTextureRecordPixelsVirtual`, lines 265–268)
  - `decomp/src/RendOGL/texture_pixels.cpp` (`GenerateOpaqueRgbaTexturePixels` `0x2006bf10`, lines 193–217; `UploadGeneratedRgbaTextureWithMipmaps` `0x2006c470`, lines 221–253)
- **Exact behavior:**
  - Triggered when `type == 0xa0`, calling `UploadGeneratedRgbaTextureWithMipmaps(pixels, w, h, w, h, 4.0f, g_cvar_gl_MipProcedures.integer_value ? 0 : 3, 1)`.
  - Uses **wrapping forward differences** (not central differences with edge copy):
    ```c
    float c  = src[y * src_w + x] / 255.0f;
    float dx = (c - src[y * src_w + (x + 1) % src_w] / 255.0f) * scale; // scale = 4.0f
    float dy = (c - src[((y + 1) % src_h) * src_w + x] / 255.0f) * scale;
    float inv = 1.0f / (float)sqrt(dx * dx + dy * dy + 1.0f);
    float nx = -(dx * inv);
    float ny =  (dy * inv);
    float nz =  inv;
    // Written in BGRA byte order (alpha forced to 255):
    dst[i + 0] = (uchar)(nz * 127.0f + 128.0f);
    dst[i + 1] = (uchar)(nx * 127.0f + 128.0f);
    dst[i + 2] = (uchar)(ny * 127.0f + 128.0f);
    dst[i + 3] = 255;
    ```
  - When mipmapping (`!(flags & 2)`), sets `filter_enums[0]/[1]` and downsamples each level via `DownsampleRgbaTextureAndFreeSource` (`0x2006c0a0`). When `flags & 2`, sets `GL_LINEAR` (`9729.0f`) and uploads level 0 only.
- **Rust current state:**
  - `src/renderer/water.rs` (lines 286–288) discards `BumpOnly` (`"bumponly" => { i += 1; }`).
  - `src/frontend/map_view/loader_materials.rs` (lines 215–309) only implements the *static* heightmap normal builder (`0x2006cd80`), which uses central differences with edge copy and does not wrap.
- **Suggested fix:**
  1. Preserve `BumpOnly` in `WaterProcedure` / `WaterPhong` (gated on bump capability `feature_flags & 0x06` for `WaterPhong`, per `procedure_parse.cpp` lines 135–138).
  2. Add a separate `build_procedural_bump_normal_rgba` matching `0x2006bf10` / `0x2006c470` (keep `0x2006cd80` for static heightmaps).
  3. Add a unit test verifying output bytes against `0x2006bf10`.

### 1.2 `Sparks::*` Script Parser Bugs (`OGLSparksProcedure::ParseSettings`)

- **Decomp:** `decomp/src/RendOGL/procedure_parse.cpp` (`OGLSparksProcedure::ParseSettings`, lines 168–246)
- **Rust current state:** `src/renderer/fire.rs` (`GenericSparkFire::from_named_script`, lines 510–536)
- **Discrepancies:**
  1. **`BumpOnly` rejected:** Rust hits `_ => return None` instead of setting `direct_bind = 1`.
  2. **`Heat` clamping:** Decomp parses as signed `int` and clamps `< 0 → 4`, `> 255 → 255`. Rust parses as `u8`, failing on out-of-range values.
  3. **`LimitSparks` clamping:** Decomp parses as signed `int` and clamps `< 0 → 4`, `> 2048 → 2048` (allowing `0`). Rust rejects `limit_sparks == 0` and does not cap at `2048`.
  4. **Keyword ordering:** Decomp accepts header keywords in any order anywhere inside the body alongside `Spark` blocks. Rust breaks out of header parsing upon encountering the first `spark` token.
- **Related minor differences (`Water::*` / `WaterPhong::*`):**
  - `src/renderer/water.rs` (lines 225–300) vs `decomp/src/RendOGL/procedure_parse.cpp` (lines 30–166): Rust shares a single keyword loop instead of separating `Water::` vs `WaterPhong::` keyword tables, drops `BumpOnly`, and ignores negative `FrameRate` values (decomp assigns `rate_b = rate_a = ParseScriptFloat(arg)` unconditionally).

### 1.3 Hardware Gamma Ramp + `r_OverbrightBits` (`UpdateRendererGammaTables`)

- **Decomp:** `decomp/src/RendOGL/gamma_ramp.cpp` (`OGLRenderer::UpdateRendererGammaTables` `0x20079da0`, lines 66–98; `CaptureAndValidateDeviceGammaRamp` `0x20079b50`, `SetDeviceGammaRampFromByteTables` `0x20079cd0`)
- **Exact behavior:**
  - `overbright_bits = g_cvar_r_OverbrightBits.integer_value`, forced to `0` if `!(feature_flags & 0x10)` or `!fullscreen`, capped to `2` (`color_bits > 16`) or `1` (`color_bits <= 16`), floored at `0`.
  - `identity_light = 1.0f / (float)(1 << overbright_bits)`, `identity_light_byte = (int)(identity_light * 255.0f)`.
  - Clamps `r_intensity` up to `1.0f` if `<= 1.0f`; clamps `vid_gamma` to `[0.5f, 3.0f]`.
  - Builds byte table:
    - `g == 1.0f`: `val = i`
    - else: `val = (int)(255.0 * pow(i / 255.0, 1.0 / g) + 0.5)`
    - Then `val <<= overbright_bits`, clamped to `[0, 255]`.
- **Rust current state:**
  - `src/frontend/sdl3_window/gl_textures/gamma.rs` (lines 158–162) and `src/frontend/sdl3_window/mod.rs` (lines 417–423) match the shipped `Shine.ini` default (`r_OverbrightBits = 0`, reducing to `pow(rgb, 1.0 / gamma)` on `[0.5, 3.0]`).
  - If `r_OverbrightBits != 0` is configured, Rust only applies `MapOverbrightBits` to lightmaps and does not fold `r_OverbrightBits` into the gamma curve or `identity_light`.

### 1.4 `r_ShowLines` Debug Overlay (`DrawMeshUntexturedWhite`)

- **Decomp:** `decomp/src/RendOGL/effector_draw.cpp` (`OGLRenderer::DrawMeshUntexturedWhite` `0x200723b0`, lines 159–185)
- **Exact behavior:** Binds `white_texture` (`GL_TEXTURE_2D` remains enabled), sets `glColor3f(1, 1, 1)`, applies packed render state `0x11000`, disables color/texcoord client arrays, and draws the mesh's strips (`GL_TRIANGLE_STRIP`/`GL_TRIANGLE_FAN`) or indexed triangles directly.
- **Rust current state:** `src/frontend/map_view/render/world.rs` (lines 558–598) disables `GL_TEXTURE_2D` and emits manual `GL_LINES` per triangle edge on opaque/cutout surfaces only (minor debug-mode visual difference).

---

## 2. Unimplemented Features Now Spec'd by Exact Decomp

### 2.1 Loose-File Texture Fallback (`LoadTextureByTryingImageExtensions`)

- **Decomp:** `decomp/src/RendOGL/texture_load.cpp` (`0x200802f0`)
- **Rust current state:** `src/renderer/formats/resource/textures.rs` only reads `.stx` (`SPCK`) archives.
- **Exact contract:**
  - Calls `g_pEngine_filesystem->ResolvePath(name, g_szAlt_textures_resource_path, base)`.
  - Iterates `g_apImage_extensions` (`0x200ac838`), appending each extension to `base` and calling `LoadImageFromFilePath` (`0x200866d0`).
  - Rejects images where `g_nImage_load_failed_flag != 0` or `img->format == 0`.
  - **DXT capability gate:** If `!(g_pRenderer->feature_flags & 0x40)` and `!(flags & 0x400)`, skips images with `img->format` equal to `9`, `10`, or `11` (DXT1/3/5).
  - Uploads via `CreateTextureFromImageObject(img, name, "AllImages", flags, param, extra)` and returns the first non-null texture.

### 2.2 `Glass::*` Procedural Textures

- **Decomp:**
  - `decomp/src/RendOGL/procedure_glass.cpp` (`AdvanceGlassPanning` `0x2000b120`, `UpdateGlassPanningAndWarp`)
  - `decomp/src/RendOGL/procedure_parse.cpp` (`OGLGlassProcedure::ParseSettings`, lines 248–357)
- **Rust current state:** Not implemented under `src/renderer/`.
- **Exact contract:**
  - Keywords: `USize`, `VSize`, `FrameRate`, `GlassTexture` (loaded via `LoadIndexedTextureArchiveVirtual`), `PanningStyle`, `TimeMethod` (`FrameRate` = `0`, `RealTime` = `1`), `HorizPanSpeed`, `VertPanSpeed`, `MoveGlass`, `Frequency`, `Amplitude`.
  - **`PanningStyle` strings (note exact shipped typo `"Circullar"`):**
    - `0` `"Linear"`: `effective = (pan_x, pan_y)`
    - `1` `"Circullar"`: `pan_x + (int)(sin(f * elapsed * 0.0012) * amp)`, `pan_y + (int)(cos(f * elapsed * 0.0012) * amp)`
    - `2` `"Gestation"`: `sin(f * elapsed * 0.0012)` and `cos(f * elapsed * 0.0011)` (asymmetric Y frequency)
    - `3` `"WavyX"`: `pan_x + (int)(sin(f * elapsed * 0.0012) * amp * 0.5f)`, `pan_y`
    - `4` `"WavyY"`: `pan_x`, `pan_y + (int)(cos(f * elapsed * 0.0012) * amp * 0.5f)`
    - Where `f = frequency + 1`, `amp = amplitude + 1`, `elapsed += dt * 1200.0f`, `pan_x -= (horizontal_speed + 128) * dt * 2`, `pan_y += (vertical_speed + 128) * dt * 2`.

### 2.3 Terrain Loading & Sector LOD

- **Decomp:** `decomp/src/RendOGL/terrain_load.cpp`, `decomp/src/RendOGL/terrain_sector.cpp`, `decomp/src/RendOGL/terrain_lifetime.cpp`
- Reference implementations are now verified and available whenever terrain parity work is picked up in `shine-rust`.

---

## 3. Already Verified as Matching (No Fix Needed)

| Area | Rust | Decomp | Notes |
|---|---|---|---|
| SPCK / LZSS reader | `shared/spck.rs` | `decomp/src/RendOGL/resource_file.cpp` | `compression == 2`, 4-byte uncompressed length header, `0xfee` space-filled ring buffer, `(j & 0xf) + 3` match length all match. |
| Fog volume pass | `src/frontend/map_view/render_surfaces.rs` (lines 264–315) | `decomp/src/RendOGL/effector_draw.cpp` (`DrawEffectorFogPass` `0x20073090`, lines 289–308) | `fog_texture` binding, `GL_SRC_ALPHA / GL_ONE_MINUS_SRC_ALPHA`, `GL_LEQUAL` (`0x65`) vs `GL_EQUAL` (`0x100065`) all match. |
| `vid_gamma` base curve (`r_OverbrightBits = 0`) | `src/frontend/sdl3_window/gl_textures/gamma.rs` | `decomp/src/RendOGL/gamma_ramp.cpp` (`0x20079da0`) | `pow(rgb, 1.0 / gamma)` on `[0.5, 3.0]` matches default `Shine.ini`. |
