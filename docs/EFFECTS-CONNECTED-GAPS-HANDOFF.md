# Connected Effects & Visual Parity Gaps Handoff

Connected visual, effector, and audio-visual features in `ShineNative` (`shine-rust/src/`) that are still unimplemented or use simplified approximations rather than original `ShineEng.dll` / `RendOGL.dll` behavior.

## 1. Projectile Models, `Sonic` Beam & `smokeRed`/`smokeGreen` Variants

- **Projectiles**: `MapView::render` Pass 5 (`src/frontend/map_view.rs`) still draws active projectiles (`Rocket`, `Grenade`, `HyperBlaster`, `Sonic`) as untextured `draw_glow_box` cubes instead of their shipped `.smd` models (`models/weapons/...`) or `PolyBlend` sprites.
- **Weapon Beams (`PolyBlend` `Type = Beam`)**: `MachineGun` (`widx == 1`) and `Elektra` (`widx == 7`) now spawn `polyBeamMgun0` / `polyBeamBlaster0` ribbons on fire, whereas `Sonic` (`polyBeamSonic0.ses`) projectile/beam visuals are not yet wired.
- **Smoke Variants**: `ImpactAnimSet` now randomizes `Explode0..6`, `PlasmaExp0..3`, `smokeGrey0..2`, and `polyBloodExplode1..5`, whereas `smokeRed*`, `smokeGreen*`, and `polyOilExplode1..5.ses` (`SupersonicExplode`) are not yet wired.

## 2. Multi-Layer & `DeformVertexes` Wall Shaders (`wall_effect_spec`)

- **Single Draw Layer Limit**: `wall_effect_spec` (`src/renderer/formats/resource.rs`) rejects effectors with more than one non-`$lightmap` `Layer` (`if saw_draw_layer { return None; }`), so multi-layer shaders outside `lighting_n10_layers` / `tesla*` cannot render all layers.
- **General `DeformVertexes`**: `WaveDeformSpec` is only parsed on `LightingN11`, not in `wall_effect_spec` for arbitrary wall shaders.

## 3. `Tree` (`OGLProceduralBranch`) Lighting & `character` Parameter

- `build_procedural_tree` (`src/frontend/map_view.rs`) now ports `BuildProceduralBranchMeshRoot` / `Recursive` / `TipGeometry`, but:
  - `TreeSpec::character` (`nDetail_subdivisions` in `OGLProceduralBranch`) is not yet used to vary branch/leaf detail.
  - `TreeMesh` is rendered unlit (`glColor4f(1,1,1,1)` / fullbright) rather than sampling world + dynamic lighting at the tree's origin (`SampleWorldAndDynamicLightingAtPoint` `0x20049870`).

## 4. Sky Lightning Audio (`Sky.ses`)

- `SkyLightningRuntime` (`src/frontend/map_view.rs`) brightens clouds and draws the additive bolt quad during flashes, but does not trigger thunder audio (`ambient/dsthund1..3.wav`) synchronized with flash events.

## 5. Dynamic Mover-Attached `ClientEffect`s & `light_torch` Sound Attenuation

- `client_effect` / `map_effect` instances (`poly_blends`, `particle_sprays`, `map_effect_flares`, `trees`) are spawned statically at load time and do not follow `mover` / `rotator` targets or trigger toggles.
- `light_torch` looping `ambient/torch.wav` uses fixed `TargetSpeaker` defaults (`volume: 0.5, attenuation: 1.0`) without BSP PVS occlusion (`ServerBroadcastSoundMessage` `0x1004a2d0`).
