# Camera & Combat Polish Handoff (Completed)

Implemented and verified in `/ShineEng.dll` and `ShineNative`:

1. **Third-person & death camera (`ClientCalculateThirdPersonCamera` `0x10014cf0`, `ClientQueueFirstPersonWeaponModel` `0x10014a80`)**:
   - Ghidra (`/ShineEng.dll`): Named `g_cvar_v_ThirdPerson` (`0x1016dca0`), `g_cvar_v_ThirdPersonAngle` (`0x1016dcc8`), and `g_cvar_v_ThirdPersonRange` (`0x1016dcf0`) as `ShineConsoleVariable` (`strict_mode: warn`), and documented `ClientCalculateThirdPersonCamera` (`0x10014cf0`).
   - `ShineNative` (`src/frontend/map_view.rs`, `src/frontend/sdl3_window.rs`): Added `LoadedMap::calculate_third_person_camera` (pitch clamp `<= 45°`, `512.0` focus projection, `range = 50.0` half-pitch chase trace with `[-4, -4, -4]..[4, 4, 4]` bounds, `32.0 * (1 - fraction)` wall-lift fallback, re-aim toward focus), `SDLK_F6` third-person toggle (`sess.third_person`), hiding the first-person viewmodel when active, rendering the local player's animated 3rd-person model (`RenderOptions::third_person_player`), and unit test `third_person_camera_clamps_pitch_and_backs_off`.

2. **View-weapon bob, lag spring & aiming sway (`ClientCalculateViewWeaponTransform` `0x10014650`)**:
   - `ShineNative` (`src/frontend/sdl3_window.rs`): Updated `ViewWeaponSpring::step` to clamp Z offset to `[-4.0, 4.0]` in Tactical mode (vs `[-16.0, 16.0]` in Arcade) and apply the `0.02` per-axis deadzone after stepping `StepViewWeaponBobOrSpring`.

3. **First-person view landing & run bob (`ClientApplyFirstPersonViewOffsets` `0x10015030`)**:
   - `ShineNative` (`src/frontend/map_view.rs`, `src/frontend/sdl3_window.rs`): Added `sess.land_dip` (`0.1s` landing dip `(0.1 - elapsed) * flLand_change * 10.0`), `v_BobPitch` / `v_BobRoll` (`bob_speed = horizontal_speed.max(200.0)`), `v_BobUp` (`<= 6.0`), `v_RunPitch` / `v_RunRoll` (`RenderOptions::view_run_pitch_roll`), and `3.0x` crouch bob scaling (`RenderOptions::bob_crouch_scale`).

## Verification
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `534 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded (`8.11s`)
- `bash scripts/update_progress.sh`: exited `0`
