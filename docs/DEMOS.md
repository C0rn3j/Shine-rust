# Demos in ShineNative

An `.sdm` demo stores recorded game messages. Playback reconstructs the
scene using the installed maps, models, textures and sounds. See
[SDM file format](file-formats/SDM.md) for record framing, snapshot deltas,
entity fields and event encoding, and
[First-person viewmodels, fire effects & dynamic lights](FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md)
for the RE notes behind muzzle flashes, shell casing RNG, and dynamic lights.

## Play, record and inspect

Place recordings in `Data/Demos/`. In **Demos**, select a file and press
**Play**. The arrows scroll past the first nine entries. **Timedemo** runs
the fixed-step benchmark. Hold **Tab** to see recorded standings.
**Escape** returns to the menu.

| Native console command | Effect |
|---|---|
| `play enter-sp-2bots` | Play from `Data/Demos/` at normal speed. |
| `timedemo enter-sp-2bots` | Advance 50 ms of recorded time per rendered frame and report elapsed time and FPS. |
| `playdemo <path>` | Play a file by explicit path. |
| `record <name> [map]` | Start recording on the current map, or load the specified map first. |
| `stop` | Finish the recording and refresh the demo list. |

`play`, `timedemo` and `record` accept names with or without `.sdm`.
**Use a new name when recording:** an existing file is overwritten.
The [native recorder](../src/engine/demo.rs) writes a minimal map context
and samples elapsed time, player position, view angles and view height.
Its snapshots omit other actors, combat events and sound messages.

Run shell commands in this document from `shine-rust/`. To inspect a
recording without opening an SDL window:

```sh
cargo run --release --bin ShineNative -- --inspect-demo demos/enter-sp-2bots.sdm
```

The inspector reports record counts, map and model information, player
names, snapshot times, object counts, model and event IDs, weapon-fire
counts and stat ranges. A decoding error produces a nonzero exit status;
any statistics printed in that case cover only the decoded prefix.

## Playback timing and camera

The [player](../src/engine/demo.rs) uses snapshot server timestamps.
Empty records delimit receive batches and have no fixed duration.
Normal playback advances by elapsed time. Timedemo advances independently
of rendering speed. Its FPS measurement starts after initial map loading
and includes rendering and buffer swaps. The final pose is presented even
when the stop record arrives in the same update.

For zero-based presentation `n`, ShineNative computes the timedemo clock
in seconds as `(n + 1).mul_add(0.05_f32, base)` using a floating-point
frame counter and a single rounding step. It takes `base` from the first
nonzero snapshot sequence with flag bit 0 clear. Sequence-zero events
still play. This base selection is inferred from `enter-sp-2bots.sdm`.

| Event in `enter-sp-2bots.sdm` | Server or client time (s) |
|---|---:|
| First snapshot, sequence 0 | 1.0000000 |
| Sequence 1, timedemo base | 1.0166672 |
| Active snapshot at first presentation | 1.0500017 |
| First displayed frame, original counter 1 | 1.0666672 |
| Last snapshot | 398.56296 |

The formula matches all 1,001 original client timestamps captured through
frame 1000. The native headless test delivers all 27,533 snapshots by
frame 7950. This count describes native playback of this recording.

The [snapshot interpolator](../src/engine/demo/snapshot.rs) uses the next
snapshot for positions and shortest-arc angles. Visibility, HUD state and
events come from snapshots already due. A jump of 256 units or more holds
the current pose until the next snapshot. Camera interpolation also stops
on client changes and transitions into or out of `PM_DEAD`; entity
interpolation stops on type or model changes.

Native yaw zero faces +Y. Camera yaw is recorded yaw minus 90°. Negative
pitch looks up, positive looks down. [First-person motion](../src/frontend/sdl3_window/view_motion.rs)
adds velocity tilt, stride bob, directional damage and landing spring
motion to the interpolated pose. Demo playback uses the recorded velocity
and wrapping bob counter. Live gameplay also applies prediction corrections
to the spring. The camera offsets leave live aiming input unchanged.
Map animations use time since the first snapshot, capped at the last
snapshot. The FPS display and console notifications use real time.

## What playback reproduces

ShineNative skips local gameplay and AI during playback. Recorded entities
replace map preview bots and pickups.

