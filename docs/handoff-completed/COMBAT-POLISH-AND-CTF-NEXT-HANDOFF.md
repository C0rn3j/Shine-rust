# Combat Polish & CTF Handoff (Completed)

All items in this handoff have been reversed in `/ShineEng.dll`, annotated in Ghidra, and implemented in `ShineNative`:

1. **Sonic shockwave quake/wind physics (`VolumeBuhhApplyNearbyImpulse` `0x10061cc0`, `g_cvar_w_sonicmaxquakeamplitude` `0x10177540`, `g_cvar_w_sonicquakewavelength` `0x10177568`, `g_cvar_w_sonicquake_h_waveamplitude` `0x10177590`)**:
   - Reversed `VolumeBuhhApplyNearbyImpulse` (`0x10061cc0`) and documented the three Sonic quake cvars as `ShineConsoleVariable` in `/ShineEng.dll` (`500`, `256`, `0.8`).
   - Added `sonic_max_quake_amplitude`, `sonic_quake_wavelength`, and `sonic_quake_h_wave_amplitude` parsing to `WeaponRulesOverrides`, implemented `LoadedMap::apply_sonic_cloud_impulse` (`apply_sonic_cloud_impulse_to_bots`) in `map_view.rs`, and applied the radial vertical lift + horizontal sine wave + Tactical view kick to the player in `sdl3_window.rs`.

2. **CTF & player status sprites (`ClientEmitPlayerStatusSprite` `0x1000f4f0`, `ClientEmitEntitySpriteEffect` `0x1000f440`, `ClientPrecacheGameMedia` `0x1000b770`)**:
   - Reversed media IDs `0x45..0x4a` (`PlSprUnconnect.ses`, `PlSprInMenu.ses`, `PlSprInConsole.ses`, `PlSprTalk.ses`, `PlSprPause.ses`, `PlSprFriend.ses`) at `origin + [0, 0, 70.0]`.
   - Loaded `PlSprFriend` in `ImpactAnimSet` (`map_view.rs`), added `RenderOptions::team_game`, and rendered `PlSprFriend.ses` above living teammate bots (`team == 1`) in Team/CTF modes (alongside existing `ctf_visuals` carried flag models/dlights).

3. **Tactical leg view-bob & arm-damage aim sway (`ClientUpdateViewBobAndAngles` `0x1001cd60`, `StepDampedSpringVector3` `0x1001bdc0`, `ClientCalculateViewWeaponTransform` `0x10014650`)**:
   - Reversed `StepDampedSpringVector3` (`0x1001bdc0`) and `ClientCalculateViewWeaponTransform` (`0x10014650`).
   - Updated `ViewWeaponSpring::step` in `sdl3_window.rs` to apply Tactical leg-damage `view_spring_3` damping/stiffness scaling (`0.8`/`0.6` impulse scale, `0.015` damping, `4.2`/`3.8` stiffness) and arm-damage aim sway (`tactical_organ_damage[1]`).
