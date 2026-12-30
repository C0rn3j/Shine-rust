# Smoke Trails, Debris Trails & Sorted Billboard Queue Reverse Engineering

Reference guide for future reverse engineering and parity debugging of
rocket/grenade/brass/debris smoke trail sprites, billboard quad expansion,
unstable fan queue sorting, and stencil interaction across `ShineEng.dll` and
`RendOGL.dll`.

## Verified Binary Baselines

- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

See also [FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md](./FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md)
(shell casing ejection & dynamic lights),
[SMD-ANIMATION-AND-MARKS-RE.md](./SMD-ANIMATION-AND-MARKS-RE.md) (3D fan queue
& stencil shadow volumes), [PICKUP-RENDERING-RE.md](./PICKUP-RENDERING-RE.md)
(model lighting), [LAB_RENDERING.md](./LAB_RENDERING.md) (EffectLab results),
and [DEMOS.md](./DEMOS.md) (demo playback integration).

| Binary | VA | Symbol | Purpose |
|---|---|---|---|
| `ShineEng.dll` | `0x10007bb0` | `ClientCreateTimedMediaEffect` | Timed sprite allocation, random rotation `((f + f) * 360.0)` with `rand()`, `inv_duration` |
| `ShineEng.dll` | `0x10007ce0` | `ClientSpawnProjectileSmokeTrail` | Rocket/grenade `media 1` (`smokeGrey0_sp..7_sp`) puff helper (`alpha = 1.0`, `flags = 0x212`) |
| `ShineEng.dll` | `0x10007f60` | `ClientUpdateTrajectoryTrailEffects` | Per-step rocket/grenade/brass/debris trail emission (`smoketrail` vs `BrassTrail` cvars) |
| `ShineEng.dll` | `0x1000b300` | `ClientMediaGetVariant` | Selects a variant handle from a precached media array |
| `ShineEng.dll` | `0x1000b770` | `ClientPrecacheGameMedia` | Registers `media 1` (`0x1016a8f0`, `smokeGrey0_sp..7_sp`) and `media 0x22` (`0x1016af80`, `smtrail1_sp..8_sp`) |
| `ShineEng.dll` | `0x10014010` | `ClientUpdateAndQueueSpriteEffects` | Per-frame growth, expiry, negative-`flFrame_rate` variant selection, two-step `ftol` alpha fade, queueing into `ppRender_sprites` (`engine + 0x1e7dc0`, count `engine + 0x1e7dc4`) |
| `ShineEng.dll` | `0x100163d0` | `ClientEjectShotgunShellCasing` | Shotgun shell casing spawn & `BrassTrail` eligibility |
| `ShineEng.dll` | `0x10016810` | `ClientEjectBulletShellCasing` | Bullet shell casing spawn & `BrassTrail` eligibility |
| `ShineEng.dll` | `0x10017480` | `ClientUpdateBouncingModelObject` | Updates bouncing casings & debris fragments |
| `ShineEng.dll` | `0x100176b0` | `ClientSpawnType6ModelFragment` | Grenade debris fragment (`GrenadeDebris.smd`) spawn |
| `RendOGL.dll` | `0x20001a80` | `RotateVectorAroundAxis` | Rotated billboard up-axis construction |
| `RendOGL.dll` | `0x20046ca0` | `RenderQueuedBillboardsAndBeamQuads` | Billboard basis, asymmetric x87 corner accumulation, submission to `IRender3D::QueueIndexedEffectorTriangleFan` (`+0x108`) |
| `RendOGL.dll` | `0x20048c40` | `CollectVisibleWorldAndSceneItems` | Frustum culling and sort-key queueing for 3D fans |
| `RendOGL.dll` | `0x200492a0` | `QueueIndexedEffectorTriangleFan` | 4-vertex fan triangulation `[0, 1, 2, 0, 2, 3]`, `0x1cc`-stride fan buffer |
| `RendOGL.dll` | `0x2004b640` | `OGLRenderer::ResetAndFlush` | Vtable `+0xa0` (`renderer + 0x95170`), flush point after sorting `g_aRender_key_queue` |
| `RendOGL.dll` | `0x2004c860` | *(sort routine)* | Unstable iterative quicksort + selection sort on `g_aRender_key_queue` (permutes equal-key smoke puffs) |
| `RendOGL.dll` | `0x200762a0` | `BuildAndRenderStencilShadowVolume` | Leaves `GL_STENCIL_TEST` (`GL_ALWAYS/1`, `GL_DECR`) active across subsequent translucent smoke draws until `DrawStencilShadowFullscreenOverlay` (`0x20076670`) |

