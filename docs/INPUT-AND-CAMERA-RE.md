# Input & Camera Systems (`ShineEng.dll` & `ShineNative`)

## Scope

- Key/mouse binding tokens (`input_tokens.rs`), `Controls` config mapping, mouse sensitivity, invert Y, and raw/captured input
- `CUserCmd` construction (movement axes, view angles, attack/jump/crouch/use/weapon buttons)
- First-person camera (`ClientBuildCameraView` `0x10015ae0`): eye height (standing/crouching), FOV, coordinate convention (Z-up world to Y-up GL, `cam_yaw = angle - 90.0`, negative pitch looks up)
- View motion (`view_motion.rs`): velocity roll/tilt, stride bob, landing spring, directional damage kick, weapon recoil
- Spectator, pre-match, and death (`PM_DEAD`) camera modes
- Touch / mobile controls (for `ShineWeb`; see [WEB-PORT.md](WEB-PORT.md))
- Curiosity: legacy VR head-tracking support via `interrack.dll` (InterTrax tracker)

## Original Engine (`ShineEng.dll`)

### Event queue and bindings

The command parser and configuration reader share a [56-entry key table](../decomp/src/ShineEng/engine_lookups.cpp)
at `0x10199078`, followed by a null entry. Both accept single characters
directly. Longer names use a case-insensitive lookup.

`InputRegisterKeyBinding` (`0x1005c950`) indexes a list of bindings by key.
It compares only the head's modifier flags when replacing a binding.
`InputLookupKeyName` (`0x1005c8d0`) lowercases its argument in place and
searches 45 action names. A new binding with no matching name stores the
fallback command. Rebinding copies the supplied name before lowercasing it.

`InputQueueKeyDownEvent` (`0x1005dbd0`) saves the original debug key, then
translates shifted ASCII through a 96-byte table. `InputQueueKeyUpEvent`
(`0x1005dc70`) uses the supplied key directly. The shared queue at `0x1033dd28`
has 256 event types and 256 four-word payloads. Both indices wrap at 256;
the producers do not check for a full queue. `InputDispatchQueuedEvents`
(`0x1005ccc0`) treats equal indices as empty. Dedicated servers process
console input separately. Clients drain the queue when disconnected or active,
routing events to the console, command menu, UI or gameplay.

During gameplay a key release visits the whole binding chain. Mouse button
presses visit every matching binding, but a release clears only the head.
`InputUpdateButtonTransitionFlags` (`0x1005d140`) sets bits 0 and 1 on a
new press. A release clears bit 0 and sets bit 2, preserving bit 1.
`InputDispatchMouseMotionAxes` (`0x1005da60`) requires flag `0x40` on
bindings `0x401` and `0x402`, substitutes 1 for a zero scale, and negates
the Y product. These observations come from static analysis.

### Windows device input (static analysis)

The [DirectInput formats](../decomp/src/ShineEng/input_formats.cpp) at
`0x1015cd04` and `0x1015cd1c` describe a 16-byte relative mouse sample
and an 80-byte absolute joystick sample. The joystick format has room for
32 buttons even though the poll loop checks only the first 16.

The [joystick button poll](../decomp/src/ShineEng/input_direct.cpp)
(`0x101324b0`) compares at most 16 buttons with the previous sample and
queues transitions at `0x410 + index`. The hat switch maps only the four
cardinal angles to `0x40b`–`0x40e`. A diagonal angle clears the prior
direction. The DirectInput mouse path queues a button transition with its
coordinates when a button is present; otherwise nonzero motion produces
event type 3. The light-gun path uses types 8 and 9.

### Building a movement command

The [client](../decomp/src/ShineEng/client_commands.cpp) (`0x1001c340`)
and [bot](../decomp/src/ShineEng/bot_input.cpp) (`0x100f7d50`) share
[button states and command packing](../decomp/src/ShineEng/input_buttons.h).
Both clamp forward, right and up to `[-128, 127]` before converting to
signed bytes. A held button or a pending press sets attack (`1`) or jump
(`2`) in `CUserCmd`. Packing clears the pending press and preserves the
held state, so a press followed by a release between commands still counts.

