#include "bot_path.h"
#include "factories/entity.h"
#include "bot_movement.h"
#include "waypoint_types.h"

extern int g_nWaypoint_search_gen;
extern "C" {
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
}

bool CWaypointNode::ReconstructReachableWaypointPath(CNavPathState* path) {
    if (!path) return false;
    if (!hops) {
        path->count = 1;
        path->cursor = 0;
        // A one-node path still consumes a draw for every descriptor.
        for (int i = 0; i < 64; ++i) {
            float draw = g_aFastRandTable256[g_byFastRandIndex++];
            float pointCount = (float)envPointCount;
            float env = draw;
            env *= pointCount;
            path->targets[i].subIndex = (unsigned char)env;
            path->targets[i].node = this;
            path->targets[i].type = CHANGE_BY_RPOINT;
            path->targets[i].flags = 0;
        }
    } else {
        int count = 0;
        path->count = hops + 1;
        path->pathCost = pathCost;
        CWaypointNode* node = this;
        while (node) {
            int i = node->hops;
            path->targets[i].node = node;
            int r = g_byFastRandIndex;
            ++g_byFastRandIndex;
            path->targets[i].subIndex = (unsigned char)(node->envPointCount * g_aFastRandTable256[r]);
            path->targets[i].type = CHANGE_BY_RPOINT;
            path->targets[i].flags = 0;
            if (!node->predecessor && node->hops) return false;
            int previous = node->hops;
            node = node->predecessor;
            if (++count > 65) return false;
            if (node && previous <= node->hops) return false;
        }
    }
    path->startWait = 0;
    path->wait = 0;
    return true;
}

static inline void SearchWaypointList(CWaypointNode* node, float* pos, CWaypointNode*& best, float& distance) {
    for (; node; node = node->gridNext) {
        float score = node->ComputeWeightedDistanceToWaypoint(pos, distance);
        if (score < distance) {
            distance = score;
            best = node;
        }
    }
}

static inline CWaypointNode* OutgoingWaypoint(CWaypointNode* node, int index) {
    if (index < 0) return 0;
    if (index < node->neighborCount) return node->neighbors[index];
    int link = index - node->neighborCount;
    if (link < node->linkCount) return node->links.data[link].target;
    int target = link - node->linkCount;
    // VC6 walks the counts with a cursor and indexes the matching frame separately.
    int i = 0;
    if (i < node->frameCount) {
        CWaypointMgmFrame* frame = node->frames.data;
        for (; i < node->frameCount; ++i, ++frame) {
            if (target < frame->targetCount)
                return node->frames.data[i].targets[target];
            target -= frame->targetCount;
        }
    }
    return 0;
}

static inline CWaypointNode* WaypointGridHead(CReferenceMap* map, float* cell) {
    int x = (int)cell[0];
    if (x >= map->gridWidth) x = map->gridWidth - 1;
    if (x < 0) x = 0;
    int y = (int)cell[1];
    if (y >= map->gridHeight) y = map->gridHeight - 1;
    if (y < 0) y = 0;
    return map->gridHeads[y * map->gridWidth + x];
}

