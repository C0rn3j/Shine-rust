# Input & Camera Systems (`ShineEng.dll` & `ShineNative`)

> **Status: Stub.** Populate with verified Ghidra findings from `/ShineEng.dll`
> as input, camera, and view-motion RE progresses.

## Scope

- Key/mouse binding tokens (`input_tokens.rs`), `Controls` config mapping, mouse sensitivity, invert Y, and raw/captured input
- `CUserCmd` construction (movement axes, view angles, attack/jump/crouch/use/weapon buttons)
- First-person camera (`ClientBuildCameraView` `0x10015ae0`): eye height (standing/crouching), FOV, coordinate convention (Z-up world to Y-up GL, `cam_yaw = angle - 90.0`, negative pitch looks up)
- View motion (`view_motion.rs`): velocity roll/tilt, stride bob, landing spring, directional damage kick, weapon recoil
- Spectator, pre-match, and death (`PM_DEAD`) camera modes
- Touch / mobile controls (for `ShineWeb`; see [WEB-PORT.md](WEB-PORT.md))
- Curiosity: legacy VR head-tracking support via `interrack.dll` (InterTrax tracker)

## Original Engine (`ShineEng.dll`)

- *TBD:* Document `ClientBuildCameraView` (`0x10015ae0`) offsets/smoothing,
  DirectInput/Win32 input polling, `CUserCmd` bitflags, and `interrack.dll`
  loader/interface if researched.

## `ShineNative` Implementation

- [`src/engine/input_tokens.rs`](../src/engine/input_tokens.rs) — key/button token definitions
- [`src/frontend/sdl3_window/input.rs`](../src/frontend/sdl3_window/input.rs) — SDL3 keyboard/mouse translation and bindings
- [`src/frontend/sdl3_window/view_motion.rs`](../src/frontend/sdl3_window/view_motion.rs) — view bob, roll, landing spring, and damage kick
- [`src/frontend/sdl3_window/session/springs.rs`](../src/frontend/sdl3_window/session/springs.rs) — camera spring state

## Open Questions & Gaps

- *TBD:* Full control bindings parity (remaining actions, mouse buttons, raw-input toggle).
- *TBD:* Exact first-person camera offset/pitch parity vs. `ShineEng.dll` across all states (crouch, ladder, water, `PM_DEAD`).
- *TBD:* Mobile/touch controls for `ShineWeb`.
