# Native weapons handoff

## Scope and evidence

`ShineNative` has a playable approximation of nine weapons, but weapon behavior
and first-person presentation have **not** been established as matching the
original game. In particular, the latest cadence changes are estimates from
static analysis, not measured shot-to-shot timing. The user reported that the
native pistol fired too quickly and that the shotgun lacked its pump animation
and reload sound; the current changes address those reports but have not yet
been confirmed by an in-game comparison.

The selected original is `../Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`,
loaded in Ghidra as `/ShineEng.dll` at image base `0x10000000`. The extracted
installation in `../NMG/HTT/` is not assumed to be the same binary build.
Confirm the executable path and SHA-256 before extending Ghidra analysis. The
Ghidra project is the canonical store for engine findings; annotations include
the viewmodel transform, the nine standing/fire descriptors, and selected
weapon event tables and callbacks.

## Implementation map

- `src/frontend/map_view.rs`: `WEAPONS` gameplay defaults,
  `VIEW_WEAPON_FRAMES`, `view_weapon_frame`, first-person mesh loading, skeletal
  sampling, weapon placement and the approximate chrome pass.
- `src/frontend/sdl3_window.rs`: player ammunition, input, cooldown, firing,
  sound playback, projectiles, and the shotgun pump sound transition.
- `src/renderer/formats/sma.rs` and `skeleton.rs`: action parsing, clocks and
  rigid skeletal pose sampling. Weighted joints and bone visibility are not
  fully implemented.
- `progress/shineeng.json`: implementation status and verification limits;
  update it when porting original behavior.
- `../NMG/HTT/Data/models/<weapon>/`: dedicated viewmodel `.smd`, `.sma` and
  `.sms` assets. The separate `models/hands/` meshes are player attachments.
  Shipped weapon scripts specify a nominal `FrameTime` of `0.033` seconds.
- `../NMG/HTT/Data/Effectors/EQU.ses`: weapon material definitions.

Native uses dedicated first-person meshes with per-bone base materials and
samples standing and firing frames. The chrome effect is an approximate
20%-alpha sphere-map pass with flat triangle normals. Placement uses a
horizontal-FOV-derived drop, but original `v_Gun_X/Y/Z`, lighting, additional
material effects, muzzle flashes and overall visual parity are not fully
implemented or verified. The renderer falls back to the attachment mesh when a
dedicated viewmodel cannot be loaded.

## Cadence and descriptors

The following are **current native intervals**, in seconds, not measured
original rates. They use the static descriptor/event observations and nominal
asset frame time. Actual cadence is also affected by the native update loop:
only one shot is emitted per update and cooldown overshoot is discarded.

| Weapon | Native interval | Standing frame | Firing frames | Static basis / caveat |
|---|---:|---:|---:|---|
| Pistol | 0.330 | 50 | 50–60 | Fire event frame 51; completion restores standing. |
| MachineGun | 0.1485 | 20 | 20–23 startup, 31–45 loop, 24–30 release | Native approximates these poses independently of shots, including a loop timing multiplier. Original events include 21, 31, 34, 37, 40, 43; exact event and release timing remain unmodeled. |
| Shotgun | 0.495 minimum | 150 | 20–35 | With remaining ammunition, native waits for its additional pump cycle before firing again. |
| Grenade Launcher | 0.891 minimum | 100 | 20–30 | Native follows with frames 70–87, and plays reload sound only if ammo remains; timing is approximate. |
| Rifle | 2.2968 | 60 | 20–25 | Native approximates post-fire 59–61 using default `w_rifle_delay` 2.12; timing and sound remain unverified. |
| Rocket Launcher | 0.660 | 75 | 20–75 | Frame 40 callback writes the ready-like weapon state; permitting a new shot there is an inference. |
| HyperBlaster | Frame events | 20 | 23–33 startup, 34–46 loop, 170–200 stop | Native dispatches shots at loop frames 34, 37, 40, 43 and 46. Loop re-entry and visual sampling are approximations; timing remains runtime-unverified. |
| Elektra | 0.033 | 101 | 20–30 startup, 30–50 loop | Native approximates startup and looping pose independently of repeated damage ticks. Damage and ammo behavior are not faithfully modeled; sound is an approximate single loop. |
| Sonic | 1.320 | 101 | 20–60 | Fire event at frame 32; frame 35 invokes a sound callback; completion restores standing. |

