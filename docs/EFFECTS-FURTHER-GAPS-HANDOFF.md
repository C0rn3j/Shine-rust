# Further Connected Effects & Visual Parity Gaps Handoff

Connected visual, effector, and gameplay-visual features in `ShineNative` (`shine-rust/src/`) that remain unimplemented or only partially wired after commit `4601a57`.

## 1. Full `ClientProjectSurfaceMark` Clipping, Lifetime Fade & Remaining Marks
- **BSP Polygon Clipping & Fade**: `LoadedMap::project_surface_mark` currently places an unclipped oriented quad at the hit point without clipping against world BSP faces (`ProjectClippedDecalOntoWorld` in `ClientProjectSurfaceMark` `0x1000ad30`) or fading out marks over their lifetime.
- **Player Shadow & Water Wake Marks**: `ShadowMark.ses` (`0x40`) and `WakeMark.ses` (`0x3f`) precached in `ClientPrecacheGameMedia` (`0x1000b770`) are not yet projected beneath players/bots or on water surfaces.

## 2. Trigger & Button Wiring for `LoadedMap::trigger_targets`
- `LoadedMap::trigger_targets` toggles `enabled` on `PolyBlendInstance`, `SurfaceFlare`, and `ParticleSprayInstance` matching `targetname`, but `trigger_multiple` / `trigger_once` / `func_button` / `trigger_relay` activation paths in `map_view.rs` / `sdl3_window.rs` do not yet call `trigger_targets`.

## 3. `SLightGrid` + Live `dlights` Across All Entity Meshes & `ParticleSpray` Explosions
- **Live `dlights` & Remaining SMD Entities**: `TreeMesh` and `Bot` rendering call `sample_light_grid_and_dlights(..., &[])` without passing active frame `dlights`, and `PickupItem` / `misc_model` / first-person weapon viewmodel SMD meshes do not yet sample `SLightGrid`.
- **`ParticleSpray` Detonation Emitters**: `partExplRocket0`, `partExplRocketSpark0`, `partExplGrenFire0`, `partExplGrenSmoke0`, `partExplGrenSpark0`, and `SmokeGrey0_sp` are `ParticleSpray` effectors in `Effectors/*.ses`; `ImpactAnimSet` currently loads them via `parse_poly_blend_spec` rather than spawning `ParticleSprayInstance` bursts on detonation.

## 4. Remaining Precache Media & Gameplay Effectors (`ClientPrecacheGameMedia` `0x1000b770`)
- **Underwater Bubbles (`waterBubble0.ses` `0x27`)**: `ClientSpawnProjectileSmokeTrail` (`0x10007ce0`) spawns underwater bubble trails when `contents & 0x20 != 0`; `ShineNative` tracks `Projectile.in_water` but does not yet spawn `waterBubble0` sprites.
- **Shell Ejection (`Cartridge.smd` `0x42` + `weapon/brass.wav` `0x43`)**: Not yet spawned on bullet weapon fire.
- **Shockwave, Teleporter & Spawn Effects**: `ShockWave.ses` (`0x41`), `player_spawn.ses` (`0x4b`), `tele_out.ses` (`0x4c`), `ScreenBlood0.ses` (`0x16`), `BloodTrail0.ses`/`BloodTrail1.ses` (`0x17`/`0x57`), and `PulserRibbon.ses` (`100`) are precached in `ShineEng.dll` but not yet wired in `ShineNative`.
