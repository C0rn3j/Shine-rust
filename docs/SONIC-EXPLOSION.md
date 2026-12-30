# Sonic explosion

Static analysis of the selected `Bin/ShineEng.dll` (image base `0x10000000`).
Addresses below are virtual addresses. Ghidra holds the annotated routines and
layouts under `/ghidra-mcp`. Timing here describes scheduled server thinks;
actual frame alignment and visual parity remain untested.

## From shot to cloud

`ThinkWeaponSupersonic` (`1011daa0`) emits pre-shot event `0x53`. Frame 32
calls `FireWeaponSupersonic` (`1011d8f0`), which passes type `0x10` to
`SpawnOwnedProjectileEntity` (`1011c3c0`). The latter backdates spawn by the
owner's time offset clamped to `[0, min(0.1, frameDelta)]`, restores time,
links and runs movement for the offset. `InitializeSonicSellProjectile`
(`1005f970`) normalizes the direction, scales by `w_ssonic_speed`, rounds
velocity and origin, and schedules expiry after 60 seconds.

The Sonic and Blaster projectiles share the `0x4f8` layout and touch handler
(`1005e680`). Sky removes the projectile silently. Type `0x0f` is ignored.
Other hits save the normal index at `+0x4f4` and dispatch virtual `+0xa0`.
The shared handler can then deal additional HyperBlaster damage to a living,
damageable `SOLID_BSP` target. Expiry dispatches the same virtual slot.

For Sonic, `+0xa0` is `DetonateSonicProjectile` (`1005fb90`): validate owner,
allocate type `0x22`, copy position and owner, call spawn and retire the shot.
`SonicWaveSpawnOrPrepare` (`10061c00`) links a non-solid volume with ±160 bounds
and emits `0x52` (`SonicCloud.ses`).

## Server timeline

`CSVolumeBuhhObject` is `0xfb8` bytes. `VolumeBuhhAdvanceEffectStages`
(`10061ae0`) reads `ESonicExplosionStage` at `+0xfac`. Each subsequent think
is scheduled for current server time plus 0.1 seconds.

| Stage | Action |
|---|---|
| 0 DAMAGE | After integer preparation delay, run `10060bf0` via `+0xa0`, then reset start time (`+0xfa8`). |
| 1 BURST | Broadcast `expl.wav`, apply grounded quake (`10061cc0`), emit `0x49`. |
| 2 WAIT | Advance to WIND. |
| 3 WIND | Run `10062090`, then advance if age **exceeds** floating `w_sonic_life_time`. |
| 4 REMOVE | Mark removed. |

The string setter (`10125a30`) and registration (`10125da7`) add 0.5 before
truncating to the integer cache. Check which cache the instruction reads.
For example, `DMRules.scr` preparation `0.05` becomes 0 seconds (DLL `0.7`
becomes 1). Horizontal amplitudes `0.2` and `0.4` become 0. Wind gamma `0.75`
and `0.85` become 1 and are subsequently capped at `0.999`.

## Damage and forces

1. `10060cb0` sweeps a box of half-size 1 along 26 normalized directions
   (`10177298`, mask `0x103`). Length `L = 4 * baseRadius` lives at `+0xfb4`.
   The 60-byte traces start at `+0x518`. `10060dc0` computes
   `B = 1 + sum(1 - sqrt(fraction))` over non-sky probes. Effective radius
   `R = baseRadius * sqrt(B)` and damage `D = baseDamage * B`.
2. `10060e30` builds 44-byte reflections at `+0xb30`. A non-sky probe with
   `fraction < R/L` contributes energy `q * D * 1.5/26` within radius
   `2 * baseRadius * sqrt(q)`, where `q = 1 - (fraction * L/R)^2`.
3. `10060f70` samples the target bounds center. A clear direct path inside R
   contributes `D * (1 - d/R)` scaled by `sqrt(visibleWeight/totalWeight)`.
   Both weights start at 1. Active probes can affect this ratio even when
   outside their reflection radius. Visible reflections add a separate sum
   with normal-dependent gain capped per probe at its energy. `10061ee0`
   applies `min(0.05 * intensity, integer shockwave cap)` to living damageable
   entities. `w_volume_buhh_write_debud_tga` enables the diagnostic slices
   (`100616d0`).
