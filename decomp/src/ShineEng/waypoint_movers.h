#ifndef SHINE_ENGINE_WAYPOINT_MOVERS_H
#define SHINE_ENGINE_WAYPOINT_MOVERS_H

#include "mover_types.h"
#include "server_waypoints.h"
#include "factories/entity.h"

// Nodes and clusters use the same list. Type 83 has no known factory.
static inline bool IsWaypointMover(int type) {
    return type == Mover::Door || type == Mover::Platform || type == Mover::Train ||
           type == Mover::RotatingDoor || type == Mover::RotatingBrush || type == Mover::Crane ||
           type == 83 || type == Mover::Button;
}

static inline void AttachWaypoint(CEntity* mover, WaypointAttachment* child) {
    if (!child) return;
    mover->hasAttachedChildren = 1;
    child->link.InsertAfter(&mover->children);
    child->parent = mover;
}

#endif
