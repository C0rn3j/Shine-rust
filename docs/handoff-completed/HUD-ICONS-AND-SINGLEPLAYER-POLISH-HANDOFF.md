# HUD Icons & Singleplayer Polish Handoff (Completed)

## Completed & Verified

1. **Bottom-Right Current Weapon HUD Icon (`ClientDrawCurrentWeaponHudIcon` `0x10023a70`) & Ammo/Health Blinking (`ClientDrawStatusHud` `0x10022430`)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientLoadWeaponHudIcons` (`0x100239d0`) and `ClientDrawCurrentWeaponHudIcon` (`0x10023a70`); added plate comments on `0x100239d0`.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Loaded all 9 `iweapon/*.tga` textures (`pistol`, `machineGun`, `shotgun`, `glauncher`, `rifle`, `rlauncher`, `hyperblaster`, `elektra`, `sonic`) into `weapon_hud_icons`.
     - Rendered the active `85x64` weapon HUD icon at `(w - 85, h - 64)` with `(0.753, 0.753, 0.753, 1.0)` tint.
     - Added `0.3s` red blink for `< 25` health, `< 25` armor, and `< 10` ammo, plus `> 100` overcharge color.

2. **In-Game Player Portrait & Team Frame (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `CommandMenuFindPlayerIconByModelName` (`0x10024d60`) and `CommandMenuInitializeLabelsAndIcons` (`0x10024de0`); added plate comments on both.
   - **`ShineNative`** (`src/frontend/sdl3_window.rs`):
     - Loaded the 9 shipped `interface/*_hi.tga` portrait textures (`baster`, `cat`, `fatman`, `KC_301F`, `lr300`, `paul`, `RD_600M`, `Rock_Ray`, `ron`) into `player_portraits`.
     - Rendered the `64x64` portrait at the bottom-center-left (`h - 70.0`) with a team-colored border frame in team modes.

3. **Dynamic Light & Corona Polish (Weapon Muzzle Dlights & Rocket/Plasma Dynamic Lights)**:
   - **Ghidra (`/ShineEng.dll`)**: Reversed `ClientQueueWeaponModelAndEffect` (`0x100149b0`) and `ClientUpdateWeaponProjectileObject` (`0x10017130`); added plate comments on both.
   - **`ShineNative`** (`src/frontend/map_view.rs`):
     - Verified existing projectile dlights (`3`, `5`, `6`, `8`) and player muzzle flash dlights (`weapon_fire_elapsed <= 0.02`, radius `200 + (time & 0x31)`).
     - Added bot firing muzzle flash dlights for living bots within the `0.02s` muzzle window.
