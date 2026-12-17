# Weapons & Combat Polish Next Handoff (Completed)

Implemented in `ShineNative` and documented in Ghidra (`/ShineEng.dll`):

1. **Bot rocket jumping (`CheckBotCanRocketJump` `0x100e1a30`, `StepBotNavigationPath` `0x100d2a20`)**:
   - Added `BotActor::can_rocket_jump(skill, rules)` matching OG Arcade conditions (`!tactical_mode`, `skill >= 5`, `owned_weapons[5]`, `ammo[5] >= 1`, `on_ground && !crouching`, `health >= 40`, `tct_self_radius_damage_factor <= 0.7`, `effective_hp - 15.0 >= missile_damage * self_factor`).
   - Wired patrol-graph vertical shortcut rocket jumping in `LoadedMap::step_bots_with_rules_and_projectiles` and explosive splash knockback (`1600.0 / mass` self-RJ impulse in Arcade mode) in `LoadedMap::damage_bots_splash_with_rules`.

2. **Weapon-specific muzzle flash & shell casing bone attachment (`ClientQueueWeaponModelAndEffect` `0x100149b0`, `ClientEjectShotgunShellCasing` `0x100163d0`, `ClientEjectBulletShellCasing` `0x10016810`)**:
   - Aligned first-person muzzle flash dynamic light (`<= 0.02s` window) with viewmodel forward/right/up + `weapon_hand` sign, and third-person bot muzzle flash dynamic light with `bot.yaw` forward/right offsets.
   - Aligned first-person shell casing ejection with `handed_right_sign(sess.weapon_hand)` and third-person bot shell casing ejection with `bot.yaw` (`BotStepResult::shot_yaws`) at `source.z - 6.0`.

3. **Tactical armor vs. hit-location order (`ApplyArmorDamageAbsorption` `0x10113cf0`, `ApplyEntityDamageAndKnockback` `0x101131e0`, `ApplyRadiusDamageToEntities` `0x10113e50`)**:
   - Renamed `SpawnEntityHitBloodAndDecals` (`0x10113cf0`) to `ApplyArmorDamageAbsorption` in `/ShineEng.dll` and documented `g_cvar_tct_self_radius_damage_factor` (`0x10188810`), `g_cvar_tct_knockback_factor` (`0x10188860`), and `g_cvar_bot_damage_factor` (`0x10188900`).
   - Parsed `tct_knockback_factor` and `tct_self_radius_damage_factor` in `parse_weapon_rules_from_script`.
   - Added `apply_armor_absorption` (Arcade `0.7x` / `dmg*0.7 - 2`, Tactical torso `0.75 + armor*0.0005` vs limbs/head `0.15x`) and applied armor absorption before Tactical hit-location multipliers (`0.5x`/`1.0x`/`1.4x`) for both bots (`damage_bot_ray_tactical`) and the local player (`sdl3_window.rs`).
