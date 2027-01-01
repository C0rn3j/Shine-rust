#include "ideal_actor_callbacks.h"
#include "bot_movement.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "guard.h"
#include "server_trace.h"
extern "C" {
extern CEntity** g_ppServer_entities;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
__declspec(dllimport) int __cdecl rand();
double __cdecl fabs(double);
#pragma intrinsic(fabs)

static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    float first = half * scale;
    return scale * (1.5f - first * scale);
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

#define EE_UNGUARD(line) \
    catch (char* message) { throw message; } \
    catch (...) { \
        g_pEngineHost->ReportContext("%s at line %i", functionName, line); \
        throw; \
    }

static inline bool WithinHorizontalRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    if (y*y + x*x > radius*radius) return false;
    return true;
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

extern NetworkCvar g_cvar_sv_gravity;
static inline void ScalePoint(float* point, float* dir, float distance) {
    point[0] = distance * dir[0];
    point[1] = dir[1] * distance;
    point[2] = dir[2] * distance;
}

extern int g_nAiOtherDeviationThinkLine;

static inline void NormalizeProjectileDirection(float* dir) {
    float sq = dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0];
    float scale = InverseLength(sq);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

static inline void ScaleDir(float* dst, float* dir, float distance) {
    dst[0] = distance * dir[0];
    dst[1] = distance * dir[1];
    dst[2] = distance * dir[2];
}

static inline void NormalizeHorizontal(float* dir) {
    float norm = InverseLength(dir[1]*dir[1] + dir[0]*dir[0]);
    if (norm != 0) {
        dir[0] *= norm;
        dir[1] *= norm;
        dir[2] = 0;
    }
}
static inline void NormalizeInline(float* dir) {
    float square = dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0];
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    float first = half * scale;
    float norm = scale * (1.5f - first * scale);
    if (norm != 0) {
        dir[0] *= norm;
        dir[1] *= norm;
        dir[2] *= norm;
    }
}

} // extern "C"

extern "C" NetworkCvar g_cvar_ai_trace_stats;
void RecordStringAndValueOccurrence(char*, int);
extern "C" float EvaluateBotDeviationStepCost(float* origin, float* step, CEntity* pass) {
    float below[3], half[3], maxs[3], mins[3], end[3], start[3];
    float gravity = g_cvar_sv_gravity.numericValue;
    CopyPosition(start, origin);
    start[2] += 18;
    mins[0] = -16;
    mins[1] = -16;
    mins[2] = 0;
    maxs[0] = 16;
    maxs[1] = 16;
    maxs[2] = 64;
    half[0] = step[0] * 0.5f + start[0];
    half[1] = step[1] * 0.5f + start[1];
    half[2] = step[2] * 0.5f + start[2] - gravity * 0.125;
    end[0] = start[0] + step[0];
    end[1] = start[1] + step[1];
    end[2] = start[2] + step[2];
    end[2] -= gravity * 0.5;
    CopyPosition(below, end);
    below[2] -= 300;
    char* file = "F:\\prejects\\shine2\\ShineDll\\engine\\server\\game\\gameobjects\\bots\\botaiprocedures\\DeviationFromRocketsOProcs.cpp";
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 1564);
    ServerTraceResult trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        start, mins, maxs, end, pass, 0x103, 0);
    if (trace.startSolid || trace.fraction < 0.75) return 1000000;
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 1570);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        half, mins, maxs, below, pass, 0x103, 0);
    if (trace.startSolid || trace.fraction == 1) return 1000000;
    float cost = 0;
    CReferenceMap& graph = g_sServerCollisionWorld.waypointGraph;
    graph.ScanNearbyNavigationTargets(origin, step, g_ppServer_entities[0]);
    if (graph.sampleCount > 0) {
        int visible = 0;
        for (int i = 0; i < graph.sampleCount; ++i) {
            CBotTrajectorySample* sample = &graph.trajectory[i];
            if (origin[2] - 160 > sample->position[2]) {
                if (!visible) cost += 6;
                break;
            }
            if (sample->candidateCount <= 0) continue;
            if (sample->candidates[0]->triggerCount && sample->candidates[0]->triggers[0]->className &&
                !_stricmp(sample->candidates[0]->triggers[0]->className, "trigger_hurt")) {
                cost += 1;
                continue;
            }
            if (graph.CheckWaypointLineOfSightToPoint(sample->candidates[0]->origin, 0, 0)) {
                if (sample->candidates[0]->hasWater) cost += 4;
                ++visible;
            }
        }
    }
    return cost;
}

