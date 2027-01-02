#include "bot_path.h"
#include "factories/server_objects.h"
#include "console_variables.h"
#include "waypoint_types.h"
#include "mover_types.h"
#include "waypoint_triggers.h"

extern int g_nWaypoint_search_gen, g_nMarkedWaypointGeneration;
extern "C" {
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
extern float g_flServer_game_time;
extern NetworkCvar g_cvar_ai_besttrace;
}

int CWaypointNode::SearchReachableWaypointGraph(int limit, CWaypointNode** targets, int targetCount) {
    // Consecutive generations distinguish pending goals from visited nodes.
    int goal = ++g_nWaypoint_search_gen;
    int i, j;
    for (i = 0; i < targetCount; ++i)
        if (targets[i]) targets[i]->searchGeneration = goal;
    predecessor = 0;
    hops = 0;
    pathCost = ComputeWaypointNodeCost();
    ++g_nWaypoint_search_gen;
    if (searchGeneration == goal) {
        searchGeneration = g_nWaypoint_search_gen;
        return 1;
    }
    float arrival = g_flServer_game_time + 3;
    searchGeneration = g_nWaypoint_search_gen;
    CWaypointNode* frontier[2][300];
    int current = 0, next = 1, count = 1, added = 0;
    frontier[0][0] = this;
    frontierIndex = 0;
    int stop = limit;
    bool leaving = false;
    if (contents & WP_TRIGGER_HURT) leaving = true;

    for (int depth = 0; depth < limit - 2; ++depth) {
        bool reachedSafe = false;
        for (i = 0; i < count; ++i) {
            CWaypointNode* node = frontier[current][i];
            float draw = g_aFastRandTable256[g_byFastRandIndex++];
            int offset = (int)(node->neighborCount * draw);
            bool update = false, hurt = false;
            if (node->contents & WP_TRIGGER_HURT) hurt = true;
            bool unmarked = true;
            if (node->markedGeneration == g_nMarkedWaypointGeneration) unmarked = false;

            // Start the primary neighbor scan at a random slot and wrap once.
            for (j = 0; j < node->neighborCount; ++j) {
                update = false;
                bool revisit = false;
                int slot = j + offset;
                if (slot >= node->neighborCount) slot -= node->neighborCount;
                CWaypointNode* target = node->neighbors[slot];
                float cost;
                if (target->searchGeneration != g_nWaypoint_search_gen)
                    cost = target->nodeCost = target->ComputeWaypointNodeCost();
                else cost = target->nodeCost;
                if (target->searchGeneration == g_nWaypoint_search_gen) {
                    revisit = true;
                    if (!g_cvar_ai_besttrace.numericValue || stop != limit ||
                        cost + node->pathCost >= target->pathCost)
                        continue;
                    if (target->hops < depth) continue;
                    target->hops = depth;
                    if (target->hops) update = true;
                    int idx = target->frontierIndex;
                    if (idx > 0) {
                        if (idx < added && frontier[next][idx] == target)
                            frontier[next][idx] = frontier[next][--added];
                        if (idx < count && frontier[current][idx] == target)
                            frontier[current][idx] = frontier[current][--count];
                    }
                }
                if (target->markedGeneration == g_nMarkedWaypointGeneration && unmarked) continue;
                if (hurt && !leaving && (target->contents & WP_TRIGGER_HURT)) continue;
                if (leaving && !(target->contents & WP_TRIGGER_HURT)) reachedSafe = true;
                target->pathCost = cost + node->pathCost;
                target->predecessor = node;
                target->hops = depth + 1;
                if (g_cvar_ai_besttrace.numericValue && revisit) {
                    for (int k = 0; k < added; ++k)
                        if (frontier[next][k]->predecessor == target) frontier[next][k]->hops = depth;
                    if (update)
                        for (k = 0; k < count; ++k)
                            if (k != i && frontier[current][k]->predecessor == target)
                                frontier[current][k]->hops = depth;
                }
                frontier[next][added] = target;
                target->frontierIndex = added++;
                if (target->searchGeneration == goal) {
                    target->searchGeneration = g_nWaypoint_search_gen;
                    if (!g_cvar_ai_besttrace.numericValue || depth >= limit - 4 || stop != limit) return 1;
                    stop = depth + 1;
                }
                target->searchGeneration = g_nWaypoint_search_gen;
            }

            // Mover links also depend on the predicted time of arrival.
            for (j = 0; j < node->linkCount; ++j) {
                bool revisit = false;
                update = false;
                CWaypointNode* target = node->links.data[j].target;
                CSMovedGeomModelObject* ground = (CSMovedGeomModelObject*)target->groundObject;
                if (ground && ground->entityType == Mover::Door && ground->moveDirection[2] != 0 &&
                    (target->frames.data[node->links.data[j].frameIndex].state != Mover::Bottom ||
                     (ground->moveState != Mover::MovingDown && ground->moveState != Mover::Bottom)))
                    continue;
                float cost;
                if (target->searchGeneration != g_nWaypoint_search_gen)
                    cost = target->nodeCost = target->ComputeWaypointNodeCost();
                else cost = target->nodeCost;
                if (target->searchGeneration == g_nWaypoint_search_gen) {
                    if (target->hops < depth) continue;
                    revisit = true;
                    if (!g_cvar_ai_besttrace.numericValue || stop != limit ||
                        cost + node->pathCost >= target->pathCost)
                        continue;
                    target->hops = depth;
                    if (target->hops) update = true;
                    int idx = target->frontierIndex;
                    if (idx > 0) {
                        if (idx < added && frontier[next][idx] == target)
                            frontier[next][idx] = frontier[next][--added];
                        if (idx < count && frontier[current][idx] == target)
                            frontier[current][idx] = frontier[current][--count];
                    }
                }
                target->pathCost = cost + node->pathCost;
                if (target->markedGeneration == g_nMarkedWaypointGeneration &&
                    node->markedGeneration != g_nMarkedWaypointGeneration)
                    continue;
                if (!IsWaypointLinkAvailableAtTime(node->neighborCount + j, arrival)) continue;
                target->predecessor = node;
                target->hops = depth + 1;

                if (g_cvar_ai_besttrace.numericValue && revisit) {
                    for (int k = 0; k < added; ++k)
                        if (frontier[next][k]->predecessor == target) frontier[next][k]->hops = depth;
                    if (update)
                        for (k = 0; k < count; ++k)
                            if (k != i && frontier[current][k]->predecessor == target)
                                frontier[current][k]->hops = depth;
                }
                target->frontierIndex = added;
                frontier[next][added++] = target;
                if (target->searchGeneration == goal) {
                    target->searchGeneration = g_nWaypoint_search_gen;
                    if (!g_cvar_ai_besttrace.numericValue || depth >= limit - 4 || stop != limit) return 1;
                    stop = depth + 1;
                }
                target->searchGeneration = g_nWaypoint_search_gen;
            }

            // Frame targets inherit the update flag from the preceding scans.
            for (j = 0; j < node->frameCount; ++j) {
                if (node->frames.data[j].state == Mover::Bottom) continue;
                for (int m = 0; m < node->frames.data[j].targetCount; ++m) {
                    bool revisit = false;
                    CWaypointNode* target = node->frames.data[j].targets[m];
                    if (target->markedGeneration == g_nMarkedWaypointGeneration &&
                        node->markedGeneration != g_nMarkedWaypointGeneration)
                        continue;
                    float cost;
                    if (target->searchGeneration != g_nWaypoint_search_gen)
                        cost = target->nodeCost = target->ComputeWaypointNodeCost();
                    else cost = target->nodeCost;
                    if (target->searchGeneration == g_nWaypoint_search_gen) {
                        if (target->hops < depth) continue;
                        revisit = true;
                        if (!g_cvar_ai_besttrace.numericValue || stop != limit ||
                            cost + node->pathCost >= target->pathCost)
                            continue;
                        target->hops = depth;
                        if (target->hops) update = true;
                        int idx = target->frontierIndex;
                        if (idx > 0) {
                            if (idx < added && frontier[next][idx] == target)
                                frontier[next][idx] = frontier[next][--added];
                            if (idx < count && frontier[current][idx] == target)
                                frontier[current][idx] = frontier[current][--count];
                        }
                    }

                    target->pathCost = cost + node->pathCost;
                    target->predecessor = node;
                    target->hops = depth + 1;
                    if (g_cvar_ai_besttrace.numericValue && revisit) {
                        for (int k = 0; k < added; ++k)
                            if (frontier[next][k]->predecessor == target) frontier[next][k]->hops = depth;
                        if (update)
                            for (k = 0; k < count; ++k)
                                if (k != i && frontier[current][k]->predecessor == target)
                                    frontier[current][k]->hops = depth;
                    }
                    frontier[next][added] = target;
                    target->frontierIndex = added++;
                    if (target->searchGeneration == goal) {
                        target->searchGeneration = g_nWaypoint_search_gen;
                        if (!g_cvar_ai_besttrace.numericValue || depth >= limit - 4 || stop != limit)
                            return 1;
                        stop = depth + 1;
                    }
                    target->searchGeneration = g_nWaypoint_search_gen;
                }
            }
            if (i >= count) break;
        }
        if (reachedSafe) leaving = false;
        arrival += 1;
        count = added;
        added = 0;
        if (next == 0) {
            next = 1;
            current = 0;
        } else {
            next = 0;
            current = 1;
        }
        if (!count) break;
        if (depth == stop) return 1;
    }
    if (g_cvar_ai_besttrace.numericValue)
        for (i = 0; i < targetCount; ++i)
            if (targets[i] && targets[i]->searchGeneration == g_nWaypoint_search_gen) return 1;
    return -1;
}

