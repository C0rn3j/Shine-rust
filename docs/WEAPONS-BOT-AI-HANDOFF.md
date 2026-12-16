# Weapons, Bot Navigation & Combat Polish Handoff

Remaining weapon/gameplay parity item to reverse in `/ShineEng.dll` and implement in `ShineNative` (items 2 and 3 from the previous pass are now complete):

1. **Bot projectile dodging & self-damage avoidance**:
   - Reverse `CheckBotDangerAndDodge` / rocket-jump avoidance so bots strafe/jump away from incoming rockets/grenades and avoid firing explosives into nearby walls.

## Completed in this pass (`bdf093f`..HEAD)
- **Damped viewmodel lag (`StepDampedSpringVector3` `0x1001bdc0`)**: Implemented `ViewWeaponSpring` in `sdl3_window.rs` using `v_mViewKolbasa_*` constants (`follow_rate = 1.7`, `impulse_scale = 2.5`, `damping = 0.0002`, `stiffness = 5.95`, `+ 5.5` on `+Z`) and folded `view_weapon_spring.offset` into `v_gun_offset` in `LoadedMap::render`.
- **Tactical mode world health item suppression (`tct_healthitem_in_tactical` `0x10188928`)**: Documented `g_cvar_tct_healthitem_in_tactical` in Ghidra (`InitializeTypedItemEntityOnSpawn` `0x100657a0`), parsed `tct_healthitem_in_tactical` in `parse_weapon_rules_from_script`, and suppressed world `PickupKind::Health` healing in Tactical mode unless `tct_healthitem_in_tactical != 0`.
