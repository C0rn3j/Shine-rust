# Original game animation speed investigation

## Status

The user reports that in a real single-player game, before clicking to start,
the original shows a spectator view. After the left click, several world
visuals appear to speed up: the Enter lobby fan, and the grinder and nearby
sparks in Abandoned Refinery. The match timer is not affected. Changing
`maxFPS` (tested at `24` and `240` on a 240Hz display; fan speed is the same
ultrafast speed at both) did not affect the reported behavior. This pre-match
state is not implemented in `ShineNative`.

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

- **Enter's fan (`func_rotating` model `*4`, speed `500`, spawnflags `3`)**:
  - Native uses `500` degrees/second (one revolution per `0.72` seconds).
  - In the original, `InitializeRotatingBrushOnSpawn` (`0x10071620`) sets
    axis `aMove_dir` (`+0x46c`) and defaults `flSpeed` (`+0x88`) to `100.0` if
    zero; `ToggleRotatingBrushMotion` (`0x100717f0`) sets `aAvelocity = flSpeed * aMove_dir`,
    sets `nRot_tr_type = 3` (`TR_LINEAR`), `flRot_tr_time = g_flServer_game_time`,
    `aNet_angles = aAngles`, and `aNet_avelocity = aAvelocity`.
  - On the client, `ClientEvaluateObjectRenderTransform` (`0x1000eb10`)
    evaluates `ClientEvaluateTrajectory` (`0x1000d8b0`) against `g_flClient_game_time`
    (`0x101d0940`, `CClientGame::flTime`): `base + (g_flClient_game_time - start_time) * delta`.
  - On the renderer side, `OccludeAndQueueSceneObjects` (`0x20047ca0`) and
    `RenderSortedSurfaceRange` (`0x200747d0`) apply `SmdEntityWeaponFields::aOrigin`
    and `aRender_axis` without modifying or scaling `render_angles` or time.
  - The map entity text has no fan-named trigger.
- **Engine, server, and client clocks**:
  - `PumpWin32WindowMessagesAndFrame` (`0x10130fc0`) computes wall-time delta
    from `rdtsc() * g_dRdtsc_seconds_per_tick` (`0x103db838`) and calls `RunEngineMainFrame` (`0x1013d710`).
  - `AdvanceEngineFrameClock` (`0x1013d430`) clamps `CRealShineApp::dFrame_delta_sec`
    (`g_RealShineApp` at `0x10460ae0`, `+0x20`) up to `0.01` (`10` ms) when `maxFPS == 0` (`g_nDemo_fps_override` at `0x1028ff9c == 0` and
    `g_flMax_fps` at `0x101971cc == 0.0`) and `dFrame_delta_sec < 0.01`. However, setting
    `maxFPS 24` (`1.0 / 24 = 0.0417s > 0.01s`) disables this clamp and still
    produces the same ultrafast fan speed, **ruling out `0.01s` min-step clamping
    as the cause**.
  - `ServerRunFrame` (`0x10054430`) advances `g_flServer_sim_time` (`0x10337a08`) / `g_flServer_game_time` (`0x1029f908`,
    used by the match timer in `GameRulesUpdateMatchStateAndLimits`
    at `0x100516a0`) by `g_dEngine_frame_delta_sec` (`0x1034d840`).
  - `ClientRunFrameAndPollServer` (`0x1001a8a0`) advances `client->flClient_realtime`
    by the same `g_dEngine_frame_delta_sec`, and `ClientUpdateServerTimeFromSnapshots`
    (`0x1001a2a0`) / `ClientAdjustServerTimeDelta` (`0x1001a410`) lock
    `g_flClient_game_time` (`0x101d0940`, `client->flClient_time`) to `snap.flServer_time` (`g_flServer_game_time`).
    Because the match timer is unaffected, `dFrame_delta_sec`, `g_flServer_game_time`, and
    `g_flClient_game_time` are advancing at `1.0x` wall time.
- **Spectator vs. active state & renderer/particle timing**:
  - `GameRulesUpdateMatchStateAndLimits` (`0x100516a0`) waits at `game_rules + 0x870 == 2`
    until a client presses attack (`+0x450 != 0`), then resets player state and
    plays `coment/fight.wav`.
  - `ClientBuildCameraView` (`0x10015ae0`) skips writing `g_OGLRenderFrameInput.flFrame_delta`
    (`0x101ea7ec` -> `0x204be36c`) and `flScene_time` (`0x101ea7f0` -> `0x204be370`)
    when `(predicted_ps).nPm_type == 5`. `RenderWorldFrame` (`0x20058370`) copies
    `OGLRenderFrameInput` (`0x204be2f8`), and `UpdateAndQueueSmdModel` (`0x2001ac40`) / sprite
    occlusion consume `g_OGLRenderFrameInput.flScene_time` (`0x204be370`). This does **not** explain
    `func_rotating` (which uses `g_flClient_game_time`).
  - `UpdateParticleSprayOncePerFrame` (`0x2002dc90`) ticks `OGLParticle`
    instances once per `g_nRender_frame_counter` (`0x204bd5d4`) increment, and
    `AdvanceParticleMotion` (`0x2002d060`) decrements `life_remaining` by `1` per
    update (frame-rate dependent, not `deltaSec`-scaled). That can explain sparks
    running faster at higher FPS, but does not explain `func_rotating` running at
    the same ultrafast speed at `maxFPS 24` and `240`.
  - `OGLTextureLayer::UpdateTextureLayerAnimatedFrame` (`0x200407c0`) and
    `ClientUpdateAndQueueSpriteEffects` (`0x10014010`) advance frames via
    `sequence->frame_time` / `ClientSpriteObject::flFrame_rate` against `flTime`.

Ghidra bookmarks under `Match start` and `Match start timing` retain the
relevant findings and uncertainty.

## Next investigation

1. Observe the actual SP pre-start and post-click states at runtime (in a
   **separate staged copy** under Wine/GDB, or by inspecting `demos/enter-sp-2bots.sdm`
   for `func_rotating` trajectory snapshots).
2. Measure wall time, `g_flServer_game_time` (`0x1029f908`), `g_flClient_game_time` (`0x101d0940`),
   `g_OGLRenderFrameInput.flScene_time` (`0x101ea7f0`), `nPm_type`, and the fan's
   `current_angle_trajectory` (`kind`, `start_time`, `base`, `delta`) and evaluated
   `render_angles` on both sides of the left-click transition.
3. Observe the Refinery grinder and identify its entity/effect type and the
   specific spark effector before assuming a common cause.
4. If justified, implement a narrowly scoped, reversible in-memory fix in
   `Shine` with exact selected DLL identity and byte checks, preserving ABI and
   unrelated behavior. Add tests, update the appropriate progress manifest,
   run the prescribed builds and tests, and record supported findings in Ghidra.

The unrelated untracked `demos/` directory is user work; preserve it.
