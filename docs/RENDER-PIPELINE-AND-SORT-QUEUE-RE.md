# Render Pipeline, Sort Queue & Procedural Bind Order (`ShineEng.dll`, `RendOGL.dll` & `ShineNative`)

Architectural reference connecting `ShineEng.dll` frame submission,
`RendOGL.dll`'s single sorted render queue, and `ShineNative`'s multi-pass
renderer. For subsystem specifics see:

- [PORTALS-AND-PVS-RE.md](PORTALS-AND-PVS-RE.md) — BSP/PVS culling, portals, sky, and fog volumes
- [WATER-AND-PARTICLES-RE.md](WATER-AND-PARTICLES-RE.md) — water procedures, shared texture handles, and `water_order.rs`
- [SMD-ANIMATION-AND-MARKS-RE.md](SMD-ANIMATION-AND-MARKS-RE.md) — `ShadowMark`, bone queueing, and stencil shadow volumes
- [OPENGL-STRUCT-RE.md](OPENGL-STRUCT-RE.md) — renderer struct layouts and wave deformation
- [LAB_RENDERING.md](LAB_RENDERING.md) — current EffectLab parity status

## Verified Binary Baselines

- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

## 1. Original Single-Queue Pipeline

### `ShineEng.dll` Submission Order (`0x1000c350`)

1. `ClientPrepareSnapshotObjectsForFrame`
2. `ClientProcessVisibleSnapshotObjects` (`0x1000a4d0`) — iterates up to 1024
   snapshot objects (`ppVisible_objects`): pickups, inline brushes, and
   `client_effect` world entities.
3. `ClientRenderAndExpireMarks` — projects persistent decals and immediate
   `ShadowMark` / `WakeMark` fans.
4. `ClientUpdateAndQueueSpriteEffects` — queues active sprays such as
   `spawn_spray`.
5. `CClientGame::ClientQueueFirstPersonWeaponModel` — queues the view weapon.

### `RendOGL.dll` Collection, Sort & Dispatch

1. `RenderViewAndCollectVisibleScene` (`0x20057030`) bumps visibility stamps,
   sets projection/frustum planes, and calls `CollectVisibleWorldAndSceneItems`
   (`0x20048c40`).
2. `CollectVisibleWorldAndSceneItems` (`0x20048c40`) collects in order:
   - `OccludeBspWorld` -> `TraverseVisibleBspWithoutDynamicLights` (`0x200483b0`):
     `child0` first, first leaf-face reference wins; sky surfaces
     (`piVar2[3] == 0`) set `DAT_204bd5e4 = 1` and are not queued.
   - `OccludeAndQueueSceneObjects` (`0x20047ca0`): queues models/SMD bones via
     `QueueSmdBoneRenderElements` (`0x2001a6e0`) and entity effectors.
   - `RenderQueuedBillboardsAndBeamQuads` (`0x20046ca0`): billboard/beam quads.
   - Queued 3D triangle fans (`g_aQueued_3d_fans`, e.g., `ShadowMark`,
     shockwaves).
3. `SortRenderKeyPointerPairs` (`0x2004c860`) runs an unstable quicksort over
   `g_aRender_key_queue`. Because it is unstable, unrelated entries sharing a
   frame queue (opaque models, sprites, fog volumes, `spawn_spray`, view
   weapon) can permute equal-key `Sort = Water` faces.
4. `OGLRenderer::RenderSortedSurfaceRangeWithTimingLog` (`0x20074ca0`) draws
   every item in sorted order, updating procedural textures on bind via
   `UpdateAndApplyTextureProcedure` (`0x200032f0`).

### Relative `Sort` Buckets

| Sort Bucket | Contents |
|---:|---|
| `1` | Portals and mirrors (`BuildPortalOrMirrorCoordinateFrames` `0x2004aa00`; child view executes before main-view `Sort >= 3`) |
| `3` | Opaque world geometry, `ScrollN02`, and SMD models (`QueueSmdBoneRenderElements` `0x2001a6e0`, one entry per visible geometry bone) |
| `6` | `Alpha` / `VertDecay` translucent surfaces |
| `7` | Numeric particle sort (`SparkN02`, `SparkN03`, `RainN01`, `BubbleN01`) |
| `8` | Explicit `Sort = Water` surfaces |
| `9` | `Additive` (`Hell*`, `SparkN01`, `SmokeN01`, `SnowN01–02`, `Droplets01`, `spawn_spray`, `ShockWave` fans) |
| `Decal` | Immediate `ShadowMark` / `WakeMark` fans (ordered ahead of `Sort = Nearest` smoke puffs and particle sprays) |
| `12` | Standalone `FogOnly` volumes |

## 2. Cross-Pass Parity Rules & Known Gaps in `ShineNative`

`ShineNative` uses explicit passes in
[`src/frontend/map_view/render.rs`](../src/frontend/map_view/render.rs) rather
than a single sorted queue. The table below tracks the cross-pass ordering
requirements discovered during EffectLab parity work:

