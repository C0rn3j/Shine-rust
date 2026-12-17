# UI & Gameplay Polish Next Handoff (Completed)

All three items have been reversed in `/ShineEng.dll`, documented in Ghidra, and implemented in `ShineNative`:

1. **In-menu Player Setup (model/color/name) & `[Client]` persistence (`UIBuildPlayerSetupWindow` `0x10036a10`, `SavePlayerSetupSettings` `0x10036650`, `skins.ini`, `Shine.ini`)**:
   - Reversed `UIBuildPlayerSetupWindow` (`0x10036a10`) and created `SavePlayerSetupSettings` (`0x10036650`) in `/ShineEng.dll`.
   - Added `parse_skins_ini` and `PlayerSetupSettings` (persisted in `player.ini`, defaulting from `Shine.ini` `[Client] name`, `model`, `color`) in `src/frontend/sdl3_window.rs`.
   - Added `Skin: < model (color) >` selector and `Name:` display in Settings category `4` (`Profile`), enabled `Gibs` in `Game Options` (`settings_sub == Some(3)`), and added console `name <val>` + `model <val>` commands.

2. **Player corpse entities on non-gib death (`PlayerDie` `0x10116d40`, `CommitPlayerEntityRespawnState` `0x10116cb0`)**:
   - Reversed `CommitPlayerEntityRespawnState` (`0x10116cb0`) and non-gib vs gib corpse visibility (`field_0x419`, `bModelindex = 0` on gib).
   - Added `BotActor::gibbed` (hides gibbed bot corpses in `LoadedMap::render`) and `RenderOptions::third_person_player_death` (`ActiveGameSession::death_gibbed`) so non-gibbed local player deaths play `bot_death_slot` in third-person `death_cam` while gibbed deaths hide the corpse in `src/frontend/map_view.rs` and `src/frontend/sdl3_window.rs`.

3. **Bot water/ladder surface sound emission & drowning (`BotActor`, `ClientUpdateMovementSurfaceSounds` `0x1000d320`)**:
   - Added `water_level`, `air_timer`, `drown_tick_timer`, `underwater_sound_timer`, `step_sound_cooldown`, and `bob_cycle` to `BotActor` in `src/frontend/map_view.rs`, emitting spatialized `water_in.wav`, `water_out.wav`, `player_underwater.wav`, `StepLadder.wav`, `stepwade.wav`, and robotic/material footsteps via `BotStepResult::surface_sounds` + drowning damage after `20.0s` underwater.

## Verification
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `537 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded (`8.71s`)
- `bash scripts/update_progress.sh`: exited `0`
