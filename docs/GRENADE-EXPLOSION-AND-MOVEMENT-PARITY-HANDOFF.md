# Grenade Explosion and Movement Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `AI-COOLDOWN-AND-GLASS-DAMAGE-HANDOFF.md` have been investigated and implemented:
- **AI Weapon Cooldown Parity (`AICallback_RLAUNCHER_Fire_Check_3` `0x100b40c0`, `ThinkWeaponShotgun` `0x1011c9d0`)**:
  - Updated bot `fire_cooldown` in `src/frontend/map_view/sim.rs` to enforce each weapon's fire animation interval (including `WEAPONS[4].fire_interval.max(rules.rifle_delay)` for Rifle and `>= 0.85s` for Shotgun) plus skill-based reaction delay `(9 - skill) * scale`.
- **Breakable Screen / Glass Damage Calculation (`ClientTriggerSurfaceEffectAtPoint` `0x1000ab60`)**:
  - Guarded `trigger_surface_flare_at_point` in `src/frontend/sdl3_window/player_loop.rs` when a hit strikes an unbroken `func_breakable` (`!broke`), so non-fatal hits against breakable screens/glass no longer extinguish nearby flare surfaces on the first bullet.

## Connected Items Still Partial or Unimplemented
1. **Grenade Launcher Explosion Parity (`TODO.md`: Grenade launcher explosion)**
   - Reverse grenade projectile/explosion spawning and radius damage in `ShineEng.dll` (`FireWeaponGrenadeLauncher` `0x1011c230` and grenade think/explode) and verify explosion VFX/SFX/damage parity in `src/frontend/sdl3_window/player_loop.rs`.

2. **Jump-Landing Horizontal Momentum Parity (`TODO.md`: Jumping and moving before landing)**
   - Reverse player ground friction / landing velocity clamping (`Pmove` / `PM_Friction` in `ShineEng.dll`) to investigate why releasing WASD right before landing can cause brief residual horizontal slide in `src/frontend/map_view/sim.rs`.
