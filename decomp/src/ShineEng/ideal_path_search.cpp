#include "ideal_object.h"
#include "bot_movement.h"
#include "server_waypoints.h"
#include "factories/entity.h"
#include "guard.h"
#include "waypoint_triggers.h"
#include "mover_types.h"

extern int g_nWaypoint_search_gen;
extern CReferenceMap g_sBotWaypointGraph;
extern "C" float g_flServer_game_time;
extern "C" CEntity** g_ppServer_entities;

void CIdealWorld::FindReachableWaypointsForTargetList(CWaypointNode* start, CWaypointNode** nodes,
                                                      int count, int, int, CNavPathState* out, int) {
    SHINE_GUARD("CIdeal_AI_World::mfFastFindTrace") {
        if (start->SearchReachableWaypointGraph(64, nodes, count) < 0) {
            out->count = 0;
            return;
        }
        for (int i = 0; i < count; ++i) {
            if (nodes[i] && nodes[i]->searchGeneration == g_nWaypoint_search_gen) {
                if (!nodes[i]->ReconstructReachableWaypointPath(out)) out->count = 0;
                return;
            }
        }
        out->count = 0;
    } SHINE_UNGUARD
}

unsigned char CIdealWorld::CheckBotStandingOnValidWaypoint() {
    if (standingChecks.time == g_flServer_game_time) {
        // The lookup scans all four slots, including results from earlier frames.
        for (int i = 0; i < StandingChecks::Capacity; ++i)
            if (standingChecks.nodes[i] == owner->currentWaypoint) return standingChecks.results[i];
    }
    if (standingChecks.time != g_flServer_game_time) standingChecks.count = 0;
    standingChecks.time = g_flServer_game_time;
    if (standingChecks.count > StandingChecks::Capacity - 1)
        standingChecks.count = StandingChecks::Capacity - 1;
    standingChecks.nodes[standingChecks.count] = owner->currentWaypoint;
    float probe[3];
    probe[0] = owner->origin[0];
    probe[1] = owner->origin[1];
    probe[2] = owner->origin[2] + 30;
    CWaypointNode* node = owner->currentWaypoint;
    if (node->hasWater) {
        if (probe[2] < node->waterLevel) {
            if (probe[2] > node->origin[2]) probe[2] = node->origin[2];
        } else {
            probe[2] -= node->waterLevel - node->origin[2];
        }
    }
    if (!(motionFlags & BotMovement::Airborne)) {
        if (!node) goto failed;
        if (!node->CheckPointInWaypointNode(probe, 0)) goto failed;
    } else {
        node->searchGeneration = ++g_nWaypoint_search_gen;
        int generation = g_nWaypoint_search_gen;
        CEntity** entities = g_ppServer_entities;
        if (g_sBotWaypointGraph.FindBestWaypointAlongDirection(
                probe, owner->velocity, entities[0], generation, generation) == node)
            goto success;
        else
            goto failed;
    }
success:
    standingChecks.results[standingChecks.count] = 1;
    ++standingChecks.count;
    return 1;
failed:
    standingChecks.results[standingChecks.count] = 0;
    ++standingChecks.count;
    return 0;
}

extern "C" __declspec(dllimport) int __cdecl rand();