---

## 1. Media Tables & Effector Sort Ordering (`weapon_actions.ses`)

`ClientPrecacheGameMedia` (`0x1000b770`) registers two 8-variant sprite media
tables defined in `Data/Effectors/basic/weapon_actions.ses`:

- **`media 1` (`0x1016a8f0`, 8 variants):** `smokeGrey0_sp..7_sp`, maps
  `smoke/SMOKEJ00..07` (`32×32` neutral greyscale RGB with alpha).
  Parameters: `Cull = TwoSided`, `Sort = Additive` (`9`),
  `Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'`, `RgbGen = FromClient`,
  `AlphaGen = FromClient`, mipmaps enabled (no `Nomipmaps`).
- **`media 0x22` (`0x1016af80`, 8 variants):** `smtrail1_sp..8_sp`. Same blend
  and sort order (`9`), mipmaps enabled.

### Critical Sort-Order Interaction (`Projectiles06`: `1146/10201 → 0/0`)

In `Data/Effectors/basic/weapon_actions.ses` line 501, `partExplGrenSmoke0`
has `//Sort = Additive` commented out, giving it `sort_order = 3` (`< 9`).
By contrast:

- `partExplGrenSpark0` and `partExplRocketSpark0` have `Sort = Additive` (`9`).
- `partExplGrenFire0` has `Sort = Nearest` (`15`).
- Smoke and debris trail puffs (`smokeGrey0_sp..7_sp`, `smtrail1_sp..8_sp`)
  have `Sort = Additive` (`9`).

Consequently, smoke puffs **must** draw:
1. **After** opaque `rocket.smd` / `grenade.smd` models and **after**
   `sort_order < 9` particle sprays (e.g., `partExplGrenSmoke0`).
2. **Before** `sort_order >= 9` particle sprays (e.g., `partExplGrenSpark0`,
   `partExplRocketSpark0`, `partExplGrenFire0`) and **before** `Rocket_Glow`
   (`PolyBlend`).

Splitting spray rendering into `step_particle_sprays` +
`render_particle_sprays_range(min_sort, max_sort_exclusive)` around
`SORT_ADDITIVE = 9` in `src/frontend/map_view/render.rs` matches this exact
ordering.

---

## 2. Spawning & Per-Frame Sprite Update (`0x10007bb0`, `0x10007f60`, `0x10014010`)

### Trail Emitter Parameters

| Source | Media | Effector Family | Flags | Initial Radius | Growth / Frame | Life (s) | Step (s) | Alpha | Cvar |
|---|---|---|---|---:|---:|---:|---:|---:|---|
| Rocket | `1` | `smokeGrey0_sp..7_sp` | `0x212` | `64.0` | `1.0` | `2.0` | `0.05` | `1.0` | `smoketrail` |
| Grenade | `1` | `smokeGrey0_sp..7_sp` | `0x212` | `50.0` | `1.0` | `1.5` | `0.05` | `1.0` | `smoketrail` |
| Brass casing | `1` | `smokeGrey0_sp..7_sp` | `0x212` | `5.0` | `1.0` | `0.5` | `0.06` | `0.4` | `BrassTrail` |
| Grenade debris | `0x22` | `smtrail1_sp..8_sp` | `0x242` | `30.0` | `4.0` | `0.4` | `0.06` | `0.4` | `smoketrail` |

### Random Rotation Draw (`ClientCreateTimedMediaEffect`, `0x10007bb0`)

Each emitted puff with random orientation consumes **1** `rand()` draw
(`0x10007bf3..0x10007c1a`):

```rust
let f = f64::from((rand_val & 0x7fff) as i32) * f64::from(3.051_851e-5_f32) - 0.5_f64;
let angle_deg = ((f + f) * 360.0_f64) as f32; // range [-360, +360) deg
```

Lifetime reciprocal is computed once at spawn as
`inv_duration = (1.0_f64 / f64::from(end_time - start_time)) as f32`.

### Per-Frame Update (`ClientUpdateAndQueueSpriteEffects`, `0x10014010`)

