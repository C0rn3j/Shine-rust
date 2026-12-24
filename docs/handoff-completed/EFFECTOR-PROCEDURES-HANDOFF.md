# Effector & Procedural Texture Handoff

## Completed & Committed (`main`)

1. **`Water::Pattern01` (`LightingN11`, `LightingN12`, `LightingN13`, `LightingN16`)**
   - `src/renderer/water.rs` (`WaterProcedure`) + `src/renderer/formats/resource.rs` (`lighting_n11_script` generalized for `Wave`/`Squeeze` deform, `RgbGen 'Fixed'` tint, and `Layer '1'` overlay).
   - Wired into `LoadedMap::water_procedures` and per-frame `glTexSubImage2D` updates in `src/frontend/map_view.rs`.

2. **Procedural Water & Bump Water (`Water::*` & `WaterPhong::*_bump`)**
   - Added `HorizontalLine`, `RainDrops`, and `Whirly` drop types (`ApplyWaterDropsToSimulationBuffers` `0x20003f70`) to `WaterProcedure` in `src/renderer/water.rs`.
   - `upload_water_procedure` now loads from `special_procedures.ses`, `liquid_procedures.ses`, and `liquid_procedures_bump.ses`; `water_proc_spec` wires `Water::Pacific01`, `Water::Pacific02`, `Water::LightRain01`, `Water::HeavyRain01`, `Water::ProForPool01`, `Water::Swamp01`, `Water::Noisy01`, `Water::Noisy02`, and `WaterPhong::*_bump`.

3. **Full `tesla0`..`tesla7` effector family, `LightingN14`/`N15`, & `LightingN22`**
   - Unified `tesla0`..`tesla7` in `src/frontend/map_view.rs` (`tesla_script_spec`, `TeslaSurfaceLayers`) with `-time * PI` rotation sign matching `RotateVertexTexcoords` (`0x200440f0`).
   - Generalized `lighting_n10_layers` in `src/renderer/formats/resource.rs` to parse `Turbulence`, enabling `LightingN22`.
   - Added `single_layer_additive_tcmod` (`src/renderer/formats/resource.rs`) and `LoadedSurface::base_tc_mod` (`src/frontend/map_view.rs`) for `LightingN14` and `LightingN15` (`T98/LASR04G4`, `Blend 'ONE ONE'`, `Rotate(1000 / -1000)`, `Scale(0.5, 0.5)`).

4. **Sky Lightning & Procedural Sparks (`HellFire`, `CTF`, `MonitorNoise`)**
   - **Ghidra (`/RendOGL.dll` & `/ShineEng.dll`)**:
     - Created `/ghidra-mcp/OGLSkyLightning` (108 bytes, packed) in both `/RendOGL.dll` and `/ShineEng.dll`; applied at `0x2049dc0c`.
     - Named/typed `g_aflSky_lightning_dir` (`0x204ff3d8`, formerly `g_flSky_lightning_dir`) and `g_flSky_lightning_distance` (`0x204ff3e4`); renamed `FUN_2004c380` → `GetRendererSkyParameterPtr`.
     - Typed `OGLSparksProcedure *this` (`__thiscall`) on `DrawRandomizedSparkLine` (`0x20007fb0`), `UpdateSparkRecordsAndPixels` (`0x20008290`), `SparksProcedureUpdateFrame` (`0x2000ae30`), and `UpdateSparkType22PixelOverrides` (`0x2000adb0`).
     - Named/typed spark lookup & PRNG globals in `/RendOGL.dll`: `g_abSparkSinTable` (`0x200ee984`), `g_abSparkCosTable` (`0x200ee784`), `g_abSparkHeatSinTable` (`0x200ee884`), `g_abProcedureRandomTable` (`0x200eea84`), `g_dwProcedureRandomIndex` (`0x2012eca4`), `g_nProcedureTablesInitialized` (`0x2012eca0`), plus plate comment on `UpdateSparkRecordsAndPixels` documenting all 29 emitter types (`0x00..0x1c`) and 12 spawned particle types (`0x20..0x2b`).
   - **`ShineNative` (`src/renderer/fire.rs`, `src/frontend/map_view.rs`)**:
     - Extended `GenericSparkFire` for arbitrary power-of-two `USize`/`VSize` (`128x128`, `256x256`), `FrameRate`, `Heat`, `Rising` (Filter Variant B), `LimitSparks`, `Gametes`, `Wheel`, `OzHasSpoken`, `Blaze`, `Cone`, `Cylinder`, `RandomCloud`, `CustomCloud`, `LineLightning`, `RampLightning`, `SphereLightning`, `Sparkle`, and `Sprinkler`.
     - Wired `Sparks::MonitorNoise` (`MonitorN01`), `Sparks::HellFire01`..`HellFire13`, `Sparks::HellRising01`, `Sparks::HellSlime01`, `Sparks::HellLightning01` (`HellBlue01` / `HellRed01`), and `Sparks::LightningBlue256_01..02`.
     - Added `FireCtfRedN01` (`red_ctf_script` / `red_fire`) alongside `FireCtfBlueN01` (`DeskFire`).
     - Added `sky_lightning_script`, `sky_lightning_bolt_layer`, and `SkyLightningRuntime` for `Sky.ses` (`InfRedGalLi`, `NightBlueLi`, `StormBlueLi` → `Li01`..`Li04`), brightening clouds by `1.5x` and drawing the additive bolt quad during flashes (thunder audio scheduling not yet wired).

## Remaining Similar Effects Not Yet Implemented in `ShineNative`

- All `Sparks` particle types used in `spark_procedures.ses` are now implemented in `GenericSparkFire` and wired in `map_view.rs`.

## Verification Commands (from `shine-rust/`)

```sh
cargo build --release --bin ShineNative
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
python3 scripts/test-progress-report.py
```

Last verified on `main`: `509 passed; 0 failed` (`cargo test --lib`), `13` tests `OK` (`test-progress-report.py`).
