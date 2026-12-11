# Patch collision investigation

Static observations against the selected `Bin/` DLLs (SHA-256 identities in
`AGENTS.md`), not runtime observations:

- `RendOGL.dll:20010d30` builds a curve render element and calls
  `BuildPatchCollisionMesh` (`20034c20`) for kind-2 surfaces using the
  original control points. The resulting mesh is stored at element offset
  `0x70`. The element's virtual methods at `20029ae0` and `20029b10`
  dispatch to `TracePatchCollisionFacets` (`20035260`) and
  `TestBoxAgainstPatchCollision` (`20035520`) respectively.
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
- `ShineEng.dll:1012a360` and `1012a490` iterate leaf brushes and separate
  leaf collision objects, filtering each by the trace contents mask and
  invoking vtable offsets `0x40` and `0x44`. How the objects and contents
  masks are assigned to leaves and moving submodels is not yet established.

The current native AF-specific triangle workaround is not a port of this
algorithm. Grid preparation is test-only; no general patch collision or DLL
equivalence is claimed. Next work: recover leaf registration and material
contents, facet construction including bevels, one-sided swept trace and
stationary overlap, then compare against a DLL oracle and test multiple maps
and moving submodels before replacing the workaround.
