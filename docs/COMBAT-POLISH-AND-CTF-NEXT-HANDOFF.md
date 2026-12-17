# Combat Polish & CTF Next Handoff

Connected gameplay/HUD/effects parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Sonic shockwave quake/wind physics (`0x10061cc0`, `w_sonicmaxquakeamplitude`, `w_sonicquakewavelength`, `w_sonicquake_h_waveamplitude`, `w_sonicmaxwindspeed`, `w_sonic_gamma_of_wind`)**:
   - Create/reverse the Sonic projectile think function at `0x10061cc0` in `/ShineEng.dll` and implement its radial wind impulse and camera quake wave in `ShineNative`.

2. **CTF & player status sprites (`ClientEmitPlayerStatusSprite` `0x1000f4f0`, `ClientEmitPlayerFlagTrailEffects` `0x1000efe0`)**:
   - Reverse media IDs `0x45..0x4a` in `ClientEmitPlayerStatusSprite` (`0x1000f4f0`) and implement 3rd-person team/status sprites and carried CTF flag model/dlight rendering on bots in `ShineNative`.

3. **Tactical leg view-bob & arm-damage aim sway (`ClientUpdateViewBobAndAngles` `0x1001cd60`, `StepViewWeaponBobOrSpring`)**:
   - Reverse `StepViewWeaponBobOrSpring` and apply Tactical leg-damage `view_spring_3` damping/stiffness scaling and arm-damage aim sway (`tactical_organ_damage[1]`) in `ShineNative`.
