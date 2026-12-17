# HUD, Audio & Combat Next Handoff

Connected gameplay/HUD parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Fatality powerup effect (`aPowerups[6]` / `UseItemFatality` `0x10119530`)**:
   - Reverse where `aPowerups[6]` (`+0x1bc`) is read in `/ShineEng.dll` (weapon fire-rate / speed / reload boost) and implement its gameplay effect in `ShineNative`.

2. **Powerup & Medipack HUD indicators + `usemedipack` keybind**:
   - Display active `Boomerang`, `Protector`, and `Fatality` timers plus `medipacks` count on the `ShineNative` HUD, and bind `H` (or `[Player]` config) to `usemedipack`.

3. **Sonic (`8`) wind/cloud physics (`w_sonicmaxwindspeed`, `w_sonicquakeamplitude`)**:
   - Reverse Sonic wind push and cloud damage falloff in `/ShineEng.dll` and align `ShineNative`'s `sonic_clouds`.
