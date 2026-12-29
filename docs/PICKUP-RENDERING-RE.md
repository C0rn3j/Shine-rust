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
- **Registered item drop to floor:** `CEntity::ItemDropToWorld` (`0x100646a0`)
  traces bounds `2000` units down with mask `0x103` unless spawnflag `0x1000` is
  set. `InitializeBaseItemEntityOnSpawn` (`0x10064440`) expands model bounds
  by `+16.0` on all axes; EffectLab captures show health, ammo, and powerups
  (`item_fatality`, `item_boomerang`, `item_protector`) use `[10.0, 10.0, 0.0]`
  drop padding (`max[2] = 16.0` for ammo) in `src/frontend/map_view/loader.rs`
  (`Items10` `4228/5278 → 5/4`, `Items11` `8416/8179 → 0/1`, `Items12`
  `8763/8169 → 0/0`).
- **Unregistered item (`weapon_pistol`) drop & 1-tick gravity settle:**
  `FinishSpawnItemEntity` (`0x10118ff0`, `__cdecl`) schedules
  `DropItemToFloorAndLink` (`0x10118e50`, `__cdecl`), which sweeps `-128.0`
  (`0xc3000000`) units downward with mask `0x103` and sets
  `MOVETYPE_TOSS`. On the first toss tick,
  `EntityMoveWithGravityAndCollision` (`0x1004b720`) applies a midpoint
  gravity step (`dz = -0.5 * gravity * 0.05^2`), where
  `WorldClipBoxTraceToBrush` (`0x10129c00`) clamps negative entry fractions
  (`d1 < 0.0125`) to `0.00093`. For `weapon_pistol` (`Weapons01`) with unpadded
  model bounds, this shifts Z from `12.089617` to `12.088685` (`-0.000932`),
  clearing all `155/156` remaining pixel diffs on the pistol slide.
- **Visibility culling:** `render_pickups`
  (`src/frontend/map_view/render/actors.rs`) must apply both PVS
  (`point_visible_from_raw_leaf`) and `bone_visible` frustum culling; omitting
  frustum culling caused `Weapons06` to bleed into `Weapons07` (`1281/2098 → 0/0`).
  PVS must be tested at the pickup's vertical midpoint (`p.origin[2] + mid_z`),
  not raw `p.origin` (`z = 0.0`), which sits inside the solid floor brush and
  culled `Items08`, `Items09`, and `Items10`.

## Rigid SMD Decomposition, Bounds & Multi-Bone Pickups (`RendOGL.dll`)

- **`DecomposeMatrixTransform` (`0x20001130`, `__cdecl`):** Normalizes column 0
  and orthogonalizes columns 1 and 2 independently while keeping projection
  and length intermediates on the x87 stack for component 0 (reloading `f32`
  spills for components 1 and 2), using `±1.570795` at gimbal lock (`cy < 0.001`)
  before converting radians to degrees. All pickups must parse with
  `SmdModelData::parse_view_weapon` (`src/frontend/map_view/loader/models.rs`)
  so rigid bind decomposition matches `0x20001130` and stored normals stay
  unnormalized for sphere-map/lighting math (clearing `Ammo05`, `Items04`,
  `Items08`, `Items09` and dropping `Items10` from `6/2` to `4/1`).
- **`BuildSmdModelFromSections` (`0x20016b80`, `__fastcall`):** Computes initial
  model `bounds_min`/`bounds_max` by running
  `UpdateSmdBoneHierarchyTransforms` (`0x200186e0`, `pose_matrices::<true>`)
  and accumulating each vertex transform in x87 extended precision before
  rounding each coordinate once to `f32` (clearing `Ammo02` `1/0 → 0/0` and
  `Items10` `fatality.smd` `4/1 → 0/0`).
- **Multi-bone rigid pickups (`pickup_bone_pose`):** Models such as
  `models/level/protector.smd` (`Items11`) assign vertices to multiple bones
  (e.g. bones `0` and `2`). Generalizing `pickup_weapon_pose` to
  `pickup_bone_pose` in `src/frontend/map_view/render/actors.rs` computes per-bone
  `mul::<true>(&entity, m)` transforms for every rigid bone owner while keeping
  single-bone weapon pickups identical (`Items11` `0/1 → 0/0`).

## Model & View-Weapon Lighting (`RendOGL.dll`)

