# SMD Animation Blending & Surface Marks Reverse Engineering

Reference guide for future reverse engineering and parity debugging of SMD
skeletal posing, shared animation scripts, action-slot blending, and projected
surface marks (including `ShadowMark`) across `ShineEng.dll` and `RendOGL.dll`.

## Verified Binary Baselines

- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

| Binary | VA | Symbol | Purpose |
|---|---|---|---|
| `RendOGL.dll` | `0x20002780` | `MultiplyMatrix4x4` | 4×4 matrix multiplication (`mul::<true>`) |
| `RendOGL.dll` | `0x20015d30` | `LoadSmdAnimationScript` | Shared `.sms`/`.sma` caching & owner scale capture |
| `RendOGL.dll` | `0x200186e0` | `UpdateSmdBoneHierarchyTransforms` | Recursive bone transform propagation |
| `RendOGL.dll` | `0x2001a6e0` | `QueueSmdBoneRenderElements` | Per-bone (`0..nCount`) render & shadow-volume queueing |
| `RendOGL.dll` | `0x20019420` | `BuildSmdSurfaceShadowBatch` | Copies the bone center, conditionally skins the bone, then advances batch counts. Statistics include changes made by skinning because the routine snapshots both counts before the call. |
| `RendOGL.dll` | `0x2001ac40` | `UpdateAndQueueSmdModel` | Per-entity pose update, root X/Y zeroing, attachments |
| `RendOGL.dll` | `0x2001d000` | `ParseSmdBoneKeyFrame` | Keyframe record parsing & owner scale application |
| `RendOGL.dll` | `0x2001ddf0` | `BlendSmdBoneKeyFrames` | Action blend modes `0/1/5/6/7` in x87 `f64` |
| `RendOGL.dll` | `0x2001fbe0` | `ApplySmdActionTracksAndClearUnanimatedBones` | Track binding by ordinal & bone clearing |
| `RendOGL.dll` | `0x2001fe30` | `BindSmdActionSlotsAndApplyPose` | 4-slot (`0x40` stride) entity action evaluator |
| `RendOGL.dll` | `0x20047770` | `SetObjectTransformAndLocalView` | Modelview setup & light-dir basis projection |
| `RendOGL.dll` | `0x20048c40` | `CollectVisibleWorldAndSceneItems` | Fan frustum culling & sort-key queueing |
| `RendOGL.dll` | `0x200492a0` | `QueueIndexedEffectorTriangleFan` | `IRender3D` vtable `+0x108` 3D fan queue (`0x800` cap) |
| `RendOGL.dll` | `0x20073200` | `RenderDynamicLightPassesForCurrentMesh` | Additive dlight pass (`Lens/dot_r`, `GL_CLAMP`) |
| `RendOGL.dll` | `0x20073ce0` | `EndEffectorRenderBuffersWithHardwarePasses` | Effector batch submission & `EF_POLYGON_OFFSET` |
| `RendOGL.dll` | `0x20055670` | `OpenGLApplyPackedRenderState` | Cached GL packed state word (`0x12`, `0x113`, etc.) |
| `RendOGL.dll` | `0x20074260` | `EndEffectorRenderBuffers` | Dispatches `g_pShadow_volume_effector` batches |
| `RendOGL.dll` | `0x200760e0` | `DrawStencilShadowSilhouetteQuads` | `GL_TRIANGLE_STRIP` silhouette quad emission |
| `RendOGL.dll` | `0x200762a0` | `BuildAndRenderStencilShadowVolume` | Front/back face test, adjacency & stencil passes |
| `RendOGL.dll` | `0x20076670` | `DrawStencilShadowFullscreenOverlay` | Fullscreen `0.6` RGB darkening quad (`GL_NOTEQUAL 0`) |
| `ShineEng.dll` | `0x1000ad30` | `ClientProjectSurfaceMark` | Decal quad build (`0x1000ae99..0x1000aeea`) & emit |
| `ShineEng.dll` | `0x1000f5d0` | `ClientProjectObjectShadowMark` | `MEDIA_SHADOW_MARK` (`0x40`) ground projection |
| `ShineEng.dll` | `0x101289d0` | `BuildClippedBrushWinding` | Plane-by-plane winding clip (`±0.5` tolerance) |
| `ShineEng.dll` | `0x10128cd0` | `ProjectClippedDecalOntoWorld` | Side-plane generation & BSP surface clip |
| `ShineEng.dll` | `0x10129c00` | `WorldClipBoxTraceToBrush` | Box trace (`0.0125` tolerance / `0.00093` clamp) |
| `ShineEng.dll` | `0x10148c20` | `RotatePointAroundAxisDegrees` | Decal basis rotation around contact normal |

