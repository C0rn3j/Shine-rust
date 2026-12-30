# First-Person Viewmodels, Fire Effects & Dynamic Lights Reverse Engineering

Reference guide for future RE and parity debugging of first-person weapon
prediction/animation, muzzle flashes, shell casing ejection, and `RendOGL`
dynamic-light passes across `ShineEng.dll` and `RendOGL.dll`.

## Verified Binary Baselines

- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

See also [WEAPONS.md](./WEAPONS.md) (server weapon state machines and `.sms`
frame ranges), [DEMOS.md](./DEMOS.md) (playback integration), and
[PICKUP-RENDERING-RE.md](./PICKUP-RENDERING-RE.md) (lightgrid & vertex color
packing).

---

## 1. First-Person Viewmodel & Muzzle Flash Pipeline (`ShineEng.dll`)

### Call Flow

```text
ClientUpdatePlayerModelAnimation (0x10011650)
  └─ if local player:
       obj->bWeapon = (uchar)predicted_ps.aStats[2]  (0x101e7898)
       CClientGame::ClientUpdateLocalPlayerWeaponModel (0x10016270)
         ├─ BuildTempClientPlayerModelState (0x10016190)
         ├─ DispatchPlayerWeaponAction(&g_Temp_weapon_predict_entity)
         └─ CopyClientModelStateBlocks -> pView_player_entity->anim_state

ClientQueueFirstPersonWeaponModel (0x10014a80)
  ├─ skips if PM_INTERMISSION, PM_DEAD, nThird_person != 0, or v_DrawGun == 0
  ├─ view_obj->render_origin = eye + v_Gun_X*fwd + v_Gun_Y*right + (v_Gun_Z + fov_drop)*up
  │    where fov_drop = (v_fov > 90.0) ? (v_fov - 90.0) * -0.2 : 0.0
  └─ ClientQueueWeaponModelAndEffect (0x100149b0)
       ├─ ClientQueueObjectUpTo1024(view_obj)
       └─ if ((weapon == 6 && (player_obj->dwRender_flags & RF_FIRING))
              || (this->flTime - player_obj->flFire_time <= 0.02))
            if aMuzzle_flash_color != (0,0,0,0):
              radius = (rand() & 0x31) + 200.0
              ClientAddDynamicLight(this, view_obj->render_origin, radius, color_rgb)
```

### Key Details

- **Demo `BUTTON_ATTACK` pulse (`BuildTempClientPlayerModelState`, `0x10016190`):**
  - Live play reads `cmd.buttons & 3` (`0x1027f12e`).
  - During demo playback (`g_nDemo_playing != 0`), `BUTTON_ATTACK` is set
    **only** when `g_flClient_last_weapon_fire_time == g_flClient_game_time`
    (the exact frame `SNAP_EVENT_WEAPON_FIRE = 72` arrives).
- **MachineGun demo state machine (`ThinkWeaponMachineGun`, `0x1011c0e0`):**
  - `FireStart` (`20..23`, `3 * ft = 0.099s`) runs with `WEAPON_STATE_BUSY` and
    transitions through `FireLoop` (`31..45`) before
    `StopMachineGunFireAnim` (`0x1011c010`, `24..30`, `6 * ft = 0.198s`, `BUSY`).
  - A `72` fire event arriving mid-`Stop` is ignored by the viewmodel state
    machine (no recoil restart, no flash), **but**
    `ClientPlayWeaponFireEffects` (`0x10015fb0`) still sets
    `owner->flFire_time = g_flClient_game_time`, so
    `ClientQueueWeaponModelAndEffect` (`0x100149b0`) still emits the muzzle
    dlight on that frame (verified on `enter-sp-2bots` frames `462` and `474`).
