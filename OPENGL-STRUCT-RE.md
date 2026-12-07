# RendOGL structure reconstruction

Target: `Bin/RendOGL.dll`, PE32 x86, SHA-256
`24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`.
Offsets and pointer sizes below describe this binary, not a 64-bit native ABI.
These are static-analysis findings; no runtime behavior was verified in this pass.

## Status and approach

The Ghidra inventory initially contained 82 structure names containing `Partial`.
That is a worklist, not a count of complete or incomplete layouts: a type may
have all bytes assigned while field semantics, ownership, or calling conventions
remain unknown. Some structures also have overlapping partial views.

Current inventory: 119 structures whose names contain `OGL`, all in
`/ghidra-mcp`; 103 of these contain `Partial` in their names. Counted using
Ghidra's structure-kind and case-insensitive name filters. These include helper
structures and overlapping views, not necessarily distinct original classes;
the other 16 names are not evidence of full semantic or ABI verification.

For each layout, compare allocation size, constructors, writers, readers,
destructors, array strides and relevant assembly. Keep unidentified fields
explicit; do not infer ABI compatibility from a plausible name. Prioritize:

1. Renderer/view state, dynamic lights, effectors, texture and image objects.
2. Resource archives and image formats; distinguish disk records from objects.
3. BSP, collision and terrain, then SMD/SMM animation and models.
4. Particles, procedural textures, shaders, parser/runtime helper structures.
5. Confirm ownership and function interfaces, then test against the DLL.

## Findings in this pass

### Effector: `OGLEffectorPartial` (0x130 bytes)

`EffectorAllocate` at `0x20039030` allocates and clears 0x130 bytes;
`DestructEffector` at `0x20036090` is the primary cleanup evidence.

| Offset | Static observation |
|---|---|
| 0x0c | Secondary flags tested in rendering and sequence handling. |
| 0x10 | Value passed to `SetCullModeCached`. |
| 0x18 | Render sort class; class 1 is processed in the portal path. |
| 0x74–0x7f | Pointer/count/capacity for 0x38-byte layer records. Each record may own layer objects and extra allocations. |
| 0x80–0x8b | Owned pointer/count/capacity for 0x20-byte vertex-deformation records. |
| 0x110 | Client effect object, destroyed through its virtual function. |
| 0x120–0x12b | Pointer/count/capacity for owned hardware pass-group pointers. |
| 0x12c | Optional pointer to 0x114-byte surface/light settings, freed in destructor. |

`ParseEffectorSurfaceAndLightSettings` (`0x2003ee00`) supplies field names for
the pointed-to `OGLEffectorSurfaceSettingsPartial`, including flags, sun
parameters, surface light/color, texture name, LF settings and bounds. String
array extents are inferred from adjacent fields; source-string limits and
allocation failures have not been verified.

### View and light

`OGLViewStatePartial` is copied in 0x1a4-byte blocks at `0x20057030`. In the
main-view construction at `0x20058370`, +0x0c holds a forward vector, +0x18
holds a negated second angle-derived vector, +0x24 receives a third vector, and
+0xd0 is initialized from the view origin. The exact coordinate handedness and
the role of the second origin in portal views need confirmation. The nested
`OGLViewOrientationPartial` retains these offsets and leaves the rest unknown.

`OGLDynamicLightPartial` has stride 0x38. At +0x0c are three floats used as RGB
contributions (`0x20049420`, `0x20073200`); +0x18 is used as a radius in
frustum/BSP and projected-light calculations and squared in point-light
intensity. +0x28 is a working position: `0x20047b80` copies the world position
there, while `0x20047be0` transforms it to object space. Color scaling and
potentially inconsistent distance comparisons still require verification.

### Terrain and flare

`OGLTerrainSectorPartial` has display-list names at +0x68 and +0x6c, not
pointers: `DeleteTerrainSectorDisplayLists` at `0x20078280` deletes and clears
both. The earlier smaller `OGLTerrainSectorDisplayListsPartial` is an
overlapping view; the cleanup function now uses the fuller sector type.

`OGLSystemFlareEntryPartial` has stride 0x2c. `0x20071d40` writes a computed
three-float position at +0x1c and a scale-derived half-size at +0x28 before
drawing. These are represented by `OGLSystemFlareDrawCache`; coordinate-space
details and x87-derived math are not runtime verified.

#### Terrain sector collision follow-up

