# Patch collision investigation

Static observations against the selected `Bin/` DLLs (SHA-256 identities in
`AGENTS.md`), not runtime observations:

- `RendOGL.dll:20010d30` builds a curve render element and calls
  `BuildPatchCollisionMesh` (`20034c20`) for kind-2 surfaces using the
  original control points. The resulting mesh is stored at element offset
  `0x70`. The element's virtual methods at `20029ae0` and `20029b10`
  dispatch to `TracePatchCollisionFacets` (`20035260`) and
  `TestBoxAgainstPatchCollision` (`20035520`) respectively.
- Render subdivision (`CTess::mfTessCurve`, `2004d330`) passes the same
  receiver from `[ebp-0x18]` to vertex averaging, transposition, normal
  calculation and grid creation. When the grid is taller than it is wide,
  the final transpose also reverses each resulting row and the corresponding
  error sequence, preserving orientation.
- The render grid has a separate normal calculation. `2004d330` calls
  `ComputeCurveGridVertexNormals` (`2004cc80`) on a grid with a 65-vertex
  row stride. Each axis wraps if all corresponding endpoint pairs are at
  most one unit apart. For each of eight directions (`200a58c0`), the
  routine searches up to three steps for a nonzero displacement. It sums
  normalized cross products of adjacent valid directions (next × current)
  and normalizes the sum, writing a zero normal if the sum vanishes.
- `BuildPatchCollisionMesh` validates odd dimensions of at least three, with a
  129-point limit per axis. `SubdividePatchCollisionGridRows` (`20032d10`)
  removes the middle control row when the curve midpoint differs from the chord
  midpoint by less than 16 units at every column; otherwise it inserts
  midpoint-interpolated rows and repeats. `20032fa0` removes neighboring rows
  within 0.1 per coordinate. The grid is transposed and processed again.
  Wrap detection and the decompiler's second-pass indexing require further
  verification. The Rust grid preparation is not DLL-oracle tested.
- `20033190` constructs planes, triangle or quad facets, border orientation,
  winding validation and bevels. `20035260` clips a moving box against facet
  planes; `20035520` tests a stationary box. The facet generator's large
  decompiler stack and shared globals require assembly-level verification.
- The stationary box test classifies each plane as negative, positive, or
  straddling by comparing the center's signed distance with the box projected
  radius. A facet hits when its surface plane is straddled and each border is
  straddled or on that border's stored interior side. It also optionally
  selects a contact plane; the test-only Rust model omits that output and the
  broad-phase mesh bounds check.
- `ShineEng.dll:1012a360` and `1012a490` iterate leaf brushes and separate
  leaf collision objects, filtering each by the trace contents mask and
  invoking vtable offsets `0x40` and `0x44`.
- `RendOGL.dll:20012600` traverses each leaf's `SLeafFaces`-derived surface
  pointers after material resolution. For each non-null element with bit 2 of
  its capability word at offset `+8`, it inserts the element into the leaf's
  collision-object list and sets element offsets `+0x18` and `+0x1c` to -1.
  The engine reads these as the visit marker and mask respectively. Curve
  elements are created with capability word 3 at `2004d0d0`; material
  resolution can delete an element before registration, so the exact material
  conditions still need recovery. Moving-submodel behavior remains unknown.
- `20027be0` clips a trace interval against a plane, using a 0.125-unit bias
  at entry and exit. It rejects a segment starting outside if its endpoint is
  at least 0.125 outside or is no closer to the plane. The native pure helper
  models this finite-input logic but has only synthetic tests.

ShineNative uses the grid preparation and stationary overlap classifier for
static world patches referenced by reachable BSP leaves. It constructs
triangular facets, not the original merged facets. The preview adds axial
bounding planes and edge/axis bevel candidates using the triangle itself as
the winding; the original first clips a winding against facet borders, and
its final back-plane and plane deduplication rules are not fully reproduced. Special
material-flag-4 elements and submodel surfaces are excluded pending recovery;
triangle border normals are normalized, consistent with the unit normals
constructed by `FindOrAddPatchPlaneFromTriangle` (`200345f0`). This makes the
fixed sweep bias independent of edge length, but does not reproduce original
border selection or bevel generation.
movement uses the approximate swept trace helper, with discrete substeps as a
fallback on trace failures.
The map-specific workaround has been removed. No DLL or interactive equivalence
is claimed. Further work: material-based element deletion, original facet
construction including exact bevel windings, one-sided swept traces, DLL-oracle comparison
and moving-submodel collision.
