# Weapons & Combat Final Handoff (Completed)

Implemented in `ShineNative` and documented in Ghidra (`/ShineEng.dll`):

1. **Tactical medipack item & organ/bleed recovery (`ApplyMedipackTacticalHealing` `0x101187d0`)**:
   - Documented `g_cvar_tct_medipack_power` (`0x10177b30`), `g_cvar_tct_medipack_piersing_factor` (`0x10177b58`), and `g_cvar_tct_medipack_damage_factor` (`0x10177b80`) in `/ShineEng.dll`.
   - Added `PickupKind::Medipack` (`item_medipack`), `apply_medipack_tactical_healing` (stops critical bleeding `> tct_critical_piersing` first, then remaining bleed, then splits remaining power 50/50 between HP up to 100 and organ damage), `usemedipack` console command in `sdl3_window.rs`, and bot medipack auto-use.

2. **Tactical `tct_buhhh_kick_factor` & Sonic shockwave/cloud physics (`0x10188838`, `ApplyRadiusDamageToEntities` `0x10113e50`)**:
   - Documented `g_cvar_tct_buhhh_kick_factor` (`0x10188838`) in `/ShineEng.dll`.
   - Parsed `tct_buhhh_kick_factor` in `parse_weapon_rules_from_script`, updated `damage_bots_splash_with_rules` to use OG quadratic `(radius^2 - dist_sq) / radius^2` falloff and `tct_buhhh_kick_factor` knockback scaling, and applied `tct_buhhh_kick_factor` to Sonic (`8`) self-splash knockback in `sdl3_window.rs`.

3. **Powerup multipliers (`UpdatePlayerTimersAndPowerups` `0x10118190`, `UseItemFatality` `0x10119530`, `UseItemBoomerang` `0x10119560`, `UseItemProtector` `0x10119590`)**:
   - Created and named `UseItemFatality` (`aPowerups[6]`, `20.0s`), `UseItemBoomerang` (`aPowerups[7]`, `20.0s`), and `UseItemProtector` (`aPowerups[8]`, `20.0s`) in `/ShineEng.dll`.
   - Implemented `boomer_timer` (`4x` outgoing damage, `2x` incoming damage), `protector_timer` (`+5` HP and `+5` armor every `1.0s` up to `200`), and `fatality_timer` (`20.0s`) for both bots and the local player.
