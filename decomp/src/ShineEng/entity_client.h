#ifndef SHINE_ENGINE_ENTITY_CLIENT_H
#define SHINE_ENGINE_ENTITY_CLIENT_H

#include "factories/server_objects.h"

// Save-field base 2. Players are allocated on the first field that needs
// their state. The saved ps->numObj is the client entity index at +0x20.
struct CPlayerState {
    int frags;
    float protectorRegenTime, painDebounceTime, commandTime;
    int movementType, bobCycle;
    unsigned movementFlags;
    float movementTime;
    int clientEntityIndex;
    char netName[128];
    float origin[3], savedOrigin[3], velocity[3], gravity, speed;
    int deltaAngles[3];
    float grapplePoint[3];
    int groundObject;
    unsigned char onLadder, autoHealActive, deathType;
    int moveDirection, renderFlags, eventSequence, events[2], eventParams[2];
    int externalEvent, externalEventParam, field114;
    unsigned char modelGroupEffects[8], modelIndex, modelIndex2, effectCount, boneEffectCount;
    float viewAngles[3];
    int viewHeight, damageEvent, damageYaw, damagePitch, damageCount;
    int damageArmor, damageBlood, damageKnockback;
    float damageFrom[3];
    int damageFromWorld, weapon;
    short stats[16], persistent[16];
    float powerups[16];
    short ammo[16];
    int field204;
    CUserCmd command;
    float quakeKick;
    short muzzleEvent;
    int organState;
    float weaponStateTime;
    int pendingWeapon, weaponModelIndex;
    void* viewModel;
    unsigned viewModelActionFlags;
    float viewModelPosition[3];
    CSmdActionSlot viewModelActions[4];
    CSmdBoneRotationOverride viewModelBoneOverrides[8];
    int weaponState, oldWeaponState, field3ec;
    unsigned weaponButtons, oldWeaponButtons, latchedWeaponButtons;
    int field3fc, field400, field404;
    float kickOrigin[3], kickAngles[3];
    int field420, field424, autoSwitch;
    float legsAngles[3], groundFlagExpireTime, respawnTime;
    int field440;
    float inactivityTime;
    int inactivityWarning;
    float airFinishedTime;
    int intermissionReady, field454;
    char modelName[64];
    int smoothMoveCursor;
    float smoothMoveSpeedWeights[24], smoothMoveDirections[24][3], smoothMoveTimes[24];
};
typedef char CheckPlayerState[sizeof(CPlayerState) == 0x67c ? 1 : -1];

struct ShineConsoleVariable {
    char *name, *defaultValue;
    unsigned flags;
    float numericValue;
    int integerValue;
    char* stringValue;
    void *registryNext, *registryPrev, *modifiedNext, *modifiedPrev;
};
typedef char CheckShineConsoleVariable[sizeof(ShineConsoleVariable) == 40 ? 1 : -1];

#endif
