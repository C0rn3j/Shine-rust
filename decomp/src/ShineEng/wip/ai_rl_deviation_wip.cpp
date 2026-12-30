#include "ideal_actor_callbacks.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "guard.h"

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
double __cdecl fabs(double);
#pragma intrinsic(fabs)

static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

static inline void Normalize(float* dir) {
    float scale = InverseLength(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

static inline bool WithinRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

static inline void CopyPosition(float* dst, float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

static inline void ScaleVelocity(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

static inline float NormalizeDistance(float* dir) {
    float square = dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0];
    unsigned bits = *(unsigned*)&square;
    float length;
    if (!bits) goto zero;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    length = *(float*)&bits;
    if (length == 0) {
    zero:
        return 0;
    }
    float scale = 1 / length;
    dir[0] *= scale;
    dir[1] *= scale;
    dir[2] *= scale;
    return length;
}

extern NetworkCvar g_cvar_ai_write_bot_log;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);

// The overflow path in these traversals reverses sprintf's destination
// and format arguments, then deliberately faults before reporting the error.
#define PROTECT(obj) \
    if (++(obj)->calls > 30) { \
        char text[256]; \
        sprintf("CIdealObject %s(%i) CallCounter overflow", text, (obj)->name, (obj)->type); \
        ShineEngineHost* host = g_pEngineHost; \
        *(int*)0 = 100; \
        host->ErrorFormatted("CIdealObject CallCounter overflow!"); \
    }

#define UNPROTECT(obj) \
    if ((obj)->calls) --(obj)->calls; \
    if (!(obj)->calls && (obj)->deleted) { \
        if (g_cvar_ai_write_bot_log.integerValue) \
            (obj)->DebugMessage("mfUnProtect used at: %s\n", (obj)->name); \
        (obj)->UnlinkAndDestroy(); \
    }

// VC6 reuses the squared length for the lookup result.
static inline float MeasureSpeed(float* vector) {
    float square = vector[2]*vector[2] + vector[1]*vector[1] + vector[0]*vector[0];
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

CEntity* FindNextEntityByClassIdInRadius(CEntity*, float*, float, int);

static inline void ScalePoint(float* point, float* dir, float distance) {
    point[0] = distance * dir[0];
    point[1] = dir[1] * distance;
    point[2] = dir[2] * distance;
}

float ComputeProjectileDodgeDangerScore(float, float);
float ScoreGrenadeDeviationDirection(float*, float*, CIdealCircumstance*, CEntity*);
int CollectNearbyGrenadeRefpoints(void*, CIdealObject*, CIdealCircumstance*);

// The intermediate product changes the x87 instruction order in the event path.
static inline float ProjectileInverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    float first = half * scale;
    return scale * (1.5f - first * scale);
}

static inline void NormalizeProjectileDirection(float* dir) {
    float scale = ProjectileInverseLength(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

void EvaluateGrenadeDeviationDistances(CIdealCircumstance*, float*, float, float*, float*, float*);
void EvaluateGrenadeDeviationDistancesWithGravity(CIdealCircumstance*, float*, float, float*, float*, float*);


float ScoreRocketDeviationDirection(float*, float*, CIdealCircumstance*, CEntity*);
int CollectNearbyRocketRefpoints(void*, CIdealObject*, CIdealCircumstance*);
void EvaluateRocketDeviationDistances(CIdealCircumstance*, float*, float, float*, float*, float*);
void EvaluateRocketDeviationDistancesWithGravity(CIdealCircumstance*, float*, float, float*, float*, float*);
void AICallback_RL_Deviation_Think(CIdealObject* obj) {
    // Keep the initial object separate from the reload before the vertical probe.
    CIdealObject* self = static_cast<CIdealObject* volatile&>(obj);
    CEntity* bot = self->world->owner;
    if (bot->health < 1) {
        self->nextThink = g_flServer_game_time + 1;
        return;
    }
    float blast, closest, delay;
    float dir[3], forward[3], right[3], point[3], up[3];
    AnglesToForwardRightUpVectors(bot->angles, forward, right, up);
    CIdealCircumstance* list = (CIdealCircumstance*)self->BuildCircumstanceChain("C_RocketState");
    if (list) {
        dir[0] = 0.001f;
        dir[1] = 0;
        dir[2] = 0;
        if (!self->world->path.stuck) {
            if (self->world->path.direct) {
                dir[0] = self->world->mainObjective->point[0] - bot->origin[0];
                dir[1] = self->world->mainObjective->point[1] - bot->origin[1];
                dir[2] = self->world->mainObjective->point[2] - bot->origin[2];
            } else {
                // A missing waypoint uses the current position for this rocket check.
                CopyPosition(point, bot->origin);
                switch (self->world->path.targets[self->world->path.cursor].type) {
                case 2:
                case 4:
                    dir[0] = self->world->path.targets[self->world->path.cursor].position[0] - bot->origin[0];
                    dir[1] = self->world->path.targets[self->world->path.cursor].position[1] - bot->origin[1];
                    dir[2] = self->world->path.targets[self->world->path.cursor].position[2] - bot->origin[2];
                    break;
                default:
                    CWaypointNode* node = self->world->path.targets[self->world->path.cursor].node;
                    if (node) {
                        int sub = self->world->path.targets[self->world->path.cursor].subIndex;
                        if (node->groundObject) {
                            point[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[sub][0];
                            point[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[sub][1];
                            point[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[sub][2];
                        } else {
                            point[0] = node->envPoints[sub][0];
                            point[1] = node->envPoints[sub][1];
                            point[2] = node->envPoints[sub][2];
                        }
                        point[2] -= 30;
                    }
                    dir[0] = point[0] - bot->origin[0];
                    dir[1] = point[1] - bot->origin[1];
                    dir[2] = point[2] - bot->origin[2];
                }
            }
        } else
            CopyPosition(dir, bot->velocity);

        if (CollectNearbyRocketRefpoints(bot->origin, self, list) &&
            self->world->path.creationTime - g_flServer_game_time > 3)
            self->world->path.stuck = -1;

        float speed = MeasureSpeed(bot->velocity);
        Normalize(dir);
        int action = 0;
        if (bot->flags & 0x200) {
            EvaluateRocketDeviationDistances(list, dir, speed, bot->origin, &closest, &blast);
            if (blast > 200 && closest > 64) goto apply;
            {
                float danger = ComputeProjectileDodgeDangerScore(closest, blast);
                float cost;
                if ((int)self->GetStorageDword(0) < 3) {
                    list = (CIdealCircumstance*)self->BuildCircumstanceChain("C_RocketState");
                    EvaluateRocketDeviationDistances(list, dir, 0, bot->origin, &closest, &blast);
                    if (blast > 200 && closest > 64) {
                        action = 1;
                        goto apply;
                    }
                    cost = ComputeProjectileDodgeDangerScore(closest, blast);
                    if (cost < danger) {
                        danger = cost;
                        action = 1;
                    }
                }

                danger *= 1.1;
                float jump = bot->GetEntityJumpSpeed();
                Normalize(dir);
                ScaleVelocity(dir, speed);
                dir[2] += jump;
                float length = MeasureSpeed(dir);
                list = (CIdealCircumstance*)self->BuildCircumstanceChain("C_RocketState");
                EvaluateRocketDeviationDistancesWithGravity(list, dir, (float)(length * 1.0f), bot->origin,
                                                            &closest, &blast);
                if (blast > 200 && closest > 64) {
                    action = 2;
                    goto apply;
                }
                cost = ComputeProjectileDodgeDangerScore(closest, blast);
                if (cost < danger) {
                    danger = cost;
                    action = 2;
                }

                dir[0] = dir[1] = 0;
                dir[2] = 1;
                list = (CIdealCircumstance*)obj->BuildCircumstanceChain("C_RocketState");
                EvaluateRocketDeviationDistancesWithGravity(list, dir, (float)(jump * 1.0f), bot->origin,
                                                            &closest, &blast);
                if (blast > 200 && closest > 64)
                    action = 3;
                else {
                    cost = ComputeProjectileDodgeDangerScore(closest, blast);
                    if (cost < danger) {
                        danger = cost;
                        action = 3;
                    }

                    ScalePoint(dir, right, 300);
                    dir[2] += jump;
                    cost = ScoreRocketDeviationDirection(bot->origin, dir, list, bot);
                    if (cost < danger) {
                        danger = cost;
                        action = 10;
                    }
                    if (!danger) goto apply;
                    ScalePoint(dir, right, -300);
                    dir[2] += jump;
                    cost = ScoreRocketDeviationDirection(bot->origin, dir, list, bot);
                    if (cost < danger) {
                        danger = cost;
                        action = 9;
                    }
                    if (!danger) goto apply;
                    ScalePoint(dir, forward, 300);
                    dir[2] += jump;
                    cost = ScoreRocketDeviationDirection(bot->origin, dir, list, bot);
                    if (cost < danger) {
                        danger = cost;
                        action = 7;
                    }
                    if (!danger) goto apply;
                    ScalePoint(dir, forward, -300);
                    dir[2] += jump;
                    cost = ScoreRocketDeviationDirection(bot->origin, dir, list, bot);
                    if (cost < danger) action = 8;
                }
            }

        apply:
            delay = 2;
            CIdealObject* current;
            if (action == 1) {
                unsigned count = obj->GetStorageDword(0);
                current = obj;
                current->SetStorageDword(0, count + 1);
            } else {
                obj->SetStorageDword(0, 0);
                // VC6 reloads the argument after resetting the brake counter.
                current = static_cast<CIdealObject* volatile&>(obj);
            }

            switch (action) {
            case 0:
                delay = 0.1f;
                break;
            case 1:
                if (bot->flags & 0x200) {
                    float speed = NormalizeDistance(bot->velocity) - 240;
                    if (speed < 0) speed = 0;
                    ScaleVelocity(bot->velocity, speed);
                } else {
                    float flat[3];
                    flat[0] = bot->velocity[0];
                    flat[1] = bot->velocity[1];
                    flat[2] = 0;
                    float speed = NormalizeDistance(flat) - 100;
                    if (speed < 0) speed = 0;
                    flat[0] = speed * flat[0];
                    flat[1] = (float)(flat[1] * 1.0f) * speed;
                    bot->velocity[0] = flat[0];
                    bot->velocity[1] = flat[1];
                }
                delay = 0.1f;
                break;
            case 2:
                delay = 0.2f;
                current->world->actionButtons |= 0x800;
                break;
            case 3:
                if (bot->flags & 0x200) {
                    float speed = NormalizeDistance(bot->velocity) - 240;
                    if (speed < 0) speed = 0;
                    ScaleVelocity(bot->velocity, speed);
                    current->world->actionButtons |= 0x800;
                }
                delay = 0.1f;
                break;
            case 7:
                delay = 0.2f;
                ScalePoint(bot->velocity, forward, 300);
                current->world->actionButtons |= 0x800;
                break;
            case 8:
                delay = 0.2f;
                ScalePoint(bot->velocity, forward, -300);
                current->world->actionButtons |= 0x800;
                break;
            case 9:
                delay = 0.2f;
                ScalePoint(bot->velocity, right, -300);
                current->world->actionButtons |= 0x800;
                break;
            case 10:
                delay = 0.2f;
                ScalePoint(bot->velocity, right, 300);
                current->world->actionButtons |= 0x800;
                break;
            }
            current->nextThink = g_flServer_game_time + (float)(delay * 1.0);
            return;
        }
    }
    self->nextThink = g_flServer_game_time + 0.1;
}


}
