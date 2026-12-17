# Blood Splatter and Language Selection Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `GRENADE-EXPLOSION-AND-MOVEMENT-PARITY-HANDOFF.md` have been investigated and implemented:
- **Grenade Launcher Explosion Parity (`FireWeaponGrenadeLauncher` `0x1011c230`)**:
  - Updated grenade TTL expiration in `src/frontend/sdl3_window/player_loop.rs` to trigger flare breaks, burn surface marks, and explosion debris sprays alongside shockwave, sound, and splash damage.
- **Jump-Landing Horizontal Momentum Parity (`ExecutePlayerMoveStep` `0x101225d0`, `PlayerApplyMovementFriction` `0x1011f9f0`)**:
  - Applied `apply_ground_friction` on the landing transition frame (`!was_on_ground && *on_ground && wish_xy == [0.0, 0.0]`) in `src/frontend/map_view/sim.rs` to eliminate brief residual horizontal slide after releasing movement keys right before touchdown.

## Connected Items Still Partial or Unimplemented
1. **World Blood Splatter Parity (`TODO.md`: OG blood splatter)**
   - Reverse blood/gibs splatter decal projection onto nearby walls/floors when hitting enemies, getting hit, or gibbing (`ApplyEntityDamageAndKnockback` `0x101131e0`, `SpawnPlayerDeathDropPickup` / blood spray callbacks in `ShineEng.dll`), and project directional blood decals onto nearby surfaces in `src/frontend/sdl3_window/player_loop.rs` and `src/frontend/map_view/sim.rs`.

2. **Language Selection Parity (`TODO.md`: Language selection)**
   - Reverse localization/language table loading in `ShineEng.dll` / `Shine.exe` and expose language selection in `ShineNative` settings/UI.
