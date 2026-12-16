# Further Connected Effects & Visual Parity Gaps Handoff (Completed at `c4aa6ed`)

All four sections from this handoff have been reverse-engineered in Ghidra (`ShineEng.dll` & `RendOGL.dll`) and implemented in `ShineNative` (`shine-rust/src/`) at commit `c4aa6ed`:

## 1. Full `ClientProjectSurfaceMark` Clipping, Lifetime Fade & Remaining Marks — **Done (`c4aa6ed`)**
- **BSP Polygon Clipping & Fade**: `LoadedMap::project_surface_mark` now clips decal quads against overlapping static world BSP triangles using the 6-plane frustum from `ProjectClippedDecalOntoWorld` (`0x10128cd0`, `dot(fnorm, n) >= 0.5`, depth `[-20, +32]`, max 10 vertices per clipped polygon), gates visibility with `clusters_visible`, expires marks after `15.0s`, and fades over the final `4.0s` (`ClientRenderAndExpireMarks` `0x1000b200`).
- **Player Shadow & Water Wake Marks**: `ShadowMark.ses` (`0x40`, `ClientProjectObjectShadowMark` `0x1000f5d0`, `34.0` unit radius, alpha `1.0 - fraction`) is projected beneath alive bots, and `WakeMark.ses` (`0x3f`, `ClientEmitPlayerMuzzleOrWaterEffect` `0x1000f840`, `64x64` quad at liquid surface) is projected for partially submerged players and bots.

## 2. Trigger & Button Wiring for `LoadedMap::trigger_targets` — **Done (`c4aa6ed`)**
- Parsed `trigger_multiple`, `trigger_once`, `func_button` (`EffectTrigger`) and `trigger_relay` (`TriggerRelay`) with `delay` and `wait` timing, stepping `effect_triggers` and `pending_triggers` in `LoadedMap::step_rotators` and chaining `trigger_relays` inside `LoadedMap::trigger_targets` (with recursion depth guard).

## 3. `SLightGrid` + Live `dlights` Across All Entity Meshes & `ParticleSpray` Explosions — **Done (`c4aa6ed`)**
- **Live `dlights` & Remaining SMD Entities**: Hoisted frame `dlights` (including `ParticleSpray` explosion lights, CTF flag lights, and active projectile lights for Grenade `300.0`, Rocket `200.0`, HyperBlaster `160.0`, and Sonic `500.0`) and passed `&dlights` to `sample_light_grid_and_dlights` for `TreeMesh`, `PickupItem`, `BotActor`, and the first-person weapon viewmodel.
- **`ParticleSpray` Detonation Emitters**: Loaded `partExplRocket0`, `partExplRocketSpark0`, `partExplGrenFire0`, `partExplGrenSmoke0`, and `partExplGrenSpark0` via `parse_particle_spray_config` and spawned `ParticleSprayInstance` bursts via `LoadedMap::spawn_explosion_sprays` on projectile detonation.

## 4. Remaining Precache Media & Gameplay Effectors (`ClientPrecacheGameMedia` `0x1000b770`) — **Done (`c4aa6ed`)**
- **Underwater Bubbles (`waterBubble0.ses` `0x27`)**: `sdl3_window.rs` updates `proj.in_water` via `point_contents(proj.pos) & 0x38` and spawns rising `waterBubble0` puffs (`LoadedMap::spawn_bubble_puff`, `3.0s` lifetime) instead of smoke when underwater.
- **Shell Ejection (`Cartridge.smd` `0x42` + `weapon/brass.wav` `0x43`)**: Loaded `models/cartridge.smd` and wired `LoadedMap::spawn_shell_casing` on bullet/shotgun weapon fire (`ClientMuzzleFlashShotgun` `0x100163d0` / `ClientMuzzleFlashBulletWeapon` `0x10016810`), playing `weapon/brass.wav` on first bounce.
- **Shockwave, Teleporter, Spawn, Blood & Pulser Ribbon**: Loaded and wired `tele_out.ses` (`0x4c`) on teleport, `player_spawn.ses` (`0x4b`) on bot spawns, `ShockWave.ses` (`0x41`) on explosive detonations, `PulserRibbon.ses` (`100`) on Pulser beams, `BloodTrail0/1.ses` (`0x17`/`0x57`) on organic hits, and `ScreenBlood0.ses` (`0x16`) as a 2D hit overlay when the player takes damage.

## Ghidra & Verification State
- **Ghidra (`/ShineEng.dll` saved)**: Created & named `ClientMuzzleFlashShotgun` (`0x100163d0`) and `ClientMuzzleFlashBulletWeapon` (`0x10016810`).
- **Tests & Build**: `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib` (`521 passed; 0 failed`), `cargo test --test native_launch` (passed), `cargo build --release --bin ShineNative` (succeeded), `bash scripts/update_progress.sh` (exited `0`).
