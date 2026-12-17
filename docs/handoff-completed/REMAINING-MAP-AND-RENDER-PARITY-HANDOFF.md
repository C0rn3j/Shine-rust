# Remaining Map and Render Parity Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-GRENADE-AND-BOT-ANIM-HANDOFF.md` have been investigated and implemented:
- **Grenade Launcher Floor Bounce & Explosion (`src/frontend/sdl3_window/player_loop.rs`)**:
  - Reversed `FireWeaponGrenadeLauncher` (`0x1011c230`), `GrenadeBounceTouchCallback` (`0x1005ecd0`), and `GrenadeFuseThink` (`0x1005ec70`) in `ShineEng.dll`.
  - Settled floor-resting grenades when vertical bounce speed falls below `40.0` and gated `Hgrenb1a.wav`/`Hgrenb2a.wav` on `max_impact_speed > 40.0` to eliminate rapid floor-bounce sound spam.
- **Bot Weapon Aiming Pose (`src/frontend/map_view/types.rs`, `tests.rs`)**:
  - Reversed `PlayPlayerStandingWeaponAnim` (`0x10115c00`) and `PlayPlayerRunningWeaponAnim` (`0x10115d40`) in `ShineEng.dll`.
  - Updated `bot_animation_slots` to select weapon-specific `staying_*` / `running_*` actions instead of always falling back to pistol-lowered animations.
- **Wall-Stuck Collision Recovery (`src/frontend/map_view/sim.rs`)**:
  - Reversed `PlayerStepSlideMove` (`0x1011f300`) and `PlayerSlideMoveWithGravity` (`0x1011eb00`) in `ShineEng.dll` and added bounded `box_solid` seam-unstuck nudging in `step_player_with_actors`.

## Connected Items Still Partial or Unimplemented
1. **Post-Landing Lateral Slide After Jump + Brief WASD (`sim.rs`)**
   - Reverse ground friction / air-to-ground landing transition in `ShineEng.dll` (`PlayerMove` / `ApplyFriction`) to fix the brief lateral slide when releasing WASD right before landing from a jump.

2. **Map 4 (`Archaic Future`) Sludge Material & Sky Ceiling Collision (`loader.rs`, `sim.rs`, `render`)**
   - Check why Map 4 renders lava instead of green sludge and why rockets collide with the sky ceiling in `ShineNative` compared to `ShineEng.dll` / `RendOGL.dll`.

3. **Map 3 Light Bleed & Waterline Pixels / `Enter` Mirror & CTF Flag Flicker (`renderer`, `render.rs`)**
   - Investigate the remaining visual parity issues from `TODO.md` (Map 3 lightmap/portal bleed and waterline boundary pixels, `Enter` mirror portal/stencil pass, and CTF flag flickering).
