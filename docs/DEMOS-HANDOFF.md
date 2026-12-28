# Original demo playback handoff

## Status

**Experimental camera, HUD, `.smd` entity rendering, weapon viewmodel, and partial audio playback is implemented; full playback is not.**
Place `.sdm` files in `Data/Demos`, select a filename in the Demos menu
(`^`/`v` scroll past nine entries), then press Play. Escape returns to the menu.
The native console accepts `play <name>` and `timedemo <name>` relative to
`Data/Demos` with an optional `.sdm` extension, or `playdemo <path>` for
an explicit file path.

Normal playback uses elapsed time. The Timedemo checkbox and `timedemo`
command sample at `(frame + 1).mul_add(0.05_f32, base)` seconds, starting
at frame zero. The inferred base is the first nonzero sequence with flag
bit 0 clear. Sequence zero still delivers its events. Each rendered frame
advances 50 ms of recorded time regardless
of real frame duration. The FPS timer starts after initial map loading,
before preparing the first pose. It includes rendering and swap time.
The last pose gets a frame even if the stop record arrives in the same update.
Map rendering and rotators use seconds since the first snapshot, capped at
the final snapshot when playback overshoots EOF. This keeps menu dwell time
out of procedural textures and animated surfaces. Stateful effects may still
depend on how often they are stepped. Console notifications and FPS use real
time. Local movement updates are skipped during demo playback.
Other recordings and the original client's final frame count remain unverified.
`timedemo_reaches_supplied_final_pose_when_available` samples the supplied
recording from 1.0 through 398.56296 seconds. It checks all 27,533 snapshots
are delivered by tick 7,950 and that the camera stays finite at each tick.
This headless test exercises the player without SDL or rendering.

### Original vs native frame comparison (Linux)

Run from `shine-rust/` with a **new output directory**:

```sh
TMPDIR=/tmp/opencode python3 scripts/compare-demo.py \
  --demo enter-sp-2bots --frames 0,30,50 --repeat --out /tmp/opencode/demo-report
```

Open `report.html` there. `report.json` includes the SDM SHA-256, dimensions,
native backend and all sampled metrics. Each frame has lossless PNGs, side-by-side
images, absolute RGB differences and `metadata.json`. The report measures
changed pixels, maximum channel error (JSON), mean absolute channel error
on 0–255 values, and camera and time differences (comparison minus original).
Alpha is ignored. Every intermediate frame runs. Frame 0 is the first
active timedemo presentation with a snapshot; it need not have DLL counter 0.

* `--mode playback`: native advances by its own timedemo clock and uses
  its own camera. Only the test projection assumes 90° horizontal FOV:
  vertical FOV = `degrees(2 * atan(height / width))`, within the native
  50–120° range. Normal ShineNative still defaults to 75° vertical. Compare
  ordinals, active snapshot timestamps and camera deltas to find drift.
* `--mode render`: advance native to each recorded original client time
  and substitute its eye position, yaw, pitch, roll and vertical FOV. This
  still uses native entities, animation, HUD, map effects and game assets.
  Camera matching alone cannot isolate every rasterization difference.
* Default `--mode both` runs each independently. `--repeat` adds a second
  original run to measure noise from timers, effects and overlays.

`--demo` accepts a path or a basename in `demos/`. Use trusted recordings:
the original parser runs under Wine. Options include `--backend modern`
(default legacy), `--width 800 --height 600`, and `--timeout 300` seconds
per process. Raise the timeout for late frames. `--max-mae` (0–255 RGB
scale) and `--max-time-ms` (absolute clock difference) optionally fail
after writing the report if any selected native frame exceeds a limit.
By default differences are measurements;
missing frames, blank captures, invalid dimensions and process failures
fail the run. Use `python3 scripts/test-compare-demo.py` for math/file tests.

Requires Python 3.11+ with Pillow, Wine with 32-bit OpenGL, `xvfb-run`, `xauth`,
`timeout`, SDL3, Mesa software GL and the Linux and i686 Windows Rust build
toolchains. The script builds the Windows launcher and native release test
driver, copies `../NMG/HTT` assets and selected `../Bin` DLLs to a temporary
stage, uses a private Wine prefix and X display, and requests windowed
gamma 1.0. No user settings or original DLL files are edited.
To repeat without rebuilding, pass `--prebuilt SHINE_EXE LIB_TEST` with
the two executable paths printed by the build. The second is the native
library test executable, not the normal `ShineNative` binary.