---

## Part 1 — SMD Skeletal Posing, Shared Animation Scripts & Action Blending (`RendOGL.dll`)

### 1.1 Shared `PlayerAnim.sms` Caching, Scale & Bone Ordinals

- `LoadSmdAnimationScript` (`0x20015d30`, `__fastcall`) looks up the referenced
  animation resource in `g_sAnimation_resource_registry` via
  `FindOrCreateAnimationResource`. If the resource is not yet loaded
  (`nLoaded == 0`), it binds `this->pOwner_model = model` and captures the
  owner model's scale (`flOwnerScale`, stored at `this->nOwner_field` in the
  decompile; `baster.smd` = `1.2`).
- Subsequent player models that share `PlayerAnim.sms` with `flScale = 1.0` and
  no dedicated `.sma` (`fatman`, `paul`, `kc_301f`, `RD_600M`, `Rock_Ray`)
  reuse that single cached animation resource:
  - `ParseSmdBoneKeyFrame` (`0x2001d000`, `__thiscall`) builds 32-byte keyframe
    records (`frame`, `rotation[3]`, `translation[3]`, `flags`) with skipped
    indices filled by zero records and duplicate explicit keys (`0x400`)
    rejected. Translations are scaled by the **owner** model's scale (`1.2`),
    not the borrowing model's `1.0`.
  - `ApplySmdActionTracksAndClearUnanimatedBones` (`0x2001fbe0`, `__thiscall`)
    indexes `(this->pOwner_model->bones).ppData[track->bone_index]` directly by
    bone ordinal. In those five models, bone ordinals `27..32` swap
    `R_thumb1..3` and `R_finger1..3` relative to `baster.smd`, so rebinding
    shared tracks by ordinal (instead of name) is required for parity
    (`Players07, 10, 12, 13, 14`: `3744–4716 px → 0/0 · 0/0`).

### 1.2 Action Slot Binding & Per-Entity Pose Update

- `UpdateAndQueueSmdModel` (`0x2001ac40`, `__thiscall`) reads the submitted
  entity's four `0x40`-byte action slots at `entity + 0x19c` and calls
  `BindSmdActionSlotsAndApplyPose` (`0x2001fe30`, `__thiscall`) with
  `g_OGLRenderFrameInput.flScene_time` (frame input `+0x78`).
- `BindSmdActionSlotsAndApplyPose` iterates slots `0..4` (`iVar4 += 0x40`),
  skipping empty (`nAction_id == 0`) or out-of-range slots, sets
  `nActive_slot_index` sequentially across applied slots, and invokes
  `ApplySmdActionTracksAndClearUnanimatedBones` (`0x2001fbe0`).
- On `nActive_slot_index == 0`, any bone not touched during that slot
  (`bone->nPose_generation != g_nSmd_bone_pose_generation`) has its 6
  `animated_rotation`/`animated_translation` floats zeroed.
- After action evaluation, `UpdateAndQueueSmdModel` applies per-bone rotation
  overrides from `entity + 0x2b0` (for `bone_index > 0`), and unless
  `RF_FIRST_PERSON_HAND` (`0x800`) is set, zeroes root bone 0's animated X and
  Y translation while preserving Z and rotation.