`BuildTerrainSectorCollisionPlanes` (`0x20026f80`) samples the 33×33 sector
height grid at step 8 when `lod_error[1] <= 5`, otherwise step 4. For each
coarse cell it emits one four-edge face when the fourth point is within 0.1 of
the first triangle's plane; otherwise it emits two three-edge faces. Mesh bounds
expand sector bounds by one unit. Both face and plane arrays are owned by the
sector's collision mesh and released by `DestructTerrainSector` (`0x20024900`).

`FindOrAddTerrainCollisionPlane` (`0x20027630`) reuses the first same-facing
plane whose three supplied sample distances lie in [-0.1, +0.1]. New records
contain a 3-bit negative-normal-component mask and a normal-table index.
Assembly in both trace paths confirms the mask is an integer support-vector
index, despite a misleading float interpretation in the decompiler. The
noncached trace clips an interval against the face and its edge planes using
`ClipTraceIntervalAgainstPlane` (`0x20027be0`), with an observed 0.125
distance bias; the cached path uses per-plane intersection scratch arrays.

`TraceTerrainSectorPlanesCached` (`0x20027920`) reserves two 0x2000-byte
scratch regions, each holding 2048 four-byte values, and does not visibly
check the plane count against that capacity. This is a static local bound, not
proof that a normally generated sector can exceed it. The triangle-plane
helper returns -1 for a zero-length normal, and the builder may pass that index
to its edge-plane helper without a local negative-index check. Degenerate input
reachability and all runtime consequences remain unverified.

`InitializeTerrainSectorFromHeightMap` (`0x200251a0`) also appends 0x10-byte
auxiliary records for selected nonzero cell IDs. The new
`OGLTerrainSectorSampleAuxPartial` captures height, row, column, and the two
observed byte values; their complete meaning and initialization of the other
two bytes remain unresolved.

### Image and texture objects: follow-up

Static inspection of `ConstructDdsImageFromMemory` (`0x20089b10`),
`ConvertImageToTexturePayload` (`0x2007f510`), and
`DestructImageBase` (`0x20086550`) shows that `OGLImagePartial` is
format-dependent:

| Offset | Observed use |
|---|---|
| 0x0c | Bit depth in selected decoded formats; compressed byte length for DDS formats 9, 10, 11. |
| 0x14 | Palette transparency index in indexed conversion; DDS mip count for compressed formats, defaulting to 1. |
| 0x18 | Owned decoded four-byte pixel allocation on relevant paths. |
| 0x1c | Owned indexed pixel bytes or, for compressed DDS, the compressed payload. |
| 0x20 | Owned hash table: 0x8000 pointer buckets, whose linked nodes and table are released at `0x20086620`. |
| 0x28 | Owned palette; indexed conversion reads 256 RGB triples. |

These are not interchangeable fields in a format-independent Rust struct.
The value at +0x10, all format-specific invariants, allocation-failure behavior,
and decoder channel ordering remain to be established. In particular, names of
the reused fields are historical and their comments describe the alternative uses.

`FindOrAllocateTextureInfo` (`0x2007d230`) allocates 0xe4 bytes for
`OGLTextureInfoPartial`. `CreateTextureFromImageObject` (`0x2007f9e0`) writes
image dimensions at +0x98/+0x9c, average color at +0xa0 through +0xa8, and
converter payload format at +0xac. The converter uses integer division for the
averages before conversion to float; the caller scales the results. Other
creation paths and interpretation of the duplicate dimensions at +0x90/+0x94
remain to be checked. The range is represented as `OGLTextureImageMetrics`.
The texture at +0xc0 links to the next numbered sequence frame
(`0x2003f840`); neighboring words remain unknown. `0x2007c2d0` frees owned
buffers at +0xcc, +0xd0, +0xd8, +0xdc, and +0xe0 for active entries, but
retains registry objects for reuse.

Assembly at `0x2003fa83`–`0x2003faf9` confirms the numbered-sequence loader
unconditionally writes zero through `last_frame + 0xc0` after its loop.
`last_frame` starts at zero, so a first-load failure or a loop that never runs
reaches a store at address 0xc0; actual input reachability and runtime effects
remain untested.

### SPCK resource archive records and cache

`OpenResourceFile` (`0x200851b0`) reads a 0x14-byte header and follows
absolute offsets to 0x58-byte directory records. The new
`OGLResourceDiskEntryPartial` explicitly separates this disk layout from the
0x60-byte runtime `OGLResourceEntryPartial`:

