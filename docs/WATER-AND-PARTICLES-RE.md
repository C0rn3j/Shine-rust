# Water Procedures, WaterPhong, and Particle Spray Reverse Engineering

Static findings from `Bin/RendOGL.dll` (SHA-256
`24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`) and current
`ShineNative` implementation for procedural water, Phong bump-water,
`TexCoordMod` turbulence, and `OGLParticleSpray` plane collisions.

---

## 1. Original `RendOGL.dll` Findings

`UpdateAndApplyTextureProcedure` (`0x200032f0`) installs the current layer and
procedure, then replaces the source texture. Sparks skip the time update when
the timestamp is unchanged and a different non-null previous source was bound.
Otherwise `UpdateTextureProcedureTime` (`0x200034a0`) clears flag `4` for a
repeat timestamp and unchanged source, or clamps negative elapsed time to zero
and dispatches the schedule. The input time is a double; the stored time is a float.

The glass table at `0x2008f52c` selects `InitializeGlassProcedureBuffers`
(`0x2000bff0`) at slot `+0x2c`. It discards the glass texture for dimensions
below 8 or a mismatched size, then allocates and clears the output pixels.
`AdvanceGlassPanning` (`0x2000b120`) adds `1200 * dt` to elapsed time. The
horizontal and vertical speeds are **unsigned** bytes biased by `+128`, scaled
by `2 * dt` and subtracted from X or added to Y. The circular mode uses
`(frequency + 1) * elapsed * 0.0012` for both axes; gestation uses `0.0011`
for Y. Single-axis waves halve the amplitude before integer truncation.
`UpdateGlassPanningAndWarp` (`0x2000b040`) skips the warp until a truncated
coordinate changes or `force_update` is set.

The sparks table at `0x2008f6b8` uses `InitSparkLimitsAndHeatLookup`
(`0x20007d30`) in the same slot. Heat changes rebuild the 1,024 entries from
`clamp(i / 4.0 + 1 - (255 - heat) / 16.0, 0, 255)`. On shrink, the backward
scan copies records with type ≥31 **into** the decremented active tail.
`AppendSparksAlongLine` (`0x20006d70`) omits the endpoint. Its shallow branch
subtracts twice the initial error from the straight step for the diagonal
increment; the steep branch subtracts twice the major-axis length.

`DrawRandomizedSparkLine` (`0x20007fb0`) uses the low bits of the two
displacement bytes as direction flags. After any endpoint reversal it
consumes `max(dx, dy) | 1` random words, keeping the low byte of each.
It draws `max(dx, dy)` pixels, so an even span consumes one extra sample
that contributes to the minor-axis correction. The heat accumulator
advances before each pixel write.

The DLL stores kernel parameters in its unprefixed `data` section. The
water dispatch at `0x20005990` supplies `pixel_data` as both the lookup key
and output buffer. Even and odd frames keep separate cached keys and output
pointers in the 48-byte block at `0x20580000`. The spark filter state at
`0x205809b0` precedes scratch rows at `0x205809d4`. The space before the
next aligned loop supports a 65,536-byte scratch array. Variant A
(`0x2008e8e0`) saves `width >> 2` DWORDs; B (`0x2008e780`) saves
`width >> 1`. The scratch capacity is inferred from placement.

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
  - `g_abSparkSinTable` / `g_abSparkCosTable`: `trunc(127.5 * sin/cos(i / 256.0 * TAU) + 127.45) as u8`.
  - `g_abProcedureRandomTable`: 512 bytes seeded with MSVCRT `rand()`
    (`seed = seed * 214013 + 2531011`).
  - `Phase` and `Speed` are parsed as 8.8 fixed-point `u16`; `X` and `Y` are
    halved (`v / 2` as `u8`); default `Depth` is `0`.
  - `AppendWaterDropAtPosition` (`0x20003cc0`) accepts at most 256 records.
    Speeds above 127 change Whirly from kind 6 to internal kind 19 and use
    `255 - speed` in the phase-step calculation. Right-button removal in
    `HandleWaterDropInput` (`0x20003b30`) replaces a drop within Manhattan
    distance 12 with the last record and advances past the replacement.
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
    Phong table from `s = (512 - idx) * (wave_amplitude / 255) / 196`,
    `θ = (π/2) * s / (1 + abs(s)) + π/2`, and `R = phong_size / 512`.
    It multiplies `bump_map_light` and `bump_map_angle` by `0.0123199711905`
    (approximately π/255, at `0x2008f6b0`) to obtain `L_ang` and `V_ang`,
    respectively. The code truncates the cosine term to
    an integer before adding the highlight. For `abs(2θ - L_ang - V_ang) < R`,
    it adds `(R - abs(2θ - L_ang - V_ang)) * (2 * phong_size) / R` and
    truncates again. The final byte is clamped to 0–255.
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

