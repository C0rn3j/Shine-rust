# Audio Implementation Handoff

**Goal:** Fully implemented native audio in `shine-rust`, verified against `ShineEng.dll` (and `Shine.exe` for UI/music) and `NMG/HTT/Data/Sounds`.

**Current Test Baseline:** `SHINE_TEST_DATA_DIRECTORY=/home/c0rn3j/_MOUNT_AI/HTT/NMG/HTT/Data cargo test --lib` — **516 passed, 0 failed** (at commit `7eed497`).

---

## 1. Completed Reverse Engineering (Ghidra `/ShineEng.dll`)
All sound-related structs and globals in `/ShineEng.dll` have been reversed, documented under `/ghidra-mcp/`, and saved (`save_all_programs`):
- **Structs:** `CSound` (`0x50`), `CSoftwareSoundChannel`, `CSoftwareSoundMixer`, `CWaveOutSoundBackend`, `CDirectSoundBackend`, `CDirectSound3DChannel`, `CDirectSound3DBackend`, `CA3DSoundChannel`, `CA3DSoundBackend`, `CSSoundEmitter` (`0x4a8`), `SoundEntry` (`0x70`), `WavePcmMetadata`, `ShineCdAudioState`.
- **Key Functions:**
  - `ClientPrecacheGameMedia` (`0x1000b770`) — media ID table (`0x21`..`0x61`)
  - `ClientDispatchSnapshotEvent` (`0x10008e40`) — snapshot sound/effect dispatch
  - `ClientUpdateMovementSurfaceSounds` (`0x1000d320`) — footsteps, wading, sloshing, underwater loop
  - `ClientPlayPlayerModelSound` (`0x10008bb0`) & `ClientPlayThresholdedPainSound` (`0x100117c0`)
  - `ClientInitializeWeaponMediaEntry` (`0x10016c80`) & `ClientPlayWeaponFireEffects` (`0x10015fb0`)
  - `ClientUpdateScheduledThunderSounds` (`0x10008860`)
  - `UpdatePlayerWaterAndHazardDamage` (`0x10117f90`) & `CalculateFallDamageFromSpeed` (`0x10114480`)
  - `CSMGMBreakableObjectDie` (`0x1006c990`) & `ToggleRotatingBrushMotion` (`0x100717f0`)
  - `SoundEmitterInitOnSpawn` (`0x1014b500`), `SoundEmitterThink` (`0x1014b6b0`), `SoundEmitterSelectWeightedSound` (`0x1014b720`)

---

## 2. Already Implemented in `shine-rust`
Commits `a704500`, `0d9be72`, and `7eed497` implemented the following in `src/frontend/sdl3_window.rs` and `src/frontend/map_view.rs`:
- **Audio Engine (`SfxPlayer`):** 8-bit/16-bit RIFF/WAVE loader, one-shot stream pool, shared `update_loop_stream` / `stop_all_loops`, `play_variant` / `play_variant_with_gain`, and `play_player_model_sound` with `player/default/` fallback.
- **Weapons:**
  - Fire sounds including variants: MG (`mg_1.wav`, `mg_2.wav`), RL (`rl_6_1.wav`, `rl_4_1.wav`, `rl_1_1.wav`), Pistol, Shotgun, GL, Rifle, Hyperblaster (`start_1`, `rotate` loop, `shot`, `stop`), Elektra (`elektra_fire_loop`), Supersonic, no-ammo, weapon switch.
  - Reload events: Shotgun (`shotgun_reload.wav`), GL (`gl/reload.wav`).
  - Projectile bounce & explosions: GL bounce (`Hgrenb1a.wav`, `Hgrenb2a.wav`), GL/RL/Hyperblaster explosion variants (`gl/expl`, `gl/expl_1`, `rl_expl_1`, `rl_expl_2`, `hyperblaster/expl`, `hyperblaster/expl_2`, `supersonic/expl`).
  - Projectile flight loops: `weapon/rl/fly.wav` and `weapon/supersonic/fly1.wav` attenuated by distance to listener.
