# Weapons, Tactical Movement & View-Spring Handoff

Connected weapon/gameplay parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Tactical leg-damage jump/movement penalty (`tct_min_leg_damage`, `tct_max_leg_damage`, `tct_min_jump_speed`)**:
   - Reverse xrefs to `tct_min_leg_damage` (`0x101898b8`), `tct_max_leg_damage` (`0x101898a4`), and `tct_min_jump_speed` (`0x10189890`) in `StepPlayerMovementSimulation` / `ExecutePlayerMoveStep`.
   - Parse these cvars in `parse_weapon_rules_from_script` and apply leg-damage jump/speed throttling in `ShineNative` when `tactical_mode` is active.

2. **Viewmodel spring-bob & run-tilt (`v_mViewKolbasa_*`, `v_RunPitch/Roll`, `v_BobPitch/Roll/Up`)**:
   - Reverse `StepViewWeaponBobOrSpring` called by `ClientCalculateViewWeaponTransform` (`0x10014650`) and `ClientApplyFirstPersonViewOffsets` (`0x10015030`).
   - Port the damped spring lag (`v_mViewKolbasa_aphases_accel`, `avel_accel`, `aconst_deccel`, `a_deccel`) and camera run/bob pitch & roll into `ShineNative`.

3. **Bot projectile firing & item pickup parity**:
   - Spawn actual `Projectile` instances (grenades, rockets, hyperblaster plasma, sonic waves) when bots fire projectile weapons instead of instant hitscan-style damage, and let bots pick up world weapon/ammo/health items (`step_pickups`).
