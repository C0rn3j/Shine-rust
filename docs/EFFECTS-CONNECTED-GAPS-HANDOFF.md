# Connected Effects & Visual Parity Gaps Handoff

Connected visual, effector, and audio-visual features in `ShineNative` (`shine-rust/src/`) that are still unimplemented or use simplified approximations rather than original `ShineEng.dll` / `RendOGL.dll` behavior.

## 1. Projectile Models, Weapon Beams & Blood/Explosion Variants

- **Projectiles**: `MapView::render` Pass 5 (`src/frontend/map_view.rs`) still draws active projectiles (`Rocket`, `Grenade`, `HyperBlaster`, `Sonic`) as untextured `draw_glow_box` cubes instead of their shipped `.smd` models (`models/weapons/...`) or `PolyBlend` sprites.
- **Weapon Beams (`PolyBlend` `Type = Beam`)**: `draw_poly_blend_instance` now supports two-endpoint `Type = Beam` ribbons (`end_origin`), but hitscan/beam weapons (`Elektra`, `Sonic`, `HyperBlaster`) do not yet spawn `BeamSonic` / `BeamBlaster` / `BeamMgun` (`polyBeamSonic0.ses`, `polyBeamBlaster0.ses`, `polyBeamMgun0.ses`) ribbons on fire.
- **Impact & Blood Variety**: `ImpactAnimSet` only uses `Explode0`, `PlasmaExp0`, and `smokeGrey0` alongside `draw_glow_box`; `Explode1..6`, `PlasmaExp1..3`, `smokeRed*`, `smokeGreen*`, and `polyBloodExplode1..5.ses` / `polyOilExplode1..5.ses` (`BloodExplode` / `SupersonicExplode`) are not yet randomized/wired, and blood impacts still use `blood_preview_particles` cubes.

## 2. `SunFlares` Sky-Surface Visibility Check

- `RendOGL.dll` `RenderGlobalSunFlareElements` (`0x20071d40`) draws the flare chain when the trace from `cam_pos` to `cam_pos + sun_dir * 2000.0` either misses (`fraction >= 0.99`) **or hits a sky surface** (`surface_flags & 4 != 0`).
- `CollisionData::trace_world_brushes` / `BrushTrace` (`src/renderer/formats/slv.rs`) does not currently return `surface_flags`, so `MapView::render` only checks `tr.fraction >= 0.99`. On maps with sky brushes closer than 2000 units along `sun_dir`, the lens flare will be incorrectly occluded.

## 3. Multi-Layer & Entity-Driven Wall Shaders (`wall_effect_spec`)

- **Single Draw Layer Limit**: `wall_effect_spec` (`src/renderer/formats/resource.rs`) rejects effectors with more than one non-`$lightmap` `Layer` (`if saw_draw_layer { return None; }`), so multi-layer shaders outside `lighting_n10_layers` / `tesla*` cannot render all layers.
- **`RgbGen` / `AlphaGen` Missing Modes**: `GenerateShaderStageVertexColors` (`0x2004a2d0`) supports `Entity` (`4`), `OneMinusEntity` (`5`), `Vertex` (`2`), `OneMinusVertex` (`3`), and `LightingDiffuse` (`7`/`8`); `wall_effect_spec` currently only handles `Identity`, `Fixed`, `VertDecay`, `Wave`, and `TimeDecay`.
- **`SphereMapEnvironment` on Rotating/Moving Brushes**: `ComputeSphereMapEntityAxisTexcoords` (`0x20043de0`) uses the entity's `aRender_axis`, whereas `MapView` uses identity `(nx + 1) * 0.5, (ny + 1) * 0.5` and does not rotate normals by `RotatingBrush` orientation.
- **General `DeformVertexes`**: `WaveDeformSpec` is only parsed on `LightingN11`, not in `wall_effect_spec` for arbitrary wall shaders.

## 4. `Tree` (`OGLProceduralBranch`) Lighting & `character` Parameter

- `build_procedural_tree` (`src/frontend/map_view.rs`) now ports `BuildProceduralBranchMeshRoot` / `Recursive` / `TipGeometry`, but:
  - `TreeSpec::character` (`nDetail_subdivisions` in `OGLProceduralBranch`) is not yet used to vary branch/leaf detail.
  - `TreeMesh` is rendered unlit (`glColor4f(1,1,1,1)` / fullbright) rather than sampling world + dynamic lighting at the tree's origin (`SampleWorldAndDynamicLightingAtPoint` `0x20049870`).

## 5. Sky Lightning Audio (`Sky.ses`)

- `SkyLightningRuntime` (`src/frontend/map_view.rs`) brightens clouds and draws the additive bolt quad during flashes, but does not trigger thunder audio (`ambient/dsthund1..3.wav`) synchronized with flash events.

## 6. Dynamic Mover-Attached `ClientEffect`s & `light_torch` Sound Attenuation

- `client_effect` / `map_effect` instances (`poly_blends`, `particle_sprays`, `map_effect_flares`, `trees`) are spawned statically at load time and do not follow `mover` / `rotator` targets or trigger toggles.
- `light_torch` looping `ambient/torch.wav` uses fixed `TargetSpeaker` defaults (`volume: 0.5, attenuation: 1.0`) without BSP PVS occlusion (`ServerBroadcastSoundMessage` `0x1004a2d0`).
