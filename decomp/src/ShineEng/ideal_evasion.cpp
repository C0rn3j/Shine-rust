#include "ideal_actor_callbacks.h"
#include "bot_movement.h"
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

// The unit factors below preserve VC6 x87 loads and single-precision argument stores.
void AICallback_GL_Deviation_Think(CIdealObject* obj) {
    CEntity* bot = obj->world->owner;
    obj->nextThink = g_flServer_game_time + 1;
    if (bot->health < 1) {
        obj->nextThink = g_flServer_game_time + 1;
        return;
    }
    float dir[3], forward[3], right[3], point[3], up[3];
    AnglesToForwardRightUpVectors(bot->angles, forward, right, up);
    CIdealCircumstance* list = (CIdealCircumstance*)obj->BuildCircumstanceChain("C_GrenadeState");
    if (list) {
        dir[0] = 0.001f;
        dir[1] = 0;
        dir[2] = 0;
        if (!obj->world->path.stuck) {
            if (obj->world->path.direct) {
                dir[0] = obj->world->mainObjective->point[0] - bot->origin[0];
                dir[1] = obj->world->mainObjective->point[1] - bot->origin[1];
                dir[2] = obj->world->mainObjective->point[2] - bot->origin[2];
            } else {
                switch (obj->world->path.targets[obj->world->path.cursor].type) {
                case 2:
                case 4:
                    dir[0] = obj->world->path.targets[obj->world->path.cursor].position[0] - bot->origin[0];
                    dir[1] = obj->world->path.targets[obj->world->path.cursor].position[1] - bot->origin[1];
                    dir[2] = obj->world->path.targets[obj->world->path.cursor].position[2] - bot->origin[2];
                    break;
                default:
                    CWaypointNode* node = obj->world->path.targets[obj->world->path.cursor].node;
                    // A missing waypoint leaves the initial one-second schedule intact.
                    if (!node) return;
                    int sub = obj->world->path.targets[obj->world->path.cursor].subIndex;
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
                    dir[0] = point[0] - bot->origin[0];
                    dir[1] = point[1] - bot->origin[1];
                    dir[2] = point[2] - bot->origin[2];
                }
            }
        } else
            CopyPosition(dir, bot->velocity);

        if (CollectNearbyGrenadeRefpoints(bot->origin, obj, list) &&
            obj->world->path.creationTime - g_flServer_game_time > 2)
            obj->world->path.stuck = -1;

        float speed = MeasureSpeed(bot->velocity);
        Normalize(dir);
        int action = 0;
        if (bot->flags & BotMovement::Grounded) {
            float blast, closest, delay;
            EvaluateGrenadeDeviationDistances(list, dir, speed, bot->origin, &closest, &blast);
            if (blast > 200 && closest > 64) goto apply;
            {
                float danger = ComputeProjectileDodgeDangerScore(closest, blast);
                float cost;
                if ((int)obj->GetStorageDword(0) < 3) {
                    list = (CIdealCircumstance*)obj->BuildCircumstanceChain("C_GrenadeState");
                    EvaluateGrenadeDeviationDistances(list, dir, 0, bot->origin, &closest, &blast);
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
                list = (CIdealCircumstance*)obj->BuildCircumstanceChain("C_GrenadeState");
                cost = ScoreGrenadeDeviationDirection(bot->origin, dir, list, bot);
                if (cost < danger) {
                    danger = cost;
                    action = 2;
                }
                if (!danger) goto apply;

                dir[0] = dir[1] = 0;
                dir[2] = 1;
                EvaluateGrenadeDeviationDistancesWithGravity(list, dir, (float)(jump * 1.0f), bot->origin,
                                                             &closest, &blast);
                if (blast > 200 && closest > 64) {
                    action = 3;
                    goto apply;
                }
                cost = ComputeProjectileDodgeDangerScore(closest, blast);
                if (cost < danger) {
                    danger = cost;
                    action = 3;
                }

                ScalePoint(dir, right, 300);
                dir[2] += jump;
                cost = ScoreGrenadeDeviationDirection(bot->origin, dir, list, bot);
                if (cost < danger) {
                    danger = cost;
                    action = 10;
                }
                if (!danger) goto apply;
                ScalePoint(dir, right, -300);
                dir[2] += jump;
                cost = ScoreGrenadeDeviationDirection(bot->origin, dir, list, bot);
                if (cost < danger) {
                    danger = cost;
                    action = 9;
                }
                if (!danger) goto apply;
                ScalePoint(dir, forward, 300);
                dir[2] += jump;
                cost = ScoreGrenadeDeviationDirection(bot->origin, dir, list, bot);
                if (cost < danger) {
                    danger = cost;
                    action = 7;
                }
                if (!danger) goto apply;
                ScalePoint(dir, forward, -300);
                dir[2] += jump;
                cost = ScoreGrenadeDeviationDirection(bot->origin, dir, list, bot);
                if (cost < danger) action = 8;
            }

        apply:
            delay = 2;
            if (action == 1)
                obj->SetStorageDword(0, obj->GetStorageDword(0) + 1);
            else
                obj->SetStorageDword(0, 0);

            switch (action) {
            case 0:
                delay = 0.1f;
                break;
            case 1:
                if (bot->flags & BotMovement::Grounded) {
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
                delay = 0.3f;
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 3:
                if (bot->flags & BotMovement::Grounded) {
                    float speed = NormalizeDistance(bot->velocity) - 240;
                    if (speed < 0) speed = 0;
                    ScaleVelocity(bot->velocity, speed);
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                delay = 0.1f;
                break;
            case 7:
                delay = 0.3f;
                ScalePoint(bot->velocity, forward, 300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 8:
                delay = 0.3f;
                ScalePoint(bot->velocity, forward, -300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 9:
                delay = 0.3f;
                ScalePoint(bot->velocity, right, -300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 10:
                delay = 0.3f;
                ScalePoint(bot->velocity, right, 300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            }
            obj->nextThink = g_flServer_game_time + (float)(delay * 1.0);
            return;
        }
    }
    obj->nextThink = g_flServer_game_time + 0.1;
}

float ScoreRocketDeviationDirection(float*, float*, CIdealCircumstance*, CEntity*);
int CollectNearbyRocketRefpoints(void*, CIdealObject*, CIdealCircumstance*);
void EvaluateRocketDeviationDistances(CIdealCircumstance*, float*, float, float*, float*, float*);
void EvaluateRocketDeviationDistancesWithGravity(CIdealCircumstance*, float*, float, float*, float*, float*);
void AICallback_RL_Deviation_Think(CIdealObject* obj) {
    CEntity* bot = obj->world->owner;
    if (bot->health < 1) {
        obj->nextThink = g_flServer_game_time + 1;
        return;
    }
    float blast, closest, delay;
    float dir[3], forward[3], right[3], point[3], up[3];
    AnglesToForwardRightUpVectors(bot->angles, forward, right, up);
    CIdealCircumstance* list = (CIdealCircumstance*)obj->BuildCircumstanceChain("C_RocketState");
    if (list) {
        dir[0] = 0.001f;
        dir[1] = 0;
        dir[2] = 0;
        if (!obj->world->path.stuck) {
            if (obj->world->path.direct) {
                dir[0] = obj->world->mainObjective->point[0] - bot->origin[0];
                dir[1] = obj->world->mainObjective->point[1] - bot->origin[1];
                dir[2] = obj->world->mainObjective->point[2] - bot->origin[2];
            } else {
                // A missing waypoint uses the current position for this rocket check.
                CopyPosition(point, bot->origin);
                switch (obj->world->path.targets[obj->world->path.cursor].type) {
                case 2:
                case 4:
                    dir[0] = obj->world->path.targets[obj->world->path.cursor].position[0] - bot->origin[0];
                    dir[1] = obj->world->path.targets[obj->world->path.cursor].position[1] - bot->origin[1];
                    dir[2] = obj->world->path.targets[obj->world->path.cursor].position[2] - bot->origin[2];
                    break;
                default:
                    CWaypointNode* node = obj->world->path.targets[obj->world->path.cursor].node;
                    if (node) {
                        int sub = obj->world->path.targets[obj->world->path.cursor].subIndex;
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

        if (CollectNearbyRocketRefpoints(bot->origin, obj, list) &&
            obj->world->path.creationTime - g_flServer_game_time > 3)
            obj->world->path.stuck = -1;

        float speed = MeasureSpeed(bot->velocity);
        Normalize(dir);
        int action = 0;
        if (bot->flags & BotMovement::Grounded) {
            EvaluateRocketDeviationDistances(list, dir, speed, bot->origin, &closest, &blast);
            if (blast > 200 && closest > 64) { action = 0; goto apply; }
            {
                float danger = ComputeProjectileDodgeDangerScore(closest, blast);
                float cost;
                if ((int)obj->GetStorageDword(0) < 3) {
                    list = (CIdealCircumstance*)obj->BuildCircumstanceChain("C_RocketState");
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
                list = (CIdealCircumstance*)obj->BuildCircumstanceChain("C_RocketState");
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
                if (blast > 200 && closest > 64) {
                    action = 3;
                    goto apply;
                }
                {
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
            if (action == 1)
                obj->SetStorageDword(0, obj->GetStorageDword(0) + 1);
            else
                obj->SetStorageDword(0, 0);

            switch (action) {
            case 0:
                delay = 0.1f;
                break;
            case 1:
                if (bot->flags & BotMovement::Grounded) {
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
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 3:
                if (bot->flags & BotMovement::Grounded) {
                    float speed = NormalizeDistance(bot->velocity) - 240;
                    if (speed < 0) speed = 0;
                    ScaleVelocity(bot->velocity, speed);
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                delay = 0.1f;
                break;
            case 7:
                delay = 0.2f;
                ScalePoint(bot->velocity, forward, 300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 8:
                delay = 0.2f;
                ScalePoint(bot->velocity, forward, -300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 9:
                delay = 0.2f;
                ScalePoint(bot->velocity, right, -300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            case 10:
                delay = 0.2f;
                ScalePoint(bot->velocity, right, 300);
                obj->world->actionButtons |= BotMovement::JumpButton;
                break;
            }
            obj->nextThink = g_flServer_game_time + (float)(delay * 1.0);
            return;
        }
    }
    obj->nextThink = g_flServer_game_time + 0.1;
}

void AICallback_RL_Deviation_EventEntry(CIdealObject* obj, void* data) {
    SHINE_GUARD("AIF_OBJ_RLAUNCHER_Deviation_EventEntry") {
        IdealEventRecord* event = (IdealEventRecord*)data;
        if (!event) return;
        CEntity* bot = obj->world->owner;
        switch (event->type) {
        case 3: {
            if (event->subtype != 1) return;
            CIdealObject* next = obj->BuildCircumstanceChain("C_RocketState");
            CIdealObject* previous = 0;
            while (next) {
                CIdealCircumstance* state = (CIdealCircumstance*)next;
                next = state->chain;
                PROTECT(state)
                state->UpdateIdealObjectCachedScore();
                float radius = state->lastValue == 0 ? 192.0f : 64.0f;
                if (WithinRadius(event->center, state->points[3], radius))
                    state->UnlinkAndDestroy();
                if (state->deleted) {
                    if (previous) previous->chain = next;
                } else previous = state;
                UNPROTECT(state)
            }
            break;
        }
        case 22: {
            if (event->subtype != 5) return;
            CEntity* shooter = event->target;
            if (shooter) {
                CEntity* shot = FindNextEntityByClassIdInRadius(0, event->center, 240, 11);
                if (shot) {
                    while (shot && shot->owner != shooter) shot = shot->chain;
                    if (!shot) return;
                    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_RocketState", shot);
                    if (!state) return;
                    CopyPosition(state->points[0], event->center);
                    state->WriteFloat(0, event->createdAt);
                    if (state->lastValue == 0) {
                        // The original leaves dir unset if the enemy record or its key is missing.
                        float dir[3], aim[3];
                        CIdealCircumstance* enemy = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", shooter);
                        if (enemy && enemy->key) {
                            if (enemy->lastValue != 0) {
                                AnglesToForwardRightUpVectors(shooter->playerState->viewAngles, dir, 0, 0);
                            } else {
                                CEntity* target = (CEntity*)enemy->ReadDword(8);
                                if (target) {
                                    CopyPosition(aim, bot->origin);
                                    if (target != bot) {
                                        CIdealCircumstance* other = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", target);
                                        if (other) CopyPosition(aim, other->points[0]);
                                    }
                                    dir[0] = aim[0] - shooter->origin[0];
                                    dir[1] = aim[1] - shooter->origin[1];
                                    dir[2] = aim[2] - shooter->origin[2];
                                } else {
                                    dir[0] = enemy->points[0][0] - enemy->points[2][0];
                                    dir[1] = enemy->points[0][1] - enemy->points[2][1];
                                    dir[2] = enemy->points[0][2] - enemy->points[2][2];
                                }
                            }
                        }
                        NormalizeProjectileDirection(dir);
                        state->points[1][0] = dir[0] * 1200;
                        state->points[1][1] = dir[1] * 1200;
                        state->points[1][2] = dir[2] * 1200;
                    }
                }
            }
            if (obj->nextThink > g_flServer_game_time + 0.05)
                obj->ScheduleNextThink(g_flServer_game_time + 0.05);
            return;
        }
        case 34:
            if (event->subtype != 0) return;
            if (event->target) {
                CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_RocketState", event->target);
                if (!state) return;
                state->WriteFloat(4, g_flServer_game_time);
                CopyPosition(state->points[0], event->center);
                if (state->ReadFloat(0) != g_flServer_game_time && state->lastValue == 0)
                    state->ReadFloat(4);
            }
            if (obj->nextThink > g_flServer_game_time + 0.05)
                obj->ScheduleNextThink(g_flServer_game_time + 0.05);
            break;
        }
    } SHINE_UNGUARD
}

#undef PROTECT
#undef UNPROTECT

} // extern "C"
