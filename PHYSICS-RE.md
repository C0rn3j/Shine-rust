# Server trace result follow-up

`ServerTraceResult` (formerly `ServerTraceResultPartial`) is a 0x3c-byte
observed result layout. In
`ServerTraceBoxAgainstTransformedObject` (`10059530`), the three words are
rotated when a transformed trace hits; `ClientReflectObjectTrajectoryOnCollision`
(`1000dad0`) uses the corresponding trace words in a reflection dot product.
`ServerTraceBoxWorldAndObjects` (`10059a80`) copies 15 words, supporting the
0x3c-byte extent of this trace result.

`FUN_10129c00` copies five words from a collision plane to +0x18, writes
the selected brush-side surface pointer at +0x2c and brush contents at +0x30.
The first two words behave as all-solid and start-solid flags: the routine
sets start-solid when the start is inside a brush, and additionally sets
all-solid if the end is inside. `ServerClipBoxTraceToAreaObjects`
(`10059840`) sets +0x34 to -1 or -2 on respective object paths and writes the
hit object at +0x38. The +0x34 meaning and two plane bytes were initially
unresolved; see the renderer follow-up below.

Further checks: `EntityDispatchCollisionTouchCallbacks` (`1004ac00`) forwards
the plane at +0x18 and the pointer at +0x2c to both objects' touch callbacks,
supporting the surface-pointer interpretation, but does not establish its
concrete type. `WorldInitializeBoxHull` (`10128400`) initializes plane axis
and sign fields at +0x10 and +0x11 but does not independently classify the
two trailing bytes. The special +0x34 path invokes an indirect virtual method
in `ServerClipBoxTraceToAreaObjects`.

## Surface and contents follow-up

The trace's +0x2c pointer now uses `ShineCollisionSurfacePartial` in Ghidra.
`FUN_10129c00` (`10129c00`) tests surface flags at +0x24, and when bit
`0x00800000` is set follows a pointer at +0x2c through further resource data
while evaluating a possible hit. `EntityMoveTrajectoryWithCollision`
(`1004bb30`) tests surface flag `0x4` and marks its moving object for removal.
The names and overall surface size are not established; the type's 0x30 bytes
represent only the minimum extent seen here. The trace's +0x30 value is copied
from the hit brush's contents mask, which is tested against the trace mask
before the clipping routine is called.

## Renderer follow-up: model hit and plane direction

The renderer supplying the model objects is loaded by
`LoadAndInitializeRenderDriver` (`1013ba10`). In `Bin/RendOGL.dll`
(SHA-256 `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`,
preferred image base `20000000`), the type-4 model constructor at `200135c0`
installs vtable `2008fbe0`. Its +0x34 slot points to `2001bcf0`, the virtual
slot used by `ServerClipBoxTraceToAreaObjects`. The renderer loops over model
entries through +0x14c/+0x150, tests their collision shapes and records the
nearest hit's loop index in trace +0x34 at `2001c1b6`; on failure it writes
-1 at `2001c303`. The engine also uses -1 and -2 in other branches. The field
is therefore `model_collision_part_index`; whether every entry corresponds
directly to a source bone or hitbox is not established.

The renderer's BSP plane loader (`2000ffb0`) reads `SPlanes` in 0x14-byte
records, zeroes the destination array, loads normal, distance and axis type,
computes sign bits and stores a direction-table index at +0x12
(`20010120`). Helper `20001a20` selects the maximum dot product against 162
three-float directions starting at `2009c0dc`. Consequently the trace's
embedded plane contains a **normal direction index**, not two padding bytes.
Plane +0x13 is not otherwise written by this loader and is modeled as a likely
reserved byte; its original declaration and other producers are unverified.
This closes the observed trace representation, not the complete surface-object
layout or every semantic detail of the model index.
