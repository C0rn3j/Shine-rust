# Bot & Multiplayer Parity Next Handoff (Completed)

All three items have been reversed in `/ShineEng.dll`, documented in Ghidra, and implemented in `ShineNative`:

1. **Player model & skin selection (`UIFindConfiguredSkinIndex` `0x10036900`, `Shine.ini`)**:
   - Reversed `UIFindConfiguredSkinIndex` (`0x10036900`): reads `[Client] model` and `[Client] color` from `Shine.ini` against `skins.ini` (`TotalSkins` / `Skin%i`).
   - Added `normalize_player_model_name` and `Sdl3Window::preferred_player_model` initialized from `Shine.ini` `[Client] model` (`players/<name>` / `.smd` normalized, fallback `baster`) plus live console `model <name>` command in `src/frontend/sdl3_window.rs`.

2. **Player gibs & corpse physics on death (`ClientSpawnRandomizedModelFragments` `0x100178f0`, `ClientSpawnType6ModelFragment` `0x100176b0`, `gibs/*.smd`)**:
   - Loaded `models/gibs/{gib1..5,head,body,hand,leg,elbow,shoulder}.smd` into `LoadedMap::gib_models` and added `DebrisKind::Gib(usize)` + `LoadedMap::spawn_player_gibs` (sharing `spawn_randomized_fragments` with breakable debris) in `src/frontend/map_view.rs`.
   - Wired `map.spawn_player_gibs(...)` in `src/frontend/sdl3_window.rs` when `self.game_options.gibs` is enabled and either a bot is gibbed (`bot.take_gibbed()`) or the local player is gibbed (`sess.health <= -40`).

3. **Water entry/exit/underwater & ladder sound parity (`ClientUpdateMovementSurfaceSounds` `0x1000d320`)**:
   - Reversed `ClientUpdateMovementSurfaceSounds` (`0x1000d320`): underwater loop `0x3d` every `12.0s`, waist-depth `0x24` (`StepWade.wav`, `0.6s`), feet-depth `0x25` (`StepSlosh.wav` when present, `0.3s`/`0.4s`), and ground material footsteps (`0.3s`/`0.5s`).
   - Verified `water_in.wav`, `water_out.wav`, `player_underwater.wav`, `Player/StepLadder.wav`, and `player/stepwade.wav` against shipped `NMG/HTT/Data/Sounds` (`StepSlosh.wav` is absent from shipped `Data/Sounds/player/`, so `ShineNative` keeps `player/stepwade.wav` for `water_level >= 1`).

## Verification
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `537 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded (`9.03s`)
- `bash scripts/update_progress.sh`: exited `0`
