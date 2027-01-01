# ShineMap compiler: notes for a Rust port

Both PE32 compilers use image base `00400000`. Select the explicit project
path in `Hired team trial gold`: both imports report `ShineMap.exe` internally.

| Ghidra project path | Workspace executable | SHA-256 |
| --- | --- | --- |
| `/ShineMap_v50.exe` | `Shine-archive/tools/ShineTools_extracted/ShineMap.exe` | `de64f7d6fa57af0334c9e018584a3d690aeffa571025c70e199c91dcb009d6f0` |
| `/ShineMap_v51.exe` | `Bin/srad/ShineRadiant/ShineMap.exe` | `3d07660b6ff2bed62339d51d4eab8c3173e5e79d486fd9b25e2df6d6035dac02` |

Unless explicitly labeled, addresses and static findings below refer to
**v50**. `/ShineMap_v51.exe` now carries v50-matched symbols/structs plus
verified v51 reversals; see [v51 static differences](#shinemap-v51-differences)
below. Keep v50 and v51 progress inventories separate (`ShineMap_v50*` /
`shinemap_v50.json` and `ShineMap_v51*` / `shinemap_v51.json`). The older
`.cache/ghidra/ShineMap` snapshot contains the recovered v50 decompilation.
Versioned helper exports use separate `ShineMap_v50` and `ShineMap_v51`
directories. Names and types are recovered interpretations. See the
[authoring guide](ShineMap.md) for map semantics and [SLV](file-formats/SLV.md)
for disk records. Staged `+bsp` runs under Wine confirmed that the
ShineRadiant copy writes `SBSP` version 51.

## ShineMap v51 differences

Static comparison of `/ShineMap_v50.exe` (859 non-external functions) and
`/ShineMap_v51.exe` (1,042 non-external functions):

- **Matched base:** 731 / 859 v50 functions matched by normalized instruction
  hash, unique strings, anchor gaps and bigram similarity. 50 `/ghidra-mcp`
  structs (383 fields), 435 matched custom names, 444 high-confidence
  signatures and 37 consensus-mapped globals were applied to `/ShineMap_v51.exe`.
- **+28-byte texture/side record growth:** `MapBrushSide` grew from `0x6c`
  (108 B) to `0x88` (136 B) (`00401000` `AllocateMapBrush`, `00401110`
  `CopyMapBrush`). `STexInfo` grew from `0x4c` (76 B) to `0x68` (104 B)
  (`/ghidra-mcp/SlvDiskTextureInfo51`): the trailing name buffer grew from
  **36 bytes** (v50) to **64 bytes** (v51) at `+0x28` (`00438530`
  `FindOrCreateSlvTextureInfo`, max 32,768 entries). `00438270`
  `FindOrAddTexture` stores texture names in a `0x9c`-byte table at
  `01e04bd8` (max 1,024 entries).
- **Dual-version SLV loader & v51 writer:** `00467530`
  `ReadSlvArchive_v50_v51` accepts both `SBSP` version `50` (`0x32`) and `51`
  (`0x33`), upgrading `0x4c`-byte v50 `STexInfo` entries to `0x68` bytes on
  load. `00467980` `WriteSlvArchive_v51` writes `SBSP` version `51` (`0x33`);
  all lump record sizes match v50 except `STexInfo` (`0x68` vs `0x4c`).
- **Mixed contents handling:** `00430580` `ResolveBrushContentsFromSides`
  uses `0x88`-byte sides and `0x68`-byte `STexInfo`, warns on mixed
  `CONTENTS_DETAIL` (`0x8000000`) and `CONTENTS_STRUCTURAL` (`0x800`), and
  clears `0x8000000`.
- **Terrain system:** `00436de0` `LoadAlphaMap` (clamps alphamap values to
  `[0, layers-1]`, requires ≥2×2), `00436ed0` `CalcTerrainSize`,
  `00437cc0` `SetTerrainTextures` (resolves `common/terrain`, `%s_%d` and
  `%s_%dto%d` effectors, falling back to `common/white` when a polygon spans
  more than two layers), `00437bc0` `FindOrCreateTerrainCell` (`0x24`-byte
  cells at `01e04bc4`), `00437310` `AppendTerrainBrushSide`, and `00437070`
  `EmitTerrainDrawSurface` (allocates `MapDrawSurface` with `nIsMesh=1` and
  averages/normalizes shared vertex normals across cells).
- **Patches, lightmap atlas & v51 sampling algorithm:** `0042a0c0`
  `SubdivideMeshQuads` subdivides mesh quad grids up to `maxsize <= 128`.
  `004338d0` `AllocatePatchLightmap` calls `SubdivideBakeMesh`,
  `00429970` `CreateMeshFromPatch` and `SubdivideMeshQuads`, then packs
  into a `128x128` lightmap page. In `0043fb10` `TraceSurfaceLightmap`
  (`surfaceType == 2`), v51 repeats that subdivision and verifies
  `width/height` against `SlvSurface` (`"Patch lightmap miscount"`). Under
  `-extra`, it doubles both dimensions via `ResamplePatchLightingRows` +
  `TransposeBakeMesh` twice. Each texel samples from `position + normal`
  using the vertex normal and a 9-tap orthonormal jitter pattern to escape
  solids, then writes switched style spans (`SLStyles`/`SLStyleData`) via
  `00441f60`.
- **VIS hint portals, separators & merging:** `004349b0` `WritePortalFile`
  and `00434210` `WriteTreePortalRecords` write `SPRT1` with a 4-field
  header (`magic`, `clusters`, `portals`, `faces`) and a per-portal `hint`
  boolean (`0` or `1` from `BspBuildPortal+0x30`) after the two cluster
  IDs. `0043b7c0` `LoadPortalFile` reads that hint flag into
  `VisPortal+0x04` (both directed halves; max 31 vertices checked at
  `0043b7c0` after the 128 check); `VisPortal` grew from `0x3c` (60 B) to
  `0x4c` (76 B) and `VisCluster` grew from `0x208` (520 B) to `0x20c`
  (524 B, merged parent cluster index at `+4`). `0043cd40`
  `ParseVisibilityOptions` adds `-merge`, `-nopassage` and `-delprt`. `0043c330`
  `MergeVisLeaves` refuses to merge clusters separated by a hint portal
  (`VisPortal+0x04 != 0`); `0043c9a0` `MergeVisPortals` merges coplanar
  adjacent portals, bitwise-ORs their hint flags, and recomputes bounding
  spheres. `0043aa40` `FindPortalSeparators` computes separating planes
  (`Max seperators`); `0043b090` `ReportPassageMemory` logs passage stats.
- **LIGHT & new Volume Lighting (`VLIGHT`) pipeline:** `004433f0`
  `ParseLightingOptions` adds `-novertex`/`-novertexlighting`,
  `-nogrid`/`-nogridlighting`, `-nostitching`, `-nofilter`, `-accuratefilter`,
  `-nobackfaceculling`, `-tracelight`, `-radiosity <int>`, `-vol*` (4-char
  prefix) and `-new`. When `-vol*` or `-new` is passed with `+light` or
  `+rad*`, `00435a60` `RunShineMapCompiler` routes the lighting stage to the
  new **Volume Lighting** engine (`ShineMap - VLIGHT`, `00466100`
  `CompileVolumeLighting`) instead of the v50 raytraced `CompileLighting`
  (`004437f0`):
  - `00465c00` `LoadVolumeLightPortals` reads the 4-field portal header and
    hint state; `0045c400` `LinkVolumeLightSurfaces` builds facets;
    `00463ea0`/`00464970`/`00465150` create object, surface/flare and sky
    lights; `00463ce0` `RunVolumeLightingPasses` runs `FloodLight`
    (`00463820`), `g_nRadiosityBounces` (`-radiosity <int>`) passes of
    `SurfaceRadiosity` (`00463990`), `0045ea80` `StoreVolumeLightmaps`, and
    `00463900` `DoForcedTraceLight` fallback to `TraceSurfaceLightmap`.
  - Flag effects: `-nostitching` (`037a8bac`) skips the stitching helper in
    `0045cf40` `CalcVisibleLightmapPixelArea`; `-nofilter` (`037a8bb0`) and
    `-accuratefilter` (`037a8bb8`) control filtering in `0045ec40`
    `FilterVolumeLightmapSample`; `-nobackfaceculling` (`037a8bb4`) disables
    backface culling in `00461970`; `-tracelight` (`037a8bbc`) forces
    `TraceSurfaceLightmap` in `00463900` and gates `0045f3d0`
    `LightSurfaceWithVolume`.
  - Legacy raytraced path: `004432a0` `BakeWorldLighting` applies
    worldspawn `_color * ambient`, logs ambient and max light style, and
    dispatches `TraceWorldGridPoints` (`0043e6c0`) and `TraceSurfaceLightmap`
    (`0043fb10`). `004431d0` `BakeWorldLighting_Secondary` (called by
    `CompileVolumeLighting`) dispatches `VertexLighting` and
    `MapModelsLighting`.
- **BSP `-showseams` flag:** `00434ce0` `ParseBspOptions` adds `-showseams`
  (`01e022e4`), printing `"Showing seams on terrain."` and read in
  `00437cc0` `SetTerrainTextures`.
- **Other additions:** Procedural trees are parsed as a `Tree`
  `ClientEffect` in Effector files (`0044d590` `ParseClientEffect`,
  `0044d040` `ParseTreeClientEffect`, `00446ff0` `BuildProcTreeBranches`
  from `ProcTree/Branches.cpp`). `CModelMD3::mfLoad` (`004504c0`,
  `Md3Model.cpp`) is linked in with zero callers (dead code). JPEG decoding
  (`00444d50` `CImageJpeg::CImageJpeg_DecodeBuffer`, called by `00444b50`
  `DecodeImageBuffer`) switched to Intel JPEG Library (`ijl15.dll`:
  `ijlInit`/`ijlRead`/`ijlFree`). Debug helpers: `00402330`
  `WriteDebugMapFile` (`worldspawn`, `notexture`) and `00432550`
  `ExpandBrushesForDebug` (expands brush planes outward by
  `16 * (|nx|+|ny|+|nz|)`, writes `expanded.map`, and aborts). Also linked in
  is skeletal animation / `SMA` file loading (`004554f0`–`004595d0`:
  `MAHeader`, `MAActions`, `MABones`, `MAKeyFrames`, `MABoneNames`,
  `MAParams`, `MAAliases`, `MAAliasGroups`).

## Winding geometry

The two compilers share the polygon routines in
[`winding.inl`](../decomp/src/ShineMap/winding.inl). `AllocateWinding`
(`0044fe50` / v51 `0046bbd0`) zeroes a count and space for the requested
XYZ triples. Only single-worker builds update the allocation counters.
`FreeWinding` checks and writes `0xdeaddead` before releasing storage.
The v50 diagnostic literally says `sfreed a sfreed winding`.

`CheckWindingTiny` (`0044ff10` / `0046bc90`) requires three edges strictly
longer than 0.2 to escape rejection, counting the closing edge.
`CheckWindingHuge` accepts coordinates at both ±32768 limits.
`ComputeWindingPlane` uses `(p2 - p0) × (p1 - p0)` and clears a zero-length
normal. `ComputeWindingArea` (`004500f0` / `0046be70`) sums unsigned
triangle areas in a fan around `p0`. Its result is in x87 ST(0); the v50
decompiler's apparent EAX pointer misses the entire calculation.
`ClassifyWindingAgainstPlane` (`00450fa0` / `0046cd20`) uses a ±0.1
coplanar band and returns −2 on seeing points on both sides.

`ComputeBrushVolume` (`00401260` / `004012a0`) takes the first point of the
first available winding as the common apex. It sums face area times signed
height and divides by three. `BuildBrushWindings` (`00401480` / `004014c0`)
clips against flipped planes with zero epsilon, skipping the current side,
its opposite and sides with either flag at `+0x24` or `+0x28` set.

## BSP area flooding

`AllocateBspTree` (`0042bc30` / `0042d1f0`) embeds the outside node between
the root pointer and the bounds. The node grows from 84 to 104 bytes in
v51, moving the tree bounds and increasing the allocation from 112 to 132
bytes. In v51 `SplitNodePortals` (`00432cb0`) counts discarded tiny
windings on both endpoints and saves the first rejected winding's first
point. The structural and detail passes (`00401fe0` and `00402140` /
v51 `00402070` and `004021d0`) filter copies of the object's brushes.
When a copy reaches any leaf, the pass marks every original side that
has a winding. `FilterBrushIntoTreeRecursive` (`00401ef0` / `00401f80`) links all
brush fragments into leaves. Detail fragments leave opacity and areaportal
state alone; solid structural fragments clear the areaportal flag and set
opacity. `FloodBspAreas` (`00431780` / `004336a0`) takes the tree and starts
at its root. `FloodAreaNodeRecursive` (`00431640` / `00433560`) stops at
areaportals, recording up to two distinct area numbers on the original
brush. A third distinct area triggers a warning. Ordinary leaves must
have a cluster and an unassigned area. The separate leak flood uses depth
and opacity to decide whether to visit a leaf.

## Rust CLI

The [ShineMap package](../shinemap/src/main.rs) uses only the standard
library. From the repository root:

```sh
cargo test --locked -p shinemap
cargo build --locked --release --bin ShineMap
cargo run --locked --bin ShineMap -- --check shinemap/tests/fixtures/brush.map
cargo run --locked --bin ShineMap -- --check-geometry shinemap/tests/fixtures/brush.map
cargo run --locked --bin ShineMap -- --dry-run +bsp +vis -fast +light -extrawide "Test Room.map"
```

`--dry-run` is a Rust-only preview of stage order and options. It accepts a
single trailing map name or path, preserves its spelling and reads only
an explicitly supplied INI file. Use `--help` for the supported subset. The compiler
requires explicit stages, rejects duplicate stages by default and rejects
misplaced options (exit 2). Compilation errors return exit 1.

With `--legacy-bugs`, repeated stage names resume the stage's previous
options. Each stage runs once in BSP, VIS, LIGHT order. Both Wine versions
reported point scaling of 45000 for `+light -point 2 +light -point 3`
and `+light -point 6`, versus 22500 for `+light -point 3`. Legacy v50
requires whole stage names (`+bsp`, `+vis`, `+light`, case insensitive);
v51 also accepts `+vis` and `+rad` prefixes (`00433470`, `00435a60`).
All 24 repeated-stage and control builds matched every decoded Wine
entry. Reapplying the unchanged MAPs with `--legacy-bugs +bsp -onlyobjs`
preserved all 24 original archives byte for byte. Object updates read
the version from the input SLV; omit `--format`.

The cached BSP, VIS and LIGHT option parsers reference 19, 7 and 10
switch spellings in v50 (`00432880`, `004370d0`, `0043d2a0`) and 21,
10 and 27 in v51 (`00434ce0`, `0043cd40`, `004433f0`). The CLI accepts
each in its corresponding stage and version. This checks recognition;
some switches affect only diagnostics, and combinations can have
additional restrictions.

### Stage settings

```sh
ShineMap --ini ShineMap.ini --dry-run +bsp +vis +light room.map
ShineMap --ini ShineMap.ini --textures ../Data/Textures --output room.slv +bsp +vis +light -point 1.5 -area 0.75 room.map
```

With `--ini` and a bare map stem, `[Directories] MapsPath` locates
`<stem>.map`, `SlvPath` locates `<stem>.slv`, `TempPath` locates
`<stem>.spt`, and `TexturesPath` supplies the texture directory.
`EffectorsPath` and `ModelsPath` can point to separate SES and SMD
directories. When omitted, they use installed `../Data/Effectors` and
`../Data/Models` independently of `TexturesPath`. With an explicit
`--textures` root, omitted directories use its siblings. Relative
directories use the INI's parent; both slash styles work. Explicit file
paths bypass stem resolution. Explicit `--textures`, `--from` and
`--output` take priority. Outputs must be fresh. For example:

```sh
ShineMap --ini ShineMap.ini +bsp -tmpout room
ShineMap --ini ShineMap.ini +vis -tmpin -delprt room
```

This writes the BSP to the system temporary directory and the portal
file to `TempPath`, then reads both and writes the visible level to
`SlvPath`. `-delprt` removes the input `.spt` only after successful
standalone output. Portable combined builds with `-delprt` keep portals
in memory. With `--legacy-bugs`, omit `-delprt` when running v51 volume
LIGHT after VIS. Original VIS deletes the `.spt` before volume LIGHT
opens it, so even `-vol -tracelight` fails at `LoadPortals`. Rust keeps
the BSP and VIS diagnostics but does not publish the incomplete level.
This also applies to standalone `--from base.slv +vis -delprt +light
-vol room.spt`. Rust retains both inputs on failure. In a three-cluster
Wine test, the partial SLV left by all three failures (volume, traced
volume and one bounce) was byte-identical to VIS alone with `-delprt`.
An unsealed BSP with a flood seed writes `<stem>.lin` under `TempPath`
instead of `.spt`, including when `-leaktest` stops the build. With
`+bsp -onlyobjs`, a bare stem resolves both the source MAP and the base
SLV; use `--output` to keep the edited archive separate.
With `--legacy-bugs`, `-onlyobjs` also accepts `-nofog`, `-notjunc`,
`-leaktest`, `-ignoreleak` and, in v51, `-showseams`. Object edits skip
the corresponding geometry passes. Both originals delete an existing
portal file on these edits; Rust preserves it.

Both original executables default to `Maps` for source maps, `../Data/Maps`
for compiled levels, and `TempShineMap` for sidecars. A bare stem with
`--ini` uses these defaults even with no `[Directories]` section. The
compiler creates the portal directory as needed. It looks for installed
assets in `../Data/{Textures,Effectors,Models}` and allows builds without
those directories when the map needs no external assets.

`--ini` reads up to 1 MiB. Sections and keys are case-insensitive, `;`
starts a comment, and booleans accept yes/no, true/false, on/off or integers.
The original boolean readers (`004333a0` / `00435990`) translate those
words to `"1"` or `"0"` before integer conversion. Other strings go
straight to the integer converter. A missing key writes zero. v50 uses
the INI object at `097d4f68`; v51 loads its pointer from `0b07b470`.
The portable reader strips a UTF-8 BOM. In `--legacy-bugs` mode a BOM
before the first `[` hides that section; later headers still work.
Both original compilers and `--legacy-bugs` skip a header line missing
its closing `]`. The preceding section remains active. For example,
`[LIGHT` alone leaves `LMResolution` at its default, but `[LIGHT]`
followed by `[broken` still accepts `LMResolution=8` on the next line.
An empty `[]` ends the previous section. Portable mode reports the
line number of an unterminated header.
With `--legacy-bugs`, only a leading `;` after optional whitespace starts
a comment. Inline semicolons stay in the value. In both original compilers
`Extra=yes ; note` disables extra sampling while `Extra=1 ; note` enables
it because the integer converter accepts a prefix. Eighteen Wine runs
checked `Extra`, `NoFog` and `NoWater` against the compiler logs.
Legacy mode also follows the original switch comparisons. Both BSP
parsers (`00432880` / `00434ce0`) and v50 VIS and LIGHT require lowercase
options. v51 VIS and LIGHT accept mixed case (`0043cd40`, `004433f0`).
Stage names such as `+BSP` work in both versions. In legacy mode `-draw`
requires v50; `-showseams`, `-delprt`, `-merge`, `-nopassage` and
`-notracetrees` require v51. Legacy v50 also rejects v51 LIGHT options
even when they would have no effect, such as `-radiosity 0` without
`-vol`. Both versions accept `-dump`. The portable CLI retains its existing aliases.
By default invalid numeric settings report their line number. With
`--legacy-bugs`, INI numbers and numeric stage switches use the original
decimal prefix: `8px` is
8, `1.5e+0units` is 1.5, and a missing numeric prefix yields zero.
This also applies to booleans after checking the named values. Nonfinite
scales remain errors. The suffixed, clean and default BSP/LIGHT builds
matched all 96 decoded records across v50 and v51 under Wine.
The [reader](../shinemap/src/ini.rs) applies these settings to selected passes:

| Section | Supported keys |
| --- | --- |
| BSP | `FogTess`, `NoFog`, `NoTJunctions`, `NoWater`, `Verbose` |
| VIS | `Fast`, `NoSort`, `TestLevel`, `Verbose`; v51: `Merge`, `NoPassage` |
| LIGHT | `LMResolution`, `Extra`, `ExtraWide`, `ScalePointLight`, `ScaleAreaLight`; v51: `NoFlareLights`, `StylesMin`, `NoTraceTrees` |

`TestLevel` is validated but has no observed effect on portal flow.
In v51, `NoTraceTrees` or `+light -notracetrees` disables procedural
tree shadows while retaining BSP leaf references. Classic v51 `+light -dump` prints
the occlusion mask before filling holes, once per populated style. Each
line is one row of samples (`1` blocked, `0` open), in surface order.
The room with one point light produced 486 open samples in both compilers.

Explicit switches remain enabled. `ExtraWide` needs `Extra` or `-extra`;
the single `-extrawide` switch enables both. The INI light multipliers
apply first, then each `-point` and `-area` factor in command-line order,
rounding the running power scale to single precision after each multiplication.
Both versions start at 7500 for point lights and 0.25 for area lights.
INI factors are floats; CLI factors retain double precision through the
multiply (`0043d400`, `004434b8`). With INI `.7` and CLI `-point .5
-point 1.3`, a light of 80 has power 273000. Rounding the factors first
would yield 272999. All 32 point and area scale probes matched every
decoded Wine record. A zero INI scale leaves the default
unchanged; a zero CLI multiplier disables that source contribution.
`LMResolution` controls planar sample spacing in world units. The default
is 16. Zero retains the default; other values truncate to integers and
clamp to 2–64. A positive SES `ShineMap/LMRes` overrides this per material.
This LIGHT setting also applies to BSP-only builds. Rebuild BSP to change
the atlas layout. Standalone LIGHT retains the archived rectangles,
coordinates and projection axes. v50 uses the current spacing when
nudging blocked samples. v51 always uses 1/16 of each projection vector
(`0043ffd1`), including at spacing 8.

With `--legacy-bugs`, standalone v51 LIGHT also
rebuilds the v51 volume beam projection from the snapped face bounds
(`0045a310`). The receiver positions still use the archived axes. Changing
spacing between BSP and LIGHT can therefore leave much of a page dark.
Rebuild BSP at the desired resolution for normal use. With no explicit
spacing, portable Rust keeps the archived planar projection for standalone relights.
Eight room comparisons at 16, 24, 32 and 64 units and zero or one bounce
matched all Wine entries. On `ruscus58` with a 16-unit BSP and a 64-unit
one-bounce relight, this fixed 1,018,387 differing `SLighting` bytes.
All 17 entries matched; only 494 unused archive name bytes differed.

In v51, `+light -samplesize N` overrides `LMResolution` before BSP packs
the atlas. The CLI clamps only the lower limit to 1. `-stylesmin N`
sets the threshold for switched lightmap rectangles. The default is 5;
INI values outside 1–128 reset to 5, while the CLI accepts signed integers
directly. A sample extends the rectangle if any channel is strictly above
the threshold before byte packing. Dimmer samples inside the rectangle
retain their colors (`0043fb10`).

Portable v50 LIGHT also accepts an explicit `-stylesmin N` to recover
cropped styles. Its default remains zero. The v50 INI setting is ignored,
and `--legacy-bugs` rejects this switch on v50 as the original did.

Unknown keys are ignored. The compiler only reads an INI supplied with
`--ini`; the directory settings above apply to bare stems.

Use `--log <new.log>` to save a CRLF build report with the resolved map,
base archive when applicable, stage options, output, result and elapsed time.
The portable CLI requires a fresh log path. Preview creates no files.
LIGHT reports the effective power scales when changed, default lightmap
resolution, classic sampling flags, v51 classic style minimum and explicit
volume worker count. As in the original classic log, `ExtraWide=1` alone
prints `Extra wide detail tracing` even though sampling requires `Extra`.
The report and verbose preview include diagnostic-only switches such as
`-micro`, `-level` and `-noweld`. The v51 `-level`
argument overrides INI `TestLevel`. An explicit zero suppresses the v51
diagnostic; v50 reports zero. The setting leaves portal flow unchanged.
The report covers stage execution after argument and input archive checks;
console warnings and original Windows progress messages are excluded.

### Volume lighting in Rust

```sh
ShineMap --format 51 --legacy-bugs --output room.slv +bsp +light -vol -radiosity 2 -x87 room.map
```

`-vol` and `-new` select v51 volume lighting. `+rad` alone selects the
LIGHT stage. Each bounce uses the preceding accumulated light, a five-unit
normal offset and an initial gain of 0.05, halved for each subsequent pass.
`-tracelight` selects classic surface tracing. In 23 Wine comparisons
including a doorway, color filters and forced tracing, all 1,130,496
lightmap RGB bytes and the other decoded entries matched.

Volume beams retain the single-precision product of object intensity and
point scale (`00463ea0`). Classic and grid lighting use the truncated
integer. Ten fractional-power probes matched every decoded Wine entry.
Truncating `121.88888` times 7500 before casting changed five lightmap bytes.
Volume object lights also store the reciprocal of the peak `_color`
channel as a float before multiplying the three components (`004640a7`).
All eight non-unit color probes matched every decoded Wine entry, including
`41 21 5`, where direct division changed five lightmap bytes.

`-notrace` and `-nosurf` affect classic ray tests. The volume pass still
links surfaces and casts beams through the BSP (`00466100`). All 24 room,
divider and color-filter tests matched every decoded Wine entry with these switches
and with default tracing, at zero and one bounce.

For indexed planar surfaces, the caster
splits beams at local facets and BSP portals. Standalone LIGHT reconstructs
the openings from the archived tree. Six additional two-divider comparisons
and a hall with 138 surfaces, 47 clusters and 46 portals matched all
344,064 lighting bytes. Four diagonal cuts with triangular and pentagonal
surfaces matched all decoded entries, including the horizontal and vertical
margin fills. After radiosity, a sample must cover more than one tenth
of the global sample spacing in area to seed the margin fill (`0045dfa0`).
The caster applies the portal writer's integer snap and six-decimal
rounding before storing each coordinate as a float, matching the SPRT1
reload in `00465c00`. It computes the plane from the first three points
relative to the second point and keeps the original directed winding order.
The coverage calculation sums clipped brush fragments within each
open leaf, then combines leaves for a facet and facets for a sample.
With a fresh exact-VIS `ht_dm2` base and matching SPRT1, standalone v51
`+light -vol -radiosity 1 -threads 1` matched all 17 decoded entries
with Rust `-x87`. The 933,888 lighting bytes have FNV-1a
`f13b1c707b54a90f`. The release test `ht_dm2_standalone_radiosity`
also checks the grid, vertices and visibility using four Rust workers.
At the default spacing, the two-bounce Rust run finished in 782.66
seconds; Wine exceeded 900 seconds, leaving that comparison open.

At `LMResolution=64`, one bounce matched all 17 decoded entries. The
combined build also matched all 41,398 world sample areas and RGB triples
at `0045ea94`, after seam blending and before ambient. `0045ce10` sums
each back subtree separately before continuing into the front child.
Flattening that traversal changed seven stored areas without changing
the one-bounce output bytes. Preserving the extended-precision `0.05`
multiplication in bounce power fixed all 13 differing red bytes at two
bounces. All 17 entries matched, including 196,608 lighting bytes
(FNV-1a `96a92c56903bf68c`). The two 730,180-byte archives differed
only in 630 unused SPCK name bytes. Run `ht_dm2_standalone_two_bounces`
in release mode with the same asset overlay to repeat this check.

At default spacing the same correction resolved 22 lighting bytes.
All 17 decoded entries matched single-worker Wine, including 933,888
lighting bytes (FNV-1a `6cb51952a7a39a7f`). Only 630 unused name bytes
differed across the 949,207-byte archives. The original standalone pass
took 971 s. `ht_dm2_standalone_two_bounces_default_grid` checks the
visibility, lighting, grid and vertex hashes with four Rust workers.

On `ht_dm2`, all 220,560 world samples match the single-worker Wine
snapshot after `0045d750`, including float coverage and all three color
channels before quantization. Keeping each side's stored plane normal
removed the last 12 coverage differences: plane 1114 has a zero X
component while its opposite, 1115, retains a small negative component.
`00464338` measures the entire emitter fan before rounding its area.
`00461970` rejects coplanar portal crossings and resumes the parent's
remaining openings after visiting a child with the same beam. These
changes removed the remaining 5,567 RGB differences. With `-area 0`, all 16 decoded
entries match Wine, including 933,888 lightmap bytes. Restoring 595
unused SPCK name bytes reproduces the 836,471-byte archive.

The portal sphere test in `00461970` affects the result even when a
portal lies wholly behind a receiver. `004659b0` accumulates vertices
in winding order with a float store per addition, divides by the vertex
count and takes the longest stored displacement's length. The reverse
opening gets its own sphere. Reject a sphere strictly behind the beam
cap before testing the corners with the 0.01 tolerance.

On `ruscus58`, the portal from cluster 297 to 295 has radius 31.99973
and its center lies 32.00494 units behind surface 1745. Two vertices
are within 0.01 of the plane. Testing corners alone caused extra cuts
at local lightmap sample (2, 0), changing the direct sum from
116.0708466 to 116.0709381. The single-worker Wine trace wrote 74
direct contributions there. Two bounces and margin filling spread the
error across eleven red bytes on page 4, while a second discrepancy on
surface 1743 stayed below the quantization threshold.

Planar footprints sum coverage clipped separately to each indexed facet.
Coplanar casting facets link both BSP children; receiver measurements
follow the facing side. Direct illumination uses the hit facet normal,
while planar bounce origins use the first facet's normal.

After filling margins, `0045d4d0` finds reversed edges on other surfaces
with matching endpoints (each component within 0.1) and a normal dot
product of at least 0.9. `0045d750` walks axis-aligned atlas edges in
surface order. It retains 30% of the local color and takes 70% from
the neighbor when the original covered area is at least 0.01; otherwise
it copies the neighbor. The reverse visit reads the updated colors.
Patch edges use the lightmap UVs interpolated alongside texture UVs by
`00429080` and retained through simplification. Using expanded receiver
indices instead changes 182 lighting bytes on `ht_dm2`.
Eight Wine builds with adjoining faces at four angles and zero or one
bounce matched every decoded record. Coverage corners, receiver centers,
beam corners and bounce origins all store the first atlas step before
adding the second (`0045d18f`, `00460078`, `00460c90`, `00463aec`).
All six fractional slopes now match every decoded Wine entry with zero
and one bounce, including the 61.94 and 86.32 cases.

The secondary grid and vertex pass (`004431d0`) creates object lights
before surface lights, reversing classic LIGHT's creation order. Area
windings survive `-area 0`: `004642f0` tests the unscaled area, and
`00463679` retries the tangent order once when the source lies on or
behind the stored cap. The resulting beam can still filter existing RGB.
On MaxRoom, `-area 0` yields lightmap FNV-1a `f46d2a5c52f3fd63`;
adding `-nofilter` yields `33aa5918d6e72154`. Both match Wine.

The winding area calculation keeps the triangle fan sum in a register
until the final float store (`0046be70`). Point beams store the far corners
as floats before constructing their planes (`00462ae0`). This affects
fractional bounce origins. All twelve alternate bend orientations matched
every decoded Wine record with zero and one bounce, both in combined
builds and when relighting an original BSP.

The caster also handles unfiltered lightmapped patches:
six flat and curved patch builds matched all decoded entries, including
294,912 lighting bytes. Four additional builds with `dish.smd` and
`players/baster.smd` matched every decoded entry, including mesh self-shadows
in `SVertexes`. The `-nobackfaceculling` tests place the light below a
patch and verify both direct light and one bounce. Fourteen doorway probes
match Wine for distance and angle scales and spawn flags 1, 2, 4 and 8.
Spotlights cast one octagonal beam (`00462ae0`) and apply a 32-unit
radial fade at each sample center before coverage weighting (`0045f3d0`).
Twelve builds covering narrow, wide, downward and angled cones in a room
and through a doorway matched all decoded entries with zero and one bounce.
<a id="volume-emitter-order"></a>

Area lights use four triangular beams per emitting side. `00464970` visits
both winding orientations and repeats the reverse orientation for `Cull = None`.
It finishes every facet of a surface for each orientation before starting
the next. Reverse the original winding before `004642f0` splits spans
above 999 units. This affects the traversal of crossing edges, the first
vertex of each triangle fan and the order of stored float additions.
Each child gets its own center and area.

Two oblique world patches in `original_translated_door_light_sources`
isolate these effects in both combined and standalone LIGHT. Reversing
after clipping changed the flat patch's `SLighting` RGB at offset 10548
from 41 to 40. Alternating sides per facet changed the twisted patch's
RGB at 11931 from 61 to 62. With `SurfLight = 320` and `-point 8`,
one bounce changed 11,471 lighting bytes on the flat patch. Both settings
matched serial Wine.

Unsplit windings also emit a point light 24 units farther along the normal.
Six planar builds, six emitting filtered patch builds and six sky/sun
builds matched every decoded record. Volume sunlight travels along
`sunorg` from the sky face: a ceiling with `0 0 1` leaves the floor
unchanged, while `0 0 -1` illuminates it. The caster clips the reversed
brush side, splits it across open leaves and projects parallel beams
through portals (`00465010`, `004629f0`, `00462700`). Sky fragments
visit back leaves first and enter both children at coplanar cuts.
On `ht_dm2`, reversing the order of the same sunlight contributions
changed three saturated pixels. All 16 decoded records now match
single-worker Wine. Restoring 595 unused name bytes reproduces the
1,072,427-byte archive, as well as `-point 0` (966,902 bytes) and
`-nostitching` (1,070,223 bytes) with their respective references.
All 22 additional
Wine builds matched every decoded record, including oblique directions,
a divider and zero or one bounce.
Twelve additional directional builds with filtered panes and patches
also matched. For embedded meshes the combined compiler resolves the
skin's SES filter once the SMD has supplied its name. `0045c400` links
the whole surface to each leaf touched by any of its facets. This
matters when a model extends past a wall or ceiling. All 18 `dish.smd`
builds with opaque, constant-color, per-pixel and two-sided materials
matched every decoded record, including oblique sun shadows.
For constant color filters the caster restarts from the source leaf after
each translucent facet, retaining up to 32 crossed facets (`004616b0`).
Flat, shallow and arched filtered patches match with zero and one bounce.
At the shallow patch boundary, a surviving fragment with zero computed
area still filters previously accumulated light (`00460fb2`).
This makes light order observable. Volume object lights follow MAP order
across styles (`00463ea0`), and oversized emitting windings visit the
positive half first (`004642f0`). Four Wine builds with lights on opposite
sides of a colored pane reproduced both lighting hashes, including when
one light used style 3.
Tilted faces project onto the two world axes retained by BSP (`0045a310`).
Three slopes with zero and one bounce matched all 96 decoded records.
Per-pixel filtering fits texture coordinates to each volume facet with
float row operations (`00459fb0`). Six flat, offset and curved patch
builds and six planar builds with rotated or shifted UVs matched all
decoded entries. Singular texture projections use the first texel.
Placing the flat patch on Z = 0 and the pane on X = 0 matched all
decoded entries in eight Wine builds with shifted or rotated coordinates.
With `-accuratefilter`, `0045ec40` averages raw RGBA in a 5×5 window
truncated at the image edges before normalizing RGB and scaling opacity.
All 24 additional Wine comparisons matched, including `AlphaColor` with
`LFNormalizedColor` and `LFScale = 1.25`.
`NoLightMap` patches still cast shadows and filter beams. `0045c070`
uses the simplified patch without adding receiver samples. Ten builds
with opaque and filtered patches, including oblique sun and one bounce,
matched every decoded Wine entry.
With `--legacy-bugs`, the CLI uses `-samplesize`, then `[LIGHT] LMResolution`,
then 16 units if the INI or key is absent or the key is zero. A zero or
negative `-samplesize` clamps to 1. The resulting spacing must reproduce
the archived v51 patch dimensions. A mismatch stops LIGHT
with `Patch lightmap miscount` in classic mode or `Mesh lightmap miscount`
in volume mode, including `-vol -tracelight`. The existing level stays
intact. For example, on `trenchbroom/room.map` compiled at 8 units the
patch is 17×17; selecting 16 units rebuilds it as 9×11. Supplying
`-samplesize 8` overrides an INI value of 16. The last `-samplesize`
also wins across repeated legacy `+light` stages.

Portable relights can recover missing BSP settings. Library callers can
also request recovery with both `LightOptions` spacing fields set to
`None`, including in legacy mode. When the requested v51 row test gives
different dimensions, standalone
volume LIGHT tries the other row test and requires every archived control
UV to match before using it for both beam facets and receiver positions.
Six relights of legacy arches with the regular row setting reproduced
the Wine lighting hashes. If neither row test fits, the compiler searches
integer spacings under both tests, starting with 1–64. `-samplesize` and
SES `LMRes` can exceed the INI limit. The search ends above the diagonal
of the permitted control box, where all intervals have zero insertions.
Width decreases monotonically;
at equal width the horizontal insertions are identical, so height can
break ties. Each recovered grid must also reproduce every control UV.
Eighteen Wine archives built at 8, 12, 24, 72, 112 and 128 units with
classic LIGHT or volume LIGHT with zero or one bounce matched all 16
decoded entries after standalone LIGHT without a size
override. Unrecoverable v51 grids report a lightmap miscount, as in
`0045c070` and `0043fb10`. Arbitrary-map equivalence remains unverified.

### Versions and reconstruction

```sh
ShineMap --format 51 --output room.slv +bsp +vis +light room.map
ShineMap --format 50 --convert room.slv room50.slv
ShineMap --format 51 --convert room50.slv room51.slv
ShineMap --legacy-bugs --padding-from original.slv --output rebuilt.slv +bsp source.map
```

New BSP and collision exports default to v50. Use `--format 51` for
material names up to 63 bytes (v50: 31). Object edits, VIS and LIGHT
preserve the input version. Conversion requires an explicit target and a
fresh destination. It changes `SHeader` and `STexInfo`, relocating directory
offsets as needed. It rejects v50 texture links other than -1, v51 names
or nonzero padding that would be truncated, and malformed texture records.
The [round-trip test](../shinemap/tests/format.rs) recovered the exact
original files for all 31 installed levels, including `PONR` and `halls`.
ShineNative loaded all 62 converted and restored files. The original `.map`
sources for `PONR` and `halls` remain unavailable for recompilation.

`--legacy-bugs` on a new BSP enables the fog defect described below and
the original directory order. Standalone VIS and LIGHT also restore this
order in legacy mode. On `ht_dm1`, standalone exact VIS matched both
originals apart from unused SPCK padding (585,620 bytes in v50 and
603,858 in v51). For combined or standalone LIGHT legacy mode skips
lightmap styles with no local sources, matching `0043b9c0`. This can leave
a sun-only room with black surface lightmaps and a lit grid. By default
Rust still evaluates ambient and sunlight for those surfaces.
The LZSS encoder follows `00451710` in both modes. All 4,096 ring slots,
the sentinel and the 256 roots fit in 16-bit tree links. The release
test `shipped_compressed_payloads_match` decodes and re-encodes each
compressed entry independently and compares the stored bytes, including
the length word. All 572 compressed entries across 31 shipped SLVs match.

Combined builds compress independent entries using the final stage's
worker count (LIGHT if present, otherwise VIS). The writer consumes
results in directory order and reads the entire archive back for
verification. BSP alone stays serial. Below 256 KiB of input the writer
avoids thread startup, and above 32 MiB it stays serial to limit temporary
storage. These thresholds apply to the sum of uncompressed entry sizes.

`00451170` leaves the word at SPCK offset 8 unwritten; directory
names also have arbitrary bytes after their NUL terminator. New archives
zero these bytes. With `--legacy-bugs`, optionally use `--padding-from`
with a trusted SLV having the same entry sequence to copy only these unused
bytes. They can contain remnants of process memory. No level payload is
copied. This reproduced 250 v50 and 95 v51 fixture files byte-for-byte. Other compiler
differences, including worker-dependent lighting, can still affect builds.

Set `-threads N` separately for VIS and LIGHT (1–16), e.g.
`+bsp +vis -threads 2 +light -threads 4 room.map`. VIS parallelizes portal
reachability, v51 passage construction, exact portal flow and PVS/PHS
assembly. The CLI uses up to eight available threads for each of VIS and
LIGHT by default. Rust library options default to one. Exact flow takes portals in
the original sort order. When an earlier exact row is unavailable, the
worker can suspend the traversal and start another row. Workers share
a queue and resume the earliest ready traversal first. They stop taking
new rows once the queue holds eight suspended rows per worker, and wait
for dependencies when none are ready. Later rows always supply coarse
reachability even if they have already finished. This preserves the
single-worker pruning decisions.

For long exact VIS builds, add `--vis-checkpoint <file>`:

```sh
target/release/ShineMap --vis-checkpoint room.vis --output room.slv +bsp +vis -threads 8 +light room.map
```

After an interruption, repeat the command. Completed portal rows survive
and a partial final row is recomputed. You can change worker counts, run
standalone `+vis`, or reuse a complete checkpoint for a new output path.
Partial resumes rebuild coarse reachability for sorting. In v51 they
rebuild passage masks only for unfinished portals and openings reachable
from their coarse rows. A
complete checkpoint skips both. The compiler compares the exact portal
text, merge, passage and sorting options and rejects incompatible files.
Use a new checkpoint path when those change. `-fast` cannot use checkpoints.
Keep checkpoints separate from inputs and outputs, and only use files you
trust. Row checksums detect accidental corruption. Budget approximately
the portal text size plus one bit per pair of directed portals and 12 bytes
per row, with rows rounded up to whole 64-bit words.

Each VIS traversal reuses winding and bitset storage by depth. Outgoing
portals share separator planes only when their source winding is unchanged.
For long v51 `-merge -nopassage` traversals that removed portals, each
worker can cache up to 65,536 clipped windows. This tier uses up to 64 MiB
of candidate masks per worker plus winding and table storage. Reduce
`+vis -threads N` if memory is tight. The cache is temporary and does
not affect checkpoint compatibility.

LIGHT distributes grid batches
and surface sampling. Each worker has its own trace stack and excluded surface.
For v51 volume radiosity, workers cast secondary beams concurrently.
Completed casts wait for their turn in emitter order so each floating-point
color update sees the same preceding contributions. Reduce LIGHT's worker
count to limit the memory used by pending casts.
The compiler writes results in input order, including switched light spans.

`+bsp -notjunc` skips shared-edge repair for world geometry and inline
models. `+bsp -nofog` skips fog assignment, splitting and `SFog` output.

For a new v51 BSP, `-fakemap` writes `fakemap.map` beside the requested
SLV and continues compiling. `-testexpand` writes `expanded.map` there
and stops with an error before writing the SLV, as in the original.
Both require fresh paths. These files show world brush planes, including
bevels, with `notexture` on every face. The expanded file offsets each
plane by the support distance of a 16-unit half-extent cube. Both room
sidecars matched Wine byte-for-byte (`v51_debug_map_sidecars_match_wine`).

`-nowater` removes water, slime and lava (`0x38`). `-nodetail` removes
brushes with resolved detail contents, including ordinary clip and translucent
brushes. Both preserve source planes and texture records (`0042f9b0`,
`0042fda0`). `-fulldetail` clears detail before these tests. Translucency
can restore it, and retained clip brushes still enter the detail pass.

`-leaktest` requests the default strict leak check. If both leak flags
are present, `--legacy-bugs` gives `-ignoreleak` precedence in either
order, including across repeated BSP stages. Portable mode rejects this
combination. With `-leaktest` alone, a leak stops compilation and leaves
no new SLV. Rust reports failure (exit 1) so editor builds stop; both
originals exit 0 on the tested open room. In either version's `--legacy-bugs`
mode without VIS, a failed flood otherwise warns and keeps the initial
BSP, as in `openhole` and `fulldetail`. This can produce an unsealed level.
Combined v51 volume lighting requires the portal file even with
`-tracelight` or `-nostitching` (`00466100`). A failed flood produces
no SPRT1, so `+bsp +light -vol` reports `LoadPortals`. Wine leaves
the intermediate BSP on disk. Rust avoids publishing partial output;
run `--legacy-bugs +bsp` separately to inspect the first tree.

An isolated open leaf can lose all its portals when tiny windings are
discarded. If it has a cluster, no brushes or faces and no area portal,
ShineMap keeps its cluster and writes the parent node's bounds. With
`--legacy-bugs` it writes −31073 to +31073 on all axes in v50 and
99999 to −99999 in v51, as observed in `terzon01.slv`.

`-ignoreleak` permits
the flood to continue through the exterior node, still requiring a usable
seed. Use `--format 51 --check-leaks room.map room.lin` for a v51 trail.
The CLI uses the same initial world, material and group preparation as BSP.
`-nofill`, `-nomerge`, `-noweld`
and `-nosubdiv` are accepted for compatibility. Both cached compilers
only report their settings. On an oblique room, each switch individually
and all four together left all 14 decoded BSP entries unchanged in each
version. Rust matched all 168 entries including the two baseline builds.
`+bsp -micro V` accepts a finite volume for compatibility. Both originals
only read it for logging (`00433470` / `00435a60`). Setting it to 1000000
left every decoded entry of the TrenchBroom sample room unchanged.
The fog brush and its drawable boundaries remain. Both switches can be
combined, and both are incompatible with `-onlyobjs`.

`--check` reads one explicit file (up to 64 MiB) and counts entities, brushes,
faces and patches. The [source parser](../shinemap/src/map.rs) preserves legacy
bytes and accepts classic five-parameter faces with optional three-integer
overrides and `patchDef2` grids (at most 1,048,576 points per grid). The file
and grid size caps are Rust safeguards. Adjacent delimiters are accepted.
File input expands `$include "parts/walls.map"` relative to the including
file. Paths must be UTF-8 and stay within the main source directory. The
reader caps the stack at seven files and the total at 4,096 files and 64 MiB.
This differs from the original game-relative path lookup. Embedded object
text cannot open files. Valve 220 texture axes are unsupported. Successful parsing
does not validate convexity, world sealing or materials. See the
[implementation checklist](ShineMap-implementation.md) for remaining work.

```sh
ShineMap --rewrite-map source.map flattened.map
```

See the [TrenchBroom setup guide](../shinemap/trenchbroom/README.md) for
the Shine game configuration, entity definitions, example room and compile
profiles. Rewritten and decompiled maps start with `// Game: Hired Team: Trial Gold` and
`// Format: Quake3 (legacy)` for automatic editor selection.
For saved TrenchBroom maps the CLI applies
[layer exclusions](../shinemap/trenchbroom/README.md#compiling-a-saved-map-directly)
and strips `_tb_` keys during compilation, diagnostics and full-map object
updates. Library callers can run `map::prepare_build` after `map::parse_map`
to apply the same filter. Parsing and `--rewrite-map` retain the hierarchy.
Keep a backup before editing. TrenchBroom 2026.2 clears `patchDef2` header
parameters on save. Use
[`--restore-patch-headers backup.map edited.map restored.map`](../shinemap/trenchbroom/README.md#recover-patch-parameters-after-saving)
for unchanged patch grids before compiling.

The [source writer](../shinemap/src/map/writer.rs) takes parsed entities
before material resolution, group movement or curve generation. It writes
one self-contained file on a fresh path. Includes are expanded, comments
and formatting are discarded, and properties move before geometry.
Duplicate properties keep their order. Brush and patch interleaving, raw
legacy text bytes, texture spelling, omitted versus explicit face overrides
and patch column order survive rewriting. The writer rejects embedded
quotes, literal `$include` tokens and generated patch projections. The
original token readers (`00433e40` / `00436670`) strip quotes without an
escape convention and check for includes after stripping. The writer
separates delimiters with whitespace and keeps each face on one line.

Rewriting a second time produced identical source bytes on 344 staged
maps and six community sources. All six community maps compiled to the
same Rust BSP archives before and after rewriting in both formats using
fallback texture dimensions. Under Wine both original compilers accepted
rewritten room, arch and high-mask arch inputs. Rust matched those six
archives with `--legacy-bugs --padding-from` and the staged textures.
These checks do not cover editor save/reopen or reconstruction from an SLV.

`--check-geometry` also constructs convex brush polygons, reports bounds,
volume and added axial bevels, and identifies failing entities, brushes and
faces by zero-based index. It runs the [first world BSP pass](../shinemap/src/bsp.rs)
on entity zero and reports internal nodes, leaves and opaque leaves. Missing
material flags default to zero, so ordinary unmarked brushes act as solids.
The `brush.map` syntax fixture explicitly sets PlayerClip and therefore
produces a single empty leaf. The [brush code](../shinemap/src/brush.rs) uses f64
intermediates, rejects empty sides and checks that every edge is supported
by another plane. This strict diagnostic can reject brushes the original
compiler would repair or skip. The [geometry tests](../shinemap/tests/brush.rs)
cover a cube, a sloping tetrahedron, snapping and malformed solids.

### Checking for leaks

```sh
ShineMap --check-leaks room.map room.lin
```

The optional second path must be unused. Only a leak creates a file. The
command returns 0 for a sealed world and 1 for a leak, missing usable origin
or input error. It needs structural world brushes and at least one non-world,
non-`planet` entity with a nonzero origin in open space. The flood samples
one unit above the origin. Explicit origin brushes override the origin key.

The [portal pass](../shinemap/src/bsp/portals.rs) pads structural bounds by
eight units and splits portals down to leaf pairs. A successful flood marks
unvisited open leaves opaque in memory. A leak trail runs from the exterior
through portal centers to the original entity position. Multi-source breadth-
first traversal can choose a different route from the original recursive
flood. Use the same `--textures` directory for leak checks, portal export
and compilation. Only entity zero contributes structural world geometry.

### Exporting visibility portals

```sh
ShineMap --export-portals room.map room.spt
```

Use a fresh output filename. The [second BSP pass](../shinemap/src/bsp/visible.rs)
requires a successful flood. It clips brush sides against the filled tree,
combines exposed fragments into convex polygons and rebuilds the tree from
visible structural sides. It numbers open leaves front first, floods areas
up to area portal brushes, and inserts detail brushes without changing
cluster assignments. An area portal touching more than two areas is an
error here; the original warns.

The matched [face collectors](../decomp/src/ShineMap_v50/bsp.cpp) use
original windings (side +8) on the first pass and visible windings (+12)
on the second. In v50, `0042c120` assigns priority 100000 for surface flag
`0x20` or 1000 for `0x100`; `0042c1d0` skips priorities. In v51 both
`0042d730` and `0042d7f0` assign priority 1000 and hint 1 for `0x20`,
otherwise hint 2 for `0x100`. The 24-byte v51 split face stores the hint,
checked flag and winding at +12, +16 and +20. Split selection (`0042d220`)
propagates the chosen hint to the node via `016befc8`.

The `PRT1` text contains cluster and portal counts followed by one polygon
per connection between open leaves. A single convex room can legitimately
have one cluster and zero portals. The file is input for VIS. Explicit flags, entity-zero geometry and
the leak check limitations above apply. In the four corridor comparisons
below, cluster IDs and oriented portal polygons matched. The two larger
SPT files differed in row order and which polygon vertex came first.

### Compiling a textured room

```sh
cargo build --locked --release -p shinemap
target/release/ShineMap --textures ../NMG/HTT/Data/Textures --output room.slv +bsp shinemap/tests/fixtures/room.map
```

Choose a fresh output path. `+bsp` accepts sealed planar world brushes,
point entities, inline brush models and world or inline `patchDef2` surfaces. The
[fixture](../shinemap/tests/fixtures/room.map) uses four
textures from `a_city_1.stx`. With `--textures`, direct `pack/entry` names
must resolve in loose STX archives. The [material reader](../shinemap/src/slv/materials.rs)
uses STX contents, flags and light values unless the face explicitly overrides
them. It scans a sibling `Effectors/` tree in sorted path order for named SES
scripts, using `MapTexture` or a direct layer map for dimensions. It recognizes
`NoLightmap`, `TransHole`, `SurfLight`, `FogOnly`, `SkyBox` and selected
`Flare` settings. Unmapped names and builds without `--textures` use 64×64 dimensions.

With `--textures`, a missing archive or entry for a bare MAP texture is
an error by default. `--legacy-bugs` warns and uses 64×64 for that
projection, keeping dimensions from installed textures. Both original
compilers continued with nonfinite UVs in the missing-image probes.
Corrupt STX data, explicit SES image dependencies and missing images
required by standalone LIGHT still produce errors.

On the room ceiling, an absent archive, a missing entry in `a_city_1`
and an SES `$Whiteimage` without `T00.stx` all gave the same four UV
pairs in both originals: `0x7f800000` and `0xffc00000` per vertex.
Across 24 probes these were the only differing fields. Rust projected
the four corners to `(0.5,0.5)`, `(0.5,4.5)`, `(4.5,4.5)` and
`(4.5,0.5)` at scale 0.5.

For v50 BSP, `--textures` also supplies the linked frame names at STX
header offset `0x2c`. The original v50 executable opened a separate
`Bins/Data/Textures/` path under its working directory for this lookup
(`004345a0`). To reproduce `original_linked_textures`, put the modified
`a_city_1.stx` there. Changing only `../Data/Textures/` left every link
at `-1` in the Wine probes. Each linked frame inherits the projection,
flags and value of its source. Existing frames can close a cycle, and
an unqualified name such as `La1` ends the chain. Six probes cover
single links, self-links, loops, short names and chains including a
frame absent from the source map.

The v50 compiler removes one filename extension from the link before
storing it in `STexInfo`, then removes one more for the STX lookup.
For example `other/Vil2.1.tga` becomes `other/Vil2.1` in the level
and looks up `Vil2` in `other.stx`. A third suffix leaves a different
lookup key. The reverse scan stops at `/`, ignores a dot at byte zero
and treats `\` as an ordinary character even though archive selection
accepts either separator. The compiler preserves the spelling and case
of the remaining name. These rules apply to the link in the STX header.

Seven additional Wine probes cover SES
overrides on the source, target or both. Linked frames inherit the raw
side fields before SES applies `NoLightmap` or `SurfLight` to the source.
Publish the source with its raw fields before following links. A cycle
can close on that record, and a previous chain may have created it.
Apply the final source fields to that same index after traversal. In a
two-archive `NoLightmap` probe, publishing the final flags prematurely
created four extra v50 records (3,344 bytes instead of 3,040).
Explicit patches look up both flags and power before applying SES
(`0042f570` / `00430fe0`). A source light with zero power defaults to
200. `SurfLight = 0.5` on an unflagged patch instead sets the light bit
and stores zero. Converted brush patches apply the effector twice
(`00427d70`), so the second pass promotes that zero to 200. If an
explicit light patch reuses a fractional brush record, the brush sees
the new power too. A subsequent lookup takes the next matching record.
Keep each returned index through group merging, reversed surface emission
and fog splitting. Three identical v51 patches after the same wall texture
emitted indices 37, 36 and 35 in a serial Wine probe.
`MapTexture` selects the projected image independently of the STX used
for the link. A v50 effector without an image uses 64×64 projection in
these probes. v51 has no link field.

Positive `Params/TessSize` values generate an [alternate mesh](../shinemap/src/slv/tess.rs)
for each planar face, including inline brushes and fog fragments. The primary
polygon remains intact. Grid cuts run in X, Y, Z order, visiting the lower
half first. Each piece becomes a triangle fan. Welding keeps the first UVs
at matching positions. Once the atlas is packed, replaying the cuts
interpolates lightmap coordinates from the primary corners. Projecting
rounded alternate positions directly changed 350 bytes on reconstructed
`Summoning` in v50. All alternate vertex records now match Wine there.
The compiler
rejects polygons above 64 points and alternate meshes above 1024 vertices
or 2048 triangles per face. Positive `[BSP] FogTess` sets the maximum grid
spacing on fogged planar fragments. It adds a grid when the material has
none and preserves a finer material grid. Zero leaves the material in control.

The original tessellation bounds start at +9999 for minima and −9999
for maxima (v50 `0042b070`, v51 `0042c670`). Beyond the next grid line
the recursive splitter can pass an unchanged polygon back to itself.
With a single `FlagPinkDirtHole` panel (`TessSize = 32`), both Wine
compilers matched Rust at outer X magnitudes 10015 and 10016 on both
sides of zero. Both overflowed the stack at 10017 and 10048 (v50
`004536c7`, v51 `0046f577`). A plain wall also compiled at ±15048.
Rust uses actual bounds even with `--legacy-bugs`. The centered
[EffectLab sections](../effectlab/README.md#original-compiler-comparisons)
avoid the original limit without changing any SES definitions.

Explicit fog contents (`0x80`) set `NoLightmap` on the texture record
after lookup. This can change an earlier solid side using the same image
and axes. The next unflagged side gets another record. Even `-nodetail`
keeps the texture changes from discarded brushes. With this ordering all
120 decoded BSP archives matched Wine across both versions, five brush
contents and twelve combinations of detail, water, fog, T-junction and
lightmap-resolution settings.

Duplicate SES definitions use the first match in an ASCII case-insensitive
scan by path component, as observed in Wine for both versions. Rust uses
the original path to break case-only ties on case-sensitive filesystems.
Non-ASCII ordering, complex layer selection and some filtered light
transmission cases remain open.

The [surface writer](../shinemap/src/slv/draw.rs) projects classic brush UVs,
snaps positions to eighths, triangulates exposed faces and links each surface
to the open leaves it touches. BSP emits world patches first and assigns page
coordinates to lightmapped surfaces. Vertices start white; LIGHT supplies
the atlas pixels. [T-junction repair](../shinemap/src/slv/junction.rs)
groups edges per model. Both endpoints must lie within 0.25 units of each
of two perpendicular planes through the line (`0042cde0`). Projected
distances less than 0.25 units apart share the first registered position
(`0042cd10`). The split pass excludes points near the ends at 0.1 units
and interpolates UVs along the original edge (`0042d3d0`).
The split pass copies full corner records into a temporary array but
leaves the lightmap fields of inserted vertices untouched. In legacy
mode, reuse previously written line IDs in those slots across the world
and inline models, resetting the line table itself at each model.
This accounts for all 108 differing bytes on `Requiem` across v50 and
v51. Slots never written by a corner remain zero. In the v50 `rng`
and `run_ctf` Wine references, 36 bytes in unlit UVs differ even though
every entry except `SObjects` and `SVertexes` is identical.
`--legacy-bugs` retains repeated snapped corners, collapsed polygons and
zero-area center-fan triangles. Corrected builds discard these degeneracies.
Patch borders contribute the endpoints of quadratic spans if their middle
control is less than 0.1 units from the line (`0042d230`, `0042d0f0`).
Patch registration ignores the immediate line ID. The deferred pass
(`0042d820`) writes its ID as a float at byte 20 of the starting control,
even for patches. `--legacy-bugs` retains that value in lightmap U until
lightmap allocation overwrites it. In a v51 bend with sides 2 and 5
marked, five serial runs gave 19 regardless of the world message;
`-notjunc` gave zero.
These endpoints keep their float coordinates. The original comparator at
`0042d800` returns only -1 or 0, so deferred diagonal order depends on the
specific CRT partition and short-sort behavior. Unmapped faces retain the
resulting edge numbers in lightmap S.
Both ShineNative OpenGL backends rendered the fixture with distinct walls and
floor. ShineNative's headless movement test covers spawn, landing, jumping
and sliding along a wall. The TrenchBroom sample `room.map` compiled
with `+bsp +vis +light` and installed textures in both formats. Both
versions rendered with the original DLLs and reached 35 seconds in
Deathmatch. This smoke check did not measure movement against a reference.

### Community level runtime check

Two Rust builds of `ht_dm2` ran under Wine with the original
`ShineEng.dll` and `RendOGL.dll` and the repository's 32-bit `Shine.exe`
launcher. The staged game used the community texture and effector overlay,
software OpenGL, portals enabled, sound disabled and the deterministic
clock and AI trace hooks described in [AI debugging](AI-DEBUGGING.md).
The v50 build used fast VIS and classic LIGHT. The v51 build used exact
VIS and standalone volume LIGHT with one radiosity bounce. Both clients
rendered the courtyard, pickups, sky and HUD and reached 60 seconds of
Deathmatch. All 590 Baster trace records agreed after excluding entity
IDs. The client logged a missing `sunf2` effector. Lighting differs between
the two builds; this check does not establish pixel equivalence.

Separate dedicated-server runs with fast VIS and classic LIGHT in both
formats used `sv_GameType DM;lev ht_dm2 Deathmatch;bot Baster s=0 n=Baster;bot LR300 s=0 n=LR300`.
The 219 trace lines through 12 seconds matched after excluding entity IDs,
including movement and a change to the carried weapons. The launcher
returns status 1 when `ShineRun` returns; verify the stop time and shutdown
log before interpreting that status.

### Inline models

Inline brush models have a separate leaf and local planes relative to the
origin or explicit origin brush. A moving brush cannot seal a world leak.
The source plane and texture tables retain the original records when a
pivot adds local ones. Both shifts use unrotated, unscaled texture axes.
The compiler registers clip materials before clearing their side indices.
It registers group sides in source order and translates a moving model's
planes and textures before parsing the next group. Texture lookup compares
signed zeros equally but preserves their bits on disk. It compares raw
flags and power before applying SES and the default light power of 200,
so repeated zero-power light sides can produce identical records.
Only literal 0, 90, 180 and 270 degrees bypass trigonometry. The sine
uses the live angle; cosine uses radians rounded to float.

In the SES `ShineMap` block, v50 stops processing directives at `NoDraw`
but retains earlier flags. v51 recognizes `NoDraw`, clip types, solid and
liquid contents, and structural and surface flags (`0044c9e0`).

The SES `Params` tables (`004645b0` / `004832f0`) have 27 common names
and one v51 addition, `LightMaterial`. Unknown directives end that block;
earlier settings survive and a following `ShineMap` block still runs.
For example, `LightMaterial = 1` followed by `TessSize = 32` produces
tessellated faces only in v51. Renderer-only keys are recognized so the
parser can reach subsequent compiler settings. `Sort = FogOnly` consumes
`FogOnly` as a value. A bare `SkyBox` warns and leaves the sky flag unset.
`TessSize` uses the original `%i` conversion: `040`, `0x20` and `32e1`
all select 32 units. The [Wine regressions](../shinemap/tests/parity.rs)
check decoded BSP records for these cases and the INI header boundaries.

With `--legacy-bugs`, MAP compilation rejects a missing `Params` block
and a missing or bare `TessSize` or `SurfLight` value. For example, write
`TessSize = 32` instead of `TessSize 32`. An unknown `Params` directive
requires a newline before the closing delimiter for the original parser
to recover. Rust reports an effector error for the failing forms and
leaves existing files alone. Wine sometimes exited with code 5 and
removed the previous portal file even when the previous SLV survived.

An empty assignment is different. In the six-wall probe `TessSize ()`
and `TessSize =` before the closing parenthesis produced the same
alternate mesh as `TessSize = 4096`. Zero disabled that mesh. Rust uses
a deterministic large grid for failed legacy integer scans; the room
does not establish the original grid size for arbitrary geometry.
`SurfLight =` before the closing parenthesis behaves like `SurfLight ()`.

Repeated `Cull` settings affect light emission. In both versions a missing
or empty argument resets culling to `Front`, while an invalid argument
warns and preserves the previous mode. `None`, `TwoSided` and `Disable`
enable two-sided emission. `Front` and `Back` accept suffixes. Whitespace
inside parentheses matters: after `Cull = Back`, `Cull (None)` enables
two-sided emission and `Cull ( None )` leaves it disabled. Single-worker
Wine builds with `SurfLight = 55` distinguish these cases in `SVertexes`.

Each model groups its own materials before packing into a shared lightmap atlas.
World patch surfaces retain the control grid, normalized UVs, smoothed normals
and shared bounds for connected grids. Subdivision determines which open
leaves reference them. Inline patches use model-local controls and a synthetic
leaf. In v50, `--legacy-bugs` leaves patch controls in world coordinates,
as seen on the original `patchpivot` and `arcpivot` builds (`00430050`
translates brush planes). In v51, `00431c10` also subtracts the model
origin from the controls. With origin `(80,80,80)`, the first `patchpivot`
control moves from `(32,32,48)` to `(-48,-48,-32)`.
Full-source `-onlyobjs` uses the same pivot rule. Trying the v50 legacy
interpretation on v51 previously let a patch move by exactly the negative
model origin without requiring a rebuild. The regression covers a door
in nested TrenchBroom groups with an explicit origin or origin brush and
a filtered detail brush interleaved with the patch.

### Curved brushes

On an axial box set contents `256` on every face. The following surface
flags select [curve conversion](../shinemap/src/slv/curve.rs). Leave the
other faces unmarked. Converted brushes contribute render patches and
retain source texture records and planes. They provide no solid collision
or BSP seal.

| Marked sides | Flag | Result |
|---|---:|---|
| Two adjacent | 8192 | 3×3 bend |
| Two opposite, one perpendicular | 8192 on the pair, 16384 on the third | 5×3 vault |
| Four around one axis | 16384 | 9×3 cylinder |
| Five | 8192 | 9×3 dome with a middle ring halfway along the axis |
| Five | 16384 | 9×3 dome with a middle ring at the tip height |
| Six | 16384 | 9×5 sphere |

When several curve bits are set on one side, both compilers count
`8192` before `16384`, then consider caps (`00426b60` / `00426db0`).
If both cap bits are set, `32768` selects the ordinary cap. Avoid
putting cap flags on the first body side: the tested bend and cylinder
builders discard the body in this case. Rust reports an error by default
and skips that body with `--legacy-bugs`.
Two overlapping sweeps exercised 34 distinct MAPs per version, with
inversion on and off and conflicting bits on the first or a later side.
All 1,008 decoded entries across 72 builds matched Wine, and unchanged
object updates reproduced all 72 Rust archives byte for byte. Windows
GNU under Wine also reproduced every Linux archive.

Add `1048576` to a marked side to invert the grid. In legacy mode, `00427a8f`
swaps only the two outer rows, leaving a sphere's inner rows in their
original order. Legacy mode also reproduces `00406a10` counting a corner
twice on the `8192` dome open at +Z. The default reverses every row's
position on inversion and uses four distinct corners for the average.
Use `32768` on either or both end faces of a bend, cylinder or vault for
3×3 caps. The compiler projects each cap using its own face texture axes,
then subtracts the floor of the minimum UV along each axis (`00427bb0`).
If the SES effector has no map image, `00427bb0` returns early. The
generated UVs survive with the 1/64 scale from `00427d70`. Bend builders
assign signs by grid position. In the 04, 05 and 14 bends the −Y cap
uses the X half-span for both coordinates. Vault U follows the corner
pair and V follows the rounded side. Inversion moves UVs with their
controls. Unequal side lengths distinguish these cases in both versions.
On sheared brushes, compute the face center in the builder's corner
order. Vault and alternate strip builders measure U from a rim midpoint
to its neighbor and V from that midpoint to the center. The cylinder
builder (`00405590`) measures the last pair of V coordinates separately
on the lower Z cap, as do `00402cd0` on both X caps and `00404180` on
the lower Y cap. On a tapered Y sweep this gave 0.4686818123 for
controls 7 and 8 versus 0.3124194145 for control 5. Stored winding
rounding can make opposite spans differ even on a parallelogram.
`00402be0` also supplies the corners to `00402840` in builder-specific
order. Preserve each float addition, including at the repeated seam:
a one-bit difference in the center can change adjacent patch normals.
With only `32768` sides marked, each becomes a separate planar grid.
Alternate `262144` caps and slanted six-sided curve brushes are also
supported. The slanted path reconstructs shared corners from the face
windings. Its 0.01-unit corner tolerance is inferred.

Generated patches enter the patch list at the curved brush's position in
the MAP. Reverse the combined list once for emission. In `-onlyobjs`, count
only retained brushes before each explicit patch after `-nodetail` or
`-nowater`. Otherwise a discarded brush can change the order used to
validate an unchanged model. `original_curve_and_explicit_patch_order`
pins both source orders with and without a preceding detail brush.

With `--legacy-bugs`, v50 reverses the alternate +Y cap of a bend marked
on +X and −Z (`004159a0`). v51 keeps the usual orientation. For v51 caps
with a coincident middle row, BSP and LIGHT share the vertical subdivision
test (`00429140`). Interpolated normals pass through float storage before
the second axis (`00429f10`). All 45 Wine cases matched every decoded
entry in both combined and standalone classic LIGHT with `-x87`: twelve
bend orientations and eight cap variations per version, plus five v51
heights around the subdivision threshold.

The 74 v50 curve and pivot references use `+bsp`, adding `+light -threads 1`
for `arclight`. They cover all twelve bends, all three cylinder axes,
both dome profiles in all six orientations, spheres, unequal dimensions,
inversion, inline models, twelve vault orientations and eighteen cap cases.
The same 87 MAPs built under both versions with `+bsp -threads 1` cover
curved doors with and without an explicit pivot, bend and pipe variants,
inversions, alternate flags,
caps, vaults, domes and unequal dimensions. All 2,436 decoded entries
matched Wine. Unchanged `+bsp -onlyobjs` updates reproduced all 174 Rust
archives byte for byte. The 174 Linux archives also matched the Windows
GNU builds under Wine. Standalone `--legacy-bugs --export-portals`
reproduced all 87 original PRT1 and 87 SPRT1 files.
Those sealed rooms have a single cluster. Adding a floor-to-ceiling
divider to `curveb`, `arcpivot`, `arc02` and `invpipe` produced three
clusters and two portals each. All eight v50/v51 portal exports and
120 decoded `+bsp +vis` entries matched single-worker Wine. Linux and
Windows GNU under Wine produced identical archives and portal files for
all eight exact VIS cases.

`original_lit_deathmatch_bend` adds a Deathmatch start and a light to
the divided `arc02` room. All 17 decoded entries per version matched
Wine with exact VIS and either v50 `-extrawide` or v51 `-vol -radiosity 2`.
Four-worker Windows GNU builds under Wine matched single-worker Linux
archives. ShineNative loaded all four original and Rust levels and
matched 48 world brush traces. For each pair, the original dedicated
server produced identical 110-line bot traces. All four original OpenGL
clients reached 40 simulated seconds with baked lighting; the final
680×305 scene crops matched pixel for pixel within each version.

`func_group` contributes geometry to the world. v50 keeps its properties
in `SObjects`; v51 removes the entity after moving its geometry. v51
also discards exact-case `group_info` entities, including their brushes,
after interning source planes and textures (`00431ea0`). `Group_Info`
survives in both versions. These rules also apply to object-only updates.

For v51 `func_group` with `"terrain" "1"`, `00437cc0` requires `effector`,
positive `layers` and `alphamap`. It remaps visible sides to `common/terrain`
unless their material name already contains `terrain`. Resolve the marker's
`MapTexture` even when no source side names it. In `--legacy-bugs` mode,
`layers` accepts signed decimal prefixes with 32-bit wrapping. The selector
still requires the exact string `1`. Six Wine probes covering `+2units`,
`4294967298`, `01`, `2`, `1x` and a control matched complete archives
after restoring unused SPCK padding. Original texture
records remain. `00434ab0` starts the world surface range after the temporary
terrain cells. The ten terrain probes emitted planar faces, including
`v51twocell` with two separated blocks and `v51terrshadow` with LIGHT.
Ten further Wine builds with 256 layers also emitted only planar surfaces.
`00437cc0` registers replacement textures in built brush order (axial
sides first), which changes `STexInfo`, `SBrushSides` and `SSurfaces`
when source faces are shuffled. `00437310` interns the Z=0 plane pair
for terrain projection. Moving the outer floor to Z=-8 exposed those
two extra `SPlanes` records; skipping all six ordinary sides with flag
`0x80` left the pair absent.
At `00437070` Wine showed four temporary cells for the marker block:
`grass_89to92`, `grass_255`, `grass_92to255` and `grass_89to255`.
With `-showseams` the two horizontal faces moved to a fifth cell,
`common/white`. The regression checks material selection and alpha at
each winding corner before comparing the decoded archive.
Changing the layer count, alphamap and effector together in `v51terrlayers`
left all decoded entries unchanged. Rust checks the alphamap dimensions,
samples each winding corner and selects a layer pair in 2048-unit cells.
`min` and `max` override the group's bounds. `BspOptions::terrain_blends`
exposes the temporary material and corner alpha values. `-showseams`
selects `common/white` for windings crossing more than two layers.
Three sloped probes with six axial sides and a seventh clipping plane
matched the complete Wine archives after restoring unused padding. These
use `MapTexture = a_city_1/Vil1` on `common/terrain`. Without an image
Wine wrote infinite and NaN UVs; Rust retains finite 64×64 projection.
Another slope with a missing axial face crashed Wine at `00437e90`.

The original OpenGL client under Wine rendered a v51 `func_group` block
from `(96,48,16)` to `(112,112,86)` with two `grass` layers and
`a_city_1/Vil1` as alphamap. The `common/terrain` effector used that
image for both `MapTexture` and its visible layer. Disabling terrain and
putting `common/terrain` directly on all six sides produced an identical
BSP/VIS/LIGHT archive. Both clients reached 45 seconds; a 380×380 crop
covering the block and wall matched pixel for pixel. This verifies the
planar output path; no runtime layer blending was demonstrated.

`FilterDrawSurfacesIntoTree` (v50 `0042acd0`, v51 `0042c310`) counts
a surface in the emitted total only when it gains a leaf reference.
Both versions subdivide patches with parameters 8 and 32. v50 tests the
resulting vertices. v51 `FilterPatchIntoLeaves` (`0042b2b0`) first clips
both triangles of each grid cell into the BSP, then tests the vertices.
v50 links effects at their origin. v51 calls virtual slot `+0x14` when
a custom filter is present. Otherwise `FilterMeshIntoLeaves` (`0042ae00`)
samples the translated bounds in 16-unit steps starting at the minimum,
or tests just the origin when both bounds are within 0.001 of zero.

v51 Tree client effects generate recursive branch positions for linking
the effect to BSP leaves. Four Wine comparisons, including two maps with
315 trees, matched every decoded entry. The generated branch positions
are temporary; the level stores the effect and its leaf references.

Classic LIGHT traces the translated branch triangles and leaf quads.
`0043e160` calls slot `+0x10` of the tree's virtual function table
(`0047d450`, installed at `00447d10`), which resolves to `00448500`.
Volume LIGHT uses these facets for grid tracing. Its direct lightmap beams
skip unindexed effect surfaces. Standalone LIGHT regenerates the trees
in surface order and requires the same SES definitions to reproduce shadows.
All 24 Wine probes matched every decoded record in combined and standalone
builds, including ranged parameters, minimal trunks, large leaves, `-extra`,
`-notrace`, `-nosurf`, `-vol` and `-notracetrees`. In one leafy room
disabling trees changed 693 classic lightmap bytes and 72 grid bytes.
With `-vol` only the 72 grid bytes changed.

`func_areaportal` moves its
single brush to the world and gets a sequential `style` starting at 1.
Convex fog volumes split planar faces and add reversed boundaries and `SFog`
records. After a bounding-box overlap test, `0042e000` clips patch grids
only against the bottom and top planes. A cut must cross the same control
interval once in each row, optionally after rotating the grid. The compiler
interpolates positions, UVs and normals and repeats seam controls to keep
odd dimensions. An inconsistent cut leaves the patch unchanged.

One deliberate difference: in the `misty` fixture, setting control Z to X
instead of Y produced zeroed endpoints in v50 ShineMap.exe at the first
crossing interval. Rust keeps the source endpoints and pads at the seam.
The [regression test](../shinemap/tests/patch.rs) checks both directions.
`--legacy-bugs` restores the overwritten control and zero slot for v50
`mistx`. The v51 splitter (`0042edd0`) copies the seam to column `cut+2`,
preserving the first endpoint. Both BSP and full-source object validation
use that corrected layout in both v51 modes.
The splitter stores distances and source normals as floats. The retained
piece interpolates normals at the seam. For each new outside fragment,
`0042e000` / `0042f360` call `CreatePatchDrawSurface`, which smooths a
copy and recomputes normals from the new controls. The v50 surface loop
at `0042e83e` also visits appended fragments: if the overwrite leaves
only seam and zero controls within the fog volume, that fragment receives
the same fog ID. If the zero controls lie below the lower plane, the
appended fragment can instead split a second time. Append that new piece
after the other first-pass fragments in BSP and full-source validation.
`original_sloped_fog_fragments_and_translated_pivots`
checks both the normals and the fog IDs against serial Wine.
Overlapping fog surfaces were compared separately below. In the original
OpenGL client under Wine, a v51 `FogN01` brush covering X=0…80 with the
viewer at `(48,80,80)` raised mean RGB in a 380×380 wall crop from
`(105.7,91.9,74.3)` to `(113.9,100.9,84.3)` when `NoFog` changed from
1 to 0 on the same SLV. This checks a single planar volume.

### Embedding models and effects

Append these entities to the room fixture and compile with `--textures`
pointing to the installed `Data/Textures` directory:

```
{ classname map_model model players/baster.smd origin "64 64 60" angle 270 }
{ classname map_effect clefname LampFlareN90 origin "80 80 80" }
```

The [SMD reader](../shinemap/src/slv/mesh.rs) looks under the sibling
`models/` directory, matching components case-insensitively. Missing assets,
ambiguous names, symlink components and nonrigid bind matrices fail the build.
Each drawable bone supplies a kind-3 mesh with its first skin, local indices,
split UV seams and no baked page. Nonzero `angle` overrides `angles`.
The [installed-data test](../shinemap/tests/mesh.rs) compares 193 meshes
from five maps. Material names, UVs, indices, positions, normals and bounds
matched bit-for-bit on Linux x86-64. The compiler models the float stores in
`0044b390`, including the singular Euler angle literal `1.570795`, and combines
placement and joint matrices before transforming vertices. ShineNative retains
its existing animation arithmetic. See [the Cross rebuild](#rebuilding-cross)
for a locally verified replacement for its missing `decor/viz01.smd`.

In legacy builds a `map_effect` requires a `ClientEffect` or `Flare`
section. An empty `Flare` section still registers the point, even when
there is no usable reference for a linked flare. The v50 compiler gives
a linked point flare with zero power a default power of 200. The v51
compiler registers a default texture instead (`00438340`); an unpowered
point consumes no light style. The [Wine tests](../shinemap/tests/parity.rs)
cover both versions, including absent references and fixed RGB. The v50
reference hashes zero the two uninitialized texture shifts in this room.

`level/armor.smd` contains a detached pair of empty joints. The compiler
checks that every drawable bone reaches the model root and rejects cycles
even among empty joints. A fresh Wine BSP at `(80,80,80)` with yaw 45
also showed that v50 transforms the two unused vertex slots to the entity
origin while v51 leaves them at world zero. Both include them in mesh
bounds. `original_armor_with_detached_joints_and_unused_vertices` checks
the complete decoded results in both versions.

The [effect writer](../shinemap/src/slv/effect.rs) uses `clefname` for
standalone effects. It also appends kind-4 records for planar world faces
with SES flares. Cached `0042a940` computes the vertex mean plus the normal
times `Offset` (default 1), copies fog and texture indices, and links the
face at +128. LIGHT assigns up to 128 breakable styles starting at 128
and uses point emission. The comparison covers position, RGB and direction
for 135 standalone records in seven levels, all bit-exact. Inline flares
follow their model's faces, use model-local coordinates and share the world
style counter. `RgbStyle 'LightStyle'` uses the same octal, hexadecimal
and decimal prefix rules as `SurfLStyle`. `RgbStyle 'Fixed'` accepts
named colors and defaults missing numeric channels to white before
normalization. In 22 v50/v51 probes all decoded records matched. Two
additional black flares exposed unwritten stack values: `0042a940` skips
the output assignment at zero peak. Rust stores black, which also avoids
the spurious switched lighting seen in the v50 probe. Complete SES
validation and original-game light intensity remain unverified.

On a six-wall room with a single `a_city_1/SR1` flare, offset 4,
`SurfLight = 80`, `ColorScale = 1` and `RgbStyle 'Fixed' (0 0 0 1)`,
six repeats and six world message lengths (1–32 bytes, powers of two)
gave the same raw RGB words within each Wine version. The v50 green
and blue channels read 16 and 0.1, producing six switched rectangles.
All three v51 channels were below 1e−30 and only `SSurfaces` differed
from Rust. These observed stack values are specific to the test setup.

### Compiling visibility

```sh
target/release/ShineMap --output visible.slv +bsp +vis shinemap/tests/fixtures/room.map
target/release/ShineMap --export-portals shinemap/tests/fixtures/room.map room.spt
target/release/ShineMap --from room.slv --output fast.slv +vis -fast room.spt
target/release/ShineMap --format 51 --export-portals shinemap/tests/fixtures/room.map room51.spt
```

The combined command passes the generated portal text directly to VIS
(`PRT1` for v50, `SPRT1` for v51). Both CLI exports use Windows line
endings. The standalone command checks the cluster count and retains unrelated stored
payloads. Use an SPT from the same BSP build: equal counts cannot prove that
the geometry matches. `-fast` skips separator clipping; `-nosort` retains
input portal order. The [Rust implementation](../shinemap/src/vis.rs) uses
an explicit traversal stack and version-specific clipping. The corpus test reconstructs
the complete decoded visibility lump from **existing** PVS rows. It checks
hearability, offsets and compression independently of portal flow.

ShineRadiant's `RunBspCommand` (`00419fb0`) saves the map, expands the
project command (`00419c20`) and sends it to the process client or runs
a batch file. In `Bin/srad/ShineRadiant/Shine.se1`, FullVis runs BSP,
plain VIS and LIGHT separately. FastVis adds `-fast`. Objects and Relight
skip VIS by updating the objects in an existing BSP, with LIGHT added for
Relight. The [TrenchBroom profiles](../shinemap/trenchbroom/README.md#compile)
combine the corresponding stages and write separate files for edits.

The guide recommends `+vis -level 4` for final builds. Both binaries parse
the number (v50 `004370d0`, v51 `0043cd40`), but neither flow reads it.
The v50 setting at `01d47cfc` is only written; the v51 setting at `01eabc78`
is read for logging by `0043cf30`. Rust accepts a signed integer here.
It leaves `-fast`, sorting, passage selection and checkpoint identity
unchanged. Use plain `+vis` for exact visibility.

The v50 writer follows the portal list at the first endpoint (`00432290`).
Splitting a portal relinks both endpoints, which can change the order
in a leaf already visited. The CLI matched 61 staged v50 sidecars
byte-for-byte, including `fullvis` after clearing explicit detail bits
as in the original `-fulldetail` run. Five other staged sidecars lacked
matching source fixtures in this comparison.

`--export-portals` shares the default BSP preparation path with combined
compilation. In particular it registers moving models and groups in MAP
order before moving group brushes into the world. The `ht_dm2`
regression compares standalone fast VIS against the combined archive
in both formats. Equal cluster counts alone do not establish that the
portal files belong to the same BSP.

For a BSP built with `--legacy-bugs`, use the same flag with
`--export-portals` and `--check-leaks`. For unsupported curve
combinations the legacy path warns and skips the brush, while
the default path rejects it. Use the same `--textures` path for both.
Portal export still requires a successful flood, as in `+bsp +vis`.
`--check-leaks` still reports a leak with exit code 1 and writes the
requested trail even when a legacy BSP-only build could continue.
Across both versions the legacy check reported all 174 curve builds
as sealed, reproduced ten original leak trails byte for byte and wrote
no trail for either map without a usable seed.

Standalone VIS also accepts the observed v51 `SPRT1` variant. Its header
adds a boundary face count after the cluster and portal counts. Each portal
has a hint bit after the two cluster IDs and at most 31 vertices (`0043b7c0`).
Setting every hint to one in four reference corridors preserved `SVisibility`
under original v51 VIS. Each trailing face contains a vertex count, one
cluster ID and a winding. These faces constrain merging without adding
graph edges.

Exact SPRT1 VIS builds a visibility mask for each pair of consecutive
directed portals (`0043ad60`). It intersects the two reachability sets,
then clips candidate windings against separators from both directions.
The traversal intersects these masks with the remaining candidates at
each step (`0043a270`). `+vis -nopassage` or `[VIS] NoPassage=1` selects
direct flow (`00439970`), which uses the destination radius for both
sphere tests. Passage flow uses the source radius for the reverse test.
`-fast` skips both exact paths. PRT1 continues to use direct flow.
Rust intersects the two reachability rows before testing a passage,
skips unreachable pairs and stores only nonzero 64-bit words when that
saves space. The 256 MiB limit applies to the resulting table, including
its indices. Use `-nopassage` if the graph still exceeds this limit.

Both v51 paths use 32-point clipping buffers and the parent source
winding to construct separators. They cache each direction separately.
Portal planes use edges based at the second point (`0043b140`).
Clipping classifies vertices before storing signed distances as floats.
It retains the intersection fraction at higher precision until storing
the new coordinates (`004391e0`, `0043a7f0`). Passage construction takes
the first valid separator per edge; recursive clipping considers all
valid pass vertices (`00439915`).

`CreatePassages` calls `0043a7f0` at `0043afbb`. Despite its inventory
name `ClipVisWindingInPlace`, this helper writes a separate output winding.
The caller copies that output back only when the helper returns its address.
A null result rejects the candidate; returning the input preserves it.
The direct flow clippers instead draw from three winding slots starting
at frame offset `0x1014`, with strides of `0x98` (v50) and `0x184` (v51).
Their three availability flags start at `0x11dc` and `0x14a0`, respectively.
If the first candidate is rejected partway through, subsequent siblings
reuse only the planes collected before rejection. Continuing the list
would hide clusters visible in the original output.
Unless `-nosort` is set, both versions order directed slots by reachability
count. v51 includes discarded slots with count zero. The original sort's
tie order (v50 `00453bde`, v51 `0046fa64`) matters because each completed portal
can prune later searches.

Use `--format 51 --output merged.slv +bsp +vis -merge room.map` or
`--from room51.slv --output merged.slv +vis -merge room51.spt`.
`[VIS] Merge=1` enables the same pass. The compiler tests adjacent leaves
through unhinted openings, checking both sets of boundary and portal
planes with a 0.2-unit tolerance. It joins compatible directed portals
to the same destination and expands visibility to the original BSP
cluster IDs before computing hearability (`0043bfd0` through `0043c9a0`,
`0043b260`). Rust rejects merged lists exceeding 128 faces or 128 portals.

The four original corridors matched decoded `SVisibility` in both exact
and fast merge modes. For the six community maps, export v51 sidecars
without `--textures` as `maxroom.spt`, `ht_dm2.spt`, `ruscus58.spt`,
`ht_dm1-source-only.spt`, `terzon01.spt` and `customs.spt`. Set
`SHINEMAP_COMMUNITY_SPRT_DIR` to that directory for the ignored
`community_merge_counts` test. All six matched original merged leaf and
active portal counts. Original `-merge -fast` faulted under Wine after
logging those counts, so the logs cannot establish final visibility parity.
Rust standalone and combined fast merge builds matched each other on all
six maps. ShineNative loaded all six after `+light -notrace`. The rounded
SPRT1 export for `customs` includes a five-point boundary whose first
three points are collinear. The reader retries with the largest triangle
in the fan for boundary geometry. For `terzon01`, Wine
reported 11,880 active portals and 211 merged leaves after the near-coplanar
routing fix. Older exports produced 11,892 or 11,888 and 204 merged leaves.

For an opening between clusters, `00436520` and `0043b140` leave a zero
plane when the first three vertices are collinear. Validate the rest of
the polygon with the fan, then keep that zero plane for flow. The two
neighbors see each other directly; the strict facing test stops further
flow through the opening. Using the fan normal for `Summoning`'s v50
opening from 172 to 188 added 345 PVS bits and 23 PHS bits. Older
checkpoints for affected graphs require a fresh checkpoint file.

Exact VIS comparisons used identical Rust-generated BSP and SPRT1 inputs
with original v51 `+vis -threads 1` under Wine and Rust `+vis -threads 4`.
MaxRoom, `ht_dm2` and `ruscus58` each matched decoded `SVisibility`
byte-for-byte in default, `-merge` and `-merge -nopassage` modes.
The release test `v51_community_visibility` checks these nine results
with four Rust workers using `SHINEMAP_COMMUNITY_SPRT_DIR`.
On `ht_dm2`, v51 `-nopassage` and `-merge -nopassage -nosort` also
matched the original. The v50 compiler and Rust matched default and
fast VIS on identical PRT1 inputs for all three maps.
These comparisons isolate VIS from source-map and BSP differences.

A separate bounded v51 comparison used 20 sealed oblique rooms (10–26
clusters) and 12 staggered corridors (22–64 clusters). Each standalone
`+vis` run used identical BSP and SPRT1 inputs, `-threads 1` in Wine
and Rust, and a ten-second timeout. The rooms covered `-merge`,
`-nopassage`, both together and both with `-nosort`. The corridors also
covered `-merge -nosort` and `-nopassage -nosort`. Another 28 runs on
the 39- and 59-cluster corridors exercised `[VIS]` booleans, duplicate
keys and sections, `TestLevel` and explicit switch precedence.
All 180 runs completed. All 2,700 decoded entries matched, with zero
differing bits across 5,692 PVS rows and 5,692 PHS rows.

The asset-free [parity tests](../shinemap/tests/parity.rs) pin the input
portal bytes and decoded `SVisibility` hashes. In the 26-cluster room,
`-merge` joined one leaf and four portals; adding `-nopassage` changed
three PVS bits. In the 39-cluster corridor, `-nopassage -nosort` differed
from `-merge` by 11 PVS and seven PHS bits. These exact-flow comparisons
exclude `-fast` and zero-portal inputs.

For larger graphs, the release tests ending in `_v51_vis_modes` rebuild
SPRT1 from community sources without textures and verify the input hash
before comparing four-worker Rust against standalone single-worker Wine.
Set `SHINEMAP_HT_DM1_MAP` to the source MAP and `SHINEMAP_HT_DM2` to a
directory containing `source.map`. The 879-cluster `ht_dm1` test covers
all seven nonempty combinations of `-merge`, `-nopassage` and `-nosort`.
On the merged graph alone, selecting `-nopassage` changed 3,107 PVS bits
and 11,302 PHS bits in Wine. The 827-cluster `ht_dm2` test covers
`-nosort` alone and paired separately with `-merge` and `-nopassage`.
All ten one-worker comparisons finished within the 95-second per-process
limit. Across 8,634 row pairs both visibility and hearability matched.
The only archive byte differences were the unused SPCK header word and
padding after directory names.

Set `SHINEMAP_RUSCUS58_MAP` to the community MAP for the corresponding
782-cluster test. The older 783-cluster export is a separate reference.
With `-nopassage`, Wine exceeded 95 seconds but finished in 137.17 seconds
on a retry capped at 300 seconds. One-worker Rust took 54.92 seconds.
All 782 PVS/PHS pairs and all 15 decoded entries matched. Wine reported
112 merged leaves and 5,192 active portals for `-merge -nosort` and
`-merge -nopassage -nosort`. Retrying `-merge -nosort` with a longer
bound completed in 225.84 seconds under Wine. All 782 decoded PVS/PHS
pairs and 15 entries matched Rust. Cached and uncached Rust produced
identical 420,371-byte archives. In a separate serial comparison the
cache reduced user CPU time from 131.38 to 87.92 seconds. Both unsorted
direct modes exceeded 1,800 seconds in Wine, leaving the input archives
unchanged. For `-nopassage -nosort` the cached and uncached Rust outputs
matched byte for byte (423,072 bytes).

On v50 `terzon01` (1,665 clusters, 6,424 portals), original four- and
eight-worker runs using identical PRT1 bytes differ by 107 PVS bits in
49 rows and 237 PHS bits in 62 rows. The four-worker original differs
from Rust by 126 PVS and 21 PHS bits; the eight-worker original differs
by 231 and 258 respectively. All 14 other decoded records match.
The single-worker Wine reference finished in 1,696.82 s. Rust matched
all 524,562 visibility bytes (zero PVS and PHS differences) and the entire
548,388-byte archive after restoring unused SPCK bytes. Use this serial
reference for `SHINEMAP_TERZON01_V50` in the release regression test.

On v51 `customs` (2,610 clusters, 9,447 portals), single-worker Wine took
1,357.26 s and six-worker Rust took 110.32 s on the same BSP and SPRT1.
All 15 decoded entries matched, including all 1,330,312 visibility bytes.
Restoring 664 unused padding bytes reproduced the 1,041,544-byte archive.

On v50 `customs` (2,620 clusters, 9,456 portals), single-worker Wine took
7,478.90 s and six-worker Rust took 214.41 s on the same BSP and PRT1.
All 15 decoded entries matched, including all 1,329,778 visibility bytes
(zero PVS and PHS differences). Restoring 538 unused SPCK name bytes
reproduced the 1,029,161-byte archive. The original eight-worker run
took 1,585.71 s and differed from the serial result by 637 PVS bits in
143 rows and 175 PHS bits in 95 rows. Concurrent workloads varied.

`--format 51 --export-portals` writes SPRT1 with Windows line endings.
The rebuilt tree carries hints from surface flags `0x20` and `0x100`;
`0x20` also increases the face's split score by 1000 (`0042d7f0`).
The writer visits the front subtree first, relinks both endpoints when
splitting portals, and reverses boundary windings for the second endpoint
(`00433100`, `00432cb0`, `00434530`). The exported bytes matched 79 staged
v51 files and two fresh bendhall builds under Wine, one for each flag.
The fixtures include repeated room layouts. A separate 2,200-unit hall
mixed `0x20` and `0x100` on dividers near the 1024 and 2048 cuts. All 24
v50/v51 BSP builds matched every decoded record, and all 22 emitted
portal files matched byte-for-byte. The 0.1-unit divider left no usable
seed in either original; legacy mode retained its initial BSP. The
0.25-unit divider produced seven clusters in v50 and one in v51.
[Portal regressions](../shinemap/tests/bsp.rs) also cover tilted sides,
detail, clip and water. For all 21 nonempty portal sets, exact VIS with
four Rust workers matched every decoded record from single-worker Wine.
Moving the spawn from `80 80 80` to `8 80 80` inside the west wall
exposes the first BSP separately: both originals retain it when there
is no valid flood seed. All 24 additional legacy builds matched every
decoded record, including the initial node bounds and brush assignments.

`BuildBrushWindings` (`00401480` / `004014c0`) clips each base winding
against the other source planes before computing bounds. v51 `004306b0`
also generates edge bevels. Ten octagonal brush layouts varied side lean,
cap slope and ring symmetry. Each was tested alone, overlapping another
oblique brush, and with a fractional overlap across X=1024 and Y=-1024.
Across both versions, all 60 BSP builds matched Wine (840 decoded entries),
as did all 60 portal files after CRLF conversion and all 60 exact VIS builds
(900 decoded entries, four Rust workers against one Wine worker).
`oblique_octagons_match_wine_bsp_portals_and_exact_vis` retains eight
cases, including a 38-cluster layout with 117 portals. These comparisons
cover the emitted geometry and visibility. Intermediate windings were
not captured.

### Baking lighting

Add light entities to a sealed room, for example:

```text
{ "classname" "light" "origin" "45 52 96" "light" "60" "_color" "1 .3 .12" }
{ "classname" "light" "origin" "118 110 64" "light" "55" "_color" ".15 .4 1" }
```

```sh
target/release/ShineMap --textures ../NMG/HTT/Data/Textures --output lit.slv +bsp +vis +light -extrawide lit.map
target/release/ShineMap --textures ../NMG/HTT/Data/Textures --output relit.slv +light room.slv
SHINEMAP_BIN="$PWD/target/release/ShineMap" cargo test --locked -p shine-launcher --test shinemap_lighting --test shinemap_movement --test shinemap_collision -- --ignored --skip load_rebaked_levels
```

BSP packs 128×128 lightmap pages and writes lightmap coordinates.
The [baker](../shinemap/src/light.rs) validates the stored rectangles
and writes RGB pixels, vertex colors, switched style spans and grid lighting.
v51 removes nearly collinear patch rows and columns, then resamples at
the material spacing. In `--legacy-bugs` mode, `004295d3` retains the last
horizontal edge vectors and midpoint. Each vertical span replaces just
one component with its Z calculation, starting at slot zero and advancing
two slots per accepted span. The Rust implementation models the shared
edge slots without writing outside its arrays. The first span often
reaches 127 rows, but a narrow patch can pass immediately. Moving one
row from Y=56 to 57 changed the test patch from 2×3 to 2×5 samples.
All 36 completed volume builds matched Wine: twelve layouts from three
through thirteen rows with zero, one and two bounces. A separate seven-row probe (Y=48 through
54 in unit steps) exited with code 5 in Wine after writing the portal
file. Twelve fresh runs reproduced the exit even with BSP alone, before
LIGHT could run. The patch controls use X=60,64,68 and Z=64 except at
Y=49 where Z=67. Rust produced a level; there is no reference archive for that case.
ShineNative loaded that output and all 48 standalone volume relights.
Only v50 retains quadratic interpolation from even control
points for otherwise unmatched archived grids.
The installed `PONR` and `halls` maps have 374 lightmapped patches between
them, including even dimensions. Both maps relit in classic and volume
mode with the v51 grid checks enabled. ShineNative loaded all four copies.

It supports point and target-directed lights, area emitters, sky lighting and
opaque shadows from the BSP and rendered world faces. `-nosurf` retains
BSP solid tests but skips shadow facets. This can change lighting even
on structural brushes, especially around edges. `-extra` doubles both sampling dimensions;
`-extrawide` also filters adjacent blocks. `-border` marks atlas rectangle
edges in red for inspection. `-notrace`
skips surface shadow tests; grid lights still trace. With `--textures`, area
emitters use `SurfColor` or peak-normalized STX average RGB. Missing color
data defaults to white. The [renderer test](../tests/shinemap_lighting.rs)
loads both static and switched lighting. The two colored lights above were
also tested in both OpenGL backends. See the differential tests below for
the point-light cases verified against the original.

LIGHT checks switched light rectangles in file order against ShineNative's
`build_style_atlases` limits: 65,536 records and 256 pages of 128×128
texels. Fragmentation can exhaust these pages even when the data lump
fits. In a `blade.slv` object edit with an extra light, `-notrace` expanded
the switched lighting beyond the page limit. Retrying with tracing enabled
produced a loadable level.

On the recovered `blade.map` BSPs, serial Wine `+light -notrace` v50
faulted at `0043c626` (exit 8) and left the input unchanged. The fault
does not identify the first overflowing page. v51 returned success and
wrote 29,893 rectangles, 14,685,747 style bytes and 366 pages. Replaying
the runtime skyline allocator on those records first exceeded 256 pages
at zero-based rectangle 12,101. A diagnostic Rust build with relaxed
page limits reproduced both v51 style entries exactly. Production Rust
rejects v50 at rectangle 12,439 and v51 at 12,101 even in legacy mode.
Run `recovered_blade_stops_at_first_unloadable_style_page` in release
mode with `SHINE_TEST_DATA_DIRECTORY` set to the installed `Data` directory.

Standalone `+light` reconstructs the world from v50 or v51 disk records, including
inline origins, planar geometry, patch control grids and `SObjects`. It
traces indexed mesh shadows and updates kind-3 vertex RGB while preserving
alpha (`00439300`, `0043b9c0`; v51 `0043fb72`). Indexed facets combine
adjacent triangles with a shared reversed edge and a compatible plane.
Volume casting also checks the cyclic triangle planes of the quad.
Alternate planar
geometry receives the updated page coordinates. Unrelated payloads keep
their stored bytes. For a compressed entry updated in place, the writer
can also keep the existing stream if its declared length matches and a
bounded decode exactly equals the new bytes. This preserves alternative
valid LZSS encodings. Changed entries are recompressed, and the writer
still checks every baked entry by reading back the final archive.

Standalone LIGHT without `--textures` rebaked all 29
installed v50 maps. ShineNative loaded each copy and checked its surface page
references. This check does not compare the new pixels to the originals.
To check a directory of rebaked copies with ShineNative:

```sh
SHINEMAP_RELIT_DIRECTORY=/path/to/copies cargo test --locked -p shine-launcher --test shinemap_lighting load_rebaked_levels -- --ignored
```

### Exporting world collision

```sh
cargo build --locked --release -p shinemap
target/release/ShineMap --export-collision shinemap/tests/fixtures/room.map room-collision.slv
```

This writes a new [SLV archive](../shinemap/src/slv/collision.rs) for offline
collision tests. Use a fresh path. Input must be sealed. Inline brush models
are supported. The compiler rejects patches, curved brushes and missing flood
seeds. It uses resolved contents, fallback texture
references (`-1`) and empty draw arrays. No lighting, visibility or render
surfaces are generated. Do not install these files as playable maps.

The compiler reads back every decoded entry before writing. To test the
fixture through ShineNative's `PreparedLevel` reader and run point and box
traces against all six walls, build the compiler as above and run:

```sh
SHINEMAP_BIN="$PWD/target/release/ShineMap" cargo test --locked -p shine-launcher --test shinemap_collision -- --ignored
```

### Recovering editable geometry from a v50 or v51 SLV

```sh
target/release/ShineMap --decompile-map ../NMG/HTT/Data/Maps/halls.slv halls.map
target/release/ShineMap --check-geometry halls.map
target/release/ShineMap --textures ../NMG/HTT/Data/Textures --output halls-rebuilt.slv +bsp +vis -fast +light -notrace halls.map
```

The [exporter](../shinemap/src/slv/decompile.rs) associates `SModels` with
`SObjects` by `*N`, reverses the compiled brush lists and restores inline
geometry and texture offsets around the entity origin. It reconstructs
brush half-spaces from `SBrushSides` and `SPlanes`, clips each candidate
face to discard bevels, and inverts the two `STexInfo` axes to obtain
classic texture shifts, rotation and scales. Negative texture indices use
the placeholder `common/clip`. The CLI reports fallbacks, approximate
projections and omitted zero-thickness brushes.

For diagonal faces with misaligned textures, try:

```sh
ShineMap --decompile-map --preserve-axes Data/Maps/konst.slv konst.map
```

On a 45° plane, rounding three generated MAP points to floats can make
one normal component slightly larger than the other. The compiler then
can select different coordinates for the texture or its lightmap.
On an X/Z tie the texture projection drops Z and the lightmap drops X.
This option keeps the first point and rounds the two edge vectors to
whole units when the reconstructed float normal loses precision on an
exact two-axis diagonal. It accepts the replacement only when the
recomputed float normal matches the normalized archive plane. The count
reports adjusted source faces. Plane interning, editor changes and BSP
splits can still affect the final result. Rebuild BSP, VIS and LIGHT
together: even a small plane correction can change portal coordinates.
The default export keeps its existing point spacing.

The exporter tries nearby float angles, half and full turns, and signed
scales. It accepts a correction only when both projected XYZ axes compare
equal to the stored values. Across the 31 shipped SLVs this reduced
face-axis mismatches from 6,488 to 370 before MAP serialization. In all
370 remaining cases the two rows restricted to the selected coordinate
pair have zero determinant. This check excludes offsets and treats signed
zeros as equal.

All 370 use a nonzero component along the axis that classic MAP omits
for the face normal. Every one shares a texture index with another side
of the same brush. For example, `konst` brush 359 uses record 798 on
both −X and +Z. Its first texture axis points along Z, which a +Z face
cannot encode at any rotation or scale. The exporter reports these
cases separately and skips the rotation search. All 31 MAP exports
remained byte-identical.

Matching the stored plane and texture indices against `SSurfaces`
found no planar match for 352 of the 370 sides. The other 18 matched
22 planar surfaces within their inline models: 14 in `Orcstone` and
eight in `scf`. Each surface's stored vertices vary along only one
coordinate, giving zero area. This check concerns the shipped geometry;
editing a brush can expose a previously hidden face.

Computing the inverse rotation and scale in double precision before
storing MAP floats removed platform-dependent choices between equivalent
projections. Linux x86-64 and Windows GNU x86-64 under Wine exported
byte-identical MAP text for all 31 shipped levels.

The result is an approximation. Near-coincident bevels and narrow slivers
are filtered heuristically. Original plane points, face order, groups,
comments and pre-SES material settings are lost. Each kind-2 surface
becomes a `patchDef2` grid with stored XYZ/ST, including fog fragments
and generated curves. Inline controls are assumed to be model-local.
Model and effect entities still require external assets. Rebuild through
`+bsp` to edit geometry; use `--export-objects` below for property edits
that preserve the existing BSP, VIS and LIGHT records.

On 378 staged SLVs, using the recovered maps as unmodified `+bsp -onlyobjs`
inputs passed the geometry checks and preserved every archive byte. This
checks compatibility with the archived geometry; that command reuses
the compiled data. Full rebuilds can change brush order within groups,
plane numbering, triangulation, visibility and lighting.

All 31 installed levels exported and passed `--check-geometry`, covering
36,348 brushes and 2,222 patch grids. Four zero-thickness brushes in
`Orcstone` and one in `Summoning` were omitted. BSP rebuilt 27 levels
with installed assets and two (`mining`, `trial`) using fallback dimensions
because `e1u1.stx` was unavailable. This sweep excluded `Cross` and `PONR`
because of missing SMDs. All 29 rebuilds completed
v50 BSP, fast VIS and LIGHT and passed ShineNative's `load_rebaked_levels`
test. `blade` required traced lighting because `-notrace` exceeded the
256 switched-style atlas limit; the other 28 used `-notrace`. Original
archive equality remains unverified.

For `esut`, `ruiner`, `Site667` (v50) and `halls` (v51), the
`recovered_spawn_maps_keep_objects_brush_bounds_and_patch_controls`
regression checks original object text, 2,591 ordered brush bounds
(within 0.01 world units), and the dimensions and exact XYZ/ST bytes of
442 patch grids, including duplicates. This checks axial bounds only;
sloped faces can still differ.

### Approximating installed bakes

For `konst`, use normal sampling on the shipped BSP:

```sh
ShineMap --legacy-bugs --textures Data/Textures --output konst-wine.slv +light -x87 -point 0.75 Data/Maps/konst.slv
```

This matches all 19 decoded entries from single-worker v50 Wine. Both
produce the shipped lightmaps and grid but keep 1,710 switched rectangles
instead of the installed 505. To crop styles independently, use:

```sh
ShineMap --textures Data/Textures --output konst-relit.slv +light -x87 -legacyfans -point 0.75 -stylesmin 5 Data/Maps/konst.slv
```

This fitted relight reproduced all 2,314,615 bytes of the installed
archive. LIGHT recalculates the samples; the writer preserves padding
and reuses compressed payloads after checking their decoded contents.
`-legacyfans` selects the original planar shadow calculation without
enabling the other legacy behaviors. The original v50 executable does
not support `-stylesmin`. The historical command remains unknown.

To test the same settings on editable geometry, use separate commands
so BSP can reproduce legacy geometry while LIGHT can crop the styles:

```sh
ShineMap --decompile-map --preserve-axes Data/Maps/konst.slv recovered.map
ShineMap --legacy-bugs --textures Data/Textures --output base.slv +bsp recovered.map
ShineMap --legacy-bugs --textures Data/Textures --export-portals recovered.map recovered.spt
ShineMap --textures Data/Textures --output lit.slv +light -threads 4 -x87 -point 0.75 -stylesmin 5 base.slv
ShineMap --from lit.slv --output recovered.slv +vis -fast recovered.spt
```

The final v50 level loaded in ShineNative. In the original client the
recovered geometry and fitted lightmaps differed from the shipped level
at 22 of 207,387 stable pixels in one spawn view. Fast VIS is an
empirical choice for this map. Use the same MAP for BSP and portal
export, including after any edits.

For these five levels, use `--legacy-bugs +light -x87 -extrawide` with
the additional scales below. These are empirical settings. The original
build commands are unavailable. For example, to relight a copy of the
installed v51 `halls` using its existing BSP:

```sh
ShineMap --legacy-bugs --textures Data/Textures --output halls-relit.slv +light -x87 -extrawide -point 0.61 Data/Maps/halls.slv
```

| Level | Extra LIGHT options | Different `SLighting` bytes vs installed BSP's original bake |
|---|---|---:|
| `ruiner` | `-area 0.785` | 0 / 491,520 |
| `esut` | `-point 0.7` | 0 / 344,064 |
| `Site667` | none | 278 / 491,520 |
| `PONR` | `-point 0.8` | 0 / 2,457,600 |
| `halls` | `-point 0.61` | 2,723 / 1,179,648 |

`ruiner` and `PONR` match all 17 and 19 decoded entries respectively. Grid and vertex data match on
the first four levels. Switched light styles on `esut` and `Site667`
differ from the shipped data. A fresh single-worker original `esut`
bake also changes the shipped styles. For `esut`, omit `--legacy-bugs`
and add `-stylesmin 5` to recover all 20 shipped entries. On `halls`,
Rust matches all 20
entries from fresh single-worker Wine runs with normal, `-extra` and
`-extrawide` sampling. The table compares relights of stored geometry;
rebuilding from a recovered MAP can change both geometry and atlas layout.

### Recovering v50 collision contents

On v50, a hidden solid with `Trans` on its faces would become a window
when recompiled. The exporter clears `Trans` only when every recovered
face has `NoDraw` and the v50 contents calculation would make this
substitution. It reports the affected brush IDs. This restores brushes
89 and 168 in `ruiner`, including the `T00/CLGAUGE` face where a solid-only
trace previously travelled one unit too far. Visible materials keep
their surface flags, so recompiling can still change their contents.
Across the 29 shipped levels rebuilt at their stored versions, all
118 corrected brushes retained their original contents. Of 33,481
rebuilt brushes, 216 still differed in contents. All 29 object entries
matched byte for byte. Separate runs below cover `PONR` and `Cross`.

For recovered v50 maps, use `--keep-v50-contents` on both the initial
build and subsequent full-source object edits:

```sh
ShineMap --decompile-map Data/Maps/ruiner.slv ruiner.map
ShineMap --keep-v50-contents --legacy-bugs --textures Data/Textures --output rebuilt.slv +bsp +vis +light -x87 ruiner.map
ShineMap --keep-v50-contents --legacy-bugs --textures Data/Textures --from rebuilt.slv --output edited.slv +bsp -onlyobjs ruiner.map
```

This Rust recovery option preserves a uniform resolved brush mask of
`1`, `0x08000001`, `0x08000008`, `0x08000020` or `0x08000040` when
`Trans` alone would add translucency or replace solid with window. It
leaves the texture flags intact. It applies to world and inline brushes,
including newly edited brushes with those masks. Leave it off for normal
authoring. It requires v50 and excludes `-fulldetail`.

The option resolved all 216 differences, including structural brush 65
in `Summoning`. With recovered `viz01.smd` and `tank.smd`, all 31
stored-version BSP rebuilds matched the ordered contents of all 36,348
recoverable brushes and every `SObjects` entry. Five zero-thickness
brushes were omitted. Full-source `-onlyobjs` reproduced all 31 rebuilt
archives unchanged. The geometry check compares the emitted float planes:
using construction distances instead rejected unchanged brushes near
integer snapping thresholds in `dl`, `rng` and `run_ctf`.

For a matching v50 reconstruction, restore omitted solid inline brushes
from a trusted original **after** compiling and lighting the level:

```sh
ShineMap --restore-inline-collision Data/Maps/Orcstone.slv rebuilt.slv playable.slv
```

`Orcstone` has four collision brushes that reduce to lines. The command
copies their exact plane pairs and texture records where needed, restores
brush order and adjusts inline model and leaf references. It checks for
identical objects, matching brush contents and side counts, compatible
inline hulls and the expected leaf layout. It rejects missing world
brushes, linked textures on restored sides and repeated restoration.
Keep `rebuilt.slv` for edits and relighting: the restored archive can
contain distinct planes within LIGHT's merge tolerance. The MAP itself
continues to contain only editable solids and patches.

`Summoning` needs a separate final step because brush 67 belongs to
the world. For a matching v50 rebuild use:

```sh
ShineMap --restore-world-collision Data/Maps/Summoning.slv rebuilt.slv playable.slv
```

This supports one omitted zero-thickness window brush linked to one
world leaf. The command matches that leaf by bounds, contents and
surviving brush references, verifies the neighboring hulls, then
inserts the original brush in trace order. It updates brush indices
in the rebuilt leaves, inline models and fog records. Missing or
ambiguous matches fail. Use `--keep-v50-contents` during the rebuild
to preserve the shipped solid mask on brush 65 as well. Keep the
unrestored build for editing and relighting.

The [ShineNative test](../tests/shinemap_collision.rs) traces from all
29 Deathmatch spawn points in those four maps. With `SHINEMAP_BIN` and
`SHINE_TEST_DATA_DIRECTORY` set, run `cargo test -p shine-launcher --test
shinemap_collision -- --ignored`. All 696 world brush traces matched
start/all-solid status and hit distance within 0.01 units (six axial
directions, a point and an eight-unit half-size box, solid-only and
solid-plus-window masks). These traces exclude patches and movers.

### Recovering a missing rigid model

`--recover-model` reads the first instance of a named `map_model` from
an SLV and writes a single-bone SMD for the compiler. Run this in a
separate project with the original level and its assets:

```sh
ShineMap --recover-model Data/Maps/PONR.slv tank.smd Data/models/tank.smd
ShineMap --decompile-map Data/Maps/PONR.slv PONR.map
ShineMap --format 51 --legacy-bugs --textures Data/Textures --output rebuilt.slv +bsp +vis +light -x87 PONR.map
```

The output directory must exist and the file must be new. The name
argument matches the entity property case-insensitively. The command
assumes one mesh per `map_model` in entity order and rejects mismatched
counts. The SLV does not record explicit ownership. Inspect the result
before using it, especially on levels with multi-bone models. Recovery
undoes the first placement and preserves split UV vertices, triangles
and material. It cannot restore original animation, alternate skins,
joint hierarchy or precision lost in the placement. Use this file as
compiler input only.

On `PONR`, the original Windows v51 compiler accepted the recovered
`tank.smd`. The Rust and Wine BSPs agreed on all 14 entries and the
1,315-cluster, 4,177-portal SPRT1 file after newline conversion. Preserving
extended products before subtraction at `00430329` fixed six small
normal components in `SPlanes`. Exact VIS also matched all 15 entries
against single-worker Wine, including 208,567 bytes of `SVisibility`
(FNV-1a `b82667e3c776396b`).
Against the shipped level, all four meshes retained their UVs and indices.
Three placements matched all positions and normals exactly; the fourth
differed by at most 0.000245 units per coordinate and 0.0000001 per normal
component. See the [placement tests](../shinemap/tests/mesh.rs).

For standalone v51 `+light -vol -x87`, the `t12/hole05y6`
panels on page 48 exposed an important distinction. `0045f3d0` uses the
coverage buffer only when clipping pixels along beam edges. Interior
pixels can still receive full light on a panel with zero measured area.
For example, surface 4494 at local (10, 2) receives RGB (171, 169, 169)
without radiosity and (255, 254, 254) with one bounce. Storing the edge
vector before the facet cross product (`0045b46d`) also fixed 234
coverage differences on four fan surfaces. All 548,104 world coverage
samples then matched a zero-bounce Wine capture at `0045ea94`.
The RGB buffer also matches for all 548,104 samples in both Rust paths.
Standalone LIGHT reconstructs the outer portal box from the root `SNodes`
bounds. At water patch 35, (11,4), retaining the x87 residual through the
intersection gives Y = −2186.870849609375. On surface 1714, accumulating
the projected edge slope reaches 36.999996 even though every vertex lies
in row 37. The original scan skips row 36, excluding two spurious updates.
The original facet matrix at `00463ea0` also confirmed that tied X
magnitudes on the second and third vertices leave the first row in place.
This selects filter texel (38, 39) on the beam from (−2696, 2800, −256)
to surface 4450. At `0045f361` the red accumulator fell from 210.270065
to 185.532410; swapping the tied rows selected (38, 38) and left 16.491770.

`00464970` uses the linked flare point instead of casting an additional
area light from the parent facet. Keeping the facet for shadows and
filters while suppressing that extra light resolved the remaining 26
zero-bounce and 25 one-bounce lighting bytes. Six original room probes
cover automatic and explicit styles, `NoLStyle`, `NoBreakable`, and
absent or unresolved flare references.

On the recovered exact-VIS input, standalone zero- and one-bounce relights
matched all 17 decoded entries each, including 2,506,752 `SLighting`
bytes. The 2,202,993- and 1,855,452-byte archives each differed in
698 unused name bytes and four header bytes at offsets 8–11. ShineNative
loaded both. After the portal, intersection and scan fixes, all 548,104
zero-bounce world RGB triples also matched before quantization.
These comparisons use the original compiler
on the recovered source. The shipped map's original bake settings remain
unknown.

### Volume lighting on reconstructed halls

The v51 standalone compiler with `+light -vol -radiosity N -threads 1`
and Rust with `-x87` matched all 20 decoded entries at zero, one and two
bounces on the rebuilt exact-VIS BSP (1,281 clusters, 4,183 portals).
`recovered_halls_volume_seams_and_flare_order` checks all three decoded hashes.
The two-bounce archives each contain 1,159,594 bytes. The 816 differing
bytes are confined to unused SPCK name padding (812) and header bytes
8–11 (4), which Rust preserved from the input and Wine cleared.
These comparisons use the installed assets and a MAP exported from the
shipped level. They are separate from the fitted classic relight above.

Two details affect visible results:

* `0045a310` skips elimination at a zero pivot when solving the patch
  lightmap matrix. The remaining coefficients still select the seam
  column. On surface 132, the seam with surface 786 uses column 34.
* `00463ea0` casts entity lights in object order. `00464970` then visits
  area lights and flares in surface order. At surface 2271, pixel (21,0),
  Wine added four contributions from `(884,−1134.9,574.222229)` before
  the flares. Moving them last changed red from 940.556396 to 940.556458,
  enough to change the saturated byte from 254 to 255.

The combined zero-bounce build also matches all 280,531 world sample
areas and RGB triples captured at `0045ea94`. At patch 17, pixel (10,46),
the square roots in `0046bf06` place a clipped quad's area just above a
float midpoint. Rounding through double precision gave 98.797943 instead
of 98.797951. This changed green and blue by one float step, which margin
filling copied to the next row. Both versions encoded the same bytes.

An independent original BSP and exact VIS run on this MAP matched the
normalized portal file and all 16 decoded entries. At surface 387 the
Z = −96 split gives a draw vertex stored at Y = −1292.6875 before
snapping to −1292.625. Snapping directly from double precision gave
−1292.75 and changed the subsequent T-junction order. For clipped draw
faces, replay the cuts with stored planes and float intersections
(`0046c460`). This also restores X = 614.125 on `ruscus58` and
Y = −116.625 on reconstructed `Summoning` surface 5241. Keep the
precise hull for BSP construction: rounding throughout traversal
changed seven `ht_dm1` boundary faces at cluster 878, moving the
outer Y limit from −2186.735107 to −2186.735352. The draw correction
resolved all 32 differing `halls` `SVertexes` bytes. Fresh original relights on
that BSP confirmed both volume results, including the 13 lighting bytes
that changed in each bake. Linux and Windows GNU under Wine produced
byte-identical Rust BSP + exact VIS archives.

### Rebuilding Cross

The [Cross regression](../shinemap/tests/mesh.rs) uses a copy of the
installed `monk_1.smd` at scale 1.45. All 286 positions, UVs and normals
and 1,254 indices match the shipped `Cross.slv` mesh exactly. The original
`viz01.smd` file was unavailable. To reproduce this in a separate editor
project, run the following Python from its `Data` directory. It only
accepts the verified source edition and refuses to replace an existing file.

```python
from hashlib import sha256
from pathlib import Path
from struct import pack_into

model = bytearray(Path("models/monk_1.smd").read_bytes())
if sha256(model).hexdigest() != "cb84fcdeaed9828fd1a94a4752732a23642a9d39d74cfee9ce984008029ec61a":
    raise ValueError("unverified monk_1.smd edition")
pack_into("<f", model, 108 + 160, 1.45)  # MModelInfo scale
target = Path("models/decor/viz01.smd")
target.parent.mkdir(exist_ok=True)
with target.open("xb") as out:
    out.write(model)
```

Decompile `Cross.slv`, then compile the MAP with `--format 50 --legacy-bugs`
and `--textures` pointing to the project’s `Data/Textures`. With this
replacement, BSP retained all 60 point effects, including 34 `LampFlareN90`
instances. The 976-cluster portal file matched Wine after newline conversion.
Thirteen of 14 decoded BSP entries matched. Only ten bytes of the
`LampFlareN90` v50 texture record differed. Snapping the initial winding
before fog clipping and keeping the inside intersections at float precision
restored the two vertices at Z = −6.105263 on surfaces 2176 and 2177.
The original compiler also retained
cluster 549 with a surface reference and no portal bounds.
For v51 the comparison used `--recover-model` to supply `decor/viz01.smd`.
All 15 decoded entries matched Wine, including cluster 627's single
surface reference and inverted `99999` / `-99999` bounds. Only
`--legacy-bugs` writes those bounds; portable builds use the parent cell.

### Editing objects in an existing v50 or v51 SLV

Run these commands from the repository root, editing `enter-objects.map`
between commands. Both output filenames must be unused.

```sh
target/release/ShineMap --export-objects ../NMG/HTT/Data/Maps/enter.SLV enter-objects.map
target/release/ShineMap --from ../NMG/HTT/Data/Maps/enter.SLV --output enter-edited.slv +bsp -onlyobjs enter-objects.map
```

The export contains properties and explicit `*N` references. It cannot
recover source brushes. Keep the world first and preserve inline models;
try changing the world message or moving a pickup. The update replaces
the entire object list. It accepts a matching classic map source too, with
sequential `*N` assignment for geometry after worldspawn. The compiler
checks model indices, counts, classes and exact `origin` strings. It rejects
changed `map_model` and `map_effect` assets, transforms or ordering.
When the input includes geometry, the [collision check](../shinemap/src/slv/object_geometry.rs)
compares each model's brushes in disk order, including grouped world brushes,
local pivot translations and generated bevels. Face order may change.
Swapping two doors with the same class and origin but different solids fails.
The check also compares material names and projection axes on textured
brush sides. For patches it compares grid sizes, positions, material names
and explicit UVs after reproducing fog cuts. It tries both current and
legacy pivot and seam behavior because the archive has no mode flag.
Generated curves use the stored projection. With `--textures`, the check
also reconstructs their UVs from the current image dimensions and compares
surface flags and values against STX and SES defaults. Translated inline
brushes use the original pre-SES values. The check allows both versions of LIGHT to
overwrite baked sky power.

Use the same `--textures` directory and brush filters as the original build.
For example, for a map built with `-nodetail`:

```sh
target/release/ShineMap --textures ../Data/Textures --from room.slv --output edited.slv +bsp -onlyobjs -nodetail room.map
```

`-nowater`, `[BSP] NoWater`, `-nodetail` and `-fulldetail` affect which
brushes participate before model numbers are assigned. Contents are
checked when all sides have explicit values or `--textures` supplies
defaults. Either normal or full-detail contents can match the stored
brush. Without `--textures`, the check allows flags added by SES, skips
unspecified defaults and omits generated UVs. Changed pixels and swaps
of geometrically identical models can still escape detection. Property-only exports
carry no geometry to check.

Style numbers are reassigned in entity order. The CLI warns when an edit
changes lighting inputs on a baked level, including light groups, spotlight
target positions, world lighting keys and planet settings. `-onlyobjs` alone
preserves the existing lighting. Library callers can inspect the
`needs_relight` flag returned by `update_objects_with_status`.

When comparing with the original compiler's `-onlyobjs` output, you
can also reproduce its extra texture records:

```sh
ShineMap --legacy-bugs --replay-textures --textures Data/Textures --from base.slv --output replayed.slv +bsp -onlyobjs level.map
```

Use the full MAP with the same assets and brush filters as the original
build. The compiler looks up raw face flags and power against the loaded
`STexInfo` table before applying SES and default light power. A lookup
can miss a previously resolved texture and append an identical record
on every pass. In the moving-platform probe both original versions grew
from 9 to 12, 15 and 18 records across three unchanged updates. Normal
Rust updates keep the existing table, including under `--legacy-bugs`.
For v50, replay keeps existing frame indices and looks up each newly
linked frame against the loaded table. Self-links point to the newly
published source before SES changes its flags. Replay rejects out-of-range
links, object-only MAPs and changes to existing records. Library callers can use
`update_objects_with_texture_replay`.

To edit objects and rebake in one command, append `+light`:

```sh
target/release/ShineMap --textures ../Data/Textures --from room.slv --output relit.slv +bsp -onlyobjs +light -threads 4 room.map
```

The command runs standalone LIGHT on the edited archive in memory. It
retains the input version, geometry layout and visibility. The output is
created only after both passes succeed. You can also use an exported
object list here. Updating visibility separately requires a portal file.

For v51 volume lighting, the portable `+bsp -onlyobjs +light -vol`
command reconstructs portals from the edited BSP. The TrenchBroom
VolumeRelight profile uses this mode. With `--legacy-bugs`, split the
edit and volume bake into two commands:

```sh
ShineMap --legacy-bugs --textures Data/Textures --from base.slv --output edited.slv +bsp -onlyobjs level.map
ShineMap --legacy-bugs --textures Data/Textures --output relit.slv +light -vol -x87 edited.slv
```

Original v51 BSP removes the old `.spt` even for `-onlyobjs`, which
does not generate a replacement. Combined volume LIGHT then fails at
`LoadPortals`, including with `-tracelight`. Rust legacy mode reports
the same failure while preserving the original files and withholding
the partial edit. Standalone Rust LIGHT reconstructs the portals.

An explicit `0x01000000` contents bit on the first side identifies an origin
brush. Its bounds midpoint supplies the integer `origin` (truncated toward
zero). The marker alone consumes no inline model index and is invalid in
worldspawn. In v51 the SES `Origin` directive also marks a pivot. The
compiler translates inline geometry into model space and adjusts the
texture shifts. Four Wine door builds with the marker before or after
the door brush matched all 14 decoded entries. Both explicit and SES
markers replaced `1 2 3` with `72 64 80`. Full-map object updates apply
the same material settings before checking the local geometry.

The [writer](../shinemap/src/slv.rs) retains the archive layout, relocates
directory links and payload offsets and preserves all other stored payloads.
It supports raw and LZSS object data and verifies decoded text before
creating the output. Limits: 256 MiB SLV, 256 KiB object lump.
To repeat the installed-data test:

```sh
SHINE_TEST_DATA_DIRECTORY="$PWD/../NMG/HTT/Data" cargo test --locked -p shinemap --test slv -- --include-ignored
```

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

Both `0042f6a0` and v51 `00431130` read the patch header as width, height,
integer surface mask, double value truncated toward zero and a skipped
field. A zero mask leaves material flags in effect. The Rust source model
uses `f64` for the three trailing fields to preserve integer bits and
fractional input until emission. In both Wine builds the header
`( 3 3 16777217 33.9999999 77 )` produced `STexInfo` words `16777217`
and `33` at offsets 32 and 36. Storing these inputs as `f32` would
instead produce `16777216` and `34`.

`0042fcd0` checks duplicate, mirrored and degenerate planes. `00401480`
builds side windings by clipping a base polygon against other planes.
`0042f290` adds missing axial bevels and orders the leading sides.
v51 `004306b0` also sweeps the non-axial edges against the six signed
box axes. It tests each candidate against the stored side windings
before snapping and interning it. Group brushes retain their original
bevels when spliced into the world. Moving models translate the entire
hull, including bevels. Legacy builds regenerate windings in axial-first
order and can draw bevels with texture record zero.
The bevel limits come from float-stored windings. `004502a0` rounds
the first two components of the projected and normalized up vector,
then stores the center and right vector before constructing the corners.
The same base winding and float intersection stores apply to exported
portals. Brush closure checks retain higher precision.

`ComputePlaneBasisVectors` (v50 `0042c5c0`, v51 `0042dc10`) sets normal
components smaller than `1e-6` in magnitude to positive zero when drawing
a planar face. The opposite plane can retain its original small component.
Both original compilers produced identical `SPlanes` for a shallow slope
with this asymmetry and a generated top bevel at `65.51502990722656`.

`00434e40` assigns `*1`, `*2`, … to geometry objects after worldspawn.
`00434eb0` groups switched lights by target name, starting at style 32.

In the stacked-filter room, adding a named light opposite a steady
light assigns style 32. Classic LIGHT leaves `SLighting` unchanged,
updates `SSurfaces` and writes `SLStyles` and `SLStyleData`. With
per-pixel `Alpha` and `ColorAlpha` panes, reversing the panes changes
the v51 style payload from 918 to 1,377 bytes. v50 keeps 1,944 bytes
for either order. In both v51 volume runs (zero and one bounce), adding
the same named light changes only `SObjects` and `SLighting`; there are
no separate switched rectangles. This describes the compiled data.

Standalone v51 `+light -vol` on a **previously lit** archive retains
the entire old style table and appends the new rectangles. Regular
volume lighting preserves world style spans and replaces inline spans;
`-tracelight` replaces spans on both. On a two-style `func_door` probe,
classic LIGHT wrote 14 rectangles. Two consecutive volume passes raised
the total to 16 then 18. Starting from classic with `-vol -tracelight`
instead gave 28. A subsequent classic pass reset the count to 14.
`-stylesmin 99999` cleared inline spans but kept the old payload.

Rust reproduces this growth only with `--legacy-bugs`. Retained
rectangles count toward the same 256-page limit as new ones. For
repeated edits, use portable relighting or start from an unlit BSP.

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
   In v51, `0042d730` and `0042d7f0` assign priority 1000 only for
   `0x20`; either `0x20` or `0x100` marks a hint. `0042d390` preserves
   both fields on fragments. It classifies at `0.1` but passes `0.2`
   to `SplitWindingByPlane` (`0042d44f`).
3. Build portals (`00431230`), insert structural brushes (`00401fe0`)
   and flood from object origins (`00431410`). A missing usable seed can
   also fail the flood. On success or `-ignoreleak`, fill outside, clip
   sides, collect visible windings (`0042c1d0`), free the first tree and
   rebuild the BSP, portals and structural brush assignments.
4. On unignored failure, write `.lin` (`0042e8d0`). `-leaktest` calls
   termination with status **0**. Otherwise clip using the first tree and
   skip the `.spt` write at `0043274d`.
   v51 `00434ab0` also retains the first tree. Both versions flood in
   depth-first portal order and trace from the exterior to the shallowest
   adjacent flooded leaf, keeping the first link on ties (`0042e8d0`,
   `0042fc80`). The final point uses the last occupant of the seed leaf,
   without the +1 Z offset used for the flood.
5. Number clusters, write eligible portals, flood areas, then add detail
   brushes, models and effects. Fog and T-junction repair are optional.
   Allocate lightmaps (`004320d0`) before filtering surfaces (`0042acd0`).
   `004327d0 CompileInlineModel` uses one synthetic leaf with copied brushes.
6. `004354b0` emits nodes in preorder. Leaf zero is reserved and child
   references encode leaves as `-1 - index`. `0042a1f0`, `00429f50`,
   `00429c30` and `00429de0` emit surface kinds 1 through 4 respectively.

`BeginSlvModelRecord` (v50 `00435160`, v51 `00438ce0`) expands the model
bounds with both brush corners and every patch control point. The brush
loop advances only for a nonzero side count. A zero-sided brush would
stall both originals at this stage. Brush output skips individual sides
marked at offset `0x28`.

`EmitBspLeaf` (v50 `00435370`, v51 `00438ef0`) writes the original
brush indices and combines the fragments' contents flags even for opaque
leaves. Only nonopaque leaves receive a face span. The 48-byte leaf stores
the first brush and count as 16-bit fields at offsets 40 and 42.
`FinishBspArchive` copies each 24-byte map plane into a 20-byte disk
record, dropping the hash link, then serializes object text and calls
the version-specific archive writer.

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

The VIS winding stores its point count at offset 4 in v50 and offset 0
in v51. The plane and bounding sphere helpers use the same geometry in
both builds. Directed portals grow from 60 to 76 bytes in v51, where
`00439f70` skips removed portals during the candidate flood.
`0043b260` maps directed portal bits to destination clusters, follows
each cluster's merged-parent chain and sets the child's bit when the
root is visible. `0043bfd0` returns **1 to reject** a merge if either
winding has a point more than 0.2 units in front of the opposite plane.

The v51 `BasePortalVis` callback at `0043a030` is labeled as a branch
target in the cached `CompileVisibility` listing. The job dispatch and
the return at `0043a26d` establish its function range. Both versions
require a point more than 0.1 units in front of the source plane and
a source point more than 0.1 units behind the candidate plane. v51
skips removed portals before allocating bitsets and when testing candidates.

The v51 dispatcher sorts directed portal pointers with `0043b230`
unless `-nosort` is set. Its flow jobs use that same array at `01e2bc78`:
`00439e00` starts ordinary portal flow and `0043a720` starts passage
flow. Both mark removed portals complete without recursing. The initial
flow state grows from `0x1200` bytes in v50 (`004360c0`) to `0x24d0`
in v51, including two sets of 128 separator planes. The passage memory
estimate (`0043b090`) visits only the first `portalCount` sorted entries,
although the dispatcher schedules `2 * portalCount` jobs. It charges
`portalRowBytes + 8` for each surviving exit from a surviving entry.

`0043b680` (inventory name `FreeVisWinding`) releases the v51 VIS data
after archive writing. It frees shared reachable/visible storage once,
then releases passage lists, windings and the global arrays. VIS tracks
active windings at `01e2bc0c`, separately from BSP's `0b081d94`.

* `004362d0` computes facing bits and floods reachable candidates.
  `00436610` sorts by increasing candidate count unless `-nosort`.
  `-fast` uses reachable bits as final visibility.
* `004360c0` takes a sorted index. `00435d30` intersects candidate sets,
  using final bits for completed portals (status 2), coarse bits otherwise.
  It clips windings against planes and separators before recursing.
  v50 uses the newly clipped source immediately, tests all valid pass
  vertices (`00435a30`) and keeps the original winding if the split
  exceeds its 12-point scratch space (`00435660`).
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
probes (`004536b0`) can produce spurious decompiler arguments. Check pushes
and caller cleanup. The corrected `0042a360` calls `0042b850` with vertex
count, vertices and subdivision size. `0042b9d0` welds the alternate mesh
by the first XYZ match within 0.001 inclusive per component, ignoring UVs.
`0042baf0` writes the alternate spans at surface offsets 28–40.

### Light sources

`00438470 CreateObjectLights` prepends `BakeLight` records (88 bytes) to
lists indexed by style at `01dc7d30`. `_style` falls back to `style` when
zero, then negative values become zero. Read `light`, then `_light` if
zero, then 300 if still zero. Multiply by the point scale (initially 7500
at `00464028`) and truncate toward zero. Missing `_color` gives white;
`0044f6d0` divides supplied RGB by its largest channel, returning black
for a zero maximum. Linear attenuation uses spawn flag `8` in v50
(`00438470`) and `1` in v51 (`00442060`). Setting both bits (`9`)
selects linear attenuation in either compiler. This affects the grid
for spotlights too; their surface attenuation still uses the cone below.

`0043aee0 EvaluateSurfaceLighting` starts with world ambient. Let `I` be
the scaled integer intensity, `d` the distance to the light and `c` the
dot product of the sample normal with the unit direction toward the light.

* Point (kind 0): use `(I / d²) * c`, or `0.000125 * I * c - d` for
  linear attenuation. The point and spot paths discard strength `<= 1`.
  Traced contributions multiply strength by light color and per-channel
  transmission, skipping blocked rays.
* Spot (kind 2): the first matching `targetname` supplies the axis from light to
  target. v50 compares bytes; v51 ignores ASCII case. Empty or unmatched
  targets leave a point light. Cone slope is `(radius + 16) / targetDistance`, substituting 64
  for each zero operand before adding 16. At axial depth `z >= 0`, let
  `margin = z * slope - distanceFromAxis`. Require positive margin and
  use `(I / d²) * c * min(1, margin / 32)`.
  Both versions store the normalized axis, target distance, slope,
  projected radius and radial distance as floats. v50 keeps the projected
  Z live and stores the X/Y offsets (`0043b1f3`); v51 keeps projected X
  live and stores projected Y/Z (`0043f331`). The high-intensity spotlight
  tests exercise both paths at radii 16, 36 and 58.
* Area (kind 1): `00437860` bisects the first excessive X/Y/Z extent at
  its midpoint with tolerance 0.1. Reject area `<= 0` or `> 20000000`.
  `00450230` averages vertices for the center. `004387f0` sums signed
  edge angles weighted by the normal projection and divides by `2π`.
  For surface samples within eight units of the plane, the form-factor
  evaluation moves the point to signed distance +8. A one-sided source
  rejects signed distances below -1 before this adjustment.

### Occlusion

`004398e0` (v51 `00441150`) converts SLV nodes in preorder to 32-byte
`BakeTraceNode` records. The allocator aligns the first record to 32 bytes
and reserves space for 524288 nodes in v50 or 512000 in v51. Child
bit 31 marks a leaf, bit 30 marks cluster `-1`, and the low 30 bits give
the leaf index. `004399d0` (v51 `00441090`) ORs both children on exact
plane equality.
Segment traversal (`00439a90`) first chooses front if both endpoint
distances are at least -0.1, then back if both are below 0.1. Otherwise
it splits and visits the near side first. Preserve that order in the
overlapping tolerance band.

`0043a3d0` initializes a 32-byte `BakeTraceResult` with white transmission,
fraction one and blocked zero. `BakeTraceScratch` holds the endpoints,
open leaf list and result pointer. The list starts at `+0x1c` in v50
and `+0x20` in v51 (store at `004419e8`, read setup at `00441c66`).
The result pointer follows 131072 entries in both layouts. The v51
writer checks against 256000, so its limit exceeds the space before
the result pointer. The purpose of v51's word at `+0x1c` is unknown.

`AssignInlineSurfaceOrigins` (`00438a80` / `00441df0`) copies each
`*N` object's origin to its model's surface range when the key is
nonempty. v51 also marks the range before checking for an origin.

The facet pass deduplicates surfaces using eight flags per 32-bit word
and excludes the current surface. `-nosurf` skips this pass. The sphere
test at `00439d64` uses **segment length times radius** as the upper
bound on the center projection. `shadow_sphere_uses_original_projection_product`
checks the boundary.

Patch tracing walks columns first. Each cell tries a quad in top-left,
bottom-left, bottom-right, top-right order. On failure it splits along
the top-left to bottom-right diagonal. v50 `BuildPatchFacets` (`004394c0`)
subdivides with `(8, 9999)` and counts both triangle attempts. v51
`BuildPatchLightingFacets` (`0043ddf0`) uses `(8, 999)`, smooths corners,
computes normals and reduces the mesh. It advances the output count
only on successful triangle returns (`0043df8b`, `0043dfc3`).
The indexed paths (`00439300` / `0043dc30`) both count every triangle
fallback, including a failed construction with zero edges.

`ComputePlaneFromTriangle` (`0044f730` / `0046b4b0`) stores only X and Y
of `c-a` before crossing it with `b-a`. In legacy classic lighting this can
give a repeated corner a nonzero normal. In recovered `blade` surface 529,
the second triangle joins `(6.4,-2352,-170.4)` to two copies of
`(32,-2352,-188)`. Wine returns a +Y plane and a zero middle edge.
Its remaining edges admit the ray from `(-576,-2560,256)` to sky emitter
`(1140,-1893,-1007)` at X = −40.618267, outside the triangle's X bounds.
The original v51 grid worker accepted 116 contributions before sunlight;
Rust previously accepted 117. `--legacy-bugs` reproduces this line shadow.
Portable mode discards the collapsed facet by default. The Rust LIGHT
option `-legacyfans` selects the original precision for indexed planar
shadow faces independently, so it can be combined with `-stylesmin` on
v50. It does not change BSP triangulation or restore discarded corners.
Volume beam facets retain their separate plane construction.

`0043a3d0` selects shadow surfaces through the leaves visited by the ray.
For v50 patches, use the BSP builder's sampled point links or read them
from `SLeafs` and `SLeafFaces` during standalone LIGHT. A patch can cross
a narrow leaf without any sample inside it. In a room divided at Y=60
and Y=76, registering every intersecting facet instead darkened 15–24
lightmap bytes across five divider widths. The five combined builds and
five standalone relights now match Wine in each format.

The patch quad builder `00439060` calls the same plane routine `0044f730`
as indexed faces. Store the normal before computing the distance and
store the distance before tracing. On `konst` patch 0, facet 1982 has
distance 1770.5811767578125. Keeping 1770.5812305817483 moves a ray from
grid point 97044 inside the edge tolerance, dropping one of 401 lights.

An inline patch has its own model leaf even at origin `(0,0,0)`. Keep its
lightmap and emitter processing, but exclude it from the world shadow
list, as for inline planar faces. Before this correction, a flat v50
`func_wall` patch at Z=48 below a light at `(64,64,112)` changed 399
lightmap bytes and 72 grid bytes at zero pivot. The v51 compiler already
skips unindexed patch facets in classic LIGHT.

Rust uses the full ray for facets in each visited leaf. It checks planar
surface spheres after a candidate hit, and tracks successful filter hits
to avoid applying the same facet again in another leaf. Opaque facets in
one leaf can share an intersection when their planes match exactly.
Both `0043a2bc` and `0044185c` reload the start distance as a float,
retain the end distance on the FPU stack and store the fraction as a
float before testing the hit against the edges. Delaying that last
rounding lets sunlight through two edges on `ht_dm2` surface 1188.
The v51 references are `0043dc30` for triangle pairing, `0043e160` for
surface bounds, `00441240` for sphere rejection and `00441b80` for traversal.

`00437e20` / `004429f0` also create area emitters from indexed facets.
They copy stored coordinates directly. In classic `--legacy-bugs` builds
this leaves a translated door's light source at its model-local position.
Portable classic lighting adds the pivot. A translated planar brush can
lose its light bit during texture lookup: v50 still accepts SES power
alone, while v51 requires the light bit for ordinary area emission.

In v51 volume lighting, `0045c400` excludes inline models from the world
facet lists. `00464970` still visits their emitters and uses the stored
vertices of each surface as a single winding. This includes every patch
control in storage order. `004642f0` measures each direction separately:
the repeated corner of a curved cap can collapse every forward triangle
while the fan starting at the opposite end still emits light.

Both versions insert object lights last and evaluate them first. In v51
`004423e0` adds a point source to each unsplit winding. The defaults at
`00449931` are 5% of integer winding power and 24 units beyond the area
source along its normal. The point uses material RGB even on a sky face.
`0043ad90` / `00440760` trace to the sky hit again to determine transmission. With
surface testing enabled, the first trace uses its final facet fraction;
a solid BSP leaf alone leaves that fraction at one. Vertex lighting at
`0043b5b0` / `0043f690` samples stored model-local coordinates on inline surfaces.
It stores the RGB accumulator after each light and stores all three
scaled channels before truncation. `0043b557` / `004408de` store the surface
cosine before tracing the sun.

Area emitters use float winding splits, including the cut distance and
interpolation fraction (`0046c8ac` in v51). For grid samples, the normal
used to project the polygon and the direction used to mix contributions
are computed separately. The second calculation spills only Y before
normalization (`0043cb45` / `0043e877`).

Patch smoothing stores float coordinates after each axis (`004287a3` /
`00428840` in v50). When filling missing samples, `0043c039` / `00440212`
use the live reciprocal of the neighbor count for red and its float copy
for green and blue. `-x87` reproduces 64-bit significand rounding of the
scale and red product at integer boundaries, including when blue or green
is brightest. For example, red 6222 with peak 15555 truncates to 101.

`BakeTraceSurface` (56 bytes) stores bounds, center, radius, patch flag,
facet count, facets and material. `BakeFacet` (164 bytes) has a plane,
edge count, four edge planes at 20, four XYZ slots at 84 and S/T projection
vectors at 132/148. `00439060` rejects a fourth point farther than 0.1
from the plane. `0043a230` skips endpoints within one unit of the plane,
tests `t = (startDistance - 0.1) / (startDistance - endDistance)` against
`0 < t < currentFraction`, then checks edge planes with tolerance 0.1.
Material transmission continues at `00439e10`.

### Effector scripts

`0043fa20` initializes a 1024-entry effector cache. `0043fe60` recursively
collects up to 128 `.ses` buffers in directory enumeration order. The
`BakeEffectorManager` prefix at `01fdf6f0` holds these pointers, the count
at `+0x200`, an initialization flag at `+0x204`, and default and model
fallback pointers at `+0x208` and `+0x218`. `004401e0` matches kind and
case-insensitive name, then lightmap index (stored -3 accepts any index).
The compiler can copy an existing record and rebind its lightmap.

`ScanEffectorDirectory` (`0043fe60` / `004495d0`) recurses as it enumerates
entries. For duplicate definitions Rust follows the observed Wine order:
compare uppercase names one directory component at a time, retaining the
original spelling to break ties. Avoid multi-character expansions such as
`ß` → `SS`. This affects script filenames only; SES identifiers still use
ASCII folding. Of 25 filename pairs per version, 24 matched every decoded
BSP entry. With `б.ses` and `а.ses` the original ANSI lookup found neither
definition in the tested Wine environment (texture flags and power both
zero). Rust reads both files.

To reproduce the code-page comparison, run each compiler with a separate
Wine prefix initialized under `ru_RU.UTF-8`, `en_US.UTF-8`, `pl_PL.UTF-8`
or `ja_JP.UTF-8`. A 32-bit `GetACP()` probe reported 1251, 1252, 1250
and 932 respectively. In each prefix give two `.ses` files the same
`TestStone` effector and `a_city_1/Vil1` image, setting `SurfLight` to
40 in the first and 120 in the second. With `б.ses` and `а.ses`, for
example, both original versions chose 120 under 1251 and found neither
file under 1252. With `а.ses` and `é.ses`, they chose 40 under 1251
and 120 under 1252. Rust consistently chose 120 for both pairs.
Use ASCII filenames and directory names for projects that must build
with the original compiler across locales. This test covers filenames;
it does not establish text encoding support inside scripts.

Asset overlays can link individual `.ses` files and subdirectories of
`Effectors`. Use trusted overlays: links can point outside the asset root.
Rust skips dangling links and visits each canonical directory once, under
its first path in Wine order. This prevents a link to a parent directory
from causing infinite recursion and keeps duplicate selection stable.

`00443c80 ReadEffectorDirective` skips whitespace and comments (`00443ad0`:
`;`, `//`, `/* … */`), then compares keyword-length prefixes without case
in table order. It splits the optional single-quoted name and the value
in place. `=` takes a token through the next whitespace; parentheses or
braces enclose a block. It returns -2 at end or 0 on an unknown keyword.
The lighting parser stops on either result. `00443590` dispatches `ShineMap`
(ID 11 in the table at `00464920`) to `00443230`. The latter prefers a
quoted name over the value. Integer settings use `%i`, floats use `%f`.
Both versions accept `SurfLight ( 55 )`, `SurfLight '55'` and
`SurfLight = 5.5e1lux`. A nonzero fractional intensity such as `.75`
sets the light flag even when the stored integer power truncates to zero.
LIGHT then reads the material float again (`004423e0` in v51), retaining
grid directions even where all six RGB bytes round to zero. With
`SurfLight = '55'` the quote reaches the numeric scanner and conversion
fails. Rust uses a tiny deterministic power for that case to reproduce
the observed grid directions without copying pointer bits. All decoded
entries matched in 28 v50/v51 BSP + classic LIGHT comparisons, including
negative fractions, quoted styles and parenthesized `LMRes`.

`SurfColor` scans up to four floats. Missing channels default to 1;
each component clamps to 0–1. Black requests the texture color. In
`SurfColor (.25 .5units 0)` the second scan succeeds and the third
stops at `units`, yielding `(0.25, 0.5, 1)`. A quoted name without `=`
parses as a vector; a quote after `=` gives white. Eleven numeric color
cases per version matched every decoded Wine entry. Seven further v51
volume bakes with one bounce matched for fractional powers and numeric colors.

`ReadEffectorDirective` passes one word after `=`. For example,
`SurfColor = 0.3 0.6 0.2` sets `(0.3, 1, 1)` and leaves the next word
for the directive parser. Use `SurfColor (0.3 0.6 0.2)` for all three
components. Blocks preserve whitespace: `SurfColor (Red)` uses the
palette, while `SurfColor ( Red )` and `SurfColor (Red )` fall back
to numeric white. An absent `SurfColor` argument resets RGB to the
palette's white `(0.988235, 0.988235, 0.988235)`. `MapTexture` also
accepts a block, e.g. `MapTexture (a_city_1/Vil1)`.

The [named color table](../shinemap/src/slv/materials/palette.rs) has the
same 74 entries in both executables (`00444020` and `0044e000`).
`SurfColor (BlueViolet * .5)` scales the named RGB components without
the numeric clamp. `DarkOrchild` is the accepted spelling; `DarkOrchid`
falls back to white. Nine named-color cases in each version matched
every decoded Wine entry, including `Red*2`, black and both spellings.
The audit flags `00443d0d` and `00443d8d` at offset 8 of `EffectorKeyword`.
Both loops read the next record's token before advancing by eight bytes;
the table ends with a zero token.

`BakeEffector` is a zero-initialized, 0x2170-byte compiler record. These
are the 14 entries in its lighting table at `004648a8`, grouped by use:

| Directive | Offset | Effect |
|---|---:|---|
| `TransHole`, `NoLightmap` | `50` | OR surface flags with `0x800000`, `0x200000` respectively |
| `LMRes` | `2110` | Integer sample resolution |
| `SurfLight`, `SurfColor`, `SurfLStyle` | `2114`, `2118`, `2128` | Intensity, RGB and integer style |
| `NoSkyLight` | `212c` | Suppress sky bounds for this brush |
| `SunParms` | `2138`, `2144` | Sun RGB and direction |
| `LFType`, `LFFunc` | `2150`, `2154` | Transmission mode; only `Modulate` recognized for the function |
| `LFScale` | `2158` | Float multiplier, default 1 (`004400e0`) |
| `LFNormalizedColor`, `LFPerPixel` | `215c`, `2160` | Enable peak normalization and texel lookup respectively |
| `MapTexture` | `2164` | Explicit `BakeTexture` pointer from `00445730` |

Offsets are hexadecimal. `0043fca0` scans eight layers at `+0x60` (stride
`0x3ec`), each with three `0x134`-byte slots at layer `+4`. Select the first
active layer with a populated slot whose lightmap marker at slot `+0x130`
is zero. Save layer and slot indices at `+0x2168/216c` even when an explicit
texture overrides the slot's image. If no slot qualifies, both indices
become -1; flags at `+0x54` masked by `0x240000` allow a missing image to
fall back to `T00/white` (`0043fb40`). Handle absent layers explicitly in
Rust; the original alpha lookup does not check for -1.

`Params` (`00441070`) stores `Cull` at `+0x5c`: Front 0, Back 1,
None/TwoSided/Disable 2. `00437e20` and `004429f0` check for 2 when
building lights. Rust generates a second emitter with reversed winding
and normal. In ten Wine probes, `SurfLStyle = 7` switched the v51
area light and its secondary point source to style 7, while v50 kept
both `SurfLStyle` cases identical to the corresponding style-zero builds.
The v51 parser resets styles outside 0–127 to zero. Seven further Wine
comparisons covered `-1`, `127`, `128`, `256`, `0x07`, `010` and `8`.
The SES integer scanner uses `%i`, so `010` selects style 8.

On flares both versions use the same material field for `SurfLStyle`
and `RgbStyle 'LightStyle'`. The last assignment wins, including zero
(`00443230`/`00440cf0` and `0044c9e0`/`0044a490`). v50 copies the
unclamped integer into the kind-4 surface at byte 128 without switching
the area light. v51 clamps `SurfLStyle` as above. The separate automatic
style at byte 132 still starts at 128. Reversing the SES blocks in a
room with styles 7 and 9 reversed the stored explicit style in both
originals.

On relight, adding `NoBreakable` clears a previously assigned automatic
style and updates the explicit style from the edited SES. v51 `NoLStyle`
has the same effect. In contrast, `-noflarelights` clears the automatic
binding but leaves the explicit field untouched: zero on a new build,
the archived value on a relight. Reusing the old automatic style after
an SES edit can keep the flare in the wrong lighting pass and change
the grid, vertex colors and lightmaps. See `00437e20`, `004429f0` and
`00464970`.

Both versions also matched all decoded records for `LMRes` written as
`0x08`, `010` and `8`.
`Layer` (`00442780`) writes slot zero's `TexGen` at slot `+8`:
Lightmap 1, Texture/Base 2, Environment 3, SphereMap 4 and
SphereMapEnvironment 5. `TexType` at slot `+0x12c` is Base 0, Bump 1
or Env 2. The marker used to skip lightmaps is a separate field.

### Layer and flare selection

Both versions dispatch eleven outer effector directives (`00443590`,
`0044cea0`). An unknown outer keyword ends the definition. Quoted labels
such as `Layer 'Params'` are arguments, and renderer-only sections such
as `Orient` have their own scope. An effector with no selected image
keeps 64×64 projection and white default emission even if its name also
identifies an STX entry. That entry can still supply side defaults.
All 28 successful outer-section Wine builds matched every decoded entry.
Of 22 additional image-selection probes, 18 matched completely; the
other four used invalid images or absent `T00/white` and produced
nonfinite UVs in Wine. Rust uses finite coordinates.

The v50 and v51 `Layer` parsers (`00442780`, `0044bf30`) recognize the
same 27 directives. An unknown directive ends the current block. `Sequence`
has its own table (`Maps`, `Time`, `Random`, `Loop`), so an unknown sequence
directive leaves the enclosing layer active. The last nonempty `Map` in a
layer takes precedence over its sequence regardless of order. `$lightmap`
skips the layer, while `TexGen = Lightmap` still uses the selected image.
The first active layer supplies projection dimensions unless `MapTexture`
overrides them. `$Whiteimage` selects `T00/white`.

Both sequence loaders (`00443720` / `0044d650`) skip one byte between
decimal frame numbers. `_`, `-`, `.`, `:`, `x`, `+` and `~` selected
the same first frame in Wine. A second `Sequence` replaces the first
only when it assigns a texture. Missing `Maps`, `Time` or `Random`
arguments abort the current sequence; a descending range also leaves
the previous selection intact. Across 134 v50/v51 probes, both compilers
matched on all 108 archives with finite UVs. Four original runs produced
no archive. The other 22 produced 16 nonfinite UV components each;
Rust kept finite defaults in 18 and rejected four missing image references.

`Flare` (`00440cf0`, `0044a490`) needs a named effector target. A bare
texture name without an effector declaration does not create a linked
flare. `NoBreakable` suppresses automatic style allocation. The v51-only
`NoLStyle` does the same while keeping explicit `RgbStyle 'LightStyle'`
values. In v50 it ends the block as an unknown keyword.

`RgbStyle = Poly` takes its color from the STX header. `Map` falls back
to identity. For linked flares the first normalization stores a single-
precision reciprocal as alpha (`0042c146`). The compiler multiplies alpha
by `ColorScale`, stores each scaled RGB channel and normalizes again
(`0042c1d8`–`0042c265`). Fractional scales can change the stored color by
a few units in the last place. LIGHT normalizes its emitter separately.

For the flare position, v50 `0042a9aa` and v51 `0042bfca` accumulate
all three coordinates in x87 registers. The X average uses the live
reciprocal of the vertex count, while Y and Z reload its float store.
All three averages are stored as floats before adding the displacement.
The offset times the normal stays live through the addition. Rounding
that product separately shifted the Y coordinate on a five-sided ceiling
at `Offset = 7.12`, changing grid samples and lightmap bytes.

The [regressions](../shinemap/tests/parity.rs) retain decoded archive
hashes for layer selection, filter transmission, flare references and
styles. Of 300 single-worker Wine archives across both formats, 296
matched every decoded entry. Four `$Whiteimage` probes without `T00.stx`
differed only in 16 nonfinite UV components per archive. Rust keeps a
finite 64×64 fallback. All probes with `T00.stx` installed matched. Two
additional malformed `AlphaGen = Wave` runs exited without an archive.

The Wave parsers (`00440770`, `00449f10`) accept `AlphaGen 'Wave' ()`
or a block containing `Type`, `Level`, `Amp`, `Phase`, `Freq` and `Clamp`.
Wave disables fixed alpha; `rgbGen 'Wave'` leaves it intact. An unknown
directive followed by a newline stops just the Wave block. In 44 further
Wine runs, all 28 successful archives matched every decoded entry.
The other 16 runs produced no archive, including `AlphaGen = Wave`, a
missing block, missing `Type` or `Level` values, and an unknown directive
without a newline before the closing delimiter. Rust reports an effector
error for those cases. Wine logged access violations on both versions.

### Material transmission

An opaque hit (`LFType` zero) clears RGB and shortens the segment at
`0043a3bb`. A filtered hit (`0043a37b`) leaves the fraction alone, even
when a missing texture forces black. The leaf traversal marks a ray blocked
when its fraction decreases. Keep these outcomes separate.

`00439e10` starts with alpha 1. If the selected layer's `AlphaGen` at
`+0x3d4` is `Fixed` (11), use its byte at `+0x3db` divided by 255.
`00442cee` writes the low byte of `trunc(value * 255)`.
Thus out-of-range fixed alpha wraps. A later recognized non-fixed
`AlphaGen` disables the override, while an invalid mode preserves it.
`rgbGen 'Fixed'` writes the same alpha byte from its clamped fourth
component, defaulting to one when the supplied color omits alpha.

* With `LFPerPixel`, evaluate both facet projections as `dot(xyz, hit)+w`.
  `00438b40` divides input UVs by the texture dimensions if surface `+120`
  is zero. For each coordinate use `trunc((u - floor(u)) * dimension)`.
  Fetch RGBA at `4 * (y * width + x)` and divide by 255. Use texel RGB and
  multiply alpha by texel alpha. Negative coordinates wrap. `BakeTexture`
  holds width/height at `+0x8c/90` and RGBA pointer at `+0xa8`. The loader
  expands indexed, BGR and BGRA inputs; BGR receives alpha 255.
* Otherwise use nonzero `SurfColor`. If all three components are zero,
  start with texture header RGB (`+0x94`, from header integers at
  `+0x60/64/68` divided by 255). With a flare, `RgbStyle Fixed` replaces
  this with `+0x205c`, `Poly` keeps the header color, and other styles
  substitute white.

Apply `LFNormalizedColor` to RGB first (`0043a0ab`). Multiply **both**
RGB and alpha by `LFScale`. Cap alpha above 1; RGB can exceed 1. Multiply
the running transmission componentwise by the following factor:

| LFType | ID | Factor |
|---|---:|---|
| `Color` | 1 | RGB |
| `Alpha` | 2 | `1 - alpha` |
| `AlphaColor` or `ColorAlpha` | 3 | `RGB * (1 - alpha)` |

A comment-stripped scan of 115 shipped `.ses` files under `Data/Effectors`
found 85 Alpha and nine Color directives. All but one use `LFPerPixel`.
See `Vicont/Translut.ses` (`TlN01`: fixed alpha 0.8; `TlN07`: color scale
0.25) and `Vicont/Lighting.ses` (`LightingN17`: uniform color scale 2).
These counts concern script text; they do not establish which maps use it.

`00438b40` solves a 3×3 system for each UV component with the three
vertex positions as rows. Both projection biases are zero. This can
produce a singular system even for a valid triangle: in x86 emulation,
positions `(0,0,0)`, `(1,0,0)`, `(0,1,0)` with UV = XY gave NaNs for
all six coefficients. Classic planar filtering keeps the BSP's affine
projection when no usable triangle is found. Volume filtering uses the
first texel for singular projections.

Run `python3 scripts/test-shinemap-filter.py` with Python Unicorn and the
selected EXE. It emulates `0043fca0`, `00438b40`, `0043a230` and their
executed callees on synthetic inputs, including all three filter modes,
edge tolerances and repeated hits. The hit tests supply projection vectors
and decoded pixels directly. Texture loading and full-map output require
separate tests.

### Sun and sky

`00443444` scans `SunParms` as six floats initialized to zero: RGB,
intensity, azimuth A and elevation E. Divide RGB by its peak if nonzero
and multiply by intensity. Convert degrees using float `1/180` then
double π. Store `(cos A cos E, sin A cos E, sin E)`.

`0043a640` takes the first side with texture flag `4` per brush, remembers
its effector and, unless `NoSkyLight`, adds a 28-byte box record using the
first six axial sides expanded by one unit. Normalize the initial direction
`(0.45, 0.30, 0.90)`. At `0043a833`, if any sky was seen, the early exit
checks `NoSkyLight` on the **last resolved effector** in EBX, which can
differ from the saved sky effector.

The first `planet` with nonzero integer `spawnflags` takes precedence:
normalize its origin with **2000 added to Z** and use its nonzero
`suncolor`. This path bypasses world `sunorg` and `suncolor`. Otherwise
resolve world `sunorg` (normalized) and `suncolor` independently, falling
back to the saved sky effector's direction and color. The vector presence
test is any absolute component above 0.001. Both paths check world
`skycolor`, falling back to `SurfLight * SurfColor` when the intensity
and sum of color components are nonzero.

Rust scans world brushes in archive order and honors `NoSkyLight`
per brush. `--legacy-bugs` also reproduces the order-dependent early
exit, including a final non-sky material with `NoSkyLight`. Ten mixed
wall, floor and ceiling cases matched Wine in combined and standalone
LIGHT. Standalone LIGHT reads SES settings for all referenced materials
when `--textures` is supplied, including non-emitting skies and `LMRes`.

`0043ad90` traces 8192 units toward the sun. If its hit position lies
inside any sky box (inclusive), retrace to that position and multiply
sun RGB by the **second** trace's transmission. No matching box gives black.

### Surface samples and style packing

`0043b9c0` handles kind 3 with traced vertex colors and returns. Other
surfaces with page `-1` skip the lightmap loop. For a planar face let
`O,U,V,N` be the vectors at disk offsets 64, 76, 88, 100. At `(x,y)`
start at `O + x*U + y*V + N + inlineOrigin`. `-extra` doubles each
dimension, halves U and V, and moves O by `-(U+V)/4` using the original
steps. Patch sampling uses tessellated positions and normals; `0043b6d0`
doubles row width with 75/25 and 25/75 interpolation, preserving endpoints.
Transposition (`004280e0`) lets the same routine handle the other axis.

For planar samples `0043be49` tries these `(U,V)` offsets in order, divided
by the material resolution (`+0x2110`, fallback `00464038`, initially 16):

```text
(0,0) (-1,-1) (-1,0) (-1,1) (0,-1) (0,1) (1,-1) (1,0) (1,1)
```

Accept the first nonsolid point. `-notrace` bypasses the solidity test.
After nine failures, mark the sample for averaging from unmarked neighbors
in a 3×3 window. Extra sampling averages a 2×2 block; `-extrawide` adds
four taps per available cardinal neighbor. The filter writes in place in
column-major order. Hole filling includes zero-initialized padding at the
upper coordinate limits of smaller rectangles. `-border` paints the base
rectangle perimeter red.

Style zero writes to the RGB atlas. For each populated nonzero style,
`0043c3e2` finds the inclusive bounding box of **floating-point** samples
with any nonzero channel. Skip empty boxes. Add the surface atlas origin
to the minima, then write a 24-byte `SlvDiskLightStyle50`. Scratch uses
`x*256 + y`; output uses `y*width + x`. Scale each RGB triple together
if its peak exceeds 255, then truncate (`0043c61a`, `00453ae8`).
Preserve rectangles that quantize to black.

### Grid samples

`0043d0e0` uses model zero directly. For spacing `(64,64,128)` compute
`lo = ceil(min / s)`, `hi = floor(max / s)`, origin `lo*s`, count
`hi-lo+1`. The x87 rounding helpers use control words `0x1b3f` and
`0x173f` respectively. `0043c990` writes eight bytes per point, X fastest.
Test X bounds `[0.5, 128]`: the compiler starts at 64 with two samples;
the renderer's one-unit expansion starts at 0 with three. Shipped maps
do not distinguish these formulas.

If the nominal point is solid, `0043ca32` tries the eight cube corners
at each integer radius 9 through 18. Iterate masks 0 through 7: bits
0/1/2 choose positive X/Y/Z when set and negative otherwise. Use the first
open point; write eight zero bytes if all attempts fail.

`0043c700` treats spots like points on the grid, with `d >= 16` and no
cone or surface cosine. Only style zero contributes. Keep at most 1023
local contributions and one sun term. For directions `u` and RGB values
`L`, `0043c990` computes:

```text
D = normalize_or_zero(sum(length(L) * u))
w = max(0, dot(D, u))                       # per contribution
direct = sum(w * L)
ambient = worldAmbient + sum(0.25 * (1 - w) * L) + 0.25 * direct
```

Before adding the final quarter of direct light, both versions reload
direct green and blue as floats while red stays live (`0043ce47` /
`0043eb50`). For point offsets and polygon edge cross products the
compiler multiplies the live Z by its stored float copy, then adds the
squares of stored Y and X (`0043b0a5` / `0043f200`, `00438957` / `0043ee64`).
Scale ambient and direct independently by peak before truncating to bytes.
In v50 the ambient peak test reads the float stored at `0043ce43`.
When no scaling is required, `0043ceea` truncates the still-live red
component. At `konst` grid point 108203 that gives 103 from
103.99999653832312, even though its float copy is 104. Direct red
is reloaded from the float at `0043cf0f`.
With `-x87`, both versions replay the red sums near saturated ambient float
midpoints, carrying eleven extra significand bits in a residual. At
`ruscus58` grid point 107596 the 245 v50 contributions put ambient red just
above 483.66835021972656. The store at `0043ce43` rounds up, making
the normalized red byte 254 instead of 255. v51 stores normalized Z
before the dot products (`0043ea7f`), producing 255 at that point.
This is a targeted precision
correction; it does not emulate every x87 instruction.
Normalize the direction again and store all three floats before encoding
the angles. For nonaxial directions the v50 compiler stores
the low byte of `trunc(acos(z) * k)` and `trunc(atan2(y,x) * k)` where
`k = 40.58451048824233` at `00460338` (approximately `255 / (2π)`).
The v51 path multiplies by 180, 1/π and 255/360 (`0043eca2` / `0043ecca`).
For X=Y=0 store `(0,0)` if Z is positive, `(128,0)` otherwise, including
a zero direction. The renderer decodes using `2π / 256`.

Across 1,710,185 shipped grid records, 620,081 are entirely zero. No
azimuth is 128, no polar value exceeds 128, and all 90,120 records with
polar 128 have azimuth zero. This matches the signed truncation range
`-127..127` for azimuth and the explicit pole branches.

### Newly recovered subsystems (curve, effector, geometry, utilities)

* **Curved brush → patch conversion (`00427d70 ConvertCurvedBrushToPatches`)**:
  triggered when `MapBrush::dwContents & 0x100`. Calls
  `00426b60 BuildCurvedBrushPatch`, which classifies brush sides by surface
  flags `0x2000` (type A), `0x4000` (type B), and `0x48000` (type C; mask
  `0x4e000`, plus `0x100000` modifier) and dispatches to **41 specialized
  builders** (`004022a0` 6B, `00425f10` flag `0x48000`, `00402cd0..00405590`
  three 4B cylinder/arch cases, `00406a10..0040f630` twelve 5B/5B-alt cases,
  `004102c0..0041a2d0` twelve 2A orthogonal-pair cases, `0041b170..004250c0`
  twelve 2A+1B corner/cap cases). Output control points (`xyz` + arc-length
  `st`, stride `0x14`) are written to `00469c30` via six helpers
  (`00402840 AverageFourPoints`, `004028c0 WriteCurveVertexArcU`,
  `00402950 WriteCurveVertexArcUV`, `00402a30 WriteCurveMidpointArcU`,
  `00402ae0 WriteCurveMidpointArcUV`, `00402be0 WriteCurveQuadCenterArcUV`).
  `00427bb0 ProjectCurvedPatchUvs` applies planar texinfo UVs and shifts by
  `floor(min_uv)` when `0x48000` is set.
* **Brush/BSP/surface/T-junction helpers**:
  `004011c0 ClassifyBrushMostlySide`, `00401260 ComputeBrushVolume`,
  `00401570 SplitBrushByPlane` (rejects pieces with volume `< 1.0`),
  `00401ef0 FilterBrushIntoTreeRecursive`, `00428190 InvertBakeMeshRows`,
  `00428250 ComputePatchMeshNormals`, `00428710 SmoothPatchMeshCorners`
  (quadratic `(p[-1] + 2p + p[+1]) * 0.25` along both axes),
  `00428860 CreatePatchDrawSurface`, `004289f0 FloodPatchGroupRecursive`,
  `00428e30 LerpBakeVertex`, `00428ef0 SubdivideBakeMesh`,
  `004296b0 AllocateMapDrawSurface` (`MAX_MAP_DRAW_SURFS` = `0x20000`),
  `004296f0 CreateDrawSurfaceForSide` (`numpoints <= 64`),
  `00429a00 ClipSideWindingIntoTreeRecursive`,
  `00429bd0 ExtractDrawSurfaceWinding`, `00429e80 AddSurfacePointToLeaves`,
  `0042a100 AddSurfaceWindingToLeaves`, `0042a680 IsTriangleDegenerate`
  (`cross_len < 10.0`), `0042a750 TriangulateFaceAroundCenter`
  (`MAX_MAP_DRAW_VERTS` = `0x80000`, `MAX_MAP_DRAW_INDEXES` = `0x80000`),
  `0042c280 AddWindingToVisibleWinding`, `0042c5c0 ComputePlaneBasisVectors`,
  `0042c680 NumberBspClustersRecursive`, `0042cd10 InsertTJunctionVertex`
  (dedup tolerance `0.25`), `0042cde0 FindOrCreateTJunctionEdge`,
  `0042d0f0 CheckPointsCollinear` (tolerance `0.1`),
  `0042d230 RegisterPatchTJunctionEdges`, `0042e000 SplitFogPatchByPlanes`,
  `0042e8c0 NoOpStub`, `00430800 FreeBspPortal`,
  `00430880 RemovePortalFromNode`, `00430ac0 BuildBaseNodePortalWinding`,
  `00431640 FloodAreaNodeRecursive`, `00431730 FindAndFloodAreasRecursive`,
  `004317f0 FillOutsideNodesRecursive`, `00433360 ReadIniFloatSetting`,
  `004333a0 ReadIniBoolSetting`, `00434850 SelectTextureAxisFromNormal`,
  `00435620 CountSetBits`.
* **Effector & material parsing**:
  `00440770 ParseEffectorWaveGen` (`Sin`, `Square`, `Triangle`, `SawTooth`,
  `InverseSawTooth`/`InvSawTooth`, `Hill`, `InverseHill`/`InvHill`),
  `00440960 ParseEffectorDeformVertexes` (`Bulge`, `Wave`, `Squeeze`, max 4),
  `00440ac0 ParseEffectorMaterial` (`Stone`, `Glass`, `Wood`, `Water`,
  `HotLava`, `Metal`, `Poison`, `Soft`, `Friction`),
  `00442300 ParseEffectorTexMod` (max 4 stages; `00441d40` Turbulence,
  `00441e50` Scale, `00441f20` Scroll/ConstScroll, `00441ff0` Stretch,
  `00442120` Transform, `00442230` Rotate),
  `00442540 ParseEffectorSequence`, `00443720 LoadEffectorSequenceTexture`,
  `00443980 FindOrCreateMaterial` (100-byte `CMaterial` record).
* **Asset, winding, memory, and thread utilities**:
  `00446710 LoadTextureImageFromDisk`, `00446830 LoadSmdModelForMap`,
  `004469d0 InitializeSmdModelObject`, `0044e090 GetTimerSeconds`,
  `0044e0b0 ResolveCompilerDataPath`, `0044e8a0 AllocateCompilerMemory`,
  `0044e970 ReallocateCompilerMemory`, `0044ea70 FreeCompilerMemory`,
  `0044fe50 AllocateWinding`, `0044fed0 FreeWinding` (double-free guard
  `0xdeaddead`), `0044ff10 CheckWindingTiny` (edges `> 0.2`),
  `0044ffa0 CheckWindingHuge` (bounds `±32768.0`), `00450620 ReverseWinding`,
  `00453430 DetectWorkerThreadCount` (`1..32`, fallback `1`).
* **Fog, T-junction & math helpers**:
  `0042d3d0 FixSurfaceTJunctions`, `0042da20 SplitPatchByPlane`,
  `0042e200 SplitFogFaceByPlanes`, `0044f600 BuildOrthonormalBasis`,
  `0044f850 InvertMatrix4x4`, `0044fda0 MultiplyMatrix4x4`,
  `00450000 ComputeWindingPlane`.
* **SMD model & `CResFile` archive loader**:
  `00449aa0 ParseSmdModelArchive` reads these archive entries and validates
  exact record sizes against `MModelInfo` (`0xa4` v0, `0xa8` v1):
  `MVertexes` (40 B), `MTexCoords` (8 B), `MBones` (284 B v0 / 292 B v1 /
  324 B v2), `MBoneEffectors`, `MNameEffectors` (64 B), `MFaces` (16 B),
  `MChilds` (2 B), `MParents` (2 B), `MWeights` (8 B), `MJoints` (32 B),
  `MRendCmds` (2 B), `MDepends` (14 B). Supporting functions:
  `00446a80 DeleteSmdModelObject`, `00446aa0 DestroySmdModelObject`,
  `00446d90 DestroySmdMesh`, `00447090 DestroySmdSubmesh`,
  `00447120 LoadSmdNodes`, `004471f0 LoadSmdLinks`,
  `004473d0 BindSmdModelSkin`, `004474b0 LoadSmdBonesV0`,
  `00447bc0 LoadSmdBonesV1`, `00448370 LoadSmdBonesV2`,
  `004496a0 BuildSmdModelFromLumps`, `0044b390 DecomposeMatrixToEuler`,
  `0044bbd0 DecomposeMatrixTransform`.
  `CResFile` (`0x818` bytes, `00451040..00452350`) handles all `.slv`/`.stx`/`.smd`
  archive I/O: `Initialize`, `Destroy`, `GetErrorMessage`, `OpenArchive`,
  `CloseArchive`, `BuildDirectoryTable`, `ReadEntryById`,
  `DecompressEntryData`, `ReadEntryByName`, `ReadRawEntryById`,
  `ReadRawEntryByName`, `ReadPartialEntryById`, `ReadPartialEntryByName`,
  `GetEntryBuffer`, `AddEntry`, `FlushArchive`.
* **Image conversion, INI & console UI helpers**:
  `00445fc0 ResizeBakeTextureBuffer`, `00446350 ConvertImageToBakeTexture`,
  `0044dee0 LookupIniString`, `0044ec00..0044f330` console drawing helpers
  (`RestoreConsoleState`, `SetConsoleCursorPos`, `SetConsoleForegroundColor`,
  `SetConsoleBackgroundColor`, `WriteColoredConsoleText`,
  `FillConsoleCharacter`, `DrawConsoleBox`, `DrawConsoleHorizontalLine`,
  `DrawConsoleVerticalLine`, `ScrollConsoleRegion`),
  `00452860 InitializeConsoleUi`, `00452a10 PrintConsoleStatusMessage`,
  `00452f70 UpdateConsoleProgressBar`, `00453070 WriteFormattedLogLine`.
* **`CImageFile` image decoder hierarchy (`0043d8e0..0043f240`)**:
  `0043e6d0 LoadImageFileFromDisk` reads the file and calls
  `0043e740 DecodeImageBuffer`, which tries decoders in order: **PNG**
  (`0043eee0`), **GIF** (`0043d8e0`), **PCX** (`0043ec70`), **JPEG**
  (`0043e960`), and **TGA** (`0043f240`). Base class methods:
  `0043e4c0 Initialize`, `0043e590 Destroy`, `0043e620 AllocatePixels`,
  `0043e680 SetError`.
* **Path, endian & string utilities (`cmdlib`-style)**:
  `0044e430 ExpandGameRelativePath`, `0044e480 CompareStringsPrefixNoCase`,
  `0044e570 StripExtensionInPlace`, `0044e5b0 ExtractFileName`,
  `0044e610 AbortCompilerFormatted`,
  `0044e750/60/70 Little{Short,Long,Float}Identity`,
  `0044e780 ConvertBackslashesToSlashes`,
  `0044e7b0 ConvertSlashesToBackslashes`, `0044e7e0 ExtractFileBaseName`,
  `0044e800 StripFileExtension`, `0044e840 SetDefaultFileExtension`,
  `0044eb00 DuplicateCompilerString`.
* **Completion status: 444 / 444 app functions (`< 0x004535b6`) named in
  Ghidra** (remaining `FUN_00453646+` are CRT, libjpeg, and libpng library
  code). Final batch of 50 functions:
  * **Misc / LZSS / console / INI / collections**:
    `0042a940 EmitAreaPortalSurface`, `00443ff0 ParseEffectorVec3`,
    `004453b0 SetEffectorKeywordEntry`, `004453e0 ParseEffectorColorOrRgba`,
    `0044cde0 UpdateConsoleBspStats`, `0044f400 ConsoleStatsNoOp`,
    `0044dfb0 CreateDirectoryTree`, `0044e180 InitializeCompilerDirectories`,
    `0044e4e0 LoadFileToBuffer`, `0044e990 ReallocateCompilerMemoryTracked`,
    `00451470 LzssInsertNode`, `004515b0 LzssDeleteNode` (4096-byte ring
    buffer, max match 18), `00452790 DestroyDynArray`,
    `CIniFile` (`0044d760..0044d8a0`), `CCollection` (`0044f440..0044f5f0`,
    plus `0044d780`/`0044d7a0`).
  * **SMD internals & SLV endian wrapper**:
    `00446d50 CSmdBase_ResetVtable`, `00447270 LoadSmdBoneFaces`,
    `00448b40 ResolveSmdRootBone`, `00448b90 InitializeSmdBoneArrays`,
    `00448de0 LinkSmdBoneParentsAndChildren`,
    `00448ea0 ConvertSmdSpaceAndMatrices`, `00449440 ConvertSmdVecToShine`
    (`(x,y,z) -> (-z,-x,y)`), `00449460 ConvertSmdVecAltToShine`,
    `00449480 NormalizeSmdBoneBounds`, `004494b0 SetMatrix4x4Identity`,
    `004494e0 TranslateMatrix4x4`, `00449550/c0/630 RotateMatrix4x4{X,Y,Z}`,
    `0044a470 TransformSmdModelGeometry`, `0044a9f0 BuildSmdJointMatrices`,
    `0044b140 AppendSmdVertex`, `0044b1e0 AppendSmdTexCoord`,
    `0044b260..0044b370 AppendSmdArrayEntry{A..G}`,
    `0044bce0 SwapSlvVersion50Endianness`.
* **Additional `/ghidra-mcp/*` structs created (46 total)**:
  `DynArray` (12 B), `CMaterial` (100 B), `CResFileEntry` (92 B),
  `CImageFile` (44 B), `CImagePng` (52 B), `CurvePatchHeader` (76 B),
  `CurveVertex` (20 B), `TJunctionEdge` (80 B), `TJunctionVertex` (24 B),
  `CResFile` (2072 B / `0x818`), `CSmdModel` (400 B), `CIniFile` (28 B).
* **Globals & prototypes cleaned up in Ghidra**:
  Named and typed 13 key globals (`g_nCurveVertices`, `g_nCurvePatches`,
  `g_ppMaterials`, `g_nMaterialCount`, `g_nMaterialCapacity`,
  `g_nImageDecodeError`, `g_nWorkerThreads`, `g_pActiveSmdResFile`,
  `g_nAllocatedBytes`, `g_nLastTimerSecond`, `g_nProgressBarValue`,
  `g_nConsoleLogRow`, `g_nStartTimerSecond`) and applied typed struct
  pointer prototypes to **45** functions across core BSP/curve/T-junction
  helpers (`ClassifyBrushMostlySide`, `ComputeBrushVolume`,
  `FilterBrushIntoTreeRecursive`, `ProjectCurvedPatchUvs`,
  `ConvertCurvedBrushToPatches`, `InvertBakeMeshRows`,
  `CreatePatchDrawSurface`, `AllocateMapDrawSurface`,
  `NumberBspClustersRecursive`, `FreeBspPortal`, `RemovePortalFromNode`,
  `FloodAreaNodeRecursive`, `FindAndFloodAreasRecursive`,
  `FillOutsideNodesRecursive`, `FindOrCreateMaterial`,
  `InsertTJunctionVertex`, `BuildBaseNodePortalWinding`,
  `DestroyDynArray`), `CResFile_*` (11 methods), `CImageFile` / texture
  loaders (`LoadImageFileFromDisk`, `DecodeImageBuffer`,
  `ConvertImageToBakeTexture`, `LoadTextureImageFromDisk`), memory/winding
  helpers (`AllocateCompilerMemory`, `ReallocateCompilerMemory`,
  `FreeCompilerMemory`, `AllocateWinding`, `FreeWinding`,
  `CheckWindingHuge`, `ReverseWinding`), `CSmdModel` (`LoadSmdModelForMap`,
  `DestroySmdModelObject`, `BuildSmdModelFromLumps`,
  `ParseSmdModelArchive`), and `CIniFile_Destroy`.
* **Annotation & validation cleanup pass**:
  * Created and named **23** previously missing app functions (< `0x004535b6`):
    20 from the audit pass (`0042d800`, `0043e4f0`, `0043e8e0`, `0043e8f0`,
    `0043e900`, `0043f1c0`, `0043f9a0`, `0043f9c0`, `0043f9f0`, `00443930`,
    `00443950`, `00444010`, `00444020`, `00446d60`, `00446d70`, `0044a000`,
    `0044b130`, `0044d850`, `0044ded0`, `004527b0`) plus 3 recovered from
    false string data at `0044d6f0 InitGlobalIniFile`,
    `0044d710 DestroyGlobalIniFile`, and `0044d720 FreeIniEntry`. Marked
    `00454015` (`exit`) `noreturn` so `HandleCtrlCSignal` terminates cleanly.
  * Resolved all **6** placeholder struct fields flagged by `audit` while
    preserving exact packed byte sizes:
    `BspBuildNode.nAreaportal` (+52, 84 B),
    `MapPatch.nTexInfo` (+4, 28 B),
    `MapBrush.aPortalAreas[2]` (+28) + `MapBrush.pOriginalBrush` (+36, 72 B),
    and `CSmdModel` decomposed into `aHeader10c` (+268), `arrMeshData`
    (+296), `arrSubmeshData` (+308), `nBoneCapacity` (+328), `arrSubmeshes`
    (+332), `arrExtra158` (+344), `arrExtra174` (+372), `arrExtra180` (+384),
    and `aPad18c` (+396, 400 B).
  * Fixed all app-code `stack-cleanup` ABI mismatches (`004453e0`, `0044b140`,
    `0044f5f0`, `0044ff10`, `00451f80`, plus `0043f240` `RET 0x8` and
    `0044d720` `__stdcall` `RET 0x4`).
  * Moved **31** `__thiscall` methods into their Ghidra class namespaces via
    `set_function_this_type` (`CResFile` ×10, `CImageFile` ×9, `CImagePng` ×2,
    `CSmdModel` ×3, `DynArray` ×3, `CIniFile` ×4).
  * Follow-up grinding pass: created `CCollection` (20 B) and
    `EffectorColorEntry` (20 B) in `/ghidra-mcp` (48 structs total), moved
    `ParseEffectorDeformVertexes` (`BakeEffectorManager`),
    `SetEffectorKeywordEntry` (`EffectorColorEntry`),
    `CIniCollection_Delete` / `CCollection_{Initialize,Delete,EnsureCapacity}`
    (`CCollection`), and `CSmdBase_NoOpStub` (`CSmdModel`, `RET 0x8`) into
    their class namespaces (`untyped-this` down to 1: `CopyRect4`).
  * Typed **145+ additional app prototypes**: `BuildCurvedBrushPatch`,
    `BuildCurvePatch6B`, all 40 4-arg curve patch builders
    (`CurvePatchHeader *`, `void *`, `void *`, `int`), 6 arc-length UV
    helpers, 21 BSP/portals/VIS/SLV functions (`00430050..00437e20`),
    25 SMD/SLV/matrix functions (`00446d50..0044cde0`), 27 curve/light/image
    functions (`00428a40..0043f210`), and 30 effector/INI/cmdlib/console
    functions (`00443930..00453430`).
  * Validation dropped from **984 → 0** total findings across the **entire**
    `ShineMap.exe` binary (**0** `stack-cleanup`, **0** `missing-callback`,
    **0** `undefined-return`, **0** `untyped-this`, **0**
    `generic-parameter`).
  * Final `undefined-return` sweep typed all remaining 87 app functions
    (geometry/winding/matrix/T-junction/fog, effector/TexMod, SMD array
    helpers, LZSS, console UI, libjpeg/libpng callbacks, `CImageFile_Delete`,
    `CSmdBase_Delete`, `CSmdModel_LoadGeometryCallback`, `InitDynArray`
    renamed from `GetSmdBasePtr` at `0044b130`, `ReadTrimmedIniLine`,
    `CIniFile_ParseStream`, `CIniFile_VtableStub` fixed to `RET 0xc`, and
    `RunIndexedWorkerLoop`).
  * Final `generic-parameter` / `untyped-this` sweep typed the last 40 app
    functions (`004296f0..00450580`), added `Color4f` (16 B, **49** structs
    total in `/ghidra-mcp`), and moved `CopyRect4` into `Color4f`.
  * CRT / libjpeg / libpng cleanup created and typed the 5 static init
    no-op stubs (`00441020..00441060`), 4 CRT init stubs
    (`0045365d`, `0045478f`, `0045511e`, `0045d4a9`), fixed `__math_exit`
    (`00459c9b`) and `__startOneArgErrorHandling` (`00459ba7`) stack
    cleanups to `__cdecl void`, and typed the remaining 19 CRT helpers and
    all 43 `Unwind@0045f*` stubs.
  * Final audit polish: recovered `0043ebf0 JpegErrorExit` (80 B, hidden
    behind 4 bytes of false defined data before `longjmp`), renamed the
    last 3 placeholder struct fields (`BspBuildNode.pSurfaceList`,
    `CImageFile.pExtraList`, `CurvePatchHeader.aHeader` — `audit`
    `placeholder_fields`: **0**), and added `CSmdSubmesh` (44 B, **50**
    structs total in `/ghidra-mcp`) typed onto `DestroySmdSubmesh`.

### Remaining tests

### Differential tests

The v50 and v51 `+bsp -threads 1` references for reconstructed maps
compare the two compilers on the same exported MAP. They cannot establish
which source files or settings produced the shipped levels.
`recovered_draw_intersections_and_patch_textures` covers collapsed corners
(`Locust`, `dl`), rotated texture offsets (`tmm_ctf`, `tmm_dom`), patch
normals (`ruiner`) and mixed-case patch texture reuse (`trial`).
`recovered_fog_intersections_use_stored_planes` compares `rng` and
`run_ctf` after clearing only the lightmap UVs of unlit surfaces. Using
stored fog planes reduced the differing v50 vertex bytes from 766 to 89
per map, all in those unused fields. In v51 the translated `func_rotating`
planes select the texture axes, avoiding three extra `a_city_1/la2`
records. Only 94 unused lightmap UV bytes per map differ in v51.

On `kraft`, the untranslated inline model uses the stored windings
before axial reordering. This preserves both 169.5 and 169.625 along
surface 2450. On `Site667`, T-junction repair retains the IDs assigned
to the original corners. Searching for the same line again can fail
when its direction is parallel to the basis seed. Both maps matched
every decoded BSP entry in both versions. Unchanged `-onlyobjs` updates
also reproduced all ten `kraft`, `Requiem`, `enter`, `rng` and `run_ctf`
archives across the two versions.

On `prayer`, a narrow brush cut has fewer than three edges longer
than 0.2 units. When opposite vertices are equally far from the cut,
the first one determines which child receives the brush. This restores
the v50 split at node 168 and its three missing descendants. Only ten
unused projection bytes on `CoronaN02` differ from the original v50
build. The v51 build matches every decoded entry.

The v51 `dem` and `dem_dom` exports both match every decoded BSP entry.
Brush 1849 retains the bevel selected while parsing the brush. Looking
it up again after registering plane 5588 replaced its original plane
4858 and dropped one side. The two translated bevels are 5442 and 6050.

On `Summoning`, two `NoDraw` planes keep their small X components
through portal construction. Snapping them as if they were drawn
changed five leaf bounds in each version. After draw emission, classic
LIGHT must traverse the split planes using the normals written to
`SPlanes`. Retaining the pre-emission components in memory caused the
combined `Summoning` bake to disagree with standalone LIGHT in both
formats, including 70 grid bytes in each. The corrected 29 reconstructed
v50 MAPs compiled under both versions produced 848 decoded entries:
44 of 58 archives matched all entries. The remaining differences were
512 bytes of unused unlit UVs, 59 bytes in v50 effect texture records
and two invalid v51 fog indices (`Refinery` and `esut`). All 58
unchanged `-onlyobjs` updates reproduced the Rust archives byte for byte.
These comparisons use the same reconstructed sources in both compilers.
All 58 PRT1 and SPRT1 sidecars matched the original files byte for byte,
including CRLF line endings. On `kraft` the padded minimum Y must be
stored as a float before clipping. At X = −112 the resulting portal
corner has Z = 62.466259, one float step above the other end at X = 0.

The [parity test](../shinemap/tests/parity.rs) compares sorted, decoded SPCK
entries against checksums from the original executable identified above.
Under Wine, all entries also matched byte-for-byte in direct comparisons:
`+bsp` for room, rotate, arch, mesh, angles and player; `+bsp +vis` for
split; `+bsp +light` for point; `+bsp +vis +light` for lit, extra, wide and
border with the corresponding LIGHT switch (wide uses `-extrawide`).
Additional `+bsp` references cover door, pivot, hinge and lampdoor.
`tess64`, `tess128`, `tessdoor`, `tessfog`, `tessdiag` and `tesspivot`
use the installed `mymoph1` and `MMorphN05` effectors to check grid spacing,
fog fragments, slanted faces without lightmaps and cuts through the local
origin. `tesslit` also runs VIS and LIGHT.
`diagdoor`, `diagpair` and `diagthree` shear one to three inline brushes and
disable lightmaps to expose edge numbering. They also check bevel texture
inheritance, source plane order, float-rounded plane distances and model
bounds. `nearpatch`, `finepatch`, `limitpatch` and `farpatch` offset a
straight patch edge by 0.125, 0.21, 0.25 and 0.375 units respectively.
Only the last one leaves the wall unsplit.

Separate `+bsp +vis` corridor builds (`bendhall`, `zigzag`, `gauntlet`,
`longhall`) use 1, 3, 7 and 31 alternating partitions. The largest has
68 clusters and 72 portals. Set `SHINEMAP_PORTAL_DIR` to the original
`Bin/TempShineMap` directory to rerun standalone VIS using the original
SPT files and check that the resulting archives are unchanged.
`joinedge` and `joinpivot` add a second brush along part of a door edge.
`patchjoin`, `patchbow` and `flatjoin` compare straight and curved patch
borders against a room edge. These also test the intermediate normal
rounding at `004285c3` and `0042864a`.
Use `+bsp` for `fogbox`, `fogarch`, `fogpeak`, `fogabove` and `misty`.
Use `+bsp` for the original `mistx` and `--legacy-bugs` on the Rust side.
Use `+bsp -nofog` for `skipfog` and `+bsp -notjunc` for `skipjoin` and
`skippatch`. Use `+bsp +light` with the original default worker settings
for `mistylitmany` and `fogboxlitmany`. These match Rust with one and four
workers. The original with `+light -threads 1` differed from its default
run by one red level at eight and two pixels respectively.
For walllamp1, lampbake1 and doorlight1 use `+bsp -threads 1 +light -threads 1`.
The original default 16-worker runs gave different base and switched light
bytes for walllamp and doorlight. Two single-worker walllamp runs agreed.
`0043b9c0` writes a shared `g_nBakeStyle` read by `0043aee0`, a possible
cause for the style differences. Rust standalone LIGHT reproduced all eleven
lit references in this group.

`original_sky_settings` compares `sunup`, `sundown`, `sundiff` and `sungreen`.
For each `+bsp +light` run, install only its matching exported `.ses` in
the disposable `Data/Effectors` directory. They share the `TestDay` name.
Use parentheses for `SunParms (1 3 5 100 0 90)` and `SurfColor (0 1 0)`;
the original reported script errors with quoted vectors after `=`.
The `sundiff` probe exercises that fallback: `SurfColor = '0 1 0'`
gave the same output as `SurfColor (1 1 1)`. With `SurfLight = 80`,
v50 LIGHT stores `floor(length([80,80,80])) = 138` in the sky texture
value (`00437ebd`). Rust preserves this syntax quirk in legacy mode.

`original_ini_settings` adds 28 CLI builds and one standalone relight.
For each exported `.map`,
place its matching `.ini` in the isolated `Bin` as `ShineMap.ini` for that
run only. Use `+bsp` for the five `fog*` cases with INIs, `inifog` and
`inijoin`; `+bsp +vis` for `inivis`; and `+bsp +vis +light` for the
remaining `ini*` and `cli*` builds.
Append `-point 3` for `clipoint` and `-area 2` for `cliarea`. `iniwide`
matched normal sampling, while `iniboth` matched `-extrawide`. `iniarea`
also checks first-channel rounding during grid RGB normalization at `0043cf79`.

Use `+bsp` for the `lm*` maps except `lmcurve` (`+bsp +light`), `lmlit`
(`+bsp +vis +light`) and `lmwide` (`+bsp +vis +light -extrawide`).
`lmoverride` uses `T12/HOLE01A2` with SES `LMRes = 16` in an 8-unit
world. `lmfrac` checks the stored reciprocal scale at a spacing of 11.
For `lmrelit`, copy `lmlit.slv` to `lmrelit.slv`, set `LMResolution=16`
and run `ShineMap.exe +light lmrelit`. Only `SLighting` changed among
decoded entries. These tests use a disposable installation.

For the brush tests, use `-nowater` on `dropwater`, `dropslime`, `droplava`;
`-nodetail` on the other `drop*` cases; `-fulldetail` on `full*` (add
`+vis` for `fullvis`); both detail switches on `bothdetail`; `-ignoreleak`
on `ignorehole`. `keepdetail` uses plain `+bsp`. `inowater` uses its INI.

### v51 executable comparisons

`original_v51_compiler` uses the ShineRadiant executable and its adjacent
DLLs in a separate staged `Bin`. Run `+bsp` for the `v51*` inputs, adding
`+vis` for `v51bendhall`, `v51zigzag`, `v51gauntlet` and `v51longhall`,
or `+light -threads 1` for `v51doorlight1`, `v51lampbake1`, `v51light`,
`v51border`, `v51point` and `v51bow*l1`. Use `+bsp -notjunc` for
`v51skipjoin` and `v51skippatch`. Set `SHINEMAP_V51_REFERENCE_DIR`
to the resulting `Data/Maps` and `SHINEMAP_V51_PORTAL_DIR` to the staged
`Bin/TempShineMap`. The four original SPRT1 files reproduce the visibility
entries through standalone VIS. On a single-cluster room with zero portals,
the v51 executable faulted during passage generation under Wine (division
by zero at `0043b106`), with or without `-merge`. Both `-nopassage` and
`-fast` succeeded on the six-face test room, returning a single PVS bit
and a single PHS bit. Rust retains this result in every mode.

New v51 builds lowercase ASCII brush material names in `STexInfo` and `SFog`.
`00431480` calls `0047bed6` on brush names. `00431130` passes patch names
through unchanged. `00438530` compares names case-insensitively, so a
source patch that creates a new record retains its original spelling.
`v51mixed` changes the case of one repeated brush material and gives
identical decoded entries to `v51room`. Conversion preserves existing bytes.

The 95 matches cover selected rooms, corridors, inline geometry, tessellation,
embedded meshes, flares and patches. The legacy `v51arch` grid is 9×11;
the default symmetric subdivision gives 9×9. Six patch heights match with
point lighting. The v51 facet builder skips patches with zero indices,
so those patches receive lighting without casting shadows. The v51
`+light -patchshadows` switch leaves that check in place. Wine produced
identical decoded entries with and without it on `trenchbroom/room.map`.
When standalone Rust LIGHT finds a different grid size than expected,
it tries the other v51 subdivision rule and requires the rectangle size
and every control UV to match before using it. Other layouts still use
interpolation from the archived UVs. On the original 9×11 room BSP this
removed all 189 differing `SLighting` bytes with `+light -x87` and no
`--legacy-bugs`.

After T-junction
repair, `0042e790` rotates the winding to the first vertex whose two
neighbors both start new source edges, if one exists. `v51extra` and
`v51wide` match after excluding scratch-buffer padding from the average
of open neighbors (`0043fb10`).

On v50, `-extrawide` can read beyond the 256-column supersample
buffer in `0043b9c0`. Rust bounds these reads even in legacy mode.
Compare full archives first. On the shipped `konst` BSP at `-point 0.75`,
all 207 differing lightmap bytes and 10,074 extra nonblack switched
pixels in the serial original fell in columns 126–127 of 128-wide
surfaces. These pixels also change rectangle cropping and the first
rectangle index of later surfaces. The `konst` and `Site667` wide
regressions expand switched rectangles before comparing pixels, exclude
those two columns only on full-width surfaces, and check the remaining
entries with just the rectangle count and index cleared in `SSurfaces`.

When a second fog volume cuts a wall, its new outside fragments start
with fog index −1. Both compilers matched all ten `SSurfaces` comparisons
for single, overlapping, reversed, crossing and patch-containing rooms.
All v50 entries matched; the v51 differences were confined to `SFog`.

Models and standalone effects precede the extra fog fragments. The last
fog brush intersecting the mesh bounds or effect origin wins. v51 also
adds SES `ShineMap` `Mins` and `Maxs` to the effect origin. In legacy
mode a missing `ClientEffect` stage warns and skips the instance.
All ten Wine probes matched `SSurfaces`, including `dish.smd`. Three
v50 `Probe` effects had nonzero texture shifts and flags in `STexInfo`
where `0042c990` leaves stack fields unset. Rust keeps deterministic values.

`v51fogbox` still differs at `SFog+68`. `0042ab00` separately allocates
the reversed fog side. `0042f900` divides its address minus the brush's
side-array address by 136 and accepts negative results below seven. Under
Wine the original probe repeatedly gave -1017; adding a `message` property
gave 1 and the tessellated variant gave -1649. Rust retains the valid
forward side index. Restoring SPCK padding does not change this field.
On the mixed door fixture, six repeats of the unmodified MAP returned
−1542290. Adding a world `message` of 1, 7, 15, 31, 255 or 511 ASCII
characters gave 1; lengths 63 and 127 gave −1542309 and −375 respectively.
Only `SObjects` and `SFog` changed. Rust returned 1 throughout.
In a fresh six-wall `v51fogbox` stage the six identical runs gave −393.
The same message lengths in ascending order (1, 7, 15, 31, 63, 127,
255, 511) gave 1, 1, −393, −394, −1542309, 1, 1, 1. All 14 builds
matched Rust outside `SFog+68..72`, including every object edit.

### Running comparisons

When `SHINEMAP_REFERENCE_DIR` (v50) or `SHINEMAP_V51_REFERENCE_DIR` (v51) is set, the test
also checks every byte of the legacy build after restoring unused padding,
including compressed data and offsets. Logs are excluded.

```sh
SHINE_TEST_DATA_DIRECTORY="$PWD/../NMG/HTT/Data" cargo test --locked -p shinemap --test parity -- --ignored
```

Set `SHINEMAP_FIXTURE_DIR` to an empty directory to export the inputs. In an
isolated installation, put those files under `Bin/Maps`, run `ShineMap.exe`
from `Bin` with the stages above and each map stem, and retain the logs in
`Bin/TempShineMap`. Set `SHINEMAP_REFERENCE_DIR` to that installation's
`Data/Maps` on a second test run, with the export variable unset, to check
every byte and report the first divergent lump and offset.

### Mesh and lighting switch probes

Use `+bsp +light -threads 1` for `litmesh`, `litangles`, `litplayer`,
`darkmesh` and their `v51` counterparts. These cover a rotated dish and
the player model with point lighting, plus a dish without lights. Adding
`-novertex` to `v51litmesh` produces `v51skipmesh`: v51 still samples
mesh vertices before checking that switch (`0043fb10`).

Use the same command with `-novertex` for `v51novert` and `v51novertpatch`,
`-nogrid` for `v51nogrid` and `v51nogridflare`, both long forms
`-novertexlighting -nogridlighting` for `v51neither`, and `-noflarelights`
for `v51noflare`. The last option also reads `[LIGHT] NoFlareLights`.
The original skips grid tracing after computing its size (`004432a0`):
fresh builds contain zeros, and standalone LIGHT keeps existing samples.
Relighting `v51doorlight1` with flares disabled removes its switched style
data and gives the same decoded output as `v51noflare`.

`nsmesh` and `nsplayer` in both versions and `v51nsbow` use `+bsp +light
-threads 1 -nosurf`. This keeps BSP solid tests and skips surface shadow
and transmission tests for grid, vertex and lightmap rays. For the other
v51 probes use the same command with `-samplesize N` for `v51sizeN`
(`v51sizebow` uses 8), or `-stylesmin N` for `v51styN` and `v51dimN`.
`v51dim` omits the switch and matches `v51dim5`.

### Counting fixture coverage

After a successful full parity run with a fresh export, set both reference
directory variables (they can point to the same directory) and run:

```sh
SHINEMAP_AUDIT_EXPORT=/path/to/export cargo test --locked -p shinemap --test parity staged_inventory -- --ignored --nocapture
```

The inventory groups the staged archives by exact decoded entry names
and bytes, counting `lmrelit` separately from its source build. The current
378 staged files gave 331 distinct outputs. The 345 passing cases cover
322 distinct outputs. Of the nine remaining groups, five `filter*` probes
lacked SES script delimiters, `v51lit` stopped during VIS, and default
multithreaded `walllamp` and `doorlight` produced different lighting in
each of four reruns. Their single-worker versions are covered. That leaves
`v51fogbox` as the one outstanding case among 323 reproducible outputs in
this snapshot. This measures the staged corpus only; it is not a measure
of arbitrary map support.

Further differential tests should cover leaks, multi-brush models, clipping at
exact thresholds, filtering at page edges, end-to-end texture projection and x87
rounding. Start with one worker: the original uses globals for the current
style and excluded surface. Rust texture-aware relighting of `esut`, `prayer`
and `trial` produced byte-identical archives with one and four workers.
