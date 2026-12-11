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

## Second fifty-function review

The following 40 functions were renamed based on static behavior; names are
inferred, not original symbols:

| Address | Name |
|---|---|
| 1000fdd0 | ClientObjectGetSignedField3B6 |
| 1000fde0 | ClientUpdateWeaponAttachmentState |
| 1000fee0 | ClientStartWeaponSwitchAnimation |
| 10010270 | ClientUpdateWaistAndTorsoAim |
| 10010420 | ClientStartStepAroundRightAnimation |
| 10010470 | ClientStartStepAroundLeftAnimation |
| 100104f0 | ClientStartStandingLegAnimation |
| 10010540 | ClientStartStandingLegAnimationIfAllowed |
| 100105a0 | ClientStartRunningLegAnimation |
| 10010770 | ClientStartWalkBackwardLegAnimation |
| 10010800 | ClientResetWaistBoneOverride |
| 10010870 | ClientResetHipBoneOverrides |
| 10010920 | ClientStartJumpingLegAnimation |
| 100109f0 | ClientStartSwimmingAnimation |
| 10010a20 | ClientStartStandingWeaponAnimation |
| 10010b60 | ClientStartRunningWeaponAnimation |
| 10010cb0 | ClientStartRunningWeaponAnimationReset |
| 10010dc0 | ClientStartWeaponFireAnimation |
| 10010fd0 | ClientStartWeaponFireAnimationReset |
| 100110f0 | ClientSelectWeaponAnimationForMovement |
| 100111f0 | ClientStartRunningWithNegativeHipOffset |
| 100112b0 | ClientStartRunningWithPositiveHipOffset |
| 10011370 | ClientSelectLocomotionAnimation |
| 10011540 | ClientStartPlayerDeathAnimation |
| 10011600 | ClientStartObjectDeathAnimation |
| 10011650 | ClientUpdatePlayerModelAnimation |
| 10011ff0 | ClientBuildSnapshotCollisionObjectLists |
| 100120a0 | ClientTraceSnapshotCollisionObjects |
| 100122d0 | ClientTraceWorldAndSnapshotObjects |
| 10012420 | ClientPointContents |
| 10012430 | ClientPointContentsWithLeaf |
| 10012640 | ClientAdjustPositionForObjectMotion |
| 10012730 | ClientPredictItemPickup |
| 10012b70 | ClientDispatchPlayerStateSnapshotEvents |
| 10012c30 | ClientHandlePlayerStateTransition |
| 10012da0 | ClientInterpolatePlayerSnapshotState |
| 10012ef0 | ClientPredictPlayerStateFromCommands |
| 100132f0 | ClientInitializeSpriteObjectPool |
| 10013340 | ClientFreeSpriteObject |
| 10013390 | ClientAllocateSpriteObject |

Ten further functions were commented but left unnamed: `100101d0`,
`100117c0`, `10011860`, `100118f0`, `10011b50`, `10011cf0`, `10011ec0`,
`10012540`, `10012910`, `10012b30`. Some have unreliable x87 or return-type
reconstruction; effect and sound identities also remain uncertain.

The Ghidra `ClientSpriteObjectPartial` structure records the observed 0x134-byte
sprite-pool record. The pool holds 0x180 records; exhaustion recycles an active
tail object. Linkage, timing, media storage and color/position fields are
partially inferred; at that point variant handle width was unconfirmed. Switching animation
uses case 8 for sonic while several other selectors use case 7; this static
discrepancy needs investigation rather than assuming it is a bug.

## Third fifty-function review

The following 29 previously unnamed functions were named in Ghidra:

| Address | Inferred name |
|---|---|
| 100133e0 | ClientCreateCurvedSpriteEffect |
| 10013670 | ClientUpdateCurvedSpriteEffect |
| 100139b0 | ClientCurvedSpriteHasPointInFrontOfView |
| 10013ad0 | ClientDrawCurvedSpriteSegments |
| 10013c40 | ClientDrawViewFacingSpriteSegment |
| 10013ef0 | ClientCreateSpriteEffect |
| 10014010 | ClientUpdateAndQueueSpriteEffects |
| 10014650 | ClientCalculateViewWeaponTransform |
| 10014c30 | ClientCalculateCenteredViewport |
| 10014cf0 | ClientCalculateThirdPersonCamera |
| 10015030 | ClientApplyFirstPersonViewOffsets |
| 10015940 | ClientCalculateViewFieldOfView |
| 10015ae0 | ClientBuildCameraView |
| 10015f80 | ServerObjectStaticConstruct |
| 10015fb0 | ClientPlayWeaponFireEffects |
| 100163b0 | ClientLoadSoundIfNamed |
| 10016c80 | ClientInitializeWeaponMediaEntry |
| 10017030 | ClientClearWeaponMediaInitializedFlags |
| 10017050 | ClientPrecacheWeaponMedia |
| 10017130 | ClientUpdateWeaponProjectileObject |
| 100172b0 | ClientProjectObjectCollisionMark |
| 100173d0 | ClientPlayObjectCollisionSound |
| 10017480 | ClientUpdateBouncingModelObject |
| 100178f0 | ClientSpawnRandomizedModelFragments |
| 10017a00 | ClientSpawnSpriteTrailAlongSegment |
| 100184e0 | ClientDrawObjectRadialEffect |
| 10018790 | ClientUpdateBouncingRadialEffectObject |
| 10018940 | ClientDrawProjectileRadialEffect |
| 10018bd0 | ClientUpdateMovingRadialEffectObject |

The other 21 received comments but remain unnamed: `100149b0`, `10014a80`,
`10015f10`, `10015f90`, `10016190`, `10016270`, `10016340`, `10016370`,
`100176b0`, `10017ca0`, `10017e20`, `10017ef0`, `100182d0`, `10019ec0`,
`10019ed0`, `10019f80`, `1001a010`, `1001a1f0`, `1001bbb0`, `1001bc20`,
and `1001bc50`. Their effect identities, class roles or ABI need more evidence.

The sprite update at `10014010` indexes its first media array using two-byte
strides and reads signed 16-bit handles. The prior partial structure has been
updated to `short[16]` at `+0x1c`, resolving the handle-width uncertainty.
The curved effect samples a cubic curve and submits view-facing quads;
specific gameplay uses and runtime behavior are not established.
# Trajectory layout follow-up

The Ghidra type formerly named `ClientTrajectoryPartial` is now
`ClientTrajectory`, a complete 0x28-byte observed layout:

| Offset | Field | Evidence |
|---|---|---|
| 0x00 | `int kind` | Selects trajectory calculation in `ClientEvaluateTrajectory` (`1000d8b0`). |
| 0x04 | `float start_time` | Subtracted from evaluation time. |
| 0x08 | `float duration` | Used for clamping and sinusoidal phase. |
| 0x0c | `float base[3]` | Base position or angles. |
| 0x18 | `float delta[3]` | Motion vector; collision reflection writes these words at `1000dad0`. |
| 0x24 | `float gravity` | Applied to Z for kind 6. |

`ClientEvaluateObjectRenderTransform` (`1000eb10`) evaluates trajectories at
object offsets +0x3c and +0x64, exactly 0x28 bytes apart, corroborating the
boundary. The original source type and enum names are not established; the
complete layout describes the observed representation, not every possible
semantic interpretation. Sinusoidal evaluation has no local duration-zero
check; runtime consequences are unverified.
