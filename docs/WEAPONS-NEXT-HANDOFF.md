# Connected weapon gaps handoff

Follow-up work connected to `WEAPONS-HANDOFF.md` in `ShineEng.dll` and `ShineNative`:

1. **Sonic projectile explosion & shockwave physics (`VolumeBuhhUpdateObjectForces`, `SupersonicExplode`)**:
   - Reverse `SonicProjectile` think/touch/explosion in `ShineEng.dll` (`0x1005fa60..0x10060000`, `0x1006250d`) and implement the OG `ExpSonic0.ses` + `ShockWave.ses` + `SonicCloud.ses` (`0x52`) sequence, expanding shockwave damage/knockback, and `w_sonic*` cvars.

2. **Weapon switching animations & empty-ammo auto-switch (`SwitchToBestAvailableWeaponOnEmpty`)**:
   - Reverse the `switching_*` descriptors (`aStats[1]` / `nPending_weapon` holster + draw sequence) and `SwitchToBestAvailableWeaponOnEmpty` (`0x1011adf9`) priority order so switching weapons plays the holster/draw animations and running out of ammo auto-switches like OG.

3. **Rules-profile cvar overrides (`SingleRules.scr`, `DMRules.scr`, `TeamRules.scr`, `CTFRules.scr`)**:
   - Parse and apply `w_*` weapon variables (`w_hyperblaster_damage`, `w_sonic_shot_size`, `w_rifle_delay`, `w_missile_speed`, `w_missile_damage`, etc.) for Arcade vs Tactical profiles instead of fixed defaults in `WEAPONS`.

4. **Projectile muzzle offsets & screen-aim adjustment**:
   - Reverse `CalculateHandedWeaponOffset` and `AdjustWeaponAimForScreenPosition` for Rocket Launcher, Grenade Launcher, and hitscan weapons so all projectiles/traces originate from their OG weapon offsets rather than a generic 16-unit forward offset.
