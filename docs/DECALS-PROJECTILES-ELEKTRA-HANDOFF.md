# Handoff: Decals, Projectiles, Shell Casings, Bubbles & Elektra Beam

Date: 2026-12-18  
Ghidra baseline verified:
- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70` (modified & saved)
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493` (unchanged)

## Commits Completed

| Commit | Summary |
|---|---|
| `e3ccf43` | Fix decal projection normals (`surface_normal_at_hit`), remove floating fallback quad, add random rotation, switch RGB-fade decals to `GL_ZERO, GL_ONE_MINUS_SRC_COLOR` + `GL_POLYGON_OFFSET_FILL(-1.0, -1.0)`, add `spawn_bullet_water_bubbles`, update bubble radius/duration/rise speed. |
| `b69dcda` | Fix effector loading in `loader.rs`: `S/bullet_mrk`, `S/burn_med_mrk` (slashes, not underscores); load `HBFly`, `HBfly_trail`, `waterBubble0`, `HBExpWave`, `PlSprFriend` via `parse_effector_sprite_spec` (no `ClientEffect` block required). |
| `d44aa4b` | Remove fallback `draw_glow_box` cubes on gun impacts in `render.rs`. |
| `20b78bf` | Fix transposed UVs in `curved_effects` (`PulserRibbon`) to `(0/1, v0/v1)` and skip `fade_mix` when `flags & 0x08 != 0`. |
| `f7a4ad8` | Add `ImpactAnimSet::beam_pulser`, load `"pulser_ray_side"`, and pass `beam_start` through for `widx == 7` (Elektra). |
| `2268a04` | Fallback-load `gfx/pulser_ray_side` directly from `gfx.stx` (`width: 6.0, height: 6.0, is_beam: true, GL_ONE/GL_ONE`) because `pulser_ray_side` is inside a `/* ... */` block comment in `Data/Effectors/basic/weapon_actions.ses` (lines 1044–1168). Normalize `perp = dir × up` in `draw_poly_blend_instance` with fallback to `right`. |

## Ghidra Annotations Saved to `/ShineEng.dll`

- **New struct**: `/ghidra-mcp/ClientMarkVertex` (24 bytes, packed: `position: float[3]`, `color: uchar[4]`, `uv: float[2]`).
- **`ClientMarkObject`** (272 bytes): `aVertices_raw` → `ClientMarkVertex[10] aVertices`.
- **`ClientWeaponMediaEntry`** (140 bytes): `pMuzzle_flash_callback` → `pShell_eject_callback`, `flTrail_step` → `flTrail_radius`, `flTrail_time` → `flTrail_duration`.
- **`CCObject`** (1024 bytes): `nTrail_media_id` → `nCollision_mark_media_id`, `nCollision_media_id` → `nCollision_mark_base_radius`, `nTrail_alt_media_id` → `nBounce_sound_media_id`, added `pOwner_view_entity: CCObject *` at offset `952` (`0x3b8`).
- **`ClientSpriteObject`** (308 bytes): added `flU_start: float` (`0xe0`), `flU_end: float` (`0xe4`), renamed `aEndpoint_a/b` → `aControl_a/b`.
- **Globals**:
  - `0x101a53c8` → `g_nNext_mark_group_id` (`int`)
  - `0x101ea770` → `g_nCurved_ribbon_has_prev_edge` (`int`)
  - `0x101ea758` → `g_aCurved_ribbon_prev_pos_edge` (`float[3]`)
  - `0x101ea764` → `g_aCurved_ribbon_prev_neg_edge` (`float[3]`)
