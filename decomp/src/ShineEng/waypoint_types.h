#ifndef SHINE_ENGINE_WAYPOINT_TYPES_H
#define SHINE_ENGINE_WAYPOINT_TYPES_H

namespace BotMovement {
    // CWaypointNode::poiType. A teleport destination can also reuse an
    // existing node, in which case its original type stays unchanged.
    enum WaypointType {
        DefaultWaypoint = 6, Ladder = 7, ItemPickup = 8, TeleportDestination = 9
    };
}

#endif
