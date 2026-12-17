# HUD, Audio & Combat Next Handoff (Completed)

Implemented in `ShineNative` and documented from `/ShineEng.dll`:

1. **Fatality, Boomerang & Protector HUD indicators (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`)**:
   - Reversed `ClientDrawTimedHudAndTeamIndicators` (`0x10023e20`), confirming `si_fatality`, `si_boomerang`, and `si_protector` countdowns (`20.0s`) on the right side of the HUD.
   - Added right-side `FATALITY`, `BOOMER`, and `PROTECT` countdown panels to the `ShineNative` HUD.

2. **Medipack HUD indicator & `usemedipack` keybind (`ClientDrawHudAtlasIcon` `0x10022ff0`, `InputDispatchBindingAction` `0x1005d170`)**:
   - Reversed `InputDispatchBindingAction` (`0x1005d170` case `0x12` -> `usemedipack`) and `ClientDrawHudAtlasIcon` (`0x10022ff0`, `nOrgan_state & 0x4000` medipack icon).
   - Bound `H` (`b'h' as u32`) to `usemedipack` in `sdl3_window.rs` and added the `MEDI: N [H]` HUD indicator when `medipacks > 0`.

3. **Sonic (`8`) wind/cloud damage falloff (`LoadedMap::apply_sonic_cloud_damage`)**:
   - Fixed `apply_sonic_cloud_damage` in `map_view.rs` to use `(1.0 - dist / radius)` falloff (stronger near the cloud center, matching `sonic_clouds` wind push) and `apply_armor_absorption`.