4. Quake uses **effective damage**: vertical impulse is
   `min(integer quake cap, D * (1 - d²/R²))`. Horizontal impulse uses the
   normalized XY direction toward the center, multiplied by vertical impulse,
   integer horizontal amplitude and `sin(2πd / integer wavelength)`. Toss and
   bounce objects detach and spin. Eligible Tactical actors receive eight
   times the vertical impulse at player-state offset `+0x218`.
5. Wind (`10062590`) pulls toward the visible center for `128 < d < R`
   with strength `18 * D * (1 - d/R)`. Visible reflections pull toward
   their hits with strength `30 * energy * (1 - dHit/lobeRadius)`. When the
   direct path is clear inside R, only positively aligned pulls qualify.
   `100628f0` scales the sum by `min(1, 0.7*(t-1.1)/(0.7+0.2*t)²)` for
   `t = 4 * age`. Cap speed before subtracting velocity projected on the wind
   direction. Multiply the difference by `min(1, 1 - 1/(1+x+x³))` where
   `x = -ln(1-gamma) * frameDelta`. Grounded modes 3 and 17 halve the change.
6. Quake and wind consider movement modes 3, 5, 6, 10, 15, 17 and 18.
   Quake requires ground contact. Wind also evaluates buoyancy at the entity
   origin (`10062940`, `1004ad20`). Inside R through age 10, add
   `gravity * frameDelta * clamp(x²/(1+x),0,1)` to vertical velocity with
   `x = 3 * (10-age) * d/R`. Cloud damage requires `flTakedamage == 2`
   and origin distance below the cloud radius. It grows with distance:
   `cloudMaxDamage * d * frameDelta / cloudRadius`. Both cloud cvars use
   integer values. Use engine frame delta even though thinks are 0.1 s apart.

## Client burst

`ClientDispatchSnapshotEvent` (`10008e40`) routes `0x49` to `100182d0`.
The client uses a separate 50-direction table (`1016e15c`) for one-second
`ShockWave.ses` objects traveling at 1250 units/s. The [bouncing radial
effect](../decomp/src/ShineEng/client_effects_collision.cpp) (`10018790`) sweeps with
half-size `clamp(8 * age, 0, 8)`. `1000dbe0` kills all-solid hits and
incidence cosines strictly between −0.9 and −0.6, reflects below −0.9, and
otherwise combines tangent and normal. The sixth collision retires the wave.
The moving variant (`10018bd0`) traces a fixed one-unit half-size and
retires on the first hit. Both use mask `0x103`.
`100184e0` submits a 16-vertex fan via renderer slot `+0x108`. Its center
alpha fades from 128. Ring alpha remains uncertain: the loop writes the
center alpha slot, then restores it after the loop.

## Native implementation and checks

`src/frontend/map_view/sonic.rs` runs the five stages for local play.
`player_loop.rs` starts the spray on impact, then dispatches the sound and
waves at BURST. Demo playback uses the recorded `0x52` and `0x49` events
independently. `sonic_visuals.rs` advances the waves and draws their fans.

From `shine-rust`, with the shipped assets available:

```sh
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib sonic
cargo build --release --bin ShineNative
python3 scripts/test-gl-parity.py --data ../NMG/HTT/Data --suite enter_sonic
```

The Enter fixture places the cloud at `-32,-304,65` at 0 s and starts the
burst at 0.1 s. Seven chronological views compare Legacy and Modern OpenGL.
The test also measures how much of the screen brightens in the blue channel
before and during expansion, so missing waves on both backends fail the test.
For another camera, use `ShineNative --render-snapshot --sonic-at x,y,z`
with chronological `--shots`. These fixtures inject visual events directly.

Original-game timing, damage and pixels still need runtime comparison. The
native renderer assumes a transparent rim. Demo clouds use the shipped
three-second life. Native gameplay uses feet as the actor origin, accumulates
fractional damage per target and explosion, and maps Tactical quake kick
onto view recoil. Collision uses native world, patch and mover geometry.
Forces cover players, bots and bouncing grenades; the full server entity
set, randomized spin and network spawn backdating remain outside this path.
