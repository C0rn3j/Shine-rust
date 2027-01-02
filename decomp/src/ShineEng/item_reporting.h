#ifndef SHINE_ENGINE_ITEM_REPORTING_H
#define SHINE_ENGINE_ITEM_REPORTING_H

#include "entity_client.h"
#include "network_schedule.h"
#include "item_defs.h"
#include "item_kinds.h"

// The reference keeps the powerup's itemDef load inside the selected branch on VC6.
static inline void ReportItemPickup(CEntity* player, CItemDef* const& def) {
    if (player->client && player->client->predictItems)
        player->RecordPlayerItemPickupEvent(ITEM_PICKUP, def - g_items);
    else
        player->ServerObjectAddNetworkEvent(ITEM_PICKUP, def - g_items);
}

#endif
