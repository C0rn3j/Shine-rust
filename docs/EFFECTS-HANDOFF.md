# Visual & Map Effects Status

Current implementation status of visual, effector, and entity-driven effects in `ShineNative` (`shine-rust/src/`), backed by reverse engineering in `ShineEng.dll` and `RendOGL.dll`.

For newly discovered follow-up gaps and remaining edge cases, see [EFFECTS-REMAINING-HANDOFF.md](EFFECTS-REMAINING-HANDOFF.md).

## 1. Fire & Heat Wall / Sprite Effectors (`Vicont/Fire.ses`)

- **Implemented** via `wall_effect_spec` (`src/renderer/formats/resource.rs`) and `LoadedSurface::tc_mods` / `tint` (`src/frontend/map_view.rs`):
  - `FireN01`, `FireN02`, `FireN03`, `FireN08`, `FireN09`, `FireBlue`, and `HotMetalN01` in `NMG/HTT/Data/Effectors/Vicont/Fire.ses` are now parsed and rendered (alongside `FireN04..N07` via `additive_wall_sequence`).
  - `FireN03` (`AlphaGen 'VertDecay' (1 0.78 10)`, `RgbGen 'Fixed' (1 0.5 0.07)`, `Scroll ( VScroll = 4 )`) applies batch `max_z` vertical alpha decay (`GenerateVertDecayAlpha` `0x200430e0`), fixed RGB tint, and UV scroll.
  - `BurnSpriteN01` (`ClientEffect 'AnimPolyBlend'`, `Orients (2 3)`, `Flame/Flame#1_8`) is parsed by `parse_poly_blend_spec` and spawned on `light_torch` entities.

## 2. `TexCoordMod`, `RgbGen`, and `AlphaGen` Modifiers

- **Implemented** in `src/renderer/formats/resource.rs` (`TexCoordMod`, `parse_texcoord_mods`, `apply_texcoord_mods`) and `src/frontend/map_view.rs` (`draw_surface_animated_base`, `VertDecay` render loop):
  - Matches `RendOGL.dll` `ParseEffectorTextureCoordinateModifiers` (`0x2003c4b0`) and `GenerateAndModifyLayerTexcoords` (`0x2004a040`):
    - `Transform` (`TransformVertexTexcoords` `0x20044250`)
    - `Turbulence` (`ApplyPositionWaveToTexcoords` `0x20043ec0`, 1024-entry sin LUT `g_aWave_sin_table` `0x204b5944`)
    - `Scroll` (`ScrollVertexTexcoords` `0x20043fe0`)
    - `ConstScroll` (`OffsetVertexTexcoords` `0x20044090`)
    - `Scale` (`ScaleVertexTexcoords` `0x20043f90`)
    - `Stretch` (`StretchVertexTexcoords` `0x200441d0`, via `EvaluateEffectorWaveformAtGlobalTime` `0x20041e30`)
    - `Rotate` (`RotateVertexTexcoords` `0x200440f0`, around `(0.5, 0.5)` using `1024.0 / 360.0`)
  - `RgbGen 'Fixed'` (`GenerateShaderStageVertexColors` `0x2004a2d0` mode `0xb`) and `AlphaGen 'Fixed'` / `AlphaGen 'VertDecay'` (`mode 0xe`) are supported in `wall_effect_spec`.

## 3. `ClientEffect` Types (`PolyBlend`, `AnimPolyBlend`, `Tree`)

- **`PolyBlend` & `AnimPolyBlend`**:
  - **Implemented** via `OrientBasis`, `parse_orient_table` (`ORIENTS.ses`), `PolyBlendSpec`, `parse_poly_blend_spec` in `src/renderer/formats/resource.rs`, and `PolyBlendInstance` / `draw_poly_blend_instance` in `src/frontend/map_view.rs`.
  - Matches `RendOGL.dll` `CreateClientEffectRenderElement` (`0x2003fe70`), `PrepareBlendedPolygonRenderElement` (`0x20030380`), `PrepareAnimatedBlendedPolygonRenderElement` (`0x20030670`), `ComputeSpritePositionAndColor` (`0x2002f6d0`), `EmitSpriteQuadVertices` (`0x2002f950`), `UpdateTextureLayerAnimatedFrame` (`0x200407c0`, `frame_offset = orient_idx * 2`), and `g_aEffector_orient_bases` (`0x2049df08`).
  - Supports `Scale` / `ScalX` / `ScalY` (including negative distance-scaled sizes `dist * (-scale) * 0.1`), `Orients`, `Sequence` (looping & non-looping), `Blend`, `NoDepthTest`, `RgbStyle 'Decay'`, and `AlphaStyle 'Decay'`.
- **`Tree`**:
  - **Implemented** via `TreeSpec` / `parse_tree_spec` (`src/renderer/formats/resource.rs`) and `TreeMesh` / `build_procedural_tree` (`src/frontend/map_view.rs`) for `client_effect` / `map_effect` entities referencing `ClientEffect 'Tree'` (`Landa/Tree.ses`, `Vicont/Nature.ses`).

## 4. Map Entity Visuals (`src/frontend/map_view.rs`)

- **`light_torch`** (`ShineEng.dll` `RegisterEntityClass_light_torch` `0x10110e20`, `SpawnDecorTorch` `0x10110f50`):
  - **Implemented**: loads `models/decor/torch.smd`, snaps/rotates to the nearest wall via `OrientDecorTorchToWall` (`0x10110ff0`) 8-direction solid trace when `spawnflags & 0x1000 == 0`, and spawns `BurnSpriteN01` flame sprites.
- **`planet`** (`ShineEng.dll` `SpawnEffectorEntity` `0x1011e220`):
  - **Implemented**: parsed into `LoadedMap::sky_planets` and rendered in the sky pass (`draw_sky_preview` + `draw_poly_blend_instance`).
- **`map_effect`** (`ShineEng.dll` `SpawnMapEffectEntity` `0x1011e100`):
  - **Implemented**: handles `Flare` (`parse_map_effect_flares`), `ParticleSpray` (`parse_client_effect_sprays`), `PolyBlend` / `AnimPolyBlend`, and `Tree`.

## 5. `ParticleSpray` Multi-Segment Trail Modes (`RenderParticleSpray` `0x2002dd70`)

- **Implemented** in `src/frontend/map_view.rs`:
  - `ParticleSprayMode::Polygons` and `ParticleSprayMode::Beam` are now parsed and rendered as multi-segment billboarded trails spaced by `segm_offs * size` (clamped to `[1, segms_max]`), while `ParticleSprayMode::PolySegs` emits a single quad at `particle.position`.

## Verification

- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: 520 passed (includes `wall_effect_spec_parses_fire_ses_and_texcoord_mods` and `parse_poly_blend_and_anim_poly_blend_from_shipped_ses`).
- `cargo test --test native_launch`: passed.
- `cargo build --release --bin ShineNative`: succeeded.
