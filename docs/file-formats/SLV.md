# SLV — compiled levels

`Maps/<level>.SLV` is a [SPCK v1 archive](README.md#spck-v1). `SHeader`
contains four bytes `SBSP` and a `u32` version. Of 31 local levels, 29 use
50 and two use 51. Thus `53 42 53 50 32 00 00 00` means version **50**.
In `enter.SLV` only the header is uncompressed. Decode each lump separately.

## Geometry

Positions are Z-up. The following strides are in bytes. Integer fields are
`i32` unless marked otherwise. Check that each array length is a multiple of
its stride and that referenced ranges fit the target arrays.

| Entry | Stride | Fields at byte offsets |
|---|---:|---|
| `STexInfo` | 76 (v50), 104 (v51) | `+0` two `f32[4]` projection vectors, `+32` flags, `+36` unknown word, `+40` NUL-terminated name in 36 or 64 bytes |
| `SVertexes` | 44 | `+0` XYZ, `+12` texture UV, `+20` lightmap UV, `+28` normal XYZ (all `f32`), `+40` four color bytes |
| `SIndexes` | 4 | Surface-local vertex index |
| `SSurfaces` | 136 | `+0` texture info index, `+4` fog, `+8` kind, `+12/+16` first vertex/count, `+20/+24` first index/count, `+44` lightmap, `+128/+132` patch width/height |
| `SLeafFaces` | 4 | Index into `SSurfaces` |
| `SModels` | 56 | `+0/+12/+24` min, max and origin (`f32[3]` each), `+36` head node, `+40/+44` first surface/count |

For faces (kind 1) and triangle soups (3), add the surface's first vertex to
each index. For a patch (2), read a rectangular grid of control points.
Other kinds can reuse the geometry fields. Resolve texture names through
[SES](SES.md) or an archive/entry in [STX](STX.md). Flag `0x80` means
`SURF_NODRAW`. `SObjects` contains brace-delimited entities with quoted
key/value pairs. An entity's `model` value such as `*1` selects an inline
model by index; model zero is the world.

### Lamp coronas

`LoadBspSurfaces` (`RendOGL.dll:20010d30`) dispatches kind 4 through the
material's client effect. For a **Flare** effect, `2002bab7`–`2002bb55`
reads these fields from the same 136-byte record:

| Offset | Value |
|---|---|
| `+64` | World position (`f32[3]`), including the compiled offset |
| `+76` | RGB (`f32[3]`); instance alpha starts at 1 |
| `+100` | Normal (`f32[3]`); can be zero for point emitters |
| `+128/+132` | Source and instance light style indices (`i32`); the copy path checks for instance style ≥128 |

Kind 1 faces can reference this record by index at `+128`. In `enter.SLV`
all 56 flare records have links. Record 3365 (`LampFlareN04`) has origin
`(-320,-440,527)`, RGB `(1,0,0)`, normal `(0,0,-1)` and style 128.
`af.slv` instead has 20 standalone `LampFlareN90` records. Other kind 4
effects can have different semantics.

The renderer initializes `EmitType` to `Point` (`2003f2d4`, `200400f5`).
`Poly` enables normal-based attenuation (`2002befb`). `2002bc20` rejects
clipped centers and resets visibility after a skipped frame. `20076e10`
samples one depth pixel and treats geometry at least 24 eye-space units
closer as occluding the light. On a change, the transition starts at scene
time minus 0.001 s. Fade-in is elapsed seconds times `CoronaFade`; fade-out
is one minus that product. Alpha is clamped to [0,1] and multiplied into
RGB (`2002f6d0`). Negative PolyBlend scales give half-size equal to
distance × absolute scale × 0.1 (`2002f950`).

## Collision and visibility

| Entry | Stride | Layout |
|---|---:|---|
| `SPlanes` | 20 | `f32[3]` normal, `f32` distance, type |
| `SNodes` | 36 | Plane index, two children, min and max bounds (three integers each) |
| `SLeafs` | 48 | Cluster, area, min and max bounds as above, first leaf face/count, first leaf brush/count (two `i16` at `+40`), contents word at `+44` |
| `SLeafBrushes` | 4 | Index into `SBrushes` |
| `SBrushes` | 12 | First side, side count (trace uses low byte), contents mask |
| `SBrushSides` | 8 | Plane index, texture info index (may be negative) |

Follow nonnegative children into `SNodes`; negative child `c` selects leaf
`-1-c`. Leaf face and brush ranges address the two **indirection arrays**.
The solid mask is `0x10003`; lava, slime and ladder bits are `0x8`, `0x10`
and `0x20000000`. See [patch collision](../PATCH-COLLISION-RE.md).

`SVisibility` occurs in 30 levels. An `i32` cluster count N precedes N pairs
of `i32` offsets. The first offset in each pair locates the potentially
visible set relative to this lump. Expand to `ceil(N/8)` bytes: nonzero
bytes are literals, zero followed by a count emits that many zero bytes.

## Lighting and fog

- `SLighting`: consecutive 128 × 128 images, three bytes per texel.
- `SLStyles` and `SLStyleData` occur together in 29 levels. Each 24-byte
  style record holds six `i32`s: style index, destination X/Y, width,
  height and byte offset into the three-byte texels of `SLStyleData`.
- `SGridPoints`: eight bytes per sample, spaced 64, 64, 128 world units
  along X, Y, Z. The reader derives dimensions from world bounds.
- `SFog` occurs in 19 levels. Each 72-byte record begins with a 64-byte
  effector name and an `i32` brush index. The last word is unresolved here.

Readers: [BSP and entities](../../src/renderer/formats/slv.rs),
[geometry](../../src/renderer/formats/slv_geometry.rs),
[lightmaps](../../src/renderer/formats/lightmap.rs),
[fog](../../src/frontend/map_view/types.rs).