- **Player & Movement:**
  - Model-mapped jump/pain/death (`player_voice_directory`), health-thresholded pain (`pain25/50/75/100` with 0.5s cooldown), rotating `death1..3.wav`.
  - Player and bot spawn/respawn (`misc/spawn.wav`).
  - Footsteps (`beton_run_1_l`/`_r`), ladder (`stepladder.wav`), wading (`stepwade.wav`).
  - Fall/landing using `CalculateFallDamageFromSpeed` quadratic formula (`beton_jump.wav`, `pain_1.wav`, `pain_2.wav`).
  - Water entry/exit (`water_in.wav`, `water_out.wav`), underwater 12s loop (`player_underwater.wav`), and drowning (`20s` air timer, `1s` ticks of `4, 6, 8, 10, 12, 14, 15` damage with `gurp1`/`gurp2` and `drown.wav`).
- **Items, Powerups & World:**
  - Health, armor, ammo, weapon pickups; distinct powerup pickups (`fatality.wav`, `protector.wav`, `boomer.wav`, `am_pickup.wav`) and powerup respawns (`poweruprespawn.wav`, `poweruprespawn1.wav`).
  - `func_breakable` destruction (`sound_start` or `misc/glass_1.wav` / `glass_2.wav`).
  - `SkyLightningRuntime` thunder (`ambient/dsthund1..3.wav` with `snd_delay` and `snd_volume`).
  - `target_speaker` (`CSSoundEmitter`) looping and weighted periodic ambient sounds.
  - Doors/lifts (`fast_platf_start`/`go`/`end`), teleporters, jumppads, CTF/match-start commentary, demo playback.

---

## 3. Remaining Work for Fully Implemented Audio

1. **True 3D Spatialization (Stereo Panning & Distance Attenuation)**
   - Currently `SfxPlayer` plays single-player shots/explosions/footsteps without 3D stereo panning, and only bot shots/voices/spawns, projectile loops, and `target_speaker` apply distance attenuation (`bot_shot_gain`).
   - Add listener orientation (`cam_yaw`) + stereo panning (or SDL/DSP left-right channel scaling) and consistent distance attenuation for all positional world events (explosions, breakables, pickups, lifts, rotators).

2. **Surface-Specific Footstep & Jump Materials**
   - `Data/Sounds/player/` contains `beton_*`, `metal_*`, `sand_*`, `wood_*`, and `mud_*` (`_run_1_l.wav`, `_run_1_r.wav`, `_jump.wav`).
   - `ClientUpdateMovementSurfaceSounds` (`0x1000d320`) reads `*(surface + 0x48)` and `*(surface + 0x4c)`.
   - Parse material footstep/jump sound bindings from `.mat`/script data onto collision surfaces so footsteps and landings select `metal`, `sand`, `wood`, `mud`, or `beton`.

3. **Per-Entity Door/Elevator & Rotating Brush Sounds**
   - `LoadedMap` currently hardcodes `elevator/fast_platf_*` in `update_door_sounds`. Parse `sound_start`, `sound_run`/`sound_idle`, `sound_end`/`sound_stop` (for `big_*`, `slow_platf_*`, etc.) on `func_door` and `func_rotating` (`ToggleRotatingBrushMotion` at `0x100717f0`).

4. **Remaining Gameplay & UI/Music Audio**
   - **Gibs:** `Misc/gib_sound.wav` / `misc/gib_sound_2.wav` (once gibbing is implemented).
   - **Shell casings:** `weapon/brass.wav` (once cartridge ejection is implemented).
   - **Bot non-pistol weapons:** `step_bots` currently fires pistol only; wire per-weapon fire/explosion sounds if bots gain full weapon selection.
   - **Match timer & extra commentary/taunts:** `coment/1min.wav` (when match time limit is implemented), `teamplay/flagcapture.wav`, `teamplay/flagreturn.wav`, and `taunts/taunt1..5.wav` (manual taunt binding).
   - **Music / CD Audio & Menu UI Sounds:** Check `Shine.exe` / `ShineEng.dll` (`ShineCdAudioState`, `MusicPath`) for background music playback and any menu/UI sound effects.

5. **Repo Housekeeping Note**
   - `progress/ShineEng-globals.csv`, `progress/ShineEng-structs.csv`, and `progress/ShineEng.csv` currently have uncommitted Ghidra CSV exports from the earlier RE session.
