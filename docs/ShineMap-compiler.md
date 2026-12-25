# ShineMap compiler: notes for a Rust port

Static analysis of `ShineTools_extract_hineT/ShineMap.exe`, SHA-256
`de64f7d6fa57af0334c9e018584a3d690aeffa571025c70e199c91dcb009d6f0`.
Addresses are PE32 virtual addresses, base `00400000`. Open `/ShineMap.exe`
in the `Hired team trial gold` Ghidra project. Names and types are recovered
interpretations. See the [authoring guide](ShineMap.md) for map semantics and
[SLV](file-formats/SLV.md) for disk records. This executable reads and writes
version 50. The producer of version 51 is unknown.

## Stage boundaries

Start at `00433470 RunShineMapCompiler`. Settings load at `00432e10`.
The BSP, VIS and LIGHT option parsers are `00432880`, `004370d0` and
`0043d2a0`. The dispatcher runs enabled passes in that order. VIS and
LIGHT reload the archive (`0044c260`) and write it back (`0044c5c0`).
Keep these boundaries independently testable.

* `+bsp`: load `.map`, assign inline model keys and switched light styles,
  initialize counters (`00434fe0`), compile world and inline models, then
  finalize planes and object text (`00435010`).
* `+bsp -onlyobjs`: at `00433ad0` read the existing SLV, reset object
  count, reload the map, reassign keys and styles, serialize `SObjects`
  (`0044d280`) and rewrite. Geometry changes can invalidate model references.
  The guide spells this switch `-onlyobj`; the parser string at `00463390`
  has the final `s`.
* `+vis`: `00437390 CompileVisibility` also needs the `.spt` portal file.
* `+light`: `0043d5e0 CompileLighting` parses compiled objects, resolves
  sky and sun, builds trace geometry and assigns inline origins before baking.

## Map input and geometry

`00430590 LoadMapFile` loops over `00430050 ParseMapObject`. Preserve line
boundaries, one-token pushback and `$include` in `00433e40 ReadScriptToken`.
`0042f6a0` reads `patchDef2` points in X-outer, Y-inner order and stores
XYZ/ST at `y * width + x`. `0042f9b0` reads three plane points, a material
and five texture parameters. Same-line trailing integers override the
material defaults. The scratch brush holds 300 sides.

`0042fcd0` checks duplicate, mirrored and degenerate planes. `00401480`
builds side windings by clipping a base polygon against other planes.
`0042f290` adds missing axial bevels and orders the leading sides.
`00434e40` assigns `*1`, `*2`, … to geometry objects after worldspawn.
`00434eb0` groups switched lights by target name, starting at style 32.

### World versus inline models

1. `00432650 CompileWorldModel` builds patch surfaces and collects structural
   faces (`0042c120`). Plane pairs have opposite orientations (`index ^ 1`);
   split faces use `index & ~1`. Plane lookup uses component tolerance
   `1e-5` and distance tolerance `0.01` (`0042edb0`, `0042ef30`).
2. `0042bfc0` builds the tree. `0042bc60` first tries the next 1024-unit
   boundary strictly inside X, then Y: `(floor(min / 1024) + 1) * 1024`.
   Otherwise score each distinct plane as `5 * (coplanar_count - crossings)
   + axial_bonus + priority`. Coplanar here means equal plane index.
   Axial bonus is 5. The first face for the plane supplies priority:
   flag `0x20` gives 100000, else `0x100` gives 1000, else zero.
   First highest score wins. Preserve linked-list traversal order.
   `0042bdc0` splits crossing windings at tolerance `0.1`.
3. Build portals (`00431230`), insert structural brushes (`00401fe0`)
   and flood from object origins (`00431410`). A missing usable seed can
   also fail the flood. On success or `-ignoreleak`, fill outside, clip
   sides, collect visible windings (`0042c1d0`), free the first tree and
   rebuild the BSP, portals and structural brush assignments.
4. On unignored failure, write `.lin` (`0042e8d0`). `-leaktest` calls
   termination with status **0**. Otherwise clip using the first tree and
   skip the `.spt` write at `0043274d`.
5. Number clusters, write eligible portals, flood areas, then add detail
   brushes, models and effects. Fog and T-junction repair are optional.
   Allocate lightmaps (`004320d0`) before filtering surfaces (`0042acd0`).
   `004327d0 CompileInlineModel` uses one synthetic leaf with copied brushes.
6. `004354b0` emits nodes in preorder. Leaf zero is reserved and child
   references encode leaves as `-1 - index`. `0042a1f0`, `00429f50`,
   `00429c30` and `00429de0` emit surface kinds 1 through 4 respectively.

