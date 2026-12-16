# Weapon polish handoff (completed)

## Current state

All four items from this handoff have been implemented in `ShineNative`:

1. **Holster/draw viewmodel transitions (`SelectEntityNextWeapon`, `PlayWeaponChangeSoundAndClearPending`)**:
   - Added `weapon_switch_frames`, `switch_weapon_frame`, and `switch_weapon_pose` in `map_view.rs`.
   - Added `WeaponSwitchState` (`Holster` -> swap `active_weapon` + play `weapon/change.wav` -> `Draw`) in `sdl3_window.rs` for key/wheel/auto-switch weapon changes, blocking firing while a switch transition is active.

2. **Shotgun pellet count & spread (`w_shotgun_nlead`, `w_shotgun_hspread`, `w_shotgun_vspread`)**:
   - `WeaponRulesOverrides` now parses `w_shotgun_nlead`, `w_shotgun_hspread`, and `w_shotgun_vspread` from rules scripts (`16` pellets, `1200` spread in `DMRules.scr`).
   - Shotgun firing in `sdl3_window.rs` emits `shotgun_pellets` rays with `(hspread / 8192.0, vspread / 8192.0)` spread and `w_shotgun_damage` per pellet (`FireWeaponShotgun` `0x1011c720`).

3. **Weapon handedness (`CalculateHandedWeaponOffset`)**:
   - Added `weapon_hand` (`0` = right, `1` = left, `2` = center; console command `hand 0|1|2`), mirroring projectile/beam `right` offsets via `handed_right_sign` and mirroring viewmodel X in `LoadedMap::render` when `weapon_hand == 1`.

4. **Weapon kickback & knockback (`w_*_kick`, `ApplyEntityDamageAndKnockback`)**:
   - `WeaponRulesOverrides` parses `w_pistol_kick`, `w_machinegun_kick`, `w_shotgun_kick`, `w_rifle_kick`, and `w_hyperblaster_kick`.
   - Added `LoadedMap::damage_bot_ray_knockback` applying `(knockback * 500.0 / 200.0) * dir` to hit bots (`ApplyEntityDamageAndKnockback` `0x101131e0`).

## Verification

- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `526 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded
- `bash scripts/update_progress.sh`: exited `0`
