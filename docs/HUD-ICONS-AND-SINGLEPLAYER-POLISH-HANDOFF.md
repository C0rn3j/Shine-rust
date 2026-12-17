# HUD Icons & Singleplayer Polish Handoff

Connected singleplayer, HUD, and rendering parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative` (avoid implementing multiplayer features):

1. **Bottom-Right Current Weapon HUD Icon (`ClientDrawCurrentWeaponHudIcon` `0x10023a70`) & Ammo/Health Blinking (`ClientDrawStatusHud` `0x10022430`)**:
   - Reverse `ClientLoadWeaponHudIcons` in `/ShineEng.dll` and render the shipped `85x64` weapon HUD icon texture at `(w - 85, h - 64)` plus `< 25` health/armor and `< 10` ammo `0.3s` red blink in `ShineNative`.

2. **In-Game Player Portrait & Team Frame (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`)**:
   - Reverse `CommandMenuFindPlayerIconByModelName` in `/ShineEng.dll` and render the `64x64` player portrait icon (and team border frame in team modes) at `(w / 2 - 98, h - 70)` in `ShineNative`.

3. **Dynamic Light & Corona Polish (Weapon Muzzle Dlights & Rocket/Plasma Dynamic Lights)**:
   - Reverse `ClientAddDynamicLight` / `ClientEmitMuzzleLight` in `/ShineEng.dll` and attach dynamic lights to active projectiles and muzzle flashes in `ShineNative`.
