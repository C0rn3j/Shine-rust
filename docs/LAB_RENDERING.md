# EffectLab rendering: OG vs ShineNative

Fresh full-suite re-run against the current 871 KB spine/z-fighting-fixed
`EffectLab.slv` (**304 generated bays**: 299 non-missing + 5 in the `Missing`
room; release binaries built from current `src/`):

- **Standard sweep (`target/lab-final-order/std` against `target/lab-full-std`):**
  **291 of 299 matched exactly** (`0/0 · 0/0 · 0`), **8 bays differed**, and
  **Legacy == Modern on every single bay** (0 backend divergences).
  Console masking used the verified `Materials44` timeout hash (`b6d52e8b...`);
  `Animation11–13` had bright animation pixels inside the console bounding box
  with 0 missing console glyphs (`timeout-subset`, all `0/0 · 0/0 · 0`).
  Only `Animation01–08` differ due to original `Morph` `NoDeformEdges`
  undefined behavior. `Animation08` (`7/12`, `max=1`) sees the adjacent
  `Animation07` edge. All 10 `Projectiles`, 23 `Players` and 8 `Particles`
  bays match `0/0 · 0/0 · 0`.
- **Enhanced stencil-shadow sweep (`target/lab-final-order/enh` replaying
  `target/lab-full-enh`, 56 model bays + `Materials44` control = 57 bays):**
  **57 of 57 matched exactly** (**56 of 56 model bays** + `Materials44`
  control: `Players01–23`: 23/23, `Ammo01–07`: 7/7, `Items01–10`: 10/10,
  `Weapons01–09`: 9/9, `Mirrors09–11`: 3/3, `Projectiles01–02, 05–06`: 4/4), and
  **Legacy == Modern on every single bay** (0 backend divergences).
- **Auxiliary checks:**
  - `check_cutouts.py` (`Materials10–48`, 39 T12 grates): **PASS** (all 39
    crops matched OG on both frames and backends).
  - `check_visibility.py` (default, `--floors`, `--liquids`, `--liquid-fog`,
    `--submerged`, `--particles`): **PASS** across all six modes on both
    Legacy and Modern.
  - `sky-panels` (`target/lab-redo-sky-panels`, `Atmosphere01–02`): **PASS**
    direct check (`0.000` MAE on both frames and backends).
  - Native gallery tour (`target/lab-redo-gallery`, `--native-only`):
    **PASS** (`759` views, `36` animated samples changed on both Legacy and
    Modern).

### Summary of rendering issues found (6-row hub layout)

1. **Row 3 sky/corridor occlusion, `FogOnly` & spray `Nomipmaps` reuse
   (`Atmosphere01–03` — resolved):** Main-pass static world PVS culling
   (`is_world_leaf_surface` + `visible_world_surfaces`) cleared `Atmosphere01`
   and `Atmosphere02`, splitting `render_fog_only_volumes` (`Sort = 12`) to run
   after `render_dynamic_lights` cleared `Atmosphere03` (`0/0`), and checking
   `!tex.cache.contains_key(&lower)` in `load_spray` (`impact_anims.rs`,
   matching `RendOGL` `0x2007ee90` first-loader-wins texture cache) cleared
   `Atmosphere02` on the current `.slv` (`308/0 → 0/0 · 0/0`). See
   [PORTALS-AND-PVS-RE.md](PORTALS-AND-PVS-RE.md) and
   [WATER-AND-PARTICLES-RE.md](WATER-AND-PARTICLES-RE.md).
