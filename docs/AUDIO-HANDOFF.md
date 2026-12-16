# Audio Implementation Handoff

**Goal:** Fully implemented native audio in `shine-rust`, verified against `ShineEng.dll` (and `Shine.exe` for UI/music) and `NMG/HTT/Data/Sounds`.

**Current Test Baseline:** `SHINE_TEST_DATA_DIRECTORY=/home/c0rn3j/_MOUNT_AI/HTT/NMG/HTT/Data cargo test --lib` — **517 passed, 0 failed** (including `ShineNative` release build).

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
- **Bot Combat & Weapons:**
  - `step_bots` selects the best owned weapon with ammo (`BotActor::select_combat_weapon` mirroring `EvaluateBotFightingWeaponScores` `0x100b9760`) and emits positional 3D fire sounds via `play_weapon_fire_sound` for Pistol, MG, Shotgun, GL, Rifle, RL, HyperBlaster, Elektra, and Supersonic.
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
  - `target_speaker` (`CSSoundEmitter`) looping and weighted periodic ambient sounds (with 3D panning when positional).
  - Doors/lifts (`func_door` per-entity `startsound`/`runsound`/`stopsound`/`staysound` with `elevator/fast_platf_*` defaults) and rotating brushes (`func_rotating` `ToggleRotatingBrushMotion` sounds), teleporters, jumppads, CTF (`coment/blueret.wav` / `coment/redret.wav` fallback) and match-start commentary, demo playback.
  - True 3D stereo panning & distance attenuation (`1.0 - dist / 1000.0` matching `UpdateSoundChannelVolume` `0x1012e720` / `g_flSound_nominal_clip_dist`) for positional one-shots and looping streams (bot shots/spawns/voices, explosions, grenade bounces, breakables, doors, rotators, rocket/supersonic fly loops, positional `target_speaker`s).
  - Surface-specific footstep and hard-landing materials (`Beton`, `Metal`, `Wood`, `Sand`, `Mud`) parsed from `Effectors/basic/Materials.ses` (`Material = ...`) onto SLV brush collision `texture_info`.
  - Hitscan bullet wall-impact ricochet (`weapon/ricochet1.wav`, `weapon/ricochet2.wav`).
  - Shell casing bounce (`weapon/brass.wav`) after firing ballistic weapons (Pistol, MG, Shotgun, Rifle).
  - Overkill gibbing (`misc/gib_sound.wav`, `misc/gib_sound_2.wav`) when player or bots die with `health <= -40`.
  - Background music (`MenuMusicPlayer` streaming `Data/Music/track02.ogg .. track08.ogg` via `lewton`).

---

## 3. Remaining Gameplay-Blocked / Unused Audio

### Gameplay-Blocked (Referenced in `ShineEng.dll`)
- **Domination / Control Points:** `teamplay/flagcapture.wav` (`TeamControlPointHandleTouch` `0x1006bc80`, pending Domination/Assault `team_cpoint` gameplay).

### Unused on Disk (Not Triggered in `ShineEng.dll`)
- **Precache-only in `PrecacheWorldspawnResources` (`0x10111610`):**
  - `coment/1min.wav`
  - `teamplay/flagreturn.wav`
  - `weapon/supersonic/hum.wav`
- **Unreferenced in `ShineEng.dll` / `RendOGL.dll` / shipped `.SLV` maps:**
  - `misc/jumppad.wav` (`misc/jumppad_1.wav` is used instead)
  - `misc/portal.wav` (`misc/tele_in.wav` / `misc/tele_out.wav` are used instead)
  - `player/baster/death4.wav`, `player/default/death4.wav`, `player/ron/death4.wav` (`death1..3.wav` are used instead)
  - `player/mud_jump_1.wav` (`player/mud_jump.wav` is used instead)
  - `player/sand_jump_1.wav`, `player/sand_jump_2.wav` (`player/sand_jump.wav` is used instead)
  - `weapon/elektra/elektra_expl1.wav`, `weapon/elektra/elektra_expl2.wav`, `weapon/elektra/elektra_expl3.wav`
  - `weapon/hyperblaster/start_2.wav` (`start_1.wav` is used instead)
- **Absent from `Data/Sounds/`:**
  - `taunts/taunt1..5.wav` (precached in `PrecacheWorldspawnResources`, not shipped on disk)
  - Menu/UI `.wav` files (none exist in `Data/Sounds/`)

5. **Repo Housekeeping Note**
   - `progress/ShineEng-globals.csv`, `progress/ShineEng-structs.csv`, and `progress/ShineEng.csv` currently have uncommitted Ghidra CSV exports from the earlier RE session.