- Attached weapons use `RF_ATTACH_WEAPON_MODEL` (`0x1000`): model index at
  `entity + 0x3b3`, bone index at `entity + 0x3b2`, and muzzle-flash visibility
  gated by flag `0x4000`. Attached weapon meshes use the same `0..255` lighting
  path (`0x20049420`, `0x20042c70`) and `SetObjectTransformAndLocalView`
  (`0x20047770`).

### 1.3 `BlendSmdBoneKeyFrames` (`0x2001ddf0`) & x87 `f64` Precision

`BlendSmdBoneKeyFrames` (`__thiscall`) computes:

- `flKeyFrac = (next_time == current_time) ? 0.0 : (eval_time - current_time) / (next_time - current_time)`
- Forces `blend_mode = SMD_BLEND_REPLACE (0)` when `this->nActive_slot_index == 0`.
- Rotation deltas wrap by `±360.0` whenever `next - cur` exceeds `±120.0`
  degrees (`> 120.0 => -= 360.0`, `< -120.0 => += 360.0`).
- Supported blend modes:
  - **`0` (`SMD_BLEND_REPLACE`):** `rot = cur + (next - cur) * flKeyFrac`,
    linear translation.
  - **`1` (`SMD_BLEND_ADDITIVE`, flag `0x20`):** adds interpolated rotation
    (all bones) and translation (bones `> 0`) to `pBone->animated_*`.
  - **`5` (`SMD_BLEND_AVERAGE`, flag `0x10`):** weight `1.0 / active_slot_index`;
    wraps interpolated target against current `animated_rotation`, and for
    non-root bones sets `trans = (trans + sample_trans) * factor`.
  - **`6` (`SMD_BLEND_CROSSFADE_TO_START`, flag `0x80`):** blends from current
    `animated_*` toward `track->keys[nRange_start]` using
    `progress = flFrame_time * scale * (flBlend_time - flStart_time)`, copying
    directly once `progress >= 1.0`.
  - **`7` (`SMD_BLEND_TRANSITION_RANGE`, flag `0x40`):** skips bones whose
    `current_key` is all-zero `(0,0,0) / (0,0,0)`, computes
    `progress = (nCurrent_frame - nRange_start) / (nRange_end - nRange_start)`,
    and while `progress < 1.0` blends from current `animated_*` toward the
    interpolated track sample (wrapping rotation against `animated_rotation`).

**Critical x87 precision detail (`Players20`, `0/4 → 0/0`):**
On x86, `BlendSmdBoneKeyFrames` holds the intermediate keyframe interpolation
`(next - cur) * flKeyFrac + cur` and the blend accumulation on the x87 stack
before rounding **once** to `f32` when storing back into
`pBone->animated_rotation` / `pBone->animated_translation`. Rounding
`sample_track` to `f32` before applying mode `7` (`progress = 3/4 = 0.75`)
introduced a `9.537e-7°` drift on `baster.smd`'s `Spine` (`bone[10]`), tipping
`R_shoulder` (`bone[24]`) and its descendant chain (plus attached
`hands/rlauncher.smd`) by `-1 ULP` (`-3.8147e-6`) in world Z. Keeping
`sample_track_f64` and modes `0/1/5/6/7` in `f64` before the final `f32` store
matches `RendOGL.dll` exactly.

### 1.4 Hierarchy Propagation & View Transform

- `UpdateSmdBoneHierarchyTransforms` (`0x200186e0`, `__thiscall`) copies the
  parent 4×4 matrix, optionally multiplies translation
  `base_translation + animated_translation` (`BONE_XFORM_APPLY_TRANSLATION`),
  and applies Euler rotations `base_rotation + animated_rotation` in the order
  selected by `transform_flags & BONE_XFORM_ROT_ORDER_MASK` using
  `MultiplyMatrix4x4` (`0x20002780`).