- **Actors:** Player models use skeletal animation and attach held weapons
  to the `Weapon` bone when available. Locomotion is inferred from motion
  between rendered poses, so frame cadence can affect animation. Other
  models use rigid poses. Missing meshes can appear as colored boxes.
- **Doors and lifts:** Type 8 objects identify map brushes through inline
  model names such as `*13`. Playback evaluates the recorded motion at
  presentation time, independently of local triggers or player physics.
  In `enter-sp-2bots`, `*2` and `*3` slide apart by 82 units each.
  The elevator (`*13`) rises 182 units and is at the top at frame 740.
  The map defines this elevator as a vertically moving `func_door`.
- **Combat:** Recorded fire events drive local weapon animations, remote
  firing poses and muzzle flashes. Dedicated first-person viewmodels render
  their zero-vertex `PolyBlend` flash bone effector (e.g. `machinegunFlash`)
  while the flash is active. Local MachineGun demo playback mirrors
  `BuildTempClientPlayerModelState` / `ThinkWeaponMachineGun` (`0x10016190` /
  `0x1011c0e0`): attack input pulses only on the frame `SNAP_EVENT_WEAPON_FIRE`
  (`72`) arrives, `FireStart` transitions through `FireLoop` before
  `StopMachineGunFireAnim`, mid-`Stop` shots are ignored for the viewmodel and
  132 ms flash window, and `ClientQueueWeaponModelAndEffect` (`0x100149b0`)
  still emits the muzzle dlight at the view origin on the arrival frame
  (other weapons keep the 60 ms local flash window; remote actors use 132 ms).
  Fire events do not generate extra shots, sounds or ammo changes. `PM_DEAD`
  hides the local weapon. Dead actors can play a death action; separate bodies
  hold a final pose. Note: on `enter-sp-2bots` frames 462 and 468, the floor
  dlight pass in `render_dynamic_lights` is still brighter than the original
  even when the gun lighting matches (`462` gun MAE 0.251 vs floor MAE 7.869);
  the muzzle dlight radius also still uses a time-based pulse instead of
  `rand() & 0x31`.
- **Impacts:** Recorded bullet and machine-gun hits share gameplay's
  decal rotation and `smokeGrey` / `partGrey` selection. Smoke and sparks
  start 0.2 units above the surface even when marks are off.
  Grenade, rocket and blaster hits use native explosions
  and decals. Blood and oil sprays and splatters respect the blood setting.
  Playback checks each delivered snapshot, even when several arrive in
  one frame. Particle variation and splatter sizes approximate the DLL.
- **HUD:** Localized pickup names stack immediately at the top left.
  The lower icon has a separate two-second timer and one pending slot.
  Simple-item textures use power-of-two dimensions before mipmapping.
  The lower-left panel displays health, armor, ammo and slots
  1–9. The owned-weapon mask (`stats[7]`) lights each available slot.
  The active weapon (`stats[2]`) selects an [ammo tag](WEAPONS.md);
  both pistol and machine gun show the bullet reserve (`ammo[3]`).
  Low counts blink in red on a wall clock. The portrait uses the local
  player-state model index and the team frame from `Interface/iface`.
  The upper-right digits use the current snapshot's personal score,
  team scores and limits from the game context and server-variable updates.
- **Scoreboard:** Tab or match flag `0x01` displays named slots in
  descending score order, with recorded ping converted to milliseconds.
  Time shows elapsed minutes and seconds since the recorded slot start.
  The original AI/status column and mission screens are missing.
- **Messages:** Console notices expand `$name$` through
  `Strings.ini` in the bitmap font's byte encoding. Commands `0x14` and
  `0x15` replace the top-center message for `scr_centertime` or the
  recorded duration, measured on the demo clock. Recorded console commands
  and help requests are decoded but never executed.
- **Audio:** Named and indexed sounds play as non-spatial PCM WAV
  one-shots with approximate volume. Missing files are silent. Looping,
  spatialization and sound-control commands are unsupported.

## Original vs native screenshot comparison (Linux)

[compare-demo.py](../scripts/compare-demo.py) plays the same recording
through the original game DLLs under Wine and the native SDL/OpenGL
frontend. It saves the selected frames and measures differences. Use
trusted recordings because the original game parser processes the input.

