# Portals, PVS, Sky, Fog & Lightmaps (`RendOGL.dll` & `ShineNative`)

Reference for visibility traversal, PVS/area-portal culling, mirror/portal
passes, skybox, standalone fog volumes, and lightmap handling across
`RendOGL.dll`, `ShineEng.dll`, and `ShineNative`. See
[OPENGL-STRUCT-RE.md](OPENGL-STRUCT-RE.md) for renderer structs,
[RENDER-PIPELINE-AND-SORT-QUEUE-RE.md](RENDER-PIPELINE-AND-SORT-QUEUE-RE.md)
for full frame pass ordering, and [SLV format](file-formats/SLV.md) for
BSP/PVS/lightmap lumps.

## Verified Binary Baselines

- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

## Original Engine (`RendOGL.dll`)

- **Frame collection & dispatch:** `RenderViewAndCollectVisibleScene`
  (`0x20057030`) copies the view state, bumps `g_nView_vis_stamp` and
  `g_nView_leaf_stamp`, builds frustum planes, calls
  `CollectVisibleWorldAndSceneItems` (`0x20048c40`), optionally invokes
  `RenderSecondaryViewWithSavedState` (`0x20056f20`) for sky-portal passes
  (`VIEW_FLAG_SKY_PORTAL_PASS`) when sky surfaces were encountered
  (`DAT_204bd5e4 != 0`), and dispatches the sorted queue via
  `OGLRenderer::RenderSortedSurfaceRangeWithTimingLog` (`0x20074ca0`).
- **BSP traversal & sky detection:** `TraverseVisibleBspWithoutDynamicLights`
  (`0x200483b0`) walks `child0` before `child1`, culls nodes and leaves by PVS
  cluster stamp (`g_nBsp_pvs_cluster_stamp`) and 4 frustum planes, deduplicates
  surfaces with `g_nView_vis_stamp`, and treats surfaces with a null effector
  pointer (`piVar2[3] == 0`) as sky — setting `DAT_204bd5e4 = 1` without
  enqueuing them into `g_aRender_key_queue`.
- **Scene objects & sorting:** `CollectVisibleWorldAndSceneItems` (`0x20048c40`)
  runs `OccludeBspWorld`, `OccludeAndQueueSceneObjects` (`0x20047ca0`),
  `RenderQueuedBillboardsAndBeamQuads` (`0x20046ca0`), and 3D triangle-fan
  culling before `SortRenderKeyPointerPairs` (`0x2004c860`).
- **Portals & mirrors (`Sort = 1`):** `BuildPortalOrMirrorCoordinateFrames`
  (`0x2004aa00`) constructs either a reflection matrix (mirrors) or a camera
  transform from `target_origin` and rotated camera axes (camera portals such
  as `func_portal` / `target_portal`). `BeginViewDepthAndClear` (`0x200563b0`)
  reserves `[0, 0.5]` depth for the main view when portals are active.
  Portal/mirror child views render before main-view `Sort >= 3` geometry, so
  any procedural textures visible from a mirror or `target_portal` origin (and
  their shared `ProcedureRandom` stream) advance before the main view binds its
  own procedures.
- **Standalone fog volumes (`Sort = 12`):** `FogOnly` brush surfaces sort after
  opaque world geometry, opaque pickups/actors (`Sort = 3`), and translucent
  `Sort = 8` water surfaces.

## `ShineNative` Implementation

- [`src/frontend/map_view/render.rs`](../src/frontend/map_view/render.rs) —
  main world render passes, per-frame `RenderFrame::visible_world_surfaces`
  PVS mask, and enhanced-shadow stencil clear after the portal pass.
- [`src/frontend/map_view/render/world.rs`](../src/frontend/map_view/render/world.rs) —
  opaque, overlay, detail, fog-volume, and translucent surface passes.
- [`src/frontend/map_view/render_portals.rs`](../src/frontend/map_view/render_portals.rs) —
  mirror/portal recursion, stencil aperture masking, oblique clip planes, and
  child PVS visibility.
- [`src/frontend/map_view/render/procedures.rs`](../src/frontend/map_view/render/procedures.rs) —
  live procedural texture updates and demo rotating-mirror pre-binds.
- [`src/frontend/map_view/water_order.rs`](../src/frontend/map_view/water_order.rs) —
  relative render-key queue reconstruction for equal-key water ordering.
- [`src/frontend/map_view/render_surfaces.rs`](../src/frontend/map_view/render_surfaces.rs) —
  surface batches, fog passes, lens flares, and depth visibility.