- **Dedicated viewmodel muzzle flash (`PolyBlend` bone effector):**
  - Shipped first-person `.smd` models encode the muzzle flash as a
    **zero-vertex bone** with a `PolyBlend` effector script
    (e.g., `models/machinegun/machinegun.smd` bone 3 `Gun_bone2`:
    `range = (250, 0)`, material `machinegunFlash` in `EQU.ses:318`:
    `Scale = 4, Orients (0), Map = equ/heavyshotgun_shot2, Blend 'ONE ONE'`).
  - `ShineNative` scans `range.1 == 0` bones in
    [models.rs](../src/frontend/map_view/loader/models.rs) and draws `view.flash`
    in eye space in [viewmodel.rs](../src/frontend/map_view/render/viewmodel.rs).
- **Global `CPlayerState` layout (`g_sClient_predicted_ps` = `g_ClientGame.predicted_ps`):**
  - Base `0x101e7730` (`g_ClientGame` at `0x101a53d0`, offset `0x42360`, size `1660` bytes).
  - `0x101e77d4` = `aOrigin` (`+0xa4` / `164`)
  - `0x101e7820` = `nMove_dir_index` (`+0xf0` / `240`)
  - `0x101e7854` = `aViewangles` (`+0x124` / `292`)
  - `0x101e7894` = `aStats[16]` (`+0x164` / `356`, `aStats[0]` = health, `aStats[2]` at `0x101e7898` = active weapon, `aStats[9]` at `0x101e78a6` = intermission ready bitmask)
  - `0x101e78b8` = `aPersistant[2]` (`+0x188` / `392`, local team: 1 blue, 2 red)
  - `0x101e78bc` = `aPersistant[4]` (`+0x18c` / `396`, local frags)
  - `0x101e7914` = `aAmmo[16]` (`+0x1e4` / `484`)

### `ClientWeaponMediaEntry` (`0x101eb328`, stride `0x8c = 140` bytes)

Initialized lazily by `ClientInitializeWeaponMediaEntry` (`0x10016c80`):

| Weapon | Muzzle Flash RGBA | Projectile Dlight Radius / RGBA | Fire Sound Count | Shell Eject Callback |
|---|---|---|---|---|
| 0 Pistol | `(0.988235, 0.988235, 0.988235, 1.0)` | — | 1 (`pistol/shot_2.wav`) | `ClientEjectBulletShellCasing` (`0x10016810`) |
| 1 MachineGun | `(0.988235, 0.988235, 0.988235, 1.0)` | — | 2 (`mg/mg_1.wav`, `mg/mg_2.wav`) | `ClientEjectBulletShellCasing` (`0x10016810`) |
| 2 Shotgun | `(0.988235, 0.988235, 0.988235, 1.0)` | — | 1 (`shotgun/shot_1.wav`) | `ClientEjectShotgunShellCasing` (`0x100163d0`) |
| 3 GrenadeLauncher | `(1.0, 0.498039, 0.0, 1.0)` | `300.0` / `(1.0, 0.498039, 0.0, 1.0)` | 1 (`gl/shot.wav`) | — |
| 4 Rifle | `(0.988235, 0.988235, 0.988235, 1.0)` | — | 1 (`rifle/shot.wav`) | `ClientEjectBulletShellCasing` (`0x10016810`) |
| 5 RocketLauncher | `(1.0, 0.75, 0.0, 1.0)` | `200.0` / `(1.0, 0.75, 0.0, 1.0)` | 3 (`rl_6_1`, `rl_4_1`, `rl_1_1`) | — |
| 6 HyperBlaster | `(1.0, 0.75, 0.0, 1.0)` | `0.0` (none) | 1 (`hyperblaster/shot.wav`) | — |
| 7 Elektra | `(1.0, 0.75, 0.0, 1.0)` | `0.0` (none) | 0 | — |
| 8 Supersonic | `(1.0, 0.75, 0.0, 1.0)` | `500.0` / `(0.0, 0.4, 1.0, 1.0)` | 0 (fly sound only) | — |

---

## 2. Weapon Fire Effects & Shell Casing RNG (`ShineEng.dll`)

`ClientPlayWeaponFireEffects` (`0x10015fb0`, called from
`ClientDispatchSnapshotEvent` at `0x10009b10` on event `72`) accepts weapon IDs
`0..7` (note `< 8`, so weapon `8` Supersonic skips this block):

