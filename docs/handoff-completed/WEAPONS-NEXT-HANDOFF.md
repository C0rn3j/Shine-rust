# Connected weapon gaps handoff (completed)

## Current state

All four items from this handoff have been reversed in `/ShineEng.dll` and implemented in `ShineNative`:

1. **Sonic explosion & `VolumeBuhh` cloud (`VolumeBuhhAdvanceEffectStages`, `VolumeBuhhUpdateObjectForces`, `VolumeBuhhApplyNearbyImpulse`)**:
   - `SonicProjectile` now uses `trace_world_box` (`[-4, -4, -4]..[4, 4, 4]`), triggers `ShockWave` + `SonicCloud` (`ttl = w_sonic_life_time = 3.0`), and spawns an active `sonic_clouds` volume that applies continuous `VolumeBuhhUpdateObjectForces` damage (`(w_soniccloudmaxdamage * dist * dt) / w_sonicdamagecloudradius`) to bots via `LoadedMap::apply_sonic_cloud_damage` and radial wind force (`w_sonicmaxwindspeed`) to the player.

2. **Empty-ammo auto-switch (`SwitchToBestAvailableWeaponOnEmpty`)**:
   - Added `best_available_weapon_on_empty` (`8` down to `0`, respecting `weapon_ammo_slot` and `w_sonic_shot_size`) and wired it into out-of-ammo firing checks when `auto_switch_weapon` is enabled, playing `weapon/noammo.wav` and `weapon/change.wav`.

3. **Rules-profile cvar overrides (`SingleRules.scr`, `DMRules.scr`, `TeamRules.scr`, `CTFRules.scr`)**:
   - Added `WeaponRulesOverrides` and `parse_weapon_rules_from_script` in `map_view.rs`, loaded per-session in `sdl3_window.rs` for `Arcade` vs `Tactical` profiles (`w_*_damage`, `w_shotgun_nlead`, `w_grenade_damage_radius`, `w_missile_damage_radius`, `w_rifle_delay`, `w_sonic_shot_size`, `w_sonic_life_time`, `w_sonicdamagecloudradius`, `w_soniccloudmaxdamage`, `w_sonicmaxwindspeed`).

4. **Projectile muzzle offsets (`FireWeaponGrenadeLauncher`, `FireWeaponRocketLauncher`, `FireWeaponSupersonic`, `FireWeaponHyperblaster`)**:
   - Grenade Launcher (`3`): `eye + forward * 2.0 + right * 7.0 - (0, 0, 15.0)`.
   - Rocket Launcher (`5`): `eye` (`(0, 0, viewheight)`).
   - HyperBlaster (`6`): `hyperblaster_spawn_position` (`eye + right * 6.0 - (0, 0, 8.0)`, rounded).
   - Sonic (`8`): `eye + right * 7.0 - (0, 0, 8.0)`.

5. **Ghidra annotations**:
   - Renamed `FireWeaponShotgun` (`0x1011c720`), `FireWeaponGrenadeLauncher` (`0x1011c230`), `ThinkWeaponShotgun` (`0x1011c9d0`) and saved `/ShineEng.dll`.

## Verification

- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `526 passed; 0 failed`
- `cargo test --test native_launch`: `1 passed; 0 failed`
- `cargo build --release --bin ShineNative`: succeeded
- `bash scripts/update_progress.sh`: exited `0`
