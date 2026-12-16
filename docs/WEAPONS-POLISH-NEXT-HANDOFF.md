# Weapons & Combat Polish Next Handoff

Connected weapon/gameplay parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Bot rocket jumping (`CheckBotCanRocketJump` `0x100e1a30`)**:
   - Implement bot rocket-jump triggers when navigating vertical shortcuts with Rocket Launcher (`5`) in Arcade mode (`tactical_mode == false`, `health >= 40`, `skill >= 5`).

2. **Weapon-specific muzzle flash & shell casing bone attachment**:
   - Align third-person and first-person muzzle flash dynamic light colors/radii (`g_aClient_weapon_media`) and shell ejection origins with weapon bone transforms.

3. **Tactical armor vs. hit-location order (`SpawnEntityHitBloodAndDecals` + `ApplyEntityDamageAndKnockback` `0x101131e0`)**:
   - Unify player and bot armor absorption before Tactical hit-location multipliers (`0.5x`/`1.0x`/`1.4x`) and `tct_knockback_factor` / `tct_self_radius_damage_factor`.