1. `ClientStartWeaponFireAnimation(owner)` (`0x10010dc0`) — sets alternating
   `CAF_MUZZLE_FLASH_EVEN` (`0x2000`) / `CAF_MUZZLE_FLASH_ODD` (`0x1000`) bit
   and dispatches the 3rd-person firing action.
2. `owner->flFire_time = g_flClient_game_time`.
3. **Fire sound RNG:** if `nSound_count > 0`, consumes **1** `rand()` draw
   (`rand() % nSound_count`).
4. **Shell ejection** (gated on `cg_cartridgeCaseTime > 0.0`):
   - **Bullet (`0 | 1 | 4`, `ClientEjectBulletShellCasing`, `0x10016810`):**
     **11** `rand()` draws total (`12` including fire sound):
     1. lateral speed: `((u & 0x7fff) * 3.051851e-5 - 0.5) * 80.0 - 50.0`
     2. vertical speed: `((u & 0x7fff) * 3.051851e-5 - 0.5) * 100.0 + 100.0`
     3. lifetime jitter: `base_time + base_time * 0.25 * (u & 0x7fff) * 3.051851e-5`
     4. trajectory start offset: `(-ftol() - (u & 0xf)) * 0.001`
     5. `ClientMediaGetVariant(MEDIA_CARTRIDGE_SMD = 0x42, -1, 0, 1)` (1 draw)
     6. 3 base angles (`u & 0x1f`)
     7. 3 angular velocities (`+40`, `+20`, `+150` ± `180`)
     - `aMod_group_efs[0] = 0`, `restitution = 0.4 * water_scale`,
       `water_scale = 0.1` when `ClientPointContents(pos) & CONTENTS_WATER (0x20)`.
     - `dwEffects = 0x8000` (`EF_CLIENT_ANGULAR_TUMBLE`),
       `nBounce_sound_media_id = MEDIA_BRASS_SOUND (0x43)`.
   - **Shotgun (`2`, `ClientEjectShotgunShellCasing`, `0x100163d0`):**
     **8** `rand()` draws total (`9` including fire sound):
     forward speed, lateral speed (`+40 ± 10`), vertical speed (`+100 ± 50`),
     lifetime (`base * (3 + rand01)`), `ClientMediaGetVariant(0x42)` (1 draw),
     3 base angles (`u & 0x1f`); fixed avel `(30, 5, 0)`, `aMod_group_efs[0] = 1`,
     `restitution = 0.6` (not scaled by water).
5. **[Update](../decomp/src/ShineEng/client_effects_collision.cpp) (`ClientUpdateBouncingModelObject`, `0x10017480`):**
   - Box trace `[-2, -2, -2]..[2, 2, 2]`, clip mask `0x103`.
   - Re-evaluates angular trajectory and rebuilds `aRender_axis` when
     `dwEffects & EF_CLIENT_ANGULAR_TUMBLE (0x8000)`.
   - Collision mark (`0x100172b0`) and sound (`0x100173d0`) only trigger after
     `0.2s` flight time; when settled (`TRAJ_INTERPOLATE`), sinks `16.0` units
     over the final `1.0s`.
   - On a clear trace the caller queues the model and passes `0x00000001`
     as the trail argument. The brass path overwrites that slot with the
     saved trail time before using it.
   - When `BrassTrail != 0`, `ClientUpdateTrajectoryTrailEffects` (`0x10007f60`)
     emits `media 1` (`smokeGrey0_sp..7_sp`, `flags = 0x212`, `r = 5.0`,
     `life = 0.5s`, `alpha = 0.4`) puffs every `0.06s`, consuming **1** `rand()`
     draw per puff via `ClientCreateTimedMediaEffect` (`0x10007bb0`). See
     [SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md](./SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md).

### Assert-Verified `EClientMediaType` Values

