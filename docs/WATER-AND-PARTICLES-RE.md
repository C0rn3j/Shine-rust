# Water Procedures, WaterPhong, and Particle Spray Reverse Engineering

Static findings from `Bin/RendOGL.dll` (SHA-256
`24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`) and current
`ShineNative` implementation for procedural water, Phong bump-water,
`TexCoordMod` turbulence, and `OGLParticleSpray` plane collisions.

---

## 1. Original `RendOGL.dll` Findings

### 1.1 `OGLWaterProcedure` (`TexProcedure 'Water::*'`)
- **Simulation buffers (`ConstructWaterBaseProcedure` `0x20003880`, `InitWaterProcedureBuffers` `0x20004960`):**
  - Two row-interleaved half-resolution (`width/2 x height/2`) `u8` height
    planes initialized to `0x80` (`128` = neutral height).
  - `aColor_lookup` (`1536` bytes) computes `clamp(raw / 2, 0, 255)` for
    `raw = sum4 - 2 * curr` (i.e. `next = clamp(128 + (dL + dR + dU + dD)/2 - dC, 0, 255)`)
    with no `>> 5` damping.
  - `aWave_lookup` (`1024` bytes) computes
    `clamp(trunc((idx - 511) * wave_amplitude / 512.0), -128, 127)` as `i8`
    (`wave_amplitude` is `u8`).
- **Kernel & Warping (`WaterPatchedEvenKernelPart1/2` `0x20580030`/`0x2058027c`, `WarpWaterSourceTexture` `0x20005730`):**
  - Writes `aWave_lookup[512 + 2 * dX]` (with bilinearly averaged `2 * dX`
    across 2×2 blocks) into `pixel_data`.
  - `WarpWaterSourceTexture` warps `source` horizontally by `pixel_data[y, x]`
    as `i8`, wrapping with `width - 1`.
- **Drops (`InitProcedureSharedLookupTables` `0x200037b0`, `ParseWaterDropDefinition` `0x20004b30`, `ApplyWaterDropsToSimulationBuffers` `0x20003f70`):**
  - `g_abSparkSinTable` / `g_abSparkCosTable`: `trunc(128.0 * sin/cos(i / 256.0 * TAU) + 127.4) as u8`.
  - `g_abProcedureRandomTable`: 512 bytes seeded with MSVCRT `rand()`
    (`seed = seed * 214013 + 2531011`).
  - `Phase` and `Speed` are parsed as 8.8 fixed-point `u16`; `X` and `Y` are
    halved (`v / 2` as `u8`); default `Depth` is `0`.
  - 19 drop types: `FixedDepth`, `PhaseSpot`, `ShallowSpot`, `HalfAmpl`,
    `RandomMover` (uses high byte of `phase_step` as `i8` speed),
    `FixedRandomSpot`, `Whirly` (`ox = trunc(cos_u8 * size_x * (-1/255))`,
    `x - ox`), `HorizontalLine`, `VerticalLine`, `DiagonalLine1`,
    `DiagonalLine2`, `HorizontalOsc`, `VerticalOsc`, `DiagonalOsc1`,
    `DiagonalOsc2`, `RainDrops` (`>> 8`, writes `curr = depth`, `prev = -depth`),
    `AreaClamp`, `LeakyTap`, `DrippyTap`.

### 1.2 `OGLWaterPhongProcedure` (`TexProcedure 'WaterPhong::*'`)
- **Settings (`ParseWaterPhongProcedureSettings` `0x20005cd0`):**
  - Parses `BumpMapLight`, `BumpMapAngle`, `PhongRange`, `PhongSize`,
    `Refraction` (`warp_enabled`), `BumpOnly`.
- **Lookup & Upload (`BuildWaterPhongLookupTable` `0x20005b60`, `StepAndMaybeWarpWaterPhong` `0x20006490`, `UploadWaterPhongTexture` `0x20006580`):**
  - `BuildWaterPhongLookupTable` computes a 1024-byte `u8` diffuse + specular
    Phong table from `(512 - idx) * (wave_amplitude / 255) / 196`,
    `L_ang = bump_map_light * pi / 255`, `V_ang = bump_map_angle * pi / 255`,
    and `R = phong_size / 512`.
  - When `Refraction = 0` (`warp_enabled == 0`, used by all shipped
    `WaterPhong::*_bump` procedures), `UploadWaterPhongTexture` saturating-adds
    the lookup byte to each RGB channel of `source` (preserving alpha) rather
    than warping.

