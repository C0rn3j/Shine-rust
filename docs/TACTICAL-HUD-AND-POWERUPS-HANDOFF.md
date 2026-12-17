# Tactical HUD & Powerups Next Handoff

Connected gameplay/HUD parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Tactical body-region HUD diagram (`ClientDrawHudAtlasIcon` `0x10022ff0`, `GetEntityInventoryItemFlags` `0x1005c320`)**:
   - Reverse `GetEntityInventoryItemFlags` (`0x1005c320`) to verify the packed 3-bit layout of `nOrgan_state` (legs, torso, arms, head) and draw the Tactical organ-damage/bleed indicator on the `ShineNative` HUD.

2. **Sonic (`8`) preparation/charge timing (`ThinkWeaponSupersonic` `0x1011daa0`, `w_sonicpreparebuhhhtime` `0x101775b8`)**:
   - Reverse `w_sonicpreparebuhhhtime` (`0x101775b8`) and temp event `0x53` in `/ShineEng.dll` and align Sonic's charge/wind-up timing in `ShineNative`.

3. **Powerup visual/audio feedback (`UpdatePlayerTimersAndPowerups` `0x10118190`)**:
   - Reverse powerup screen tints, 3rd-person aura/effects, and expiration warning sounds in `/ShineEng.dll` and implement them in `ShineNative`.