- `SetObjectTransformAndLocalView(float *origin, float *basis)` (`0x20047770`)
  multiplies `view * world` via `MultiplyMatrix4x4` (`mul::<true>(&view, &world)`)
  and projects `aWorld_shadow_light_dir` onto the bone basis columns in **x87
  `f64`** before storing to `f32` (`0x20047908..0x2004795c`).

---

## Part 2 — Surface Marks & `ShadowMark` Projection (`ShineEng.dll` + `RendOGL.dll`)

### 2.1 `ClientProjectObjectShadowMark` (`0x1000f5d0`, `__thiscall`)

- Active when `cg_NoShadows == 0` (forced to `1` if `r_shadows != 0`) and
  `(nPowerup_bits & 0x20) == 0`.
- Sweeps down `183.0` units (local player) or `128.0` units (other entities)
  with box `mins = (-15, -15, 0)`, `maxs = (15, 15, 2)` and mask `0x103` via
  `ClientTraceWorldAndSnapshotObjects`.
- `WorldClipBoxTraceToBrush` (`0x10129c00`) uses a `0.0125` entry/exit
  tolerance and clamps negative entry fractions to `0.00093`, yielding
  `fade = 1.0 - fraction` → byte alpha/RGB `254/255` on grounded actors.
- On contact, sets `out_ground_z = end.z + 1.0`, resolves `MEDIA_SHADOW_MARK`
  (`0x40`), and calls `ClientProjectSurfaceMark` with `radius = 34.0`,
  `angle = render_angles[1]`, `color = [fade, fade, fade, 1.0]`, `dwFlags = 0`,
  `bImmediate = 1`.

### 2.2 `ClientProjectSurfaceMark` (`0x1000ad30`, `__thiscall`)

- Normalizes the contact normal, builds a perpendicular axis via
  `VectorConstructPerpendicular`, rotates by `angle` degrees via
  `RotatePointAroundAxisDegrees` (`0x10148c20`, `__cdecl`), and forms the
  second tangent axis via cross product (`U`, `V`).
  Native `mark_axes` keeps the supplied degrees through pool growth and
  computes radians in `f64` before rounding sine and cosine to `f32`.
- **Exact quad corner construction (`0x1000ae99..0x1000aeea`):** builds corners
  in order `(-U,-V), (+U,-V), (+U,+V), (-U,+V)` with asymmetric x87 spills:
  ```rust
  let r = f64::from(radius);
  for i in 0..3 {
      let o = f64::from(origin[i]);
      let u = f64::from(right[i]);
      let v = f64::from(up[i]);
      let ru = r * u;
      let f15 = f64::from((o - ru) as f32);
      let f18 = f64::from((r * v) as f32);
      quad[0][i] = (f15 - f18) as f32;
      quad[1][i] = ((ru + o) - f18) as f32; // keeps r * U[i] on x87
      quad[2][i] = ((u + v) * r + o) as f32;
      quad[3][i] = (f18 + f15) as f32;
  }
  ```
- Extrusion vector is `proj_dir = normal * -20.0`.
- Color channels are packed to RGBA8 bytes via `ftol()`.
- `dwFlags`: `0x01` fades alpha instead of RGB during the last `4.0s` of
  `cg_MarkTime`; `0x02` performs PVS cluster visibility check; `0x10` triggers
  surface effect at centroid.
- `bImmediate != 0` (`ShadowMark` / `WakeMark`) submits directly to
  `IRender3D` vtable `+0x108` (`QueueIndexedEffectorTriangleFan` `0x200492a0`)
  instead of allocating from the 200-entry persistent mark pool.

### 2.3 `ProjectClippedDecalOntoWorld` (`0x10128cd0`) & `BuildClippedBrushWinding` (`0x101289d0`)

The [engine C++ implementation](../decomp/src/ShineEng/world_brush.cpp)
alternates two point buffers during clipping. A clip pass rejects an input
of 62 or more points. When a completed fragment would exceed the output
point budget, the writer drops the entire fragment and leaves both counters
unchanged.

