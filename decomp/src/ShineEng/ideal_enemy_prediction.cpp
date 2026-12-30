#include "bot_path.h"
#include "ideal_actor_callbacks.h"
#include "ideal_xdata.h"
#include "entity_client.h"
#include "guard.h"
#include "server_services.h"
#include "server_trace.h"

extern CReferenceMap g_sBotWaypointGraph;
extern float g_vectorOrigin[3];
void RecordStringAndValueOccurrence(char*, int);

extern "C" {
extern NetworkCvar g_cvar_ai_trace_stats, g_cvar_w_missile_speed, g_cvar_ai_write_bot_log;
CEntity* SortItemEntitiesByDistance(float*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
double __cdecl fabs(double);
#pragma intrinsic(fabs)

static inline void CopyPosition(float* dst, float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

static inline bool ValidateAttachment(CIdealObject* obj) {
    if (obj->key) {
        CEntity* current = g_ppServer_entities[obj->entityIndex];
        if (current && current->uniqueId == obj->attachedId && !current->removedOrInvalid)
            return true;
        obj->key = 0;
    }
    return false;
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

static inline float ApproxLength(float* vector) {
    float square = vector[2]*vector[2] + vector[1]*vector[1] + vector[0]*vector[0];
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

#define EE_UNGUARD(line) \
    catch (char* message) { throw message; } \
    catch (...) { \
        g_pEngineHost->ReportContext("%s at line %i", functionName, line); \
        throw; \
    }

extern int g_enemyStateLine;
// 0x100a4ba0
void AICallback_C_EnemyState(CIdealCircumstance* obj) {
    SHINE_GUARD("AIF_CIR_EnemyState") {
        if (obj->type != 5) return;
        g_enemyStateLine = 26;
        ValidateAttachment(obj);
        CEntity* target = (CEntity*)obj->key;
        if (!target || !target->playerState) {
            obj->lastValue = 0;
            obj->deleted = 1;
            return;
        }
        int previous = (int)obj->lastValue;
        g_enemyStateLine = 41;
        if (obj->world->owner->BotTraceVisibilityToObject((CEntity*)obj->key) &&
            ((CEntity*)obj->key)->health >= 1) {
            float health = obj->ReadFloat(6);
            if (health < 2) health = 2;
            obj->WriteFloat(6, health);
            obj->WriteFloat(12, g_flServer_game_time);
            obj->WriteFloat(11, g_flServer_game_time);
            obj->lastValue = 1;
            target = (CEntity*)obj->key;
            obj->points[0][0] = target->origin[0];
            obj->points[0][1] = target->origin[1];
            obj->points[0][2] = target->origin[2];
            obj->points[1][0] = target->velocity[0];
            obj->points[1][1] = target->velocity[1];
            obj->points[1][2] = target->velocity[2];
            obj->SetStorageWord1(14, previous);
            if (((CEntity*)obj->key)->playerState) {
                g_enemyStateLine = 60;
                int weapon = ((CEntity*)obj->key)->playerState->stats[2];
                if (weapon >= 0 && weapon < 10) {
                    int weapons = (short)obj->GetStorageWord0(1);
                    switch (weapon) {
                    case 1:
                        obj->SetStorageWord1(1, 1);
                        weapons |= 2;
                        break;
                    case 2:
                        obj->SetStorageWord1(1, 4);
                        weapons |= 4;
                        break;
                    case 3:
                        obj->SetStorageWord1(1, 8);
                        weapons |= 8;
                        break;
                    case 4:
                        obj->SetStorageWord1(1, 16);
                        weapons |= 16;
                        break;
                    case 5:
                        obj->SetStorageWord1(1, 32);
                        weapons |= 32;
                        break;
                    case 6:
                        obj->SetStorageWord1(1, 64);
                        weapons |= 64;
                        break;
                    case 8:
                        obj->SetStorageWord1(1, 256);
                        weapons |= 256;
                        break;
                    case 7:
                        obj->SetStorageWord1(1, 256);
                        weapons |= 128;
                        break;
                    default:
                        obj->SetStorageWord1(1, 1);
                        break;
                    }
                    obj->SetStorageWord0(1, weapons);
                }
            }
        } else {
            obj->lastValue = 0;
            obj->SetStorageWord1(14, previous);
        }
        float last = obj->ReadFloat(20);
        if (last + 4.5 < g_flServer_game_time) {
            obj->ReadFloat(21);
            obj->points[5][0] = obj->points[4][0];
            obj->points[5][1] = obj->points[4][1];
            obj->points[5][2] = obj->points[4][2];
            obj->points[4][0] = obj->points[3][0];
            obj->points[4][1] = obj->points[3][1];
            obj->points[4][2] = obj->points[3][2];
            obj->points[3][0] = obj->points[0][0];
            obj->points[3][1] = obj->points[0][1];
            obj->points[3][2] = obj->points[0][2];
            obj->WriteFloat(21, last);
            obj->WriteFloat(20, g_flServer_game_time);
            float origin[3];
            CopyPosition(origin, obj->points[0]);
            origin[2] += 30;
            CWaypointNode* node;
            unsigned char env;
            int visible = (int)obj->lastValue;
            target = (CEntity*)obj->key;
            if (visible == 1) {
                node = target->currentWaypoint;
                env = target->waypointEnvironment;
            } else {
                node = (CWaypointNode*)obj->ReadDword(15);
                env = (unsigned char)obj->GetStorageWord0(14);
            }
            node = g_sBotWaypointGraph.SearchIdealWaypointGraph(
                origin, node, node ? node->groundObject : g_ppServer_entities[0], &env, 0);
            obj->WriteDword(15, (unsigned)node);
            obj->SetStorageWord0(14, env);
            unsigned old = obj->ReadDword(22);
            obj->ReadDword(23);
            obj->WriteDword(23, old);
            obj->WriteDword(22, (unsigned)node);
        }
    } EE_UNGUARD(g_enemyStateLine)
}

#undef EE_UNGUARD

void AICallback_C_NearstItems(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    CEntity* owner = obj->world->owner;
    obj->lastValue = 0;
    float pos[3];
    CopyPosition(pos, owner->origin);
    CEntity* list = SortItemEntitiesByDistance(pos);
    if (!list) return;
    CEntity* next = list;
    int count = 0;
    while (next) {
        CEntity* item = next;
        next = item->chain;
        if (item->removedOrInvalid) continue;
        if (g_serverServices.GameRulesGetCurrentType() == 6 && owner->teamNumber &&
            owner->teamNumber != item->teamNumber) continue;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", item);
        if (!state || state->deleted) continue;
        ValidateAttachment(state);
        CEntity* attached = (CEntity*)state->key;
        if (!attached || (attached->entityType != 55 && attached->entityType != 56)) continue;
        if (state->ReadFloat(1) - g_flServer_game_time > 20) continue;
        if ((signed char)state->GetStorageByte(4, 3) > 2) {
            float last = state->ReadFloat(3);
            float chance = 0.4f;
            if (g_flServer_game_time - 20 < last)
                chance += (g_flServer_game_time - last) * 0.02;
            float random = g_aFastRandTable256[g_byFastRandIndex++];
            if (random < chance) continue;
        }
        if (state->pointCount && WithinRadius(state->points[state->lastPoint], pos, 64)) continue;
        obj->WriteDword(count, (unsigned)item);
        ++count;
        if (count >= 24) break;
    }
    obj->lastValue = count;
}

void AICallback_C_RocketState(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    CEntity* owner = obj->world->owner;
    ValidateAttachment(obj);
    CEntity* rocket = (CEntity*)obj->key;
    if (!rocket) { obj->deleted = 1; return; }
    if (rocket->entityType != 11) { obj->deleted = 1; return; }
    obj->lastValue = 0;
    float end[3], step[3];
    ServerTraceResult trace;
    float distance;
    char* file = "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\BotAIProcedures\\CircumstanceProcs.cpp";
    if (obj->world->owner->BotTraceVisibilityToObject(rocket)) {
        obj->lastValue = 1;
        obj->WriteFloat(1, g_flServer_game_time);
        obj->WriteFloat(4, g_flServer_game_time);
        obj->points[1][0] = rocket->velocity[0];
        obj->points[1][1] = rocket->velocity[1];
        obj->points[1][2] = rocket->velocity[2];
        obj->points[3][0] = rocket->origin[0];
        obj->points[3][1] = rocket->origin[1];
        obj->points[3][2] = rocket->origin[2];
        float* start = rocket->origin;
        end[0] = rocket->velocity[0] * 10 + start[0];
        end[1] = rocket->velocity[1] * 10 + start[1];
        end[2] = rocket->velocity[2] * 10 + start[2];
        if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 562);
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
            start, g_vectorOrigin, g_vectorOrigin, end, owner, 0x103, 0);
        if (trace.startSolid) {
            obj->points[2][0] = rocket->origin[0];
            obj->points[2][1] = rocket->origin[1];
            obj->points[2][2] = rocket->origin[2];
        } else if (trace.fraction < 1) {
            obj->points[2][0] = trace.endPosition[0];
            obj->points[2][1] = trace.endPosition[1];
            obj->points[2][2] = trace.endPosition[2];
        } else {
            obj->points[2][0] = end[0];
            obj->points[2][1] = end[1];
            obj->points[2][2] = end[2];
        }
        float delta[3];
        delta[0] = obj->points[2][0] - obj->points[3][0];
        delta[1] = obj->points[2][1] - obj->points[3][1];
        delta[2] = obj->points[2][2] - obj->points[3][2];
        distance = ApproxLength(delta);
    } else {
        float elapsed = g_flServer_game_time - obj->lastTime;
        step[0] = obj->points[1][0];
        step[1] = obj->points[1][1];
        step[2] = obj->points[1][2];
        end[0] = obj->points[3][0];
        end[1] = obj->points[3][1];
        end[2] = obj->points[3][2];
        end[0] += step[0] * elapsed;
        end[1] += step[1] * elapsed;
        end[2] += step[2] * elapsed;
        obj->points[3][0] = end[0];
        obj->points[3][1] = end[1];
        obj->points[3][2] = end[2];
        float* start = obj->points[3];
        end[0] = obj->points[1][0] * 30 + start[0];
        end[1] = obj->points[1][1] * 30 + start[1];
        end[2] = obj->points[1][2] * 30 + start[2];
        if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 594);
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
            start, g_vectorOrigin, g_vectorOrigin, end, owner, 0x103, 0);
        if (trace.startSolid) {
            obj->points[2][0] = obj->points[3][0];
            obj->points[2][1] = obj->points[3][1];
            obj->points[2][2] = obj->points[3][2];
        } else if (trace.fraction < 1) {
            obj->points[2][0] = trace.endPosition[0];
            obj->points[2][1] = trace.endPosition[1];
            obj->points[2][2] = trace.endPosition[2];
        } else {
            obj->points[2][0] = end[0];
            obj->points[2][1] = end[1];
            obj->points[2][2] = end[2];
        }
        float delta[3];
        delta[0] = obj->points[2][0] - obj->points[3][0];
        delta[1] = obj->points[2][1] - obj->points[3][1];
        delta[2] = obj->points[2][2] - obj->points[3][2];
        distance = ApproxLength(delta);
    }
    obj->WriteFloat(3, g_flServer_game_time + distance / g_cvar_w_missile_speed.numericValue);
}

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

// VC6 materializes each radius argument separately in this test.
static inline bool WithinPredictionRadius(float* a, float* b, volatile float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

void AICallback_C_EnemyPredict_Think(CIdealCircumstance* obj) {
    if (!ValidateAttachment(obj)) { obj->deleted = 1; return; }
    CEntity* target = (CEntity*)obj->key;
    if (target->entityType != 41 && !target->client) { obj->deleted = 1; return; }
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", target);
    if (!state || !obj->key) return;
    obj->nextThink = g_flServer_game_time + 0.1;
    CIdealXData_EnemyPredict* data = (CIdealXData_EnemyPredict*)obj->extended;
    if (!data) return;
    struct {
        float radius;
        float first[3];
    } range;
    float origin[3], second[3], delta[3], predicted[3];
    float time = state->ReadFloat(11);
    CopyPosition(origin, state->points[0]);
    data->values[0] = time;
    data->Dispatch(0);
    float distance = 100;
    CopyPosition(predicted, data->vectors[0]);
    CopyPosition(range.first, data->startPoint);
    CopyPosition(second, data->startPoint);

    if (data->pointCount > 0) {
        // The vector before points[0] occupies the last three time slots.
        delta[0] = data->points[0][0] - data->times[29];
        delta[1] = data->points[0][1] - data->times[30];
        delta[2] = data->points[0][2] - data->times[31];
        CopyPosition(second, data->points[0]);
        CopyPosition(range.first, data->times + 29);
        distance = (double)ApproxLength(delta);
    }
    range.radius = distance * 1.25;
    if (!WithinPredictionRadius(range.first, origin, range.radius) ||
        !WithinPredictionRadius(second, origin, range.radius) ||
        !WithinPredictionRadius(predicted, origin, distance * 0.75))
        obj->lastTime -= obj->minPause * 2;
    PROTECT(obj)
    obj->UpdateIdealObjectCachedScore();
    if (obj->deleted) {
        UNPROTECT(obj)
        return;
    }
    UNPROTECT(obj)
}

#undef PROTECT
#undef UNPROTECT

} // extern "C"
