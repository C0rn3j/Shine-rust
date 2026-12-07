# Server trace result follow-up

`ServerTraceResultPartial` is still incomplete, but its +0x18 field is now
modeled as a three-float collision-plane normal. In
`ServerTraceBoxAgainstTransformedObject` (`10059530`), the three words are
rotated when a transformed trace hits; `ClientReflectObjectTrajectoryOnCollision`
(`1000dad0`) uses the corresponding trace words in a reflection dot product.
`ServerTraceBoxWorldAndObjects` (`10059a80`) copies 15 words, supporting the
0x3c-byte extent of this trace result. The flags and remaining bytes at
+0x24 through +0x37 still need investigation.