- **Prototypes & plate comments**: updated on `ClientProjectSurfaceMark` (`0x1000ad30`), `ClientEjectBulletShellCasing` (`0x10016810`), `ClientEjectShotgunShellCasing` (`0x100163d0`), `ClientUpdateBouncingModelObject` (`0x10017480`), `ClientSpawnProjectileSmokeTrail` (`0x10007ce0`), `ClientDrawProjectileRadialEffect` (`0x10018940`), `ClientSpawnEffectsAndContentsTrail` (`0x10017ca0`), `ClientSpawnSpriteTrailAlongSegment` (`0x10017a00`), `ClientReflectObjectTrajectoryOnCollision` (`0x1000dad0`), `ClientSpawnType6ModelFragment` (`0x100176b0`), `ProjectClippedDecalOntoWorld` (`0x10128cd0`), `ClientTriggerSurfaceEffectAtPoint` (`0x1000ab60`), `ClientUpdateCurvedSpriteEffect` (`0x10013670`), `ClientCurvedSpriteHasPointInFrontOfView` (`0x100139b0`), `ClientDrawCurvedSpriteSegments` (`0x10013ad0`), `ClientDrawViewFacingSpriteSegment` (`0x10013c40`), `ClientSpawnRandomCurvedSpriteAndMark` (`0x10017ef0`), `ClientCreateSpriteEffect` (`0x10013ef0`), `ClientCreateTimedMediaEffect` (`0x10007bb0`), `ClientUpdateAndQueueSpriteEffects` (`0x10014010`), `GrenadeFuseThink` (`0x1005ec70`), `GrenadeBounceTouchCallback` (`0x1005ecd0`), `InitializeRocketProjectile` (`0x1005f260`).

## Current Issue to Fix Next: Elektra Beam Renders Wrong

**User observation after `2268a04`**: `gfx/pulser_ray_side` IS the beam effect, and it now appears from the weapon to the target, **but it renders wrong**.

### What is currently wrong / worth checking first
1. **UV orientation / tiling on `draw_poly_blend_instance` (`src/frontend/map_view/types.rs:952-968`)**:
   - Currently maps `u ∈ {0, 1}` across the **width** and `v ∈ {0, 1}` along the **entire beam length** (no tiling along length).
   - Check the orientation of `gfx/pulser_ray_side` inside `Data/Textures/gfx.stx` (`128×128`? horizontal vs vertical beam stripe?) — the UVs may need transposing `(0/1, 0/1)` or tiling `v` by `d_len / tile_len`.
2. **Beam width & persistence**:
   - `loader.rs` currently hardcodes `width: 6.0, height: 6.0` (guessed; the commented `pulser_ray_side` script had `Scale = 100`).
   - `player_loop.rs` pushes an `ImpactEffect` with `ttl: 0.35` on every Elektra shot (~30 Hz), so `~10` overlapping beams stack additively (`GL_ONE, GL_ONE`) and keep old `beam_start` positions glued in world space as the player moves/turns.
   - `beam_start` should either have a very short lifetime (`~0.03–0.05s`) or track the live barrel position while firing.
3. **Other beam effectors are missing from `Data/Effectors/`**:
   - `polyBeamBlaster0`, `polyBeamMgun0`, and `polyBeamSonic0` all returned `None` from `EffectorScriptIndex::scan_directory` — they do not exist in `Data/Effectors/`.
4. **Why `PulserRibbon` wasn't visible on its own**:
   - `ClientSpawnRandomCurvedSpriteAndMark` (`0x10017ef0`) passes `radius = 1.5` (`half_w = 0.75`), which is very thin; and `gfx/pulser_ribbon` (`128×128` TGA in `gfx.stx`) decodes cleanly. Compare side-by-side with OG HTT in Wine to confirm whether OG draws `PulserRibbon`, `pulser_ray_side`, or a thicker curve.
5. **Also unverified in-game after `b69dcda`**:
   - Pistol/MG/shotgun bullet decals (`S/bullet_mrk`)
   - Grenade/rocket burn decals (`S/burn_med_mrk`)
   - Prayer pool underwater bullet bubbles (`waterBubble0`)
   - Hyperblaster `HBFly` + `HBfly_trail` radial cone (replacing blue cubes)

## Verification Status

- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib`: `565 passed; 0 failed` (after `e3ccf43`; targeted tests passed after `b69dcda`).
- `cargo test --test native_launch`: `1 passed; 0 failed` (after `e3ccf43`).
- `cargo build --release --bin ShineNative`: succeeded after every commit (`8.02s` on `2268a04`).
- Pre-existing modified `progress/*.csv` files were intentionally left untouched.
