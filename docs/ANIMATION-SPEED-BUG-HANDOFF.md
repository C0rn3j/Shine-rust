# Original game animation speed investigation

## Status

**Fixed for `func_rotating` via `SHINE_FIX_ROTATING_BRUSH_SPEED` (default-on in `Shine.exe`).**

In the original game, before clicking to start a single-player match,
`g_nLevel_freeze_players` (`0x102a83f8`) keeps non-player entities frozen so
`func_rotating` brushes rotate at their intended 1.0x speed. After left-click
(and from frame 0 in multiplayer), `func_rotating` brushes ran at **2.0x speed**
regardless of `maxFPS` (`24` or `240`). This affected Enter's lobby fan (`*4`,
`500` → `1000` deg/s), Enter's `*1` (`35` → `70` deg/s), Abandoned Refinery's
grinder rollers (`*17` & `*18`, `130` → `260` deg/s), and all 30
`func_rotating` brushes across 9 stock maps.

The nearby sparks in Abandoned Refinery (`client_effect` `"SparkN01"` at
`(478, 165, 444)`) are a separate issue: `OGLParticleSpray` advances once per
rendered frame in `RendOGL.dll` with no `dt` scaling, making them frame-rate
dependent rather than affected by left-click. No speculative patch was applied
to `OGLParticleSpray` and `ShineNative`'s speed was not changed.

## Verified root cause

Analysis used the Ghidra project programs `/ShineEng.dll` and `/RendOGL.dll`
and direct disassembly of `Bin/ShineEng.dll` (baseline SHA-256 values):

- `ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

1. **Missing `SVF_NO_NET_ANGLES_SYNC` (`0x10`) in `CSMovedGeomModelObject::ToggleRotatingBrushMotion` (`0x100717f0`, RVA `0x717f0`)**:
   - When starting rotation, it sets `nPos_tr_type = 1`, `nRot_tr_type = 3`
     (`TR_LINEAR`), `aNet_angles = aAngles`, `aNet_avelocity = aAvelocity`, and
     `flRot_tr_time = g_flServer_game_time`, then at `0x1007197f..0x1007198d`
     executes:
     ```asm
     mov eax, DWORD PTR [esi+0x360] ; dwServer_flags
     or  al, 0x08                   ; SVF_NO_NET_ORIGIN_SYNC only (missing 0x10)
     mov DWORD PTR [esi+0x360], eax
     ```
   - By contrast, `CSGrenadeObject::OnSpawn` (the only other `nRot_tr_type = 3`
     entity in `ShineEng.dll`) sets `dwServer_flags |= 0x18`, and
     `CSMGMRotateObject::InvokeBlocked` explicitly updates `aNet_angles`,
     `aNet_avelocity`, and `flRot_tr_time` together on block.
2. **Double-counted client rotation once unpaused**:
   - `ServerCollectVisibleSnapshotObjects` (`0x10054720`, guard at `0x10054999`)
     and `ServerCaptureObjectBaselines` (`0x10055900`) copy `aAngles` into
     `aNet_angles` whenever `!(dwServer_flags & 0x10)`, without updating
     `flRot_tr_time`.
   - Before left-click (`g_nLevel_freeze_players == 2`), `CEntity::RunMovement`
     (`0x1005b3a0`) returns early for non-player entities, leaving server
     `aAngles` at `(0, 0, 0)`. `ClientEvaluateTrajectory` (`0x1000d8b0`, case 3)
     therefore evaluates `0 + (t - t0) * aNet_avelocity` (1.0x speed).
   - After left-click (`g_nLevel_freeze_players == 0`), `EntityMovePusherChain`
     integrates `aAngles` on the server every frame while snapshots overwrite
     `aNet_angles = aAngles` every frame with `flRot_tr_time` still pinned at
     `t0`. The client then evaluates `angles(t) + (t - t0) * aNet_avelocity`
     (2.0x speed), independent of `maxFPS`.
   - Because `AdvanceEngineFrameClock` (`0x1013d430`), `ServerRunFrame`
     (`0x10054430`), and `ClientUpdateServerTimeFromSnapshots` (`0x1001a2a0`)
     advance at 1.0x wall time, the match timer is unaffected.
3. **Refinery sparks (`SparkN01`)**:
   - `Refinery.SLV` places `client_effect` `"SparkN01"` at `(478, 165, 444)` near
     the grinder (`*17`/`*18` at `328..376, 64, 232`).
   - `UpdateParticleSprayOncePerFrame` (`0x2002dc90`) ticks particles once per
     `g_nRender_frame_counter` (`0x204bd5d4`) increment, and
     `AdvanceParticleMotion` (`0x2002d060`) decrements `life_remaining` by `1`
     per update (no `dt` scaling), making sparks frame-rate dependent.

## Fix

`src/win32_bridge/mod.rs::install_rotating_brush_speed_fix` verifies the
baseline `ShineEng.dll` hash and instruction bytes at RVA `0x7197f` and
`0x54999`, then patches the immediate operand at RVA `0x71986` from `0x08` to
`0x18` (`SVF_NO_NET_ORIGIN_SYNC | SVF_NO_NET_ANGLES_SYNC`) in memory. Set
`SHINE_FIX_ROTATING_BRUSH_SPEED=0` to disable.

Verified by `src/win32_bridge/mod.rs::test_rotating_brush_speed_fix` via
`scripts/test-default-hooks.py` under Wine against the real `ShineEng.dll`
`ToggleRotatingBrushMotion`: unpatched writes `dwServer_flags = 0x08`, patched
writes `0x18`.

## Remaining notes

- Live single-player visual confirmation before/after left-click on Enter and
  Refinery is recommended when running interactively.
- `SparkN01` / `OGLParticleSpray` frame-rate-dependent stepping in `RendOGL.dll`
  remains unpatched.
