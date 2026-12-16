# Weapons, Bot Navigation & Combat Polish Handoff (Completed)

All three items have been reversed in `/ShineEng.dll` and implemented in `ShineNative`:

1. **Bot projectile dodging & self-damage avoidance (`AICallback_FightingEvas_Think` `0x100bcc60`, `CheckBotEvasionStrafePosClear` `0x100bda90`)**:
   - Implemented `LoadedMap::bot_strafe_clear` (64-unit box clearance + 80-unit floor check), combat evasion strafing within 512 units, incoming enemy projectile dodging within 320 units, and explosive (`3`/`5`) wall-clearance fallback to avoid self-damage.

2. **Damped viewmodel lag (`StepDampedSpringVector3` `0x1001bdc0`)**:
   - Implemented `ViewWeaponSpring` in `sdl3_window.rs` using `v_mViewKolbasa_*` constants (`follow_rate = 1.7`, `impulse_scale = 2.5`, `damping = 0.0002`, `stiffness = 5.95`, `+ 5.5` on `+Z`) and folded `view_weapon_spring.offset` into `v_gun_offset` in `LoadedMap::render`.

3. **Tactical mode world health item suppression (`tct_healthitem_in_tactical` `0x10188928`)**:
   - Documented `g_cvar_tct_healthitem_in_tactical` in Ghidra (`InitializeTypedItemEntityOnSpawn` `0x100657a0`), parsed `tct_healthitem_in_tactical` in `parse_weapon_rules_from_script`, and suppressed `PickupKind::Health` healing in Tactical mode unless `tct_healthitem_in_tactical != 0`.
