#ifndef SHINE_ENGINE_BOT_FIGHTING_MODES_H
#define SHINE_ENGINE_BOT_FIGHTING_MODES_H

#include "ideal_classes.h"
#include "ideal_operation_types.h"
#include "ideal_internal_events.h"
#include "entity_client.h"
#include "ai_weapon_callbacks.h"
#include "weapon_ids.h"

extern "C" {
extern float g_flServer_game_time;
unsigned __cdecl strlen(const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}
#pragma intrinsic(strlen)

// Combat startup stops on allocation failure. Return from the enclosing check
// so the caller does not queue any later modes or the firing operation.
#define CHECK_OFFER(mode, weapon, scoreValue)                                                              \
    {                                                                                                      \
        if (scoreValue != -1000) {                                                                         \
            CIdealObject* sentence = goal->GetSentence("S_New" #mode);                                     \
            if (sentence) {                                                                                \
                CIdealOperationEntry* op = goal->world->CreateIdealOperationEntry(                         \
                    0, sentence, goal, IdealOp::BestNonnegative, goal->enemy, 0, weapon, (int)"OB_Fighting" #mode, 0);  \
                if (!op) {                                                                                 \
                    procedure->result = 0;                                                                 \
                    return;                                                                                \
                }                                                                                          \
                op->score = (float)scoreValue;                                                             \
                op->child.InsertAfter(&group->child);                                                      \
            }                                                                                              \
        }                                                                                                  \
    }

// Child completion and initial target selection continue after a failed allocation.
static inline void OfferFightingMode(CIdealObjective* goal, CIdealOperationEntry* group, char* sentenceName,
                                     char* objectiveName, const int& weapon, const int& score) {
    if (score != -1000) {
        CIdealObject* sentence = goal->GetSentence(sentenceName);
        if (sentence) {
            CIdealOperationEntry* op = goal->world->CreateIdealOperationEntry(
                0, sentence, goal, IdealOp::BestNonnegative, goal->enemy, 0, weapon, (int)objectiveName, 0);
            if (op) {
                op->score = (float)score;
                op->child.InsertAfter(&group->child);
            }
        }
    }
}

enum FightingTargetSetup {
    InsertGroup, CheckGroupBeforeInsert, ValidateEnemyAfterInsert
};

static __forceinline void OfferFightingModes(CIdealObjective* goal, WeaponEvaluator evaluate,
                                             FightingTargetSetup setup) {
    int duel, pros, evas, duelScore, prosScore, evasScore;
    evaluate(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    CIdealOperationEntry* group = goal->world->CreateIdealOperationEntry(
        0, 0, 0, IdealOp::BestNonnegative, 0, 0, 0, 0, 0);
    if (setup == CheckGroupBeforeInsert && !group) return;
    group->world.InsertAfter(&goal->world->pendingOps);
    if (setup == ValidateEnemyAfterInsert) goal->ValidateEnemy();
    OfferFightingMode(goal, group, "S_NewDuel", "OB_FightingDuel", duel, duelScore);
    OfferFightingMode(goal, group, "S_NewPros", "OB_FightingPros", pros, prosScore);
    OfferFightingMode(goal, group, "S_NewEvas", "OB_FightingEvas", evas, evasScore);
}

static __forceinline void CheckFightingChild(CIdealObjective* goal, IdealEventRecord* event,
                                             WeaponEvaluator evaluate) {
    if (!event) return;
    CIdealObject* child = (CIdealObject*)event->extraData;
    if (!child || child->type != IdealKind::Objective) return;
    if (_stricmp(child->name, "OB_FightingEvas") && _stricmp(child->name, "OB_FightingDuel") &&
        _stricmp(child->name, "OB_FightingPros")) {
        int len = strlen(child->name);
        if (len > 5) _stricmp(child->name + len - 5, "_Fire");
        return;
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    evaluate(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    int reason = event->param;
    char* name = child->name;
    if (reason == 1 || reason == 2 || reason == 6) {
        goal->deleted = 1;
        return;
    }
    if (reason == 11) {
        goal->SetStorageDword(1, (int)(g_flServer_game_time * 4));
        return;
    }
    if (reason == 7) {
        if (!_stricmp(name, "OB_FightingEvas")) {
            goal->deleted = 1;
            return;
        }
    } else if (reason != 5 && reason != 8 && reason != 9 && name) {
        if (!_stricmp(name, "OB_FightingDuel")) {
            duel = WEAPON_PISTOL;
            duelScore = -1000;
        } else if (!_stricmp(name, "OB_FightingPros")) {
            pros = WEAPON_PISTOL;
            prosScore = -1000;
        } else {
            evas = WEAPON_PISTOL;
            evasScore = -1000;
        }
    }
    goal->ValidateEnemy();
    if (goal->enemy) {
        CIdealCircumstance* state =
            (CIdealCircumstance*)goal->GetCircumstance("C_EnemyState", goal->enemy);
        if (state && state->key && (int)state->lastValue == 0) duelScore = evasScore = -1000;
    }
    CIdealOperationEntry* group = goal->world->CreateIdealOperationEntry(
        0, 0, 0, IdealOp::BestNonnegative, 0, 0, 0, 0, 0);
    if (!group) return;
    group->world.InsertAfter(&goal->world->pendingOps);
    OfferFightingMode(goal, group, "S_NewDuel", "OB_FightingDuel", duel, duelScore);
    OfferFightingMode(goal, group, "S_NewPros", "OB_FightingPros", pros, prosScore);
    OfferFightingMode(goal, group, "S_NewEvas", "OB_FightingEvas", evas, evasScore);
}

static __forceinline void HandleFightingEvent(CIdealObject* obj, IdealEventRecord* event,
                                              WeaponEvaluator evaluate, bool requireSource = true) {
    CEntity* owner = obj->world->owner;
    if (!event) return;
    switch (event->type) {
    case AI_EVT_INTERNAL:
        if (event->subtype == IdealEvent::NeedToMove || event->subtype == IdealEvent::UnderAttack ||
            event->subtype == IdealEvent::EnemyVisible || event->subtype == IdealEvent::EnemyNearby) {
            if (obj->nextThink - g_flServer_game_time > 0.1)
                obj->ScheduleNextThink(g_flServer_game_time);
            else if (obj->nextThink + 1 < g_flServer_game_time)
                obj->ScheduleNextThink(g_flServer_game_time);
        }
        break;
    case AI_EVT_ITEM_ACTION:
        if ((!requireSource || event->source) && event->source == owner &&
            event->subtype == IdealEvent::ItemTake)
            SelectBotFightingWeapon((CIdealObjective*)obj, evaluate);
        break;
    }
}

#endif
