# Remaining Grenade and Bot Animation Handoff

## Scope Note
Do **not** implement any multiplayer features at this time.

## Current State
The items from `REMAINING-WEAPON-AND-PICKUP-PARITY-HANDOFF.md` have been investigated and implemented:
- **Pickup Respawn Times & Ammo/Weapon Values (`src/frontend/map_view/types.rs`, `loader.rs`, `sim.rs`, `player_loop.rs`)**:
  - Reversed `GetItemRespawnDurationById` (`0x10064760`) and `CItemDef` in `ShineEng.dll`: added `PickupKind::respawn_delay()` (`20s` armor, `30s` health/ammo/weapons, `10s` rocket launcher, `90s` supersonic, `120s` megahealth/powerups), updated `pickup_spec_for_classname` weapon/ammo counts (including `ammo_elektra`), and clamped ammo pickups to `PickupKind::max_ammo_for_weapon`.
- **Weapon Pickup Switch Animation (`src/frontend/sdl3_window/player_loop.rs`)**:
  - Reversed `PickupWeaponItem` (`0x1011a910`) -> `SelectEntityNextWeapon` (`0x1011ab90`): updated weapon pickup handling to trigger `WeaponSwitchState::Holster` instead of instant weapon switching.
- **Breakable Screen Damage (`docs/TODO.md`)**:
  - Reversed `InitializeBreakableOrMoverOnSpawn` (`0x1006c8a0`) and `SingleRules.scr`: confirmed `func_breakable` defaults to `30.0` HP (matching `ShineNative`), so Tactical mode (`w_pistol_damage = 30`, `w_machinegun_damage = 50`) breaks 30-HP screens in 1 bullet while Arcade (`10` / `14`) takes 3.

## Connected Items Still Partial or Unimplemented
1. **Grenade Launcher Floor Bounce & Explosion (`sim.rs`, `player_loop.rs`)**
   - Reverse grenade projectile physics / floor bounce / minimum bounce velocity / debounce sound in `ShineEng.dll` to fix rapid floor-bounce sound spam and match original grenade bounce & explosion behavior.

2. **Bot Weapon Aiming Pose (`sim.rs`, `render.rs`)**
   - Reverse third-person player/bot upper-body weapon aiming animation (`UpdatePlayerUpperBodyWeaponAnim` / `PlayThirdPersonWeaponFiringAnimation`) in `ShineEng.dll` so bots hold their weapon aimed rather than snapping arms up only during the firing frame.

3. **Metal Refinery Wall-Stuck Collision (`sim.rs`, `loader.rs`)**
   - Investigate player/bot movement/slide collision on Metal Refinery (`refinery.slv`) against `ShineEng.dll` player/brush trace handling to prevent getting stuck in walls.
