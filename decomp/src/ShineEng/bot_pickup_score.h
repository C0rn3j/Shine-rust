#ifndef SHINE_ENGINE_BOT_PICKUP_SCORE_H
#define SHINE_ENGINE_BOT_PICKUP_SCORE_H

#include "ideal_object.h"
#include "waypoint_hazards.h"

extern "C" float g_flServer_game_time;

// The original requires a valid item here despite the earlier dropped-item guard.
static inline void AdjustPickupForWaypoint(float& score, CIdealObject* obj, CEntity* item,
                                           double base, double perSecond) {
    CWaypointNode* node = item->currentWaypoint;
    bool hazard = false;
    if (node && HasFirstHurtTrigger(node)) {
        hazard = true;
        score -= item->currentWaypoint->triggers[0]->touchDebounceTime * 800;
    }
    if (item && !hazard) {
        CIdealObject* state = obj->GetCircumstance("C_ItemState", item);
        if (state) {
            float age = g_flServer_game_time - state->ReadFloat(3);
            if (age > 150) age = 150;
            score *= base + age * perSecond;
        }
    }
}

#endif