The launcher uses `SHINE_STARTUP_CMDS=timedemo compare`, `SHINE_FIXED_DT=0.05`
and `SHINE_CAPTURE_DEMO_FRAMES` on the existing clock hook. Both module
hashes and the relocated `RendOGL` vtable slot at RVA `0x95110` are checked
before the in-memory change. Readback precedes `EndOpenGLFrameAndSwapBuffers`
(`0x20057900`); the original method still presents the frame. The launcher
exits after the last requested swap. The native test reads after flushing
the GL backend and before SDL swap. Desktop gamma ramps are outside both
captures.

`original-trace.json` records every sampled DLL frame. `camera` is
`[x,y,z,native yaw,pitch,roll,vertical FOV]` in world units and degrees.
ShineNative, SDM view angles and comparison traces use negative pitch
looking up and positive looking down (`forward.z = -sin(pitch)`). Pass
SDM pitch through without sign inversion, then apply first-person motion
in `view_motion.rs`. The native world view uses `glRotatef(pitch, X)`.
For `--render-snapshot --shots` or original-camera traces saved with
`a442d8e`, negate the old pitch once to preserve the same view.
Angles come from `OGLViewState` forward/up and projection scales; the
original vectors and scales are retained. The original staged sequence
counter can include lookahead; compare `snapshot_time` from the active
snapshot with native `snapshot_time` before interpreting sequence numbers.
On the supplied recording at 800×600, the first observed DLL counter was
1, client time 1.0666672 s and active snapshot time 1.0500017 s. Sequence
zero is at 1.0 s and sequence one at 1.0166672 s. Rounding just once
matches all 1,001 traced client times through frame 1000. At 1280×720
the measured projection scales imply 90° horizontal and 58.716° vertical
(73.740° vertical at 800×600). With `--max-time-ms 0` the six samples
above matched both clocks and active snapshot times. Frame 30 now matches
the original eye across the teleport; frame 660 still differs by 4.66 units
and 5.30° pitch. Repeated original captures had identical sampled clocks and
eyes but different pixels. Check the `repeat` rows before setting limits.

### Staged frontend check (Linux)

From `shine-rust`, run `python3 scripts/test-demo-playback.py` with SDL3,
Mesa software GL, `xvfb-run`, `xauth` and `timeout` installed. It copies
assets from `../NMG/HTT/Data` (override with `SHINE_TEST_DATA_DIRECTORY`)
and the local `demos/enter-sp-2bots.sdm` into a temporary directory.
The test exercises both legacy and modern GL with dummy audio. It calls menu
and console handlers, swaps frames, checks GL errors and sends Escape through
SDL. It checks two local shots in one update, a falling actor and a separate
unarmed body around 38–40 s, then looks for changing finite
skinned vertices on the same actor near 51 s, a valid weapon bone index
and a remote firing pose with muzzle flash. Synthetic recordings cover
a single pose, two timedemo frames (interpolated midpoint and endpoint),
and a truncated stop record after map loading.
It does not compare pixels or sound with the original client.

### Rendering coverage

The map and camera follow decoded snapshots, paced by snapshot server time with
linear position and shortest-arc angle interpolation between consecutive
snapshots. `DemoPlayer::frame` borrows the next queued snapshot without
delivering it. The latest due snapshot controls visibility and HUD stats.
Camera and entity motion hold at the current pose for jumps of 256 units or
more, client changes (camera), or type/model changes (entities). This
pacing and the raw camera conversion are approximations, not verified against
the original. Static map previews (`bots` and `pickups`) are cleared when
loading a demo map. Recorded snapshot entities are rendered in `LoadedMap`'s
Pass 5b (before the weapon viewmodel depth clear) using cached `.smd` meshes
and skin textures loaded on demand from `Data/models/` (with map lightgrid
lighting and color-coded oriented boxes as fallback if a model is missing).
Type 2 entities using `players/*.smd` now use the native player skeleton
and action controller, with a held weapon attached to the `Weapon` bone
when available. Each actor has its own animation state even when meshes
are shared. Other models and failed poses use rigid previews.

The sample first shows nonzero type 2 models at server time 33.623978:
465 uses `ron` (49) and 462 uses `baster` (50). Actor 465 changes weapon
from 0 to 2 at 50.941257. The staged test samples motion near 51 seconds.
The controller infers grounded locomotion from consecutive rendered positions
and uses recorded yaw and weapon. It resets on disappearance, model or spawn
count changes, jumps of at least 256 units, and gaps over 250 ms. These
thresholds are native heuristics. Frame cadence can affect the poses.
Aim, crouch, jump, swimming and team skin selection still need
recorded-state mapping.

