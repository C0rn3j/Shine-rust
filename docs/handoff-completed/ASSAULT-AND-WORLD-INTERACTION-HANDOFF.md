# Assault & World Interaction Handoff (Completed)

Implemented and verified in `/ShineEng.dll` and `ShineNative`:

1. **Assault mode (`item_assault`, `AssaultFlagTouch` `0x100065c0`, `AssaultReturnFlag` `0x100063d0`, `CtfHandleFlagPickupOrCapture` `0x10005ef0`)**:
   - Ghidra (`/ShineEng.dll`): Created `AssaultFlagTouch` (`0x100065c0`), named `g_pAssault_dropped_flag_entity` (`0x101a3368`, `CEntity *`), and documented Assault pickup/capture/return rules (`*DAT_102a83e4 == 6`).
   - `ShineNative` (`src/engine/ctf.rs`, `src/frontend/sdl3_window.rs`): Added `CtfMatch::assault` + `CtfMatch::new_assault(blue, red)`. Blue players/bots pick up Red's flag and capture at Blue's base for `+25` team points (`captures[0] += 25`); Red players/bots cannot pick up Blue's flag and instead return/defend Red's flag. Wired Assault HUD scores and flag status display in `sdl3_window.rs`. Added unit test `assault_mode_allows_blue_capture_for_25_points_and_blocks_red_pickup`.

2. **Domination 3D control-point markers & bot AI (`TeamControlPointSpawn` `0x1006bb30`, `TeamControlPointHandleTouch` `0x1006bc80`)**:
   - Ghidra (`/ShineEng.dll`): Created `TeamControlPointSpawn` (`0x1006bb30`), named `g_pDom_cpoint_list_head` (`0x101a3394`, `CEntity *`), and documented `level/whitemark.smd`, `level/bluemark.smd`, `level/redmark.smd` + `radius = 300.0` dlight behavior.
   - `ShineNative` (`src/frontend/map_view.rs`, `src/frontend/sdl3_window.rs`): Loaded `dom_mark_models` (`whitemark.smd`, `bluemark.smd`, `redmark.smd`), rendered spinning markers + team dynamic lights (`radius = 300.0`) when `RenderOptions::domination_active` is true, and steered Domination bots in `step_bots_with_rules_and_projectiles` toward the nearest uncaptured/enemy `dom_points` entry.

3. **Directional damage camera roll (`ClientComputeDirectionalViewResponse` `0x100118f0`, `ClientApplyFirstPersonViewOffsets` `0x10015030`)**:
   - Ghidra (`/ShineEng.dll`): Documented `ClientApplyFirstPersonViewOffsets` (`0x10015030`) `0.1s` attack / `0.4s` decay damage kick curve for `flDamage_pitch` (`aAngles[0]`) and `flDamage_roll` (`aAngles[2]`).
   - `ShineNative` (`src/frontend/map_view.rs`, `src/frontend/sdl3_window.rs`): Added `RenderOptions::damage_roll_deg`, applied the OG `0.1s` ramp-up / `0.4s` decay curve to `damage_view_kick.0` & `damage_view_kick.1`, and applied `damage_roll_deg` to the OpenGL camera roll matrix in `LoadedMap::render`.

## Verification
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `533 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded (`9.82s`)
- `bash scripts/update_progress.sh`: exited `0`