- `ProjectClippedDecalOntoWorld` (`__thiscall`) collects up to 64 BSP surfaces
  inside the swept quad AABB (`CollectBspNodesInBoxRecursive`) and builds
  `num_sides + 2` clip planes:
  - 4 side planes from adjacent quad edges `(a, b)`:
    `e = b - a`, `neg_p = a - (a + proj_dir)` (in `f64`),
    `raw = (e × neg_p) as f32`. Keep the length and reciprocal wide
    (`0x10128f9c..0x10128fc9`), then store `pn[i] = (raw[i] * inv) as f32`,
    `pd = dot(pn, a) as f32`.
  - Front plane: `(n, dot(n, quad[0]) - 32.0)`.
  - Back plane: `(-n, dot(-n, quad[0]) - 20.0)`.
- Planar faces (`type == 1`) require `dot(unit_dir, face.normal) <= -0.5`;
  curved patches (`type == 2`) test triangle normals against `-0.1` / `-0.05`.
- `BuildClippedBrushWinding` (`0x101289d0`, `0x10128a50..0x10128bbe`) classifies
  vertex distances `(dot(p, pn) - pd) as f32` with `±0.5` tolerance (`> 0.5`
  front, `< -0.5` back, otherwise on-plane) and clips crossing edges using x87
  `f64`: `t = da / (da - db)`, `((b[k] - a[k]) * t + a[k]) as f32`.
- **Why this mattered (`Players18`, `0/1 → 0/0` at `(395, 381)`):**
  With analytical `f32` clipping, `ShadowMark` fan `#70` differed by ~`0.0002`
  in vertex position and `5e-6` in `v` UV (`0.8207962` vs OG `0.8207911`). At
  `(395, 381)`, `fx * 256 = 116.496` straddled `llvmpipe`'s 8-bit fixed-point
  bilinear weight boundary (`116.5`), flipping `ShadowMark` source alpha from
  `30/255` to `31/255` and floor blue from `26` to `25`. Reproducing the exact
  x87 corner, plane, and clip rounding reproduced every vertex of both fans
  bit-for-bit.

### 2.4 Queueing & Rendering (`RendOGL.dll`)

- **`QueueIndexedEffectorTriangleFan` (`0x200492a0`, `IRender3D` vtable
  `+0x108` at RVAs `0x9507c` and `0x951d8`, `ret 12`):** Appends up to `0x800`
  records (stride `0x1cc`, max 16 stored 24-byte vertices), converting input
  `(x, y, z, RGBA, u, v)` into stored `(x, y, z, u, v, RGBA)` with fan indices
  `(0, i+1, i+2)`.
- **`CollectVisibleWorldAndSceneItems` (`0x20048c40`, `__fastcall`):** Computes
  each queued fan's AABB, frustum-culls it, resolves its fog volume, and
  enqueues `effector->render_sort_key | fog_idx * 2`.
- **`EndEffectorRenderBuffersWithHardwarePasses` (`0x20073ce0`, `__fastcall`):**
  When `EF_POLYGON_OFFSET` is set, enables `GL_POLYGON_OFFSET_FILL` (`0x8037`)
  with `glPolygonOffset(-1, -2)` (`DAT_200a613c`, `DAT_200a6164`).
- **Draw ordering relative to smoke and sprays:** `ShadowMark` uses
  `Sort = Decal` (`< Sort = Nearest` for `SmokePuff` / `smokeGrey*_sp` and
  `ParticleSpray`). `ShineNative` calls `render_shadow_and_wake_marks` in
  `src/frontend/map_view/render.rs` ahead of `render_projectile_models`,
  `render_particle_sprays_range`, and `render_smoke_puffs` (`Players18`,
  `Players20`).
- **`RenderDynamicLightPassesForCurrentMesh` (`0x20073200`, `__thiscall`):**
  Projects dynamic lights using `Lens/dot_r` with `GL_CLAMP` (`0x2900`)
  half-border blending and x87 `FISTP` round-ties-even vertex colors.

---

## Part 3 — Enhanced Stencil Shadow Volumes (`RendOGL.dll`)