- **Expiry (`0x10014063`):** retained while `end_time > now && radius != 0.0`.
- **Radius growth (`0x10014201`):** incremented once per client frame by the
  growth nibble `(flags >> 4) & 0xf` (`1.0` for `0x212`, `4.0` for `0x242`).
  In OG this is bounded by the default `g_cvar_maxFPS = 90` cap
  (`app_win32.cpp:540`, `cvar_defs.cpp:296`); `ShineNative` mirrors that with
  `MIN_SMOKE_GROW_INTERVAL = 1.0 / 90.0` in `step_smoke_puff_radius`.
- **Normalized age:** `frac = ((now - start_time) * inv_duration).clamp(0.0, 1.0)`.
- **Variant selection (`0x1001414d..0x10014195`):** when `flFrame_rate < 0.0`,
  `idx = clamp(ftol(frac * count), 0, count - 1)`.
- **Two-step `ftol` alpha fade (`0x10014295..0x1001436d`):** when `flags & 0x200`
  (`SPRITE_FLAG_FADE_ALPHA`), truncates twice to `u8`:
  ```rust
  let a0 = (alpha * 255.0).trunc().clamp(0.0, 255.0) as u8;
  let a = (f32::from(a0) * (1.0 - frac)).trunc().clamp(0.0, 255.0) as u8;
  ```
- Queued into `CClientGame` (`engine + 0x1a53d0`) `+ 0x429f0`:
  `ppRender_sprites` (`engine + 0x1e7dc0`) and `nNum_sprites`
  (`engine + 0x1e7dc4`, cap `0x180`).

---

## 3. `RendOGL.dll` Billboard Expansion, Triangulation, Unstable Queue Sort & Stencil Interaction

### Billboard Basis (`0x20046ca0`, `0x20001a80`)

- **Zero angle (`0x20046d4b`):** uses `br = -right * radius` and `bu = +up * radius`.
- **Non-zero angle (`0x20046ce3..0x20046d49`):** rotates `up` around `forward`
  via `RotateVectorAroundAxis` (`0x20001a80`) and computes
  `right_rot = forward × up_rot`, which matches `axis_sin_cos(-angle_deg)` on
  the camera `(right, up)` basis.

### Asymmetric x87 Corner Accumulation (`0x20046e18..0x20047028`)

`RenderQueuedBillboardsAndBeamQuads` keeps `origin.x ± br.x` on the x87 stack
before adding `± bu.x`, while spilling Y and Z to `f32` between additions
(`billboard_corner` in `src/frontend/map_view/render/math.rs`).

### Fan Triangulation (`0x200492a0`)

`QueueIndexedEffectorTriangleFan` triangulates 4-vertex billboard quads as two
triangles `[0, 1, 2, 0, 2, 3]`. Switching `draw_smoke_billboard` from
`GL_QUADS` to `GL_TRIANGLES` in `[0, 1, 2, 0, 2, 3]` order eliminated the
Legacy-only 1-LSB triangulation diffs on `Projectiles01` (`3/5 → 0/0`),
`Projectiles02` (Legacy `2/5` extra pixels eliminated), and `Projectiles05`
(`0/5 → 0/0`).

### Unstable Sort Order (`0x2004c860`) & Win32 Capture Offsets

`g_aRender_key_queue` is sorted with an unstable iterative quicksort + selection
sort (`0x2004c860`), which permutes equal-key smoke puffs relative to insertion
order (fixing `Players18` `0/2616 → 0/0` and `Players20` `0/3987 → 0/0` when
replayed in exact sorted order).

Exact offsets verified on `Bin/RendOGL.dll` and `Bin/ShineEng.dll` for the
opt-in EffectLab capture bridge:

- `OGLRenderer` vtable `+0xa0` (`ResetAndFlush` `0x2004b640`): slot at
  `renderer + 0x95170`.
- `fan_count`: `renderer + 0x2fa6b8` (cap `0x800`).
- `fans_base`: `renderer + 0x2146b8`, stride `0x1cc`.
- `queue_count`: `renderer + 0x440770` (cap `0x10000`).
- `queue`: `renderer + 0x3c0770` (`[u32; 2]` entries where `[1]` is the fan
  pointer).
- `ppRender_sprites`: `engine + 0x1e7dc0`, `nNum_sprites`: `engine + 0x1e7dc4`
  (cap `0x180`).