### 1.4 Shared Texture Handles & `gl_MipProcedures == 0`
- `LoadIndexedTextureFromArchive` (`0x2007ee90`) caches `OGLTextureInfo` by
  archive texture path alone, so a non-procedural material such as `ScrollN02`
  shares the exact same texture record and GL handle for `liquids/lava01` as
  procedural consumers (`LavaRed01`, `LavaGreen01`, `Green_Slime01`).
- When `gl_MipProcedures == 0`, `CreateOrUpdateTextureFromPixels`
  (`0x2007d6a0`) uploads only mip level 0 while leaving minification at
  `GL_LINEAR_MIPMAP_NEAREST`, making the texture incomplete (solid fixed tint,
  e.g. `(255, 168, 12)` on `ScrollN02`) until a procedural face renders and
  `OGLRenderer::UpdateTextureRecordPixelsVirtual` (`0x20081360`) calls
  `glTexSubImage2D` and switches minification to `GL_LINEAR`.

### 1.5 Multi-Source Scheduling, RNG Streams & Bind Order
- `OGLTextureProcedure::UpdateAndApplyTextureProcedure` (`0x200032f0`) ->
  `UpdateTextureProcedureTime` (`0x200034a0`) ->
  `StepTextureProcedureOnSchedule` (`0x20003580`) ->
  `OGLWaterProcedure::StepAndWarpWaterProcedure` (`0x200058b0`):
  - If called again at the same clock with the **same** texture pointer
    (`texture == prev_texture`), it returns immediately.
  - If called at the same clock with a **different** source texture
    (`texture != prev_texture`), it calls `StepAndWarpWaterProcedure` with
    `skip_step = 1` (in-place rewarp using the previous source's
    `warped_indices`), advancing the wave simulation (`skip_step = 0`) only if
    `accumulated_time >= interval`.
- **Deterministic vs RNG-consuming drops:** `Water::Pacific01`
  (`HorizontalLine`), `Water::Pacific02` (`Whirly`), and `Water::lava01`
  (`PhaseSpot`, `ShallowSpot`) consume **zero** RNG draws. `Water::Pattern01`
  (`RandomMover`), `Water::LightRain01` / `HeavyRain01` / `ProForPool01`
  (`RainDrops`), and `Sparks::*` all share the single live `ProcedureRandom`
  stream.
- **Registration rank order:** `OGLBspModel::ResolveBspSurfaceMaterials`
  (`0x20012600`) groups faces by first encounter of each effector name,
  determining both `queue_faces` rank order and shared spark heat-field
  ownership (first visible source owns the heat field; subsequent sources
  recolor it without consuming RNG).

### 1.6 `OGLParticleSpray` (`FontainBlue90` in `Prayer`)
- `prayer.slv` places two `client_effect` `"fontainblue90"` entities
  (`angle = 270`, `origin = (-188, 538, -284)` and `(188, 538, -284)`) above
  `water01blue06` (`Water::HeavyRain01`) pools.
- `FontainBlue90` (`Effectors/basic/lines.ses`) defines
  `VarStartPos (0 12 0.5)`, `Particle ( Lines ... )`, and
  `Collide 'Plane' ( PlaneAxis (0 0 1) PlaneOffs (0 0 -64) NumSparks = 2 Sparks ( Polygons ... ) )`.
- `SpawnParticleFromPool` (`0x2002d4a0`) and `RenderParticleSpray`
  (`0x2002dd70`) operate in entity-local space rotated by `entity_yaw_deg`
  (`270°` rotates `VarStartPos` Y=`12` into world X=`±12` across the hole).