- **`QueueSmdBoneRenderElements` (`0x2001a6e0`, `__thiscall`):** Iterates bones
  in `0..bone_count` index order. When `r_Shadows != 0`, `stencil_bits >= 5`,
  `RFI_NOWORLDMODEL == 0`, and `RF_FIRST_PERSON_HAND` is clear, it enqueues
  `g_pShadow_volume_effector` immediately before that bone's mesh so each bone
  writes depth and decrements stencil (`GL_DECR`) before the next bone runs.
- **`EndEffectorRenderBuffers` (`0x20074260`, `__fastcall`):** Checks
  `pOVar3 == g_pShadow_volume_effector` and dispatches directly to
  `BuildAndRenderStencilShadowVolume`.
- **`BuildAndRenderStencilShadowVolume` (`0x200762a0`, `__fastcall`):**
  - Requires `r_Shadows != 0` and `stencil_bits > 3`.
  - Clamps vertex count to `0x400`, index count to `0x1800`, and per-vertex
    adjacency list to `0x20` entries (`g_aShadow_vertex_adj`).
  - Extrudes every batch vertex by `-aLocal_shadow_light_dir * 512.0`.
  - Classifies triangles as lit when `dot(cross(v1-v0, v2-v0), local_light) > 0.0`
    with asymmetric x87 spills (`0x200763df..0x20076465`): `ab` (`v1-v0`) and
    `ac2` (`v2.z-v0.z`) stay in `f64`, `ac0`/`ac1` and `cross_x`/`cross_y` spill
    to `f32`, and `cross_z` stays in `f64`.
  - Applies packed state `0x12` via `OpenGLApplyPackedRenderState` (`0x20055670`:
    `GL_LEQUAL`, `glDepthMask(0)`), disables color write, enables
    `GL_STENCIL_TEST` (`GL_ALWAYS, 1, 0xff`), runs `GL_INCR` on `GL_BACK` (or
    `GL_FRONT` when `VIEW_FLAG_PORTAL_CLIP_PLANE` is set) then `GL_DECR` on the
    opposite cull face, re-enables color write, and **leaves `GL_STENCIL_TEST`
    + `GL_DECR` active** for the immediately following bone mesh and any
    subsequent translucent smoke billboards drawn before
    `DrawStencilShadowFullscreenOverlay` (`0x20076670`, clearing `Players15`
    enhanced `50/122 → 0/0`). See
    [SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md](./SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md).
- **`DrawStencilShadowSilhouetteQuads` (`0x200760e0`, `__cdecl`):** Iterates
  directed adjacency edges with `nFace_lit != 0`, skips any edge whose reverse
  edge also has `nFace_lit != 0`, and emits `GL_TRIANGLE_STRIP(v, v-ext, w, w-ext)`.
  The routine samples probe flag bit 0 on entry. With the probe armed, it
  finishes all edges of the current source vertex before checking whether
  more than four strips have been emitted. It then records the cycle counter
  in seconds, sets flag bit 1 and returns, so a probe can include more than
  five strips.
- **`DrawStencilShadowFullscreenOverlay` (`0x20076670`, `__fastcall`):** When
  `g_nLast_stencil_shadow_frame == g_nRender_frame_counter`, draws a fullscreen
  quad at `RGB (0.6, 0.6, 0.6)` with `GL_NOTEQUAL 0 0xff` and packed state
  `0x113` (keeps `GL_DEPTH_TEST` enabled and `glDepthMask(1)`) at eye-space
  `z = -10.0` under the active projection, then disables `GL_STENCIL_TEST`.
  Because the viewmodel renders in `glDepthRange(0.0, 0.3)` (restored to
  `[0.0, 1.0]` before the overlay only when post-viewmodel world effectors
  draw), the overlay depth-rejects the viewmodel instead of darkening it.
