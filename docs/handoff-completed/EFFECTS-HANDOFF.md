# Visual & Map Effects Status

Current implementation status of visual, effector, and entity-driven effects in `ShineNative` (`shine-rust/src/`), backed by reverse engineering in `ShineEng.dll` and `RendOGL.dll`.

For connected unimplemented or non-OG-accurate follow-up items, see [../EFFECTS-CONNECTED-GAPS-HANDOFF.md](../EFFECTS-CONNECTED-GAPS-HANDOFF.md).

## 1. Fire & Heat Wall / Sprite Effectors (`Vicont/Fire.ses`)

- **Implemented** via `wall_effect_spec` (`src/renderer/formats/resource.rs`) and `LoadedSurface::tc_mods` / `tint` (`src/frontend/map_view.rs`):
  - `FireN01`, `FireN02`, `FireN03`, `FireN08`, `FireN09`, `FireBlue`, and `HotMetalN01` in `NMG/HTT/Data/Effectors/Vicont/Fire.ses` are parsed and rendered (alongside `FireN04..N07` via `additive_wall_sequence`).
  - `FireN03` (`AlphaGen 'VertDecay' (1 0.78 10)`, `RgbGen 'Fixed' (1 0.5 0.07)`, `Scroll ( VScroll = 4 )`) applies batch `max_z` vertical alpha decay (`GenerateVertDecayAlpha` `0x200430e0`), fixed RGB tint, and UV scroll.
  - `BurnSpriteN01` (`ClientEffect 'AnimPolyBlend'`, `Orients (2 3)`, `Flame/Flame#1_8`) is parsed by `parse_poly_blend_spec` and spawned on `light_torch` entities.

## 2. `TexCoordMod`, `TexGen`, `RgbGen`, and `AlphaGen` Modifiers

- **Implemented** in `src/renderer/formats/resource.rs` and `src/frontend/map_view.rs` (`draw_surface_animated_base`, `VertDecay` render loop):
  - `TexCoordMod` (`ParseEffectorTextureCoordinateModifiers` `0x2003c4b0`, `GenerateAndModifyLayerTexcoords` `0x2004a040`): `Transform`, `Turbulence`, `Scroll`, `ConstScroll`, `Scale`, `Stretch`, `Rotate`.
  - `TexGen` (`TexGenMode`): `Base`, `Environment` (`ComputeEnvironmentMapTexcoords` `0x20043bc0`), `SphereMap` (`ComputeSphereMapModelviewTexcoords` `0x20043d00`), and `SphereMapEnvironment` (`ComputeSphereMapEntityAxisTexcoords` `0x20043de0`, including `RotatingBrush::rotate_vector` on rotating brushes).
  - `RgbGen` / `AlphaGen` (`GenerateShaderStageVertexColors` `0x2004a2d0` / `ShaderColorMode`): `Identity`, `Fixed`, `Vertex`, `OneMinusVertex`, `Entity`, `OneMinusEntity`, `LightingDiffuse`, `VertDecay` (`0x200430e0`), `Wave` (`ShaderWave` / `EvaluateEffectorWaveformAtGlobalTime` `0x20041e30`), and `TimeDecay` (parsed as a no-op, matching `RendOGL.dll` `0x20004950`).

## 3. `ClientEffect` Types (`PolyBlend`, `AnimPolyBlend`, `Tree`) & `SunFlares`

- **`PolyBlend` & `AnimPolyBlend`**:
  - **Implemented** via `OrientBasis`, `parse_orient_table` (`ORIENTS.ses`), `PolyBlendSpec`, `parse_poly_blend_spec` (`src/renderer/formats/resource.rs`), and `PolyBlendInstance` / `draw_poly_blend_instance` (`src/frontend/map_view.rs`).
  - Supports `Scale` / `ScalX` / `ScalY` (including negative distance-scaled sizes), `Orients`, `Sequence` (looping & non-looping), `Blend`, `NoDepthTest`, `RgbStyle 'Decay'`, `AlphaStyle 'Decay'`, `CurFlare`, and `Type = Beam` two-endpoint ribbon rendering (`EmitSpriteQuadVertices` `0x2002f950` `nSprite_type == 1`).
- **`SunFlares` (`Vicont/Planet.ses`, `BlendPolys.ses`)**:
  - **Implemented** via `SunFlareEntry`, `SunFlareSpec`, `parse_named_or_numeric_color`, `parse_sun_flares` (`src/renderer/formats/resource.rs`), and `SunFlareRenderEntry` / `MapView::sun_flare` (`src/frontend/map_view.rs`).
  - Matches `RenderGlobalSunFlareElements` (`0x20071d40`): traces `cam_pos` to `cam_pos + sun_dir * 2000.0` via `trace_world_brush_texture_info` (`fraction >= 0.99` or `sky_texture_infos` hit), checks `dot(sun_dir, forward) > 0.2`, and draws screen-axis flare quads at distance `5.0` with `GL_ONE, GL_ONE`.
- **`Tree` (`OGLProceduralBranch`)**:
  - **Implemented** via `TreeSpec` / `parse_tree_spec` (`src/renderer/formats/resource.rs`) and `TreeMesh` / `build_procedural_tree` (`src/frontend/map_view.rs`), ported from `BuildProceduralBranchMeshRoot` (`0x20020c00`), `BuildProceduralBranchMeshRecursive` (`0x20020db0`), and `AppendProceduralBranchTipGeometry` (`0x200221c0`).

## 4. Map Entity Visuals & Impact Effects (`src/frontend/map_view.rs`)

- **`light_torch`** (`SpawnDecorTorch` `0x10110f50`, `OrientDecorTorchToWall` `0x10110ff0`):
  - **Implemented**: loads `models/decor/torch.smd`, orients to the nearest wall via 8-direction solid trace when `spawnflags & 0x1000 == 0`, spawns `BurnSpriteN01` flame sprites, and registers a looping `TargetSpeaker` for `ambient/torch.wav`.
- **`planet`** (`SpawnEffectorEntity` `0x1011e220`, `OccludeAndQueueSceneObjects` `0x20047ca0`):
  - **Implemented**: `spawnflags & 1` sets `MapView::sun_dir = normalize([origin.x, origin.y, 2000.0])` (default `[0.441835, 0.56807, 0.694313]`) and positions the `planet` sprite at `cam_pos + sun_dir * 2000.0`.
- **`map_effect`** (`SpawnMapEffectEntity` `0x1011e100`):
  - **Implemented**: handles `Flare`, `ParticleSpray`, `PolyBlend` / `AnimPolyBlend`, and `Tree`.
- **`BlendAnims.ses` & Weapon `Beam` Spawning**:
  - **Implemented**: `ImpactAnimSet` loads `Explode0..6`, `PlasmaExp0..3`, `smokeGrey0..2`, `polyBloodExplode1..5`, `polyBeamBlaster0`, and `polyBeamMgun0`, rendering deterministic impact/blood variants and `MachineGun`/`Elektra` `Type = Beam` ribbons in Pass 5.

## 5. `ParticleSpray` Multi-Segment Trail Modes (`RenderParticleSpray` `0x2002dd70`)

- **Implemented** in `src/frontend/map_view.rs`:
  - `ParticleSprayMode::Polygons` and `ParticleSprayMode::Beam` render multi-segment billboarded trails spaced by `segm_offs * size` (clamped to `[1, segms_max]`).

## Verification

- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `521 passed; 0 failed`.
- `cargo test --test native_launch`: passed.
- `cargo build --release --bin ShineNative`: succeeded.
