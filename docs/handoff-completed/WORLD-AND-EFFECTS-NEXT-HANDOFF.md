# World & Effects Handoff (Completed)

Implemented and verified in `/ShineEng.dll` and `ShineNative`:

1. **Weapon drop on death (`PlayerDie` `0x10116d40`, `DropPlayerActiveWeaponOnDeath` `0x10116b90`, `SpawnDroppedItemEntity` `0x10118d00`)**:
   - Ghidra (`/ShineEng.dll`): Created and documented `PlayerDie` (`0x10116d40`), documented `DropPlayerActiveWeaponOnDeath` (`0x10116b90`: drops non-pistol active weapon with ammo > 0 for `45.0s`), and saved `/ShineEng.dll`.
   - `ShineNative` (`src/frontend/map_view.rs`, `src/frontend/sdl3_window.rs`): Added `PickupItem::despawn_timer`, `LoadedMap::drop_weapon_at` (`45.0s` one-shot floor-dropped pickup), bot `drop_weapon_pending` flush on death in `step_bots_with_rules_and_projectiles`, player weapon drop on bot kill in `sdl3_window.rs`, and unit test `drop_weapon_at_spawns_one_shot_pickup_and_despawns_after_45s`.

2. **Third-person held weapon & death camera (`ClientCalculateThirdPersonCamera` `0x10014cf0`, `PlayerDie` `0x10116d40`)**:
   - `ShineNative` (`src/frontend/map_view.rs`, `src/frontend/sdl3_window.rs`): Attached the active held weapon model to `weapon_bone` in third-person rendering (`RenderOptions::third_person_player`) and added `ActiveGameSession::death_cam` (`2.0s` respawn delay orbiting toward the killer yaw `aStats[8]`, skippable with Fire after `0.5s`).

3. **Player footstep cadence & tactical stealth (`UpdatePlayerSpeedAndBobCycle` `0x10122380`)**:
   - Ghidra (`/ShineEng.dll`): Documented `UpdatePlayerSpeedAndBobCycle` (`0x10122380`).
   - `ShineNative` (`src/frontend/sdl3_window.rs`): Replaced fixed-interval ground footsteps with `ActiveGameSession::bob_cycle` half-cycle crossings and suppressed footsteps in Tactical mode when crouching (`SDLK_C`) or walking quietly (`speed < 190.0`).

## Verification
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `535 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded (`8.85s`)
- `bash scripts/update_progress.sh`: exited `0`