The client uses `cl_alwaysrun` and the speed button to decide whether to
apply `cl_movespeedkey`. The bot applies the multiplier whenever its speed
button is up. See [bot input](AI-BEHAVIOR-RE.md#bot-input-static-analysis)
for how the AI supplies these states.

### Command history

[`ClientInputGenerateAndSendCommands`](../decomp/src/ShineEng/client_commands.cpp)
(`1001c630`) requires client state 2. At signon stage 4, it caps elapsed
input time at 0.2 seconds, increments the command number, updates tracker
angles, builds a command, and lets the joystick callback edit it before
storing it in slot `commandNumber & 63`. The send routine also runs while
state 2 is still waiting for stage 4.

### Camera assembly

The [client frame loop](../decomp/src/ShineEng/client_media_frame.cpp)
(`1000c460`) requires a loaded BSP, sign-on stage 4, client state 2 and
a current snapshot for an active game. It predicts the player once
before the eye loop. A nonzero integer `cl_Stereo_Separation` selects
two camera offsets, positive half the numeric value followed by negative
half. Each eye rebuilds the scene. The first eye updates the listener;
the sound update runs once after both eyes unless `cg_NoSound` is set.

Static analysis of `ClientBuildCameraView` (`0x10015ae0`) shows that the
normal path starts with predicted origin. It uses tracker angles when both
`vr_InitTracker` and `vr_WeaponTracker` are enabled, and predicted angles
otherwise. Horizontal speed for bobbing is the mean of the previous
smoothed speed and the current XY speed. With positive `cg_ErrorDecay`,
the remaining fraction of the prediction error is added to the origin
only while that fraction is strictly between zero and one.

First- or third-person offsets precede the final basis calculation. The
intermission branch skips these corrections and builds the basis directly
from the predicted pose. Both paths apply the lateral offset and calculate
FOV. Only the normal path writes frame delta, scene time and area mask.

[First-person positioning](../decomp/src/ShineEng/client_camera_view.cpp)
(`0x10015030`) ramps damage kick up over 0.1 seconds and down over 0.4.
The landing calculation truncates the elapsed time to whole seconds
before comparing it with 0.1. Consequently a nonnegative elapsed time
below one second applies the whole landing displacement. On a type-8
moving surface, the camera adds the surface's displacement to the
previous predicted position before calculating the spring correction.

`ClientCalculateViewWeaponTransform` (`0x10014650`) moves each spring
component toward zero by 0.02 per update, then adds the same sine wave
to all three angles. `ClientQueueFirstPersonWeaponModel` (`0x10014a80`)
lowers the gun along the view's up axis by 0.2 units per FOV degree
above 90. Movement types 3 and 5, third-person view and a disabled
`v_DrawGun` suppress the model.

[Third-person positioning](../decomp/src/ShineEng/client_camera.cpp)
(`0x10014cf0`) traces a box extending four units from the camera in each
direction. If blocked, it raises the first hit by `32 * (1 - fraction)`
units and traces again. `ClientCalculateViewFieldOfView` (`0x10015940`)
clamps standard and zoom FOV to 1–160 degrees, blends over 0.15 seconds,
then derives vertical FOV from the viewport. The zoomed sensitivity uses
the final vertical FOV divided by 75, including any view distortion.

## `ShineNative` Implementation

- [`src/renderer/projection.rs`](../src/renderer/projection.rs) — unified horizontal/vertical FOV conversion, zoom blending, underwater/intermission warp, `RendOGL` frustum half-extents, and viewmodel FOV drop
- [`src/engine/input_tokens.rs`](../src/engine/input_tokens.rs) — key/button token definitions
- [`src/frontend/sdl3_window/input.rs`](../src/frontend/sdl3_window/input.rs) — SDL3 keyboard/mouse translation and bindings, including hold-to-zoom (`switch_zoom`) bound to `V` by default (rebindable `Zoom` slot in `ControlsSettings`; clears on console/pause open)
- [`src/frontend/sdl3_window/view_motion.rs`](../src/frontend/sdl3_window/view_motion.rs) — view bob, roll, landing spring, and damage kick
- [`src/frontend/sdl3_window/session/springs.rs`](../src/frontend/sdl3_window/session/springs.rs) — camera spring state and zoom wrapper
- [`src/frontend/map_view/types/world.rs`](../src/frontend/map_view/types/world.rs) — standing (`55.0`) and crouching (`35.0`) eye heights matching OG `viewHeight`

## Open Questions & Gaps

- Compare remaining bindings, raw input, `CUserCmd` flags and mobile controls.
- Verify first-person offsets in crouch, ladder, water and `PM_DEAD` states.
- Trace device polling and the `interrack.dll` interface.