- `UpdateParticleAndHandleCollision` (`0x2002ccb0`) passes the pool selector
  as a third, unused argument to `AdvanceParticleMotion`. Only primary
  particles test collisions. For plane crossings (`prev_dist >= 0` and
  `curr_dist <= 0`), a nonzero difference gives the interpolation weight
  `(prev_dist - 0.1) / (prev_dist - curr_dist)`. The calculation starts at
  the **current** position and moves toward the previous one. The `True`
  collision mode traces with mask `0x119` and interpolates forward from the
  previous position when the fraction is below `0.99f`. Both paths save the
  local position, set life to zero and request `NumSparks` particles. The
  next update unlinks the dead particle and returns it to its pool.
- For `Beam`, motion skips the usual history shift. With a target entity,
  it writes `target_origin + 5*forward + 2*right - 4*up` to history slot
  zero using the frame angles. Movement stages and lifetime scaling still
  run afterward.
- `RenderParticleSpray` (`0x2002dd70`) dispatches on `primary_stage_prefix.mode`:
  when primary is `OGL_PARTICLE_POINTS` or `OGL_PARTICLE_LINES`, it calls
  `RenderParticlePointsOrLines` (`0x20076f50`), which draws **all** active
  particles (including `Sparks`) using the primary stage's `Lines`/`Points` mode
  and `Size`, ignoring `Sparks`'s `Polygons` token.
- The billboard path chooses each particle's own stage. `Polygons` draws
  one quad at the current position. Trails start at history slot `StackSize - 1`
  (the origin at `StackSize = 0`). When the length divided by `SegmOffs * size`
  exceeds one, the renderer uses the unrounded ratio to compute the
  step, then rounds the count and applies `SegmsMax`. Clamping the count
  can therefore shorten the trail. Each quad uses indices `3, 0, 2, 2, 0, 1`.
- The capacity checks at `0x2002e400` restart a batch even on an exact fit.
  The code reloads the vertex cursor after the restart and retains the color
  cursor in EDI. The negative-duration branch reads a local particle count
  initialized only when the active list was nonempty. These are static
  observations; the empty-list outcome depends on the previous stack contents.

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
  skips `$lightmap` layers (e.g. `PoolN01`), routes `LavaRed*`/`LavaGreen*`
  through `Water::lava01`, and links non-procedural `liquids/lava01` consumers
  (`ScrollN02`) via `link_shared_lava_sources`
  (`src/frontend/map_view/loader/demo_models.rs`, `loader/materials.rs`) with
  `LoadedSurface::shared_lava_source` and `LoadedMap::lava_source_updated`
  (`src/frontend/map_view/types/surface.rs`, `mod.rs`, `render/world.rs`).
- **[`src/frontend/map_view/render/procedures.rs`](../src/frontend/map_view/render/procedures.rs) & [`water_order.rs`](../src/frontend/map_view/water_order.rs):**
  Live procedural updates (`advance_live_procedures`) and relative render-key
  queue reconstruction for equal-key water face ordering.
- **[`src/frontend/map_view/particles/`](../src/frontend/map_view/particles/) & [`render.rs`](../src/frontend/map_view/render.rs):**
  Rotates `StartPos + rand * VarStartPos` by entity basis/yaw, simulates
  `Collide 'Plane'` (`PlaneAxis`, `PlaneOffs`, `NumSparks`, `Sparks`), and
  renders `Sparks` as `Lines`/`Points` when the primary stage is
  `Lines`/`Points`.

---

## 3. Verified Additions & Remaining Gaps

- **Resolved — `ScrollN02` `Sort = 6` vs `Sort = 8` bind order (`Animation14–16`, `Water01–05` → `0/0 · 0/0`):**
  `ScrollN02` (`Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'`) sits in
  `translucent_surfaces` rather than `opaque_surfaces`.
  `render/procedures.rs` (`bind_visible_procedures` / `bind_deferred_water` /
  `bind_water_procedures_filtered`) and `render/world.rs`
  (`render_translucent_surfaces`) run non-`lava01` water binds immediately
  before opaque `PoolN01` and mirror passes, deferring only `water::lava01`
  until after `shared_lava_source` surfaces draw.