| Disk offset | Runtime offset | Observed use |
|---|---|---|
| 0x00 | 0x00 | Name, 64-byte disk region; copied as a NUL-terminated string. |
| 0x40 | 0x40 | Stored payload size. |
| 0x44 | 0x48 | Absolute payload file offset. |
| 0x48 | — | Next directory record offset; a negative value ends traversal. |
| 0x4c | — | Read but not copied by this loader; meaning unknown. |
| 0x50 | 0x50 | Copied word; meaning unknown. |
| 0x54 | 0x54 | Compression selector: zero is direct, 2 invokes LZSS. |

The loader allocates `entry_count * 0x60`, then checks the actual traversed
count only after following the chain; malformed directory bounds and cycle
behavior remain untested. Runtime +0x44 starts at zero and is set after a
load; `GetResourceEntryLength` falls back to stored size while it remains zero.
For nonzero compression, the read path consumes a four-byte decoded-size
prefix. Assembly `0x200857f5`–`0x20085806` confirms that this prefix is stored
as loaded size and returned: Ghidra's `unaff_retaddr` there is a decompilation
artifact. Only selector 2 calls the LZSS function in the inspected path; behavior
for other nonzero selectors needs investigation.

There are eight shared 0x420-byte cache slots. `ConstructResourceFileHandle`
(`0x20084ee0`) reuses a matching path or chooses an unpinned slot by its
timestamp; slot flag bit 0 is set on construction and cleared by
`ReleaseResourceFileHandle` (`0x20085020`), which also resets all entry cursors.
This is an observed bit, not a reference count. Flag bit 1 indicates an open
file. `CloseResourceFileCacheEntry` (`0x20085510`) frees cached entry buffers,
the entry array, and the open `FILE`, then clears the slot. Ownership when
multiple handles name the same slot and failure-path cleanup need further
investigation. No archive runtime tests were run in this pass.

### BSP visibility records

`LoadBspNodes` (`0x20011ed0`) builds 0x3c-byte runtime nodes from 0x24-byte
source records; `LoadBspLeaves` (`0x20011ba0`) builds 0x44-byte leaves from
0x30-byte source records. Both runtime types share +0x04 primary and +0x08
alternate visibility stamps, bounds at +0x0c/+0x18, and parent at +0x24.
The existing `OGLBspTraversalNodePartial` is an overlapping traversal view,
not a separate fixed-size allocation shared by both types.

`UpdateBspPotentialVisibility` (`0x20048720`) confirms that leaf +0x28 is a
cluster PVS bit index and +0x2c is an area-mask bit index on the primary path.
It propagates stamps up the parent chain. The alternate PVS path writes +0x08,
but assembly at `0x20048824` and `0x20048858` confirms that the alternate
no-PVS fallback writes its counter to +0x04 instead; alternate traversal
(`0x20048570`) compares +0x08. The code mismatch is static evidence, not proof
of a user-visible defect; reachability and runtime effects remain unverified.

#### BSP disk, brush, texture and fog records

The Ghidra database now has separate, still-partial disk views for planes
(0x14), nodes (0x24), leaves (0x30), brushes (0x0c), brush sides (0x08),
submodels (0x38), fog (0x48), and version 50/51 texture info (0x4c/0x68).
The texture-name region sizes are inferred from the +0x28 name offset and
record strides, not from a verified independent string-length contract.
These are not interchangeable with runtime structures.

`LoadBspPlanes` (`0x2000ffb0`) converts four floats and the disk type into
runtime planes, derives sign bits and a normal-table index, and allocates 12
additional runtime records. `LoadBspNodes` (`0x20011ed0`) maps nonnegative
child indices to nodes and negative values to leaf index `-1-index`, retaining
the indices and linking borrowed child pointers. `FindBspLeafContainingPoint`
(`0x20013030`) chooses child 0 when `dot(normal, point) - distance > 0`,
otherwise child 1.

The 0x0c disk brush is reordered into a 0x10 runtime record by
`LoadBspBrushes` (`0x20012130`): disk +0 becomes runtime +4, disk +8 becomes
runtime +0, and only the low byte of converted disk +4 is stored at runtime
+8. The fog loader uses the first of those words as a brush-side base index.
Brush-side plane and texture pointers borrow model-owned arrays; negative
texture indices select a global fallback. The 0x30 runtime texture-info record
owns its duplicated name at +0x28, freed by `DestructBspModel` before the
array. The two disk texture-info variants and runtime texture info remain
separate annotated types.

`LoadBspSubmodels` (`0x200123b0`) expands each source minimum by -1 and maximum
by +1. It computes a radius from the greatest absolute expanded coordinate on
each axis; it does not subtract the source origin. Disk +0x24/+0x28/+0x2c
become runtime +0x28/+0x30/+0x34; source +0x30/+0x34 are not read on this
inspected path. Meaning of those words and of the source-origin vector remains
incomplete.

