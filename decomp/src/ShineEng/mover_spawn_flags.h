#ifndef SHINE_ENGINE_MOVER_SPAWN_FLAGS_H
#define SHINE_ENGINE_MOVER_SPAWN_FLAGS_H

namespace Mover {
    // Doors and rotating doors share the use, blocked and endpoint callbacks.
    enum DoorFlags {
        StartOpen = 1, Crusher = 4, NoMonster = 8, ToggleDoor = 32,
        FireOnOpened = 0x1000, FireOnClosed = 0x2000,
        FireOnOpening = 0x4000, FireOnClosing = 0x8000
    };

    // The rotation axis bits differ from func_rotating.
    enum RotatingDoorFlags { ReverseDoor = 2, DoorRoll = 64, DoorPitch = 128 };
    enum TrainFlags { TrainOn = 1, ToggleTrain = 2 };
}

#endif