### Ghidra types

The following `/ghidra-mcp` layouts describe live compiler memory. Sizes
and offsets are decimal bytes. Use indices into owned Rust collections
for linked records. Keep disk serialization explicit.

| Type | Size | Useful fields |
|---|---:|---|
| `MapKeyValue` | 12 | next, key, value |
| `MapObject` | 28 | origin 0, brushes 12, patches 16, properties 20, first draw surface 24 |
| `MapPatch` | 28 | width 8, height 12, vertices 16 |
| `MapBrush` | 72 | contents 12, detail 20, bounds 40/52, signed 16-bit count 64, sides 68 |
| `MapBrushSide` | 108 | plane 0, texture 4, original/visible winding 8/12, contents 20, flags 24 |
| `MapPlane` | 24 | normal 0, distance 12, type 16, hash link 20 |
| `BspSplitFace` | 20 | next, plane, priority, checked, winding |
| `BspBuildTree` | 112 | root 0, embedded outside node 4, bounds 88/100 |
| `BspBuildNode` | 84 | plane 0, children 40/44, cluster 56, area 60, flood depth 72, portals 80 |
| `BspBuildPortal` | 56 | split node 24, endpoints 28/32, links 36/40, winding 44 |
| `MapDrawSurface` | 136 | page 24, rectangle 28–40, vertex count/pointer 44/48, index count/pointer 52/56, vectors 60 |
| `VisPortal` | 60 | destination 16, center 20, radius 32, winding 36, status 40, bitsets 44/48/52, candidate count 56 |
| `VisCluster` | 520 | count 0, up to 128 outgoing portal pointers starting at 8 |

`MapDrawSurface` at `0049c478` and `SlvDiskSurface50` at `0729cf50`
both have stride 136. Their offsets differ: for example, the emitter
copies the page from 24 to 44. Fields with placeholder names remain open.

## Visibility and hearability

`00432580` writes `PRT1`, cluster count, portal count and winding records.
`00436990` creates two directed portals per polygon, reversing the winding
and plane for the reverse direction. Internal portal and cluster bitsets
round up to multiples of 64 bits. Keep their index spaces separate.

* `004362d0` computes facing bits and floods reachable candidates.
  `00436610` sorts by increasing candidate count unless `-nosort`.
  `-fast` uses reachable bits as final visibility.
* `004360c0` takes a sorted index. `00435d30` intersects candidate sets,
  using final bits for completed portals (status 2), coarse bits otherwise.
  It clips windings against planes and separators before recursing.
* `00436640` unions outgoing visibility, maps portal bits to destination
  clusters and includes self. Keep these original PVS rows immutable.
  `00436ee0` computes `PHS[c] = OR(PVS[t] for t in PVS[c])` in one pass.
  The diagnostic calls this PHA. Iterating to closure would change results.
* `0044bc80` compresses only `ceil(cluster_count / 8)` bytes per row;
  zero runs stop at 255. Write all PVS rows followed by all PHS rows
  after the count and offset pairs. The compiler reserves 4 MiB.

Corpus check: decoded the 30 shipped `SVisibility` lumps, recomputed all
28,186 hearability rows from PVS and compared the offsets with a sequential
read cursor. All rows and offsets matched, with no trailing bytes.
This checks the second pass independently of portal clipping.

## Lighting and parity tests

`00431910` packs rectangles in 128 skyline columns, choosing the leftmost
lowest fit. `004319c0` retries patch allocation on a fresh page.
`004377e0` budgets `0xc000` bytes per RGB page. `0043d180` scales world
`_color` by `ambient`, creates lights, then dispatches grid and surface jobs.
`00453250` calls each callback with one integer index. Large x86 stack
probes (`004536b0`) can produce spurious decompiler arguments; check the
pushes and caller cleanup, especially around face triangulation (`0042a360`).

`0043d0e0` uses model zero directly. For spacing `(64,64,128)` compute
`lo = ceil(min / s)`, `hi = floor(max / s)`, origin `lo*s`, count
`hi-lo+1`. The x87 rounding helpers use control words `0x1b3f` and
`0x173f` respectively. `0043c990` writes eight bytes per point, X fastest.
Test X bounds `[0.5, 128]`: the compiler starts at 64 with two samples;
the renderer's one-unit expansion starts at 0 with three. Shipped maps
do not distinguish these formulas.

For a Rust port, compare decoded records at each stage. Start with a
sealed room, a leak and an inline brush; then exercise equal-score splits,
fast versus full VIS and lightmap page rollover. The original executable
was not run for this pass. Exact clipping edge cases, lighting sample
weights and style packing still need differential tests before claiming
output parity.
