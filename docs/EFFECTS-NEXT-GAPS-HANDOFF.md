# Next Connected Effects & Visual Parity Gaps Handoff

Connected visual, effector, and audio-visual features in `ShineNative` (`shine-rust/src/`) that remain unimplemented or only partially implemented after commit `902b190`.

## 1. Projectile Radial Trails, Rocket/Grenade Smoke Trails & Detonation Sprays
- **HyperBlaster Radial Cone & Impacts**: `HyperBlaster` (`widx == 6`) renders `HBFly.ses`, but does not yet draw the 16-vertex `HBfly_trail.ses` (`0x4d`) radial cone (`ClientDrawProjectileRadialEffect` `0x10018940`) or spawn `HBExp1.ses` / `HBExp2.ses` / `HBExpWave.ses` on impact.
- **Rocket/Grenade Trails & Explosions**: `Rocket` (`widx == 5`) and `Grenade` (`widx == 3`) render `.smd` models, but do not emit `SmokeGrey0_sp.ses` trail puffs (`0x10007ce0` callback) or weapon-specific `partExplRocket0` / `partExplRocketSpark0` / `partExplGrenFire0` / `partExplGrenSmoke0` / `partExplGrenSpark0` (`ClientDispatchSnapshotEvent` `0x22` / `0x23`).
- **Supersonic (`Sonic`) Impact Cloud**: `SonicCloud.ses` (`0x56`) and `SonicPreShot.ses` (`0x59`) are precached in `ClientPrecacheGameMedia` (`0x1000b770`) and dispatched in `ClientDispatchSnapshotEvent` (`0x52` / `0x53`), but are not yet wired in `ShineNative`.

## 2. Robotic Oil Impacts & Projected Surface Decals/Marks
- **Robotic (`players/lr300`) Oil Impacts**: `ImpactAnimSet.oil` (`polyOilExplode1..5.ses`) is loaded, but `ImpactEffect` does not yet distinguish robotic targets (`players/lr300` prefix check in `ClientDispatchSnapshotEvent` `0x2c`/`0x2d`/`0x2e`) from organic `polyBloodExplode1..5.ses`.
- **World Surface Marks**: `ClientProjectSurfaceMark` decals (`S_bullet_mrk`, `S_burn_med_mrk`, `BloodMark0`, `OilMark0`, `HB_Mark`, `WakeMark`) are not yet projected onto BSP world surfaces on weapon/entity impacts.

## 3. BSP `SLightGrid` & Dynamic Light Sampling (`SampleWorldAndDynamicLightingAtPoint` `0x20049420`)
- `TreeMesh` (`src/frontend/map_view.rs`) currently shades against `sun_dir` with fixed ambient/direct terms. `ShineNative` does not yet parse the SLV `SLightGrid` entry or sample `SLightGrid` + active `dlights` at `TreeMesh` / `SmdModelData` entity origins (`ComputeDirectionalVertexColor` `0x20042c70`).

## 4. `DeformVertexes` Mode Distinction & `VertDecay` on Extra Wall Layers
- `wall_effect_spec` (`src/renderer/formats/resource.rs`) parses `DeformVertexes` into a single `WaveDeformSpec` (normal-wave displacement) without distinguishing `Bulge` (`ApplyVertexWaveDeformPosition` `0x20043800`), `Wave` (`0x200432f0`), `Squeeze` (`0x200438d0`), and `FromCenter` (`DeformVerticesFromCenter` `0x20043a70`).
- `draw_extra_wall_layers` (`src/frontend/map_view.rs`) does not yet evaluate `WallEffectBlend::VertDecay` per-vertex alpha on extra layers.

## 5. True BSP `SVis` Cluster PVS & `client_effect` Trigger Toggles
- `light_torch` (`pvs_gated: true`) uses BSP `trace_ray` occlusion attenuation rather than true BSP cluster PVS (`SVis` / `SVisibility` bitset in `ServerBroadcastSoundMessage` `0x1004a2d0`).
- `client_effect` / `map_effect` instances follow attached `mover`/`rotator` targets, but do not yet toggle visibility/emission when triggered via `targetname`.
