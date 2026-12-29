# Pickup, Item & Model Lighting Reverse Engineering

Reference guide for future RE and parity debugging of world pickups, spawn
rules, culling, and `RendOGL` model lighting across `ShineEng.dll` and
`RendOGL.dll`.

## Verified Binary Baselines

- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

## OG Registered Pickup Classnames (`ShineEng.dll`)

Checked directly against `progress/ShineEng-classes.csv` and raw string scans
of `Bin/ShineEng.dll`:

- **Health:** `item_health_small`, `item_health`, `item_health_large`,
  `item_health_mega`, `item_medipack` (removed in Arcade mode by
  `SpawnMedipackItemEntityWithWaypointLink` `0x10065d90`; `item_health*`
  removed in Tactical mode when `tct_healthitem_in_tactical == 0` by
  `InitializeTypedItemEntityOnSpawn` `0x100657a0`).
- **Armor:** `item_armor_combat`, `item_armor_body`.
- **Powerups:** `item_fatality`, `item_boomerang`, `item_protector`
  (`CS_PowerupItem_Object` factories at `0x100629e0`, `0x10062bc0`,
  `0x10062cd0`).
- **Weapons:** `weapon_pistol` (string at `0x1902a0`), `weapon_machinegun`,
  `weapon_shotgun`, `weapon_supershotgun`, `weapon_grenadelauncher`,
  `weapon_railgun`, `weapon_rocketlauncher`, `weapon_hyperblaster`,
  `weapon_elektra`, `weapon_supersonic`, `weapon_laser_cannon`,
  `weapon_plasmagun`.
- **Ammo:** `ammo_bullets`, `ammo_shells`, `ammo_slugs`, `ammo_grenades`,
  `ammo_rockets`, `ammo_cells`, `ammo_elektra`.
- **Absent from `Bin/ShineEng.dll` (do not spawn as map pickups):**
  `weapon_rifle`, `weapon_bfg`, `ammo_nails`, `item_armor_shard`,
  `item_armor_jacket`, `item_quad`, `item_pack`. `ShineNative` keeps these
  aliases in `pickup_spec_for_classname` for `give` compatibility and skips
  them in `src/frontend/map_view/loader/models.rs`.

## Pickup Orientation, Drop-to-Floor & Culling

- **Spin rate:** `Weapons`, `Armor`, and `Powerup(Fatality | Boomer | Protector)`
  all spin at `(yaw + (ms & 2047) * (360.0 / 2048.0)) % 360.0`
  (`spinning_item_yaw` in `src/frontend/map_view/types/world.rs`). EffectLab
  `Items08`/`Items09` confirmed this (dropping from `3835/4336` to `1/0`).
- **Drop to floor:** `CEntity::ItemDropToWorld` (`0x100646a0`) traces bounds
  `2000` units down with mask `0x103` unless spawnflag `0x1000` is set.
  `InitializeBaseItemEntityOnSpawn` (`0x10064440`) expands model bounds by
  `+16.0` on all axes; however, EffectLab captures proved `item_fatality`,
  `item_boomerang`, `item_protector`, and `weapon_pistol` rest 16 units lower
  (`[10.0, 10.0, 0.0]` drop padding in `src/frontend/map_view/loader.rs`,
  dropping `Items10` `4228/5278 → 5/4`, `Items11` `8416/8179 → 0/1`,
  `Items12` `8763/8169 → 0/0`).
- **Visibility culling:** `render_pickups`
  (`src/frontend/map_view/render/actors.rs`) must apply both PVS
  (`point_visible_from_raw_leaf`) and `bone_visible` frustum culling; omitting
  frustum culling caused `Weapons06` to bleed into `Weapons07` (`1281/2098 → 0/0`).

## Model & View-Weapon Lighting (`RendOGL.dll`)

- **`SampleWorldAndDynamicLightingAtPoint` (`0x20049420`):**
  - Samples the 8-byte `SLightGrid` across up to 8 corners, interpolates
    ambient/direct RGB and `WAVE_SINE` light direction, scales by
    `r_AmbientLightScale`/`r_DirectLightScale`, adds `32.0 * flIdentity_light`
    ambient floor.
  - Accumulates non-detail `dlights` in `0..255` space with
    `contrib = (radius * radius * 16.0) / max(dist, 16.0)^2`.
  - Clamps only ambient to `nIdentity_light_byte` (`255`).
- **`ComputeDirectionalVertexColor` (`0x20042c70`):**
  - Computes `ambient_rgb + max(0, dot(local_dir, normal)) * direct_rgb` in
    `0..255` space, rounds via `g_flFloat_to_int_bias` (round-ties-even),
    clamps `0..255`, packs RGBA8 with alpha `0xff`.
  - **Correction (2026-12-29):** An earlier EffectLab test blamed
    `draw_lit_mesh::<true>` for hiding `Items08`, `Items09`, and `Items10`
    (`~3000–4400` px). The real cause was commit `2f4bf51a` testing `p.origin`
    (`z = 0.0`) directly against the PVS leaf, which hit the solid floor brush
    and culled all three pickups completely. `weapon_pistol` (`Weapons01`) is
    the only `RgbGen = DynLightingDiffuse` pickup in the shipped game; testing
    PVS at the pickup's vertical midpoint (`p.origin[2] + mid_z`) restores
    `Items08` (`1/0`), `Items09` (`1/0`), and `Items10` (`5/4`), and
    `draw_lit_mesh::<true>` + `pickup_weapon_pose` + `bone_light` drops
    `Weapons01` from `230/224` to `166/156`.

## Debugging Workflow

1. Capture or replay individual bays with `effectlab/suite.py`:
   ```sh
   # Reuse saved OG reference (fast, no Wine):
   python3 effectlab/suite.py target/check --reference target/new-bays-20261229b Weapons07 Items10
   python3 effectlab/check_full_frame.py target/check --console-reference target/fresh157b Weapons07 Items10
   ```
2. For `Players15–23` (animated weapon-holding firing bays), both
   `effectlab/compare.py` and `src/win32_bridge/lab_scenario.rs` must map the
   scenario name to the bot model and weapon index (`0..=8`).
3. See [LAB_RENDERING.md](./LAB_RENDERING.md) for current verified bay counts
   and [SAVEGAME-RE.md](./SAVEGAME-RE.md) for `savegame`/`loadgame` parity.