### Requirements and command

- Python 3.11+ with Pillow, Wine with 32-bit OpenGL, Mesa software GL,
  SDL3, `xvfb-run`, `xauth` and GNU `timeout`.
- A native Linux Rust toolchain plus the `i686-pc-windows-gnu` Rust
  target and corresponding MinGW linker.
- `../NMG/HTT/Bin/` including `Shine.ini`, `../NMG/HTT/Data/`, and the
  selected `../Bin/ShineEng.dll` and `../Bin/RendOGL.dll`.

Choose a **new output directory** for each run. This example checks
the first presentation, a teleport and later scenes with actors:

```sh
python3 scripts/compare-demo.py \
  --demo enter-sp-2bots --frames 0,30,50,660,740,1000 \
  --width 1280 --height 720 --mode both --backend legacy \
  --preset all --repeat --max-time-ms 0 --max-snapshot-ms 0 --out comparison-720p
```

Open `comparison-720p/high/report.html` or the corresponding `medium` and
`low` reports. `--preset all` builds once and stages a fresh copy for each
preset. For a single preset, use `--preset low`, `--preset medium` or
`--preset high` and open `comparison-720p/report.html`.

[The shared settings table](../scripts/demo_presets.py) writes all 24 advanced
graphics settings to the staged original `Shine.ini` and native `Shine.toml`.
Low uses reduced textures, low world detail and minimal effects. Medium adds
full-resolution textures, lighting, fog, portals, particles and coronas. High
adds high world, fog and sky detail, bump mapping, detail textures, enhanced
shadows, trees, hardware lights, trilinear and anisotropic filtering. All
three use mipmapping and disable texture compression. These are comparison
profiles. A scene can lack an effect, and a renderer can ignore an option;
the scores alone cannot verify each setting in isolation.

For a shorter run, omit `--frames`,
`--width` and `--height` to sample frames 0, 30 and 50 at 800×600.
Without `--preset`, the original inherits its installed graphics settings
and native uses desktop defaults. In that mode `--coronas 1` (default) or
`--coronas 0` sets the same lamp glow option in both. Fade is always 8.

The comparison launches each original run with `SHINE_DETERMINISTIC_RNG=lcg:1`
and `SHINE_RENDERER_RNG=1`. ShineEng and RendOGL share a seeded MSVC sequence
and ignore time-based reseeding. The launcher checks both DLL hashes and
import targets; the comparison requires fresh installation messages for both.
Set `SHINE_TRACE_DEMO_RNG=1` during original capture to log the cumulative
draw count at each swap in `shine-rust.log` and on the comparison script's
standard error stream. Native scripted sprays share
a map-local MSVC stream seeded with 1. Playback with a recorded effect table
accounts for the reference run's renderer lookup tables, track selection,
intermission view selection (when candidates exist), and spawn media choices.
The track-selection draw assumes the original's multi-track branch was taken.
Other engine calls, additional effectors and prior maps can change the sequence.

The jump to the corridor at frame 29 in `enter-sp-2bots` is a player spawn:
the local persistent counter at index 5 changes. The green sprites come
from `player_spawn.ses` and appear even on Low. The initial intermission
selects spawn media without displaying the burst. The later burst follows
the interpolated player. A teleport flag change triggers `tele_out`.

The scripted `Teleporter` shares the particle random stream with sparks,
smoke, steam and fire. Playback suspends unsubmitted pools and reuses them
when another pad submits the same effect. On Medium at 20 Hz with seed 1,
spray draw positions matched through frame 461, including the exit at 314.
The first observed difference at 462 was a casing collision sound selection
one frame late. Later combat can still shift the sequence.

`--demo` accepts a file path or a basename in `demos/`. Frame numbers
count presentations from zero. Every intermediate frame runs, so late
samples take longer. `--timeout` defaults to 300 seconds per process.

The script builds the Windows launcher and native release library test
executable. `--prebuilt SHINE_EXE LIB_TEST` reuses the two paths printed
by the build. `LIB_TEST` is the `cargo test --release --lib --no-run`
executable containing the capture driver. The regular `ShineNative`
executable lacks that driver. `--backend modern` selects the other native
OpenGL backend.

### What each comparison measures