Important Ghidra data addresses: pistol fire `0x10190de8`, machine-gun loop
`0x10190978`, shotgun fire `0x10190b48` and pump `0x10190b70`, grenade
post-fire `0x10190a88`, rifle post-fire `0x10190c58`, rocket ready-like event
callback `0x1011cea0`, HyperBlaster event table `0x10190ed8`, Elektra event
table `0x101910f8`, and Sonic fire `0x10191008`. These are static findings;
descriptor ranges alone do not prove exact wall-clock intervals.

## Shotgun status

The original firing descriptor has frames 20–35; its completion callback at
`0x1011c8f0` checks ammunition. If ammunition remains, it plays
`weapon/shotgun/shotgun_reload.wav` and selects frames 70–115, multiplying an
action timing field by 0.8. Otherwise it selects standing. Native approximates
this transition, including the already-scheduled first reload frame, and plays
the reload sound when its animation clock crosses the boundary. Switching
weapons clears the animation. Native applies damage and the firing sound
immediately on input rather than at the original frame-22 event.

`shotgun_reload_moves_rendered_mesh_vertices_when_available` verifies actual
submitted mesh vertices move in the pump pose. The sound test checks boundary
crossing and that the WAV loads; it does **not** verify audible playback.

## Grenade launcher status

The original completion callback at `0x1011c520` always dispatches post-fire
frames 70–87; it plays `weapon/gl/reload.wav` only when ammunition remains.
Native approximates both transitions with the asset frame time and keeps the
cycle from being interrupted by the next shot. Damage, projectile launch and
the shot sound still happen immediately, not at the original frame-21 event.
Frame-boundary and asset-loading tests and a rendered-vertex test do not verify
in-game timing, animation visibility or audible playback.

## Rifle status

The original completion callback at `0x1011cb70` dispatches frames 59–61 and
multiplies an action timing field by `30 * w_rifle_delay`. Native approximates
the first post-fire frame at normal speed and the second at the scaled speed,
with the default delay 2.12. This is not a full descriptor state machine:
configurable delay, original fire-event timing and runtime behavior remain
unverified. The asset `weapon/rifle/reload.wav` exists, but no sound trigger
was established in the inspected completion callbacks, so native does not
play it speculatively.

## HyperBlaster projectile

The original shot event spawns a `CS_Blaster_Sell_Object`. Its initialization
normalizes its direction and scales it by `w_blaster_speed`, whose DLL default
is 1400 units/second; native now uses that default. The touch handler reads
`w_hyperblaster_damage`: the DLL default is 8, while the shipped Single, DM,
Team and CTF Arcade profiles set 17 and their Tactical profiles set 75.
Native now uses the shipped Arcade value 17 for projectile hits. Native does
not yet select or apply those rule profiles or configuration overrides, nor
does it implement the original knockback and damage modifiers. Projectile
visuals and runtime parity remain unverified.

The fire callback at `0x1011d460` projects `(0, 0, viewheight - 8)` from
the player origin, adds six units along the unadjusted view-right vector,
and supplies the resulting point to the projectile factory. Its initializer
rounds each coordinate to a whole unit. Native now follows this default-view
placement instead of starting 16 units ahead of the eye. The original also has
a conditional screen-position aiming adjustment; that mode, special player
states, muzzle clearance and observed runtime placement are not verified.

At `0x1005e4b0` the original initializes its symmetric collision bounds to
half `w_missile_size`: the DLL default is 4 and the shipped Arcade profiles
set 8. The clearer entity typing also shows `bSolid_type = 2`, and the touch
handler checks for a living damageable entity. Native sweeps an 8-unit box
against both world geometry and approximate standing bot bounds, selecting the
nearest bot only when it is strictly before the first world impact. This avoids
endpoint tunneling and center-ray misses. Moving/curved geometry uses the native
approximate trace, world trace failures fall back to a sampled center ray, and
rules/config overrides are not applied. Exact actor collision and runtime parity
remain unverified.

