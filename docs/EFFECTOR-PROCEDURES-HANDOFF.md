# Effector & Procedural Texture Handoff

## Completed & Committed (`main` @ `6552756`)

1. **`Water::Pattern01` (`LightingN11` pipe glow in `Enter`)** — commit `2824036`
   - Added `src/renderer/water.rs` (`WaterProcedure`, `CWaterProcedure` 2D wave simulation + horizontal warp of `T50/WYell01`).
   - Wired into `LoadedMap::water_procedures` and per-frame `glTexSubImage2D` updates in `src/frontend/map_view.rs`.

2. **Full `tesla0`..`tesla7` effector family** — commits `1589c7b`, `8a6e73f`
   - Unified `tesla0`..`tesla7` in `src/frontend/map_view.rs` (`tesla_script_spec`, `TeslaSurfaceLayers`):
     - `tesla0`, `tesla2`: environment-mapped `$lightmap` (`GL_DST_COLOR, GL_ZERO`) + 2 animated electric layers (`electric3`/`electric1` or `electric6`/`electric4`).
     - `tesla1`, `tesla3`: `NoLightmap` + 2 animated electric layers (`tesla3` adds `sfx/grid1` with `GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA`).
     - `tesla4`, `tesla5`, `tesla6`, `tesla7`: `NoLightmap`, opaque base layer (`t04/wall05c0`, `T09/LITE03V8`, or `T03/ceil02m1`, drawn with blending disabled and `glDepthMask(1)`) + 2 animated electric layers (`tesla4`/`tesla5` add `sfx/grid1`).
   - Updated `tesla_uv` rotation sign to `-time * PI` to match `RotateVertexTexcoords` (`0x200440f0` `FCHS`).

3. **Ghidra (`/RendOGL.dll`) & Progress CSVs** — commit `6552756`
   - Created and saved 4 batch helper functions in `/RendOGL.dll`:
     - `ApplyRgbGenWaveformToBatchColors` (`0x200431e0`)
     - `ApplyAlphaGenWaveformToBatchColors` (`0x20043280`)
     - `ApplyVertexWaveDeformPosition` (`0x20043800`)
     - `DeformVerticesFromCenter` (`0x20043a70`)
   - Verified `RotateVertexTexcoords` (`0x200440f0`), `ApplyPositionWaveToTexcoords` (`0x20043ec0`, `tcMod Turbulence`), `SetCullModeCached` (`0x20055a10`), and `OpenGLApplyPackedRenderState` (`0x20055670`).
   - Refreshed `progress/RendOGL.csv` via `bash shine-rust/scripts/update_progress.sh` (zero `-BAD-` / deleted struct references).

## Remaining Similar Effects Not Yet Implemented in `ShineNative`

All underlying Ghidra structs (`OGLEffector`, `OGLEffectorLayer`, `OGLTextureLayer`, `OGLVertexWaveDeform`, `OGLWaterProcedure`, `OGLWaterPhongProcedure`, `OGLSparksProcedure`, `OGLGlassProcedure`) are already documented in `/RendOGL.dll`:

1. **`Lighting.ses` (`NMG/HTT/Data/Effectors/Vicont/Lighting.ses`)**
   - `LightingN12`, `LightingN13`, `LightingN16`, `LightingN17`, `LightingN22`: `Water::Pattern01` on `T50/WYell01` with `RgbGen 'Fixed'` and a `Layer '1'` overlay (`LightingN13` also uses `DeformVertexes 'Squeeze'`).
   - `LightingN14`, `LightingN15`: `T98/LASR04G4` (`Blend 'ONE ONE'`, `tcMod Rotate(1000 / -1000)`, `Scale(0.5, 0.5)`).
   - `FireCtfBlueN01`, `FireCtfRedN01`, `MonitorN01`: `Sparks::ctf_base` (`test/bluegradient1`, `test/redgradient1`) and `Sparks::MonitorNoise` (`test/graygradient`).

2. **Procedural Water, Bump Water, and Sparks/HellFire**
   - `Water::Pacific01`, `Water::Pacific02`, `Water::LightRain01`, `Water::HeavyRain01`, `Water::ProForPool01`, `Water::Swamp01`, `Water::Noisy01`, `Water::Noisy02` (`liquids_basic.ses`, `lava&acid.ses`).
   - `WaterPhong::*_bump` (`liquids_bump.ses`).
   - `Sparks::HellFire01..13`, `Sparks::HellLightning01`, `Sparks::HellRising01`, `Sparks::HellSlime01`, `Sparks::LightningBlue256_01..02` (`hellfire.ses`, `Player.ses`).

## Verification Commands (from `shine-rust/`)

```sh
cargo build --release --bin ShineNative
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
python3 scripts/test-progress-report.py
```

Last verified on `main`: `506 passed; 0 failed` (`cargo test --lib`), `13` tests `OK` (`test-progress-report.py`).
