# Server trace result follow-up

`ServerTraceResultPartial` is still incomplete. In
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
hit object at +0x38. The exact +0x34 meaning, surface type, and two trailing
bytes inside the embedded collision plane remain unresolved. The Ghidra type
retains `Partial` rather than claiming those details are known.

Further checks: `EntityDispatchCollisionTouchCallbacks` (`1004ac00`) forwards
the plane at +0x18 and the pointer at +0x2c to both objects' touch callbacks,
supporting the surface-pointer interpretation, but does not establish its
concrete type. `WorldInitializeBoxHull` (`10128400`) initializes plane axis
and sign fields at +0x10 and +0x11 but does not independently classify the
two trailing bytes. The special +0x34 path invokes an indirect virtual method
in `ServerClipBoxTraceToAreaObjects`; its target and resulting classification
semantics have not been identified.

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

The classification at trace +0x34 and the plane's last two bytes remain
unresolved; these observations do not establish a complete trace layout.
