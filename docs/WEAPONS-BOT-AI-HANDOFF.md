# Weapons, Bot Navigation & Combat Polish Handoff

Connected weapon/gameplay parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Bot projectile dodging & self-damage avoidance**:
   - Reverse `CheckBotDangerAndDodge` / rocket-jump avoidance so bots strafe/jump away from incoming rockets/grenades and avoid firing explosives into nearby walls.

2. **Full damped viewmodel lag (`StepDampedSpringVector3` `0x1001bdc0`)**:
   - Port the 3-axis damped spring lag state (`g_Client_view_weapon_spring` / `v_mViewKolbasa_*`: `aphases_accel = 0.7`, `avel_accel = 4.0`, `aconst_deccel = 0.0002`, `a_deccel = 4.95`) so the first-person weapon lags smoothly behind rapid pitch/yaw turns and landing impacts.

3. **Tactical mode world medipack / bandage & armor hit-location interaction**:
   - Reverse `tct_healthitem_in_tactical` (`0x10188928`) and verify whether health pickups are suppressed/converted to medipacks in Tactical mode, and apply armor absorption before/after Tactical hit-location multipliers as in `ApplyEntityDamageAndKnockback`.
