# Weapons, Tactical Movement & View-Spring Handoff (Completed)

All three items have been reversed in `/ShineEng.dll` and implemented in `ShineNative`:

1. **Tactical leg-damage jump/movement penalty (`tct_min_leg_damage`, `tct_max_leg_damage`, `tct_min_jump_speed`)**:
   - Reversed `GetEntityHealthFactorNormalized` (`0x1005c410`), `PlayerTryGroundJump` (`0x101204d0`), `CheckPlayerJumpInput` (`0x10120580`), and `tct_min_leg_damage` (`30.0`), `tct_max_leg_damage` (`100.0`), `tct_min_jump_speed` (`120.0`).
   - Parsed `tct_min_leg_damage`, `tct_max_leg_damage`, and `tct_min_jump_speed` in `parse_weapon_rules_from_script`, added `tactical_jump_speed`, tracked `tactical_leg_damage` on `ActiveGameSession`, and throttled jump velocity in `sdl3_window.rs` when `tactical_mode` is active.

2. **Viewmodel spring-bob & run-tilt (`v_mViewKolbasa_*`, `v_RunPitch/Roll`, `v_BobPitch/Roll/Up`)**:
   - Reversed `StepViewWeaponBobOrSpring` (`0x1001bc50`), `StepDampedSpringVector3` (`0x1001bdc0`), and `v_RunPitch` (`0.002`), `v_RunRoll` (`0.005`), `v_BobPitch` (`0.002`), `v_BobRoll` (`0.002`), `v_BobUp` (`0.005`).
   - Implemented `viewmodel_bob_angles` (per-axis viewmodel pitch/yaw/roll stride bob + idle sway, `0.25x` rocket launcher scale) and subtle camera bob tilt in `LoadedMap::render`.

3. **Bot projectile firing & item pickup parity**:
   - Fixed `BotActor::take_pickup` so Sonic (`8`) weapon/ammo pickups credit `ammo[6]` (cells) and Health pickups clear Tactical bleeding.
   - Added `owner_bot` to `Projectile` and `projectiles` to `BotStepResult` so bots spawn real `Projectile` instances for Grenade Launcher (`3`), Rocket Launcher (`5`), HyperBlaster (`6`), and Sonic (`8`) with player hit/explosion detection in `sdl3_window.rs`.

4. **Ghidra annotations**:
   - Documented `g_cvar_tct_min_leg_damage`, `g_cvar_tct_max_leg_damage`, `g_cvar_tct_min_jump_speed`, `g_cvar_v_RunPitch`, `g_cvar_v_RunRoll`, `g_cvar_v_BobPitch`, `g_cvar_v_BobRoll`, and `g_cvar_v_BobUp` in `/ShineEng.dll`, saved the program, and ran `scripts/update_progress.sh`.
