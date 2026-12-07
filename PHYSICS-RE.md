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
