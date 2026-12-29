# Portals, PVS, Sky, Fog & Lightmaps (`RendOGL.dll` & `ShineNative`)

> **Status: Stub.** Populate with verified Ghidra findings from `/RendOGL.dll`
> as visibility, portal, and world-lighting RE progresses. See
> [OPENGL-STRUCT-RE.md](OPENGL-STRUCT-RE.md) for renderer structs and
> [SLV format](file-formats/SLV.md) for BSP/PVS/lightmap lumps.

## Scope

- BSP cluster lookup, PVS visibility bitsets, and area-portal open/close state
- Mirror and camera portals (stencil masking, oblique clip planes, recursive pass state)
- Skybox and animated cloud layers (`sky.rs`)
- BSP fog volumes, fog grids, and quantized fog colors
- Static lightmaps, lightmap atlas packing, overbright/gamma scaling, and animated lightstyles
- Dynamic lights (see [FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md](FIRST-PERSON-WEAPONS-AND-DLIGHTS-RE.md)) and surface sorting/occlusion

## Original Engine (`RendOGL.dll`)

- *TBD:* Document `RenderWorldFrame` (`0x20058370`) pass order, PVS/frustum
  culling, portal recursion limits and clip-plane math, fog grid sampling, and
  lightstyle evaluation.

## `ShineNative` Implementation

- [`src/frontend/map_view/render.rs`](../src/frontend/map_view/render.rs) — main world render passes
- [`src/frontend/map_view/render_portals.rs`](../src/frontend/map_view/render_portals.rs) — mirror/portal recursion and PVS visibility
- [`src/frontend/map_view/render_surfaces.rs`](../src/frontend/map_view/render_surfaces.rs) — surface batches, fog, lens flares, and depth visibility
- [`src/frontend/map_view/sky.rs`](../src/frontend/map_view/sky.rs) — skybox and animated clouds
- [`src/renderer/fog.rs`](../src/renderer/fog.rs) — fog volume calculations
- [`src/renderer/formats/lightmap.rs`](../src/renderer/formats/lightmap.rs) — lightmap decoding and lightstyles

## Open Questions & Gaps

- *TBD:* Enabling verified PVS culling in main Pass 1 without breaking area portals or breakables (see [OPTIMIZATION.md](OPTIMIZATION.md)).
- *TBD:* Mirror reflection parity for rotating brushes and dynamic effects.
- *TBD:* Hardware/shader gamma ramp parity across legacy and modern backends.