unsigned CWaypointNode::CountActiveWaypointOutgoingLinks() {
    if (!(linkCount | frameCount)) return neighborCount;
    unsigned total = neighborCount;
    int i;
    for (i = 0; i < linkCount; ++i) {
        CWaypointNode* target = links.data[i].target;
        CSMovedGeomModelObject* ground = (CSMovedGeomModelObject*)target->groundObject;
        if (ground && ground->entityType == Mover::Door && ground->moveDirection[2] != 0 &&
            target->frames.data[links.data[i].frameIndex].state != Mover::Bottom)
            continue;
        ++total;
    }
    if (frameCount <= 0) return total;
    for (i = 0; i < frameCount; ++i)
        if (frames.data[i].targetCount > 0) total += frames.data[i].targetCount;
    return total;
}

int CWaypointNode::CollectReachableWaypointsBFS(CWaypointNode** out, int capacity, int maxDepth) {
    if (!out) return -1;
    if (capacity <= 0) return -1;
    CWaypointNode* frontier[2][300];
    out[0] = this;
    frontier[0][0] = this;
    searchGeneration = ++g_nWaypoint_search_gen;
    int total = 1, current = 0, next = 1, count = 1, added = 0;
    hops = 0;

    for (int depth = 0; depth < maxDepth; ++depth) {
        for (int i = 0; i < count; ++i) {
            CWaypointNode* node = frontier[current][i];
            int j, k, m;
            if (node->poiType == BotMovement::TeleportDestination ||
                (node->contents & (WP_JUMP_PAD | WP_TELEPORT))) {
                for (j = 0; j < node->neighborCount; ++j) {
                    CWaypointNode* target = node->neighbors[j];
                    if (target->searchGeneration == g_nWaypoint_search_gen) continue;
                    target->hops = depth + 1;
                    out[total] = target;
                    frontier[next][added++] = target;
                    if (++total >= capacity) return total;
                    target->searchGeneration = g_nWaypoint_search_gen;
                }
                if (node->linkCount) {
                    for (j = 0; j < node->linkCount; ++j) {
                        CWaypointNode* target = node->links.data[j].target;
                        if (target->searchGeneration == g_nWaypoint_search_gen) continue;
                        CSMovedGeomModelObject* ground = (CSMovedGeomModelObject*)target->groundObject;
                        if (ground && ground->entityType == Mover::Door && ground->moveDirection[2] != 0 &&
                            target->frames.data[node->links.data[j].frameIndex].state != Mover::Bottom)
                            continue;
                        target->hops = depth + 1;
                        out[total] = target;
                        frontier[next][added++] = target;
                        if (++total >= capacity) return total;
                        target->searchGeneration = g_nWaypoint_search_gen;
                    }
                }
                if (node->frameCount) {
                    for (j = 0; j < node->frameCount; ++j) {
                        for (k = 0; k < node->frames.data[j].targetCount; ++k) {
                            CWaypointNode* target = node->frames.data[j].targets[k];
                            if (target->searchGeneration == g_nWaypoint_search_gen) continue;
                            target->hops = depth + 1;
                            out[total] = target;
                            frontier[next][added++] = target;
                            if (++total >= capacity) return total;
                            target->searchGeneration = g_nWaypoint_search_gen;
                        }
                    }
                }
            }
            // Backlinks are eligible even when the ordinary links were skipped.
            if (node->backlinkCount) {
                for (m = 0; m < node->backlinkCount; ++m) {
                    CWaypointNode* target = node->backlinks[m];
                    if (target->searchGeneration == g_nWaypoint_search_gen) continue;
                    target->hops = depth + 1;
                    out[total] = target;
                    frontier[next][added++] = target;
                    if (++total >= capacity) return total;
                    target->searchGeneration = g_nWaypoint_search_gen;
                }
            }
        }
        count = added;
        added = 0;
        if (next == 0) {
            next = 1;
            current = 0;
        } else {
            next = 0;
            current = 1;
        }
        if (!count) break;
    }
    return total;
}