`LoadBspFogVolumes` (`0x2000f870`) allocates 0x64-byte runtime fog entries,
with an additional first entry, and derives bounds from six consecutive brush
side plane distances. The new disk/runtime fog views preserve this distinction.
The loader visibly checks the starting side index but not the full six-element
range; negative indices, error-callback behavior, malformed files, and runtime
effects remain unverified. No BSP runtime tests were run in this pass.

### Particle records and movement

`InitializeParticleSprayPools` (`0x2002c7d0`) allocates primary and optional
secondary pools with 0xdc-byte records and explicitly constructs eight
12-byte vectors at particle +0x14. These are history slots: motion and
collision consume the first, and the renderer can use a configured trail
index. Spawn
(`0x2002d4a0`) transfers a record from a pool free list to an active doubly
linked list; particle +0xd0 selects the primary or secondary pool when it is
returned (`0x2002ccb0`). The pool allocations are freed by the spray destructor
(`0x2002c540`).

The new `OGLParticleMotionConfigPartial` describes only an observed 0x120-byte
configuration prefix, not the full parent object. It captures lifetime and
color inputs, per-update velocity increment, four 0x1c-byte movement stages at
+0x74, their count at +0xe4, axis inputs, size inputs, trail index and a
life-dependent x/y scale. The prefix also contains yaw, pitch and speed with
variation at +0x00–0x17, and script `SegmOffs`/`SegmsMax` at +0x110/+0x114.
Each movement stage contains the existing 0x18-byte
`OGLEffectorWaveformPartial` at +4; this is supported by all three movement
parsers (`0x2002e860`, `0x2002e910`, `0x2002e9c0`).

`ApplyParticleMovementStages` (`0x2002d380`) uses the global-time waveform for
wave displacement and whirl rotation; squeeze evaluates at remaining/initial
lifetime. Its x87 instructions at `0x2002d3d3`–`0x2002d3f1` and common store
at `0x2002d472` scale x and y, temporarily store scaled z, then restore the
original z. This is a static instruction-level observation; no runtime test or
asset reachability test was performed. Some color helper calling conventions,
configured history bounds, zero lifetime, exceptional floating-point behavior,
and the particle's unknown +0xb0–0xbf range remain unresolved.

The script token `StackSize` writes a signed integer to configuration +0x118
without a local range clamp (`0x2002f102`–`0x2002f111`); parser default is 1.
On the ordinary spawn and rendering paths, index `n` addresses the vector at
particle `+0x08 + 12*n`: zero is the origin and 1–8 are the eight history
vectors. Assembly in `AdvanceParticleMotion` (`0x2002d077`–`0x2002d0a6`)
shifts through that same indexed range, with mode 4 bypassing this shift.
For `n=9` the selected vector is the separate position at +0x74, not history;
larger values reach further fields or memory beyond the particle. Negative
indices can cause the rendering path to read before the origin. These are
static address calculations, not a confirmed valid-input range or a
runtime-confirmed defect; actual scripts, other modes and malformed input
remain to be checked.

The new `OGLParticleSprayPartial` describes the enclosing 0x2c4-byte runtime
allocation (`0x2002f640`). It contains stage prefixes at object +0x18 and
+0x188, start-position vectors at +0x138/+0x144, active-list head at +0x150,
pool capacities/counts at +0x154–0x160, collision mode and plane parameters at
+0x16c–0x187, and owned pool allocations and their free-list heads at
+0x2b0–0x2bf. `0x2002c7d0` initializes those pools and `0x2002c540` frees
the allocation bases; free-list pointers are not separately owned. The clone
constructor (`0x2002c5b0`) allocates fresh pools, copies 0x298 bytes of
configuration from +0x18, and resets its active-list head. Initialization of
copied active counters, allocator-failure paths and unknown fields still need
verification. The parser maps stage modes to Points=0, Lines=1, Polygons=2,
PolySegs=3, Beam=4; this mapping is annotated as `OGLParticleRenderMode`.

Follow-up assembly of `UpdateParticleSprayOncePerFrame` (`0x2002dc90`) identifies
object +0x2c0 as the last-update frame stamp. It compares and writes this stamp
before checking the separate configuration argument for null. Config-relative
+0x14c/+0x150 (object +0x164/+0x168 when based at +0x18) are script `Emits`
and `VarEmits`: the update computes `Emits + ftol((rand()-0x3fff) * constant *
VarEmits)` spawn attempts. A negative spray duration applies an additional
entity-counter cap. Exact x87/`ftol` behavior remains untested.

