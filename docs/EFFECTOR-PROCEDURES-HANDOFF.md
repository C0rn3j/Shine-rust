# Effector & Procedural Texture Handoff

## Completed & Committed (`main` @ `25b45cb`)

1. **`Water::Pattern01` (`LightingN11` pipe glow in `Enter`)** — commit `2824036`
   - Added `src/renderer/water.rs` (`WaterProcedure`, `CWaterProcedure` 2D wave simulation + horizontal warp of `T50/WYell01`).
   - Wired into `LoadedMap::water_procedures` and per-frame `glTexSubImage2D` updates in `src/frontend/map_view.rs`.

2. **Full `tesla0`..`tesla7` effector family** — commits `1589c7b`, `8a6e73f`
   - Unified `tesla0`..`tesla7` in `src/frontend/map_view.rs` (`tesla_script_spec`, `TeslaSurfaceLayers`):
     - `tesla0`, `tesla2`: environment-mapped `$lightmap` (`GL_DST_COLOR, GL_ZERO`) + 2 animated electric layers (`electric3`/`electric1` or `electric6`/`electric4`).
     - `tesla1`, `tesla3`: `NoLightmap` + 2 animated electric layers (`tesla3` adds `sfx/grid1` with `GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA`).
     - `tesla4`, `tesla5`, `tesla6`, `tesla7`: `NoLightmap`, opaque base layer (`t04/wall05c0`, `T09/LITE03V8`, or `T03/ceil02m1`, drawn with blending disabled and `glDepthMask(1)`) + 2 animated electric layers (`tesla4`/`tesla5` add `sfx/grid1`).
   - Updated `tesla_uv` rotation sign to `-time * PI` to match `RotateVertexTexcoords` (`0x200440f0` `FCHS`).

3. **Sky Lightning & Procedural Sparks Lightning** — commits `3aea282`, `25b45cb`
   - **Ghidra (`/RendOGL.dll` & `/ShineEng.dll`)**:
     - Created `/ghidra-mcp/OGLSkyLightning` (108 bytes, packed) in both `/RendOGL.dll` and `/ShineEng.dll`; applied at `0x2049dc0c` (`g_OGLSkyLightning`).
     - Named/typed `g_flSky_lightning_dir` (`0x204ff3d8`, `float[3]`) and `g_flSky_lightning_distance` (`0x204ff3e4`, `float`); renamed `FUN_2004c380` → `GetRendererSkyParameterPtr`.
     - Typed `OGLSparksProcedure *this` (`__thiscall`) on `DrawRandomizedSparkLine` (`0x20007fb0`), `UpdateSparkRecordsAndPixels` (`0x20008290`), and `SparksProcedureUpdateFrame` (`0x2000ae30`), and documented `LineLightning` (`0x17`), `RampLightning` (`0x18`), `SphereLightning` (`0x19`), and `ClientUpdateScheduledThunderSounds` (`0x10008860`).
   - **`ShineNative` (`src/renderer/fire.rs`, `src/frontend/map_view.rs`)**:
     - Extended `GenericSparkFire` for arbitrary power-of-two `USize`/`VSize` (`128x128`, `256x256`), `FrameRate`, `Heat`, `LimitSparks`, `LineLightning`, and `RampLightning` alongside `SphereLightning`, `Sparkle`, and `Sprinkler`.
     - Wired `Sparks::HellFire10` (`Hell10`), `Sparks::HellLightning01` (`HellBlue01` / `HellRed01` with script `Map = ...` palette lookup), and `Sparks::LightningBlue256_01..02`.
     - Added `sky_lightning_script`, `sky_lightning_bolt_layer`, and `SkyLightningRuntime` for `Sky.ses` (`InfRedGalLi`, `NightBlueLi`, `StormBlueLi` → `Li01`..`Li04`), brightening clouds by `1.5x` and drawing the additive bolt quad during flashes (thunder audio scheduling not yet wired).

4. **Ghidra Batch Helpers & Progress CSVs** — commits `6552756`, `3aea282`
   - Saved `ApplyRgbGenWaveformToBatchColors` (`0x200431e0`), `ApplyAlphaGenWaveformToBatchColors` (`0x20043280`), `ApplyVertexWaveDeformPosition` (`0x20043800`), `DeformVerticesFromCenter` (`0x20043a70`), and lightning structs/functions.
   - Refreshed `progress/*.csv` via `bash shine-rust/scripts/update_progress.sh` (zero `-BAD-` / deleted struct references).

## Remaining Similar Effects Not Yet Implemented in `ShineNative`

All underlying Ghidra structs (`OGLEffector`, `OGLEffectorLayer`, `OGLTextureLayer`, `OGLVertexWaveDeform`, `OGLWaterProcedure`, `OGLWaterPhongProcedure`, `OGLSparksProcedure`, `OGLGlassProcedure`, `OGLSkyLightning`) are documented in `/RendOGL.dll`:

1. **`Lighting.ses` (`NMG/HTT/Data/Effectors/Vicont/Lighting.ses`)**
   - `LightingN12`, `LightingN13`, `LightingN16`, `LightingN17`, `LightingN22`: `Water::Pattern01` on `T50/WYell01` with `RgbGen 'Fixed'` and a `Layer '1'` overlay (`LightingN13` also uses `DeformVertexes 'Squeeze'`).
   - `LightingN14`, `LightingN15`: `T98/LASR04G4` (`Blend 'ONE ONE'`, `tcMod Rotate(1000 / -1000)`, `Scale(0.5, 0.5)`).
   - `FireCtfBlueN01`, `FireCtfRedN01`, `MonitorN01`: `Sparks::ctf_base` (`test/bluegradient1`, `test/redgradient1`) and `Sparks::MonitorNoise` (`test/graygradient`).

2. **Procedural Water, Bump Water, and Remaining Sparks/HellFire**
   - `Water::Pacific01`, `Water::Pacific02`, `Water::LightRain01`, `Water::HeavyRain01`, `Water::ProForPool01`, `Water::Swamp01`, `Water::Noisy01`, `Water::Noisy02` (`liquids_basic.ses`, `lava&acid.ses`).
   - `WaterPhong::*_bump` (`liquids_bump.ses`).
   - `Sparks::HellFire01..09`, `Sparks::HellFire12..13`, `Sparks::HellRising01`, `Sparks::HellSlime01` (`hellfire.ses`, `spark_procedures.ses`).

## Verification Commands (from `shine-rust/`)

```sh
cargo build --release --bin ShineNative
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
python3 scripts/test-progress-report.py
```

Last verified on `main`: `508 passed; 0 failed` (`cargo test --lib`), `13` tests `OK` (`test-progress-report.py`).
