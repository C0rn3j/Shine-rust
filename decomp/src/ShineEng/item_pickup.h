#ifndef SHINE_ENGINE_ITEM_PICKUP_H
#define SHINE_ENGINE_ITEM_PICKUP_H

#include "item_events.h"
#include "rules_profile.h"

static inline bool WrongAssaultTeam(const CEntity* item, const CEntity* picker) {
    return g_serverServices.GameRulesGetCurrentType() == RulesAssault &&
           item->teamNumber && item->teamNumber != picker->teamNumber;
}

inline void CSBaseItemObject::NotifyPickup(CEntity* picker) {
    QueueItemTransfer(this, IdealEvent::ItemTake, picker);
}

#endif