Spawn assembly (`0x2002db5e`–`0x2002dbf4`) resolves the previously unclear
color-delta data flow: it clamps the randomized target RGBA and writes
`(target - clamped initial RGBA) / initial_life` to particle +0xc0 using the
four-component helpers. The divide helper uses a reciprocal and has no local
zero-life check. This conclusion is static; helper signatures, exceptional
floating-point behavior and zero-life reachability still require runtime tests.

### Waveforms, deformation, and texture-coordinate layers

`ParseEffectorWaveform` (`0x20039a10`) maps kind 0 to invalid and 1–7 to
Sin, Square, Triangle, SawTooth, inverse SawTooth, Hill and inverse Hill.
The mapping is now an `OGLWaveformKind` enum. Global-time evaluation
(`0x20041e30`) uses 1024-entry tables, amplitude and base; exact x87 table-index
conversion and explicit-input clamp behavior still require verification.

Each 0x20-byte `OGLVertexWaveDeformPartial` begins with a deformation dispatch
tag, followed at +4 by a 0x18-byte waveform layout and at +0x1c by a spatial
scale. The parser (`0x20039bf0`) writes the reciprocal of the script divisor;
zero sets 100 and logs an error. `0x200432f0` applies the varying wave along
normals using the vertex coordinate sum. Not every waveform kind is accepted
by that deformation implementation, and x87 behavior remains to be tested.

`OGLTextureLayerPartial` owns its modifier pointer array, modifier objects,
animation record and animation map-name storage; current texture and sequence
texture pointers refer to shared registry objects. `CopyTextureLayerDeep`
(`0x200409a0`) copies the owned records but retains texture pointers, and
`DestructTextureLayer` (`0x20040860`) frees the owned allocations. The byte at
layer +0x0d selects coordinate generation. Modifier tags established by the
compiler and dispatcher are 1 transform, 2 turbulence, 3 scroll, 4 constant
scroll, 5 scale, 6 stretch, 7 rotate; layouts for the 0x0c pair, 0x1c transform,
and partially understood 0x1c turbulence/stretch records are annotated.

`UpdateTextureLayerAnimatedFrame` assembly (`0x200407e8`–`0x2004081a`)
computes `ftol((global_time - entity_start_time) / frame_time) + offset`;
looping then takes a signed remainder by frame count. A nonzero frame time and
first texture are checked, but no local zero-count guard precedes that division.
Valid input constraints, runtime behavior, modifier parameter units, and
floating-point rounding remain unverified.

#### Texture-coordinate modifier parser follow-up

The script token tables and compilers at `0x2003bc80`–`0x2003c480` establish
the following field associations, not necessarily the evaluator's units:

| Modifier | Field offsets and script tokens |
|---|---|
| Turbulence | +0x08 Const, +0x0c Scale, +0x10 Start, +0x14 Freq |
| Stretch | +0x04 Form (integer), then Const, Scale, Start, Freq at the same offsets |
| Scale | +0x04 UScale, +0x08 VScale |
| Scroll and constant scroll | +0x04 UScroll, +0x08 VScroll |
| Rotate | +0x04 Angle, +0x08 Time |
| Transform | +0x04 VecsU triple, +0x10 VecsV triple |

`GenerateAndModifyLayerTexcoords` (`0x2004a040`) passes the rotate record's
+0x04 value to its indirect evaluator, not a pointer to the record; how the
parsed Time value affects behavior is unresolved. The compilers return success
at end of token input without visibly checking that every parameter appeared;
the allocator wrapper does not itself clear memory. Whether the underlying
allocator clears it, and whether omitted parameters occur in actual scripts,
are unverified. These observations are annotated in Ghidra; no runtime tests
were performed.

## Other important unresolved observations

* The non-square/non-power-of-two branch of
  `BuildHeightmapNormalVectorMipChain` (`0x2006cd80`) allocates a one-level
  output then falls through to another allocation and overwrites the output
  pointer; assembly at `0x2006d21b`–`0x2006d3c0` confirms the sequence.
  Reachability, ownership implications and impact are not runtime verified.
* `ComputeDepthOccludedSpriteColor` (`0x20076e10`) uses ECX for its object and
  a stack output pointer and returns with `ret 4`, as shown by its assembly.
  Ghidra's current decompiler prototype is wrong; the available prototype
  parser rejected the explicit `__thiscall` declaration. The ABI is recorded
  in a Ghidra comment; do not translate the decompiler output as written.
* Existing type names and earlier comments are hypotheses to cross-check, not
  proof that the corresponding ABI or ownership model is fully understood.
