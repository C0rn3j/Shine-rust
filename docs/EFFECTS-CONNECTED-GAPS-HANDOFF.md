# Connected Effects & Visual Parity Gaps Handoff (Completed)

All five connected visual, effector, and audio-visual items in `ShineNative` (`shine-rust/src/`) have been reverse-engineered in Ghidra and implemented at commit `902b190`.

## 1. Projectile Models, `Sonic` Beam & `polyOilExplode` Variants — Done
- `MapView::load` loads `models/level/grenade.smd` and `models/level/rocket.smd`; Pass 5 renders `Grenade` (`widx == 3`) and `Rocket` (`widx == 5`) with velocity orientation and `time_sec * 250.0` roll.
- `ImpactAnimSet` loads `HBFly` (`proj_blaster`), `SonicProjectile` (`proj_sonic`), `polyBeamSonic0` (`beam_sonic`), and `polyOilExplode1..5` (`oil`). `HyperBlaster` (`widx == 6`) and `Sonic` (`widx == 8`) render as `PolyBlend` sprites, and `Sonic` fire spawns `polyBeamSonic0` beams.
- `smokeRed0/6/8` and `smokeGreen0..3` were verified to exist only in `Effectors/BlendAnims.ses` with no hardcoded references in `ShineEng.dll` or `RendOGL.dll`.

## 2. Multi-Layer & `DeformVertexes` Wall Shaders (`wall_effect_spec`) — Done
- `wall_effect_spec` (`src/renderer/formats/resource.rs`) now parses `DeformVertexes` (`WaveDeformSpec`) and arbitrary multi-layer `Layer` blocks (`WallEffectLayer` in `extra_layers`).
- `LoadedSurface` (`src/frontend/map_view.rs`) renders `extra_wall_layers` in Pass 1a and Pass 3 with per-layer blend modes, `TexGen`, `TexCoordMod`, `Sequence` animation, color modes, and `wave_deform`.

## 3. `Tree` (`OGLProceduralBranch`) Lighting & `character` Parameter — Done
- `build_procedural_tree` (`src/frontend/map_view.rs`) scales tip leaf size using `TreeSpec::character` (`SetProceduralBranchCharacter` `0x20023140`).
- `TreeMesh` bark and leaf triangles are shaded with directional lighting (`ambient + max(0, dot(sun_dir, normal)) * direct`).

## 4. Sky Lightning Audio (`Sky.ses`) — Done
- Verified `SkyLightningRuntime::update` -> `MapView::take_due_thunder` -> `ambient/dsthund1..3.wav` playback in `src/frontend/sdl3_window.rs` (`ClientUpdateScheduledThunderSounds` `0x10008860`).

## 5. Dynamic Mover-Attached `ClientEffect`s & `light_torch` Sound Attenuation — Done
- `Lift` and `RotatingBrush` store `targetname`; `PolyBlendInstance`, `ParticleSprayInstance`, `SurfaceFlare`, and `TreeMesh` track `attached_lift` / `attached_rotator` and update world positions dynamically.
- `light_torch` `TargetSpeaker`s (`pvs_gated: true`) attenuate `ambient/torch.wav` when occluded by world geometry along `trace_ray`.

## Remaining Partial / Unimplemented Gaps
- See `docs/EFFECTS-NEXT-GAPS-HANDOFF.md`.
