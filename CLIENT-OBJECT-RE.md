# Client object analysis

Static analysis of `Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Names are descriptive inferences, not recovered source symbols or runtime proof.

## Fifty-function review

The following 28 formerly unnamed functions were named in Ghidra:

| Address | Name |
|---|---|
| 10007bb0 | ClientCreateTimedMediaEffect |
| 10007e50 | ClientEmitTrajectoryMediaTrail |
| 10007f60 | ClientUpdateTrajectoryTrailEffects |
| 100089e0 | CopyVector4ToObjectAndOutput |
| 10009f00 | ClientSelectWeaponAndNotify |
| 1000a0c0 | ClientQueueWeaponMediaObject |
| 1000a890 | ClientUpdateAnimatedColorTable |
| 1000be80 | ClientGameStaticConstruct |
| 1000c140 | ClientUpdateViewWorldLeafAndAxes |
| 1000d320 | ClientUpdateMovementSurfaceSounds |
| 1000dad0 | ClientReflectObjectTrajectoryOnCollision |
| 1000dbe0 | ClientAdjustObjectTrajectoryForCollision |
| 1000de70 | ClientResetSnapshotObjectInterpolation |
| 1000df10 | ClientTransitionSnapshotObjectState |
| 1000e060 | ClientInstallInitialSnapshot |
| 1000e160 | ClientTransitionToNextSnapshot |
| 1000e350 | ClientGetOrCreateObjectByNumber |
| 1000e440 | ClientStageNextSnapshot |
| 1000e540 | ClientReadNextAvailableSnapshot |
| 1000e5c0 | ClientAdvanceSnapshotsForTime |
| 1000e740 | ClientPrepareSnapshotObjectsForFrame |
| 1000e9e0 | ClientInterpolateSnapshotObjectTransform |
| 1000eb10 | ClientEvaluateObjectRenderTransform |
| 1000ec40 | ClientUpdateAndQueueSnapshotObject |
| 1000f5d0 | ClientProjectObjectShadowMark |
| 1000fa80 | ClientUpdatePlayerObjectEffects |
| 1000fd00 | ClientInitializeObjectModelBoneSlots |
| 1000fdc0 | ClientObjectGetSignedField3B4 |

The remaining 22 were reviewed and commented but remain unnamed pending better
evidence: `10003b00`, `10005db0`, `10005dd0`, `100065a0`, `100071c0`,
`10007ad0`, `10008460`, `1000a560`, `1000ab60`, `1000be90`, `1000cf40`,
`1000d210`, `1000d240`, `1000efe0`, `1000f1d0`, `1000f210`, `1000f440`,
`1000f4f0`, `1000f840`, `1000fbd0`, `1000fc30`, and `1000fc60`.
Several are exit-callback registration wrappers or have unresolved flag,
interface, and media meanings.

Ghidra type `ClientObjectObservedPartial` records observed fields in the
0x400-byte allocation: object number, kind, current trajectories, render
transform, and snapshot state bytes. Most bytes remain undefined. The object
lookup's decompiled return type is unreliable; its ABI was not overridden.