- Smoke record fields: `flags` (`rs + 0x00`: `0x212` = `media 1`, `0x242` =
  `media 0x22`), `angle_deg` (`rs + 0x04`), `radius` (`rs + 0x08`), `pos`
  (`rs + 0x0c`), `rgba` (`rs + 0x24`), `active_handle` (`rs + 0x2c`, `i16`),
  `sprite_kind` (`rs + 0x30`, `0` = billboard), owning base `rs - 0xac`
  (`variant_count` at `base + 0x18` = `8`, `handles[8]` at `base + 0x1c`).
- Trace line format in `lab-state.txt`:
  `smoke {frame} {kind} {variant} {x} {y} {z} {radius} {angle_deg} {r} {g} {b} {a}`
  (where `kind` is `0` for `media 1` and `1` for `media 0x22`).

### Stencil `GL_DECR` Interaction (`0x200762a0`)

`BuildAndRenderStencilShadowVolume` (`0x200762a0`) leaves `GL_STENCIL_TEST`
(`GL_ALWAYS, 1, 0xff`, `GL_KEEP, GL_KEEP, GL_DECR`) active until
`DrawStencilShadowFullscreenOverlay` (`0x20076670`). Translucent smoke puffs
drawn in that window decrement stencil pixels just like opaque bone meshes
(`Players15` enhanced `50/122 → 0/0`).

---

## 4. Rust Implementation Cross-Reference

| Subsystem | Original VA | Rust File & Symbol |
|---|---|---|
| Media `1` & `0x22` variant texture loading | `0x1000b770` | `src/frontend/map_view/loader.rs` (`smoke_grey_sp_textures`, `smoke_debris_sp_textures`), `src/frontend/map_view/mod.rs` |
| Smoke puff types & replay record | `0x10014010` | `src/frontend/map_view/types/effects.rs` (`SmokePuffKind`, `SmokeTrailPuff`, `ReplaySmokeSprite`) |
| Random base angle, `inv_duration`, spawn, unified live + demo casing & debris trails, bounce marks | `0x10007bb0`, `0x10007ce0`, `0x10007f60`, `0x100163d0`, `0x10016810`, `0x100172b0`, `0x10017480`, `0x100176b0`, `0x100178f0` | `src/frontend/map_view/sim_effects.rs` (`timed_media_random_angle_deg`, `smoke_inv_duration`, `spawn_smoke_puff`, `spawn_water_bubbles_along_segment`, `spawn_shell_casing`, `step_shell_casings`, `spawn_explosion_debris`, `spawn_breakable_debris`, `step_debris_fragments`) |
| Variant index, two-step `ftol` alpha fade, 90 Hz growth cap | `0x10014010`, `g_cvar_maxFPS` | `src/frontend/map_view/render/effects.rs` (`select_smoke_variant`, `smoke_puff_rgba`, `step_smoke_puff_radius`) |
| Settled grenade smoke cutoff & underwater bubble spacing (`trailRadius * 0.25`) | `0x10007ce0` | `src/frontend/match_sim/projectiles.rs`, `src/frontend/sdl3_window/player_loop/presentation.rs` |
| Billboard basis & asymmetric x87 corners | `0x20046ca0`, `0x20001a80` | `src/frontend/map_view/render/math.rs` (`billboard_corner`), `src/frontend/map_view/render/effects.rs` (`render_smoke_puffs`) |
| Sort split around `SORT_ADDITIVE = 9` & projectile split | `weapon_actions.ses:501` | `src/frontend/map_view/render/effects.rs` (`render_projectile_models`, `step_particle_sprays`, `render_particle_sprays_range`), `src/frontend/map_view/render.rs` |
| Win32 `ResetAndFlush` vtable `+0xa0` hook | `0x2004b640`, `0x2004c860` | `src/win32_bridge/demo_capture.rs` (`reset_and_flush_hook`) |
| Sorted 3D fan capture & `smoke` trace writer | `0x200492a0`, `0x10014010` | `src/win32_bridge/lab_scenario.rs` (`capture_sorted_3d_fans`, `log_smoke_sprites`) |
| `smoke` trace parser & Native replay | `0x10014010` | `src/frontend/sdl3_window/lab_scenario.rs` (`parse_trace_text`, `replay_smoke`) |
