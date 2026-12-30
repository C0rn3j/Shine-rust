# Sound & Audio Reverse Engineering (`ShineEng.dll` & `ShineNative`)

Current-state reference for `ShineEng.dll` sound reverse engineering and the
native SDL3 audio implementation in `ShineNative`.

- For CD audio / soundtrack RE, see [CD-AUDIO-RE.md](CD-AUDIO-RE.md).
- For the audit of unused and missing `.wav` files in `Data/Sounds/`, see
  [UNUSED-AUDIO.md](UNUSED-AUDIO.md).

---

## 1. Original Engine (`ShineEng.dll`)

All sound-related structs and globals in `/ShineEng.dll` are documented under
`/ghidra-mcp/`:

- **Structs:** `CSound` (`0x50`), `CSoftwareSoundChannel`,
  `CSoftwareSoundMixer`, `CWaveOutSoundBackend`, `CDirectSoundBackend`,
  `CDirectSound3DChannel`, `CDirectSound3DBackend`, `CA3DSoundChannel`,
  `CA3DSoundBackend`, `CSSoundEmitter` (`0x4a8`), `SoundEntry` (`0x70`),
  `WavePcmMetadata`, `ShineCdAudioState`.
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
  - `UpdateSoundChannelVolume` (`0x1012e720`) — linear distance attenuation (`1.0 - dist / 1000.0`, `g_flSound_nominal_clip_dist`)

### Backend selection and mixing (static analysis)

[Sound initialization](../decomp/src/ShineEng/sound_dispatch.cpp) at
`0x10047200` tries A3D, DirectSound3D, DirectSound and finally WaveOut for
`AudioDevice=auto`. An explicit device selection gets one attempt. `wavemap`
is accepted even though the unsupported-driver message omits it. The code
clamps `s_Channels` to 8–100. It reads `s_Loadas8bit` during conversion but
skips it in the registration sequence at `0x100470d0`.

The PCM converter (`0x10047a80`) advances through input frames with eight
fractional bits. It rescales the frame count and loop start, but retains the
input channel count when converting between mono and stereo.

The [software mixer](../decomp/src/ShineEng/sound_mixer.cpp) reserves
slots 32–127 for persistent loops (`0x1012e870`). Refreshing the same
entity and sound updates the last frame without restarting playback.
For positional stereo sounds, the dot product with the listener's right
vector scales the two sides by `1 - dot` and `1 + dot`. Each side is
clamped to zero after distance attenuation. Local player sounds bypass
that calculation.

### DirectSound software mixing

[The non-3D DirectSound backend](../decomp/src/ShineEng/sound_direct.cpp)
shares the software mixer with WaveOut. `InitializeDirectSoundDevice`
(`0x10134490`) rejects an emulated driver when `ds_OnlyHW` is set. It uses
the primary buffer only if setting its format succeeds and either
`ds_PrimaryBuffer` or `-primarysound` requests it. `-snoforceformat`
skips that attempt, so the device creates a 64 KiB secondary buffer.

`DirectSoundBackendUpdate` (`0x10134bb0`) limits `ds_MixAhead` to one
buffer, restores a lost buffer and restarts looping playback when needed.
`DirectSoundBackendTransferPaintBuffer` (`0x10134de0`) takes an end time
in frames. Stereo 16-bit output uses the shared clip-and-pack routine;
the other formats use a scalar loop. Both paths lock the whole buffer
from offset zero and use only the first returned region. A lost-buffer
lock gets up to 10,000 retries before the backend recreates the device.
Other lock errors trigger immediate recreation.

---

## 2. `ShineNative` Audio Implementation

Implemented across [`src/frontend/sdl3_window/audio.rs`](../src/frontend/sdl3_window/audio.rs),
[`src/engine/music.rs`](../src/engine/music.rs), and `src/frontend/map_view/`:

- **SFX Engine (`SfxPlayer`):** 8-bit/16-bit RIFF/WAVE loader, one-shot stream
  pool, shared `update_loop_stream` / `stop_all_loops`, `play_variant` /
  `play_variant_with_gain`, `play_player_model_sound` with `player/default/`
  fallback, and 3D stereo panning + linear distance attenuation
  (`1.0 - dist / 1000.0`) for positional one-shots and loops.
- **Music (`MenuMusicPlayer`):** Streams `Data/Music/track02.ogg .. track08.ogg`
  via `lewton` into an SDL3 audio stream with looping, track switching, and
  volume/mute controls.
- **Weapons & Projectiles:**
  - Per-weapon fire sounds and variants (Pistol, MG `mg_1`/`mg_2`, Shotgun, GL,
    Rifle, RL `rl_6_1`/`rl_4_1`/`rl_1_1`, Hyperblaster `start_1`/`rotate` loop/`shot`/`stop`,
    Elektra `elektra_fire_loop`, Supersonic), no-ammo, and weapon switch.
  - Reloads: Shotgun (`shotgun_reload.wav`), GL (`gl/reload.wav`).
  - Projectile bounces (`Hgrenb1a.wav`/`Hgrenb2a.wav`), explosions (GL/RL/Hyperblaster/Supersonic),
    flight loops (`weapon/rl/fly.wav`, `weapon/supersonic/fly1.wav`), hitscan
    ricochets (`weapon/ricochet1..2.wav`), and shell casing bounce (`weapon/brass.wav`).
  - Positional 3D bot weapon fire sounds.
- **Player, Movement & Hazards:**
  - Model-mapped jump, thresholded pain (`pain25/50/75/100` with 0.5s cooldown),
    rotating `death1..3.wav`, spawn/respawn (`misc/spawn.wav`), and overkill
    gibbing (`misc/gib_sound.wav`, `misc/gib_sound_2.wav` at `health <= -40`).
  - Surface-specific footsteps and hard landings (`Beton`, `Metal`, `Wood`,
    `Sand`, `Mud` from `Effectors/basic/Materials.ses`), ladder (`stepladder.wav`),
    wading (`stepwade.wav`), and quadratic fall damage (`beton_jump.wav`,
    `pain_1.wav`, `pain_2.wav`).
  - Water entry/exit (`water_in.wav`, `water_out.wav`), underwater 12s loop
    (`player_underwater.wav`), and drowning (`gurp1`/`gurp2`, `drown.wav`).
- **Items & World Entities:**
  - Health, armor, ammo, weapon, and powerup pickups/respawns.
  - `func_breakable` destruction (`sound_start` or `misc/glass_1..2.wav`),
    `SkyLightningRuntime` thunder (`ambient/dsthund1..3.wav`), `target_speaker`
    (`CSSoundEmitter`) looping and weighted periodic ambient emitters, `func_door`
    / `func_rotating` mover sounds, teleporters, jumppads, CTF/match commentary,
    and demo playback sounds.

---

## 3. Remaining Gaps

- **Domination / Control Points:** `teamplay/flagcapture.wav`
  (`TeamControlPointHandleTouch` `0x1006bc80`).
- **Audio settings parity:** device selection and full sound-engine/ambient
  verification against `ShineEng.dll`.
- **Bot shotgun reload:** bot shotgun firing currently skips reload cadence/sound.