### 1.3 `EffectorCompileLayer` (`0x2003dd32`) & `TexCoordMod` (`0x20043ec0`)
- Shaders with `Procedure = <name>` (including `Water01Blue01..06`,
  `LavaRed01..04`, `PoolN01`) pair `TexProcedure` with `TexCoordMod`
  (`Turbulence`, `Stretch`), `RgbGen`, and `Blend`.
- `ApplyPositionWaveToTexcoords` (`0x20043ec0`) evaluates `Turbulence` using
  `g_flRender_frame_delta * Freq + Start`.

### 1.4 `OGLParticleSpray` (`FontainBlue90` in `Prayer`)
- `prayer.slv` places two `client_effect` `"fontainblue90"` entities
  (`angle = 270`, `origin = (-188, 538, -284)` and `(188, 538, -284)`) above
  `water01blue06` (`Water::HeavyRain01`) pools.
- `FontainBlue90` (`Effectors/basic/lines.ses`) defines
  `VarStartPos (0 12 0.5)`, `Particle ( Lines ... )`, and
  `Collide 'Plane' ( PlaneAxis (0 0 1) PlaneOffs (0 0 -64) NumSparks = 2 Sparks ( Polygons ... ) )`.
- `SpawnParticleFromPool` (`0x2002d4a0`) and `RenderParticleSpray`
  (`0x2002dd70`) operate in entity-local space rotated by `entity_yaw_deg`
  (`270°` rotates `VarStartPos` Y=`12` into world X=`±12` across the hole).
- `UpdateParticleAndHandleCollision` (`0x2002ccb0`) detects plane crossings
  (`prev_dist >= 0 && curr_dist <= 0`), terminates the primary particle at the
  intersection, and spawns `NumSparks` secondary `Sparks` particles.
- `RenderParticleSpray` (`0x2002dd70`) dispatches on `primary_stage_prefix.mode`:
  when primary is `OGL_PARTICLE_POINTS` or `OGL_PARTICLE_LINES`, it calls
  `RenderParticlePointsOrLines` (`0x20076f50`), which draws **all** active
  particles (including `Sparks`) using the primary stage's `Lines`/`Points` mode
  and `Size`, ignoring `Sparks`'s `Polygons` token.

---

## 2. `ShineNative` Implementation

- **[`src/renderer/water.rs`](../src/renderer/water.rs):** `WaterProcedure`
  matches `OGLWaterProcedure` (`0x80` height planes, `aWave_lookup`, `2 * slope`
  lookup indexing in `warp_output`, shared trig/random tables, all 19 drop
  types) and `WaterMode::Phong` (`WaterPhong::*` saturating-add RGB
  compositing).
- **[`src/renderer/formats/resource/wall_scripts.rs`](../src/renderer/formats/resource/wall_scripts.rs):**
  Preserves `TexCoordMod`, `RgbGen Fixed`, `Blend`, and `NoLightmap` alongside
  `Procedure = <name>`.
- **[`src/frontend/map_view/loader/`](../src/frontend/map_view/loader/):**
  Resolves `water::*` and `waterphong::*` (including `lava01` and `pattern01`),
  skips `$lightmap` layers (e.g. `PoolN01`), and routes `LavaRed*`/`LavaGreen*`
  through `Water::lava01`.
- **[`src/frontend/map_view/particles/`](../src/frontend/map_view/particles/) & [`render.rs`](../src/frontend/map_view/render.rs):**
  Rotates `StartPos + rand * VarStartPos` by entity basis/yaw, simulates
  `Collide 'Plane'` (`PlaneAxis`, `PlaneOffs`, `NumSparks`, `Sparks`), and
  renders `Sparks` as `Lines`/`Points` when the primary stage is
  `Lines`/`Points`.

---

## 3. Remaining Gaps

- `Collide 'World'` (`nCollision_mode == 1` in `UpdateParticleAndHandleCollision`
  `0x2002ccb0`) is not yet implemented in `ParticleSprayInstance`.
- Multi-layer `liquids_bump.ses` shaders using `TexType = Bump`,
  `Map = $AutoProc`, and `TexType = Environment` with `TexColorOp = Modulate2x`
  / `Modulate4x` are not yet parsed by `wall_effect_spec` (shipped maps
  reference `liquids_basic.ses` names directly).
