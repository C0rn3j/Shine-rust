#ifndef SHINE_ENGINE_WAYPOINT_TARGETS_H
#define SHINE_ENGINE_WAYPOINT_TARGETS_H

#include "server_waypoints.h"

namespace BotMovement {
    // CWaypointTargetDescriptor::flags, independent of the node's envFlags.
    enum DescriptorFlags {
        TriggerPoint = 0x01,
        SkipPolish = 0x08,
        PruneTarget = 0x10,
        BrakeOnArrival = 0x20,
        DetourTarget = SkipPolish | PruneTarget
    };
}

// Points on a moving object follow the waypoint's displacement since sampling.
// Callers apply their own vertical offset after this conversion.
static inline void GetEnvironmentPoint(const CWaypointNode* node, int index, float* out) {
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

// Link and obstacle tests reject candidates in XY before computing Z.
static inline void GetEnvironmentXY(const CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
    } else {
        out[0] = node->envPoints[index][0];
        out[1] = node->envPoints[index][1];
    }
}

#endif
