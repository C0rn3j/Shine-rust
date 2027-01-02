#ifndef SHINE_ENGINE_ITEM_PICKUP_H
#define SHINE_ENGINE_ITEM_PICKUP_H

#include "factories/server_objects.h"
#include "ideal_event_types.h"
#include "rules_profile.h"

extern "C" CWorldEventHeap g_Ideal_ai_event_heap;

static inline bool WrongAssaultTeam(const CEntity* item, const CEntity* picker) {
    return g_serverServices.GameRulesGetCurrentType() == RulesAssault &&
           item->teamNumber && item->teamNumber != picker->teamNumber;
}

inline void CSBaseItemObject::NotifyPickup(CEntity* picker) {
    IdealEventRecord* event = QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_ITEM_ACTION, IdealEvent::ItemTake, 0.15f, 1, 0, 0, 1024, 256);
    if (event) {
        // A null picker leaves the source number and type from QueueEvent intact.
        event->source = picker;
        if (picker) {
            event->sourceNumber = picker->number;
            event->sourceType = picker->entityType;
        }
    }
}

#endif
