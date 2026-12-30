# Weapon Reloading, Switching, and Animations (`ShineEng.dll` / `RendOGL.dll`)

Static addresses refer to the selected 32-bit baselines:
- `Bin/ShineEng.dll`: SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: SHA-256 `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

Ghidra is the canonical source for names, types, and comments. All timing values below are derived from static disassembly of `ShineEng.dll`, `RendOGL.dll`, and the shipped `.sms` animation files under `NMG/HTT/Data/models/`.

---

## 1. Core Data Structures & Globals

### Weapon IDs (`EWeaponId`) & `g_aItem_defs` (`0x10189c08`, `CItemDef[256]`)

`g_aItem_defs` is a 256-entry table (`stride = 100` bytes, `0x10189c08..0x10190008`). Indices `0..8` are the 9 weapons (`nItem_type == 1`), `9..28` are ammo/health/armor/flags/powerups.

| ID | Classname | First-Person Model (`+0x24`) | 3P Hands Model (`+0x1c`) | Floor Model (`+0x18`) | Ammo (`+0x30`) | Ammo Slot (`+0x3c`) | `pWeaponthink` (`+0x10`) |
|---:|---|---|---|---|---|---:|---|
| 0 | `weapon_pistol` | `pistol/pistol.smd` | `hands/pistol.smd` | `level/pistol.smd` | `NULL` (infinite) | 3 | `WeaponUse_Pistol` (`0x1011d320`) |
| 1 | `weapon_machinegun` | `machinegun/machinegun.smd` | `hands/machinegun.smd` | `level/machinegun.smd` | `ammo_bullets` | 3 | `ThinkWeaponMachineGun` (`0x1011c0e0`) |
| 2 | `weapon_shotgun` | `shotgun/shotgun.smd` | `hands/shotgun.smd` | `level/shotgun.smd` | `ammo_shells` | 0 | `ThinkWeaponShotgun` (`0x1011c9d0`) |
| 3 | `weapon_grenadelauncher` | `glauncher/glauncher.smd` | `hands/glauncher.smd` | `level/glauncher.smd` | `ammo_grenades` | 4 | `WeaponUse_GrenadeLauncher` (`0x1011c5c0`) |
| 4 | `weapon_railgun` | `rifle/rifle.smd` | `hands/rifle.smd` | `level/rifle.smd` | `ammo_slugs` | 5 | `WeaponUse_Railgun` (`0x1011cd00`) |
| 5 | `weapon_rocketlauncher` | `rlauncher/rlauncher.smd` | `hands/rlauncher.smd` | `level/rlauncher.smd` | `ammo_rockets` | 1 | `ThinkWeaponRocketLauncher` (`0x1011d030`) |
| 6 | `weapon_hyperblaster` | `hyperblaster/hyperblaster.smd` | `hands/hyperblaster.smd` | `level/hyperblaster.smd` | `ammo_cells` | 2 | `WeaponUse_Hyperblaster` (`0x1011d6f0`) |
| 7 | `weapon_elektra` | `elektra/elektra.smd` | `hands/elektra.smd` | `level/elektra.smd` | `ammo_elektra` | 6 | `ThinkWeaponElektra` (`0x1011df00`) |
| 8 | `weapon_supersonic` | `supersonic/supersonic.smd` | `hands/supersonic.smd` | `level/supersonic.smd` | `ammo_cells` | 2 | `ThinkWeaponSupersonic` (`0x1011daa0`) |

See [Sonic explosion](SONIC-EXPLOSION.md) for impact, damage, wind, and client effects,
and [First-person viewmodels, fire effects & dynamic lights](FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md)
for the client muzzle flash, shell casing RNG, and `RendOGL` dynamic-light pipeline.

All 9 weapons share `pPickup = PickupWeaponItem` (`0x1011a910`) and `pDrop = DropPlayerWeaponItem` (`0x1011aa80`).

The [C++ item table](../decomp/src/ShineEng/item_defs.cpp) has 29 populated
records followed by 227 zero records. The [pickup handlers](../decomp/src/ShineEng/items.cpp)
use the table index as event `0x3b`'s argument. Clients with item prediction
receive the event via player state; other players use the entity event queue.
`PickupArmorItem` (`10119220`) caps total armor at 200, or 500 when
`new_game_test` equals `0x1d9e2`. The armor entries' 50 and 100 are pickup
amounts. Fatality, Boomerang and Protector set their expiry to game time
plus 20 seconds, even if an earlier pickup is still active.

The [armor calculation](../decomp/src/ShineEng/entity_damage.cpp)
(`10113cf0`) computes absorbed damage separately from armor loss. Arcade
absorbs 70% and subtracts two from that amount for wear. Tactical location
0 absorbs `damage * (0.75 + armor * 0.01f * 0.05)` and wears by
`damage * 0.25 - 1`. Locations −1, 1, 2 and 3 absorb 15% and wear by
`damage * 0.1 - 0.5`. Other tactical locations return the original damage
without wear. Damage flag `2` bypasses armor. Wear and remaining armor are
clamped at zero, and conversion to integer truncates.

`DropPlayerWeaponItem` refuses to drop the equipped weapon when its ownership
bit is set. Otherwise `SpawnDroppedItemEntity` (`10118d00`) starts the item
40 units above the owner, scales forward by 80, replaces the vertical
component with 400, adds the owner's velocity and halves the result. The
weapon drop schedules think ID 2 after 45 seconds and clears the ownership bit.

Key runtime index fields inside `CItemDef` (100 bytes):
- `+0x4c` `nWorld_model_index` — floor pickup model index
- `+0x50` `nClient_view_model_index` — client first-person viewmodel index (loaded when `g_nClient_predict_active != 0`)
- `+0x54` `nHands_model_index` — 3rd-person world held weapon attached to player bone `"Weapon"` (`R_wrist`)
- `+0x58` `nPickup_sound_index` — sound played on snapshot event `0x3b`
- `+0x5c` `nPickup_icon_handle` — 2D HUD/sprite effector handle (`si_*`)
- `+0x60` `nServer_view_model_index` — server first-person viewmodel index (loaded when `g_nClient_predict_active == 0`)

### `CPlayerState` Weapon Fields (`size = 0x67c`)

| Offset | Field | Type | Role |
|---:|---|---|---|
| `+0x166` | `aStats[1]` | `short` | `ps->weapon_switchto`: pending weapon target for the viewmodel state machine (`-1` when none) |
| `+0x168` | `aStats[2]` | `short` | Active weapon ID (`0..8`) |
| `+0x172` | `aStats[7]` | `short` | Owned weapon bitmask (`1 << weapon_id`); respawn sets `0x0001` (Pistol only) |
| `+0x1e4` | `aAmmo[16]` | `short[16]` | Ammo counts indexed by `CItemDef::nAmmo_type_or_tag` (`0=shells, 1=rockets, 2=cells, 3=bullets, 4=grenades, 5=slugs, 6=elektra`) |
| `+0x21c` | `nWeapon_muzzle_event` | `short` | Muzzle event code emitted at end of `ServerProcessClientMoveCommand` |
| `+0x228` | `nPending_weapon` | `int` | Pending weapon target for server 3rd-person switching and network `bWeapon_switch` (`-1` when none) |
| `+0x22c` | `nWeapon_model_index` | `int` | Currently bound first-person viewmodel index (`-1` on respawn, triggers initial Draw on first tick) |
| `+0x230` | `viewmodel_anim_state` | `CSmdModelAnimState` | 4-slot SMD animation state for the active viewmodel |
| `+0x3e4` | `nWeapon_state` | `EWeaponState` | `0 = NONE`, `1 = READY`, `2 = FIRING_LOOP`, `3 = BUSY` |
| `+0x3f0` | `dwWeapon_buttons` | `uint` | Current command button bits (`bit 0 = attack`) |
| `+0x428` | `nAutoswitch` | `int` | Synced from client userinfo `"cl_autoswitch"` in `ServerApplyClientUserInfo` (`0x1004df80`); default cvar `cl_AutoSwitch` (`0x1016e6f8`) is `"0"` |

### Animation Descriptors & Frame Events

The [C++ animation tables](../decomp/src/ShineEng/animation_defs.cpp)
preserve the shared action strings, event lists and callback pointers.
The six player death sequences have corresponding corpse descriptors that
hold the terminal frame. For example, `death_head_hit` spans frames 0–61
on the player and 61–61 on the corpse.

- **`CClientAnimDescriptor`** (36 bytes):
  `{ char *pAction_name, int nStart_frame, int nEnd_frame, int nLoop_start_frame, int nLoop_end_frame, CSmdActionFrameEvent *pFrame_events, uint dwFlags, void *pCompletion_callback, int nSlot_index }`
- **`CSmdActionFrameEvent`** (16 bytes, terminated by `nStart_frame == -1`):
  `{ int nStart_frame, int nEnd_frame, void *pMove_callback, void *pEvent_callback }`

Relevant `dwFlags` bits (verified in `RendOGL.dll` `OpenSmdAnimationAction` `0x2001f4d0`, `StartSmdAnimationActionWithFrameRanges` `0x2001b430`, `AdvanceSmdActionForward` `0x2001eb20`, `AdvanceSmdActionReverse` `0x2001ef10`):
- `0x00000001` — Reject start if the same action ID is already active in any slot (used by 3P `0x21` descriptors).
- `0x00000002` — Replace existing slot if the same action ID is active (used by all viewmodel descriptors).
- `0x00000004` — Looping (set automatically whenever `nLoop_start_frame >= 0`).
- `0x00000008` — Active slot bit (set on start, cleared when non-looping action completes).
- `0x00000020` — Blend mode `1` (used by 3P upper-body `switching_*` descriptors).
- `0x00000800` — **Ready/interruptible tag**: checked by `ThinkWeapon*` when `nWeapon_state == WEAPON_STATE_READY`:
  - `(aSlots[0].dwFlags & 0x800) == 0` → dispatches weapon Idle descriptor (which has `0x802`).
  - `(aSlots[0].dwFlags & 0x800) != 0` → player may fire on this tick if `dwWeapon_buttons & 1`.
- `0x00040000` — Present on firing/reloading/MG-stop viewmodel descriptors (`0x40002`, where `0x800` is clear).
- `0x20000000` — Reverse playback (set automatically by `StartSmdAnimationActionWithFrameRanges` whenever `nEnd_frame < nStart_frame`).

### Key Timing Rules in `RendOGL.dll`

1. **Base `FrameTime`**: Every shipped weapon `<w>/<w>.sms` and every `switching_*` action in `players/soldier.sms` defines `Var 'FrameTime' ( 0.033 V0 )` (`0.033s` per frame, ~30.303 fps).
2. **Keyframe clamping**: `StartSmdAnimationActionWithFrameRanges` (`0x2001b430`) clamps `nStart_frame`, `nEnd_frame`, `nLoop_start_frame`, and `nLoop_end_frame` to the root track's keyframe limit (e.g., Rocket Launcher `126 → 125`, HyperBlaster `261 → 260`, Sonic `101 → 100`, Shotgun `151 → 150`, Elektra `101 → 100`).
3. **Post-dispatch `flFrame_time` scaling**: `InitializeSmdActionFrameRange` (`0x2001fa00`) schedules the **first** frame transition (`start -> start±1`) at `start_time + 0.033` *before* `ServerDispatchModelAnimationDescriptor` returns. Therefore, any weapon callback that multiplies `aSlots[0].flFrame_time` after dispatch leaves the first step at `1 × 0.033s` and scales all remaining `N - 1` steps:
   - **MachineGun Draw** (`88..58` reversed, `×1.5`): `0.033 + 29 × (0.033 × 1.5) = 1.4685s`
   - **Shotgun Reload** (`70..115`, `×0.8`): `0.033 + 44 × (0.033 × 0.8) = 1.1946s`
   - **Rifle Post-Fire Delay** (`59..61`, `×(30 × w_rifle_delay)`): `0.033 + 1 × (0.033 × 30 × 2.12) = 2.1318s` (at default `w_rifle_delay = 2.12`)
   - **Supersonic Fire** (`20..60`, `×2.0`): `0.033 + 39 × (0.033 × 2.0) = 2.607s` (`79 × 0.033s`); fire event at frame 32 = `23 × 0.033 = 0.759s`; fly sound at frame 35 = `29 × 0.033 = 0.957s`.

---

## 2. Weapon Switching State Machine

### Entry Points (All Call `SelectEntityNextWeapon` `0x1011ab90`)

| Trigger | Function | Checks |
|---|---|---|
| Manual `weapon <id>` | `HandleSelectWeaponByIndexCommand` (`0x10141380`) | Forwards to server if client; checks `aStats[7] & (1 << id)` (**no** ammo check) |
| Manual `weapprev` | `HandleSelectPreviousWeaponCommand` (`0x10141420`) | Cycles backward mod 256 for `nItem_type == 1`, owned bit in `aStats[7]`, and `GetPlayerWeaponAmmoCount() != 0` |
| Manual `weapnext` | `HandleSelectNextWeaponCommand` (`0x10141560`) | Cycles forward mod 256 with same ownership + ammo check |
| Autopickup | `PickupWeaponItem` (`0x1011a910`) | Grants weapon bit + ammo (clamped to `nMax_quantity`, Supersonic uses `g_cvar_w_sonic_shot_size.integer_value`); switches **only** if `ps->nAutoswitch != 0 && ps->aStats[2] != weaponId`. `PickupAmmoItem` (`0x10119040`) never switches |
| Empty auto-switch | `SwitchToBestAvailableWeaponOnEmpty` (`0x1011ad90`) | Plays `weapon/noammo.wav`; scans `g_aItem_defs` from `255` down to `0` for owned weapon with non-zero ammo `!= aStats[2]` |
| Bot AI | `SelectBotWeaponIfOwned` (`0x100f7b10`) | Checks alive, `0 <= id < 11`, and owned bit in `aStats[7]` |

`GetPlayerWeaponAmmoCount` (`0x1011acc0`) returns `9999` for Pistol (`pAmmo_name == NULL`), `aAmmo[tag]` for weapons 1–7, and `0` for Supersonic unless `aAmmo[2] >= g_cvar_w_sonic_shot_size.integer_value` (`100` in all shipped `.scr` rule files, cvar default `20`).

### Server Execution Flow (`SelectEntityNextWeapon` → `ThinkWeapon*`)

The [weapon callbacks](../decomp/src/ShineEng/weapon_callbacks.cpp) use the
same [item records](../decomp/src/ShineEng/item_defs.h) as pickup logic.
`SpawnOwnedProjectileEntity` (`1011c3c0`) limits the owner's time offset
to 100 ms and the available frame delta, with a lower bound of zero.
It backdates game time for `OnSpawn`, restores it before `LinkToWorld`,
then runs the first movement step with the offset as the frame delta.
The original double-precision delta passes through a `float` when saved.

1. **`SelectEntityNextWeapon(ent, nWeaponId)` (`0x1011ab90`)**:
   - Validates `0 <= nWeaponId < 11`, `g_aItem_defs[nWeaponId].nItem_type == 1`, `aStats[2] != nWeaponId`.
   - If `aStats[1] == nWeaponId && nPending_weapon == nWeaponId`, returns `true` (dedupe; does not restart holster).
   - Writes `ps->nPending_weapon = nWeaponId`, `ent->bWeapon_switch = nWeaponId`, `ps->aStats[1] = nWeaponId`.
   - Immediately starts server 3rd-person holster via `StartPlayerWeaponSwitchHolsterAnim(ent)` (`0x10114e70`).
2. **Viewmodel Holster (`ThinkWeapon*`, called every move command via `DispatchPlayerWeaponAction` `0x1011ac10`)**:
   - Checked before firing: `if (aStats[1] >= 0 && nWeapon_state != WEAPON_STATE_BUSY)`.
   - If currently `WEAPON_STATE_BUSY (3)` (mid-shot, mid-reload, MG startup/stop, HyperBlaster spin-up, Elektra startup, or already holstering), holster waits — and if already holstering, updating `aStats[1]` changes the destination weapon without restarting the holster animation.
   - If `WEAPON_STATE_READY (1)` or `WEAPON_STATE_FIRING_LOOP (2)` (including during Draw, sustained fire loops, HyperBlaster spin-down, or Elektra stop), dispatches `g_sAnimDesc_VM_<Old>_Holster`, sets `nWeapon_state = WEAPON_STATE_BUSY (3)`, and (for Supersonic and Elektra) clears `ent->bLoop_sound = 0`.
3. **Holster Completion (`PlayWeaponChangeSoundAndClearPending` `0x1011ab20`)**:
   - Promotes `aStats[2] = aStats[1]`, sets `aStats[1] = -1`, plays `weapon/change.wav`, and clears `ent->bLoop_sound = 0`.
4. **Viewmodel Draw (next `DispatchPlayerWeaponAction` tick)**:
   - Calls the new weapon's `ThinkWeapon*`.
   - Detects `nWeapon_model_index != GetOrLoadWeaponViewModel(aStats[2])`:
     - Updates `nWeapon_model_index`, `ent->bWeapon = aStats[2]`, clears `aStats[1] = -1` and `nPending_weapon = -1`.
     - Sets **`nWeapon_state = WEAPON_STATE_READY (1)`** immediately.
     - Dispatches `g_sAnimDesc_VM_<New>_Draw` with **`dwFlags = 0x802`**.
   - **Zero draw-lock delay**: because `nWeapon_state == READY` and `dwFlags & 0x800 != 0`, firing (or initiating another switch) is allowed on the very first tick of Draw, immediately cancelling the draw animation.
5. **Server 3rd-Person vs. Viewmodel Race**:
   - `StartPlayerWeaponSwitchHolsterAnim` (`0x10114e70`) → `OnPlayerWeaponHolsterAnimComplete` (`0x101150f0`) → `StartPlayerWeaponSwitchDrawAnim` (`0x10114fb0`) → `OnPlayerWeaponSwitchAnimComplete` (`0x10115110`).
   - `OnPlayerWeaponSwitchAnimComplete` does `if (nPending_weapon >= 0) { aStats[2] = nPending_weapon; nPending_weapon = -1; }`.
   - If the 3P holster+draw finishes *before* the viewmodel holster (for example Pistol 3P `0.660s` vs. Pistol VM holster `0.825s`, or switching while mid-reload), the 3P callback promotes `aStats[2]` early and cuts off the old viewmodel animation.

---

### Server hitscan

[`ServerFireHitscanAndSpawnImpact`](../decomp/src/ShineEng/weapon_projectiles.cpp)
(`1011b060`) exits during local weapon prediction. The server first traces
from the shooter's origin to the muzzle. If the muzzle is clear, tactical
mode adds `min(speed, pl_maxspeed) * w_run_spread / pl_maxspeed` to both
spread axes for effects other than 5. Effect 5 (pistol) uses
`w_max_lead_dist` for range; the default range is 8192. A blocked muzzle
skips the spread calculation and leaves the forward vector uninitialized
for subsequent impact processing.

## 3. Complete Per-Weapon Viewmodel Descriptors & Reload/Delay Timings

There is **no manual reload command or key** in Hired Team: Trial Gold; all reloading/cycling is post-fire animation driven by `CClientAnimDescriptor` + `CSmdActionFrameEvent`.

### Summary Table (`FrameTime = 0.033s`)

| ID | Weapon | Holster (`0x802`) | Draw (`0x802`, interruptible) | Idle (`0x802`) | Firing / Reloading / Stop |
|---:|---|---|---|---|---|
| 0 | **Pistol** | `230..255` (`0.825s`) | `255..340` (`2.805s`) | `50..50` | Fire `50..60` (`0.330s`, `0x40002`, shot @ `51`) → `PlayPistolIdleAndReady` (`READY`). |
| 1 | **MachineGun** | `100..88` **rev** (`0.396s`) | `88..58` **rev**, `×1.5` (`1.4685s`) | `20..20` | FireStart `20..23` (`0.099s`, `0x40002`, shot @ `21`, `OnMachineGunReadyEvent` sets `FIRING_LOOP` @ `22..23`) → `StartMachineGunFireLoopAnim`: FireLoop `31..45` (`×1.5`, shots @ `31,34,37,40,43`). Release in `FIRING_LOOP` or ammo 0 → `StopMachineGunFireAnim` (`BUSY`): FireStop `24..30` (`0.198s`, `0x40002`) → `PlayMachineGunIdleAndReady` (`READY`). |
| 2 | **Shotgun** | `120..130` (`0.330s`) | `140..150` (`0.330s`) | `150..151`→`150` | Fire `20..35` (`0.495s`, `0x40002`, shot @ `22`, increments `g_nShotgun_shots_pending_reload`) → `OnShotgunFireComplete`: if `shells == 0`, clears flag & returns to Idle/`READY` immediately (`0.495s` total); if `shells > 0`, plays `weapon/shotgun/shotgun_reload.wav` & dispatches Reload `70..115` with `×0.8` (`1.1946s`, total `1.6896s`) → `OnShotgunReloadComplete` (`READY`). |
| 3 | **GrenadeLauncher** | `30..50` (`0.660s`) | `50..101` (`1.683s`) | `100..100` | Fire `20..30` (`0.330s`, `0x40002`, shot @ `21`) → `PlayGrenadePostFireReloadAnim`: plays `weapon/gl/reload.wav` **only** if `grenades != 0`, but **always** dispatches Reload `70..87` (`0.561s`, `0x40002`, total `0.891s`) → `PlayGrenadeLauncherIdleAndReady` (`READY`). |
| 4 | **Rifle** (`weapon_railgun`) | `30..40` (`0.330s`) | `42..60` (`0.594s`) | `60..61` | Fire `20..25` (`0.165s`, `0x40002`, shot @ `21`) → `OnRifleFireComplete`: dispatches PostFireDelay `59..61` (`0x802`, still `BUSY`) with `×(30 × w_rifle_delay)` (`2.1318s` at default `2.12`, total `2.2968s`) → `PlayRifleIdleAndReady` (`READY`). |
| 5 | **RocketLauncher** | `75..100` (`0.825s`) | `100..126`→`125` (`0.825s`) | `75..75` | Fire `20..75` (`0x40002`, shot @ `21`); at frame `40` (`0.660s`), `OnRocketLauncherReadyEvent` sets `nWeapon_state = READY`. Next tick sees `flags & 0x800 == 0` and immediately snaps to Idle (allowing refire or switch at `0.660s` instead of waiting for frame 75 / `1.815s`). |
| 6 | **HyperBlaster** | `200..230` (`0.990s`) | `230..261`→`260` (`0.990s`) | `20..20` | SpinUp `23..33` (`0.330s`, `0x802`, `BUSY`, plays `start_1.wav`) → `StartHyperblasterSpinAndLoopSound` (`rotate.wav` loop, `FIRING_LOOP`): FireLoop `34..46` (`0x40002`, shots @ `34,37,40,43,46`). Release in `FIRING_LOOP` or ammo 0 → `StopHyperblasterFireAnimationAndSound` sets `READY` immediately, plays `stop.wav`, dispatches SpinDown `170..200` (`0.990s`, `0x802` — immediately interruptible by fire or switch). |
| 7 | **Elektra** | `60..80` (`0.660s`) | `80..100` (`0.660s`) | `101..101`→`100` | FireStart `20..30` (`0.330s`, `0x802`, `BUSY`) → `OnElektraStartLoopAnim` (`elektra_fire_loop.wav` loop, `FIRING_LOOP`): FireLoop `30..50` (`0x40002`, `FireWeaponElektraTick` on every frame `30..50`). Release in `FIRING_LOOP` or ammo 0 → `StopElektraFireAnimationAndSound` sets `READY` immediately, dispatches FireStop `50..60` (`0.330s`, `0x802` — immediately interruptible). |
| 8 | **Supersonic** | `60..80` (`0.660s`) | `80..101`→`100` (`0.660s`, completion starts `hum.wav` loop) | `101..101`→`100` | Fire `20..60` (`0x40002`, `BUSY`, `×2.0` after dispatch → `2.607s`; spawns event `0x53` `SonicPreShot.ses` & plays `shot.wav`; fires projectile @ frame `32` = `0.759s`; `OnSonicFlySoundEvent` plays `fly.wav` @ frame `35` = `0.957s`) → `OnSonicFinishFireAnim` (`READY`). |

### Viewmodel Descriptor & Frame-Event Addresses (`0x10190808..0x1019113c`)

| Weapon | Draw | Holster | Idle | Fire / Start | Secondary (Reload / Loop / Delay) | Stop | Frame-Event Table |
|---|---|---|---|---|---|---|---|
| MachineGun | `0x10190808` | `0x10190830` | `0x10190858` | `0x10190950` | `0x10190978` (FireLoop) | `0x101909a0` | `0x10190880` (`[13]`) |
| GrenadeLauncher | `0x101909c8` | `0x101909f0` | `0x10190a18` | `0x10190a60` | `0x10190a88` (Reload) | — | `0x10190a40` (`[2]`) |
| Shotgun | `0x10190ab0` | `0x10190ad8` | `0x10190b00` | `0x10190b48` | `0x10190b70` (Reload) | — | `0x10190b28` (`[2]`) |
| Rifle | `0x10190b98` | `0x10190bc0` | `0x10190be8` | `0x10190c30` | `0x10190c58` (PostFireDelay) | — | `0x10190c10` (`[2]`) |
| RocketLauncher | `0x10190c80` | `0x10190ca8` | `0x10190cd0` | `0x10190d28` | — | — | `0x10190cf8` (`[3]`) |
| Pistol | `0x10190d50` | `0x10190d78` | `0x10190da0` | `0x10190de8` | — | — | `0x10190dc8` (`[2]`) |
| HyperBlaster | `0x10190e10` | `0x10190e38` | `0x10190e60` | `0x10190e88` (SpinUp) | `0x10190f38` (FireLoop) | `0x10190eb0` (SpinDown) | `0x10190ed8` (`[6]`) |
| Supersonic | `0x10190f60` | `0x10190f88` | `0x10190fb0` | `0x10191008` | — | — | `0x10190fd8` (`[3]`) |
| Elektra | `0x10191030` | `0x10191058` | `0x10191080` | `0x101910a8` (FireStart) | `0x10191118` (FireLoop) | `0x101910d0` (FireStop) | `0x101910f8` (`[2]`) |

---

## 4. Third-Person Switching Animations & Client Prediction

The [server animation and death handlers](../decomp/src/ShineEng/player_animation.cpp)
use simulation time for model dispatch and game time for respawn. `PlayerDie`
passes victim, attacker and a floating-point score adjustment at `10116e0c`.
`FormatAndApplyClientDamageReport` adds that adjustment to the attacker's
frag count at `101199f6` before conversion to an integer. In the corpse
callback `BodyQueDie` (`10117560`), the third argument supplies the AI
event source; the corpse owner goes into a separate event parameter.

### Server & Client 3P `switching_*` Descriptors (`flags = 0x21`, `FrameTime = 0.033s`)

Server uses `slot = 0` (`0x10188b08..0x10188d84`, callbacks `OnPlayerWeaponHolsterAnimComplete` `0x101150f0` / `OnPlayerWeaponSwitchAnimComplete` `0x10115110`). Client uses `slot = 2` (`0x1016c878..0x1016caf4`, callbacks `ClientOnWeaponHolsterAnimComplete` `0x10010160` / `ClientOnWeaponDrawAnimComplete` `0x10010180`).

| Action (`soldier.sms`) | Holster Frames (sec) | Draw Frames (clamped / sec) | Server `SV3P` Holster / Draw | Client `CL3P` Holster / Draw |
|---|---:|---:|---|---|
| `switching_pistol` | `0..9` (`0.297s`) | `9..20` (`0.363s`) | `0x10188b08` / `0x10188b30` | `0x1016c878` / `0x1016c8a0` |
| `switching_machinegun` | `0..30` (`0.990s`) | `30..61`→`60` (`0.990s`) | `0x10188b58` / `0x10188b80` | `0x1016c8c8` / `0x1016c8f0` |
| `switching_shotgun2` | `0..17` (`0.561s`) | `16..35` (`0.627s`) | `0x10188ba8` / `0x10188bd0` | `0x1016c918` / `0x1016c940` |
| `switching_glauncher` | `0..35` (`1.155s`) | `35..66`→`65` (`0.990s`) | `0x10188bf8` / `0x10188c20` | `0x1016c968` / `0x1016c990` |
| `switching_rifle` | `0..35` (`1.155s`) | `35..71`→`70` (`1.155s`) | `0x10188c48` / `0x10188c70` | `0x1016c9b8` / `0x1016c9e0` |
| `switching_rlauncher` | `0..20` (`0.660s`) | `20..40`→`39` (`0.627s`) | `0x10188c98` / `0x10188cc0` | `0x1016ca08` / `0x1016ca30` |
| `switching_blaster` | `0..40` (`1.320s`) | `41..81`→`80` (`1.287s`) | `0x10188ce8` / `0x10188d10` | `0x1016ca58` / `0x1016ca80` |
| `switching_sonic` | `0..26` (`0.858s`) | `26..61`→`60` (`1.122s`) | `0x10188d38` / `0x10188d60` | `0x1016caa8` / `0x1016cad0` |

> **Original engine discrepancy**: `StartPlayerWeaponSwitchHolsterAnim` (`0x10114e70`) and `StartPlayerWeaponSwitchDrawAnim` (`0x10114fb0`) on the server map `case 7` (Elektra) to `switching_sonic` and let `case 8` (Supersonic) fall through to `switching_pistol`. Client-side `ClientStartWeaponSwitchAnimation` (`0x1000fee0`) and `ClientStartWeaponDrawAnimation` (`0x10010020`) map `case 8` to `switching_sonic` (and let `case 7` fall through to `switching_pistol`).

### Client Viewmodel & Pickup Prediction

The [client animation code](../decomp/src/ShineEng/client_animation.cpp)
selects locomotion before both holster and draw. At `10011370` it tests
contents bit `0x20` 48 units above the object, then checks horizontal speed
against 5. Swimming takes precedence over standing. Faster motion uses
the predicted movement direction for the local player and `origin2[4]`
for remote objects. Draw completion (`10010180`) consumes a nonnegative
pending weapon or falls back to ID 0, selects a weapon animation from
slot 0 flag `0x200`, and refreshes the attachment.

- **Local first-person prediction**: `CClientGame::ClientUpdateLocalPlayerWeaponModel` (`0x10016270`) copies `predicted_ps.aStats`/`aAmmo` and fire button state into `g_Temp_weapon_predict_ps` / `g_Temp_weapon_predict_entity` (`BuildTempClientPlayerModelState` `0x10016190`), sets `g_pClient_weapon_predict_ps = player_obj`, runs `DispatchPlayerWeaponAction` (animating draw/holster/fire/reload locally while `FireWeapon*` checks `g_pClient_weapon_predict_ps == NULL` to skip hitscan/projectile/ammo mutations), and copies `viewmodel_anim_state` + bone overrides into `pView_player_entity->anim_state` (`CopyClientModelStateBlocks` `0x10015f10`).
- **Autopickup client prediction**: `ClientPredictItemPickup` (`0x10012730`) emits local event `0x3b` → `ClientDispatchSnapshotEvent` (`0x10008e40`) → `CClientGame::ClientSelectWeaponAndNotify` (`0x10009f00`), which updates `g_nHud_pickup_icon_handle` (`0x10299bd4`), prints the localized pickup name, and—when `nItem_type == 1`, `predicted_ps.nAutoswitch != 0`, and `predicted_ps.aStats[2] != weapon_index`—immediately triggers 3P `ClientStartWeaponSwitchAnimation` and mirrors `aStats[1]` into `g_Temp_weapon_predict_ps`.
- **Snapshot 3P switching**: `ClientTransitionSnapshotObjectState` (`0x1000df10`) compares incoming `bWeapon` / `bWeapon_switch` (`CEntityNetState`, populated by `PlayerStateToClientEntityState` `0x1011e900`). A changed non-negative `bWeapon_switch` starts `ClientStartWeaponSwitchAnimation` → `ClientOnWeaponHolsterAnimComplete` (swaps 3P hands model via `ClientSetWeaponAttachmentFromPending` `0x1000fe60`) → `ClientStartWeaponDrawAnimation` → `ClientOnWeaponDrawAnimComplete`.

---

### Client weapon effects

The [client media tables](../decomp/src/ShineEng/client_media_groups.cpp)
contain 152 variants in 100 null-terminated groups. Slot 31 has no group
in the registration list. [ClientMediaRegisterGroup](../decomp/src/ShineEng/client_entity_media.cpp)
sets each variant's count to the number remaining, including that variant.
The drowning and gurp groups (96 and 97) register without precaching.

The [client effects code](../decomp/src/ShineEng/client_effects.cpp) walks
sprites backwards at `10014010`, updating attachments, frames and fades
before queueing or freeing each sprite. The weapon media switch at `10016c80`
includes the table at `10017000`. The curved sprite path at `10017ef0`
relies on VC6 stack reuse: the mark flags read the angle's bits at `10018293`
and OR them with `0x12`. The matching source triggers C4700; its
uninitialized local has no portable C++ semantics.

## 5. `ShineNative` Implementation Map

- Viewmodel frame ranges, reversed playback, post-dispatch scaling, and DLL descriptor verification tests: `src/frontend/map_view/view_weapon.rs` (`weapon_switch_frames`, `weapon_switch_duration`, `switch_weapon_frame`, `shotgun_cycle_times`, `grenade_cycle_times`, `rifle_cycle_times_with_delay`, `sonic_cycle_times`, `view_weapon_frame`) and `src/frontend/map_view/weapon_rules.rs`.
- Switch queueing (`WEAPON_STATE_BUSY` gating, holster target updates/dedupe, interruptible Draw / HyperBlaster spin-down / Elektra stop, ammo-aware `weapnext`/`weapprev` cycling, MG/Elektra startup release gating, and death-loadout reset): `src/frontend/sdl3_window/session.rs` (`is_weapon_busy`, `request_weapon_switch`, `cycle_owned_weapon_with_ammo`), `src/frontend/sdl3_window/input.rs`, and `src/frontend/sdl3_window/player_loop.rs` (`cl_autoswitch` guard on weapon pickup, holster/draw progression, firing gates).
