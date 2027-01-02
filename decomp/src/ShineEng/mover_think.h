#ifndef SHINE_ENGINE_MOVER_THINK_H
#define SHINE_ENGINE_MOVER_THINK_H

namespace Mover {
    // DispatchMoverPendingState copies moveDone into thinkFunctionId.
    // Each mover class handles its own subset of these IDs.
    enum ThinkId {
        Idle = 0,
        ComputeDuration = 1,
        StartAngularMove = 4,
        UpdateAngularVelocity = 5,
        FinishAngularMove = 6,
        CheckStepThreshold = 7,
        ScheduleMotion = 9,
        FinishLinearMove = 10,
        UpdateVelocity = 11,
        Decelerate = 12,
        Accelerate = 13,

        PlatformOpened = 14,
        PlatformClosed = 15,
        OpenPlatform = 16,
        ClosePlatform = 17,

        FindFirstCorner = 40,
        ReachedCorner = 41,
        AdvanceToCorner = 42,

        ButtonReturned = 50,
        ReturnButton = 51,
        ButtonPressed = 52,

        CreateDoorTrigger = 100,
        DoorOpened = 101,
        DoorClosed = 102,
        CloseDoor = 103
    };
}

#endif
