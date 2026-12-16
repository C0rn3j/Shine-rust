# Remaining Visual & Map Effects Handoff

Follow-up gaps and partial behaviors discovered during Ghidra reverse engineering (`ShineEng.dll` / `RendOGL.dll`) and `ShineNative` implementation that are not yet implemented.

## 1. `SunFlares` Lens-Flare Chains (`Vicont/Planet.ses`, `BlendPolys.ses`)

- `SkyDay/Flare10` (`BlendPolys.ses`) defines `CurFlare = SunFlare01`, referencing `SunFlares 'SunFlare01'` / `'SunFlare02'` in `Vicont/Planet.ses` (`Flare ( Name = LENS/SFlare* Location = ... Scale = ... Color = ... )`).
- Currently `SkyDay/Flare10` renders its base `PolyBlend` sprite, but the multi-element screen-space lens-flare chain (`Location` along the sun-to-center axis) is not parsed or rendered.

## 2. `planet` `spawnflags & 1` Sun-Direction Positioning

- In `ShineEng.dll` `SpawnEffectorEntity` (`0x1011e220`), `planet` sets `nRender_fx |= 0x40` when `spawnflags & 1 != 0` and `0x80` otherwise.
- In `RendOGL.dll` `ComputeSpritePositionAndColor` (`0x2002f6d0`):
  - `0x40` positions the sprite at `g_aGlobal_sun_dir * 2000.0 + g_OGLViewState.aOrigin`.
  - `0x80` positions the sprite at `aLocal_view_origin + entity_origin + (0, 0, 2000.0)`.
- `SkyPreview` (`src/frontend/map_view.rs`) does not yet parse `SunDir` from `Sky` effectors, so `planet` with `spawnflags & 1` currently falls back to the `0x80` relative offset.

## 3. `PolyBlend` `Type = Beam` Ribbon Mode

- `parse_poly_blend_spec` (`src/renderer/formats/resource.rs`) parses `Type = Beam` into `PolyBlendSpec::is_beam`.
- In `RendOGL.dll` `EmitSpriteQuadVertices` (`0x2002f950`), `nSprite_type == 1` (`Beam`) builds a 4-vertex ribbon stretched between `entity + 0x4..0xc` (start) and `entity + 0x160..0x168` (end) using `cross(dir, view_up)` for width.
- `draw_poly_blend_instance` (`src/frontend/map_view.rs`) currently draws a single quad at `origin` rather than a two-endpoint beam ribbon.

## 4. `TexGen` `SphereMap` / `SphereMapEnvironment` & `AlphaGen 'TimeDecay'` / `RgbGen 'Wave'` on Wall Layers

- `GenerateAndModifyLayerTexcoords` (`0x2004a040`) supports `TexGen` `SphereMap` (`4`, `ComputeSphereMapEntityAxisTexcoords` `0x20043de0`) and `SphereMapEnvironment` (`5`), whereas `ShineNative` only handles `Environment` (`3`) on specific matched scripts (`environment_wall_script`, `lighting_n10_layers`).
- `wall_effect_spec` (`src/renderer/formats/resource.rs`) supports `RgbGen 'Fixed'`, `AlphaGen 'Fixed'`, and `AlphaGen 'VertDecay'`, but not `AlphaGen 'TimeDecay'` (`0x2003db4c`, mode `0xf`) or `RgbGen 'Wave'` / `AlphaGen 'Wave'` (`0x200431e0` / `0x20043280`) on arbitrary wall layers.

## 5. `light_torch` Looping Sound & `BlendAnims.ses` Impact Spawning

- `SpawnDecorTorch` (`ShineEng.dll` `0x10110f50`) loops `Ambient/torch.wav` (`ServerBroadcastSoundMessage(..., 0x81, ...)`). `ShineNative` renders `decor/torch.smd` and `BurnSpriteN01`, but does not yet emit the looping 3D `Ambient/torch.wav` sound.
- `BlendAnims.ses` (`smokeRed*`, `smokeGrey*`, `smokeGreen*`, `PlasmaExp0..3`, `Explode0..6`) are now parsed by `parse_poly_blend_spec`, but are not yet dynamically spawned on projectile/explosion impacts in `map_view.rs`.

## 6. Exact `Tree` (`OGLProceduralBranch`) Mesh Parity

- `build_procedural_tree` (`src/frontend/map_view.rs`) generates a deterministic branched cylinder + crossed-leaf approximation from `Landa/Tree.ses` parameters, rather than a 1:1 port of `RendOGL.dll` `BuildProceduralBranchMeshRoot` (`0x20020c00`) / `BuildProceduralBranchMeshRecursive` (`0x20020db0`).
