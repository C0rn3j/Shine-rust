# Weapon parity follow-up handoff

Remaining weapon/gameplay parity items to reverse and implement next:

1. **Viewmodel camera kick (`aKick_origin`, `aKick_angles`) & `v_Gun_X/Y/Z`**:
   - Apply per-weapon `aKick_origin` / `aKick_angles` camera/viewmodel recoil from `FireWeapon*` and respect `v_Gun_X/Y/Z` offsets instead of fixed viewmodel drop.

2. **Tactical hit-location damage & bleeding (`ApplyEntityDamageAndKnockback` `0x101131e0`, `tct_*` cvars)**:
   - Implement Tactical mode hit-location multipliers (torso `1.0`, limbs `0.5`, head `1.4`) and `tct_*` bleed/medipack cvars parsed from `*.scr` `.ModGame 'Tactical'`.

3. **Bot weapon firing & AI weapon selection**:
   - Align bot weapon cadences, projectile speeds/models, and Elektra/Sonic bot firing with the updated player `WEAPONS` / `WeaponRulesOverrides` behavior.