| Report row | Inputs to the comparison run | What to check |
|---|---|---|
| `playback` | Native timedemo clock, camera, snapshot selection and unified 90° horizontal FOV. | Clock drift, snapshot choice, camera motion and the resulting image. |
| `render` | Original client time, eye, yaw, pitch, roll and vertical FOV supplied to native playback every frame. | Remaining differences in entities, animation, HUD, effects and rendering. |
| `repeat` | A second original run, enabled with `--repeat`. | How much the original images vary under the same settings. |

`--mode both` runs `playback` and `render` independently. Select either
one with `--mode playback` or `--mode render`.

The measured original projection spans 90° horizontally. The corresponding
vertical angle is `2 × atan(height / width)` converted to degrees:
**58.716° at 1280×720** and **73.740° at 800×600**. ShineNative now uses
this same horizontal FOV model everywhere via `src/renderer/projection.rs`
(default **90° horizontal**, range `50–120°`), without a playback-test
override. Render mode passes the original vertical angle and aspect directly.

### Reading the results

Each HTML row shows the original, the comparison image and the absolute
RGB difference, left to right. Click an image for full resolution.
`frame-000030/`, for example, contains the PNGs, side-by-side images,
difference images and `metadata.json` for frame 30.

- `report.json` records the demo SHA-256, backend, dimensions and sampled
  results. **MAE** is the mean absolute difference over all RGB channels
  and pixels, from 0 to 255. Lower is closer. The report also counts pixels
  with any RGB change and gives the largest channel difference. Alpha is
  ignored.
- `original-trace.json` and optional `repeat-trace.json` contain every
  original presentation through the last requested frame. `camera` is
  `[x, y, z, native yaw, pitch, roll, vertical FOV]` in world units and
  degrees. The trace retains forward/up vectors and projection scales.
- Compare `time` and `snapshot_time` separately. The former is the client
  clock; the latter identifies the active snapshot's time. The original
  `staged_sequence` can include lookahead. Signed deltas are comparison
  minus original. Eye distance is in world units.

Check `repeat` before setting pixel limits. Repeated original runs can
have identical camera positions and clocks while their pixels differ.
For before/after measurements, compare both native images against the
same saved `original.png` at each frame.

`--max-mae N`, `--max-time-ms N` and `--max-snapshot-ms N` fail the run
after writing the report if any selected native frame exceeds the RGB,
absolute client-clock or absolute snapshot-time limit. With no thresholds,
differences are reported without failing the run. Missing frames, blank
captures, invalid metadata and failed processes are errors.

At 800×600, medium, Legacy GL, `enter-sp-2bots` frames 0, 30, 50, 660
and 740 matched the original eye position, client clock and active snapshot
time. Absolute pitch and roll errors were below 0.000004°. Frame 660
playback RGB MAE was 3.446 (17.699 before camera motion). These checks
cover the sampled demo poses only.

### How capture works

The script copies the installation and selected DLLs into a temporary
directory, stages the recording as `Data/Demos/compare.sdm`, and uses
an isolated Wine prefix, home directory and Xvfb displays. It requests
windowed rendering, gamma 1.0 and software GL. The installed files and
user settings remain unchanged.

The [launcher capture](../src/win32_bridge/demo_capture.rs) runs
`timedemo compare` with `SHINE_FIXED_DT=0.05`. It checks the module
hashes and renderer vtable entry before installing an in-memory hook.
It reads the framebuffer immediately before the original end-frame swap.
The [native capture driver](../src/frontend/sdl3_window/demo_capture.rs)
reads after flushing the GL backend and before the SDL swap. Both captures
exclude desktop gamma ramps and audio.

## Other checks

| Command | Coverage |
|---|---|
| `cargo test --lib timedemo_reaches_supplied_final_pose_when_available` | Headless timing, snapshot delivery, events and final pose. Requires `demos/enter-sp-2bots.sdm` for the assertions to run. |
| `python3 scripts/test-demo-playback.py` | Staged menu and console playback, OpenGL swaps, actor and weapon animation, Escape and error handling on both native backends. Uses `SHINE_TEST_DATA_DIRECTORY` or `../NMG/HTT/Data`. |
| `python3 scripts/test-compare-demo.py` | Comparison math, image processing and regression limits without launching the game. |
