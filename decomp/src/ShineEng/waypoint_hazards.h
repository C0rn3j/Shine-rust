#ifndef SHINE_ENGINE_WAYPOINT_HAZARDS_H
#define SHINE_ENGINE_WAYPOINT_HAZARDS_H

#include "server_waypoints.h"
#include "factories/entity.h"
#include "waypoint_triggers.h"

// The mask covers all attached triggers. Item scoring also checks slot zero.
static inline bool HasFirstHurtTrigger(const CWaypointNode* node) {
    return (node->contents & WP_TRIGGER_HURT) && node->triggerCount && node->triggers[0] &&
           IsHurtTriggerName(node->triggers[0]->className);
}

// These callbacks test the trigger count before the mask.
static inline bool IsHazardousWaypoint(const CWaypointNode* node, float limit) {
    return node->triggerCount > 0 && (node->contents & WP_TRIGGER_HURT) && node->triggers[0] &&
           IsHurtTriggerName(node->triggers[0]->className) && node->triggers[0]->touchDebounceTime > limit;
}

#endif
