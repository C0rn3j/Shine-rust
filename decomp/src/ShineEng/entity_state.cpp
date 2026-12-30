#include "factories/entity.h"

// Prefix used by the tactical damage flags. The rest of the player state
// is accessed by other subsystems.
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
};

struct ShineConsoleVariable {
    char *name, *defaultValue;
    unsigned flags;
    float numericValue;
    int integerValue;
    char* stringValue;
    void *registryNext, *registryPrev, *modifiedNext, *modifiedPrev;
};
typedef char CheckShineConsoleVariable[sizeof(ShineConsoleVariable) == 40 ? 1 : -1];
extern "C" {
extern ShineConsoleVariable g_cvar_tct_critical_piersing;
extern ShineConsoleVariable g_cvar_tct_min_leg_damage;
extern ShineConsoleVariable g_cvar_tct_max_leg_damage;
extern ShineConsoleVariable g_cvar_tct_min_jump_speed;
extern ShineConsoleVariable g_cvar_pl_jump_speed;
__declspec(dllimport) int __cdecl rand();
}

unsigned CEntity::GetEntityOrganStateFlags() {
    unsigned result = 0;
    if (playerState && playerState->autoHealActive)
        result = 0x4000;
    float critical = g_cvar_tct_critical_piersing.numericValue;
    int shift = 0;
    for (int i = 0; i <= 3; ++i) {
        int state = 0;
        if (hitDamage[i] > 0) {
            if (hitDamage[i] >= 15)
                state = hitDamage[i] >= 50 ? 2 : 1;
        }
        if (hitBleed[i] > critical)
            state |= 4;
        result |= state << shift;
        shift += 3;
    }
    return result;
}

float CEntity::GetEntityJumpSpeed() {
    float damage = hitDamage[2];
    float minDamage = g_cvar_tct_min_leg_damage.numericValue;
    float speed = (float)g_cvar_pl_jump_speed.integerValue;
    if (damage > minDamage) {
        float maxDamage = g_cvar_tct_max_leg_damage.numericValue;
        if (damage > maxDamage)
            return g_cvar_tct_min_jump_speed.numericValue;
        float minSpeed = g_cvar_tct_min_jump_speed.numericValue;
        speed = minSpeed + (speed - minSpeed) * (maxDamage - damage) / (maxDamage - minDamage);
    }
    return speed;
}

int g_spinAxes[6][3] = {
    {0, 1, 2}, {0, 2, 1}, {1, 0, 2}, {1, 2, 0}, {2, 0, 1}, {2, 1, 0}
};
struct SpinRange { float width, minimum; };
SpinRange g_spinRanges[3] = {{0.6f, 0.4f}, {0.45f, 0.15f}, {0.3f, 0}};

void CEntity::ServerObjectRandomizeAngularVelocity(float scale) {
    int order = rand() * 6 / 32767;
    if (order > 5)
        order = 5;
    for (int i = 0; i < 3; ++i) {
        angularVelocity[i] = rand() * g_spinRanges[g_spinAxes[order][i]].width / 32767;
        angularVelocity[i] = (angularVelocity[i] + g_spinRanges[g_spinAxes[order][i]].minimum) * scale;
        if (rand() & 1)
            angularVelocity[i] = -angularVelocity[i];
    }
}

struct EngineInlineModel {
    void* vtable;
    char name[256];
    int index, needsLoad, loaded, type, firstNode;
    float mins[3], maxs[3], radius;
    int sourceWord28, sourceWord2c;
};
typedef char CheckInlineModel[sizeof(EngineInlineModel) == 0x13c ? 1 : -1];

// Only the model lookup at slot 20 is used here.
struct EngineModelProvider {
    typedef EngineInlineModel* (EngineModelProvider::*Lookup)(int, int);
    struct Methods {
        void (*otherMethods[20])();
        Lookup lookup;
    } *methods;
};
extern "C" EngineModelProvider* g_pIRender3D;

void CEntity::ServerObjectCopyModelBounds(int index) {
    if (index) {
        EngineInlineModel* m = (g_pIRender3D->*g_pIRender3D->methods->lookup)(index, 0);
        if (m) {
            maxs[0] = m->maxs[0];
            maxs[1] = m->maxs[1];
            maxs[2] = m->maxs[2];
            mins[0] = m->mins[0];
            mins[1] = m->mins[1];
            mins[2] = m->mins[2];
        }
    }
}