2. **Row 2 `ScrollN02` lava fallback (`Animation14–16` — resolved):**
   Linking non-procedural `liquids/lava01` consumers to the shared
   `water::lava01` handle with `lava_source_updated` replaced the solid
   `(255, 168, 12)` fallback, and deferring `water::lava01` binds in
   `bind_deferred_water` until after `Sort = 6` `shared_lava_source` surfaces
   draw in `render_translucent_surfaces` (while keeping non-`lava01` water binds
   before `water_order`'s reflected `rebind_source`) cleared
   `Animation14–16` to **`0/0 · 0/0`**. See
   [WATER-AND-PARTICLES-RE.md](WATER-AND-PARTICLES-RE.md).
3. **Row 4 shared spark/heat procedural order (`Sparks01–14`, `Floors01–04`,
   `Heat01–11`, `Displays01–06`, `LiquidFog01–08`, `Submerged01–03` —
   resolved):** Unifying `procedure_planes`, per-face culling, and
   `queue_faces` rank sorting with non-adjacent spark heat-field ownership in
   `src/frontend/map_view/render/procedures.rs` (`8c48f04d`) cleared all
   `Sparks01–14`, `Floors01–04`, `Heat01–11`, `Displays01–06`,
   `LiquidFog01–08`, and `Submerged01–03` bays to **`0/0 · 0/0`**.
4. **Row 3 shared water procedural order (`Liquids01–07`, `Pools01–07`,
   `Water01–05`, `Submerged01–03` — all resolved to `0/0 · 0/0 · 0`):**
   - `Liquids07` (`CapsulaWaterGreen01`, `117013/116902 → 0/0 · 0/0`):
     `bind_water_procedures_filtered` preserves distinct `(rank, texture_id)`
     binds while skipping consecutive duplicates via per-group `last_tex_id`,
     keeping the rank-117 rebind/rewarp shared with `Water02Green06` (rank 110).
   - `Liquids01`, `Pools07`, `Water01–05` (`0/0 · 0/0 · 0` in
     `target/lab-water-std`): fixed numeric `Sort = N` parsing to add
     `SORT_BANNER` (`6`, `RendOGL` `0x2003ab10`) in
     `src/renderer/formats/effector/ui.rs`; ran non-`lava01` water binds
     immediately in `bind_visible_procedures` so opaque `PoolN01` and mirror
     passes see the current frame's textures (deferring only `water::lava01`);
     moved `step_particle_sprays` before `render_translucent_surfaces`; and
     completed `water_order.rs` (skip `Sky`, `Additive`/`AdditiveAlpha` = `9`,
     `player_spawn` using `!spray.particles.is_empty()` ahead of snapshot
     pickups per visible bone and PVS/frustum-culled `client_effect` sprays
     with `Beam` double-origin AABB per `0x2002d4a0` + `0x2002caa0`, plus
     enabled non-sky `self.poly_blends` using `PolyBlendSpec::sort_order`, PVS
     check, and 100-unit sphere frustum cull for `is_anim` per `0x20030540`).
     The `poly_blends` sort-queue entry cleared `Pools06–07` and `Water02–05`
     on the current `.slv` (`0/0 · 0/0 · 0`). See
     [WATER-AND-PARTICLES-RE.md](WATER-AND-PARTICLES-RE.md) and
     [RENDER-PIPELINE-AND-SORT-QUEUE-RE.md](RENDER-PIPELINE-AND-SORT-QUEUE-RE.md).
5. **Row 2 `Displays07` (`Mcrystal` — resolved to `0/0 · 0/0 · 0`):**
   `advance_live_procedures` pre-binds static `portal_camera` surfaces
   (`Mirrors01` `PortalN01` targeting `target_portal "glass"` at
   `(4224, 692, 96)`), using an unresolved `(0, 0, 0)` target for
   `time_sec < 1.125` per `ShineEng` `SpawnMiscPortalEntity` (`0x1011e500`) /
   `ResolveTargetPortalDestination` (`0x1011e430`). Persisting
   `WaterProcedure::last_tex_id` via `bind_live_for_texture` /
   `rebind_source_for_texture` (`RendOGL` `0x200032f0` + `0x200034a0`) prevents
   spurious cross-pass re-stepping/rewarping of shared `Water::Pattern01`
   (`T50/WYell01`) at the same material timestamp. See
   [PORTALS-AND-PVS-RE.md](PORTALS-AND-PVS-RE.md).
6. **Row 2 `Morph` edge/phase deltas (`Animation01–07`, `2720–22057 px`,
   plus `Animation08` `7/12` `max=1` — OG UB):** `MorphN01, 03–07` set
   `NoDeformEdges` (`EF_NO_DEFORM_EDGES = 0x8000`); OG leaves
   `g_pBatch_vertex_buffer_base[i][3]` uninitialized in `0x200314f0`, reading
   stale bucket headers from `EffectorDrawCb_20072930` (`0x20072930`) in
   `DeformVerticesAlongNormalsWave` (`0x200432f0`). `MorphN02` (no
   `NoDeformEdges`) matches `0/0` in crop. `ShineNative` does not imitate this
   UB; see [OPENGL-STRUCT-RE.md](OPENGL-STRUCT-RE.md).
7. **Central spine vertical edge sliver & viewmodel stencil overlay
   (`Materials26`, `Weapons05`, `Weapons06` — resolved in both standard and
   enhanced modes):** Trimming the overlapping inter-row corridor walls flush
   cleared `Materials26` (`192/0 -> 0/0`), `Weapons05` (`821/860 -> 0/0`), and
   `Weapons06` (`861/860 -> 0/0`) in standard mode
   (`target/lab-shadow-spine-std`). In enhanced mode, matching RendOGL's
   viewmodel `glDepthRange(0.0, 0.3)` (restored to `[0.0, 1.0]` before
   `finish_stencil_shadows` only when post-viewmodel world effectors such as
   `Sort >= 9` sprays or visible poly-blends draw), keeping `GL_DEPTH_TEST`
   enabled / `glDepthMask(1)` at eye-space `z = -10.0` in
   `DrawStencilShadowFullscreenOverlay` (`0x20076670`), and enabling stencil
   `GL_DECR` around `Sort >= 9` sprays (`fe7b7029`) cleared `Weapons05`
   (`49/1 -> 0/0 · 0/0 · 0`) and `Weapons06` (`87/8 -> 0/0 · 0/0 · 0`) in
   `target/lab-shadow-spine-enh`. See
   [SMD-ANIMATION-AND-MARKS-RE.md](SMD-ANIMATION-AND-MARKS-RE.md).
8. **Standard blob shadow + projectile dlight (`Players18`, `Players20` —
   resolved):** Moving `render_shadow_and_wake_marks` ahead of
   `render_projectile_models`, `render_particle_sprays_range`, and
   `render_smoke_puffs` cleared `Players18` (`0/930 -> 0/0 · 0/0`) and
   `Players20` frame 23 (`1/980 -> 1/0 · 1/0`); computing `SurfaceMark` UVs
   and `mark_axes_from_rotation` in `f64` (`ClientProjectSurfaceMark`
   `0x1000ad30`) cleared the final pixel at `(248, 385)` (`Players20` std
   `0/0 · 0/0`, all 23/23 `Players` exact in both standard and enhanced).
9. **Enhanced mirror darkening & reflected spawn particles (`Mirrors09–11` —
   resolved):** Clearing the stencil buffer after
   `render_portal_surfaces_recursive` when `opts.enhanced_shadows` is set
   cleared `Mirrors09` (`59535 -> 0/0`), `Mirrors10` (`25942 -> 1/0`), and
   `Mirrors11` (`25943 -> 1/0`). Stepping `particle_sprays` before the portal
   pass and rendering them inside `render_portal_surfaces_recursive` (negating
   the billboard `up` axis when `flip_front_face` / `VIEW_FLAG_MIRROR` per
   `RenderParticleSpray` `0x2002dd70`) cleared the reflected green
   `partSpawn01` pixels in `Mirrors10` (`0/0 · 0/0`) and `Mirrors11`
   (`0/0 · 0/0`).
10. **Enhanced projectile stencil shadows (`Projectiles01–02, 05, 06` —
    resolved):** Adding `stencil_batch` to `render_projectile_models` and
    `DebrisKind::Explosion`, plus emitting `spawn_spray` for all scenarios
    (including non-explode `rocket_fly` / `grenade_fly`) in
    `effectlab/compare.py` while keeping `blood_flow` RNG seed attachment on
    line 0 of `lab-state.txt`, cleared `Projectiles01` (`75/0 -> 0/0 · 0/0`),
    `Projectiles06` (`60/0 -> 0/0 · 0/0`) and the stencil differences in
    `Projectiles02` and `Projectiles05`. The grenade trajectory and burn
    decal rotation also affect the final pixels in these two bays.
11. **Unified `SpawnParticleFromPool`, `HBWave`, and `SurfaceMark` x87 math
    (`Particles07`, `Projectiles07`, `Projectiles05`, `Projectiles09`):**
    - Unifying `particles.rs::spawn_one` with `RendOGL` `0x2002d4a0` x87 `f64`
      radians/trig, `signed_wide` sizes, and direct `/ life_f` cleared
      **`Particles07` (`SnowN01`) `0/1 → 0/0 · 0/0`**.
    - Keeping `HBWave`'s `rot_angle` in degrees (`axis_sin_cos` in `f64`),
      packing `HBWave`/`ShadowMark`/smoke/`PulserRibbon` byte colors with
      `* (1.0 / 255.0)`, and evaluating `mark_axes_from_rotation` /
      `SurfaceMark` UVs in `f64` (`0x1000ad30`) cleared **`Projectiles07`
      (`BlasterExplode`) `0/1 → 0/0 · 0/0`**, **`Players20` std
      `1/0 → 0/0 · 0/0`**, **`Projectiles05` std `2/0 → 1/0`**, and
      **`Projectiles09` std `3/0 → 2/0`**.
    - `Projectiles09` matches both frames exactly with degree-based mark
      rotation (`RotatePointAroundAxisDegrees`, `0x10148c20`) and the side
      vector rounding from `ClientDrawViewFacingSpriteSegment` (`0x10013c40`).
      X stays wide while Y and Z are stored as floats before and after
      normalization. The length calculation multiplies wide Z by stored Z.
    - `Projectiles05` matches both shadow modes. Removing smoke left both
      differences unchanged. The enhanced burn mark requires degree-based
      rotation; standard also needs `mark_clip_planes` to keep length and
      reciprocal wide through normalization (`0x10128f9c..0x10128fc9`).
12. **Opaque depth ties (`Physics02`, `Sprays02`):** At `(48, 357)` the
    pedestal and floor have equal 24-bit depth on `live20`. Sorting by
    effector registration rank and full-view queue position preserves
    `GL_LEQUAL` and matches the original in both bays. See
    [opaque depth ties](RENDER-PIPELINE-AND-SORT-QUEUE-RE.md#3-opaque-depth-ties).

Prior milestone baseline notes (before `82931853` row reorganization):
**254 of 254 previously verified standard bays matched across both saved
frames** (at `90937a8e`), and all 54 new non-missing bays from the 6-row hub
refresh matched before the `3796d5c7`/`82931853` reorganization.

### Current 6-row hub layout (`6956ebc1` + `Players15–23`, balanced for `±6000` X)

Default hub spawn is in the central spine lobby of Row 1 (`0 64 32`, facing
north). Each row uses a distinct wall texture (`ROW_WALLS`) while the central
spine, west/east perimeter corridors (`X = -5192..-5016` and `X = +5016..+5192`),
and shorter-row extensions use `Tech_1/T1_128_0` (`CORRIDOR_WALL`). Double-sided
hanging ceiling waypoint signs (`labid/w*`) mark every row at the west, center,
and east corridors and guide players left/right at each end-corridor threshold.

- **Row 1 (`T05/FLOR03G0`):** Materials (53)
- **Row 2 (`T01/CONC07C0`):** Flags (15), Animation (23), Displays (7), Mirrors (11)
- **Row 3 (`Conc_1/C1_128_1`):** Liquids (7), Pools (7), Water (5, incl. `swim`), Submerged (3), LiquidFog (8), Atmosphere (18)
- **Row 4 (`CASPER/STWALL_1`):** Fire (17), Sparks (14), Floors (4), Heat (11), Acid (3), Lighting (3)
- **Row 5 (`Tech_2/T2_1A1`):** Interactive (9), Physics (3), Gameplay (3), Weapons (9), Ammo (7), Items (10)
- **Row 6 (`PROBE/METWALL_001`):** Particles (8), Blood (5), Sprays (3), Projectiles (10), Players (23), Missing (5)

The frozen `target/verify186_{0..3}` sweep at `90937a8e` returned zero differing
RGB pixels in all 1,016 full-frame comparisons (254 bays × two frames ×
two backends). All 254 exhibit crops also matched. `target/verify186.log`
combines four runs that each verified the same Native SHA-256 before and after:
`d04537c71afac2f7ce71e8999fa29570b3d61f830e32e74c884a38d108c25e35`.
Each bay's `captures/report.json` identifies the original reference used.
The same binary passed all 30 GL parity shots, all six enhanced player
replays and Gameplay01–02 (`target/s186`), and the three SonicExplode
references `fresh147`, `og158` and `fresh184` (`target/p186`, `p186b`, `p186c`).

`target/p157b`, `target/fresh157` and `target/fresh157b` matched SonicExplode
on both backends with the verified `rem81` console mask. Replay uses the
captured camera axes, weapon speed and stride, the original fan order and
the preceding spray buffer. Recapture older traces for the movement fields.
At the alternate `fresh147` clock, `target/p184` now matches both frames.
The one green level at (352,386) on frame 23 came from the inherited spray
alpha: GL expands packed bytes by multiplying by the rounded reciprocal
of 255. Division rounded differently. The `og158` replay (`target/p184b`)
and clean original capture (`target/fresh184`) also matched both backends.
`fresh157` matched Fire13 and Fire15 after
retaining unseen animated lightmap placements at their last visible tick.

`target/p135` matched Gameplay02–03 and Projectiles01, 05–07 against
`rem81`; `target/p135b` repeated the four projectiles against `p121`.
The shotgun and rocket retain their bind rotations. Explosion replay uses
the client event and emitter draw counts to synchronize debris and sparks.
The earlier frozen `verify116` run matched 240/247 checked bays against
its reference set. Materials34, Water02, Fire13, Fire15 and Atmosphere02
differed; LiquidFog05 and Players05 failed console validation.

The original target directory was removed during investigation. Results
before `spray64` are historical; their saved captures need regenerating.

`target/verify55/results.txt` verified the 236 bays checked before Players02
on one binary (`830449d4869805342ddfe9bf1f7a86553cbf484409496f513239fd395a5d9095`).

`target/q40` and `target/qfresh40` match all three Submerged views,
Water01 and Water04. Applying weapon fog per group after chrome keeps
the bone transform and culling identical through the GL_EQUAL pass.

`target/queue39` passed all 233 checked bays with one unchanged release
binary. `target/qfresh38` also matched Water01, Water04, Pools04–06,
Liquids05 and Liquids07 on both frames and backends. `target/q32` captured
the main and reflected queues: Water01 bound four layers in each view,
including two sources of Pacific02, while Water04 bound three. The remaining
errors came from neighboring materials changing equal-key face order.
`20012600` groups BSP faces by first use of each effector name and registers
lightmap variants in reverse face order. Native treats TessSize as an early
registration hint (`20010d30`) and separates explicit Sort = Water from
alpha surfaces using a water procedure. Dynamic entity ordering is still
approximate. The earlier portal30 sweep mixed diagnostic builds; use queue39.

`target/q30` and `target/qfresh30` match Water02, Water03, Pools07 and
Physics03 on both frames and backends. `BeginViewDepthAndClear` (200563b0)
uses [0, 0.5] for the main view with portals. Native estimates portal
presence from visible static surfaces; moving portals and separate depth
intervals for each reflection remain unverified. Mirrors01–08 passed q30.

`target/q27` recorded a 24-bit depth buffer and projection entries
`[10] = -1.0004884`, `[14] = -4.000977` for Pools07, Water02 and Water03.
These correspond to near 2 and far 8192. With near 2 in live replay,
`target/q28` and `target/qfresh28` match Pools07, Water02 and Physics03
on both backends. Water03 still differed by two pixels on frame 23 before q30.
`target/near28b` passed all 223 previously checked bays on both backends.

`target/q24` orders overlapping liquid materials together and rebinds
shared sources after a reflected view. Liquids02, Liquids03 and Liquids06
now pass the saved comparisons. `target/qfresh24` confirms Liquids03,
Liquids06 and Physics03; fresh Liquids02 and Pools07 each differ by one
pixel on frame 23. Water02 and Water03 share the Pools07 residual at
(44,450) on saved frame 23. Water04 improved on frame 20 but worsened on
frame 23. Reflected source visibility is still approximated from the main
view, and Water01 remains open.

`target/q19` and fresh `target/qfresh18` match Physics03–04, Pools01–03,
Liquids01 and Liquids04 on both backends. Pools07 matches frame 20 and has
one differing pixel on frame 23 in both runs (44,450, red 15 vs 19 in q19).
Water01 still differs over most of the pool; the original binds its sources
again in a second view. Water01 and individual frames of Pools04 and Pools06
have higher counts than `target/order10`. The 213 previously checked views
passed `target/uvsweep7` before the queue change.

All seven Displays and all three Acid views match in `target/display7`.
Generate environment and turbulence coordinates from deformed positions
on every layer, and pack Pattern01 fixed colors to bytes before modulation.
Fresh `target/displayfresh7` confirms Displays01–07, Acid01–02 and Materials44
on both frames and backends. `target/sharedfresh4` confirms Acid03.

`target/sharedsweep` replayed 245 bays (excluding Players and Mirrors09–11).
`target/sharedwater4` updates the procedural views with shared water and spark
randomness. All Floors and Heat views, Acid03 and Displays04 now match. The
lava simulation planes matched across 24 captures after deinterleaving rows.
On a skipped step the original warps the previous indexed output again
(`200058b0`); stretch uses a 1024-entry table (`20041e30`). Source order
remains approximate. Pools07 initially worsened to 112544/112047 on both backends.
Fresh `target/sharedfresh4` matches Materials44, Flags11, Floors02, Heat08–10,
Displays04 and Acid03 with the corresponding verified console masks.
Fresh Heat11 differs by 25 pixels on frame 20 and matches frame 23.

`target/proc2` recorded one update per visible named spark procedure,
including effects with multiple palettes. The shared heat field and an
approximation of that bind order match Heat01–07, Floors04 and all 14 Sparks
in `target/livefire13`. In that run Floors01, Floors03 and Heat08 matched only in the
exhibit crop; adjacent lava remains visible. Palette ownership when a
different source becomes visible mid-session still needs validation.

`target/procb1` records the deterministic renderer's procedure table and
bind sequence. The table starts after 512 CRT draws; the desktop Fire3
effect advances it by 584 words. Sparks01 binds HellFire04 through 01 in
descending order twice before frame zero. Live replay uses BSP leaf bounds
and reverse script order as an approximation of renderer submission order.
Special fire paths still have separate streams. In `target/livefire5`
Sparks02 and Sparks03 match both saved frames; Sparks01 differs by 39/0.
Fresh `target/livefirefresh2` had different Materials44 console glyphs;
with the saved glyph mask Sparks02 scored 23/0, so fresh parity is unconfirmed.
The final filter row wraps horizontally (`20590ad8`), and Sprinkler uses
the byte sine table with bias 128. `target/livefire7` now matches Sparks01–03
and Sparks13–14 on both saved frames and backends. Initializing the heat
field with source indices (`2000ae30`) cleared Sparks04–12 and Heat02.
`target/livefire8` contains all 14 Sparks comparison sheets and
`target/livefire9` covers Heat, Floors, Acid, Displays, Flags11 and Physics02.

The combined replay in `target/combined-526e` covers all 254 numeric rows.
It uses the original gallery for static views, per-emitter RNG captures for
Particles, Sprays, Blood and Interactive01, and separate player and projectile
traces. The player runs include the clipped shadow change below. All 15 flags,
Materials44 and the previously checked bays still match. The SonicExplode
camera moves after spawn, so the report checks its initial pose before
allowing knockback on the sampled frames.

Physics02 matches saved and fresh captures. Live replay includes two startup
water updates and truncates the fourth component of `RgbGen Fixed` to a byte.
In Physics03 the original Pacific02 simulation and frame 20 RGBA texture
matched byte for byte.
The original sorts the entire scene by render key (`2004c860`); equal-key
water faces changed order on frame 23 when the trailing sprite disappeared.
Native now traverses child zero first, deduplicates BSP faces, and includes
fog boundaries, the spawn spray and visible weapon bones in the sort.
The culling planes use integer half-angles (`20048dd0`) and the weapon
uses authored bone bounds (`20015150`, `200161f0`, `20018e30`).
Physics03 has 40 world entries, followed by a spray and 30 weapon groups
on frame 20 or 31 weapon groups alone on frame 23. Native reproduces those
counts. Relative material keys, spray lifetime and other dynamic entities
are still approximate; only water draws consume the sorted ranks.
`target/qpool8/*/captures/lab-state.txt` records the queues before and after
the original sort and the resulting binds. Replaying all 284 queues over
400 characters through `sort_render_key_pairs` reproduced every pointer
sequence. In Pools07 the five `80004500` faces change from local submission
indices 2,1,0,3,4 on frame 20 to 3,2,1,0,4 on frame 23. The original binds
Bred01 before W02green03 on Pacific02. Reverse material registration within
each procedure (including cache hits) improves Pools04–07 in `target/order10`;
Pools07 scored 50447/24940 there before integrating the sorter.
Water04, Liquids01, Liquids05, Liquids07, Pools03 and Submerged03 have higher combined
counts than the previous checklist. Shared procedures bound to multiple
sources also advance differently from the single-source swim fixture.

`python3 effectlab/refresh_counts.py target/wgroup docs/LAB_RENDERING.md`
refreshes numeric rows from a suite containing Materials44. Review the
diff and recount headline totals separately.

All 18 Atmosphere and eight LiquidFog views match both saved frames on
Legacy and Modern. Fresh Atmosphere01–04 and LiquidFog01 also matched.
The same replay kept all 15 flags exact. All three Submerged exhibit crops
now match; the full views still differ.

The original medium preset uploads 256×128 sky faces directly at 128×128.
The horizontal interpolation retains six fractional bits for the vertical
pass. The sky uses world-space vertices, a 252/255 border tint and 13
triangle fans per smooth cloud layer. The base cloud uses mipmaps and the
stars blend additively. The captures precede NightBlueLi's first flash.
Fog uses forward depth, clips at the volume plane and samples the original
texture border. The last sky selected in the gallery also matters for the
left edge of Atmosphere03.

Automatic `func_plat` brushes start at the bottom of their travel. The
trigger is built at the authored top position before the brush moves.
This cleared Interactive02 and Interactive03 on saved and fresh captures
and removed 70,082 differing pixels per backend across Interactive02–04.
The other 230 bays were unchanged.

Mirrors02 matches both saved and fresh captures. Computing portal camera
angles in double precision before storing the basis cleared three pixels on
frame 20 and two on frame 23 on each backend. All five were on the sign
visible through PortalN01. The other 232 bays were unchanged.

Modern modulates the primary color by the lightmap before sampling the
diffuse texture. This cleared Materials19's last pixel at `(585, 356)`
on frame 20. Both frames also matched on a fresh capture. Compared with
`6a763b81`, Atmosphere14 improved by one pixel and no frame regressed.

All 17 Fire bays match. The Tesla pass recognizes TeslaN01's extra lighting
metadata and draws the electric layers and optional grid once. Fire11–17
matched saved and fresh captures. Compared with `92b4fff9`, the other 226
bays were unchanged.

Animation17–25 match both saved and fresh captures. Fixed alpha truncates
to a byte, horizontal scroll keeps double precision until wrapping, and
alpha overlays blend after a leading lightmap modulates the diffuse base.
Compared with `963318fd`, these nine bays and Mirrors09–11 improved with
no sampled regressions. The three mirrors still lack the reflected player.

Animation16 now matches on saved and fresh captures. In an isolated OG
capture, ScrollN02 samples `liquids/lava01`. Adding Floors02 (LavaRed01)
makes ScrollN02 draw just its tint, RGB (255, 168, 12). Both renderers
match the panel in both configurations. Compared with `d96d24b4`,
Animation16–18 improved and all other sampled frames were unchanged.

Scripted walls now use an explicit lightmap layer only when its color
survives the diffuse pass. ScrollN01 replaces the lightmap color but keeps
depth writes; HotMetalN01 has no lightmap layer. Materials02–05, Animation15
and Fire10 now match. Compared with `8757f7e5`, 13 bays improved and no
sampled frame regressed.

Truncating fixed RGB values to bytes before texture modulation cleared
Animation07–09, Fire02–04 and Fire07–09 on saved and fresh captures.
Compared with `832b9949`, 45 bays improved overall and 188 tied. Liquids01
was the only frame-level regression: frame 23 gained 34 differing pixels
on Legacy and 19 on Modern, while frame 20 improved on both.

Using the material clock for layer animation, sampling turbulence from the
shared sine table and correcting Tesla layer order improved 52 bays compared
with `4cccf668`. Across both frames and backends, Physics03 gained 1,764
differing pixels, Physics02 gained 24 and Liquids01 gained eight.

Wall texture sequences use the recorded material clock and divide in double
precision before selecting a frame. Animation01, Animation03, Animation12–14,
Fire05 and Fire06 match on both saved and fresh captures. Compared with
`8aeab2fd`, 19 bays improved and no sampled frame regressed.

All 15 flag bays, Materials52–54 and Animation05–06 match. When expanding
rectangular textures to squares, the original image library truncates the
interpolation weight to 14 fractional bits before mixing the channels.

The glove uses the affine inverse from RendOGL's `0x20002230` and rounds
joint and seam transforms once per output coordinate. Keeping the averaged
seam Z coordinate in higher precision through the inverse transform cleared
the remaining glove differences in 31 more bays.

Modern now clamps lightmap coordinates before a projected texture lookup.
This cleared the last pixel in Materials08, 12, 17, 23, 24 and Physics01,
including the background at `(188, 9)` between console glyphs.

Keeping the lightmap normalization scale in double precision cleared the
frame 20 differences in Lighting02 and Lighting03. Both also matched on a
fresh capture.

Flags15 matches both saved frames and a fresh capture. The GE128 cutout
threshold now falls halfway between byte values 127 and 128, and wave
displacement stays in double precision until each coordinate is stored.

### Single-frame matches

- [x] Particles06: both frames matched in the fresh `target/rem81` capture.

Legacy now submits opaque color inside `glBegin` and modulates the lightmap
before the diffuse texture. This cleared Materials45, Animation02, Particles03
and Interactive04 while keeping Materials19 exact. Lighting01 also needed
the corona's top edge to sample `v=0`. All five matched fresh and saved
captures. Legacy now agrees with Modern on the diff counts for Liquids02–04
and Displays07, increasing the error on those still-open bays.

## Reading the checklist

Each row is one bay in [generator order](../effectlab/generate.py). Repeated
materials have separate rows because the geometry or viewing conditions differ.
Check a bay only when **both Native backends match OG pixel for pixel on both
frames**, excluding the OG console glyphs. A pixel counts once if any RGB
channel differs, even by one level. Alpha is ignored.

**Legacy 20/23 · Modern 20/23 · worst exhibit crop** gives the changed pixel
counts for live frames 20 and 23, then the largest crop count across those
four comparisons. A final `0` means the sampled region matched every time.
The full view also includes the pistol, adjacent exhibits and signs. A mismatch
there alone can keep a bay open. The crop helps locate differences; it cannot
prove that a moving or invisible effect ran.

Crop coordinates are `(left, top, right, bottom)` from the upper left, with
right and bottom excluded:

* Floors, Heat, Acid: `(176, 350, 360, 464)` on the floor.
* Water, Liquids, Pools: `(180, 269, 380, 286)` across the liquid surface.
* Other rooms: `(200, 52, 440, 290)` in the center of the bay.

## Capture and reproduction

OG references from revision `47ddd70b` at 640×480, gamma 1, medium preset, software GL
(Mesa llvmpipe). The staged Windows launcher ran the selected `Bin/ShineEng.dll`
and `Bin/RendOGL.dll` under Wine with a 50 ms step and deterministic RNG.
[compare.py](../effectlab/compare.py) replayed the OG camera, projection,
renderer clocks and weapon trace from frame 0 on Linux Native. Each run moved
the DM start to the bay. Atmosphere01 and 02 used separate single-sky maps.
The installed packs lack `T99/SKY03_UP` and `T99/SKY01_UP`; these views
cover the horizon. Two spawn frames do not cover the delayed lightning,
rear views, interactions or full animation cycles.

Follow the [EffectLab setup](../effectlab/README.md#map-comparisons), build
`ShineNative` and the i686 Windows `Shine` launcher in release mode, then run
from `shine-rust/` with a fresh output directory:

```sh
python3 effectlab/suite.py target/lab-check Materials01 Materials08 Materials09 Materials17 Materials19 Materials44 Mirrors02 Mirrors05 Physics01 Lighting02 Lighting03 Flags15 Gameplay01 Interactive02 Interactive03 Blood03 Blood04
python3 effectlab/check_full_frame.py target/lab-check Materials01 Materials08 Materials09 Materials17 Materials19 Materials44 Mirrors02 Mirrors05 Physics01 Lighting02 Lighting03 Flags15 Gameplay01 Interactive02 Interactive03 Blood03 Blood04
```

**Timing matters.** The checklist compares Native with the original saved
camera and clock traces. A fresh OG run reproduced the Materials01 match.
For Materials44, live20 scene time shifted from 2.038208 to 2.038330 seconds
and live23 from 2.1883545 to 2.1884766. Both backends now match both
frames on that alternate trace as well. To compare builds at identical times, keep the first
suite directory and replay it with
`python3 effectlab/suite.py target/lab-replay Materials01 Materials44 --reference target/lab-check`.

Pass every enabled key in `target/effectlab/shots.json` to run the full list.
The suite defaults to a smaller sample. This sweep used separate staged
data copies and serialized OG launches to avoid network port conflicts.
The suite's `report.json` counts include the console.
[check_full_frame.py](../effectlab/check_full_frame.py) defaults to Materials44.
Add `--sheets` to save `compare-live20.png` and `compare-live23.png` under
each backend's capture directory. The top row shows OG and Native; the
bottom row shows the masked 16× absolute RGB difference and binary mask.
For the alternate `Version 7.00 Server` greeting, include Sparks01 alongside
Materials44. Both OG glyph patterns must match pinned hashes because the
white greeting overlaps the Materials44 sign. Mixed-message runs can use
`--console-reference target/livefirefresh3` for greeting bays and
`--console-reference target/livefire8` for timeout bays. Each selected
glyph is still verified against both OG frames before scoring.

`target/livefirefresh3` verifies Materials44 and Sparks01–03 at zero.
`target/livefirefresh8` verifies Sparks02, Sparks04–09, Sparks14 and Heat02
at zero. Materials44, Sparks01, Sparks03 and Sparks10–13 in that run retain
22–26 changed pixels in the frame-20 pistol region. Frame 23 matches throughout.
Pass additional bay IDs after the directory to check those views instead.
Include Materials44 in the capture set: the checker identifies the 1,053 yellow
and 385 white pixels of the three console messages in its OG frame 20 and
verifies their layout before comparing. The mask leaves the pixels between
letters intact. Any other difference, including on the gun, fails the check.

### Static cutout regression

The separate depth-equal lightmap pass fixes one-level RGB differences in
the shaded bottom rows of T12 grates. Matching the Modern vertex shader's
multiply-add order to fixed-function GL on llvmpipe removed the last pistol
pixel difference on Materials44. All 233 bays were replayed against the
saved OG traces after the weapon lighting and glove changes.
Use a fresh directory to check the
39 available panels (`T12/HOLE06Y3` is in `Missing03`):

```sh
python3 effectlab/suite.py target/grates Materials{10..48}
python3 effectlab/check_cutouts.py target/grates
```

This test checks the exhibit crop only. The checklist still uses the full
view with just the console glyphs excluded.

## Materials

- [x] Materials01 `RedCTFFlagN01` — 0/0 · 0/0 · 0
- [x] Materials02 `BlueCTFFlagN01` — 0/0 · 0/0 · 0
- [x] Materials03 `RedBaseN01` — 0/0 · 0/0 · 0
- [x] Materials04 `BlueBaseN01` — 0/0 · 0/0 · 0
- [x] Materials05 `FlowN01` — 0/0 · 0/0 · 0
- [x] Materials06 `FlowN02` — 0/0 · 0/0 · 0
- [x] Materials07 `T00/CLIP` — 0/0 · 0/0 · 0
- [x] Materials08 `T00/PORTAL` — 0/0 · 0/0 · 0
- [x] Materials09 `T00/CLGAUGE` — 0/0 · 0/0 · 0
- [x] Materials10 `T12/HOLE01A2` — 0/0 · 0/0 · 0
- [x] Materials11 `T12/HOLE01A3` — 0/0 · 0/0 · 0
- [x] Materials12 `T12/HOLE01A4` — 0/0 · 0/0 · 0
- [x] Materials13 `T12/HOLE01A5` — 0/0 · 0/0 · 0
- [x] Materials14 `T12/HOLE01A6` — 0/0 · 0/0 · 0
- [x] Materials15 `T12/HOLE01A7` — 0/0 · 0/0 · 0
- [x] Materials16 `T12/HOLE01A8` — 0/0 · 0/0 · 0
- [x] Materials17 `T12/HOLE01A9` — 0/0 · 0/0 · 0
- [x] Materials18 `T12/HOLE01AA` — 0/0 · 0/0 · 0
- [x] Materials19 `T12/HOLE01AB` — 0/0 · 0/0 · 0
- [x] Materials20 `T12/HOLE02N1` — 0/0 · 0/0 · 0
- [x] Materials21 `T12/HOLE02N2` — 0/0 · 0/0 · 0
- [x] Materials22 `T12/HOLE02N3` — 0/0 · 0/0 · 0
- [x] Materials23 `T12/HOLE02N4` — 0/0 · 0/0 · 0
- [x] Materials24 `T12/HOLE02N5` — 0/0 · 0/0 · 0
- [x] Materials25 `T12/HOLE02N6` — 0/0 · 0/0 · 0
- [x] Materials26 `T12/HOLE03Y0` — 0/0 · 0/0 · 0
- [x] Materials27 `T12/HOLE03Y1` — 0/0 · 0/0 · 0
- [x] Materials28 `T12/HOLE03Y2` — 0/0 · 0/0 · 0
- [x] Materials29 `T12/HOLE03Y3` — 0/0 · 0/0 · 0
- [x] Materials30 `T12/HOLE04G0` — 0/0 · 0/0 · 0
- [x] Materials31 `T12/HOLE04G1` — 0/0 · 0/0 · 0
- [x] Materials32 `T12/HOLE04G2` — 0/0 · 0/0 · 0
- [x] Materials33 `T12/HOLE04G3` — 0/0 · 0/0 · 0
- [x] Materials34 `T12/HOLE05Y0` — 0/0 · 0/0 · 0
- [x] Materials35 `T12/HOLE05Y1` — 0/0 · 0/0 · 0
- [x] Materials36 `T12/HOLE05Y2` — 0/0 · 0/0 · 0
- [x] Materials37 `T12/HOLE05Y3` — 0/0 · 0/0 · 0
- [x] Materials38 `T12/HOLE05Y4` — 0/0 · 0/0 · 0
- [x] Materials39 `T12/HOLE05Y5` — 0/0 · 0/0 · 0
- [x] Materials40 `T12/HOLE05Y6` — 0/0 · 0/0 · 0
- [x] Materials41 `T12/HOLE06G0` — 0/0 · 0/0 · 0
- [x] Materials42 `T12/HOLE06G1` — 0/0 · 0/0 · 0
- [x] Materials43 `T12/HOLE06G2` — 0/0 · 0/0 · 0
- [x] Materials44 `T12/HOLE06G4` — 0/0 · 0/0 · 0
- [x] Materials45 `T12/HOLE06G5` — 0/0 · 0/0 · 0
- [x] Materials46 `T12/HOLE06G6` — 0/0 · 0/0 · 0
- [x] Materials47 `T12/HOLE06G7` — 0/0 · 0/0 · 0
- [x] Materials48 `T12/HOLE06G8` — 0/0 · 0/0 · 0
- [x] Materials49 `EnvN01` — 0/0 · 0/0 · 0
- [x] Materials50 `EnvN02` — 0/0 · 0/0 · 0
- [x] Materials51 `EnvN03` — 0/0 · 0/0 · 0
- [x] Materials52 `EnvN04` — 0/0 · 0/0 · 0
- [x] Materials53 `EnvN05` — 0/0 · 0/0 · 0

## Flags

- [x] Flags01 `FlagPink` — 0/0 · 0/0 · 0
- [x] Flags02 `FlagPurple` — 0/0 · 0/0 · 0
- [x] Flags03 `FlagBlue` — 0/0 · 0/0 · 0
- [x] Flags04 `FlagGreen` — 0/0 · 0/0 · 0
- [x] Flags05 `FlagYellow` — 0/0 · 0/0 · 0
- [x] Flags06 `FlagPinkDirt` — 0/0 · 0/0 · 0
- [x] Flags07 `FlagPurpleDirt` — 0/0 · 0/0 · 0
- [x] Flags08 `FlagBlueDirt` — 0/0 · 0/0 · 0
- [x] Flags09 `FlagGreenDirt` — 0/0 · 0/0 · 0
- [x] Flags10 `FlagYellowDirt` — 0/0 · 0/0 · 0
- [x] Flags11 `FlagPinkDirtHole` — 0/0 · 0/0 · 0
- [x] Flags12 `FlagPurpleDirtHole` — 0/0 · 0/0 · 0
- [x] Flags13 `FlagBlueDirtHole` — 0/0 · 0/0 · 0
- [x] Flags14 `FlagGreenDirtHole` — 0/0 · 0/0 · 0
- [x] Flags15 `FlagYellowDirtHole` — 0/0 · 0/0 · 0

## Animation

- [ ] Animation01 `MorphN01` — 2720/3548 · 2720/3548 · 3443
- [ ] Animation02 `MorphN02` — 8004/6823 · 8004/6823 · 0
- [ ] Animation03 `MorphN03` — 18939/18253 · 18939/18253 · 6468
- [ ] Animation04 `MorphN04` — 12066/22057 · 12066/22057 · 7826
- [ ] Animation05 `MorphN05` — 16030/15701 · 16030/15701 · 13508
- [ ] Animation06 `MorphN06` — 8194/9997 · 8194/9997 · 1898
- [ ] Animation07 `MorphN07` — 5705/5457 · 5705/5457 · 5379
- [ ] Animation08 `OverFlareN01` — 7/12 · 7/12 · 0
- [x] Animation09 `OverFlareN02` — 0/0 · 0/0 · 0
- [x] Animation10 `JumpArowN01` — 0/0 · 0/0 · 0
- [x] Animation11 `JumpArowN02` *(console box overlap; 0 missing glyphs)* — 0/0 · 0/0 · 0
- [x] Animation12 `JumpArowN03` *(console box overlap; 0 missing glyphs)* — 0/0 · 0/0 · 0
- [x] Animation13 `JumpArowN04` *(console box overlap; 0 missing glyphs)* — 0/0 · 0/0 · 0
- [x] Animation14 `ScrollN01` — 0/0 · 0/0 · 0
- [x] Animation15 `ScrollN02` — 0/0 · 0/0 · 0
- [x] Animation16 `ScrollN03` — 0/0 · 0/0 · 0
- [x] Animation17 `ScrollN04` — 0/0 · 0/0 · 0
- [x] Animation18 `FA01N01` — 0/0 · 0/0 · 0
- [x] Animation19 `FA01N02` — 0/0 · 0/0 · 0
- [x] Animation20 `FA01N03` — 0/0 · 0/0 · 0
- [x] Animation21 `FA01N04` — 0/0 · 0/0 · 0
- [x] Animation22 `FA01N05` — 0/0 · 0/0 · 0
- [x] Animation23 `FA01N06` — 0/0 · 0/0 · 0

## Water

- [x] Water01 `Water01Blue01` — 0/0 · 0/0 · 0
- [x] Water02 `Water01Blue08` — 0/0 · 0/0 · 0
- [x] Water03 `Water02Green01` — 0/0 · 0/0 · 0
- [x] Water04 `PoolN01` — 0/0 · 0/0 · 0
- [x] Water05 `swim` *(deep `Water01Blue01` tank, moved from `Physics`)* — 0/0 · 0/0 · 0

## Fire

- [x] Fire01 `FireN01` — 0/0 · 0/0 · 0
- [x] Fire02 `FireN02` — 0/0 · 0/0 · 0
- [x] Fire03 `FireN03` — 0/0 · 0/0 · 0
- [x] Fire04 `FireN04` — 0/0 · 0/0 · 0
- [x] Fire05 `FireN05` — 0/0 · 0/0 · 0
- [x] Fire06 `FireN06` — 0/0 · 0/0 · 0
- [x] Fire07 `FireN07` — 0/0 · 0/0 · 0
- [x] Fire08 `FireN08` — 0/0 · 0/0 · 0
- [x] Fire09 `FireN09` — 0/0 · 0/0 · 0
- [x] Fire10 `FireBlue` — 0/0 · 0/0 · 0
- [x] Fire11 `HotMetalN01` — 0/0 · 0/0 · 0
- [x] Fire12 `TeslaN01` — 0/0 · 0/0 · 0
- [x] Fire13 `Tesla1` — 0/0 · 0/0 · 0
- [x] Fire14 `Tesla2` — 0/0 · 0/0 · 0
- [x] Fire15 `Tesla3` — 0/0 · 0/0 · 0
- [x] Fire16 `Tesla4` — 0/0 · 0/0 · 0
- [x] Fire17 `LightingN01` — 0/0 · 0/0 · 0

## Lighting

- [x] Lighting01 `LampFlareN01` — 0/0 · 0/0 · 0
- [x] Lighting02 `colored` — 0/0 · 0/0 · 0
- [x] Lighting03 `style` — 0/0 · 0/0 · 0

## Mirrors

- [x] Mirrors01 `PortalN01` — 0/0 · 0/0 · 0
- [x] Mirrors02 `TlN01` — 0/0 · 0/0 · 0
- [x] Mirrors03 `TlN02` — 0/0 · 0/0 · 0
- [x] Mirrors04 `TlN03` — 0/0 · 0/0 · 0
- [x] Mirrors05 `TlN04` — 0/0 · 0/0 · 0
- [x] Mirrors06 `TlN05` — 0/0 · 0/0 · 0
- [x] Mirrors07 `TlN07` — 0/0 · 0/0 · 0
- [x] Mirrors08 `TlN08` — 0/0 · 0/0 · 0
- [x] Mirrors09 `MirrorN01` — 0/0 · 0/0 · 0
- [x] Mirrors10 `MirrorN02` — 0/0 · 0/0 · 0
- [x] Mirrors11 `MirrorN03` — 0/0 · 0/0 · 0

`target/m100` replays `target/m80` with `target/spray68` as console control.
At the original 2001b100 queue call in `target/m89`, the main pistol took
slots 0–50, the reflected Fatman took 51–84 and his weapon took 85–87.
The mirror eye is 336 units away horizontally, with SMD LOD bias 250.
The first lower-detail mesh uses scale 1.2 with base animation binds and
ordinal tracks, then its own joint binds for skinning. All 25 populated
local transforms matched; nine slots were empty. The green skin disables
mipmaps. Fresh `target/m103` passed all three full-frame checks on both
backends. `m98` also matched the reflected figure at both times in all
three bays, but Mirrors09 had 24 first-person weapon differences on frame
20 in that capture. `target/m186` matched both frames of `m98` after
adding idle sway to the camera angles before rounding, as ShineEng does
at `1001497f`. The draw and culling paths use the same calculation.

## Atmosphere

- [x] Atmosphere01 `NightBlueLi` — 0/0 · 0/0 · 0
- [x] Atmosphere02 `DayBlue` — 0/0 · 0/0 · 0
- [x] Atmosphere03 `FogN01` — 0/0 · 0/0 · 0
- [x] Atmosphere04 `FogN02` — 0/0 · 0/0 · 0
- [x] Atmosphere05 `FogN03` — 0/0 · 0/0 · 0
- [x] Atmosphere06 `FogN04` — 0/0 · 0/0 · 0
- [x] Atmosphere07 `FogN05` — 0/0 · 0/0 · 0
- [x] Atmosphere08 `FogN06` — 0/0 · 0/0 · 0
- [x] Atmosphere09 `FogN07` — 0/0 · 0/0 · 0
- [x] Atmosphere10 `FogN08` — 0/0 · 0/0 · 0
- [x] Atmosphere11 `FogN09` — 0/0 · 0/0 · 0
- [x] Atmosphere12 `FogN10` — 0/0 · 0/0 · 0
- [x] Atmosphere13 `FogN11` — 0/0 · 0/0 · 0
- [x] Atmosphere14 `FogN12` — 0/0 · 0/0 · 0
- [x] Atmosphere15 `FogN13` — 0/0 · 0/0 · 0
- [x] Atmosphere16 `FogN50` — 0/0 · 0/0 · 0
- [x] Atmosphere17 `FogN51` — 0/0 · 0/0 · 0
- [x] Atmosphere18 `FogN52` — 0/0 · 0/0 · 0

## Particles

The gallery now opens into separate 704-unit-wide rooms behind the signs
for SnowN01, SnowN02 and Droplets01. Their horizontal spawn ranges are
±160, ±160 and ±256 respectively. The other eight particle and spray
emitters fit the original 176-unit bays. The signs give each fall distance;
the authored planes are 10 units above the floor after drops of 520, 256
and 182 units. Walk through the entrance for a closer view.

The faint square around a flake is visible in the original. `Lens/Shine6`
has RGB (4,4,4) along the top edge and both snow effects use `ONE ONE`.
Moving the emitter closer in a diagnostic map (`target/box190`) showed
a +4 step in all three channels at (234,119) on frame 23 compared with
the distant original (`target/snow189`). Both Native backends matched both
original frames in the close view.

`target/snow189` matched fresh original frames 20 and 23 on both backends
for Particles01–08, Sprays01–03, Interactive01 and Blood01. This checks
the new layout separately from the earlier frozen sweep. In the fixed-camera
gallery test, Sprays02 is a negative control: a map `client_effect` has no
beam endpoint, so its center should stay clear of neighboring droplets.

- [x] Particles01 `SparkN01` — 0/0 · 0/0 · 0
- [x] Particles02 `SparkN02` — 0/0 · 0/0 · 0
- [x] Particles03 `SparkN03` — 0/0 · 0/0 · 0
- [x] Particles04 `RainN01` — 0/0 · 0/0 · 0
- [x] Particles05 `SmokeN01` — 0/0 · 0/0 · 0
- [x] Particles06 `BubbleN01` — 0/0 · 0/0 · 0
- [x] Particles07 `SnowN01` — 0/0 · 0/0 · 0
- [x] Particles08 `SnowN02` — 0/0 · 0/0 · 0

Explicit billboard triangles and higher precision for initial offsets and
velocity cleared all eight saved exhibit crops. Starting the triangles at
the lower corners cleared both remaining SnowN02 pixels. A fresh capture
matched Particles05–08. The earlier Particles06 frame 20 differed at
`(409, 16)` on both backends, outside the exhibit crop and console glyphs.
`target/rem81` passed both full frames with Materials44 as control. The
earlier capture is unavailable, so the cause of the variation remains open.

## Interactive

- [x] Interactive01 `button` — 0/0 · 0/0 · 0
- [x] Interactive02 `door` — 0/0 · 0/0 · 0
- [x] Interactive03 `lift` — 0/0 · 0/0 · 0
- [x] Interactive04 `breakable` — 0/0 · 0/0 · 0
- [x] Interactive05 `trigger` — 0/0 · 0/0 · 0
- [x] Interactive06 `rotating` — 0/0 · 0/0 · 0
- [x] Interactive07 `door_rotating` — 0/0 · 0/0 · 0
- [x] Interactive08 `hurt` — 0/0 · 0/0 · 0
- [x] Interactive09 `gravity` — 0/0 · 0/0 · 0

## Physics

- [x] Physics01 `ladder` — 0/0 · 0/0 · 0
- [x] Physics02 `playerclip` — 0/0 · 0/0 · 0
- [x] Physics03 `jump` — 0/0 · 0/0 · 0

## Gameplay

The shotgun turns once every 2,048 ms of scene time. Honoring its scripted
back-face culling and rotation reduced Gameplay01–03 from 12,305 differing
pixels to 13 per backend across both frames. Fresh captures reproduced the
same counts. Centering the pickup box before tracing to the floor then
cleared the last two Gameplay01 pixels on the medikit. Both saved and
fresh captures match on both backends. The other 232 bays were unchanged.

Computing pickup yaw in double precision before storing the rotation axes
cleared another Gameplay02 pixel on frame 20. Retaining the shotgun bind
rotation cleared the remaining differences in the standard views.

The duplicate `item_health` and `weapon_shotgun` bays were removed from
`Gameplay` (their canonical bays are in `Items` and `Weapons`). The remaining
three `Gameplay` bays are:

- [x] Gameplay01 `teleport` — 0/0 · 0/0 · 0
- [x] Gameplay02 `destination` — 0/0 · 0/0 · 0
- [x] Gameplay03 `spawn` — 0/0 · 0/0 · 0

## Floors

- [x] Floors01 `Hell05_purple` — 0/0 · 0/0 · 0
- [x] Floors02 `LavaRed01` — 0/0 · 0/0 · 0
- [x] Floors03 `FireCtfBlueN01` — 0/0 · 0/0 · 0
- [x] Floors04 `FireCtfRedN01` — 0/0 · 0/0 · 0

## Heat

- [x] Heat01 `Hell11` — 0/0 · 0/0 · 0
- [x] Heat02 `Hell13` — 0/0 · 0/0 · 0
- [x] Heat03 `Hell03` — 0/0 · 0/0 · 0
- [x] Heat04 `Hell10` — 0/0 · 0/0 · 0
- [x] Heat05 `HellBlue01` — 0/0 · 0/0 · 0
- [x] Heat06 `HellGreen01` — 0/0 · 0/0 · 0
- [x] Heat07 `HellOrange01` — 0/0 · 0/0 · 0
- [x] Heat08 `HellRed01` — 0/0 · 0/0 · 0
- [x] Heat09 `LavaGreen01` — 0/0 · 0/0 · 0
- [x] Heat10 `LavaRed04` — 0/0 · 0/0 · 0
- [x] Heat11 `Green_Slime01` — 0/0 · 0/0 · 0

## Liquids

- [x] Liquids01 `Water01Blue02` — 0/0 · 0/0 · 0
- [x] Liquids02 `Water01Blue03` — 0/0 · 0/0 · 0
- [x] Liquids03 `Water01Blue06` — 0/0 · 0/0 · 0
- [x] Liquids04 `Water02Green04` — 0/0 · 0/0 · 0
- [x] Liquids05 `Water02Green05` — 0/0 · 0/0 · 0
- [x] Liquids06 `Water03Yellow01` — 0/0 · 0/0 · 0
- [x] Liquids07 `CapsulaWaterGreen01` — 0/0 · 0/0 · 0

## Displays

- [x] Displays01 `MonitorN01` — 0/0 · 0/0 · 0
- [x] Displays02 `LightingN11` — 0/0 · 0/0 · 0
- [x] Displays03 `LightingN18` — 0/0 · 0/0 · 0
- [x] Displays04 `LightingN19` — 0/0 · 0/0 · 0
- [x] Displays05 `LightingN20` — 0/0 · 0/0 · 0
- [x] Displays06 `LightingN25` — 0/0 · 0/0 · 0
- [x] Displays07 `Mcrystal` — 0/0 · 0/0 · 0

## Acid

- [x] Acid01 `Acid1` — 0/0 · 0/0 · 0
- [x] Acid02 `LavaRed02` — 0/0 · 0/0 · 0
- [x] Acid03 `LavaRed03` — 0/0 · 0/0 · 0

## Pools

- [x] Pools01 `Water01Blue04` — 0/0 · 0/0 · 0
- [x] Pools02 `Water01Blue05` — 0/0 · 0/0 · 0
- [x] Pools03 `Water01Blue07` — 0/0 · 0/0 · 0
- [x] Pools04 `Water02Green02` — 0/0 · 0/0 · 0
- [x] Pools05 `Water02Green03` — 0/0 · 0/0 · 0
- [x] Pools06 `Water02Green06` — 0/0 · 0/0 · 0
- [x] Pools07 `BloodRed01` — 0/0 · 0/0 · 0

## LiquidFog

- [x] LiquidFog01 `FogLavaRed01` — 0/0 · 0/0 · 0
- [x] LiquidFog02 `FogLavaRed02` — 0/0 · 0/0 · 0
- [x] LiquidFog03 `FogLavaGreen01` — 0/0 · 0/0 · 0
- [x] LiquidFog04 `FogLavaGreen02` — 0/0 · 0/0 · 0
- [x] LiquidFog05 `FogWater01Blue01` — 0/0 · 0/0 · 0
- [x] LiquidFog06 `FogWater02Green01` — 0/0 · 0/0 · 0
- [x] LiquidFog07 `FogBloodRed01` — 0/0 · 0/0 · 0
- [x] LiquidFog08 `FogWater03Yellow01` — 0/0 · 0/0 · 0

## Submerged

- [x] Submerged01 `Water01Blue01` — 0/0 · 0/0 · 0
- [x] Submerged02 `Water02Green01` — 0/0 · 0/0 · 0
- [x] Submerged03 `Water03Yellow01` — 0/0 · 0/0 · 0

## Sparks

- [x] Sparks01 `Hell01` — 0/0 · 0/0 · 0
- [x] Sparks02 `Hell02` — 0/0 · 0/0 · 0
- [x] Sparks03 `Hell03` — 0/0 · 0/0 · 0
- [x] Sparks04 `Hell04` — 0/0 · 0/0 · 0
- [x] Sparks05 `Hell05` — 0/0 · 0/0 · 0
- [x] Sparks06 `Hell06` — 0/0 · 0/0 · 0
- [x] Sparks07 `Hell07` — 0/0 · 0/0 · 0
- [x] Sparks08 `Hell08` — 0/0 · 0/0 · 0
- [x] Sparks09 `Hell09` — 0/0 · 0/0 · 0
- [x] Sparks10 `Hell10` — 0/0 · 0/0 · 0
- [x] Sparks11 `Hell11` — 0/0 · 0/0 · 0
- [x] Sparks12 `Hell12` — 0/0 · 0/0 · 0
- [x] Sparks13 `Hell13` — 0/0 · 0/0 · 0
- [x] Sparks14 `HellRed02` — 0/0 · 0/0 · 0

## Sprays

Particles, Interactive, Sprays and Blood record `map_spray_draws` in
`report.json` at the first map emitter's count roll each frame. Replay
starts at SparkN01 and advances through all eleven map emitters. Older
Sprays and Blood reports with only `rng_draws` can replay the last three
emitters from LabImpact, accounting for 17 draws per collision spark.
Recapture older particle reports to obtain the per-emitter trace.
In the three new rooms, visibility can remove other emitters after startup.
The `emitter` position in `shots.json` selects the exact count roll for
that spray on every frame instead. Older captures with snow crossing into
Interactive01 use the recorded material clock and mipmapped Lens/Shine6.

Sprays01 matches the saved pair and a fresh pair at frame-23 scene time
`2.1884766`. A second capture at `2.1883545` still differs at `(434, 468)`
on both backends. The checklist counts the saved pair only.

- [x] Sprays01 `LabImpact` — 0/0 · 0/0 · 0
- [x] Sprays02 `LabBeam` — 0/0 · 0/0 · 0
- [x] Sprays03 `Droplets01` — 0/0 · 0/0 · 0

## Blood

Blood04 matches both saved and fresh captures. The OG scenario explicitly
selects variant 0 at zero degrees. Replaying those inputs, matching the
projected texture axes and clipping in quad edge order cleared 4,737 and
4,717 pixels per backend. The other 253 bays retained their pre-fix
full-frame counts. Replaying the previous build also confirmed that the
pool growth change below had already changed Players05 to `13624/13417`.

Captured with `python3 effectlab/suite.py target/dynamic-runs --dynamic`
(with `Blood02` retried cleanly after a transient UDP socket conflict).
Legacy and Modern produced identical diff counts on all 21 dynamic bays.
The three rooms below use the standard `(200, 52, 440, 290)` exhibit crop.

`PoolGrowth` now steps `+1.0` radius per rendered client frame from `4.0`
instead of `60.0 * age`, matching `ClientSpawnVectorSpriteEffect` (`0x10011860`)
and `ClientUpdateAndQueueSpriteEffects` (`0x10014010`, `flags = 0x2012`).
This reduced Blood05 from `3251/5003` to `753/1010` per backend. The pool
uses the random draw immediately after the final spray on the spawn frame.
`ShineEng` (`0x10013f31`) scales that draw to a half-turn. Replaying the
roll with the projected decal axes and truncating the client color to byte
251 cleared the remaining differences. All five Blood bays match saved
and fresh captures on both backends.

Airborne blood and oil (`0x612`) grow from radius 20 by one unit per
client frame. The first draw uses 21; replay frames 20 and 23 use 26 and
29 after the frame 14 spawn. Motion and fade still use elapsed time.
Replaying the recorded angle and matching the materials' byte colors
cleared both Blood01 and Blood02 crops. A drop from the neighboring
Sprays03 exhibit crossed above both crops. Replaying its emission cleared
the last full-screen differences in both saved and fresh captures.

Blood03 matches both saved and fresh captures. RendOGL (`0x20046e18`)
rounds the intermediate billboard corner coordinates for Y and Z to
single precision while keeping X on the x87 stack. Matching that order
cleared the last three pixels on frame 20 on both backends.

- [x] Blood01 `polyBloodExplode` — 0/0 · 0/0 · 0
- [x] Blood02 `polyOilExplode` — 0/0 · 0/0 · 0
- [x] Blood03 `BloodTrail0` — 0/0 · 0/0 · 0
- [x] Blood04 `BloodMark0` — 0/0 · 0/0 · 0
- [x] Blood05 `markBloodFlow0` — 0/0 · 0/0 · 0

## Projectiles

Rocket and grenade meshes now use `Cull = Back` from `EQU.ses`. This
cleared the 12-pixel vertical strip at x=352 on RocketFly frame 23.
Saved and fresh comparisons both give 15/5 on each backend for RocketFly.
Accumulating the server's 50 ms ticks from 1.0 reduced GrenadeFly to 0/4.
Keeping the linear Z term wide through gravity subtraction (`1000d97f`)
and using the same rotation basis for geometry and lighting cleared the
last four pixels in `target/gravity2` and `target/gravityfresh2`. SonicFly
remains exact.

BlasterFly matches in `target/wavesavedfinal` and independently in
`target/wavefresh2` (Projectiles03 only; some other fresh bays had different
console messages). See `Projectiles03/captures/{legacy,modern}/compare-live20.png`
and `compare-live23.png` for OG, Native, 16× difference and changed pixels.
The trail fan reuses the preceding batch's normals: all 16 matched the last
pistol bone, including six UV seam duplicates. Native reconstructs these from
the view model, uses the material clock for turbulence and draws the sprite
before the additive fan. Other weapon and portal batch orders remain unverified.

`target/shocktrace` showed SonicExplode using one batch of 800 vertices,
then 672, 624, 416 and 304. Normals persist across weapon bones and the
separate alpha array retains earlier spray quads. `target/shockbatch2`
reuses these arrays and the material clock. Live replay now uses recorded
spawn draws, the sorted fan queue and the previous spray buffer. Standalone
snapshots without a trace still estimate the initial alpha.

Saved-reference replay (`target/proj-m4b`, console-masked with
`target/dynamic-mask/Materials44`):

- **Milestone 4** emulated OG `GL_CLAMP` (`0x2900`, `CreateOrUpdateTextureFromPixels`
  `0x2007d6a0`) on `Lens/dot_r` (`detail_mask`) across Legacy (`GL_CLAMP`) and
  Modern (`GL_CLAMP_TO_BORDER` + `u_tex_clamp` UV clamp in `shaders.rs`, keeping
  `GL_CLAMP_TO_EDGE` on WebGL). Because `Lens/dot_r` has non-zero edge midpoints
  (`11–12/255`), `GL_CLAMP_TO_EDGE` smeared `+1` across out-of-range dlight UVs.
  This cleared **`Projectiles04` to `0/0 · 0/0 · 0`** on both saved frames and
  both backends, dropped `Projectiles01` from `50457/71656` to **`15/17`**
  (`live20`: `>1 = 0, max = 1`; `live23`: `>1 = 12, max = 51`), and dropped
  `Projectiles02` from `70837/70974` to **`176/14`** (`live23`: `>1 = 0, max = 1`;
  `live20`: `>1 = 11, >3 = 4, max = 9`). It also switched `ShockWave`
  (`Projectiles08`) to single-sweep-per-frame collision/bounce matching
  `10018790`/`1000dbe0` with `AnglesToForwardRightUpVectors`,
  `g_afRadial_trail_ring_points`, untruncated `radius` (`100184e0` `ftol` converts
  `ring_alpha`, not `radius`), and zero-normal `ComputeEnvironmentMapTexcoords`
  (`20028f60` strips normals), dropping `Projectiles08` `live20` `29542` →
  `26157` (crop `14697` → `13072`) and `live23` `108995` → `108862`. On
  `Projectiles08`, `100184e0` writes `ring_alpha` into `fan[0]` by typo and
  `20028f60`+`2004a2d0` (`ALPHAGEN_FROM_CLIENT`) never populate
  `g_batch_separate_color_array` (so OG reads stale `0xFF`/`0x00` alpha from prior
  batches); we use `center_alpha` uniformly across the disc without imitating
  stale-buffer UB. On `Projectiles03`, replaced `environment_texture_uv` with
  raw `[0, 0]` / `[cx, cy]` + `trail_mods` (`6948/10279` → `6863/10268`, max
  `219/232` → `180/150`). `c029cddd` had also dropped `HBFly`'s `-cam_right` /
  `[3,0,2,2,0,1]` quad emit and previously omitted `trail_mods` (`6555/10056` in
  `target/proj-m2`); `20028f60` likewise skips writing normals for `HBfly_trail`,
  so OG reads stale normals in `ComputeEnvironmentMapTexcoords`.
- **Milestone 3** attached `Rocket_Glow` to `rocket.smd`'s `Joint2` effector
  bone (`[-45.756, 0, 0]`, dropping `Projectiles01` crop `12687` → `5803`,
  `live20` `>3 = 0`, `max = 3`, `live23` `>3 = 12`), switched `GrenadeFly` to
  fixed rounded launch pitch/yaw + `300 deg/s` roll from spawn time
  (`InitializeGrenadeProjectile` `0x1005e9e0`, leaving only 4 `>3` edge pixels
  on `live20` and 0 on `live23` outside the `y < 60` console area), updated
  Grenade dlight green to `0.498_039`, switched dlight vertex rounding to
  `.round_ties_even()` (`0x20073200`), reused the mipmapped `Lens/dot_r`
  `detail_mask` for `dlight_spot_texture` (`0x20080ad0`), offset rocket
  explosion events by `+8.0 * normal` (`0x1005f4d0`, matching `Projectiles05`
  `live23` center `(238, 238, 220)` and dropping `live23` `21160` → `8017`),
  moved opaque `debris_fragments` and multiplicative `surface_marks` /
  `hb_waves` ahead of `particle_sprays`, and sorted sprays by effector
  `sort_order` so `partExplGrenFire0` (`Sort = Nearest`) draws over
  `partExplGrenSmoke0` (restoring bright orange fireball pixels on
  `Projectiles06`: `live20` `296` → `3648` vs OG `2164`, `live23` `1100` →
  `4311` vs OG `4700`).
- **Milestones 1–2** loaded `Lens/dot_r`, evaluated replayed trajectories at
  client time relative to the 50 ms server spawn tick, gated smoke puffs off
  during OG replay (`Shine.ini` `smoketrail = 0`), lit rocket/grenade meshes
  with the lightgrid and dlights, removed rocket roll spin (`0x10017130`),
  cleaned up rocket/grenade explosions (no bogus dlights, one-shot
  `max_total_emits`, `ExpN01` TTL `0.65s`, `partExplRocketSpark0` /
  `partExplGren*`, `GrenadeDebris.smd`, client-arrival timing), matched
  `EmitSpriteQuadVertices` (`0x2002f950`) and `UpdateTextureLayerAnimatedFrame`
  (`0x200407c0`), and cleared `Projectiles10` on both saved frames and both
  backends.

`target/p123` and `target/p123b` match Projectiles07 against `rem81` and
`p121`. The client rolls the mark angle, wave radius and wave angle in
that order. The original queue in `p121` places the mark at Y=252 and
HBExp1 at Y=244, despite the server collision at Y=251.9875.

- [x] Projectiles01 `RocketFly` — 0/0 · 0/0 · 0
- [x] Projectiles02 `GrenadeFly` — 0/0 · 0/0 · 0
- [x] Projectiles03 `BlasterFly` — 0/0 · 0/0 · 0
- [x] Projectiles04 `SonicFly` — 0/0 · 0/0 · 0
- [x] Projectiles05 `RocketExplode` — 0/0 · 0/0 · 0
- [x] Projectiles06 `GrenadeExplode` — 0/0 · 0/0 · 0
- [x] Projectiles07 `BlasterExplode` — 0/0 · 0/0 · 0
- [x] Projectiles08 `SonicExplode` — 0/0 · 0/0 · 0
- [x] Projectiles09 `PulserRibbon` — 0/0 · 0/0 · 0
- [x] Projectiles10 `SonicProjectile` — 0/0 · 0/0 · 0

`target/p115-110` and `target/p115-112` matched Projectiles09 with and
without the projected mark. The bridge records the RNG position before
10017ef0 and the number of draws consumed (8 without a mark, 10 with).
The client integrates the curve with the fixed 50 ms engine step; the
rounded client timestamps control the fade. Curve evaluation rounds once
per coordinate and the bullet decal uses the original perpendicular axes.

## Players

Bot shadows now project onto clipped world geometry from the trace endpoint.
This reduced Players01 from 11248/11213 to 4867/4864 and Players06 from
11116/11180 to 4951/5031. The idle models still differ.

The first client replay (`target/pclient4`) used `bot_client`
records from `target/pclient3`. These add client position, yaw, weapon,
animation flags and render flags alongside the server commands. The
machine gun is held down on both frames, but only frame 23 shows the
flash. The view weapon light does not apply to a remote bot. Players04
fell from 205422/153584 to 5623/6561. Players05 still has `CAF_ALIVE`
despite negative server health and `RF_DEAD_ENTITY`; the saved frames
do not verify a death animation. Older traces lack this distinction.

The current rows use `target/actslots` and were repeated in `target/actconfirm`.
`bot_action` records each active action's frame indices, flags, ranges,
key times and blend mode, omitting pointers. Native samples the shipped
tracks and computes the pose, skinning and lighting. This checks rendering
at the same animation time; it does not verify autonomous action selection.
Lighting uses the entity origin and packs colors before interpolation.
On Players01 frame 20 only 18 Modern pixels differ by more than one level.

`target/q43` replays `target/actslots` with bone-local batches using
world-space bone translations. Both backends now agree on all six counts.
Fresh `target/qfresh43` scored 32/40, 49/47 and 35/28 for 01, 03 and 06.

`target/q56` replays the same slots with authored culling, bone-local
lighting, attached weapon batches and x87 projection and length spills
from 20001130. Players02 matches `actslots`. A separate `q53` capture
replayed in `q56ind` still differs at 22 pixels in x=322–326, y=449–453
on frame 20, unchanged from before the precision fix.
Players05's fourth console line has the same
392 white glyph pixels on both OG frames. Checking its bitmap before
masking leaves 1365 differing pixels on frame 20 and none on frame 23.

- [x] Players01 `BasterIdle` — 0/0 · 0/0 · 0
- [x] Players02 `BasterRun` — 0/0 · 0/0 · 0
- [x] Players03 `BasterJump` — 0/0 · 0/0 · 0
- [x] Players04 `BasterFire` — 0/0 · 0/0 · 0
- [x] Players05 `BasterDeath` — 0/0 · 0/0 · 0
- [x] Players06 `LR300Idle` — 0/0 · 0/0 · 0
- [x] Players07 `FatmanIdle` — 0/0 · 0/0 · 0
- [x] Players08 `RonIdle` — 0/0 · 0/0 · 0
- [x] Players09 `CatIdle` — 0/0 · 0/0 · 0
- [x] Players10 `PaulIdle` — 0/0 · 0/0 · 0
- [x] Players11 `SoldierIdle` — 0/0 · 0/0 · 0
- [x] Players12 `KC301FIdle` — 0/0 · 0/0 · 0
- [x] Players13 `RD600MIdle` — 0/0 · 0/0 · 0
- [x] Players14 `RockRayIdle` — 0/0 · 0/0 · 0
- [x] Players15 `BasterPistol` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players16 `BasterMachineGun` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players17 `BasterShotgun` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players18 `BasterGrenade` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players19 `BasterRifle` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players20 `BasterRocket` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players21 `BasterHyperBlaster` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players22 `BasterElektra` (fire, animated) — 0/0 · 0/0 · 0
- [x] Players23 `BasterSuperSonic` (fire, animated) — 0/0 · 0/0 · 0

`Players07–23` initially spawned against the empty wall after `6956ebc1`
moved `Players` off row 0 without passing `ry` to `lab_scenario`. Passing
`<kind>:<cx>:<ry>` and spawning non-AI-scripted player models with
`bot Baster t=1 s=0 m=<model> n=LabBot` (`target/players-real-20261229`,
`target/players-models-20261229`) uncovered two real parity bugs:

1. **Shared `PlayerAnim.sms` models (`Players07, 10, 12, 13, 14` — `fatman`,
   `paul`, `kc_301f`, `RD_600M`, `Rock_Ray`, all `flScale = 1.0` without a
   `.sma`):** initially differed by `3744–4716` px (`dy = -0.90`). In
   `RendOGL.dll`, `LoadSmdAnimationScript` (`0x20015d30`) caches a single
   `PlayerAnim` resource whose `flOwnerScale` is captured from the first
   player model that loads it (`baster.smd` = `1.2`), and
   `ParseSmdBoneKeyFrame` (`0x2001d000`) scales keyframe translations by that
   owner scale. `ApplySmdActionTracks` (`0x2001fbe0`) also indexes tracks by
   the owner model's bone ordinals (`27..32` swap `R_thumb1..3` and
   `R_finger1..3` in those five SMDs). Passing `anim_scale` (`baster.smd`'s
   scale) and rebinding full-skeleton tracks by ordinal dropped all five bays
   to **`0/0 · 0/0`** (`target/players-sms-fix2`).
2. **Projectile dynamic lights (`Players18` grenade `0/81478`, `Players20`
   rocket `0/40038`):** on frame 21 the bot fired a live grenade/rocket whose
   frame 23 dynamic light (`300`, `(1, 0.498039, 0)` and `200`, `(1, 0.75, 0)`)
   was not recorded by `lab_scenario`. Recording active `CClientGame` dlights
   (`+0x11a4`/`+0x11a8`) and replaying them via `replay_dlights` dropped
   `Players18` to **`0/1 · 0/1` (`MaxD = 1`)**, `Players19` to **`0/0 · 0/0`**,
   and `Players20` to **`0/4 · 0/4` (`MaxD = 1`)** (`target/players-dlight-fix`,
   `target/players18-recheck2`).
3. **Dynamic-light PVS culling on wide surfaces (`Projectiles01` Row 6 spot
   check):** `render_dynamic_lights` (`src/frontend/map_view/render/world.rs`)
   previously culled a surface whenever `surf.center` was outside the light's
   PVS leaf, dropping the rocket's dlight from the wide Row 6 back wall
   (`76,217 px`, `maxD = 13`). Allowing projection when `lpos_leaf` is visible
   from `frame.camera.pos` as well as `surf.center` dropped `Projectiles01` to
   **`0/0 · 0/1` (`MaxD = 1`)** (`target/proj01-dlight-fix2`) and `Players18`
   from `0/3` to **`0/1` (`MaxD = 1`)**.
4. **x87 `f64` action-blend intermediates (`Players20`, `0/4 -> 0/0`):**
   `BlendSmdBoneKeyFrames` (`0x2001ddf0`) interpolates keyframes and evaluates
   blend modes `0/1/5/6/7` in x87 `f64` before storing `f32`. Rounding
   `sample_track` to `f32` first shifted `Spine` (`bone[10]`) by `9.537e-7°`,
   cascading `-1 ULP` onto `R_shoulder` and attached `hands/rlauncher.smd`.
   Adding `sample_track_f64` in `sma/preview_gates.rs` and evaluating modes
   `0/1/5/6/7` in `f64` in `skinning.rs` cleared `Players20` (`target/rem10-fixed`).
5. **x87 decal quad & clip rounding (`Players18`, `0/1 -> 0/0`):**
   `ClientProjectSurfaceMark` (`0x1000ad30`, `0x1000ae99..0x1000aeea`) builds
   quad corners `(-U,-V), (+U,-V), (+U,+V), (-U,+V)` keeping `r * U[i]` on x87
   for corner 1; `ProjectClippedDecalOntoWorld` (`0x10128cd0`) builds side
   planes from `cross(edge, -proj_dir)` with x87 intermediates spilled to `f32`;
   `BuildClippedBrushWinding` (`0x101289d0`) clips with x87 dot/`t`. Matching
   these via `mark_clip_planes` and `clip_mark_poly_x87` in `sim_effects.rs`
   reproduced the `ShadowMark` fan vertices bit-for-bit and cleared `Players18`
   at `(395, 381)` (`target/rem10-fixed`).

`target/q78` (spray66: 01, 03–06) and `target/q79` (spray68: 02,
04–05) match both frames on both backends. Players03's last green
pixel came from the vertical Whirl rotation. Players06's two floor
pixels came from rounding shadow yaw before computing sine and cosine.

`target/q75` (spray68) and `target/q76` (spray66) both match Players04.
The gimbal-lock angle in 2000145b is 1.570795 radians. Using that value
removed the weapon differences. Matching bind transforms and x87 joint
weight interpolation removed the remaining leg pixel and fixed Players01.
Players03 and Players06 now match the exhibit crop.

`target/spray68` matches Players02 and Players05 on both backends.
Players05 still tests the standing CAF_ALIVE client after server death.
Before the bind and joint changes, Players04 matched the casing and green
spawn particles with four differences per frame. At draw 1037, the original
emits 71 then 9 particles. Five survive frame 20 and none survive 21.
The attached emitter follows the local player. Whirl uses the global
sine table and the small Lens/a03 quads sample mipmaps. `spray66`
also matches Players05, but its Players02 capture has a different
initial airborne action and leg pose (3640/1685); this remains open.

### Enhanced stencil shadows (Players, Weapons, Ammo, Items, Mirrors, Projectiles)

Use `effectlab/compare.py <fixture> <out> --enhanced-shadows` (OG `Shadows = 1`,
Native `--enhanced-shadows 1`). `target/s178` replayed `target/shadows157`
with the same verified console mask as the standard comparisons. Fresh
`target/shadows178` captures also matched all six players and Gameplay01–02.
The same build passed 13 standard controls (`target/controls178`), including
all six players, and all 30 GL parity shots.

- [x] Players01 `BasterIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players02 `BasterRun` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players03 `BasterJump` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players04 `BasterFire` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players05 `BasterDeath` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players06 `LR300Idle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players07 `FatmanIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players08 `RonIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players09 `CatIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players10 `PaulIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players11 `SoldierIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players12 `KC301FIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players13 `RD600MIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players14 `RockRayIdle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players15 `BasterPistol` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players16 `BasterMachineGun` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players17 `BasterShotgun` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players18 `BasterGrenade` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players19 `BasterRifle` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players20 `BasterRocket` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players21 `BasterHyperBlaster` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players22 `BasterElektra` — 0/0 · 0/0 · 0 (enhanced)
- [x] Players23 `BasterSuperSonic` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons01 `weapon_pistol` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons02 `weapon_machinegun` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons03 `weapon_shotgun` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons04 `weapon_grenadelauncher` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons05 `weapon_rocketlauncher` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons06 `weapon_hyperblaster` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons07 `weapon_elektra` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons08 `weapon_supersonic` — 0/0 · 0/0 · 0 (enhanced)
- [x] Weapons09 `weapon_railgun` — 0/0 · 0/0 · 0 (enhanced)
- [x] Ammo01 `ammo_bullets` — 0/0 · 0/0 · 0 (enhanced)
- [x] Ammo02 `ammo_shells` — 0/0 · 0/0 · 0 (enhanced)
- [x] Ammo03 `ammo_grenades` — 0/0 · 0/0 · 0 (enhanced)
- [x] Ammo04 `ammo_slugs` — 0/0 · 0/0 · 0 (enhanced)
- [x] Ammo05 `ammo_rockets` — 0/0 · 0/0 · 0 (enhanced)
- [x] Ammo06 `ammo_cells` — 0/0 · 0/0 · 0 (enhanced)
- [x] Ammo07 `ammo_elektra` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items01 `item_health_small` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items02 `item_health` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items03 `item_health_large` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items04 `item_health_mega` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items05 `item_medipack` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items06 `item_armor_combat` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items07 `item_armor_body` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items08 `item_fatality` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items09 `item_protector` — 0/0 · 0/0 · 0 (enhanced)
- [x] Items10 `item_boomerang` — 0/0 · 0/0 · 0 (enhanced)
- [x] Mirrors09 `MirrorN01` — 0/0 · 0/0 · 0 (enhanced)
- [x] Mirrors10 `MirrorN02` — 0/0 · 0/0 · 0 (enhanced)
- [x] Mirrors11 `MirrorN03` — 0/0 · 0/0 · 0 (enhanced)
- [x] Projectiles01 `RocketFly` — 0/0 · 0/0 · 0 (enhanced)
- [x] Projectiles02 `GrenadeFly` — 0/0 · 0/0 · 0 (enhanced)
- [x] Projectiles05 `RocketExplode` — 0/0 · 0/0 · 0 (enhanced)
- [x] Projectiles06 `GrenadeExplode` — 0/0 · 0/0 · 0 (enhanced)

Verified in `target/m3-enh-fix`, `target/enh-new-players`, and
`target/enh-new-pickups` (console mask `target/rem10-mat44`, using the new
`effectlab/suite.py --enhanced-shadows` flag): **21 of 23** enhanced player
bays matched (`0/0 · 0/0`), and **12 of 12** tested enhanced pickup bays
matched (`0/0 · 0/0`: `Weapons01, 02, 03, 06`, `Ammo02, 05`,
`Items04, 08, 09, 10, 11, 12`). Moving `stencil_batch` inside the per-bone
loop in `render_pickups` (with `captured_view` `mul::<true>(&view, world)`,
uniform `bone_visible` frustum culling, and `glDisable(GL_STENCIL_TEST)`)
cleared `Items11` ENH from `17/0` to `0/0 · 0/0` (note: after that fix,
`shadows.rs` was also updated to emit `GL_TRIANGLE_STRIP` and x87 `f64`
cross/dot matching `0x200760e0`/`0x200762a0`; the 29-bay enhanced suite was
not yet re-run on the final `shadows.rs` edit, only `Players08`/`Players13`
which stayed `1/0`). Standard regression check `target/m3-std-check`
confirmed all 10 newly closed standard bays stayed `0/0 · 0/0` after the
`render_pickups` fix.

Update under commit `d1ef9284` (`smoketrail=1, BrassTrail=1`, `smoke-trails=1`;
see [SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md](./SMOKE-TRAILS-AND-SPRITE-QUEUE-RE.md)):
- `target/verify-smoke-enh2` (replaying `target/verify-smoke-enh` with the
  `vtable +0xa0` sorted 3D fan hook, `media 1`/`0x22` variants, and stencil
  `GL_DECR` active during smoke): `Players08`, `Players13`, and
  `Players15..20` enhanced all verified at **`0/0 · 0/0`**.
- `target/verify-smoke-std2` (replaying `target/verify-smoke-std` with the
  spray/smoke sort split at `SORT_ADDITIVE = 9` and `GL_TRIANGLES`
  `[0, 1, 2, 0, 2, 3]` smoke quads): `Projectiles01`, `Projectiles05`, and
  `Projectiles06` all verified at **`0/0 · 0/0`**.
- `target/check-b01`: `Blood01` verified at **`0/0 · 0/0`**.

`Projectiles02` uses `weapon_entity_matrix` for the projectile transform
(`UpdateAndQueueSmdModel`, `0x2001ac40`). At `live20` the interpolated
origin is `(-1764.1005, 2740, 113.34583)` and roll is `86.49924°`.
`lab_scenario.rs::grenade_flight` uses `800.00006` (the next float above
800) inferred from all ten server samples and the original GL modelview
translations. `InitializeGrenadeProjectile` (`0x1005e9e0`) reads gravity
from the server cvar. This measured value is local to trace replay.
Keeping the vertical displacement wide through the gravity subtraction
(`0x1000d97f`) gives the correct height on the grenade rim at `(312, 111)`.

The original GL trace (`target/og168`, `target/og171`) shows each bone's
silhouette immediately before its mesh. RendOGL extrudes edges 512 units
in bone coordinates and leaves `GL_DECR` enabled for the mesh. The overlay
follows the first-person weapon. `Players02` exercises stencil overlap with
the pistol and `Players04` includes the two ejected casings.

`target/s184` matched all six players and both Gameplay controls against
`shadows157`. Gameplay02's 102 differing pixels on frame 20 were a green
local spawn particle near (598,375). The last particle had a negative end
size, which reverses both billboard axes. Static views now replay the local
spawn from `lab-state.txt` or the original bridge log. `target/shadows184`
also matched a fresh Gameplay02 capture.

## Weapons

Verified in `target/new-bays-20261229b` + `target/pickups-fix1`/`pickups-fix2`
+ `target/rem10-fixed` (console mask `target/rem10-mat44` /
`target/fresh157b/Materials44`). Non-OG map pickup aliases (`weapon_rifle`,
`weapon_bfg`) are skipped in `loader/models.rs` and no longer have separate
bays; they are documented on the signposts for `weapon_railgun` and
`weapon_supersonic`. `weapon_pistol` is restored
(`0x1902a0` in `ShineEng.dll`) using `drop_unregistered_item_to_floor`
(unpadded bounds, `-128.0` sweep + 1-tick gravity `0.00093` settle matching
`FinishSpawnItemEntity` `0x10118ff0`, `DropItemToFloorAndLink` `0x10118e50`,
and `EntityMoveWithGravityAndCollision` `0x1004b720`) plus `0..255` vertex
lighting (`SampleWorldAndDynamicLightingAtPoint` `0x20049420`,
`ComputeDirectionalVertexColor` `0x20042c70`, `SetObjectTransformAndLocalView`
`0x20047770`). All pickups parse via `SmdModelData::parse_view_weapon`
(`DecomposeMatrixTransform` `0x20001130`).

- [x] Weapons01 `weapon_pistol` — 0/0 · 0/0 · 0
- [x] Weapons02 `weapon_machinegun` — 0/0 · 0/0 · 0
- [x] Weapons03 `weapon_shotgun` — 0/0 · 0/0 · 0
- [x] Weapons04 `weapon_grenadelauncher` — 0/0 · 0/0 · 0
- [x] Weapons05 `weapon_rocketlauncher` — 0/0 · 0/0 · 0
- [x] Weapons06 `weapon_hyperblaster` — 0/0 · 0/0 · 0
- [x] Weapons07 `weapon_elektra` — 0/0 · 0/0 · 0
- [x] Weapons08 `weapon_supersonic` *(alias: `weapon_bfg`)* — 0/0 · 0/0 · 0
- [x] Weapons09 `weapon_railgun` *(alias: `weapon_rifle`)* — 0/0 · 0/0 · 0

## Ammo

Verified in `target/new-bays-20261229b` + `target/pickups-fix1` +
`target/rem10-fixed` (console mask `target/rem10-mat44` /
`target/fresh157b/Materials44`). Non-OG alias `ammo_nails` is skipped in
`loader/models.rs` and documented on the signpost for `ammo_slugs`. Unified
`pickup_bone_pose` + `parse_view_weapon` (`0x20001130`) cleared `Ammo05`, and
`BuildSmdModelFromSections` (`0x20016b80`) bounds via `pose_matrices::<true>`
with x87 `f64` accumulation cleared `Ammo02`.

- [x] Ammo01 `ammo_bullets` — 0/0 · 0/0 · 0
- [x] Ammo02 `ammo_shells` — 0/0 · 0/0 · 0
- [x] Ammo03 `ammo_grenades` — 0/0 · 0/0 · 0
- [x] Ammo04 `ammo_slugs` *(alias: `ammo_nails`)* — 0/0 · 0/0 · 0
- [x] Ammo05 `ammo_rockets` — 0/0 · 0/0 · 0
- [x] Ammo06 `ammo_cells` — 0/0 · 0/0 · 0
- [x] Ammo07 `ammo_elektra` — 0/0 · 0/0 · 0

## Items

Verified in `target/pickups-final`, `target/pickups-final2`,
`target/pickups-final3`, and `target/rem10-fixed` (console mask
`target/rem10-mat44` / `target/fresh157b/Materials44`). Fixed:
`pickup_visual_yaw` uses `spinning_item_yaw` for armor and powerups,
`snapshot.rs` calls `apply_mode_pickup_rules` (hiding `item_medipack` in
Arcade), non-OG aliases (`item_armor_shard`, `item_armor_jacket`, `item_quad`,
`item_pack`) are skipped in `loader/models.rs` and documented on the signposts
for `item_armor_combat`, `item_fatality`, and `item_medipack`, and powerups use
`[10, 10, 0]` drop padding. Also fixed a `2f4bf51a` regression where
`render_pickups` tested `p.origin` (`z = 0.0`) directly against the PVS leaf
and culled floor-seated pickups (`item_armor_combat`, `item_armor_body`,
`item_fatality`) into the solid floor brush; testing the model's vertical
midpoint (`p.origin[2] + mid_z`) restores them all.
Finally, unified `pickup_bone_pose` (generalized for multi-bone rigid pickups
like `protector.smd` bones 0 and 2, fixing `item_protector`) +
`parse_view_weapon` (`0x20001130`) + `mul::<true>(&view, &world)` (`0x20047770`)
cleared `item_health_mega`, `item_armor_combat`, and `item_armor_body`, and
`BuildSmdModelFromSections` (`0x20016b80`) x87 `f64` bounds accumulation cleared
`item_fatality` (`fatality.smd`).

- [x] Items01 `item_health_small` — 0/0 · 0/0 · 0
- [x] Items02 `item_health` — 0/0 · 0/0 · 0
- [x] Items03 `item_health_large` — 0/0 · 0/0 · 0
- [x] Items04 `item_health_mega` — 0/0 · 0/0 · 0
- [x] Items05 `item_medipack` *(alias: `item_pack`)* — 0/0 · 0/0 · 0
- [x] Items06 `item_armor_combat` *(aliases: `item_armor_shard`, `item_armor_jacket`)* — 0/0 · 0/0 · 0
- [x] Items07 `item_armor_body` — 0/0 · 0/0 · 0
- [x] Items08 `item_fatality` *(alias: `item_quad`)* — 0/0 · 0/0 · 0
- [x] Items09 `item_protector` — 0/0 · 0/0 · 0
- [x] Items10 `item_boomerang` — 0/0 · 0/0 · 0

## Missing

Five bays in the `Missing` room (`6956ebc1`) whose referenced assets are absent from `NMG/HTT/Data`.

- [ ] Missing01 `ArowN01` — missing asset
- [ ] Missing02 `Nomark01` — missing asset
- [ ] Missing03 `T12/HOLE06Y3` — missing asset
- [ ] Missing04 `OverFlareN03` — missing asset
- [ ] Missing05 `OverFlareN04` — missing asset