- **Resolved — Persisted `WaterProcedure::last_tex_id` across passes (`Displays07` → `0/0 · 0/0`):**
  `WaterProcedure::bind_live_for_texture` and `rebind_source_for_texture`
  persist `last_tex_id` on the procedure (`0x200032f0` + `0x200034a0`) so
  binding the same texture handle at the same material timestamp across portal
  and main passes is a no-op (no extra `step_simulation()` or rewarp).
- **Resolved — Duplicate `(rank, texture_id)` water rebind (`Liquids07` → `0/0 · 0/0`):**
  `bind_water_procedures_filtered` preserves distinct `(rank, texture_id)`
  binds across interleaved sources, keeping the rank-117 rebind/rewarp shared
  between `Water02Green06` (rank 110) and `CapsulaWaterGreen01` (rank 117)
  while skipping same-texture/same-clock binds via `bind_live_for_texture`
  (`0x200032f0` + `0x200034a0`).
- **Resolved — Spray `Nomipmaps` texture-cache reuse (`Atmosphere02` → `0/0 · 0/0`):**
  `load_spray` (`src/frontend/map_view/loader/impact_anims.rs`) checks
  `!tex.cache.contains_key(&lower)` before applying `Nomipmaps` (`0x2007ee90`
  first-loader-wins cache): maps containing `BubbleN01` (`LENS/A0#3_5`) keep
  mipmapped `lens/a03` for `player_spawn`, while maps without it honor
  `Nomipmaps`.
- **Resolved — Equal-key water face queue (`Liquids01`, `Pools06–07`, `Water01–05` → `0/0 · 0/0`):**
  1. `src/renderer/formats/effector/ui.rs` adds `SORT_BANNER` (`6`) to numeric
     `Sort = N` values (`RendOGL` `0x2003ab10`, so `Sort = 7` for `BubbleN01` /
     `RainN01` / `SparkN02–03` becomes `13`, above `SORT_ADDITIVE = 9`).
  2. `water_order.rs` skips `SurfaceBlend::Sky` (`0x200483b0`), assigns
     `Additive`/`AdditiveAlpha` to `sort = 9`, queues `player_spawn`
     (`!spray.particles.is_empty()` for post-step `waves`) before snapshot
     objects, queues visible pickups (`Sort = 3`, per visible geometry bone
     via `pickup_bone_pose`), PVS/frustum-culled `client_effect` sprays
     (`0x2002caa0`), and enabled non-sky `poly_blends` (`PolyBlendSpec::sort_order`
     parsing `Params ( Sort = ... )` with `0x200371c0` defaults, PVS check, and
     100-unit sphere frustum cull for `is_anim` per `0x20030540`) before the
     view weapon.
  3. For `ParticleSprayMode::Beam`, `SpawnParticleFromPool` (`0x2002d4a0`)
     stores `entity.aOrigin` directly in `p->origin`, and
     `UpdateAndCullParticleSpray` (`0x2002caa0`) adds `entity.aOrigin` a second
     time when `(render_reference & 1) != 0`; `water_order.rs` applies
     `origin_scale = 2.0` to match.
  4. `render.rs` runs `step_particle_sprays` before the portal pass and
     `render_translucent_surfaces` so both mirror/portal reflections and
     `water_order.rs` observe current-frame spray bounds.
- **Resolved — Unified `SpawnParticleFromPool` x87 precision (`Particles07` → `0/0 · 0/0`):**
  `particles.rs::spawn_one` now uses `f64` radians/trig (`0x20002850`),
  `signed_wide` for sizes, and direct division by `life as f32` matching
  `SpawnParticleFromPool` (`0x2002d4a0`) across all emitters (not only
  `partExplGren*`, `SonicCloud`, and `player_spawn`).
- `Collide 'World'` (`nCollision_mode == 1` in `UpdateParticleAndHandleCollision`
  `0x2002ccb0`) is not yet implemented in `ParticleSprayInstance`.
- Multi-layer `liquids_bump.ses` shaders using `TexType = Bump`,
  `Map = $AutoProc`, and `TexType = Environment` with `TexColorOp = Modulate2x`
  / `Modulate4x` are not yet parsed by `wall_effect_spec` (shipped maps
  reference `liquids_basic.ses` names directly).
