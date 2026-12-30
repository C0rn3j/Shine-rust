#ifndef SHINE_CLIENT_ANIMATION_H
#define SHINE_CLIENT_ANIMATION_H

#include "entity_client.h"

// Same four vectors as FrameMediaObject::transform at +0x160.
struct ClientObjectTransform {
    float origin[3], axis[3][3];
};

// Snapshot object, including the client-side pose and attachment state.
struct CCObject {
    void EffectEntityAssignEffectorFromMedia(int, int, int);
    void QueueClientFrameMediaObject(int);
    void ClientEmitEntitySpriteEffect(int);
    int ClientProjectObjectShadowMark(float*);

    int objectId;
    float origin2[6];
    int storedEffector;
    unsigned renderFlags;
    unsigned char fields24[0x70 - 0x24];
    float angleBase[3];
    unsigned char fields7c[0x94 - 0x7c];
    unsigned char modelIndex, model2, modelEffect, boneEffect, spawnCount, weapon;
    unsigned char fields9a[0xac - 0x9a];
    unsigned powerups;
    unsigned char fieldsb0[0x160 - 0xb0];
    ClientObjectTransform transform;
    float angles[3];
    CSmdModelAnimState anim;
    CSmdBoneRotationOverride boneOverrides[8];
    unsigned char fields350[0x384 - 0x350];
    float legsAngles[3], previousOrigin[3], velocity[3], previousTime;
    unsigned animFlags;
    unsigned char valid, interpolate, weaponBone, weaponModel;
    short weaponId, pendingWeapon;
    unsigned char fields3b8[0x400 - 0x3b8];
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
}

#endif