From `"Media->MediaType == eMT_*"` asserts in `ShineEng.dll`:
- `eMT_Effector = 1` (`0x100172b0`, `0x10169fa8`)
- `eMT_Sound = 2` (`0x100173d0`, `0x1016e5fc`)
- `eMT_Model = 3` (`0x10016810`, `0x100163d0`, `0x1016c804`)

---

## 3. Dynamic Light Propagation & Submission (`RendOGL.dll`)

```text
TraverseVisibleBspWithDynamicLights (0x20048180)
  ├─ frustum-culls node against 4 planes (unless r_NoCull != 0)
  ├─ splits 32-bit light_mask against node plane using ±pDlight->radius
  └─ leaf -> SubmitBspLeafSurfacesWithLightMask (0x20048100)
               └─ AccumulateFaceRenderElementLightMask (0x20031420)
                    └─ AccumulatePlaneIntersectingLightMask (0x20031040)
                         clears bit i if |dot(plane.normal, world_pos) - plane.dist| > radius

BeginEffectorRenderBuffersWithLightmap (0x2006fbc0) -> resets g_dwActive_dlight_mask = 0
EndEffectorRenderBuffers (0x20074260)
  └─ if g_dwActive_dlight_mask (0x204ff490) != 0:
       OGLRenderer::RenderDynamicLightPassesForCurrentMesh (0x20073200)
         ├─ skips dlight if (dlight.flags & DLIGHT_FLAG_DETAIL_TEXTURE) != 0
         ├─ skips when (feature_flags & OGL_FEATURE_BUMP_DOT3) != 0 (detail path instead)
         ├─ UV = (local_pos.xy - v.xy) * (1 / radius) + 0.5  (texture: Lens/dot_r, GL_CLAMP)
         │    x87 precision: inv_rad = (1.0_f64 / radius) as f32;
         │    u keeps (local_pos.x - v.x) in f64; dy = local_pos.y - v.y spills to f32 before scaling
         ├─ Z falloff (f64): 1.0 if |dz| < r/2, t + t where t = (r - |dz|) * inv_rad if |dz| <= r, else 0.0
         ├─ RGB rounded via x87 FISTP (+4.503602e15, round-ties-even) in f64 from (col * 255.0) * z_atten to u8
         └─ packed render state 0x100023 (GL_DST_COLOR, GL_ONE)
```

`OGLDynamicLight` (`56` bytes, `0x38` stride):
- `+0x00` `float[3] world_position`
- `+0x0c` `float[3] color_rgb`
- `+0x18` `float radius`
- `+0x28` `float[3] local_position`
- `+0x34` `OGLDynamicLightFlags flags` (`0 = DLIGHT_FLAG_NONE`, `1 = DLIGHT_FLAG_DETAIL_TEXTURE`)

---

## 4. Open Parity Gaps (`ShineNative`)

- **`enter-sp-2bots` frames `462` & `468` floor dlight mismatch:**
  With `demo_muzzle_dlight` active on `462`, the MachineGun viewmodel matches OG
  (`gun MAE 4.960 → 0.251`), and on `456` the right wall matches (`140,341`
  pixels improved vs dlight off). However, the concrete floor strip in
  `render_dynamic_lights` ([world.rs](../src/frontend/map_view/render/world.rs))
  is `+22%..+27%` brighter than OG on both `462` (`floor MAE 7.869`) and `468`
  (`floor MAE 5.193`). Investigate `g_dwActive_dlight_mask` / `Lens/dot_r` /
  plane-side handling on those specific floor surfaces.
- **Muzzle dlight radius pulse:**
  [effects.rs](../src/frontend/map_view/render/effects.rs) uses
  `((frame.time_sec * 1000.0) as u32 & 0x31) + 200.0` instead of
  `ClientQueueWeaponModelAndEffect`'s `(rand() & 0x31) + 200.0`.
- **Non-bullet weapon fire sound RNG draws** in
  [map_demo.rs](../src/frontend/sdl3_window/map_demo.rs): GL/RL/HB fire sound
  selection draws are not yet tracked against OG's `SHINE_TRACE_DEMO_RNG=1` log.