- **`SetObjectTransformAndLocalView(float *origin, float *basis)` (`0x20047770`):**
  Copies the entity origin and 3×3 basis into `g_OGLObjectTransformState`,
  computes `aModelview_matrix` via `MultiplyMatrix4x4` (`0x20002780`, `__cdecl`,
  `mul::<true>(&view, &world)`), and projects `aWorld_shadow_light_dir` onto
  each bone basis column in **x87 `f64`** before storing to `f32`
  (`0x20047908..0x2004795c`, `bone_light` in
  `src/frontend/map_view/render/math.rs`).
- **`SampleWorldAndDynamicLightingAtPoint` (`0x20049420`, `__thiscall`):**
  - Samples the 8-byte `SLightGrid` across up to 8 corners, interpolates
    ambient/direct RGB and `WAVE_SINE` light direction, scales by
    `r_AmbientLightScale`/`r_DirectLightScale`, adds `32.0 * flIdentity_light`
    ambient floor.
  - Preserves exact x87 spills: `dx` stays in `f64` while `dy` spills to `f32`
    (`0x200496a2..0x200496dc`); `total_w` and `dv` accumulate in `f64`;
    `inv_f64 = 1.0 / dv_len` stays on x87 for `dir_n.x` while the spilled
    `inv_f32` is reloaded for `dir_n.y` and `dir_n.z` (`0x20049802..0x20049823`);
    `d_mag`, `w2`, `wlen`, and final `inv` stay in `f64` (`0x20049bc2..0x20049c24`).
    Matching these spills cleared `Players08` and `Players13` enhanced
    (`1/0 → 0/0`).
  - Accumulates non-detail `dlights` in `0..255` space with
    `contrib = (radius * radius * 16.0) / max(dist, 16.0)^2`.
  - Clamps only ambient to `nIdentity_light_byte` (`255`).
- **`ComputeDirectionalVertexColor` (`0x20042c70`, `__cdecl`):**
  - Computes `ambient_rgb + max(0, dot(local_dir, normal)) * direct_rgb` in
    `0..255` space, rounds via `g_flFloat_to_int_bias` (round-ties-even),
    clamps `0..255`, packs RGBA8 with alpha `0xff`.
  - When converting packed `0..255` byte colors to float for GL comparisons or
    dlight/shadow accumulation, multiply by `(1.0 / 255.0)` rather than dividing
    by `255.0` to match GL's reciprocal byte expansion.
  - **Note (2026-12-29):** An earlier EffectLab test blamed
    `draw_lit_mesh::<true>` for hiding `Items08`, `Items09`, and `Items10`
    (`~3000–4400` px). The real cause was commit `2f4bf51a` testing `p.origin`
    (`z = 0.0`) directly against the PVS leaf. `weapon_pistol` (`Weapons01`) is
    the only `RgbGen = DynLightingDiffuse` pickup in the shipped game; combining
    midpoint PVS testing, `sample_light_grid_and_dlights_255`, `packed_light_255`,
    `mul::<true>(&view, &world)`, and `drop_unregistered_item_to_floor` clears
    `Weapons01` to **`0/0 · 0/0`**.

## Rust Implementation Cross-Reference

| Subsystem | Original VA | Rust File & Symbol |
|---|---|---|
| Unregistered pickup drop + 1-tick gravity settle | `0x10118ff0`, `0x10118e50`, `0x1004b720` | `src/frontend/map_view/loader.rs`, `src/frontend/map_view/sim/physics_pickups.rs` (`drop_pickup_sweep_distance`, `drop_unregistered_item_to_floor`) |
| Rigid SMD bind decomposition (`parse_view_weapon`) | `0x20001130` | `src/frontend/map_view/loader/models.rs`, `src/renderer/formats/skeleton/pose.rs` (`rigid_bind_components`) |
| Initial SMD bounds (x87 `f64` accumulation) | `0x20016b80` | `src/renderer/formats/smd.rs` (`prepare_rigid_player_preview`) |
| Multi-bone rigid pickup pose & view transform | `0x20002780`, `0x20047770` | `src/frontend/map_view/render/actors.rs` (`pickup_bone_pose`, `draw_attachment_lit`, `render_bots`), `src/frontend/map_view/render/math.rs` (`bone_light`) |
| Light-grid + dlight sampling (`0..255` space) | `0x20049420` | `src/frontend/map_view/sim/world_movers.rs` (`sample_light_grid_and_dlights_255`) |
| Directional vertex color packing (`0..255`) | `0x20042c70` | `src/frontend/map_view/render/math.rs` (`packed_light_255`), `src/frontend/map_view/render/viewmodel.rs` |
| Byte-to-float reciprocal expansion | GL fixed-point | `src/frontend/map_view/render/shadows.rs` (`trace_actor_shadow`), `src/frontend/map_view/render/world.rs` (`render_dynamic_lights`) |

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
