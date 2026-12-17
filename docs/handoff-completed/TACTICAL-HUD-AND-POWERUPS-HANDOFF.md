# Tactical HUD & Powerups Handoff (Completed)

All items in this handoff have been reversed in `/ShineEng.dll`, annotated in Ghidra, and implemented in `ShineNative`:

1. **Tactical body-region HUD diagram & head-damage view jitter (`ClientDrawHudAtlasIcon` `0x10022ff0`, `CEntity::GetEntityInventoryItemFlags` `0x1005c320`, `ClientUpdateViewBobAndAngles` `0x1001cd60`)**:
   - Verified `nOrgan_state` packed 3-bit layout (`0..2` torso, `3..5` arms, `6..8` legs, `9..11` head; `0` = `<= 14`, `1` = `15..=49`, `2` = `>= 50`; bit `2` (`4`) = bleeding `> tct_critical_piersing`; bit `14` (`0x4000`) = `bAuto_heal_active`).
   - Added `tactical_organ_state_bits` in `map_view.rs`, replaced `tactical_leg_damage: i16` with `tactical_organ_damage: [i16; 4]` in `ActiveGameSession` (tracking torso, legs, and projectile hit-location damage/bleed), added `draw_tactical_body_diagram_hud` in `sdl3_window.rs` using `Interface/iface` with exact OG coordinates/colors and `0.3s` blink cadence + medipack icon at `(21, h - 130)`, and added head-damage view jitter when `tactical_organ_damage[3] >= 15`.

2. **Sonic (`8`) preparation/charge timing (`ThinkWeaponSupersonic` `0x1011daa0`, `SonicWaveSpawnOrPrepare` `0x10061c00`, `g_cvar_w_sonicpreparebuhhhtime` `0x101775b8`)**:
   - Reversed `SonicWaveSpawnOrPrepare` (`0x10061c00`, created and named in Ghidra) and `g_cvar_w_sonicpreparebuhhhtime` (`0x101775b8`, default `"0.7"`).
   - Verified `ThinkWeaponSupersonic` (`0x1011daa0`) and `ClientDispatchSnapshotEvent` case `0x53` (`SonicPreShot.ses` for `1.5s` at `BarrelEnd`) already match `ShineNative`'s `2 * frame_time` schedule (fire at frame `32`, `fly.wav` at frame `35`, end at frame `60`), and added `w_sonicpreparebuhhhtime` parsing to `WeaponRulesOverrides`.

3. **Powerup visual/audio feedback (`UpdatePlayerTimersAndPowerups` `0x10118190`, `ClientEmitPlayerFlagTrailEffects` `0x1000efe0`)**:
   - Verified `nPowerup_bits` dynamic lights (`0x40` Fatality `[0.4, 0.93, 0.91]`, `0x80` Boomerang `[0.95, 0.82, 0.35]`, `0x100` Protector `[0.3, 0.92, 0.45]`, radius `200..231` at `z + 25.0`) and looping powerup sounds (`items/protector.wav`, `items/boomer.wav`, `items/fatality.wav`).
   - Added `RenderOptions::player_powerup_bits` + player powerup dlights in `map_view.rs`, and `SfxPlayer::powerup_loop` (`update_powerup_loop`) in `sdl3_window.rs`.