The initializer schedules a think for server time + 60 seconds. The blaster's
vtable think slot at `0x10157998` points to a thunk at `0x1005e670`, which
dispatches its detonation slot to `0x1005e770`. That routine emits temporary
event `0x28`, marks the projectile removed and calls radius damage with a
20-unit radius; the effective damage value is not established. Native now
expires the shot at 60 seconds, tracing its last partial movement before
displaying its generic impact effect. It does not implement the original
event visuals or uncertain radius damage. Exact scheduler ordering is unverified.

## Known gaps and next steps

1. Compare the original and native in a staged game copy, with display and
   audio available. Record first-shot latency and shot timestamps while holding
   and tapping fire, release/repress behavior, empty-ammo behavior, switching
   mid-cycle, shotgun pump visibility and audio, and each weapon's full cycle.
   Compare the supplied `screenshots/Enter_1_Native.jpg` and
   `screenshots/Archaic_Skybox_OG.jpg` as visual context, not proof of parity.
2. Replace the single generic cooldown and restarted fire-animation clock with
   per-weapon state machines driven by the original descriptors and events.
   Native currently compresses long non-shotgun tracks to fit its estimated
   firing interval for other tracks; this is explicitly not original behavior. Preserve
   frame-event ordering and handle large frame deltas without losing events.
3. Implement original automatic-weapon startup/loop/release, rifle event
    timing and any confirmed reload sound, and switch animations. Investigate the rocket
    frame-40 state and HyperBlaster loop boundary with runtime evidence.
   MachineGun currently starts an approximate 24–30 release immediately on
   trigger release or empty ammo; a new shot interrupts it. The original
   dispatches that action when a fire flag clears in state 2. Rapid taps,
   empty-ammo behavior and release interruption still require runtime comparison.
   HyperBlaster starts its 23–33 opening action before firing; loop-frame
   events trigger shots at 34, 37, 40, 43 and 46 rather than a fixed cooldown.
   Release during startup waits for completion before starting the stop action,
   consistent with the static state-machine branch; switching cancels it.
   Loop re-entry is update-quantized and the viewmodel follows that re-entry.
   Compare event timing and short presses against the original runtime.
   HyperBlaster approximates its 170–200 stop action on release or a shot event
   with empty ammo, interruptible by a new startup. Native plays `start_1.wav` and
   `stop.wav` once at those approximate transitions and keeps a managed
   `rotate.wav` loop while the firing action is active. The original sets the
   rotation sound id at loop entry and clears it on stop. Timing, mixing and
   audible playback of these sounds remain unverified.
4. Model Elektra as a continuous beam with verified damage/ammo/sound semantics,
   not simply repeated 26-damage hits. Native uses one looping audio stream
   during held fire and stops it on release, empty ammo, switching, pause or
   match end. Its viewmodel plays approximate startup and held-loop poses;
   firing still begins immediately. Native approximates release frames 50–60
   on trigger release or empty ammo; a new shot interrupts this action.
   Original interruption behavior, timing and audible playback remain unverified. Audit
   all other damage, spread, projectile and ammunition values separately; their
   current native defaults are not validated by cadence work.
5. Improve first-person lighting, muzzle flash and material handling; verify
   model orientation, placement, FOV, pose interpolation and textures in-game.
   Save newly supported findings in Ghidra and update the progress manifest.

## Validation and milestones

As of commit `a02a19e`, 426 library tests, the native launch test, 11
progress-report tests, Linux `ShineNative` and both Windows release builds
passed. These tests are not visual, audio or original-runtime parity tests.
Several asset/binary tests skip when their input is absent. Run from
`shine-rust/`:

```sh
SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib
cargo test --test native_launch
python3 scripts/test-progress-report.py
cargo build --release --bin ShineNative
cargo build --release --bin Shine --target i686-pc-windows-gnu
cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu
```

Relevant milestones: `76bf3b9` dedicated viewmodels, `ba0f1f7` standing/fire
pose sampling, `77bf510` chrome approximation, `b032b2f` compressed
rapid-fire tracks, `3c52163` shotgun pump and reload sound, and `a02a19e`
descriptor-derived cadence estimates. Preserve unrelated work and use a
separate staged copy rather than modifying the original installation.
