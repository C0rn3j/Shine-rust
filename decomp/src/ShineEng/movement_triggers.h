#ifndef SHINE_ENGINE_MOVEMENT_TRIGGERS_H
#define SHINE_ENGINE_MOVEMENT_TRIGGERS_H

namespace MovementTrigger {
    enum { UnsetAngle = -1313, DefaultSpeed = 1000 };

    // Teleport, jump pad, push and gravity all exclude these movement types.
    static inline bool IgnoresTrigger(unsigned char type) {
        return type == 0 || type == 1 || type == 2 || type == 7 || type == 9 ||
               type == 11 || type == 12 || type == 13 || type == 14;
    }
}

#endif
