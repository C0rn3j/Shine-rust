#include "bot_path.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "ideal_actor_callbacks.h"
#include "entity_client.h"
#include "guard.h"

extern CWaypointNode* g_idealWaypoints[];
extern int g_idealWaypointCount;

extern "C" {
extern NetworkCvar g_cvar_sv_GameType, g_cvar_Developer;
extern int g_eeMainLine;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
#pragma intrinsic(fabs)

void MarkBotCombatObjectivesInactive(CIdealObject*);
void MarkBotWomanObjectivesInactive(CIdealObject*);
int CheckBotPlayerWomanModelAndMarkObjectives(CIdealObject*);
void GrantPlayerFullWeaponsAndAmmo(CEntity*);

void AICallback_EE_Main_Think(CIdealObject* obj) {
    SHINE_GUARD("AIF_OBJ_EE_Main_Think") {
        if (!_stricmp(g_cvar_sv_GameType.stringValue, "sex") &&
            fabs(g_cvar_Developer.numericValue - 3.141592653589793) < 0.0001) {
            MarkBotCombatObjectivesInactive(obj);
            int model = CheckBotPlayerWomanModelAndMarkObjectives(obj);
            char* name = "EE_OB_MAN_Control";
            if (model == 1) name = "EE_OB_WOMAN_Control";
            obj->SetStorageDword(0, model);
            CIdealWorld* world = obj->world;
            GrantPlayerFullWeaponsAndAmmo(world->owner);
            if (!obj->LookupIdealObjectInBucket(name, 0, 3, true)) {
                CIdealObjective* goal = obj->world->AIFindOrCreateObjective(name, 1, 0, obj);
                if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
            }
            float delay = obj->GetIndexedFloat(0);
            obj->nextThink = g_flServer_game_time + delay;
        } else {
            MarkBotWomanObjectivesInactive(obj);
            if (!obj->LookupIdealObjectInBucket("OB_Fighting_Control", 0, 3, true)) {
                CIdealObjective* goal = obj->world->AIFindOrCreateObjective("OB_Fighting_Control", 1, 0, 0);
                if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
            }
            float delay = obj->GetIndexedFloat(0);
            obj->nextThink = g_flServer_game_time + delay;
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_eeMainLine);
        throw;
    }
}

static inline float FastRoot(float square) {
    // The table lookup replaces the input in the same stack slot.
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline float ApproxLength(float* vector) {
    float square = vector[2]*vector[2] + vector[1]*vector[1] + vector[0]*vector[0];
    return FastRoot(square);
}

static inline float PointDistance(float* a, float* b) {
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    float square = z*z + y*y + x*x;
    return FastRoot(square);
}

static inline float DeltaLength(float* a, float* b, float dz) {
    float x = a[0] - b[0], y = a[1] - b[1], z = dz;
    float delta[3];
    delta[0] = x; delta[1] = y; delta[2] = z;
    return ApproxLength(delta);
}

void AICallback_EE_WOMAN_Go_GetTargetsFild(CIdealObjective* obj) {
    CEntity* bot = obj->world->owner;
    if (bot->currentWaypoint && bot->currentWaypoint == obj->waypoint) return;
    CWaypointNode* best = 0;
    float bestScore = -1000000;
    for (int i = 0; i < g_idealWaypointCount; ++i) {
        CWaypointNode* node = g_idealWaypoints[i];
        if (!node->neighborCount || node->triggerCount || node->poiType == BotMovement::Ladder) continue;
        for (int j = 0; j < node->neighborCount; ++j)
            if (node->neighbors[j]->triggerCount) goto skip;
        {
            float score = node->envPointCount * 4;
            if (!node->coverOrDuel) score += 800;
            float dz = node->origin[2] - bot->origin[2];
            float height = dz * 0.5;
            if (height > 400) height = 400;
            else if (height < -400) height = -400;
            score += height;
            float distance = DeltaLength(node->origin, bot->origin, dz) * 0.2;
            if (distance > 500) distance = 500;
            score += distance;
            if (obj->waypoint) {
                distance = PointDistance(node->origin, ((CWaypointNode*)obj->waypoint)->origin) * 0.2;
                if (distance > 500) distance = 500;
                score += distance;
            }
            if (score > bestScore) {
                best = node;
                bestScore = score;
            }
        }
    skip:;
    }
    if (best) {
        obj->point[0] = best->origin[0];
        obj->point[1] = best->origin[1];
        obj->point[2] = best->origin[2];
        obj->waypoint = best;
        obj->moveTo = MOVE_TO_RPOINT;
    }
}
}