CWaypointNode* CReferenceMap::SearchIdealWaypointGraph(float* pos, CWaypointNode* start,
        CEntity* ground, unsigned char* index, char ladder) {
    if (ground && (ground->entityType == 0x57 || ground->entityType == 6)) ground = 0;
    // The retry drops both filters and retains the original generation for the candidate list.
    int previous = g_nWaypoint_search_gen;
    for (;;) {
        ++g_nWaypoint_search_gen;
        if (start && (!ground || start->groundObject == ground) &&
            (!ladder || start->poiType == BotMovement::Ladder)) {
            start->searchGeneration = g_nWaypoint_search_gen;
            if (start->CheckPointInWaypointNode(pos, index)) return start;
        }
        CWaypointNode* head = 0;
        if (start) {
            int count = start->CountActiveWaypointOutgoingLinks();
            int i;
            for (i = 0; i < count; ++i) {
                CWaypointNode* node = OutgoingWaypoint(start, i);
                if (ground && node->groundObject != ground) continue;
                if (ladder && node->poiType != BotMovement::Ladder) continue;
                if (node->searchGeneration != previous) continue;
                node->candidateNext = 0;
                if (!head) head = node;
                else {
                    CWaypointNode* cur = head;
                    CWaypointNode* prev = 0;
                    while (cur && cur->hops >= node->hops) {
                        prev = cur;
                        cur = cur->candidateNext;
                    }
                    // Inserting before the first candidate leaves head unchanged.
                    if (cur && cur != node) node->candidateNext = cur;
                    if (prev && prev != node) prev->candidateNext = node;
                }
            }
            while (head) {
                head->searchGeneration = g_nWaypoint_search_gen;
                if ((!ground || head->groundObject == ground) &&
                    (!ladder || head->poiType == BotMovement::Ladder) &&
                    head->CheckPointNearWaypointNode(pos, (int)index)) return head;
                head = head->candidateNext;
            }
            for (i = 0; i < count; ++i) {
                CWaypointNode* node = OutgoingWaypoint(start, i);
                if (node->searchGeneration == g_nWaypoint_search_gen) continue;
                node->searchGeneration = g_nWaypoint_search_gen;
                if (ground && node->groundObject != ground) continue;
                if (ladder && node->poiType != BotMovement::Ladder) continue;
                if (node->CheckPointNearWaypointNode(pos, (int)index)) return node;
            }
            for (i = 0; i < count; ++i) {
                CWaypointNode* node = OutgoingWaypoint(start, i);
                int n = node->CountActiveWaypointOutgoingLinks();
                for (int j = 0; j < n; ++j) {
                    CWaypointNode* other = OutgoingWaypoint(node, j);
                    if (other->searchGeneration == g_nWaypoint_search_gen) continue;
                    other->searchGeneration = g_nWaypoint_search_gen;
                    if (ground && other->groundObject != ground) continue;
                    // The second hop is stamped, but the first hop is tested and returned.
                    if (ladder && node->poiType != BotMovement::Ladder) continue;
                    if (node->CheckPointNearWaypointNode(pos, (int)index)) return node;
                }
            }
        }
        if (!ground) {
            Vector3 cell;
            WorldPosToWaypointGridCoords(pos, cell);
            int x0 = (int)(cell[0] - 1);
            if (x0 < 0) x0 = 0;
            int x1 = (int)(cell[0] + 1);
            if (x1 >= gridWidth) x1 = gridWidth - 1;
            int y0 = (int)(cell[1] - 1);
            if (y0 < 0) y0 = 0;
            int y1 = (int)(cell[1] + 1);
            if (y1 >= gridHeight) y1 = gridHeight - 1;
            for (int i = x0; i <= x1; ++i) {
                for (int j = y0; j <= y1; ++j) {
                    cell[0] = (float)i;
                    cell[1] = (float)j;
                    for (CWaypointNode* node = WaypointGridHead(this, cell); node; node = node->gridNext)
                        if (node->CheckPointNearWaypointNode(pos, (int)index)) return node;
                }
            }
        } else {
            for (CWaypointNode* node = movingNodes; node; node = node->gridNext)
                if (ground == node->groundObject && node->CheckPointNearWaypointNode(pos, (int)index))
                    return node;
        }
        if (!ground && !ladder) break;
        ground = 0;
        ladder = 0;
    }

    float distance = 1000000;
    CWaypointNode* best = 0;
    if (start) {
        best = start;
        distance = start->ComputeWeightedDistanceToWaypoint(pos, distance);
    }
    SearchWaypointList(movingNodes, pos, best, distance);
    Vector3 center;
    WorldPosToWaypointGridCoords(pos, center);
    if (center[0] >= 0 && center[0] < gridWidth && center[1] >= 0 && center[1] < gridHeight)
        SearchWaypointList(WaypointGridHead(this, center), pos, best, distance);

    int extent = gridWidth;
    if (extent < gridHeight) extent = gridHeight;
    for (int r = 1; r <= extent; ++r) {
        if (best && distance < (r - 1) * 296) return best;
        int left = (int)(center[0] - r);
        int bottom = (int)(center[1] - r);
        int right = (int)(center[0] + r);
        int top = (int)(center[1] + r);
        // The original checks the ring bounds but keeps looking up the center cell.
        int i;
        if (top >= 0 && top < gridHeight)
            for (i = left; i < right; ++i)
                if (i >= 0 && i < gridWidth)
                    SearchWaypointList(WaypointGridHead(this, center), pos, best, distance);
        if (bottom >= 0 && bottom < gridHeight)
            for (i = right; i > left; --i)
                if (i >= 0 && i < gridWidth)
                    SearchWaypointList(WaypointGridHead(this, center), pos, best, distance);
        if (left >= 0 && left < gridWidth)
            for (i = bottom; i < top; ++i)
                if (i >= 0 && i < gridHeight)
                    SearchWaypointList(WaypointGridHead(this, center), pos, best, distance);
        if (right >= 0 && right < gridWidth)
            for (i = top; i > bottom; --i)
                if (i >= 0 && i < gridHeight)
                    SearchWaypointList(WaypointGridHead(this, center), pos, best, distance);
    }
    return best;
}