- **Projectiles & explosion debris (`src/frontend/map_view/render/effects.rs`):**
  `render_projectile_models` (e.g., `GrenadeFly` `Projectiles02`) and
  `DebrisKind::Explosion` in `render_debris_and_brass` (e.g., `RocketExplode`
  `Projectiles05`) emit stencil shadow volumes via `stencil_batch` (sampling
  `sample_light_grid_and_dlights_255` when `!model.lighting_diffuse`) and
  disable `GL_STENCIL_TEST` afterward.
- **Resolved — Viewmodel depth range, overlay depth test & `Sort >= 9` spray
  `GL_DECR` (`Weapons05–06` → `0/0 · 0/0`):** Commit `fe7b7029` matched
  `RendOGL` in four files (`src/frontend/map_view/render.rs`,
  `src/frontend/map_view/render/viewmodel.rs`,
  `src/frontend/map_view/render/effects.rs`, and
  `src/frontend/map_view/render/shadows.rs`): `DrawStencilShadowFullscreenOverlay`
  keeps `GL_DEPTH_TEST` enabled with `glDepthMask(1)` at eye-space `z = -10.0`,
  the viewmodel uses `glDepthRange(0.0, 0.3)` instead of clearing the depth
  buffer (restoring `[0.0, 1.0]` before `finish_stencil_shadows()` only when
  post-viewmodel world effectors draw, otherwise after), and `Sort >= 9`
  sprays run with stencil `GL_DECR` active when
  `opts.enhanced_shadows && batch_shadows`. This cleared both enhanced
  `Weapons05` (`49/1 → 0/0`) and `Weapons06` (`87/8 → 0/0`), bringing enhanced
  parity to `53/56` model bays (only 1 px residuals remain on `Mirrors11`,
  `Projectiles02`, and `Projectiles05`).

---

## Rust Implementation Cross-Reference

| Subsystem | Original VA | Rust File & Symbol |
|---|---|---|
| Sparse keyframe `f64` sampling | `0x2001d000`, `0x2001ddf0` | `src/renderer/formats/sma/preview_gates.rs` (`sample_track_f64`) |
| Layered blend modes `0/1/5/6/7` in `f64` | `0x2001ddf0` | `src/renderer/formats/skeleton/skinning.rs` (`layered_pose_matrices_with_rotations_and_scale`) |
| Bone hierarchy propagation | `0x200186e0`, `0x20002780` | `shared/smd_pose.rs` (`pose_matrices::<true>`, `mul::<true>`) |
| Shared `PlayerAnim.sms` scale & ordinals | `0x20015d30`, `0x2001fbe0` | `src/frontend/map_view/render/actors.rs` (`render_bots`) |
| Attached weapon rendering & `0..255` light | `0x2001ac40`, `0x20047770`, `0x20049420`, `0x20042c70` | `src/frontend/map_view/render/actors.rs` (`draw_attachment_lit`), `src/frontend/map_view/sim/world_movers.rs` (`sample_light_grid_and_dlights_255`), `src/frontend/map_view/render/math.rs` (`bone_light`, `packed_light_255`) |
| Decal quad build & x87 side planes / clipping | `0x1000ad30`, `0x10128cd0`, `0x101289d0` | `src/frontend/map_view/sim_effects.rs` (`mark_clip_planes`, `clip_mark_poly_x87`, `clip_mark_in_basis`) |
| Actor shadow mark trace & byte expansion | `0x1000f5d0`, `0x10129c00` | `src/frontend/map_view/render/shadows.rs` (`trace_actor_shadow`) |
| Enhanced stencil shadow volumes & strips | `0x2001a6e0`, `0x20074260`, `0x200760e0`, `0x200762a0`, `0x20076670` | `src/frontend/map_view/render.rs`, `src/frontend/map_view/render/viewmodel.rs`, `src/frontend/map_view/render/effects.rs`, `src/frontend/map_view/render/shadows.rs` (`batch_silhouette`, `stencil_batch`, `finish_stencil_shadows`), `src/frontend/map_view/render/actors.rs` (`render_pickups`, `render_bots`) |
