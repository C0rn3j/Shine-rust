#ifndef SHINE_ENGINE_ENTITY_DELTA_H
#define SHINE_ENGINE_ENTITY_DELTA_H

struct NetTrajectory {
    int type;
    float time, duration, base[3], delta[3], gravity;
};

// Also embedded in CEntity, starting at number.
struct EntityDeltaState {
    int number;
    float origin2[3], angles2[3];
    int clefIndex, renderFx, color, solid;
    float time, time2;
    int type, flags;
    NetTrajectory position, rotation;
    unsigned char groupEffects[8], model, model2, effects, boneEffects;
    unsigned char spawnCount, weapon, weaponSwitch, loopSound, lightStyle;
    int event, eventParm, groundObject, powerupBits;
};
typedef char EntityDeltaSize[(sizeof(EntityDeltaState) == 176) ? 1 : -1];

#endif
