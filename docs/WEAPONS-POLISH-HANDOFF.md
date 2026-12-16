# Weapon polish handoff

Connected weapon gaps to reverse and implement next in `ShineEng.dll` and `ShineNative`:

1. **Holster/draw viewmodel transitions (`SelectEntityNextWeapon`, `PlayWeaponChangeSoundAndClearPending`)**:
   - `ShineNative` switches `active_weapon` immediately on key/wheel/auto-switch instead of playing the current weapon's holster frames (`aStats[1]` / `nPending_weapon`), swapping `nWeapon_model_index` on completion (`0x1011ab20`), and playing the new weapon's `switching_*` draw frames before `nWeapon_state = 1`.

2. **Shotgun pellet count & spread (`w_shotgun_nlead`, `w_shotgun_hspread`, `w_shotgun_vspread`)**:
   - `DMRules.scr` sets `w_shotgun_nlead = 16`, `w_shotgun_hspread = 1200`, `w_shotgun_vspread = 1200`, whereas `ShineNative` still uses a fixed 8-pellet `PELLETS` array and divides `dmg / 8`. Wire `sess.weapon_rules.shotgun_pellets` and spread into shotgun firing.

3. **Weapon handedness & screen-aim adjustment (`CalculateHandedWeaponOffset`, `AdjustWeaponAimForScreenPosition`)**:
   - Support left/center/right handedness (`+0x3ec`: `0` right, `1` left, `2` center) and `AdjustWeaponAimForScreenPosition` (`0x1011bf20`) for non-center viewmodes.

4. **Weapon kickback & knockback (`w_*_kick`, `ApplyEntityDamageAndKnockback`)**:
   - Apply `w_pistol_kick`, `w_machinegun_kick`, `w_shotgun_kick`, `w_rifle_kick`, `w_hyperblaster_kick` from rules scripts to bot/player hitscan knockback and viewmodel/camera kick (`aKick_origin` / `aKick_angles`).
