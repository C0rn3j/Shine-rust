#ifndef SHINE_ENGINE_MOVER_TYPES_H
#define SHINE_ENGINE_MOVER_TYPES_H

namespace Mover {
    // Entity types registered by the CS_MGM_* factories.
    enum EntityType {
        Door = 77, Platform = 78, Train = 79, RotatingDoor = 80,
        RotatingBrush = 81, Crane = 82, Button = 85
    };

    // Top and Bottom are logical endpoints, even for horizontal doors.
    // The crane has its own state machine.
    enum State { Top = 0, Bottom = 1, MovingUp = 2, MovingDown = 3, TrainLinking = 10 };

    // func_rotating selects a component of the angular velocity vector.
    enum RotatingBrushFlags { Roll = 4, Pitch = 8 };
}

#endif
