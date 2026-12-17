# Player Models & Audio Next Handoff (Completed)

All three items have been reversed in `/ShineEng.dll`, documented in Ghidra, and implemented in `ShineNative`:

1. **Third-person local player model & team skins (`ClientInitPlayerAppearanceAndTeamSkin` `0x100ed090`, `player_team_texture_name`)**:
   - Added `LoadedMap::local_player_model` and `LoadedMap::load_local_player_model` (sharing `load_player_model_for_team` with `spawn_bot_previews`) in `src/frontend/map_view.rs`.
   - `start_game` in `src/frontend/sdl3_window.rs` now loads `sess.player_model` with Blue team skin (`Some(b"1")`) in `Team`, `CTF`, `Domination`, and `Assault` modes (`is_team_game`), and `LoadedMap::render` prefers `local_player_model` for `third_person_player`.

2. **Robotic vs human footsteps & death/gib sounds (`SpawnPlayerFootstepOrModelEvent` `0x10116c00`, `ClientDispatchSnapshotEvent` `0x56`)**:
   - Reversed `SpawnPlayerFootstepOrModelEvent` (`0x10116c00`) and `ClientPlayPlayerModelSound` (`0x10008bb0`): `lr300` emits robotic variant (`param = 1`), and death/gib paths use `gib_sound` + model-specific `death1..3.wav`.
   - Added `is_robotic_player_model` in `src/frontend/map_view.rs` so `lr300` local players emit metallic footsteps (`SurfaceMaterial::Metal`), and fixed the bot-kill death sound in `src/frontend/sdl3_window.rs` (previously `"death_1.wav"`) to call `play_player_death_sound` (`gib_sound.wav`/`gib_sound_2.wav` on `health <= -40` + `death1..3.wav`).

3. **Manual weapon drop & holster (`DropPlayerWeaponItem` `0x1011aa80`)**:
   - Identified `0x10114ab0` as `ClientDisconnect` and reversed the actual manual drop function `DropPlayerWeaponItem` (`0x1011aa80`): refuses dropping the active in-use weapon by name (`"Can't drop - Weapon is in use"`), otherwise spawns a `45.0s` pickup and clears the owned weapon bit.
   - Wired `SDLK_G` (`G` key) and console `drop` / `drop <weapon>` in `src/frontend/sdl3_window.rs` via `drop_weapon_command`.

## Verification
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `536 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded (`9.45s`)
- `bash scripts/update_progress.sh`: exited `0`
