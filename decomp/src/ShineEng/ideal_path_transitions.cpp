#include "ideal_classes.h"
#include "bot_path.h"
#include "startup.h"
#include "entity_client.h"
#include "path_host.h"
#include "console_variables.h"

extern "C" {
extern NetworkCvar g_cvar_ai_create_debug_markers;
extern int g_nNum_server_entities;
extern CEntity** g_ppServer_entities;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
}
extern CServer g_server;

// Debug entities of type 0x5a store their waypoint at +0x470.
struct PathDebugMarker : CEntity {
    unsigned fields468[2];
    CWaypointNode* waypoint;
};
typedef char CheckPathDebugMarker[sizeof(PathDebugMarker) == 0x474 ? 1 : -1];

enum {
    DebugMarkerType = 0x5a, RouteSegment = 3, RoutePoint = 4, LadderSegment = 5,
    EnvironmentTarget = 1, PointTarget = 2, FlyingTarget = 4, LadderPoi = 7
};

static inline void CopyPoint(float* out, const float* p) {
    out[0] = p[0];
    out[1] = p[1];
    out[2] = p[2];
}

static inline void GetEnvironmentPoint(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[index][2];
    } else {
        out[0] = node->envPoints[index][0];
        out[1] = node->envPoints[index][1];
        out[2] = node->envPoints[index][2];
    }
}

static inline float PathLength(float* delta) {
    float square = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

void CIdealWorld::DebugDrawBotNavigationMarkers() {
    if (!g_cvar_ai_create_debug_markers.integerValue) return;
    int i;
    for (i = 0; i < g_nNum_server_entities; ++i) {
        CEntity* e = g_ppServer_entities[i];
        if (e && !e->removedOrInvalid && e->entityType == DebugMarkerType &&
            (e->spawnParam == RouteSegment || e->spawnParam == LadderSegment ||
             e->spawnParam == RoutePoint))
            e->removedOrInvalid = 1;
    }
    Vector3 start, end, delta;
    PathDebugMarker* marker;
    if (path.direct) {
        marker = (PathDebugMarker*)g_server.ServerAllocateIndexedObjectByType(DebugMarkerType, RoutePoint, 0);
        marker->origin[0] = owner->origin[0];
        marker->origin[1] = owner->origin[1];
        marker->origin[2] = owner->origin[2] + 30;
        marker->waypoint = owner->currentWaypoint;
        marker->OnSpawn();
        CopyPoint(start, marker->origin);
        marker = (PathDebugMarker*)g_server.ServerAllocateIndexedObjectByType(DebugMarkerType, RoutePoint, 0);
        marker->origin[0] = path.directTarget[0];
        marker->origin[1] = path.directTarget[1];
        marker->origin[2] = path.directTarget[2] + 30;
        marker->OnSpawn();
        CopyPoint(end, marker->origin);
        delta[0] = end[0] - start[0];
        delta[1] = end[1] - start[1];
        delta[2] = end[2] - start[2];
        int j, directCount = (int)(PathLength(delta) / 48);
        if (directCount > 20) directCount = 20;
        for (j = 1; j < directCount; ++j) {
            marker = (PathDebugMarker*)g_server.ServerAllocateIndexedObjectByType(DebugMarkerType, RouteSegment, 0);
            marker->origin[0] = start[0];
            marker->origin[1] = start[1];
            marker->origin[2] = start[2];
            for (int k = 0; k < 3; ++k)
                marker->origin[k] += delta[k] * j / directCount;
            marker->OnSpawn();
        }
        return;
    }
    for (i = 0; i < path.count; ++i) {
        CWaypointTargetDescriptor* t = &path.targets[i];
        marker = (PathDebugMarker*)g_server.ServerAllocateIndexedObjectByType(DebugMarkerType, RoutePoint, 0);
        GetEnvironmentPoint(t->node, t->subIndex, marker->origin);
        marker->waypoint = t->node;
        marker->OnSpawn();
        if (marker->waypoint == owner->currentWaypoint)
            marker->ServerObjectSetModelByName("A_rmPoint.smd");
        if (i < path.count - 1) {
            GetEnvironmentPoint(t[1].node, t[1].subIndex, start);
            GetEnvironmentPoint(t->node, t->subIndex, end);
            delta[0] = start[0] - end[0];
            delta[1] = start[1] - end[1];
            delta[2] = start[2] - end[2];
            int segments = (int)(PathLength(delta) / 48);
            if (segments > 20) segments = 20;
            bool ladder = false;
            if (t->node->poiType == LadderPoi || t[1].node->poiType == LadderPoi) ladder = true;
            for (int j = 0; j < segments; ++j) {
                if (ladder)
                    marker = (PathDebugMarker*)g_server.ServerAllocateIndexedObjectByType(DebugMarkerType, LadderSegment, 0);
                else
                    marker = (PathDebugMarker*)g_server.ServerAllocateIndexedObjectByType(DebugMarkerType, RouteSegment, 0);
                GetEnvironmentPoint(t->node, t->subIndex, marker->origin);
                for (int k = 0; k < 3; ++k)
                    marker->origin[k] += delta[k] * j / segments;
                marker->OnSpawn();
            }
        }
    }
}

static inline bool InsideRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    if (x * x + y * y > radius * radius) return false;
    return true;
}

