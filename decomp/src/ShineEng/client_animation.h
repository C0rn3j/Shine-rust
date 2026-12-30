#ifndef SHINE_CLIENT_ANIMATION_H
#define SHINE_CLIENT_ANIMATION_H

#include "entity_client.h"

// Same four vectors as FrameMediaObject::transform at +0x160.
struct ClientObjectTransform {
    float origin[3], axis[3][3];
};

// Snapshot object, including the client-side pose and attachment state.
struct PlaybackEffector;
struct CCObject {
    void ClientEmitTrajectoryMediaTrail(float, int);
    void ClientUpdateTrajectoryTrailEffects(float);
    void EffectEntityAssignEffector(int, int, int);
    void EffectEntityAssignStoredEffector(int);
    void EffectEntityReleaseEffector();
    void EffectEntityUpdateEffector(int);
    void UpdateClientEntityEffectorAndSound(int);
    void ClientDispatchChangedSnapshotEvent();
    void ClientPlayPlayerModelSound(int, int, int);
    void EffectEntityAssignEffectorFromMedia(int, int, int);
    void QueueClientFrameMediaObject(int);
    void ClientEmitEntitySpriteEffect(int);
    int ClientProjectObjectShadowMark(float*);

    int objectId;
    float origin2[6];
    int storedEffector;
    unsigned renderFlags;
    int field24, packedBounds, fields2c[2], kind, effects, trajectory;
    float positionStart, positionDuration, positionBase[3], positionDelta[3], gravity;
    int angleTrajectory;
    float angleStart, angleDuration;
    float angleBase[3];
    unsigned char fields7c[0x94 - 0x7c];
    unsigned char modelIndex, model2, modelEffect, boneEffect, spawnCount, weapon;
    unsigned char field9a, loopSound, lightStyle, fields9d[3];
    int eventId, eventParam, fielda8;
    unsigned powerups;
    unsigned char fieldsb0[0xd8 - 0xb0];
    int nextPackedBounds;
    unsigned char fieldsdc[0x160 - 0xdc];
    ClientObjectTransform transform;
    float angles[3];
    CSmdModelAnimState anim;
    CSmdBoneRotationOverride boneOverrides[8];
    int field350;
    PlaybackEffector* effector;
    int field358;
    float effectStart, effectEnd, field364, trailTime;
    float pickupTime, painTime;
    int field374, painToggle, field37c, snapshotEvent;
    float legsAngles[3], previousOrigin[3], velocity[3], previousTime;
    unsigned animFlags;
    unsigned char valid, interpolate, weaponBone, weaponModel;
    short weaponId, pendingWeapon;
    int field3b8, bounceCount, field3c0, fields3c4[2];
    short effectorIndex, field3ce;
    float bounce;
    int collisionMark, markSize, bounceSound, fields3e0[8];
};
typedef char CheckClientObjectSize[sizeof(CCObject) == 0x400 ? 1 : -1];

extern "C" {
void __fastcall ClientEmitPlayerStatusSprite(CCObject*);
void __fastcall ClientEmitPlayerMuzzleOrWaterEffect(CCObject*);
void __fastcall ClientUpdatePlayerObjectEffects(CCObject*);
void ClientResetObjectAnimationAndEffects(CCObject*);
void ClientResetTorsoAndWaistBoneOverrides(CCObject*);
int ClientGetObjectWeaponId(CCObject*);
int ClientGetObjectPendingWeaponId(CCObject*);
void ClientUpdateWeaponAttachmentState(CCObject*);
void ClientSetWeaponAttachmentFromPending(CCObject*);
void ClientStartWeaponSwitchAnimation(CCObject*);
void ClientStartWeaponDrawAnimation(CCObject*);
void ClientOnWeaponHolsterAnimComplete(CCObject*);
void ClientOnWeaponDrawAnimComplete(CCObject*);
float CalculatePlayerAimAngleDelta(CCObject*);
void ClientUpdateWaistAndTorsoAim(CCObject*);
void ClientAdvanceTorsoAimYawAndClearBones(CCObject*);
void ClientStartStepAroundRightAnimation(CCObject*);
void ClientStartStepAroundLeftAnimation(CCObject*);
void ClientOnStepAroundLegsAnimComplete(CCObject*);
void ClientStartStandingLegAnimation(CCObject*);
void ClientStartStandingLegAnimationIfAllowed(CCObject*);
void ClientStartRunningLegAnimation(CCObject*);
void ClientOnRunningLegsStartComplete(CCObject*);
void ClientCheckStopRunningLegsAnim(CCObject*);
void ClientOnWalkingLegsStartComplete(CCObject*);
void ClientCheckStopWalkingLegsAnim(CCObject*);
void ClientStartWalkBackwardLegAnimation(CCObject*);
void ClientOnWalkBackLegsStartComplete(CCObject*);
void ClientResetWaistBoneOverride(CCObject*);
void ClientResetHipBoneOverrides(CCObject*);
void ClientStartJumpingLegAnimation(CCObject*);
void ClientOnJumpingLegsStartComplete(CCObject*);
void ClientStartSwimmingAnimation(CCObject*);
void ClientStartStandingWeaponAnimation(CCObject*);
void ClientStartRunningWeaponAnimation(CCObject*);
void ClientStartRunningWeaponAnimationReset(CCObject*);
void ClientStartWeaponFireAnimation(CCObject*);
void HandleClientFiringFrameEvent(CCObject*);
void ClientStartWeaponFireAnimationReset(CCObject*);
void ClientSelectWeaponAnimationForMovement(CCObject*, int moving, int force);
void ClientStartRunningWithNegativeHipOffset(CCObject*);
void ClientStartRunningWithPositiveHipOffset(CCObject*);
void ClientSelectLocomotionAnimation(CCObject*);
void ClientUpdateDeathCameraAngles(CCObject*);
void ClientOnDeathAnimComplete(CCObject*);
void ClientStartPlayerDeathAnimation(CCObject*, int deathType);
void ClientStartObjectDeathAnimation(CCObject*, int deathType);
void __fastcall ClientUpdatePlayerModelAnimation(CCObject*);
}

#endif
