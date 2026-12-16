# Weapon parity follow-up handoff (Completed)

All three items have been reversed in `/ShineEng.dll` and implemented in `ShineNative`:

1. **Viewmodel camera kick (`aKick_origin`, `aKick_angles`) & `v_Gun_X/Y/Z`**:
   - Verified in Ghidra (`FireWeapon*`, `ClientQueueFirstPersonWeaponModel` `0x10014a80`, `ClientCalculateViewWeaponTransform` `0x10014650`, `NetworkWritePlayerStateDelta` `0x10001cc0`): `aKick_origin` (`-2.0 * forward`) and `aKick_angles[0]` (`-2.0`) are set in `FireWeapon*`, while `ClientQueueFirstPersonWeaponModel` offsets the viewmodel along `aForward`/`aRight`/`aUp` using `v_Gun_X/Y/Z` (`g_cvar_v_Gun_X/Y/Z`) plus `(v_fov - 90.0) * -0.2` when `v_fov > 90.0`.
   - Implemented `v_gun_offset` + `v_gun_x`/`v_gun_y`/`v_gun_z` console commands, applied `v_gun_offset` and dedicated viewmodel `recoil_kick` in `LoadedMap::render` Pass 6, and applied subtle camera pitch recoil kick in `sdl3_window.rs`.

2. **Tactical hit-location damage & bleeding (`ApplyEntityDamageAndKnockback` `0x101131e0`, `ProcessPlayerEntityDamageAndPhysics` `0x101183b0`, `ApplyMedipackTacticalHealing` `0x101187d0`)**:
   - Reversed Tactical hit-location selection (`dz < 30.0` legs `0.5x`, `30.0 <= dz <= viewheight - 4.0` torso `1.0x`, `> viewheight - 4.0` head `1.4x`), `tct_*` cvars, per-frame bleed calculation (`(bleed - tct_critical_piersing) * tct_piersing_factor + tct_piersing_damage`), floor blood drop threshold (`tct_drop_of_blood`), and medipack healing.
   - Parsed `tct_*` cvars in `parse_weapon_rules_from_script`, added `tactical_hit_location_and_multiplier` / `tactical_bleed_dps`, `damage_bot_ray_tactical`, per-frame Tactical bleeding + floor blood drops for both player and non-robotic bots, and bleed reset on health pickup/respawn.

3. **Bot weapon firing & AI weapon selection (`UpdateBotCommandButtonStates` `0x100f7860`, `SelectBotWeaponIfOwned` `0x100f7b10`, `CheckOrRequestBotWeapon` `0x100af500`)**:
   - Confirmed OG bots generate `usercmd_t` button/weapon-switch flags and execute the shared `ServerProcessClientMoveCommand` -> `DispatchPlayerWeaponAction` path.
   - Added `LoadedMap::step_bots_with_rules` using `WeaponRulesOverrides`, aligned Sonic (`8`) ammo sharing (`ammo[6]`, `sonic_shot_size` `100`), `rifle_delay`, Elektra `0.1s` tick cadence, and `rules.damages` scaling.

4. **Ghidra annotations**:
   - Renamed `PlayThirdPersonWeaponFiringAnimation` (`0x10115fa0`) and `ApplyMedipackTacticalHealing` (`0x101187d0`), documented `g_cvar_v_Gun_X/Y/Z` and `g_cvar_tct_*` `ShineConsoleVariable` globals, saved `/ShineEng.dll`, and ran `scripts/update_progress.sh`.
