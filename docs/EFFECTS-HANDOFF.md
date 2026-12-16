# Visual & Map Effects Handoff

Audit of remaining visual, effector, and entity-driven effects in `NMG/HTT/Data/Effectors/` and `ShineEng.dll` / `RendOGL.dll` that are not yet implemented (or only partially handled) in `ShineNative` (`shine-rust/src/`).

## 1. Fire & Heat Wall / Sprite Effectors (`Vicont/Fire.ses`)

`FireN04`, `FireN05`, `FireN06`, and `FireN07` are now handled by `additive_wall_sequence` in `src/renderer/formats/resource.rs`. The remaining effectors in `NMG/HTT/Data/Effectors/Vicont/Fire.ses` are not yet matched:

- **`FireN01`**: `Params ( NoSpots Material = HotLava )`, `Layer '0' ( Map = T22/FIRE02R0 Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' RgbGen 'Fixed' (1 0.2 0.2 1) TexCoordMod ( Scroll ( VScroll = 4 ) ) )`.
- **`FireN02`**: `Params ( NoSpots Material = HotLava )`, `Layer '0' ( Map = T22/FIRE02R0 TexCoordMod ( Scroll ( VScroll = 4 ) ) )`.
- **`FireN03`**: `Params ( NoSpots Material = HotLava Cull = Front )`, `Layer '0' ( Map = T22/FIRE02R0 Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' RgbGen 'Fixed' (1 0.5 0.07) AlphaGen 'VertDecay' (1 0.78 10) TexCoordMod ( Scroll ( VScroll = 4 ) ) )`.
- **`FireN08`**: `Sequence ( Maps = FIRE/G_FIRE4_##01_10 Time = 0.01 Loop ) Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' RgbGen 'Fixed' (0.64 0.32 0.07 1)`.
- **`FireN09`**: `Sequence ( Maps = FIRE/FIRE1_#1_5 Time = 0.1 Loop ) Blend 'ONE ONE' RgbGen 'Fixed' (0.81 0.15 0.10 1)`.
- **`FireBlue`**: `Sequence ( Maps = FIRE/G_FIRE4_##01_10 Time = 0.05 Loop ) Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' RgbGen 'Fixed' (0.21 0.16 1 1)`.
- **`HotMetalN01`**: `Map = T10/WATR01C4`, `RgbGen 'Fixed' (1 0.2 0.2 1)`, `TexCoordMod ( Scale ( UScale = 0.2 VScale = 0.2 ) Turbulence ( ... ) )`.
- **`BurnSpriteN01`**: `ClientEffect 'AnimPolyBlend' ( ScalX = 8 ScalY = 16 Orients (2 3) )` with `Sequence ( Maps = Flame/Flame#1_8 Time = 0.1 Loop ) Blend 'ONE ONE'`.

## 2. `ClientEffect` Types Not Yet Rendered on Maps / Entities

- **`AnimPolyBlend`** (`NMG/HTT/Data/Effectors/BlendAnims.ses`, `Vicont/Fire.ses`, `basic/weapon_actions.ses`):
  - Used for animated billboard sprites (`BurnSpriteN01`, `smokeRed*`, `smokeGrey*`, `smokeGreen*`, `PlasmaExp0..3`, `Explode0..6`).
  - `map_view.rs` only handles `ParticleSpray` for `client_effect` entities and `Teleporter`; `AnimPolyBlend` is not spawned or rendered.
- **`PolyBlend`** (`NMG/HTT/Data/Effectors/Vicont/Planet.ses`, `BlendPolys.ses`, `Landa/MyFlare.ses`, `Vicont/Lamp.ses`, `EQU.ses`, `basic/weapon_actions.ses`):
  - `parse_map_effect_flares` in `map_view.rs` handles `map_effect` entities whose effector defines a `Flare ( ... )` block (such as `LampFlareN90`), but `planet` entities (`PlanetN01..N11`, `SunN01..N04`, `SunN100`, `SunFlares`, `MoonN01..N02`, `GalaxyN01` in `Vicont/Planet.ses`) and `client_effect` entities using `ClientEffect 'PolyBlend'` are not rendered in the sky/world pass.
- **`Tree`** (`NMG/HTT/Data/Effectors/Landa/Tree.ses`, `Vicont/Nature.ses`):
  - `Tree`, `Tree1..3`, `TreeN01..N06` procedural/foliage client effects are not implemented.

## 3. Map Entity Visuals Missing in `src/frontend/map_view.rs`

- **`light_torch`** (`ShineEng.dll`: `RegisterEntityClass_light_torch` `0x10110e20`, `CS_Torch_Object`, `decor/torch.smd`, `Ambient/torch.wav`):
  - Not parsed in `map_view.rs` (neither the `decor/torch.smd` model nor its attached flame/sound).
- **`planet`** (`af.slv` and other sky maps):
  - `planet` entities exist in `SObjects` (e.g., 1 in `af.slv`), not yet parsed or drawn in the sky pass.
- **`map_effect` non-flare effects**:
  - `parse_map_effect_flares` currently handles `map_effect` entities with a `Flare ( ... )` block (`LampFlareN90`). Any `map_effect` referencing `ParticleSpray` / `AnimPolyBlend` / `PolyBlend` without a `Flare` block is skipped.

## 4. `TexCoordMod` / `TexGen` / Surface Modifiers Beyond Current Support

- `TexCoordMod` `Scroll` (`ScrollVertexTexcoords` `0x20043fe0`) is currently wired for `Landa/wreck.ses` (`SurfaceOverlay::scroll`) and `WallScriptTexture`; `ConstScroll`, `Stretch`, and `Transform` modifiers (`ParseEffectorTextureCoordinateModifiers` `0x2003c4b0` in `RendOGL.dll`) are not generalized across arbitrary `Layer` scripts.
- `RenderParticleSpray` (`0x2002dd70`) multi-segment trail mode (`OGL_PARTICLE_POLYGONS` / `OGL_PARTICLE_BEAM` vs `OGL_PARTICLE_POLYSEGS`) and `BlendAnims.ses` explosion/smoke sequences are not yet unified for weapon/explosion impacts.