- [`src/frontend/map_view/loader.rs`](../src/frontend/map_view/loader.rs) &
  [`src/frontend/map_view/types/surface.rs`](../src/frontend/map_view/types/surface.rs) —
  `LoadedSurface::is_world_leaf_surface` populated from `SLeafFaces` for static
  world surfaces (`mover`, `rotator`, and `breakable` all `None`).
- [`src/frontend/map_view/sky.rs`](../src/frontend/map_view/sky.rs) — skybox
  and animated cloud layers.
- [`src/renderer/fog.rs`](../src/renderer/fog.rs) — fog volume lookup and
  calculations.
- [`src/renderer/formats/lightmap.rs`](../src/renderer/formats/lightmap.rs) —
  lightmap decoding and lightstyles.

### Verified Parity Details

- **Main-pass PVS culling:** `LoadedSurface::is_world_leaf_surface` combined
  with per-frame `RenderFrame::visible_world_surfaces` (computed from
  `collision.leaves`, `SVisibility`, `area_portals`, and `queue_faces` in
  `render.rs`) gates `render_opaque_surfaces`, `draw_overlays`,
  `render_detail_textures`, and `render_translucent_surfaces`
  (`render/world.rs`). This prevents distant rooms behind open sky surfaces
  from bleeding through (cleared `Atmosphere01–02` `33417–36660 px → 0/0 · 0/0`
  and dropped `Atmosphere03` `26790 → 35/35`).
- **`FogOnly` pass placement (`Atmosphere03`):** `render_fog_only_volumes`
  (`render/world.rs`, called in `render.rs` after `render_dynamic_lights`)
  separates standalone `FogOnly` (`Sort = 12`) faces from `fog_equal`
  (`GL_EQUAL`), fogging distant opaque pickups such as `Ammo01` and clearing
  `Atmosphere03` (`35/35 → 0/0 · 0/0`).
- **Enhanced stencil-shadow portal interaction:**
  `render_portal_surfaces_recursive` leaves non-zero stencil mask values
  (`1..depth`) on rendered mirror and portal quads. When
  `opts.enhanced_shadows` is enabled, `render.rs` clears the stencil buffer
  (`glStencilMask(0xFF); glClearStencil(0); glClear(GL_STENCIL_BUFFER_BIT)`)
  immediately after the portal pass so `DrawStencilShadowFullscreenOverlay`
  (`0x20076670`, `GL_NOTEQUAL 0`) does not darken mirrors by `0.6×`
  (`Mirrors09–11`: `59535/25942/25943 → 0/0, 0/0, 1/0`).

## Open Gaps

- **Static camera portal procedure pre-binds (`Displays07` `Mcrystal`):**
  `advance_live_procedures` (`render/procedures.rs`) only runs portal
  pre-binds for `demo_procedures` rotating mirrors (`rotator.is_some()`),
  omitting static `portal_camera` surfaces (`func_portal` / `PortalN01`
  targeting `target_portal "glass"` at `(4224, 692, 96)`). OG `gl_Log 1`
  `OpenGL.log` + `ShineEng` `ResolveTargetPortalDestination` (`0x1011e430`)
  show a frame-by-frame transition:
  - Pre-portal frames (through `Render frame 28`): no `Start Render Portal`
    child view.
  - First two live portal frames (`Render frame 29–30`): before `func_portal`
    links to `target_portal "glass"`, `PortalN01` renders an `880`-item BSP /
    `33`-item object child view (`lightingn25`, `lightingn11`,
    `hellred01..hell05_purple`, `mcrystal`, `monitorn01`, `lavared01..04`,
    `green_slime01`, `lavagreen01`, `fog*`).
  - Subsequent live frames (`Render frame 31+`): switches to a `512`-item BSP
    (briefly `515` on `Render frame 34–36`) / `8`-item object `target_portal
    "glass"` view (`hellred01`, `hellorange01`, `hellgreen01`, `hellblue01`,
    `hell10`, `hell03`, `acid1`, `lavared03`, `lavared02`, `green_slime01`,
    `lavared04`, `lavagreen01`, `fogn10..13/50..52`).
  Prototype pre-binds saw `water::lava01`, `water::lightrain01`, and
  `Heat03, 05, 07, 08, 10, 11` through the pulled-back frustum and worsened
  `Displays07` (`24784 → 30591–33628`) regardless of startup interleaving or
  skipping portal sparks; exact `0x2004aa00` child-view culling and RNG order
  remain open.
- **Moving-portal depth intervals:** Native estimates `split_depth`
  (`[0, 0.5]`) from visible static portal surfaces only; moving portals and
  per-reflection depth intervals remain unverified.
- **Gamma ramp parity:** Hardware/shader gamma ramp parity across legacy and
  modern backends remains open.
