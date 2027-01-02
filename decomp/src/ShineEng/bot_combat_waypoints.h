#ifndef SHINE_ENGINE_BOT_COMBAT_WAYPOINTS_H
#define SHINE_ENGINE_BOT_COMBAT_WAYPOINTS_H

#include "ideal_classes.h"
#include "entity_client.h"
#include "server_waypoints.h"
#include "bot_destinations.h"

extern CReferenceMap g_sBotWaypointGraph;
extern "C" {
extern CEntity** g_ppServer_entities;
extern float g_flServer_game_time;
float ScoreBotItemGoalVariantD(int, CEntity*, CIdealObject*, CEntity*);
}

static __forceinline CWaypointNode* UpdateEnemyWaypoint(CIdealCircumstance* state, CEntity* enemy, float* pos) {
    pos[0] = state->points[0][0];
    pos[1] = state->points[0][1];
    pos[2] = state->points[0][2];
    pos[2] += 30;
    CWaypointNode* target;
    unsigned char environment;
    if ((int)state->lastValue == 1) {
        target = enemy->currentWaypoint;
        environment = enemy->waypointEnvironment;
    } else {
        target = (CWaypointNode*)state->ReadDword(15);
        environment = (unsigned char)state->GetStorageWord0(14);
    }
    target = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        pos, target, target ? target->groundObject : g_ppServer_entities[0], &environment, 0);
    state->WriteDword(15, (unsigned)target);
    state->SetStorageWord0(14, environment);
    return target;
}

static __forceinline int CollectCombatItems(CIdealObjective* goal, CIdealCircumstance** items) {
    CIdealCircumstance* nearby = (CIdealCircumstance*)goal->GetCircumstance("C_Nearst_Items", 0);
    int itemCount = 0;
    if (nearby) {
        for (int j = 0; j < nearby->lastValue; ++j) {
            CEntity* ent = (CEntity*)nearby->ReadDword(j);
            CIdealCircumstance* item = (CIdealCircumstance*)goal->GetCircumstance("C_ItemState", ent);
            if (item && item->ReadFloat(1) <= g_flServer_game_time && item->key &&
                ((CEntity*)item->key)->currentWaypoint)
                items[itemCount++] = item;
        }
    }
    return itemCount;
}

typedef float (__cdecl *CombatItemScorer)(int, CEntity*, CIdealObject*, CEntity*);

static __forceinline void ScoreCombatItems(CIdealObjective* goal, CEntity* bot,
                                           CIdealCircumstance** items, int itemCount,
                                           CombatItemScorer evaluate) {
    for (int i = 0; i < itemCount; ++i) {
        CIdealCircumstance* item = items[i];
        CEntity* ent = (CEntity*)item->key;
        int type = ent->spawnParam;
        float score = evaluate(type, bot, goal, ent);
        if (score > 0) ((CEntity*)item->key)->currentWaypoint->landingScore += score;
    }
}

// Choose the first eligible item at the winning node, regardless of its individual score.
static __forceinline void SelectWaypointItem(CIdealObjective* goal, CWaypointNode* best,
                                             CIdealCircumstance** items, int itemCount) {
    for (int i = 0; i < itemCount; ++i) {
        if (best == ((CEntity*)items[i]->key)->currentWaypoint) {
            goal->moveTo = MOVE_TO_TARGITEM;
            goal->item = (CEntity*)items[i]->key;
            break;
        }
    }
}

#endif
