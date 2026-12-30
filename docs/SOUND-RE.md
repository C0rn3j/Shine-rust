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

### Server sound events (static analysis)

[Network events](../decomp/src/ShineEng/snapshot_events.cpp) use event ID
62 for a positional sound and 63 for a global one. Both store the precached
sample index at `+0x34c` and truncate `volume * 255` into the byte at
`+0x344`. Temporary events round position components to the nearest integer,
with half units rounded away from zero. Client prediction suppresses these
events.

The [target speaker](../decomp/src/ShineEng/map_effects.cpp) takes up to
eight consecutive sample names. Selection gives the previous index a weight
of 0.25 and the rest 1.0. The loop retains the last index whose cumulative
weight was below the draw, starting at index zero. With two samples this
always selects the first. The descriptor for `randomwait` uses type 3
even though the scheduling arithmetic reads the field as a float.

### DirectSound3D backend (static analysis)

The [3D backend](../decomp/src/ShineEng/sound_direct3d.cpp) at `0x10135010`
registers seven `ds3d_` variables and selects backend type 2. Initialization
at `0x10135100` tries the EAX class when enabled, falls back to DirectSound
and obtains the listener from the primary buffer. A separate 64-byte mono
buffer probes `IKsPropertySet` for EAX 2.0 listener support. A failed
support check clears `ds3d_UseEAX`.

Each channel occupies 80 bytes. Automatic allocation searches the first
`g_nSound_3d_channels` slots for spatial sources and the remaining slots
for ordinary sources. The play routine at `0x101362d0` reads its sixth
and seventh arguments as velocity and angle pointers, respectively.
The shared mixer declaration still describes these two slots as floats.
For a requested nonspatial slot below `g_nSound_3d_channels`, the
[play routine](../decomp/src/ShineEng/sound_direct3d.cpp) adds that channel
count before checking the range. Repeating a non-music loop on the same
entity with the same sound refreshes its frame stamp.
The backend sends positions and velocities to DirectSound in X, Z, Y order.
The frame update at `0x10135bf0` stops expired loops, checks one-shot
playback, updates spatial sources and commits deferred listener settings.


The [server emitter](../decomp/src/ShineEng/map_effects.cpp) toggles the
first sound on use (`0x1014b460`) when either low spawn flag is set.
Otherwise it chooses a weighted sample. Both this path and the periodic
think callback (`0x1014b6b0`) send positional event flags 18 when bit
`0x4` is set and 2 when clear.

### DirectSound COM wrappers (static analysis)

The [interface wrappers](../decomp/src/ShineEng/sound_interfaces.cpp) at
`0x10136970`–`0x1013745a` use `__stdcall` COM calls. The device methods take
`CDirectSound3DBackend` as their receiver, with the device at `+0x10` and
`DirectXError` at `+8`. The cooperative-level call returns its HRESULT
directly. Buffer creation passes the result through `0x10137470` and
replaces the destination interface only on success. Replacement releases
the old pointer and adopts the new one without `AddRef`.

`0x10137160` queries the primary buffer for `IID_IDirectSound3DListener`,
installs the listener and starts looping playback. A failed play returns
zero with the listener still installed. The secondary deleting-destructor
thunk at `0x10137460` subtracts eight from `this` before jumping to
`0x101350e0`.

The [DirectX error decoder](../decomp/src/ShineEng/sound_errors.cpp)
(`0x10137470`) returns the input HRESULT. Zero preserves both previous
diagnostic globals. Unknown nonzero codes select `DDERR_GENERIC` and
store the supplied code. Its switch includes DirectInput and Direct3D
errors as well as audio errors.

### A3D playback (static analysis)

[Playback](../decomp/src/ShineEng/sound_a3d.cpp) and
[geometry](../decomp/src/ShineEng/sound_a3d_geometry.cpp) share the
[A3D interfaces](../decomp/src/ShineEng/sound_a3d.h). Geometry flushes
through slot `+0x30`; playback uses `+0x34`. The initializer at `0x10138c00`
returns early without a geometry interface. The successful path leaves
the cleared generation from `0x1013ae40` in EAX. The C++ unsigned return
type is inferred because the callers ignore that value.

`A3DSoundBackendInit` (`0x10138d50`) requests `IID_IA3d4` from
`CLSID_A3dApi` (`0x1015c6d8`). The preceding `CLSID_A3d` is a distinct
class. The eleven consecutive SDK identifiers include earlier interface
versions and the source, list and material interfaces.

The initial channel allocation clears only four bytes per channel. A3D
interprets two float-sized arguments of the shared play interface as
velocity and angle pointers. The source creation calls pass mode zero,
and the volume update ignores its extra gain argument. Device behavior
has not been tested with an A3D driver.

### A3D geometry (static analysis)

The [geometry code](../decomp/src/ShineEng/sound_a3d_geometry.cpp)
sorts an array of leaf pointers. `CompareA3DLeaves` (`0x1013ab60`) treats
the addresses passed by `qsort` as leaf records, skipping the pointer
dereference. The cache's fullness checks use `> 50`, permitting index
50 in a 50-entry bucket. The reconstruction preserves both behaviors.
The COM registry routines at `0x1013b040` and `0x1013b1a0` were checked
statically; no registration was performed.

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

Two contiguous routines (`0x101388f0` and `0x101389d8`, reconstructed in
[`sound_mixa.asm`](../decomp/src/ShineEng/sound_mixa.asm)) closely follow
the [QuakeWorld x86 mixer](https://github.com/id-Software/Quake/blob/bf4ac424ce754894ac8f1dae6a3981954bc9852d/QW/client/snd_mixa.asm#L235-L344).
The instruction order, explicit DS overrides on stack arguments and
unaligned second entry strongly suggest an assembly source. The first
routine takes a channel, a `SoundEntry` and a count. It loads the sample
pointer from `SoundEntry + 0x54`, clamps each volume as unsigned to 255,
then uses the high five bits to select a lookup row. It advances the
channel cursor before adding samples in reverse. The final iteration
also reads one unused byte before the start of this batch.

The second routine walks backward through a positive even count of
interleaved samples. It multiplies each by the mix scale, shifts the low
32 bits right arithmetically by eight, saturates to signed 16-bit range
and writes the stereo pair in one DWORD. The caller advances the paint
cursor.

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
  - Model-mapped jump, thresholded pain (`pain25/50/75/100` with `0.7s` server
    `painDebounceTime` plus per-entity `0.5s` client throttle, or `0.3s` for
    `EE_WOMAN_*` `aiDistanceLimit = 511`), per-bot voice channel replacement
    (so a bot's own pain/death clips never overlap), rotating `death1..3.wav`,
    spawn/respawn (`misc/spawn.wav`), and overkill gibbing (`misc/gib_sound.wav`,
    `misc/gib_sound_2.wav` at `health <= -40`).
  - Surface-specific footsteps and hard landings (`Beton`, `Metal`, `Wood`,
    `Sand`, `Mud` from `Effectors/basic/Materials.ses`), ladder (`stepladder.wav`),
    wading (`stepwade.wav`), OG bot footstep cadence (`0.5s` walk / `0.3s` run /
    `0.4s` shallow wade / `0.6s` deep wade using displacement-capped speed so
    stationary pushed bots do not spam footsteps), and quadratic fall damage
    (`beton_jump.wav`, `pain_1.wav`, `pain_2.wav`).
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