bool CIdealWorld::HasBotReachedPathDescriptor(CWaypointTargetDescriptor* target, float* origin, float* velocity) {
    bool reached = false;
    Vector3 previous, recent, ahead, point;
    previous[0] = origin[0] - velocity[0] * 0.067f;
    previous[1] = origin[1] - velocity[1] * 0.067f;
    recent[0] = origin[0] - velocity[0] * 0.033f;
    recent[1] = origin[1] - velocity[1] * 0.033f;
    ahead[0] = origin[0] + velocity[0] * 0.09f;
    ahead[1] = origin[1] + velocity[1] * 0.09f;
    float down = -64, up = 18;
    CWaypointNode* node = target->node;
    if (node && node->maxZOffset - node->minZOffset > 1) up = 20;
    float radius = 32;
    if (owner->flags & 0x400) radius = 20;
    bool grounded = false;
    if (owner->flags & 0x200) grounded = true;
    if (target->type <= EnvironmentTarget && !(owner->flags & 0x200) && (owner->flags & 0x100000) &&
        node->poiType != LadderPoi && owner->currentWaypoint->poiType == LadderPoi &&
        node->origin[2] > owner->currentWaypoint->origin[2] && owner->origin[2] < node->origin[2])
        return false;
    switch (target->type) {
    case EnvironmentTarget:
        if (node->poiType != LadderPoi) {
            GetEnvironmentPoint(node, target->subIndex, point);
            float dz = point[2] - 30 - owner->origin[2];
            if (node->hasWater) {
                if (owner->origin[2] < node->waterLevel) {
                    if (dz < 0) dz = 0;
                } else dz = node->waterLevel - owner->origin[2];
            }
            if (grounded) down = -up;
            if (dz < up && dz > down) {
                if (InsideRadius(owner->origin, point, radius) ||
                    InsideRadius(previous, point, radius * 0.99) ||
                    InsideRadius(recent, point, radius * 0.99)) reached = true;
                else if ((node->envFlags[target->subIndex] & 3) && InsideRadius(ahead, point, 32))
                    reached = true;
            }
        } else {
            GetEnvironmentPoint(node, target->subIndex, point);
            if (InsideRadius(owner->origin, point, 32) || InsideRadius(previous, point, 32) ||
                InsideRadius(recent, point, 32)) reached = true;
            else reached = true; // The ladder case succeeds even outside all three radii.
        }
        break;
    case PointTarget: {
        CopyPoint(point, target->position);
        float dz = point[2] - owner->origin[2];
        if (grounded) down = -up;
        // This case compares against the negated lower bound.
        if (dz < up && dz > -down) {
            if (InsideRadius(owner->origin, point, 32) || InsideRadius(previous, point, 32) ||
                InsideRadius(recent, point, 32)) reached = true;
        }
        break;
    }
    case FlyingTarget:
        if (InsideRadius(owner->origin, target->position, 40) && !(owner->flags & 0x200))
            reached = true;
        break;
    default: {
        CWaypointNode* saved = owner->currentWaypoint;
        owner->currentWaypoint = node;
        reached = CheckBotStandingOnValidWaypoint() != 0;
        owner->currentWaypoint = saved;
        break;
    }
    }
    return reached;
}
