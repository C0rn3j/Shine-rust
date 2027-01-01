#include "ideal_classes.h"
#include "bot_movement.h"
#include "entity_client.h"
#include "guard.h"
#include "server_trace.h"
#include "server_services.h"

extern "C" {
extern NetworkCvar g_cvar_ai_trace_stats, g_cvar_ai_fasttrace;
extern CEntity** g_ppServer_entities;
extern float g_flServer_game_time;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
double __cdecl sqrt(double);
}
#pragma intrinsic(fabs, sqrt)
extern int g_nWaypoint_search_gen;
extern CReferenceMap g_sBotWaypointGraph;
void RecordStringAndValueOccurrence(char*, int);

#define CopyPoint(out, p) \
    { (out)[0] = (p)[0]; (out)[1] = (p)[1]; (out)[2] = (p)[2]; }

#define TRACE_SITE(line) \
    if (g_cvar_ai_trace_stats.GetInteger()) \
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\Bot_AI_Objects\\Ideal_AI_World.cpp", line)

static inline float NormalizeTo(float* delta, float* dir) {
    float len = (float)sqrt(delta[2] * delta[2] + delta[1] * delta[1] + delta[0] * delta[0]);
    if (len == 0) {
        dir[0] = dir[1] = dir[2] = 0;
        return 0;
    }
    float inverse = 1.0 / len;
    dir[0] = delta[0] * inverse;
    dir[1] = delta[1] * inverse;
    dir[2] = delta[2] * inverse;
    return len;
}

