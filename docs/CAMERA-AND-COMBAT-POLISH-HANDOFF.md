# Camera & Combat Polish Next Handoff

Connected gameplay/camera/viewmodel parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Third-person & death camera (`ClientCalculateThirdPersonCamera` `0x10014cf0`)**:
   - Implement trace-backed third-person / death camera orbit (`ClientTraceWorldAndSnapshotObjects`, `45°` pitch clamp, `32.0` wall-lift fallback) and render the local player's 3rd-person model when active.

2. **View-weapon bob, lag spring & aiming sway (`ClientCalculateViewWeaponTransform` `0x10014650`)**:
   - Align viewmodel spring clamping (`[8, 8, 16]` / `[8, 8, 4]` in Tactical), `0.02` deadzone, and weapon-bob angular offsets (`out_angles[0..2]`) with `ClientCalculateViewWeaponTransform`.

3. **First-person view landing & run bob (`ClientApplyFirstPersonViewOffsets` `0x10015030`)**:
   - Implement `v_BobPitch` / `v_BobRoll` / `v_BobUp` (`<= 6.0`), `v_RunPitch` / `v_RunRoll`, crouch `3.0x` bob scaling, and `flLand_change` `0.1s` landing dip (`(0.1 - elapsed) * flLand_change * 10.0`).
