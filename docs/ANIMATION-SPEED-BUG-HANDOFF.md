# Original game animation speed investigation

## Status

The user reports that in a real single-player game, before clicking to start,
the original shows a spectator view. After the left click, several world
visuals appear to speed up: the Enter lobby fan, and the grinder and nearby
sparks in Abandoned Refinery. The match timer is not affected. Changing
`maxFPS` did not affect the reported behavior. This pre-match state is not
implemented in ShineNative.

The Enter fan in native looks similar to the original's pre-start speed. The
user considers the original's active-game behavior a possible bug and would
like it fixed in the original if its cause can be established. Do not adjust
native's speed or apply a speculative original-game patch.

## Static evidence and limitations

Analysis used the Ghidra project programs `/ShineEng.dll` and `/RendOGL.dll`,
whose executable paths point to the selected `Bin/` files. Their recorded and
file SHA-256 values matched the project baselines:

- `ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

These are static findings, not measurements of the user's running game:

- Enter's fan is `func_rotating` model `*4`, speed `500`, spawnflags `3`.
  Native uses 500 degrees/second (one revolution per 0.72 seconds). The
  original initializes angular velocity from the configured speed and axis,
  and its client evaluates a linear angular trajectory against client time
  in `ClientEvaluateObjectRenderTransform` (`0x1000eb10`) and
  `ClientEvaluateTrajectory` (`0x1000d8b0`). The map entity text has no
  fan-named trigger.
- `GameRulesUpdateMatchStateAndLimits` (`0x100516a0`) has a waiting state
  that checks a connected player-state flag, resets player state, and plays a
  fight announcement. Its relationship to the observed speed change remains
  unproven.
- `ClientBuildCameraView` (`0x10015ae0`) skips assignments to renderer view
  frame delta at `0x101ea7ec` and scene time at `0x101ea7f0` for movement
  type 5; the normal camera branch writes them. `RenderWorldFrame`
  (`0x20058370`) copies the view, and `UpdateAndQueueSmdModel`
  (`0x2001ac40`) consumes its scene time. This is a plausible stale-time
  issue for some model animations, but **does not explain the fan on its
  own**: the fan trajectory uses client time `0x101d0940` instead.
- `ClientBeginRenderFrame` (`0x10045fb0`) supplies both engine time and client
  time to the renderer. `EffectEntityUpdateEffector` (`0x100083b0`) also
  passes client time to entity effectors. The relevant clocks, effect types,
  and before/after rates have not been measured at runtime.
- `AdvanceEngineFrameClock` (`0x1013d430`) conditionally clamps short frame
  steps when `maxFPS` is zero, but the user's `maxFPS` test did not change
  the behavior. Do not treat this as the cause.

Ghidra bookmarks under `Match start` and `Match start timing` retain the
relevant findings and uncertainty. Existing native fog, wall and ceiling
previews are unrelated; the fan-fog color and view-dependent pop-in fix
still need visual feedback.

## Next investigation

1. The user offered to forward their Wayland socket into the Incus container.
   Once available, check display connectivity and Wine support; use a
   **separate staged copy** of the game, never modify the original install.
2. Observe the actual SP pre-start and post-click states. Measure wall time,
   server and client time, renderer scene time, movement type, and fan
   trajectory/angles on both sides of the transition. Observe the grinder and
   identify the specific spark effector before assuming a common cause.
3. Distinguish stale spectator timing, accelerated active playback, and visual
   sampling/aliasing. Compare measured rotation against 500 degrees/second and
   the unchanged match clock. Validate any candidate fix in both states and
   other affected effects.
4. If justified, implement a narrowly scoped, reversible in-memory fix in
   `Shine` with exact selected DLL identity and byte checks, preserving ABI and
   unrelated behavior. Add tests, update the appropriate progress manifest,
   run the prescribed builds and tests, and record supported findings in Ghidra.

The unrelated untracked `demos/` directory is user work; preserve it.