extern "C" {

void AICallback_OTHER_Deviation_Think(CIdealObject* obj) {
    SHINE_GUARD("AIF_OBJ_OTHER_Deviation_Think") {
        CEntity* bot = obj->world->owner;
        if (bot->health < 1) {
            obj->nextThink = g_flServer_game_time + 0.5;
            return;
        }
        float dir[3], forward[3], right[3], up[3], step[3], point[3];
        AnglesToForwardRightUpVectors(bot->angles, forward, right, up);
        g_nAiOtherDeviationThinkLine = 0x654;
        if (!obj->world->path.stuck) {
            CIdealObjective* goal = obj->world->mainObjective;
            if (goal && goal->moveTo == MOVE_TO_TARGITEM && goal->item) {
                goal->ValidateItem();
                CEntity* item = (CEntity*)obj->world->mainObjective->item;
                if (item && WithinRadius(bot->origin, item->origin, 256)) {
                    obj->nextThink = g_flServer_game_time + 0.2;
                    return;
                }
            }
            g_nAiOtherDeviationThinkLine = 0x65f;
            if (obj->world->path.direct) {
                if (obj->world->mainObjective) {
                    g_nAiOtherDeviationThinkLine = 0x663;
                    dir[0] = obj->world->mainObjective->point[0] - bot->origin[0];
                    dir[1] = obj->world->mainObjective->point[1] - bot->origin[1];
                    dir[2] = obj->world->mainObjective->point[2] - bot->origin[2];
                } else
                    dir[0] = dir[1] = dir[2] = 0;
            } else {
                g_nAiOtherDeviationThinkLine = 0x669;
                CopyPosition(point, bot->origin);
                g_nAiOtherDeviationThinkLine = 0x66b;
                switch (obj->world->path.targets[obj->world->path.cursor].type) {
                case 2:
                case 4: {
                    g_nAiOtherDeviationThinkLine = 0x67a;
                    dir[0] = obj->world->path.targets[obj->world->path.cursor].position[0] - bot->origin[0];
                    dir[1] = obj->world->path.targets[obj->world->path.cursor].position[1] - bot->origin[1];
                    dir[2] = obj->world->path.targets[obj->world->path.cursor].position[2] - bot->origin[2];
                    break;
                }
                default: {
                    g_nAiOtherDeviationThinkLine = 0x670;
                    CWaypointNode* node = obj->world->path.targets[obj->world->path.cursor].node;
                    if (node) {
                        g_nAiOtherDeviationThinkLine = 0x673;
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
                    g_nAiOtherDeviationThinkLine = 0x676;
                    dir[0] = point[0] - bot->origin[0];
                    dir[1] = point[1] - bot->origin[1];
                    dir[2] = point[2] - bot->origin[2];
                    break;
                }
                }
            }
        } else
            CopyPosition(dir, bot->velocity);
        NormalizeProjectileDirection(dir);
        int action = 0;
        g_nAiOtherDeviationThinkLine = 0x685;
        CIdealCircumstance* enemies = (CIdealCircumstance*)obj->GetCircumstance("C_Nearst_Enemy", 0);
        g_nAiOtherDeviationThinkLine = 0x687;
        float danger = 0;
        int skill = obj->world->GetIndexedClampedDigitFromAIString(2);
        g_nAiOtherDeviationThinkLine = 0x688;
        float last = (int)obj->GetStorageDword(2) * 0.1;
        g_nAiOtherDeviationThinkLine = 0x689;
        int side = obj->GetStorageDword(3);
        if ((rand() & 32767) * (1.0f / 32767) < 0.1) {
            side = !side;
            g_nAiOtherDeviationThinkLine = 0x690;
            obj->SetStorageDword(3, side);
        }
        if (enemies && enemies->lastValue > 0) {
            g_nAiOtherDeviationThinkLine = 0x696;
            float visible = obj->GetIndexedFloat(0);
            g_nAiOtherDeviationThinkLine = 0x697;
            float nearby = obj->GetIndexedFloat(1);
            g_nAiOtherDeviationThinkLine = 0x698;
            float distance = obj->GetIndexedFloat(2);
            g_nAiOtherDeviationThinkLine = 0x699;
            float targeted = obj->GetIndexedFloat(3);
            g_nAiOtherDeviationThinkLine = 0x69a;
            float critical = obj->GetIndexedFloat(5);
            g_nAiOtherDeviationThinkLine = 0x69b;
            float armed = obj->GetIndexedFloat(4);
            for (int i = 0; i < enemies->lastValue; ++i) {
                g_nAiOtherDeviationThinkLine = 0x69e;
                CEntity* enemy = (CEntity*)enemies->ReadDword(i);
                if (!enemy) continue;
                g_nAiOtherDeviationThinkLine = 0x6a1;
                CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
                if (!state || !state->key || (int)state->lastValue != 1) continue;
                float value = visible;
                g_nAiOtherDeviationThinkLine = 0x6ab;
                int weapon = (short)state->GetStorageWord1(1);
                g_nAiOtherDeviationThinkLine = 0x6ac;
                if ((CEntity*)state->ReadDword(8) == bot) {
                    value += targeted;
                    if (WithinRadius(bot->origin, enemy->origin, distance)) value += nearby;
                    if (weapon == critical) value += armed;
                }
                if (weapon != 5 && weapon != 3) value *= 1.5;
                danger += value;
            }
        }
        float gravity = g_cvar_sv_gravity.numericValue * 0.00125f;
        if (gravity < 1) gravity *= gravity;
        if (danger <= 1.0 - skill * 0.095) {
            obj->nextThink = g_flServer_game_time + 0.2;
            return;
        }
        g_nAiOtherDeviationThinkLine = 0x6c6;
        float chance = (danger * 7 + (g_flServer_game_time - last) * 15) * gravity;
        float base = obj->GetIndexedFloat(6);
        float random = (rand() & 32767) * (1.0f / 32767);
        if (random * chance < base - skill * 0.95) {
            obj->nextThink = g_flServer_game_time + 0.2;
            return;
        }
        if (bot->flags & BotMovement::Grounded) {
            float jump = 1;
            if (!(obj->world->allowedButtons & BotMovement::JumpButton)) jump = 0;
            float weights[11];
            float total = 0;
            int i;
            for (i = 0; i <= 10; ++i)
                weights[i] = 0;
            weights[0] = obj->GetIndexedFloat(7);
            weights[1] = obj->GetIndexedFloat(8);
            weights[3] = obj->GetIndexedFloat(9) * jump;
            weights[2] = obj->GetIndexedFloat(10) * jump;
            if (!obj->world->path.stuck && !obj->world->path.direct) {
                if (obj->world->path.cursor > 0 &&
                    WithinHorizontalRadius(obj->world->path.targets[obj->world->path.cursor - 1].node->origin,
                                           bot->origin, 256))
                    weights[4] = obj->GetIndexedFloat(11) * jump;
                if (obj->world->path.cursor < obj->world->path.count - 2 &&
                    WithinHorizontalRadius(obj->world->path.targets[obj->world->path.cursor + 1].node->origin,
                                           bot->origin, 256))
                    weights[5] = obj->GetIndexedFloat(12) * jump * gravity;
                if (obj->world->path.cursor > 1 &&
                    WithinHorizontalRadius(obj->world->path.targets[obj->world->path.cursor - 2].node->origin,
                                           bot->origin, 256))
                    weights[6] = obj->GetIndexedFloat(13) * jump * gravity;
            }
            weights[7] = obj->GetIndexedFloat(14) * jump * gravity;
            weights[8] = obj->GetIndexedFloat(15) * jump * gravity;
            weights[9] = obj->GetIndexedFloat(16) * jump * gravity;
            weights[10] = obj->GetIndexedFloat(17) * jump * gravity;
            if (side) {
                weights[9] *= 2;
                weights[10] *= 0.5;
            } else {
                weights[9] *= 0.5;
                weights[10] *= 2;
            }
            g_nAiOtherDeviationThinkLine = 0x6fd;
            int previous = obj->GetStorageDword(1);
            g_nAiOtherDeviationThinkLine = 0x6fe;
            if (previous > 0 && previous <= 10) weights[previous] *= 0.15;
            if ((int)obj->GetStorageDword(0) > 0) weights[1] *= 0.5;
            if (bot->flags & BotMovement::PartialGround || (bot->currentWaypoint && bot->currentWaypoint->coverOrDuel)) {
                g_nAiOtherDeviationThinkLine = 0x704;
                float factor = obj->GetIndexedFloat(18);
                if (factor < 0.01) factor = 0.01f;
                weights[0] = 1 / factor * weights[0] * 8;
                weights[2] = factor * weights[2] * 0.5;
                weights[4] = factor * weights[4] * 0.25;
                weights[5] = factor * weights[5] * 0.25;
                weights[6] = factor * weights[6] * 0.25;
                weights[7] = factor * weights[7] * 0.2;
                weights[8] = factor * weights[8] * 0.2;
                weights[9] = factor * weights[9] * 0.2;
                weights[10] = factor * weights[10] * 0.2;
            }
            for (i = 0; i <= 10; ++i) {
                float weight = weights[i];
                weights[i] = total + weights[i];
                total += weight;
            }
            float pick = (float)(g_aFastRandTable256[g_byFastRandIndex++] * 1.0f) * total;
            for (i = 0; i <= 10; ++i) {
                action = i;
                if (pick < weights[i]) break;
            }
            float delay = 2;
            obj->SetStorageDword(1, action);
            if (action == 1)
                obj->SetStorageDword(0, obj->GetStorageDword(0) + 1);
            else
                obj->SetStorageDword(0, 0);
            obj->SetStorageDword(2, (int)(g_flServer_game_time * 10));
            g_nAiOtherDeviationThinkLine = 0x731;
            jump = bot->GetEntityJumpSpeed();
            float cost;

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
                    flat[0] *= speed;
                    flat[1] = (float)(flat[1] * 1.0f) * speed;
                    bot->velocity[0] = flat[0];
                    bot->velocity[1] = flat[1];
                }
                delay = 0.1f;
                break;
            case 2: {
                g_nAiOtherDeviationThinkLine = 0x75a;
                ScaleDir(step, dir, gravity * 300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScaleDir(bot->velocity, dir, gravity * 300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            case 3:
                if (bot->flags & BotMovement::Grounded) {
                    float speed = NormalizeDistance(bot->velocity) - 270;
                    if (speed < 0) speed = 0;
                    ScaleVelocity(bot->velocity, speed);
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                delay = 0.1f;
                break;
            case 4: {
                if (obj->world->path.stuck || obj->world->path.direct || !(obj->world->path.cursor > 0)) break;
                CWaypointNode* node = obj->world->path.targets[obj->world->path.cursor - 1].node;
                dir[0] = node->origin[0] - bot->origin[0];
                dir[1] = node->origin[1] - bot->origin[1];
                dir[2] = 0;
                NormalizeProjectileDirection(dir);
                g_nAiOtherDeviationThinkLine = 0x77b;
                ScaleDir(step, dir, gravity * 300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScaleDir(bot->velocity, dir, gravity * 300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            case 5: {
                if (obj->world->path.stuck || obj->world->path.direct ||
                    !(obj->world->path.cursor < obj->world->path.count - 2))
                    break;
                CWaypointNode* node = obj->world->path.targets[obj->world->path.cursor + 1].node;
                dir[0] = node->origin[0] - bot->origin[0];
                dir[1] = node->origin[1] - bot->origin[1];
                dir[2] = 0;
                NormalizeProjectileDirection(dir);
                g_nAiOtherDeviationThinkLine = 0x791;
                ScaleDir(step, dir, gravity * 300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScaleDir(bot->velocity, dir, gravity * 300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            case 6: {
                if (obj->world->path.stuck || obj->world->path.direct || !(obj->world->path.cursor > 1)) break;
                CWaypointNode* node = obj->world->path.targets[obj->world->path.cursor - 2].node;
                dir[0] = node->origin[0] - bot->origin[0];
                dir[1] = node->origin[1] - bot->origin[1];
                dir[2] = 0;
                NormalizeProjectileDirection(dir);
                g_nAiOtherDeviationThinkLine = 0x7a7;
                ScaleDir(step, dir, gravity * 300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScaleDir(bot->velocity, dir, gravity * 300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            case 7: {
                CopyPosition(step, forward); ScaleVelocity(step, gravity * 300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScalePoint(bot->velocity, forward, gravity * 300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            case 8: {
                g_nAiOtherDeviationThinkLine = 0x7bf;
                CopyPosition(step, forward); ScaleVelocity(step, gravity * -300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScalePoint(bot->velocity, forward, gravity * -300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            case 9: {
                CopyPosition(step, right); ScaleVelocity(step, gravity * -300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScalePoint(bot->velocity, right, gravity * -300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            case 10: {
                g_nAiOtherDeviationThinkLine = 0x7d5;
                CopyPosition(step, right); ScaleVelocity(step, gravity * 300);
                step[2] += jump;
                cost = EvaluateBotDeviationStepCost(bot->origin, step, bot);
                if (cost == 0) {
                    ScalePoint(bot->velocity, right, gravity * 300);
                    delay = 0.3f;
                    obj->world->actionButtons |= BotMovement::JumpButton;
                }
                break;
            }
            }
            obj->nextThink = (float)(delay * 1.0f) + g_flServer_game_time;
        } else
            obj->nextThink = g_flServer_game_time + 0.1;
    } EE_UNGUARD(g_nAiOtherDeviationThinkLine)
}

#undef EE_UNGUARD

} // extern "C"
