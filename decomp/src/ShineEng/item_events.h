#ifndef SHINE_ENGINE_ITEM_EVENTS_H
#define SHINE_ENGINE_ITEM_EVENTS_H

#include "factories/server_objects.h"
#include "ideal_event_types.h"
#include "world_events.h"

extern "C" CWorldEventHeap g_Ideal_ai_event_heap;

static inline void QueueItemTransfer(CEntity* item, IdealEvent::ItemSubtype action, CEntity* player) {
    IdealEventRecord* event = item->QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_ITEM_ACTION, action, 0.15f, 1, 0, 0, 1024, 256);
    if (event) {
        // A null player leaves the source number and type from QueueEvent intact.
        event->source = player;
        if (player) {
            event->sourceNumber = player->number;
            event->sourceType = player->entityType;
        }
    }
}

#endif
