#ifndef SHINE_ENGINE_CRANE_H
#define SHINE_ENGINE_CRANE_H

namespace Crane {
    // The crane dispatches moveState directly, independently of Mover::ThinkId.
    enum State {
        SelectPickup = 0,
        FollowPickupPath = 2,
        StartPickupApproach = 3,
        ApproachPickup = 4,
        LowerForPickup = 5,
        AttachBox = 6,
        BeginLoadedLift = 7,
        LiftLoaded = 8,
        ReturnLoadedToCorner = 9,

        SelectDelivery = 12,
        FollowDeliveryPath = 13,
        StartDeliveryApproach = 14,
        ApproachDelivery = 15,
        LowerForDelivery = 16,
        ReleaseBox = 17,
        BeginEmptyLift = 18,
        LiftEmpty = 19,
        ReturnEmptyToCorner = 20
    };

    // Indices into the speed_free, speed_tp*, speed_full and speed_ap* map fields.
    enum SpeedSlot {
        Free = 0, TP1 = 1, TP2 = 2, TP5 = 5, TP6 = 6,
        Full = 10, AP1 = 11, AP2 = 12, AP6 = 16, AP7 = 17
    };
    enum SpawnFlag { Active = 1, Toggle = 2 };
    enum MoveMode { ThroughCorner = 0, StopAtTarget = 1 };
    enum MoveResult { Reversed = -1, Arrived = 0, InTransit = 1, FinalStep = 2 };
}

#endif
