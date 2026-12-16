# Next Connected Effects & Visual Parity Gaps Handoff (Completed at `4601a57`)

Status after commit `4601a57` (`ShineNative` in `shine-rust/src/`): all five items below are implemented and verified (`521 passed` lib tests, `native_launch` passed, release `ShineNative` built, `update_progress.sh` exported).

## 1. Projectile Radial Trails, Rocket/Grenade Smoke Trails & Detonation Sprays (Done)
- **HyperBlaster Radial Cone & Impacts**: `HyperBlaster` (`widx == 6`) renders `HBFly.ses`, draws the 16-vertex `HBfly_trail.ses` radial cone (`ClientDrawProjectileRadialEffect` `0x10018940`) using `g_afRadial_trail_ring_points` (`0x1016e3d8`), and dispatches `HBExp1` / `HBExp2` / `HBExpWave` on impact.
- **Rocket/Grenade Trails & Explosions**: `Rocket` (`widx == 5`) and `Grenade` (`widx == 3`) emit 20 Hz `SmokeGrey0_sp` trail puffs (`ClientSpawnProjectileSmokeTrail` `0x10007ce0`: `radius = 64.0, ttl = 2.0` for Rocket; `radius = 50.0, ttl = 1.5` for Grenade) and dispatch weapon-specific `ExpN01` / `partExplRocket0` / `partExplRocketSpark0` / `partExplGrenFire0` / `partExplGrenSmoke0` / `partExplGrenSpark0` impacts.
- **Supersonic (`Sonic`) Impact Cloud**: `SonicCloud.ses` (`0x56`) and `SonicPreShot.ses` (`0x59`) are loaded and rendered on `Sonic` (`widx == 8`) shots/impacts.

## 2. Robotic Oil Impacts & Projected Surface Decals/Marks (Done)
- **Robotic (`players/lr300`) Oil Impacts**: Added `BotActor::is_robotic` (`lr300` model check) and `damage_bot_ray_kind` / `damage_bot_blaster_kind`, dispatching `polyOilExplode1..5.ses`, dark oil droplets, and `OilMark0` vs organic `polyBloodExplode1..5.ses` and `BloodMark0`.
- **World Surface Marks**: Added `LoadedMap::project_surface_mark` and `SurfaceMark` quad rendering for `S_bullet_mrk`, `S_burn_med_mrk`, `BloodMark0`, `OilMark0`, and `HB_Mark`.

## 3. BSP `SLightGrid` & Dynamic Light Sampling (Done)
- Implemented `BspLightGrid::parse_from_slv` (`SGridPoints`, `LoadBspLightGrid` `0x2000fca0`) and `LoadedMap::sample_light_grid_and_dlights` (`SampleWorldAndDynamicLightingAtPoint` `0x20049420`), shading `TreeMesh` and `Bot` SMD models directionally (`r_AmbientLightScale = 0.5`, `r_DirectLightScale = 1.0`).

## 4. `DeformVertexes` Mode Distinction & `VertDecay` on Extra Wall Layers (Done)
- Added `DeformKind::{Wave, Bulge, Squeeze, FromCenter}` to `WaveDeformSpec` in `src/renderer/formats/resource.rs` and `wave_deformed_position` in `src/frontend/map_view.rs`.
- Added per-vertex `vert_decay_alpha` evaluation for `WallEffectBlend::VertDecay` in `draw_extra_wall_layers`.

## 5. True BSP `SVis` Cluster PVS & `client_effect` Trigger Toggles (Done)
- Added `BspVisibility::parse_from_slv` (`SVisibility` RLE PVS bitset decompression, `LoadBspVisibility` `0x20011af0`) and `LoadedMap::clusters_visible` gating in `step_target_speakers`.
- Added `targetname` and `enabled` (`spawnflags & 1 == 0`) on `PolyBlendInstance`, `SurfaceFlare`, and `ParticleSprayInstance`, plus `LoadedMap::trigger_targets`.
