#include "ideal_classes.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "waypoint_environment.h"
#include "factories/entity.h"
#include "console_variables.h"
#include "guard.h"
#include "waypoint_targets.h"
#include "waypoint_triggers.h"

extern "C" {
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
extern NetworkCvar g_cvar_ai_fasttrace;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
}
extern int g_nWaypoint_search_gen;

static inline void CopyPoint(float* out, const float* p) {
    out[0] = p[0];
    out[1] = p[1];
    out[2] = p[2];
}

static inline void NormalizeHorizontal(float* v) {
    float square = v[2] * v[2] + v[1] * v[1] + v[0] * v[0];
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - half * scale * scale;
    if (scale != 0) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

int CIdealWorld::PrepareBotPathTransitions() {
    if (path.direct) return 0;
    for (int i = 0; i < path.count; ++i) {
        CWaypointNode* node = path.targets[i].node;
        if (i < path.count - 1 && path.targets[i + 1].node->groundObject &&
            path.targets[i + 1].node->groundObject != node->groundObject)
            path.targets[i + 1].type = CHANGE_BY_MGM_LINK;
        if (i > 0 && path.targets[i - 1].node->groundObject &&
            path.targets[i - 1].node->groundObject != node->groundObject)
            path.targets[i].type = CHANGE_BY_MGM_FRAME;
        if ((path.targets[i].type == CHANGE_BY_RPOINT || path.targets[i].type == CHANGE_BY_ENVPOINT) &&
            node->triggerCount > 0 &&
            (node->triggers[0]->entityType == ENT_JUMP_PAD || node->triggers[0]->entityType == ENT_TELEPORT)) {
            if (i < path.count - 1 && path.targets[i + 1].node->triggerCount > 0 &&
                node->triggers[0] == path.targets[i + 1].node->triggers[0])
                continue;
            if (!node->groundObject) {
                path.targets[i].flags |= BotMovement::TriggerPoint;
                path.targets[i].position[0] = node->origin[0];
                path.targets[i].position[1] = node->origin[1];
                path.targets[i].position[2] = node->origin[2] - 30;
            }
        }
    }
    for (i = 0; i < path.count - 1; ++i) {
        if (!path.targets[i].node || path.targets[i].node->poiType != BotMovement::Ladder ||
            (path.targets[i + 1].type != CHANGE_BY_RPOINT && path.targets[i + 1].type != CHANGE_BY_ENVPOINT))
            continue;
        Vector3 start, point, dir;
        switch (path.targets[i].type) {
        case CHANGE_BY_POINT: CopyPoint(start, path.targets[i - 1].position); break;
        default: GetEnvironmentPoint(path.targets[i].node, path.targets[i].subIndex, start); break;
        }
        int best = -1;
        float alignment = -1;
        float draw = g_aFastRandTable256[g_byFastRandIndex++];
        CWaypointNode* next = path.targets[i + 1].node;
        int count = next->envPointCount;
        int index = (int)(draw * count);
        if (index >= count) index = 0;
        for (int j = 0; j < 4; ++j) {
            if (++index >= count) index = 0;
            GetEnvironmentPoint(next, index, point);
            dir[0] = point[0] - start[0];
            dir[1] = point[1] - start[1];
            dir[2] = 0;
            NormalizeHorizontal(dir);
            // Keep the temporaries separate for the VC6 x87 evaluation order.
            float projection = dir[0] * path.targets[i].node->ladderDir[0];
            float z = dir[2];
            projection += z * path.targets[i].node->ladderDir[2] + dir[1] * path.targets[i].node->ladderDir[1];
            float dot = projection;
            if (dot > alignment) {
                alignment = dot;
                best = index;
            }
        }
        if (best >= 0) path.targets[i + 1].subIndex = (unsigned char)best;
    }
    for (i = 0; i < path.count; ++i) {
        if (i == path.cursor) continue;
        if (i >= 64) break;
        CWaypointTargetDescriptor* t = &path.targets[i];
        if (t->type != CHANGE_BY_RPOINT || !t->node || t->node->triggerCount <= 0) continue;
        CWaypointNode* node = t->node;
        for (int j = 0; j < node->triggerCount; ++j) {
            if (node->triggers[j]->entityType == ENT_TELEPORT || node->triggers[j]->entityType == ENT_JUMP_PAD) {
                if (!node->groundObject) {
                    path.targets[i].type = CHANGE_BY_POINT;
                    t->flags |= BotMovement::TriggerPoint;
                    // This pass writes the preceding descriptor's position.
                    t[-1].position[0] = node->origin[0];
                    t[-1].position[1] = node->origin[1];
                    t[-1].position[2] = node->origin[2] - 30;
                }
                break;
            }
        }
    }
    return 0;
}

bool CIdealWorld::FindBotJumpPathToTarget(CIdealObjective* objective, CWaypointNode* target,
                                          CNavPathState* out) {
    SHINE_GUARD("CIdeal_AI_World::mfBuildTraceWithFinalJumping") {
        searchExpansions = 0;
        Vector3 goal;
        CopyPoint(goal, target->origin);
        ++objective->buildCounter;
        ++objective->inaccessibleCounter;
        path.directTarget[0] = goal[0];
        path.directTarget[1] = goal[1];
        path.directTarget[2] = goal[2];
        if (!owner || !owner->currentWaypoint) return false;
        ++g_nWaypoint_search_gen;
        RefreshBotVisibleWaypoints();
        int total = visibleWaypoints.count;
        float best = -2000;
        CWaypointNode* launch = 0;
        int selected = -1, index = -1;
        Vector3 selectedPoint;
        CWaypointNode* landing = 0;
        for (int i = 0; i < total; ++i) {
            CWaypointNode* node = visibleWaypoints.nodes[i];
            if (node->poiType == BotMovement::Ladder) continue;
            if (node->origin[2] >= goal[2] && !node->coverOrDuel) continue;
            float margin = CalculateBotJumpHeightMargin(node->origin, goal);
            if (margin <= -500 || margin <= best) continue;
            // The original uses edge even if no sample qualifies.
            Vector3 edge;
            float closest = 100000000;
            for (int j = 0; j < node->envPointCount; ++j) {
                if (!(node->envFlags[j] & WaypointEnv::JumpCandidateMask)) continue;
                Vector3 point;
                GetEnvironmentPoint(node, j, point);
                float x = point[0] - goal[0], y = point[1] - goal[1], z = point[2] - goal[2];
                float distance = x * x + y * y + z * z;
                if (distance < closest) {
                    closest = distance;
                    index = j;
                    CopyPoint(edge, point);
                }
            }
            margin = CalculateBotJumpHeightMargin(edge, goal);
            if (margin > -30) {
                if (!CheckBotJumpArcClearance(node->origin, goal)) continue;
                best = margin;
                landing = target;
                launch = node;
                CopyPoint(selectedPoint, edge);
                selected = index;
            } else {
                float dy = edge[1] - goal[1], dx = edge[0] - goal[0];
                float square = dx * dx + dy * dy;
                unsigned& bits = *(unsigned*)&square;
                float radius;
                if (!bits)
                    radius = 0;
                else {
                    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
                           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
                    radius = square;
                }
                for (int k = 0; k < target->neighborCount; ++k) {
                    // Reuse the cursor for the origin, keeping the node for the landing descriptor.
                    union {
                        CWaypointNode* node;
                        float* point;
                    } endpoint;
                    endpoint.node = target->neighbors[k];
                    CWaypointNode* other = endpoint.node;
                    endpoint.point = endpoint.node->origin;
                    float x = endpoint.point[0] - edge[0];
                    if (fabs(x) > radius) continue;
                    float y = endpoint.point[1] - edge[1];
                    if (fabs(y) > radius || x * x + y * y > radius * radius) continue;
                    margin = CalculateBotJumpHeightMargin(edge, endpoint.point);
                    if (margin <= -30 || !CheckBotJumpArcClearance(node->origin, endpoint.point)) continue;
                    landing = other;
                    best = margin;
                    launch = node;
                    CopyPoint(selectedPoint, edge);
                    selected = index;
                }
            }
        }
        if (!launch) return false;
        CNavPathState result;
        g_nWaypoint_search_gen += 2;
        owner->currentWaypoint->searchGeneration = g_nWaypoint_search_gen;
        owner->currentWaypoint->searchHops = 0;
        owner->currentWaypoint->predecessor = 0;
        owner->currentWaypoint->searchDepth = 0;
        if (!g_cvar_ai_fasttrace.integerValue)
            SearchWaypointPathRecursive(owner->currentWaypoint, &launch, 1, 0, 0, &result, 0);
        else
            FindReachableWaypointsForTargetList(owner->currentWaypoint, &launch, 1, 0, 0, &result, 0);
        if (result.count > 0) {
            result.InsertTargetDescriptorAt(result.count, launch, selected, selectedPoint, 0,
                                            CHANGE_BY_POINT_AND_JUMP, 0);
            result.InsertTargetDescriptorAt(result.count, landing, 0, 0, 0, CHANGE_BY_RPOINT, 0);
            if (landing != target)
                result.InsertTargetDescriptorAt(result.count, target, 0, 0, 0, CHANGE_BY_RPOINT, 0);
        }
        out->count = 0;
        *out = result;
        if (!result.count) return false;
        out->pathCost = result.pathCost + 1;
        return true;
    }
    SHINE_UNGUARD
}
