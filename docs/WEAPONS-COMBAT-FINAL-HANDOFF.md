# Weapons & Combat Final Handoff

Connected weapon/gameplay parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Tactical medipack item & organ/bleed recovery (`ApplyMedipackTacticalHealing` `0x101187d0`)**:
   - Implement holdable medipack pickup/activation in `ShineNative` using `tct_medipack_power`, `tct_medipack_piersing_factor`, and `tct_medipack_damage_factor` to heal Tactical organ damage and reduce/stop bleeding.

2. **Tactical `tct_buhhh_kick_factor` & Sonic shockwave/cloud physics (`0x10188838`)**:
   - Reverse `g_cvar_tct_buhhh_kick_factor` (`0x10188838`) xrefs in `/ShineEng.dll` and align Sonic (`8`) wind/shockwave knockback & damage falloff in Tactical vs Arcade mode.

3. **Powerup multipliers (`aPowerups[7]` Quad Damage / Protection)**:
   - Reverse powerup pickup & expiration in `ApplyEntityDamageAndKnockback` (`0x101131e0`) and `ClientUpdateAndQueueSnapshotObject`, and implement Quad Damage (`4.0x` outgoing, `2.0x` incoming) in `ShineNative`.
