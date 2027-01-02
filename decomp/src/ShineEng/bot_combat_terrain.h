#ifndef SHINE_ENGINE_BOT_COMBAT_TERRAIN_H
#define SHINE_ENGINE_BOT_COMBAT_TERRAIN_H

#include "entity_client.h"
#include "server_waypoints.h"
#include "waypoint_types.h"

extern CReferenceMap g_sBotWaypointGraph;

static inline void ScoreWaterLift(CEntity* bot, CWaypointNode* const& node, double weight) {
    if (bot->inWater > 0 && node->origin[2] > bot->origin[2] + 40) {
        float lift = node->origin[2] - (bot->origin[2] + 40);
        if (lift > 256) lift = 256;
        node->landingScore += lift * weight;
    }
}

static inline void ScoreWaterExit(CEntity* bot, CWaypointNode* const& node, double weight) {
    ScoreWaterLift(bot, node, weight);
    if (node->hasWater) node->landingScore -= 450;
    if (node->poiType == BotMovement::Ladder) node->landingScore -= 1000;
}

static inline void ScoreRelativeHeight(CEntity* bot, CWaypointNode* const& node) {
    float height = (node->origin[2] - bot->origin[2]) * 0.3;
    if (height > 512) height = 512;
    else if (height < -512) height = -512;
    node->landingScore += height;
}

static __forceinline void EnsureCombatWaypoint(CEntity* bot) {
    if (!bot->currentWaypoint) {
        float where[3];
        where[2] = bot->origin[2] + 30;
        where[0] = bot->origin[0];
        where[1] = bot->origin[1];
        bot->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(where);
    }
}

#endif
