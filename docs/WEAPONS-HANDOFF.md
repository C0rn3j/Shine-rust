# Native weapons handoff

## Scope and evidence

`ShineNative` now models the original `ShineEng.dll` frame-event firing state machines, weapon animation cadences, ammo sharing/costs, and projectile/laser visuals for all nine weapons. Runtime visual/audio parity in a live match remains unverified, and rules-script overrides (`SingleRules.scr`, `DMRules.scr`, etc.) are not yet loaded.

The selected original is `../Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`,
loaded in Ghidra as `/ShineEng.dll` at image base `0x10000000`.

## Ghidra annotations added

- Functions in `/ShineEng.dll`:
  - `OnRocketLauncherReadyEvent` (`0x1011cea0`), `FireWeaponRocketLauncher` (`0x1011cec0`), `ThinkWeaponRocketLauncher` (`0x1011d030`)
  - `FireWeaponPistol` (`0x1011d190`), `FireWeaponRifle` (`0x1011cbb0`)
  - `OnSonicFlySoundEvent` (`0x1011d890`), `OnSonicFinishFireAnim` (`0x1011d8b0`), `FireWeaponSupersonic` (`0x1011d8f0`), `ThinkWeaponSupersonic` (`0x1011daa0`)
  - `OnElektraStartLoopAnim` (`0x1011dc10`), `OnElektraFinishStopAnim` (`0x1011dc60`), `OnElektraFinishSwitchAnim` (`0x1011dc90`), `FireWeaponElektraTick` (`0x1011dd10`), `ThinkWeaponElektra` (`0x1011df00`)
  - `ServerFireHitscanAndSpawnImpact` (`0x1011b060`)
  - `InitializeRocketProjectile` (`0x1005f260`)
- Globals in `/ShineEng.dll`:
  - `g_nW_sonic_shot_size` (`0x10190778`, `int`, default `100`)
  - `g_flW_missile_speed` (`0x10176f3c`, `float`)

## Implemented in `ShineNative`

1. **Frame-event firing for all 9 weapons (`src/frontend/sdl3_window.rs`, `src/frontend/map_view.rs`)**:
   - **Pistol (`0`)**: plays `50..60`, fires on frame `51` (`1 * frame_time`).
   - **MachineGun (`1`)**: `MachinegunEvents` plays `20..23` startup (fires at frame `21`), then loops `31..45` at `1.5 * frame_time` firing on `31, 34, 37, 40, 43`, and plays `24..30` on release.
   - **Shotgun (`2`)**: plays `20..35`, fires on frame `22`, then plays `70..115` (`0.8 * frame_time`) + `shotgun_reload.wav` if ammo remains.
   - **Grenade Launcher (`3`)**: plays `20..30`, fires on frame `21`, then `70..87` + `gl/reload.wav` if ammo remains.
   - **Rifle (`4`)**: plays `20..25`, fires on frame `21`, then `59..61` (`30 * 2.12 * frame_time`).
   - **Rocket Launcher (`5`)**: plays `20..75` at normal `frame_time`, fires on frame `21`, ready-again at frame `40` (`20 * frame_time`).
   - **HyperBlaster (`6`)**: `23..33` startup, `34..46` loop (`34, 37, 40, 43, 46`), `170..200` release.
   - **Elektra (`7`)**: `ElektraEvents` waits through the `20..30` (`10 * frame_time`) startup before starting `elektra_fire_loop.wav` and firing `FireWeaponElektraTick` (`damage = 7`, `1` ammo per tick) on `30..50`, then plays `50..60` on release.
   - **Sonic (`8`)**: plays `20..60` at `2.0 * frame_time` (`2.64s` total), triggers `SonicPreShot.ses` + `weapon/supersonic/shot.wav` at frame `20`, spawns `SonicProjectile` at frame `32` (`w_ssonic_speed = 500.0`, spawn offset `eye + (0,0,-8) + right * 7`), and plays `weapon/supersonic/fly.wav` at frame `35`. Removed the incorrect `polyBeamSonic0` beam on Sonic fire.

2. **Elektra laser (`PulserRibbon.ses`) (`src/frontend/map_view.rs`)**:
   - `PulserRibbon` in `weapon_actions.ses` has no `ClientEffect` block, so `parse_poly_blend_spec` previously returned `None` and `impact_anims.pulser_ribbon` was never loaded. Added a fallback loader for `gfx/pulser_ribbon` (`ONE ONE` blend), fixed `CurvedSpriteEffect` `flags` from `100` to `8` (matching `ClientSpawnRandomCurvedSpriteAndMark`), and enabled `PulserRibbon` spawning on sky/miss shots as well as hits.

3. **Sonic ammo sharing & cost (`src/frontend/sdl3_window.rs`, `src/frontend/map_view.rs`)**:
   - `GetPlayerWeaponAmmoCount` (`0x1011acc0`) maps both `weapon_hyperblaster` and `weapon_supersonic` to `ammo_cells` (`aAmmo[2]`, slot `6` in `ShineNative`), and `weapon_supersonic` requires and consumes `w_sonic_shot_size` (`100`). Added `weapon_ammo_slot` across pickups, firing checks, ammo deduction, and HUD display.

4. **Rocket projectile orientation (`src/frontend/map_view.rs`)**:
   - `load_simple_smd` now calls `mesh.prepare_rigid_player_preview()` (matching pickup and flag SMDs) so `level/rocket.smd` (and `grenade.smd`, `grenadeDebris.smd`, `cartridge.smd`) uses its skeleton bind pose (`Joint1`, nose aligned along `+X`) instead of raw bone-local coordinates.

## Verification

- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `526 passed; 0 failed` (including `rocket_smd_aligns_along_x_after_rigid_pose`, `machinegun_elektra_and_sonic_ammo_slot_match_og`, and `weapon_cadences_follow_descriptor_event_estimates`).
- `cargo test --test native_launch`: `1 passed; 0 failed`.
- `cargo build --release --bin ShineNative`: succeeded.
- `bash scripts/update_progress.sh`: exited `0`.