bool CIdealWorld::UpdateBotIdealNavigationAndCombat(CIdealObjective* objective) {
    SHINE_GUARD("CIdeal_AI_World::mfBuildTrace") {
        using namespace BotMovement;
        if (owner->health <= 0) {
            path.stuck = -1;
            return false;
        }
        searchExpansions = 0;
        if (!objective) {
            path.stuck = -1;
            return false;
        }
        CWaypointNode* targets[4];
        float positions[4][3];
        int i;
        for (i = 0; i < 4; ++i) targets[i] = 0;
        int count = 0;
        bool haveTarget = false;
        ++objective->buildCounter;
        ++objective->inaccessibleCounter;
        switch (objective->moveTo) {
        case MOVE_TO_NONE:
            path.stuck = -1;
            return false;
        case MOVE_TO_TARG_POI:
            CopyPoint(positions[0], objective->point);
            targets[0] = g_sBotWaypointGraph.FindNearestWaypointInGrid(positions[0]);
            if (targets[0]) haveTarget = true;
            count = 1;
            break;
        case MOVE_TO_RPOINT:
            if (!objective->waypoint) break;
            targets[0] = (CWaypointNode*)objective->waypoint;
            haveTarget = true;
            CopyPoint(positions[0], targets[0]->origin);
            count = 1;
            break;
        case MOVE_TO_CARRYING:
            CopyPoint(positions[0], ((CEntity*)objective->carrying)->origin);
            targets[0] = g_sBotWaypointGraph.FindNearestWaypointInGrid(positions[0]);
            if (targets[0]) haveTarget = true;
            count = 1;
            break;
        case MOVE_TO_ENEMY:
            objective->ValidateEnemy();
            if (!objective->enemy) {
                path.stuck = -1;
                return false;
            }
            CopyPoint(positions[0], ((CEntity*)objective->enemy)->origin);
            targets[0] = g_sBotWaypointGraph.FindNearestWaypointInGrid(positions[0]);
            if (targets[0]) haveTarget = true;
            count = 1;
            break;
        case MOVE_TO_DEFENDED:
            CopyPoint(positions[0], ((CEntity*)objective->defended)->origin);
            targets[0] = g_sBotWaypointGraph.FindNearestWaypointInGrid(positions[0]);
            if (targets[0]) haveTarget = true;
            count = 1;
            break;
        case MOVE_TO_TARGITEM:
            objective->ValidateItem();
            if (!objective->item) break;
            {
                CEntity* item = (CEntity*)objective->item;
                positions[0][0] = item->maxs[0] + item->mins[0];
                positions[0][1] = item->maxs[1] + item->mins[1];
                positions[0][2] = item->maxs[2] + item->mins[2];
                positions[0][0] = positions[0][0] * 0.5f + item->origin[0];
                positions[0][1] = positions[0][1] * 0.5f + item->origin[1];
                positions[0][2] = positions[0][2] * 0.5f + item->origin[2] + 30;
                CopyPoint(objective->point, positions[0]);
                g_nWaypoint_search_gen += 3;
                // The original discards the result of this comparison.
                _stricmp(item->className, "team_CTF_blueflag");
                targets[0] = g_sBotWaypointGraph.SearchIdealWaypointGraph(
                    positions[0], item->currentWaypoint, item->groundEntity, &item->waypointEnvironment, 0);
                if (targets[0]) haveTarget = true;
                count = 1;
            }
            break;
        }
        // The DLL copies slot zero even if a missing waypoint or item left it unset.
        CopyPoint(path.directTarget, positions[0]);
        if (!owner) return false;
        bool haveStart = false;
        char ladder = 0;
        if (owner->flags & OnLadder) ladder = 1;
        float point[3];
        if (!owner->currentWaypoint) {
            point[0] = owner->origin[0];
            point[1] = owner->origin[1];
            point[2] = owner->origin[2] + 30;
            if (motionFlags & Airborne) {
                g_nWaypoint_search_gen += 3;
                owner->currentWaypoint = g_sBotWaypointGraph.FindBestWaypointAlongDirection(
                    point, owner->velocity, g_ppServer_entities[0], 0, 0);
            } else {
                g_nWaypoint_search_gen += 3;
                owner->currentWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
                    point, owner->currentWaypoint, owner->groundEntity, &owner->waypointEnvironment, ladder);
            }
            if (owner->currentWaypoint) haveStart = true;
        } else if (!CheckBotStandingOnValidWaypoint()) {
            point[0] = owner->origin[0];
            point[1] = owner->origin[1];
            point[2] = owner->origin[2] + 30;
            if (motionFlags & Airborne) {
                g_nWaypoint_search_gen += 3;
                owner->currentWaypoint->searchGeneration = g_nWaypoint_search_gen;
                owner->currentWaypoint = g_sBotWaypointGraph.FindBestWaypointAlongDirection(
                    point, owner->velocity, g_ppServer_entities[0], g_nWaypoint_search_gen, g_nWaypoint_search_gen);
            } else {
                g_nWaypoint_search_gen += 3;
                owner->currentWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
                    point, owner->currentWaypoint, owner->groundEntity, &owner->waypointEnvironment, ladder);
            }
            if (owner->currentWaypoint) haveStart = true;
        } else haveStart = true;
        if (haveStart & haveTarget) {
            ++g_nWaypoint_search_gen;
            owner->currentWaypoint->searchHops = 0;
            owner->currentWaypoint->searchGeneration = g_nWaypoint_search_gen;
            owner->currentWaypoint->predecessor = 0;
        }
        float mins[3] = {-16, -16, 0}, maxs[3] = {16, 16, 60};
        path.wait = 0;
        if (motionFlags & Airborne) {
            CNavPathState fallback;
            StampMarkedWaypointGeneration();
            if (FindBotPathToTargetList(objective, targets, count, &fallback) && fallback.count > 0 &&
                (!path.count || path.stuck || path.count > fallback.count)) {
                path = fallback;
                path.creationTime = g_flServer_game_time;
                path.creationFrame = debugSubindex;
                path.stuck = 0;
                return true;
            }
            path.stuck = -1;
            return false;
        }

        // Try a direct route first, sampling the floor along the segment.
        unsigned mask = 0x2010103;
        ServerTraceResult tr;
        for (i = 0; i < count; ++i) {
            float start[3], end[3];
            CopyPoint(start, owner->origin);
            start[2] += 18;
            CopyPoint(end, positions[i]);
            end[2] += 18;
            TRACE_SITE(0x559);
            tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, end, owner, mask, 0);
            if (tr.fraction != 1.0) continue;
            float delta[3], dir[3];
            delta[0] = positions[i][0] - owner->origin[0];
            delta[1] = positions[i][1] - owner->origin[1];
            delta[2] = positions[i][2] - owner->origin[2];
            float distance = NormalizeTo(delta, dir);
            if (distance > fabs(delta[2] * 1.4) && distance > 32) {
                int steps = (int)(distance * (1.0f / 32) + 1);
                float from[3], step[3];
                CopyPoint(from, owner->origin);
                from[2] += 32;
                float height = from[2];
                float scale = distance / steps;
                step[0] = scale * dir[0];
                step[1] = scale * dir[1];
                step[2] = scale * dir[2];
                int j;
                for (j = 0; j <= steps; ++j) {
                    float above[3], floor[3];
                    double factor = j;
                    above[0] = factor * step[0];
                    above[1] = factor * step[1];
                    above[2] = factor * step[2];
                    above[0] += from[0];
                    above[1] += from[1];
                    above[2] += from[2];
                    CopyPoint(floor, above);
                    floor[2] -= distance + 32;
                    TRACE_SITE(0x573);
                    tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                        above, mins, maxs, floor, owner, mask, 0);
                    if (tr.fraction == 1.0) break;
                    CopyPoint(floor, tr.endPosition);
                    if (floor[2] - height > 32) break;
                    float rise = positions[i][2] - floor[2];
                    if (rise > 0) {
                        float diff[3];
                        diff[0] = positions[i][0] - floor[0];
                        diff[1] = positions[i][1] - floor[1];
                        diff[2] = positions[i][2] - floor[2];
                        float square = diff[2] * diff[2] + diff[1] * diff[1] + diff[0] * diff[0];
                        // Preserve the single-precision reload before the x87 slope comparison.
                        float vertical = *(volatile float*)&rise;
                        if (square < vertical * vertical * 1.4) break;
                    }
                    TRACE_SITE(0x585);
                    tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                        from, mins, maxs, floor, owner, mask, 0);
                    if (tr.fraction != 1.0) break;
                }
                // A break at the last sample still counts as a direct path.
                if (j > steps - 1) {
                    path.direct = 1;
                    path.stuck = 0;
                    CopyPoint(positions[0], objective->point);
                    DebugDrawBotNavigationMarkers();
                    objective->inaccessibleCounter = 0;
                    path.creationTime = g_flServer_game_time;
                    path.creationFrame = debugSubindex;
                    return true;
                }
            }
        }
        if (!(haveTarget & haveStart)) {
            path.stuck = -1;
            return false;
        }
        StampMarkedWaypointGeneration();
        ++g_nWaypoint_search_gen;
        owner->currentWaypoint->searchGeneration = g_nWaypoint_search_gen;
        owner->currentWaypoint->searchHops = 0;
        owner->currentWaypoint->predecessor = 0;
        owner->currentWaypoint->searchDepth = 0;
        path.count = 0;
        if (!g_cvar_ai_fasttrace.GetInteger())
            SearchWaypointPathRecursive(owner->currentWaypoint, targets, count, 0, 0, &path, 0);
        else
            FindReachableWaypointsForTargetList(owner->currentWaypoint, targets, count, 0, 0, &path, 0);
        if (path.count > 0) path.stuck = 0;
        path.cursor = 0;

        // Compare alternatives by descriptor count. The volatile target reads
        // preserve VC6's load order relative to the owner's current waypoint.
        bool dropped = false;
        CNavPathState alternative;
        if (!path.count || path.stuck ||
            (path.count > 15 &&
             owner->currentWaypoint->origin[2] > ((volatile CWaypointNode*)targets[0])->origin[2] + 100) ||
            owner->currentWaypoint->groundObject) {
            if (FindBotLedgeDropPath(objective, targets, count, &alternative) && alternative.count > 0 &&
                (!path.count || path.count > alternative.count)) {
                path = alternative;
                dropped = true;
                path.stuck = 0;
            }
        }
        bool escape = false;
        if (!dropped || !path.count || path.stuck ||
            (path.count > 8 &&
             owner->currentWaypoint->origin[2] < ((volatile CWaypointNode*)targets[0])->origin[2] - 32) ||
            owner->currentWaypoint->groundObject) {
            if ((owner->flags & Grounded) && FindBotEscapePath(objective, targets, count, &alternative) &&
                alternative.count > 0 && (!path.count || path.stuck || path.count > alternative.count + 5)) {
                path = alternative;
                path.stuck = 0;
                escape = true;
            }
        }
        if (!path.count && FindBotJumpPathToTarget(objective, targets[0], &alternative) &&
            alternative.count > 0 && (!path.count || path.stuck || path.count > alternative.count)) {
            path = alternative;
            path.stuck = 0;
            escape = false;
        }
        int skill = GetIndexedClampedDigitFromAIString(4);
        if ((!path.count || path.count > 15 - skill) &&
            FindBotRocketJumpPathToTarget(objective, targets, count, &alternative) &&
            alternative.count > 0 && (!path.count || path.stuck || path.count > alternative.count + 3)) {
            path = alternative;
            path.stuck = 0;
            controlFlags |= RocketJump;
            escape = false;
        }
        if ((!path.count || path.count > 15) && FindBotRocketJumpShortcut(objective, targets[0], &alternative) &&
            alternative.count > 0 && (!path.count || path.stuck || path.count > alternative.count + 3)) {
            path = alternative;
            path.stuck = 0;
            escape = false;
        }
        path.wait = 0;
        if (path.count) {
            PrepareBotPathTransitions();
            if (escape) actionButtons |= JumpButton;
            else actionButtons &= ~JumpButton;
            path.stuck = 0;
            path.direct = 0;
            DebugDrawBotNavigationMarkers();
            objective->inaccessibleCounter = 0;
            path.creationTime = g_flServer_game_time;
            path.creationFrame = debugSubindex;
            return true;
        }
        path.stuck = -1;
        return false;
    } SHINE_UNGUARD
}
