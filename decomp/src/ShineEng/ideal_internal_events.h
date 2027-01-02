#ifndef SHINE_ENGINE_IDEAL_INTERNAL_EVENTS_H
#define SHINE_ENGINE_IDEAL_INTERNAL_EVENTS_H

#include "ideal_event_types.h"

namespace IdealEvent {
    enum InternalSubtype {
        ChildCompleted = 0, UnderAttack = 1, EnemyAttacked = 2,
        NeedToMove = 3, EnemyVisible = 4, EnemyNearby = 5
    };
}

#endif
