#include "ideal_classes.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "entity_client.h"
#include "server_trace.h"
#include "waypoint_targets.h"

extern "C" NetworkCvar g_cvar_ai_trace_stats;
extern "C" double __cdecl fabs(double);
void RecordStringAndValueOccurrence(char*, int);

static inline void CountNavigationTrace(int line) {
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\Bot_AI_Objects\\Ideal_AI_World.cpp", line);
}

static inline void EnvironmentZ(CWaypointNode* node, int i, float* p) {
    if (node->groundObject)
        p[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[i][2];
    else p[2] = node->envPoints[i][2];
}

static inline float DistanceXY2(float* a, float* b) {
    float y = a[1] - b[1], x = a[0] - b[0];
    return x * x + y * y;
}

static inline bool WithinDistance(float* v, float r) {
    if (v[0] > r || v[0] < -r || v[1] > r || v[1] < -r || v[2] > r || v[2] < -r)
        return false;
    if (v[0]*v[0] + v[1]*v[1] + v[2]*v[2] > r*r) return false;
    return true;
}

static inline bool NearXY(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    if (x*x+y*y > radius*radius) return false;
    return true;
}

static inline bool NearPoint(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (x*x + y*y + z*z > radius*radius) return false;
    return true;
}

bool CIdealWorld::CheckBotNavigationObstacleAndTrace(float* start, int mode, char overrideMode) {
    if (path.stuck || path.direct) return false;
    CWaypointNode* from = owner->currentWaypoint;
    if (!from) return false;
    CWaypointNode* to = path.targets[path.cursor].node;
    if (!to) return false;
    CWaypointNode* previous = 0;
    if (path.cursor > 0) previous = path.targets[path.cursor - 1].node;
    if (from == to || previous == to) return false;
    if (path.targets[path.cursor].type == CHANGE_BY_ENVPOINT ||
        path.targets[path.cursor].type == CHANGE_BY_POINT) return false;
    if (previous && (path.targets[path.cursor - 1].type == CHANGE_BY_ENVPOINT ||
                     path.targets[path.cursor - 1].type == CHANGE_BY_POINT))
        return false;

    ServerTraceResult trace;
    Vector3 mins, maxs, end, dest, source, delta;
    mins[0] = -15.5f; mins[1] = -15.5f;
    mins[2] = 0.5f;
    maxs[0] = 15.5f; maxs[1] = 15.5f;
    maxs[2] = 63.5f;
    // Keep an unflagged candidate for each end, with a separate fallback.
    int flaggedTo = -1, flaggedFrom = -1, toIndex = -1, fromIndex = -1;
    bool clear = false, ladder = false;
    if (to->poiType == BotMovement::Ladder || from->poiType == BotMovement::Ladder) ladder = true;
    float limit = DistanceXY2(to->origin, from->origin);
    if (limit > 192*192) limit = 192*192;
    float radius = from->radius + 40;
    radius *= radius;
    if (limit > radius) limit = radius;
    int i, j;
    // Keep the empty destination case on the same selection path as a loop exit.
    for (i = 0; ; ++i) {
        if (i >= to->envPointCount) goto found;
        if (!(to->envFlags[i] & 4)) break;
        int toFlags = to->envFlags[i] & 3;
        if (toFlags && flaggedTo >= 0 && fromIndex >= 0) continue;
        GetEnvironmentXY(to, i, dest);
        if (DistanceXY2(dest, from->origin) > limit) continue;
        EnvironmentZ(to, i, dest);
        for (j = 0; j < from->envPointCount; ++j) {
            if (!(from->envFlags[j] & 4)) break;
            int fromFlags = from->envFlags[j] & 3;
            if (fromFlags && flaggedFrom >= 0 && (toIndex >= 0 || toFlags)) continue;
            GetEnvironmentXY(from, j, source);
            if (!NearXY(dest, source, 35.2f)) continue;
            EnvironmentZ(from, j, source);
            delta[2] = dest[2] - source[2];
            if (!(delta[2] < 18 && delta[2] > -32) && !ladder) continue;
            delta[0] = dest[0] - source[0];
            delta[1] = dest[1] - source[1];
            if (to->poiType == BotMovement::Ladder && from->poiType != BotMovement::Ladder && delta[2] > 0) {
                delta[2] -= 32;
                if (delta[2] < 0) delta[2] = 0;
            }
            if (!ladder) delta[2] = 0;
            else if (!WithinDistance(delta, 35.2f)) continue;
            end[0] = source[0];
            end[1] = source[1];
            end[2] = source[2];
            end[2] -= 12;
            CountNavigationTrace(11589);
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, end, owner, 0x2010103, 0);
            if (trace.startSolid) {
                CountNavigationTrace(11592);
                trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(owner->origin, mins, maxs, end, owner, 0x2010103, 0);
            }
            if (trace.fraction == 1) {
                clear = true;
                if (fromFlags) flaggedFrom = j; else fromIndex = j;
                if (toFlags) flaggedTo = i; else toIndex = i;
                if (!(fromFlags | toFlags)) {
                    if (to->poiType != BotMovement::Ladder || from->poiType == BotMovement::Ladder ||
                        delta[0] * to->ladderDir[0] + delta[1] * to->ladderDir[1] > 2)
                        goto found;
                }
            } else {
                clear = false;
                if (fromFlags) flaggedFrom = j; else fromIndex = j;
                if (toFlags) flaggedTo = i; else toIndex = i;
                if (!(fromFlags | toFlags) && WithinDistance(delta, 24)) {
                    if (to->poiType != BotMovement::Ladder || from->poiType == BotMovement::Ladder ||
                        delta[0] * to->ladderDir[0] + delta[1] * to->ladderDir[1] > 2)
                        goto found;
                }
            }
        }
    }
found:
    i = toIndex;
    if (i < 0) i = flaggedTo;
    if (i < 0) goto fallback;
    if ((j = fromIndex) < 0 && (j = flaggedFrom) < 0) goto fallback;
    if (path.count < 60) {
        if (mode == 2 || overrideMode || !clear) {
            path.InsertTargetDescriptorAt(path.cursor, to, (unsigned char)i, to->origin, (int)to->groundObject,
                                          CHANGE_BY_POINT, 0x38);
            path.targets[path.cursor].position[2] -= 30;
        }
        path.InsertTargetDescriptorAt(path.cursor, to, (unsigned char)i, 0, 0, CHANGE_BY_ENVPOINT, 0x18);
        path.InsertTargetDescriptorAt(path.cursor, from, (unsigned char)j, 0, 0, CHANGE_BY_ENVPOINT, 0x18);
        if (overrideMode) {
            path.InsertTargetDescriptorAt(path.cursor, from, (unsigned char)j, from->origin, (int)from->groundObject,
                                          CHANGE_BY_POINT, 0x38);
            path.targets[path.cursor].position[2] -= 30;
        }
        DebugDrawBotNavigationMarkers();
        return true;
    }
fallback:
    // Reuse the previous descriptor in place when the path is full.
    if (path.cursor > 0) {
        CWaypointTargetDescriptor* t = &path.targets[path.cursor - 1];
        if (t->type == CHANGE_BY_RPOINT || t->type == CHANGE_BY_ENVPOINT ||
            (t->type == CHANGE_BY_POINT && !NearPoint(t->position, t->node->origin, 16))) {
            CWaypointNode*& node = t->node;
            if (path.count < 63) {
                if (!node->groundObject) {
                    path.InsertTargetDescriptorAt(path.cursor, node, 0, node->origin, 0,
                                                  CHANGE_BY_POINT, BotMovement::PruneTarget);
                    path.targets[path.cursor].position[2] -= 30;
                }
            } else if (!node->groundObject) {
                --path.cursor;
                path.targets[path.cursor].type = CHANGE_BY_RPOINT;
                path.targets[path.cursor].flags |= BotMovement::TriggerPoint;
                path.targets[path.cursor].position[0] = path.targets[path.cursor].node->origin[0];
                path.targets[path.cursor].position[1] = path.targets[path.cursor].node->origin[1];
                path.targets[path.cursor].position[2] = path.targets[path.cursor].node->origin[2];
                path.targets[path.cursor].position[2] -= 30;
            }
            return true;
        }
    }
    return false;
}
