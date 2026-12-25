# SLV — compiled levels

`Maps/<level>.SLV` is a [SPCK v1 archive](README.md#spck-v1). `SHeader`
contains four bytes `SBSP` and a `u32` version. Of 31 local levels, 29 use
50 and two use 51. Thus `53 42 53 50 32 00 00 00` means version **50**.
`PONR.slv` and `halls.slv` are the v51 examples. `LoadSlvBspModel`
(`RendOGL.dll:20012d40`) checks the eight-byte header and selects the
`STexInfo` layout. All offsets below are decimal within a decoded record;
integers and IEEE floats are little-endian. Indices are zero-based.

The 31 archives in `NMG/HTT/Data/Maps` contain 20 distinct entry names.
All have the following 16, in this directory order:

```
SHeader SPlanes SLeafs SVertexes SIndexes SNodes STexInfo SSurfaces
SBrushes SBrushSides SLeafFaces SLeafBrushes SModels SLighting SObjects SGridPoints
```

The other entries are `SVisibility`, `SLStyleData`, `SLStyles` and `SFog`.
Look up entries by name. Only `SHeader` uses compression 0; decode each
other entry separately with SPCK compression 2 before interpreting it.
These are observations from the extracted maps and static analysis of the
[selected DLLs](../RE-IMPROVEMENT.md), without runtime testing. Addresses
beginning with `20` refer to RendOGL and `10` to ShineEng.

The [ShineMap guide](../ShineMap.md#compiling-your-level) describes
three compiler stages: `+bsp` builds geometry, `+vis` calculates visibility
and `+light` bakes lighting. The last two can run independently. A lit
level can therefore lack `SVisibility`, as `leonova.slv` does. The guide's
`-onlyobj` is spelled `-onlyobjs` in this [compiler](../ShineMap-compiler.md)
at `00463390`. It allows object changes without rebuilding geometry or visibility.

Compiler addresses (`004…`) below are from static analysis of
`ShineTools_extract_hineT/ShineMap.exe`, SHA-256
`de64f7d6fa57af0334c9e018584a3d690aeffa571025c70e199c91dcb009d6f0`.
This build checks for version **50** at `0044c327` and writes it at
`0044c5f5`. Its writer passes the texture, surface, fog and model arrays
at `0044c8d6`, `0044c936`, `0044c9ee` and `0044cb6a`. The v51 layout
was recovered from the loader and two files. The separate Ghidra import
`/ShineMap_v51.exe` writes v51 levels in controlled tests. See the
[compiler baselines](../ShineMap-compiler.md) for hashes and paths.

## Geometry

Positions are Z-up. The following strides are in bytes. Integer fields are
`i32` unless marked otherwise. Check that each array length is a multiple of
its stride and that referenced ranges fit the target arrays.

| Entry | Stride | Fields at byte offsets |
|---|---:|---|
| `STexInfo` | 76 (v50), 104 (v51) | `+0` two `f32[4]` projection vectors, `+32` flags, `+36` value (see below), `+40` NUL-terminated material name |
| `SVertexes` | 44 | `+0` XYZ, `+12` texture UV, `+20` lightmap UV, `+28` normal XYZ (all `f32`), `+40` four color bytes |
| `SIndexes` | 4 | Surface-local vertex index |
| `SSurfaces` | 136 | See [Surfaces](#surfaces) |
| `SLeafFaces` | 4 | Index into `SSurfaces` |
| `SModels` | 56 | `+0/+12/+24` min, max and origin (`f32[3]` each), `+36` head node, `+40/+44` first surface/count, `+48/+52` first brush/count |

`20010150` expands v50 to v51 records and uses the vectors, flags and
name. The v50 name occupies 32 bytes. `+72` is a signed **next
`STexInfo` index**. `004345a0` reads a linked name at `+44` of the
[STX entry header](STX.md#13-texture-entry-header-108-bytes--0x6c).
`004348f0` substitutes that name into a copy of the input, recursively
resolves it and stores the result at `00434c93`, or `-1` at `00434cb3`
when unavailable. All 158,860 sampled v50 records have `-1`. The v51
name region spans 64 bytes; do not read a link at `+72` there.

`+36` is the integer light value. `0042f570` merges effector flags,
defaults a zero value to 200 when `Light` is set and can import the
effector's `SurfLight` (`00443230`, float at effector `+0x2114`).
`00437e20` uses this value when creating surface lights. Preserve the
compiled value: `flare5` has both 100 and 3000 in maps.

All 3,132 records with bit `0x1` have nonzero values. Of the other 204
nonzero values, six are `LampFlareN90` with flags zero and value 200.
The other 198 have flags `0x4` and **all** equal the truncated Euclidean
length of worldspawn `skycolor` RGB. `0043a640` reads `skycolor`
separately from `suncolor` and can fall back to `SurfLight × SurfColor`.
`00437ebd`–`00437ef0` computes the square root of the sum of squares,
converts to integer and stores it at `+36` for a nonzero sky vector.

Resolve texture names through [SES](SES.md) or an archive/entry in
[STX](STX.md).

### Brush contents and face flags

The [guide](../ShineMap.md#brush-and-surface-flags) describes the effects.
The bundled QuArK `quarksnapshot_20000925/addons/DataShine.qrk` supplies
numeric masks (`Contents`, `Flags` and `Value`, lines 89–351). Its `X`
prefix introduces a **decimal** number. These tables translate the editor
definitions to hex. Some options only affect compilation or go unused in
the 31 maps. The same bit can mean different things in the two columns.

| Mask | Brush `Contents` (`SBrushes +8`) | Face `Flags` (`STexInfo +32`) |
|---|---|---|
| `0x1` | Solid (collision data) | Light |
| `0x2` | Window | Slick |
| `0x4` | | Sky |
| `0x8` | Lava | Warping |
| `0x10` | Slime | Trans |
| `0x20` | Water | Split |
| `0x40` | Mist | Flowing |
| `0x80` | Fog | Nodraw |
| `0x100` | Curved | Hint |
| `0x200` | | Skip |
| `0x400` | | Fog surface (compiler) |
| `0x800` | | Mirror |
| `0x1000` | | Portal |
| `0x2000` | | Curve Patch 2 |
| `0x4000` | | Curve Patch 3 |
| `0x8000` | AreaPortal | Curve Cap In |
| `0x10000` | PlayerClip | Cull Back |
| `0x20000` | MonsterClip | Cull Twosided |
| `0x40000` | Environment (EAX) | Curve Cap Out |
| `0x80000` | Current 90 | Curve Invisible |
| `0x100000` | Current 180 | Curve Matrix Inverse |
| `0x200000` | Current 270 | NoLightmap (compiler) |
| `0x400000` | Current Up | |
| `0x800000` | | TransHole (compiler) |
| `0x01000000` | Origin | No fall damage (native simulation) |
| `0x02000000` | Body (runtime) | Conditional trace skip (`SURF_SKIP_NON_PLAYER_TRACE` in Ghidra) |
| `0x08000000` | Detail | |
| `0x10000000` | Translucent (compiler-derived) | |
| `0x20000000` | Ladder | |
| `0x40000000` | No Reper Points (bot navigation) | |

Despite its placement under face flags in the guide, `PlayerClip` is
an editor **contents** bit. A barrier can combine it with `Nodraw` and
`Trans` on its faces. `Nodraw` alone can still seal the world. The guide
excludes Detail and Curved brushes from PVS construction. Preserve bits
the editor does not name: the observed OR masks are `0x780100eb` for
brushes and `0x02bfed97` for texture info. In particular, compiled fog
brushes combine Mist, Fog, Detail and `0x10000000`.

The compiler derives some bits from others:

- `0042f1c0` combines the sides' flags. `Trans` adds `0x18000000`
  (Detail and translucent) and changes Solid to Window if present.
- `00443230` maps `TransHole` and `NoLightmap` to effector surface
  flags. `0042f570` merges those flags into `STexInfo`. `FogOnly`
  adds `0x200410` (NoLightmap, fog surface and Trans); the fog surface
  bit adds Fog and Detail to brush contents.
- `00432234` bypasses lightmap allocation for `NoLightmap`. Across all
  121,757 faces and patches the bit matches page `-1` exactly (5,272
  records). Kinds 3 and 4 also have page `-1` without needing this bit.

`WorldClipBoxTraceToBrush` (`10129e2e`–`10129e46`) checks the selected
brush side's runtime surface flags at `+0x24` (disk `STexInfo +32`).
If the tracer word at `+0x1e0` is zero and `0x02000000` is set, the
function returns at `1012a16f` without recording the candidate hit.
Otherwise `TransHole` can trigger the alpha-mask collision test
(`10129e56`). The client and server trace paths at `1001230f`,
`10059adb` and `1005a7ae` set this word (`103a9b48`) to the result of
`content_mask == 0x02010103`. That is an exact player movement mask
comparison, independent of the entity class.

The conditional skip bit occurs on 9,666 texture records,
9,654 of which also have `Nodraw`. It affects 6,117 brush sides on 914
brushes; 149 of these brushes have a mixture of flagged and unflagged
sides. Check the hit side individually. Only four `SSurfaces` reference a record
with this bit: `Celestial.slv` faces 619–620 (`FireCtfBlueN01`) and
711–712 (`FireCtfRedN01`). Do not treat it as another `Nodraw` bit.
The similarly valued constant at `004436b0` writes effector `+0x54`;
the surface flags merged at `0042f5ae` come from `+0x50`.

### Models

`SObjects` is ASCII in all samples, with LF line endings and one final NUL.
Each entity has braces on separate lines surrounding quoted `"key" "value"`
pairs. Locate `classname` by key; it can come last. `worldspawn` holds
map settings. An entity's `model` value such as `*1` selects an inline
model by index; model zero is the world. The surface range directly indexes
`SSurfaces` and the model ranges cover that array in order without gaps.
`200123b0` expands bounds by one unit on each side and skips
the last two words. The compiler confirms their meaning: `00435160`
records the current surface and brush counts at `+40/+48` before
`00435080` emits brushes. `004355c0` stores the head node and the two
count deltas at `+44/+52`. Brush ranges partition `SBrushes` exactly
in model order on every map, including two empty ranges.
All world heads are 0; all 451 inline heads are negative leaf references
(same encoding as node children; see `10127d50`).

[ShineMap's model example](../ShineMap.md#adding-models-and-effects-to-a-map)
embeds `.smd` geometry during compilation. The eight maps with kind 3
surfaces are exactly the eight with `map_model` entities. `Cross.slv`
also contains the guide's spelling `mapmodel`. One entity need not mean
one mesh: `rng.slv` has four `map_model` entries and 91 kind 3 surfaces.
Use the compiled geometry for these meshes; loading an extra copy from
the entity can duplicate it. The guide's `clietneffect` example also
differs from shipped data: 157 entities use `client_effect`. Of these,
156 have `clefname`; one in `Refinery.SLV` has `"texname" "smoken01"`
instead. Whether the engine accepts that key is unverified.

### Surfaces

`20010d30` dispatches on `+8`. Every record occupies 136 bytes.
The [effector specification](../ShineMap.md#effector-script-specification-v120)
calls the corresponding render elements `PolyMesh`, `CurveMesh`, `TriMesh`
and `ClientEffect`. Its separate `ModelMesh` describes a model surface.

| Offset | Meaning |
|---|---|
| `+0/+4/+8` | `STexInfo` index, `SFog` index (`-1` absent), kind |
| `+12/+16/+20/+24` | First vertex, vertex count, first index, index count |
| `+28/+32/+36/+40` | Alternate geometry, same four fields; `+40 == 0` disables it |
| `+44` | `SLighting` page; `-1` for no page in these files |
| `+48/+52/+56/+60` | Page rectangle X, Y, width, height in texels; all zero on records without a page |
| `+64/+76/+88/+100` | Four `f32[3]` vectors, interpreted by kind below |
| `+112/+116` | Count, then first record in `SLStyles`; ignore first when count ≤ 0 |
| `+120` | Texture UVs already normalized when nonzero. Sets bit 0 at runtime surface offset 20. Observed 1 for kinds 1–3, 0 for 4 |
| `+124` | `SPlanes` index for faces; zero on the other kinds observed |
| `+128/+132` | Kind-specific pair below |

For either indexed range, take consecutive triples from `SIndexes`.
Each index must be less than the selected vertex count; add the selected
first vertex to address `SVertexes`. Both ranges passed these checks
throughout the corpus. In surface order, primary then alternate, the
nonempty spans partition both arrays exactly. Vertex byte `+43` is 255
on all 603,000 primary vertices and 0 on all 40,242 alternate vertices.
Do not discard the alternate mesh based on that byte.

`004396f0` dispatches indexed geometry and patches to `00439300` and
`004394c0`. Their triangle/quad builders pass the surface to `00438b40`.
When `+120` is zero, it divides each vertex's texture S and T by texture
width and height respectively before solving the projection. Nonzero
skips the division. This establishes the compiler's use of the flag;
the sampled geometry never exercises the zero branch.

1. **Face** (119,535). `+100` matches the indexed plane normal on every
   face. `+128` is zero or an effect link (all 1,098 nonzero links point
   to kind 4); `+132` is zero. 3,197 faces include alternate tessellation.
   With an alternate, the loader uses it for unfogged faces. For fogged
   faces it uses the primary if `r_FogNoTess` is set and the material
   lacks an explicit tessellation size, otherwise the alternate. Disabling
   fog can suppress fog-only faces or select primary geometry.
2. **Quadratic Bézier patch** (2,222). `+128/+132` give width and height;
   their product equals the vertex count. Read rows of control points,
   advancing by two points between adjacent 3×3 spans. Index count is
   zero. `+76/+88` give bounds used for midpoint and radius; the other
   vectors are zero in these files.
3. **World model / triangle mesh** (199). `+64` center, `+76/+88` bounds,
   `+100` scalar copied to the runtime radius. Its stored value matches
   the **full diagonal** of the box in all 199 examples. `+104/+108`
   and `+128/+132` are zero. These meshes have no lightmap page.
4. **Material effect** (1,233). Both geometry counts are zero. See below
   for the Flare interpretation.

For lightmapped faces, `+64/+76/+88` hold a world origin `O` and world
steps `U,V` per texel. `00431b60` allocates the rectangle, projects
vertices, adds the page offset and half a texel, and divides by 128
(`00431f1e`–`00431f5a`). `0042a249` onward copies the page, rectangle
and basis into the disk face. With stored lightmap UV `(u,v)` and
rectangle origin `(x,y)`, the approximate inverse is:

```
position ≈ O + (128*u - x - 0.5)*U + (128*v - y - 0.5)*V
```

The maximum vertex error per face is below 0.1 world units for 114,203
of 114,615 lightmapped faces and below 1 for all. Use the actual vertices
for geometry. Example: `enter.SLV` vertex 482 has UV `(0.98046875,
0.84765625)` in rectangle `(124,108,2,2)`, giving `O + U` =
`(-312,-432,528)`.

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

The [Flare settings](../ShineMap.md#params) describe placement at the
face center plus `Offset` along the normal. All 1,098 linked emitters
lie approximately one unit in front of their face plane. Do not apply
that offset again. `RgbStyle` can use texture average, white, fixed RGB
or a nearby light's style. The 135 unlinked kind 4 records match the 135
`map_effect` entities exactly within each map: compare the material with
`clefname` case-insensitively and round `origin` components to `f32`.
Keep those separate from `client_effect` entities.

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

All 36,353 brushes have 6–36 sides. Their ranges partition `SBrushSides`
in order. The first six normals are always `-X,+X,-Y,+Y,-Z,+Z`; test
any remaining planes as well for the actual convex shape. Negative
texture indices select a fallback (`20012250`).

Plane types 0–2 are axial X/Y/Z (either sign); types 3–5 indicate a
largest absolute normal component X/Y/Z in the samples. For
`dot(normal, point) - distance >= 0` take child 0, otherwise child 1
(`10128660`). Follow nonnegative children into `SNodes`; negative child `c` selects leaf
`-1-c`. Leaf face and brush ranges address the two **indirection arrays**.
`20011ba0` and `1012a37f` use signed 16-bit leaf brush fields. Cluster
`-1` returns leaf contents directly in `101298c0`. The basic solid bits
are `0x10003`; [player movement](../PHYSICS-RE.md) tests `0x02010103`.
Lava, slime, water and ladder bits are `0x8`, `0x10`, `0x20` and
`0x20000000`. See [patch collision](../PATCH-COLLISION-RE.md).

### Visibility

Areas and clusters are separate. Area count is one plus the highest leaf
area. The engine builds area connections at runtime (`10128080`,
`10128200`); area `-1` gives an all-ones area mask (`10127f20`).
The guide describes a `func_door` targeting an `areaportal` by
`targetname` to control visibility when the door opens or closes.
No sampled `SBrushes` record has the editor's AreaPortal bit set.

`SVisibility` occurs in 30 levels. An `i32` cluster count N precedes N pairs
of `i32` offsets. At `4 + 8*c` and `8 + 8*c` are the potentially visible
and hearable sets (PVS/PHS) for cluster `c`, relative to the start of
the decoded lump. Expand each row to `ceil(N/8)` bytes: nonzero
bytes are literals, zero followed by a count emits that many zero bytes.
Reject truncated pairs, zero counts and overruns. Test target `t` with
`row[t >> 3] & (1 << (t & 7))`. All 28,186 cluster pairs decode to the
expected lengths, include themselves and have PVS contained in PHS.
All 28,186 PHS rows match the union of the original PVS rows selected
by the source cluster's PVS (`00436ee0`).
For cluster `-1` or missing visibility (`leonova.slv`), use all ones
(`200130a0`, `20013120`, `20013190`); derive N from maximum leaf cluster
plus one.

## Lighting and fog

### Lightmaps

`SLighting` contains consecutive 128 × 128 RGB pages (49,152 bytes each).
Texel `(x,y)` on page `p` starts at `3*((p*128+y)*128+x)`.
`SLStyles` and `SLStyleData` occur together except in `ruiner.slv` and
`prayer.slv`. Each 24-byte style record holds six `i32`s: style ID,
destination X/Y, width, height and **byte** offset into `SLStyleData`.
Read `3*width*height` tightly packed RGB bytes there. The destination
page comes from the referring surface. The loader allocates separate
source atlas coordinates and can swap red/blue (`20010890`, `2005fbe0`).

Across all maps, surface ranges consume `SLStyles` in order, and the
style data spans consume `SLStyleData` in order without gaps or padding.
All 111,137 referenced style rectangles fit their surface rectangles;
42,929 cover only part of one. IDs range from 1 to 223. `blade.slv`
surface 3015 references 98 records. `200460b0` iterates the count at
`+112` to check for style changes.
Style IDs strictly increase within each sampled surface. The compiler
at `0043c3e2` crops to nonzero float samples before truncating RGB to bytes.
Of 111,137 rectangles, 40,322 have at least one all-black edge after
packing, including 9,173 entirely black rectangles. Keep these records.
The [client light style definitions](../ShineMap.md#system-effectors)
hold the time-varying intensity or RGB samples in `ValueString`.
`SLStyleData` stores the spatial contribution for each rectangle.

### Light grid

`SGridPoints` has no dimension header. For each axis with spacing `s`
from `(64,64,128)`, compute `lo = ceil((worldMin-1)/s)` and
`hi = floor((worldMax+1)/s)` using model zero's disk bounds. The first
coordinate is `lo*s`, count `hi-lo+1` (`200123b0`, `2000fca0`). X varies
fastest: byte offset `8*(x + nx*(y + ny*z))` for zero-based grid indices.
`enter.SLV` has `30 × 56 × 10` samples (134,400 bytes). The v50 compiler
at `0043d0e0` snaps the disk bounds directly, without the renderer's
expansion. This gives the same dimensions on all 31 maps, but can
drop an outer sample when the disk bounds lie within one unit of it.

Each sample has ambient RGB at `+0`, direct RGB at `+3`, polar angle at
`+6` and azimuth at `+7`, all bytes. `20049420` skips black ambient
samples. Convert both angles by `2π/256` radians per unit; direction is
`(cos(azimuth)*sin(polar), sin(azimuth)*sin(polar), cos(polar))`.
The [compiler](../ShineMap-compiler.md#grid-samples) uses approximately
`255/(2π)` when encoding nonaxial directions (`0043d09f`, `0043d0ba`).
Keep the renderer's factor of 256 when reading.

### Fog

`SFog` has 45 records over 19 maps. Each 72-byte record has a 64-byte
effector name, `i32` brush index at `+64` and `i32` visible side at
`+68`. `0042e676` initializes it to `-1`. For a draw surface belonging
to the brush, the compiler takes the difference between the source side
pointer and the brush's first side pointer, divided by the **compiler**
side stride (108). It skips ordinals greater than 6, warns on multiple
visible sides and stores the last qualifying ordinal at `0042e7c9`.
On disk, use `SBrushSides[firstSide + ordinal]` for a valid ordinal.
The renderer's `2000f870` has no confirmed use of this field.
It selects `-Z` five times and `+Z` 40 times. All 45 referenced
brushes have contents `0x180000c0`. The [FogParms description](../ShineMap.md#params)
defines `Axis = 1` as bottom-to-top and `-1` as top-to-bottom. Matching
each name to the shipped SES gives **40/40** `+Z` sides with `Axis = 1`
and **5/5** `-Z` sides with `Axis = -1`. This is a correlation; the
compiler stores the side from geometry.
For distances `d0..d5`
from the brush's first six side planes, bounds are `(-d0,-d2,-d4)` to
`(d1,d3,d5)`. The effector supplies color and density. `20010d30` adds
one to the disk fog index so runtime zero means no fog.

Readers: [BSP and entities](../../src/renderer/formats/slv.rs),
[geometry](../../src/renderer/formats/slv_geometry.rs),
[lightmaps](../../src/renderer/formats/lightmap.rs),
[fog](../../src/frontend/map_view/types.rs).