[Recorded deaths](file-formats/SDM.md#death-and-body-snapshots) suppress
the local viewmodel during `PM_DEAD` and prevent camera interpolation
across entry and exit. The camera still follows recorded eyes and angles.
Dead type 2 actors play a full-body action from the first observed death
event, with no held weapon. Type 0 bodies and actors first seen dead
without an event hold a final pose. Missing or invalid variants default
to abdomen hit. Model index zero stays hidden. Death camera placement,
gibs and exact action selection remain unverified.

The HUD displays recorded health (`aStats[0]`), armor (`aStats[4]`),
active weapon (`aStats[2]`), ammo, and entity count; recorded player names,
scores, teams, and text messages are tracked.

[Recorded fire events](file-formats/SDM.md#weapon-fire-events) drive
the viewmodel's existing firing and reload tracks and remote upper-body
firing poses. The native renderer uses 60 ms local and 132 ms remote flash
windows. Automatic weapons keep the viewmodel loop going across gaps under
200 ms. The shot timestamp starts the animation; original wind-up, release,
recoil and reload timing remain unverified. A frame crossing several shots
shows the newest one. No local projectiles, extra sounds or ammo changes
are generated from these events.

Named and indexed
recorded sound commands play through SDL as non-spatial PCM WAV one-shots with
approximate volume. Sound controls, looping and spatialization are not
reproduced. Missing WAVs are silent; the supplied recording references
`Music/MyMus.wav`, absent from the extracted game assets. The frontend does not
run local gameplay or AI during playback. Playback errors return to the menu.

Inspect an SDM without starting SDL or the game:

```sh
cargo run --release --bin ShineNative -- --inspect-demo demos/enter-sp-2bots.sdm
```

The inspector reads a file incrementally, preserves empty records, rejects
truncation and message lengths above 8192, and reports framing counts, context
metadata, model list, player names, snapshot count/time range, max simultaneous
objects, separate `(eCLOBType, ModIndex)` and `(eCLOBType, eEvent)` pairs,
local and per-object fire counts grouped by weapon, and player stat ranges.
An error decoding commands now returns a failure exit status even when
all record lengths are valid. Statistics printed before this error cover
only the decoded prefix. The inspector does not verify
message contents against an original runtime oracle or render anything. The
supplied file ends with a one-byte record, so short records must be preserved
despite the original reader's ten-byte network-header reads.

## Evidence

Static inspection used the existing Ghidra `/ShineEng.dll` project program,
whose recorded executable path and SHA-256 match the selected `Bin/ShineEng.dll`
baseline `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
These are static observations, not a runtime recording or proof of behavior for
other versions:

* `ClientPlayDemoCommand` (`1001b790`) opens the SDM and reads one four-byte
  initial word before allocating a network connection. Its meaning is unknown.
* `ClientReceiveNetworkOrDemoMessage` (`1001b090`) reads a four-byte length,
  returns without processing a zero length, and otherwise reads that many bytes.
  It rejects lengths whose signed interpretation exceeds `0x2000`; the native
  reader deliberately also rejects negative lengths and truncated data.
  The original then consumes two 32-bit values and a 16-bit value from the
  message buffer before handing the remainder to its ordinary client parser.
* `ClientWriteDemoMessage` (`1001b020`) writes a length and message bytes.
  The byte-order conversion is indirect in the DLL; little-endian lengths are
  directly corroborated by the supplied file, not yet by cross-version tests.
* `ClientStopDemoRecording` (`1001b220`) writes a one-byte record containing
  opcode 2 before closing. The playback reader's unconditional network-header
  reads set overflow for this short record; how the original handles it at
  runtime remains unverified. It is not safe to treat arbitrary short records
  as ordinary network packets.
* `CClientParse_mfParseServerMessage` (`1001edd0`) handles opcodes 0x18 and
  0x19 by accumulating signed-16-bit-length fragments, with 0x19 appending the
  completed data to the **end** of the current incoming message. Commands
  already following the final fragment therefore precede the reassembled
  commands. The native `FragmentAssembler` bounds assembled data to 8192
  bytes as a conservative implementation limit, not a verified format limit.
* `NetworkMessageReadBits` (`10001340`) reads least-significant bit first
  across byte boundaries. When unaligned, `NetworkMessageReadString` and
  opcode `0x1b` skip the remainder of the current byte **and one more byte**:
  the original byte position was already incremented when that byte began.
  `BitReader` implements bounded unsigned reads; it does not duplicate the
  DLL's anomalous negative-bit-count behavior.
* Opcode 0x1a begins a snapshot with a 32-bit sequence, then a float server
  time, an 8-bit backwards delta distance (zero means no base), and flags.
  `NetworkReadPlayerStateDelta` (`100020d0`) then uses a 52-entry field table,
  change bits, and four masked arrays. Object deltas follow, then area bytes.
  The standalone `demo::player_state::read_delta` now decodes that player-state
  segment against a provided base, retaining field-table order and wire indices
  rather than resolving model/sound pointers. Snapshot reconstruction is now
  connected to the dispatcher, but has not been compared against an original
  client runtime oracle.
* `src/engine/runtime.rs` models some original client timing, including a
  `demo_frame * 0.05 + demo_base_time` timedemo path; this alone does not
  establish the normal playback schedule.

For `demos/enter-sp-2bots.sdm`, the first word is `0xffffffff`; framing consumes
the entire 2,412,970-byte file as 27,609 nonempty messages and 27,569 empty
records, with maximum message length 634 and a final one-byte message `02`.
These are file observations, not a
validated gameplay replay. Do not treat empty records as EOF or silently discard
them when investigating timing.

The supplied demo's first named-sound command is followed by 16 opcode-0x18
fragments and a final 0x19 fragment, totaling 3588 bytes. The reassembled data
begins with a text command and a game-context command, and contains
`enter.slv`. A conditional unit test checks this sequence when the user-supplied
file is present; synthetic tests run without it. The bounded
`parse_game_context` helper also reads the sound list, counted effect names
and 32-bit arguments, counted server-variable name/value pairs, and the final
string, vector of three floats, and float. Their wire order follows static
analysis of `ClientParseGameContextAndPrecache` (`1001d390`); the final fields'
meanings remain unverified. It rejects negative or impossible counts rather
than reproducing original error behavior. The decoder does not precache assets
and does not precache recorded assets in the native frontend.

`ServerMessageDecoder` now dispatches a limited command subset,
including the named-sound, fragment, text, context, server-variable, and
signon commands needed to parse the initial supplied recording's reassembled
  context packet. Final fragments are appended after remaining packet commands;
a synthetic test verifies that ordering. The dispatcher preserves bit position
between commands and emits object baselines using `demo::object_state`, which
models the 54-field table, predefined and explicit masks, and removal/inheritance.
It retains resource indices, not original runtime handles. Synthetic tests cover
both mask forms and unaligned command continuation. A prior unexpected `0x70`
at bit 7296 was a padding byte: applying the original extra-byte alignment for
opcode `0x1b` allows the packet to complete. A conditional test now decodes the
first 100 supplied-demo snapshots, starting with sequence numbers 0, 0, 1, 2.
Another conditional test streams the entire supplied file through the current
decoder, yielding 27,533 snapshot events and 27,569 empty-record poll
boundaries. This tests parsing progress, not correctness against the original.

The snapshot decoder stores baseline objects and a 32-slot snapshot history,
applies player and object deltas, and reads up to 63 area bytes. It rejects
missing history rather than continuing against a stale slot as the original
appears to do. It does not derive the original area-change flag, reproduce the
separate object-ring expiration rules, or resolve asset indices. Unsupported
commands return an error instead of being skipped. Positional sound messages
are played without spatialization; sound control messages are not applied. Events
already emitted before an error are not rolled back; discard the decoder after
an error. `DemoSession` streams batches bounded by empty records;
it deliberately does not equate an empty record to a fixed time interval or
pace playback. It treats the recorder's one-byte `02` stop record as termination
as a native design choice, not verified original playback behavior.
`DemoPlayer` uses a lookahead snapshot and either elapsed time or a timedemo frame number; it does not
assign a duration to empty records. This is a working approximation, not an
original-client timing verification.

The original player-field table names origin (indices 6–8), view angles
(24–26), and viewheight (27); `PlayerState::pose` exposes these raw values.
`ClientBuildCameraView` (`10015ae0`) applies further first/third-person offsets,
prediction and smoothing, so this is not yet a final camera implementation.

## Next steps

1. Compare decoded states, camera poses and playback timing with the original
   in a disposable staged installation. Check duplicate timestamps, the first
   timedemo frame and stop handling across multiple recordings.
2. Compare captured frames at fixed timestamps. Check map animation phase
   for recordings that start well into a match.
3. Check actor poses and weapon attachment against the original. Investigate
   death camera placement, viewmodel timing, spatialized audio and sound controls.

## Verified `CEntityNetState` wire field indices (static, `0x10168838` / `0x10169238`)

* `0`: `eCLOBType` (`u8`, offset 52)
* `1`: `mCLOBFlags` (`u8`, offset 56)
* `5..=7`: `tPos.trBase` (`[f32; 3]`, offsets 72..80)
* `14..=16`: `tAngles.trBase` (`[f32; 3]`, offsets 112..120)
* `28`: `renderfx` (`u32`, offset 32)
* `30`: `loopSound` (`u8` sound index, offset 155, flags `6`)
* `40`: `ModIndex` (`u8` model index, offset 148, flags `5`)
* `41`: `ModIndex2` (`u8` model index, offset 149, flags `5`)
* `44`: `weapon` (`u8`, offset 153)
* `48`: `eEvent` (`10b`, offset 160 — not a model index)
* `49`: `eventParm` (`16b`, offset 164)