| Ordering Requirement | OG Basis | `ShineNative` Location | Status | EffectLab Bays |
|---|---|---|---|---|
| Clear stencil mask after portal pass in enhanced mode | `0x20076670` (`GL_NOTEQUAL 0`) | `render.rs` (after `render_portal_surfaces_recursive`) | Implemented | `Mirrors09–11` |
| Main-pass static world PVS culling | `0x200483b0` | `types/surface.rs` (`is_world_leaf_surface`), `loader.rs`, `render.rs` (`visible_world_surfaces`), `render/world.rs` | Implemented | `Atmosphere01–02` (`0/0`), `Atmosphere03` (`35/35`) |
| `ShadowMark` drawn before smoke puffs and particle sprays | `Sort = Decal` < `Sort = Nearest` | `render.rs` (`render_shadow_and_wake_marks` before `render_projectile_models`, `render_particle_sprays_range`, `render_smoke_puffs`) | Implemented | `Players18`, `Players20` |
| Shared `liquids/lava01` handle for non-procedural `ScrollN02` | `0x2007ee90`, `0x2007d6a0`, `0x20081360` | `loader/demo_models.rs` (`link_shared_lava_sources`), `loader/materials.rs`, `types/surface.rs` (`shared_lava_source`), `mod.rs` (`lava_source_updated`), `render/world.rs` | Implemented (1-frame phase open) | `Animation14–16` |
| Projectile & explosion-debris stencil shadows | `0x200762a0`, `0x20076670` | `render/effects.rs` (`render_projectile_models`, `DebrisKind::Explosion`), `effectlab/compare.py` (`spawn_spray` replay) | Implemented | `Projectiles02, 05, 06` |
| Unified `procedure_planes`, per-face culling, and `queue_faces` rank sort for live procedures | `0x20048dd0`, `0x20012600`, `0x200032f0` | `src/frontend/map_view/render/procedures.rs` | Uncommitted partial fix | Row 4 Sparks/Floors/Heat, `Displays01–02`, `LiquidFog02` |
| Static `func_portal` / `target_portal` child-view procedural pre-bind | `0x2004aa00`, `0x200032f0` | `render/procedures.rs` (`advance_live_procedures` checks `rotator.is_some()` only) | Open | `Displays07` (`Mcrystal` next to `Mirrors01` `PortalN01`) |
| `Sort = 3` `ScrollN02` vs `Sort = 8` `water::lava01` bind timing | `0x20074ca0` (`Sort = 3` < `Sort = 8`) | `render/procedures.rs` runs `bind_water(..., false)` before `render_opaque_surfaces` | Open | `Animation14–16` (1-step ripple lead) |
| Duplicate `(rank, texture_id)` water rebind / rewarp | `0x200032f0`, `0x200058b0` | `render/procedures.rs` deduplicates water sources solely by `texture_id` | Open | `Liquids07` (`CapsulaWaterGreen01` / `Water02Green06`) |
| Complete `water_order.rs` queue (skip `Sky`, `Additive` = `9`, snapshot pickups & `client_effect` sprays) | `0x1000a4d0`, `0x200483b0`, `0x2004c860` | `src/frontend/map_view/water_order.rs` | Open | `Liquids01`, `Pools07`, `Water01–05` |
| Standalone `FogOnly` drawn after opaque pickups/actors/dlights | `Sort = 12` | `render/world.rs` (`render_fog_volumes`) | Open | `Atmosphere03` (`35/35 px`) |

## 3. Postponed EffectLab Parity Follow-Up Plan

Remaining work when resuming rendering parity:

1. **Review/commit the uncommitted Phase 3 edit** in
   [`src/frontend/map_view/render/procedures.rs`](../src/frontend/map_view/render/procedures.rs)
   (already verified to clear `Displays01–02`, `Sparks01`, `Floors01, 04`,
   `Heat01`, and `LiquidFog02` to `0/0 · 0/0` in a targeted 20-bay sample).
2. **Finish the four open procedural/queue/fog fixes:**
   - Split `fog_only` (`Sort = 12`) in `render_fog_volumes` to run after opaque
     pickups/actors/dlights (`Atmosphere03` `35/35 px`).
   - Run static `portal_camera` (`func_portal` / `target_portal`) procedure
     pre-binds in `advance_live_procedures` (`Displays07`).
   - Defer non-startup `bind_water(..., false)` until after
     `render_opaque_surfaces` so `Sort = 3` `ScrollN02` samples the prior
     frame's `water::lava01` texture (`Animation14–16`).
   - Key water binds by distinct `(rank, texture_id)` with per-group
     `last_tex_id` (`Liquids07`) and complete `water_order.rs` queue entries:
     skip `SurfaceBlend::Sky`, use `sort = 9` for `Additive`/`AdditiveAlpha`,
     and include visible pickups (`Sort = 3`, per geometry bone) and
     `client_effect` sprays (`Sort = 7`/`9`) before `spawn_spray` and the view
     weapon (`Liquids01`, `Pools07`, `Water01–05`).
3. **Replay full Row 2/3/4 procedural suite** (`Sparks01–14`, `Floors01–04`,
   `Heat01–11`, `Liquids01–07`, `Pools01–07`, `Water01–05`, `LiquidFog01–08`,
   `Displays01–07`, `Submerged01–03`, `Animation14–16`, `Atmosphere01–03`,
   `Materials44`).
4. **Investigate `Weapons05` (`49/1`) and `Weapons06` (`87/8`) enhanced**
   interior shadow darkening patch against `0x200762a0` / `0x20047770` (see
   [SMD-ANIMATION-AND-MARKS-RE.md](SMD-ANIMATION-AND-MARKS-RE.md)).
5. **Inspect minor 1–2 px residuals** (`Physics02`/`Sprays02` at `(48, 357)`,
   `Players20` std, `Mirrors11` enh, `Projectiles02, 05, 07, 09` std) and run a
   full regression sweep + validation matrix before updating
   [LAB_RENDERING.md](LAB_RENDERING.md).