void CIdealWorld::SearchWaypointPathRecursive(CWaypointNode* node, CWaypointNode** targets, int count,
                                              int forward, int lateral, CNavPathState* out, int depth) {
    if (depth >= 64 || searchExpansions > 8192) return;
    ++searchExpansions;
    for (int i = 0; i < count; ++i) {
        if (node == targets[i]) {
            if (node->searchHops < out->bestHops) out->bestHops = node->searchHops;
            node->ReconstructWaypointPathDescriptors(out);
            return;
        }
    }
    if (node->searchHops >= 64) return;
    int start = 0, end = node->neighborCount, step = 1;
    if ((rand() & 32767) * (1.0f / 32767) > 0.5) {
        start = node->neighborCount - 1;
        end = -1;
        step = -1;
    }
    for (i = start; i != end; i += step) {
        if (node->triggerCount > 0) {
            bool skip = false;
            if (!node->neighbors[i]->triggerCount) {
                for (int j = 0; j < node->triggerCount && j < 4; ++j) {
                    if (node->triggers[j]->entityType == ENT_JUMP_PAD) {
                        for (int k = 0; k < node->neighbors[i]->neighborCount; ++k)
                            if (node->neighbors[i]->neighbors[k] == node) {
                                skip = true;
                                break;
                            }
                    }
                }
            }
            if (skip) continue;
        }
        if (node->neighbors[i]->searchGeneration != node->searchGeneration) {
            node->neighbors[i]->searchGeneration = node->searchGeneration;
            node->neighbors[i]->searchHops = node->searchHops + 1;
            node->neighbors[i]->predecessor = node;
            node->neighbors[i]->searchDepth = depth + 1;
            SearchWaypointPathRecursive(node->neighbors[i], targets, count, forward + 1, 0, out, depth + 1);
        } else if (node->neighbors[i]->searchHops == node->searchHops && lateral < 1 &&
                   !node->triggerCount && node->predecessor && node->neighbors[i] != node->predecessor &&
                   !node->predecessor->triggerCount && !node->neighbors[i]->triggerCount &&
                   node->predecessor->predecessor && node->neighbors[i] != node->predecessor->predecessor) {
            node->neighbors[i]->predecessor = node;
            node->neighbors[i]->searchDepth = depth + 1;
            SearchWaypointPathRecursive(node->neighbors[i], targets, count, 0, lateral + 1, out, depth + 1);
        } else if (node->neighbors[i]->searchHops > node->searchHops + 1) {
            node->neighbors[i]->searchHops = node->searchHops + 1;
            node->neighbors[i]->predecessor = node;
            node->neighbors[i]->searchDepth = depth + 1;
            SearchWaypointPathRecursive(node->neighbors[i], targets, count, forward + 1, 0, out, depth + 1);
        }
    }
    for (i = 0; i < node->linkCount; ++i) {
        CWaypointNode* next = node->links.data[i].target;
        if (next->groundObject && next->groundObject->entityType == Mover::Door &&
            next->frames.data[node->links.data[i].frameIndex].state != Mover::Bottom) continue;
        if (next->searchGeneration != node->searchGeneration) {
            next->searchGeneration = node->searchGeneration;
            next->searchHops = node->searchHops + 1;
            next->searchDepth = depth + 1;
            next->predecessor = node;
            SearchWaypointPathRecursive(next, targets, count, forward + 1, 0, out, depth + 1);
        } else if (next->searchHops > node->searchHops + 1) {
            next->searchHops = node->searchHops + 1;
            next->searchDepth = depth + 1;
            next->predecessor = node;
            SearchWaypointPathRecursive(next, targets, count, forward + 1, 0, out, depth + 1);
        }
    }
    for (i = 0; i < node->frameCount; ++i) {
        if (node->frames.data[i].state == Mover::Bottom) continue;
        for (int j = 0; j < node->frames.data[i].targetCount; ++j) {
            CWaypointNode* next = node->frames.data[i].targets[j];
            if (next->searchGeneration != node->searchGeneration) {
                next->searchGeneration = node->searchGeneration;
                next->searchHops = node->searchHops + 1;
                next->searchDepth = depth + 1;
                next->predecessor = node;
                SearchWaypointPathRecursive(next, targets, count, forward + 1, 0, out, depth + 1);
            } else if (next->searchHops > node->searchHops + 1) {
                next->searchHops = node->searchHops + 1;
                next->searchDepth = depth + 1;
                next->predecessor = node;
                SearchWaypointPathRecursive(next, targets, count, forward + 1, 0, out, depth + 1);
            }
        }
    }
}
