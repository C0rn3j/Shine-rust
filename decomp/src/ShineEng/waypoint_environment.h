#ifndef SHINE_ENGINE_WAYPOINT_ENVIRONMENT_H
#define SHINE_ENGINE_WAYPOINT_ENVIRONMENT_H

// CWaypointNode::envFlags stores one byte per environment point.
namespace WaypointEnv {
    // The low two bits encode a class. A successful drop probe sets both,
    // as do some object, ladder and item samples without a drop probe.
    enum Flags {
        EdgeLowBit = 0x01,
        EdgeHighBit = 0x02,
        EdgeMask = EdgeLowBit | EdgeHighBit,
        SteerCandidate = 0x04,
        AreaEntity = 0x10,
        Blocked = 0x20,

        // FindValidWorldWaypointOffset returns the direction index (0..3).
        DropPositiveX = 0x00,
        DropNegativeX = 0x40,
        DropPositiveY = 0x80,
        DropNegativeY = 0xc0,
        DropDirectionMask = 0xc0,
        JumpCandidateMask = EdgeMask | DropDirectionMask
    };
}

#endif
