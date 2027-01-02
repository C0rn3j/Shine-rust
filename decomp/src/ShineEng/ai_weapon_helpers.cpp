#include "ai_weapon_helpers.h"
#include "ideal_operation_types.h"
#include "ideal_internal_events.h"
#include "bot_inventory.h"
#include "item_types.h"
#include "ideal_path_controls.h"
#include "waypoint_types.h"
#include "waypoint_environment.h"
#include "bot_path.h"
#include "guard.h"
#include "server_trace.h"
#include "server_services.h"
#include "waypoint_targets.h"
#include "waypoint_triggers.h"
#include "waypoint_ranges.h"

extern "C" {
extern NetworkCvar g_cvar_sv_gravity, g_cvar_pl_maxspeed;
__declspec(dllimport) int __cdecl rand();
double __cdecl sqrt(double);
int __cdecl abs(int);
unsigned __cdecl strlen(const char*);
IdealFloatSpec g_autorunFloats[] = {{"LAST_EVENT_TIME", 0, 0}, {0}};
IdealFloatSpec g_polishFloats[] = {{"PolishQuality", 1, 0}, {0}};
}
#pragma intrinsic(fabs, strlen, sqrt, abs)

extern int g_nWaypoint_search_gen;

// The navigation state follows the input owner at world + 0xe8c.
struct WorldNavigation {
    char prefix[0xe8c];
    CNavPathState path;
};
static inline CNavPathState& Path(CIdealWorld* world) {
    return ((WorldNavigation*)world)->path;
}

void AICallback_Respawn_Check(CIdealObjective* obj, int, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_Respawn_Check") {
        CEntity* bot = obj->world->owner;
        if (bot->health <= 0)
            bot->QueueEvent(&obj->world->eventHeap, 6, 0, 0.2f, 1, 2, 0, 1024, 256);
        obj->moveTo = MOVE_TO_NONE;
        ((CIdealProcedure*)out)->result = 0;
    } SHINE_UNGUARD
}

void AICallback_GetItems_Check(CIdealObjective* obj, int, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_GetItems_Check") {
        CEntity* bot = obj->world->owner;
        if (bot->health >= 1 && bot->health < bot->maxHealth * 0.75 &&
            bot->playerState && bot->playerState->autoHealActive) {
            unsigned organs = bot->GetEntityOrganStateFlags();
            unsigned mask = 0;
            for (int i = 0; i <= 3; ++i) mask = (mask | 4) << 3;
            if (bot->health < bot->maxHealth * 0.5 || (organs & mask)) {
                CIdealObject* use = obj->GetSentence("S_UseMedipack");
                if (use) {
                    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                        0, use, 0, IdealOp::Direct, 0, 0, 0, 0, 0);
                    if (op) {
                        op->score = 1;
                        op->target = 0;
                        op->child.InsertAfter(&obj->world->pendingOps);
                    }
                }
            }
        }
        ((CIdealProcedure*)out)->result = 0;
    } SHINE_UNGUARD
}

bool CheckEntityNeedsItemOrAmmo(int itemType, CEntity* bot) {
    CPlayerState* ps = bot->playerState;
    switch (itemType) {
    case Item::MedicalPack:
        if (bot->health > 90 && ps->autoHealActive) return false;
        break;
    case Item::SmallHealth: case Item::Health: case Item::LargeHealth:
        if (bot->health > 95) return false;
        break;
    case Item::MegaHealth:
        if (bot->health > 180) return false;
        break;
    case Item::Bullets: if (ps->ammo[Ammo::Bullets] > 190.0) return false; break;
    case Item::Shells: if (ps->ammo[Ammo::Shells] > 47.5) return false; break;
    case Item::Rockets: if (ps->ammo[Ammo::Rockets] > 47.5) return false; break;
    case Item::Grenades: if (ps->ammo[Ammo::Grenades] > 51.3) return false; break;
    case Item::Cells: if (ps->ammo[Ammo::Cells] > 190.0) return false; break;
    case Item::Slugs: if (ps->ammo[Ammo::Slugs] > 28.5) return false; break;
    case Item::ElektraAmmo: if (ps->ammo[Ammo::Elektra] > 190.0) return false; break;
    // The first four weapon checks fall through in this order.
    case Item::HyperBlaster:
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 200)) return false;
    case Item::Supersonic:
        if (HasWeaponAndAmmo(ps, WeaponBit::Supersonic, Ammo::Cells, 200)) return false;
    case Item::MachineGun:
        if (HasWeaponAndAmmo(ps, WeaponBit::MachineGun, Ammo::Bullets, 200)) return false;
    case Item::Elektra:
        if (HasWeaponAndAmmo(ps, WeaponBit::Elektra, Ammo::Elektra, 200)) return false;
    case Item::Shotgun:
        if (HasWeaponAndAmmo(ps, WeaponBit::Shotgun, Ammo::Shells, 50)) return false;
        break;
    case Item::GrenadeLauncher:
        if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 54)) return false;
        break;
    case Item::RocketLauncher:
        if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 50)) return false;
        break;
    case Item::Railgun:
        if (HasWeaponAndAmmo(ps, WeaponBit::Rifle, Ammo::Slugs, 30)) return false;
        break;
    case Item::CombatArmor: case Item::BodyArmor:
        if (ps->stats[Stat::Armor] > 180) return false;
        break;
    }
    return true;
}

CWaypointNode* GetBotItemSlotStorageDword(int slot, CIdealObject* state) {
    if (!state || slot < 0 || slot >= 7) return 0;
    return (CWaypointNode*)state->ReadDword(slot + 5);
}

void RecordBotItemSlotStorageEntry(CWaypointNode* node, CIdealObject* state) {
    if (!node || !state) return;
    int cursor = (signed char)state->GetStorageByte(4, 1);
    int count = (signed char)state->GetStorageByte(4, 0);
    for (int i = 0; i < count; ++i)
        if (node == GetBotItemSlotStorageDword(i, state)) return;
    ++cursor;
    if (count < cursor) state->SetStorageByte(4, 0, cursor);
    if (cursor >= 7) cursor = 0;
    state->WriteDword(cursor + 5, (unsigned)node);
    state->SetStorageByte(4, 1, cursor);
}

void AICallback_TakeItem_Think(CIdealObjective* obj) {
    obj->GetCircumstance("C_Nearst_Items", 0);
    CEntity* bot = obj->world->owner;
    if (!Path(obj->world).stuck && Path(obj->world).creationTime - g_flServer_game_time < 0.2 &&
        obj && obj->item) {
        CIdealObject* state = obj->GetCircumstance("C_ItemState", obj->item);
        if (state && state->key && ((CEntity*)state->key)->currentWaypoint) {
            int cursor = (signed char)state->GetStorageByte(4, 1);
            CWaypointNode* last = GetBotItemSlotStorageDword(cursor, state);
            if (bot->currentWaypoint && bot->currentWaypoint != last)
                RecordBotItemSlotStorageEntry(bot->currentWaypoint, state);
        }
    }
    obj->nextThink = g_flServer_game_time + 1;
}

void AICallback_FindItem_GetTargetsFild(CIdealObjective* obj) {
    obj->ScheduleNextThink(g_flServer_game_time);
}

void AICallback_FindItem_CheckChild(CIdealObject* obj, CIdealObject* child) {
    SHINE_GUARD("AIF_OBJ_FindItem_CheckChild") {
        if (child && child->thinkList.next && ((CIdealObject*)child->thinkList.next)->type == IdealKind::Objective)
            obj->ScheduleNextThink(g_flServer_game_time + 0.2);
    } SHINE_UNGUARD
}

void AICallback_Fighting_Event_Entry(CIdealObjective* obj, void* event, void* out) {
    SHINE_GUARD("AIF_OBJ_Fighting_Event_Entry") {
        IdealEventRecord* e = (IdealEventRecord*)event;
        if (!e) return;
        obj->ValidateEnemy();
        switch (e->type) {
        case AI_EVT_KILL:
            if (e->target && e->target == obj->enemy) {
                ((CIdealProcedure*)out)->result = 0;
                obj->deleted = 1;
            }
            break;
        case AI_EVT_INTERNAL:
            switch (e->subtype) {
            case IdealEvent::UnderAttack: case IdealEvent::EnemyVisible:
                if (e->target && e->target == obj->enemy)
                    obj->SetStorageDword(1, (int)(g_flServer_game_time * 10 - 100));
            }
        }
    } SHINE_UNGUARD
}

void AICallback_OriginControl_Check(CIdealObject* obj, void* context, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_OriginControl_Check") {
        CIdealWorld* world = obj->world;
        CIdealObjective* main;
        if ((world->motionFlags & BotMovement::Airborne) && (main = world->mainObjective) &&
            ((main->getTargets && !main->moveTo) || Path(world).stuck)) {
            double gravity = g_cvar_sv_gravity.numericValue;
            if (fabs(world->owner->velocity[2]) > gravity * 0.3 && _stricmp(main->name, "OB_Landing")) {
                CIdealObject* landing = obj->GetSentence("S_Landing");
                if (landing) {
                    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                        context, landing, 0, IdealOp::Direct, 0, 0, 0, 0, 0);
                    if (op) {
                        op->score = 300;
                        op->child.InsertAfter(&obj->world->pendingOps);
                    }
                }
            }
        }
        ((CIdealProcedure*)out)->result = 0;
    } SHINE_UNGUARD
}

#define FAIL_CHECK(reason) do { result->result = 1; result->text = reason; return; } while (0)

void AICallback_Landing_Check(CIdealObjective* obj, void*, CIdealObject* out) {
    CIdealProcedure* result = (CIdealProcedure*)out;
    if (obj->world->owner->health <= 0) FAIL_CHECK("BOT_DIE");
    if (g_flServer_game_time > obj->time) FAIL_CHECK("TIME_OUT");
    if (obj->world->mainObjective != obj) FAIL_CHECK("NOT_MAIN");
    if (!(obj->world->motionFlags & BotMovement::Airborne)) FAIL_CHECK("NOT_FLY");
    RequestPathFollowing(obj);
    obj->moveTo = MOVE_TO_RPOINT;
}

void AICallback_Walk_Check(CIdealObjective* obj, int, CIdealObject* out) {
    CIdealProcedure* result = (CIdealProcedure*)out;
    CEntity* bot = obj->world->owner;
    if (bot->health <= 0) FAIL_CHECK("BOT_DIE");
    if (g_flServer_game_time > obj->time) FAIL_CHECK("TIME_OUT");
    if (obj->world->mainObjective != obj) FAIL_CHECK("NOT_MAIN");
    float point[3];
    point[0] = bot->origin[0];
    point[1] = bot->origin[1];
    point[2] = bot->origin[2] + 30;
    if (!Path(obj->world).stuck && obj->waypoint &&
        NearPoint(obj->waypoint->origin, point, 80)) FAIL_CHECK("AT_TARGET_POI");
    result->result = 0;
    RequestPathFollowing(obj, true);
    obj->moveTo = MOVE_TO_RPOINT;
}

#define ADD_STYLE(sentenceName, goal, weapon, weight) \
    if (weight != -1000) { \
        CIdealObject* sentence = obj->GetSentence(sentenceName); \
        if (sentence) { \
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry( \
                0, sentence, obj, IdealOp::BestNonnegative, obj->enemy, 0, weapon, (int)goal, 0); \
            if (op) { \
                op->score = (float)weight; \
                op->child.InsertAfter(&group->child); \
            } \
        } \
    }

void AICallback_Fighting_Check(CIdealObjective* obj, int, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_Fighting_Check") {
        int duel, pros, evas, duelScore, prosScore, evasScore;
        CEntity* owner = obj->world->owner;
        if (owner->health <= 0 || !obj->enemy) {
            ((CIdealProcedure*)out)->result = -1;
            ((CIdealProcedure*)out)->text = "BOT_DIE_OR_NULL_ENEMY";
            return;
        }
        obj->ValidateEnemy();
        CEntity* enemy = obj->enemy;
        owner->enemy = enemy;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) {
            ((CIdealProcedure*)out)->result = -1;
            ((CIdealProcedure*)out)->text = "NO_ENEMY_Circumstance!";
            return;
        }
        if (state->ReadFloat(6) < 1) {
            ((CIdealProcedure*)out)->result = -1;
            ((CIdealProcedure*)out)->text = "ENEMY_DIE!!!";
            return;
        }
        if (g_flServer_game_time > obj->time) {
            ((CIdealProcedure*)out)->result = 5;
            ((CIdealProcedure*)out)->text = "FIGHTING_END_TIME_OUT";
            return;
        }
        if (g_serverServices.GameRulesGetCurrentType() >= 3 && owner->teamNumber == enemy->teamNumber) {
            ((CIdealProcedure*)out)->result = 14;
            ((CIdealProcedure*)out)->text = "FIGHTING_END_ENEMY_IS_NOT_ENEMY";
            return;
        }
        if (state->ReadFloat(11) + 30 < g_flServer_game_time) {
            ((CIdealProcedure*)out)->result = 15;
            ((CIdealProcedure*)out)->text = "FIGHTING_END_ENEMY_LOST";
            return;
        }
        bool dueling = false, evading = false, pursuing = false, firing = false;
        CIdealObjective* main = obj->world->mainObjective;
        if (main->parentGoal == obj) {
            if (!_stricmp(main->name, "OB_FightingEvas")) evading = true;
            else if (!_stricmp(main->name, "OB_FightingDuel")) dueling = true;
            else if (!_stricmp(main->name, "OB_FightingPros")) pursuing = true;
        }
        ShineIntrusiveLink* head = &obj->world->buckets[IdealKind::Objective];
        for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
            CIdealObjective* goal = (CIdealObjective*)((char*)p - 0x20);
            if (goal != obj->world->mainObjective && goal->parentGoal == obj) {
                int len = strlen(goal->name);
                if (len > 5 && !_stricmp(goal->name + len - 5, "_Fire")) {
                    firing = true;
                    break;
                }
            }
        }
        int visible = (int)state->lastValue;
        bool choose = false, shoot = false;
        if (!dueling && !evading && !pursuing && !firing) choose = true;
        else if (visible == 1 && (dueling || evading || pursuing) && !firing) shoot = true;
        else {
            double wait = (int)obj->GetStorageDword(1) * 0.1 + 2.0;
            if (g_flServer_game_time > wait && !dueling && !evading && !pursuing)
                choose = true;
            else if (visible == 1 && !firing) shoot = true;
        }
        if (choose || shoot) {
            EvaluateBotFightingWeaponScores(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
            if (choose) {
                obj->SetStorageDword(1, (int)(g_flServer_game_time * 10));
                CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(
                    0, 0, 0, IdealOp::BestNonnegative, 0, 0, 0, 0, 0);
                if (!group) goto done;
                group->world.InsertAfter(&obj->world->pendingOps);
                ADD_STYLE("S_NewDuel", "OB_FightingDuel", duel, duelScore)
                ADD_STYLE("S_NewPros", "OB_FightingPros", pros, prosScore)
                ADD_STYLE("S_NewEvas", "OB_FightingEvas", evas, evasScore)
                CIdealObject* sentence = obj->GetSentence("S_DuringSooting");
                if (sentence) {
                    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                        0, sentence, obj, IdealOp::BestNonnegative, obj->enemy, 0, duel, 0, 0);
                    if (!op) goto done;
                    op->score = 100;
                    op->child.InsertAfter(&group->child);
                }
            } else if (shoot) {
                CIdealObject* sentence = obj->GetSentence("S_DuringSooting");
                if (sentence) {
                    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                        0, sentence, obj, IdealOp::Direct, obj->enemy, 0, duel, 0, 0);
                    if (!op) goto done;
                    op->score = 100;
                    if (evading) op->args[1] = evas;
                    else if (pursuing) op->args[1] = pros;
                    op->world.InsertAfter(&obj->world->pendingOps);
                }
            }
        }
    done:
        ((CIdealProcedure*)out)->result = 0;
    } SHINE_UNGUARD
}

void AICallback_Fighting_Control_Check(CIdealObject* obj, void*, void* out) {
    if (obj->queue.next == &obj->queue || obj->nextThink + 1 < g_flServer_game_time)
        obj->ScheduleNextThink(g_flServer_game_time);
    ((CIdealProcedure*)out)->result = 0;
}

void AICallback_Fighting_Control_event_entry(CIdealObject* obj, void* event) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_event_entry") {
        CEntity* bot = obj->world->owner;
        IdealEventRecord* e = (IdealEventRecord*)event;
        if (!e) return;
        switch (e->type) {
        case AI_EVT_INTERNAL:
            if ((e->subtype == IdealEvent::NeedToMove || e->subtype == IdealEvent::UnderAttack ||
                 e->subtype == IdealEvent::EnemyVisible || e->subtype == IdealEvent::EnemyNearby) &&
                obj->nextThink - g_flServer_game_time > 0.1)
                obj->ScheduleNextThink(g_flServer_game_time);
            break;
        case AI_EVT_ITEM_ACTION:
            if (e->source && e->source == bot && e->subtype == IdealEvent::ItemTake)
                SelectBotFightingWeapon((CIdealObjective*)obj, EvaluateBotFightingWeaponScores);
            break;
        }
    } SHINE_UNGUARD
}

void AICallback_LowFighting_CheckChild(CIdealObject* obj, void*, void*) {
    SHINE_GUARD("LowFighting_CheckChild") {
        if (obj) {
            obj->SetStorageDword(2, 0);
            obj->SetStorageDword(3, 0);
        }
    } SHINE_UNGUARD
}

void AICallback_GoKuda_Nito_Autorun(CIdealObject* obj, void*, CIdealObject* timer) {
    SHINE_GUARD("GoKuda_Nito_Autorun") {
        if (timer->GetIndexedFloat(0) < g_flServer_game_time) {
            obj->world->owner->QueueEvent(&obj->world->eventHeap, 27, 3, 0.19f, 1, 2, 0, 1024, 256);
            timer->SetIndexedFloat(0, g_flServer_game_time);
        }
    } SHINE_UNGUARD
}

void AICallback_GoKuda_Nito_Autorun_Init(CIdealObject* obj) {
    obj->BuildIndexedFloatTable(g_autorunFloats);
}

void AICallback_Swimming_Think(CIdealObject* obj) {
    SHINE_GUARD("AIF_OBJ_Swimming_Think") {
        obj->nextThink = g_flServer_game_time + 0.1;
        CEntity* bot = obj->world->owner;
        if (!bot->playerState) return;
        obj->SetStorageDword(0, 0);
        int level = bot->inWater;
        if (level < 3 || bot->playerState->airFinishedTime < g_flServer_game_time + 2.0 || !obj)
            return;
        obj->SetStorageDword(0, 1);
        CIdealWorld* world = obj->world;
        WorldNavigation* nav = (WorldNavigation*)world;
        if (nav->path.stuck || !world->mainObjective->moveTo ||
            (!NearPoint(bot->origin, world->mainObjective->point, 128) &&
             (nav->path.direct || (nav->path.targets[nav->path.cursor].node->poiType != BotMovement::Ladder &&
                                   !nav->path.targets[nav->path.cursor].type)))) {
            if (!bot->currentWaypoint || bot->currentWaypoint->navFlags)
                world->actionButtons |= BotMovement::JumpButton;
        }
    } SHINE_UNGUARD
}

void AICallback_Polish_Init(CIdealObject* obj) {
    if (obj) obj->BuildIndexedFloatTable(g_polishFloats);
}

static inline void EnemyEvent(CIdealObject* obj, CEntity* bot, CEntity* enemy, int subtype, float weight) {
    IdealEventRecord* e = bot->QueueEvent(&obj->world->eventHeap, 27, subtype, 0.2f, weight, 2, 0, 1024, 256);
    if (e) {
        e->target = enemy;
        e->targetNumber = enemy->number;
        e->targetType = enemy->entityType;
    }
}

void AICallback_EnemyTracking_Check(CIdealObject* obj, void*, void* out) {
    SHINE_GUARD("AIF_OBJ_EnemyTracking_Check") {
        CEntity* bot = obj->world->owner;
        CIdealCircumstance* list = (CIdealCircumstance*)obj->GetCircumstance("C_Nearst_Enemy", 0);
        if (list && list->lastValue > 0) {
            for (int i = 0; i < list->lastValue; ++i) {
                CEntity* enemy = (CEntity*)list->ReadDword(i);
                if (!enemy) continue;
                CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
                if (!state || !state->key) continue;
                CEntity* attached = g_ppServer_entities[state->entityIndex];
                if (!attached || attached->uniqueId != state->attachedId || attached->removedOrInvalid)
                    state->key = 0;
                if (!state->key) continue;
                int visible = (int)state->lastValue;
                int previous = (short)state->GetStorageWord1(14);
                if (visible == 1) {
                    if (!previous && !obj->world->debugSubindex)
                        EnemyEvent(obj, bot, enemy, 4, 0.1f);
                    if (!obj->world->debugSubindex) {
                        float point[3];
                        point[0] = state->points[0][0];
                        point[1] = state->points[0][1];
                        point[2] = state->points[0][2];
                        if (NearPoint(point, bot->origin, 256))
                            EnemyEvent(obj, bot, enemy, 5, 0.08f);
                    }
                }
            }
        }
        ((CIdealProcedure*)out)->result = 0;
    } SHINE_UNGUARD
}

#define QUEUE_STYLES \
    CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry( \
        0, 0, 0, IdealOp::BestNonnegative, 0, 0, 0, 0, 0); \
    if (group) { \
        group->world.InsertAfter(&obj->world->pendingOps); \
        ADD_STYLE("S_NewDuel", "OB_FightingDuel", duel, duelScore) \
        ADD_STYLE("S_NewPros", "OB_FightingPros", pros, prosScore) \
        ADD_STYLE("S_NewEvas", "OB_FightingEvas", evas, evasScore) \
    }

void AICallback_Fighting_GetTargetsFild(CIdealObjective* obj) {
    SHINE_GUARD("AIF_OBJ_Fighting_GetTargetsFild") {
        int duel, pros, evas, duelScore, prosScore, evasScore;
        EvaluateBotFightingWeaponScores(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
        QUEUE_STYLES
    } SHINE_UNGUARD
}

void AICallback_Fighting_CheckChild(CIdealObjective* obj, void* event, void*) {
    SHINE_GUARD("AIF_OBJ_Fighting_CheckChild") {
        CIdealObject* status = (CIdealObject*)event;
        if (!status) return;
        CIdealObject* child = (CIdealObject*)status->thinkList.next;
        if (!child || child->type != IdealKind::Objective) return;
        if (_stricmp(child->name, "OB_FightingEvas") && _stricmp(child->name, "OB_FightingDuel") &&
            _stricmp(child->name, "OB_FightingPros")) {
            int len = strlen(child->name);
            // The original calls the comparison even though it ignores the result.
            if (len > 5) _stricmp(child->name + len - 5, "_Fire");
            return;
        }
        int duel, pros, evas, duelScore, prosScore, evasScore;
        EvaluateBotFightingWeaponScores(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
        char* name = child->name;
        int reason = (int)status->thinkList.prev;
        if (reason == 1 || reason == 2 || reason == 6) {
            obj->deleted = 1;
            return;
        }
        if (reason == 11) {
            obj->SetStorageDword(1, (int)(g_flServer_game_time * 10));
            return;
        }
        if (reason == 7) {
            if (!_stricmp(name, "OB_FightingEvas")) {
                obj->deleted = 1;
                return;
            }
        } else if (reason != 5 && reason != 8 && reason != 9 && name) {
            if (!_stricmp(name, "OB_FightingDuel")) {
                duel = 0;
                duelScore = -1000;
            } else if (!_stricmp(name, "OB_FightingPros")) {
                pros = 0;
                prosScore = -1000;
            } else {
                evas = 0;
                evasScore = -1000;
            }
        }
        obj->ValidateEnemy();
        if (obj->enemy) {
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", obj->enemy);
            if (state && state->key && !(int)state->lastValue)
                duelScore = evasScore = -1000;
        }
        QUEUE_STYLES
    } SHINE_UNGUARD
}

#define RANDOM_UNIT ((rand() & 32767) * (1.0f / 32767))

void AICallback_OriginControl_Think(CIdealObject* obj, int, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_OriginControl_Think") {
        CEntity* bot = obj->world->owner;
        if (bot->health > 1 && (bot->flags & 0x100200) && !Path(obj->world).wait &&
            obj->world->mainObjective && obj->world->mainObjective->moveTo) {
            int stuck = obj->GetStorageDword(0);
            if (Path(obj->world).stuck) ++stuck;
            else stuck = 0;
            obj->SetStorageDword(0, stuck);
            float point[3];
            point[0] = (int)obj->GetStorageDword(2);
            point[1] = (int)obj->GetStorageDword(3);
            point[2] = (int)obj->GetStorageDword(4);
            int stationary = obj->GetStorageDword(1);
            if (NearPoint(bot->origin, point, 3)) ++stationary;
            else stationary = 0;
            obj->SetStorageDword(1, stationary);
            obj->SetStorageDword(2, (int)bot->origin[0]);
            obj->SetStorageDword(3, (int)bot->origin[1]);
            obj->SetStorageDword(4, (int)bot->origin[2]);
            if (stationary > 8 || stuck > 4) {
                if (RANDOM_UNIT > 0.8 && !(bot->flags & BotMovement::PartialGround))
                    obj->world->actionButtons |= BotMovement::JumpButton;
                float speed = g_cvar_pl_maxspeed.numericValue;
                point[0] = speed * (RANDOM_UNIT - 0.5) * 2;
                float speedY = g_cvar_pl_maxspeed.numericValue;
                point[1] = speedY * (RANDOM_UNIT - 0.5) * 2;
                point[2] = 0;
                bot->velocity[0] += point[0];
                bot->velocity[1] += point[1];
                bot->velocity[2] += point[2];
            }
        } else {
            obj->SetStorageDword(0, 0);
            obj->SetStorageDword(1, 0);
        }
        ((CIdealProcedure*)out)->result = 0;
        obj->nextThink = g_flServer_game_time + 0.3;
    } SHINE_UNGUARD
}

static inline float ApproximateLength(float x, float y, float z) {
    float square = z*z + y*y + x*x;
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline float PointDistance(const float* a, const float* b) {
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return ApproximateLength(x, y, z);
}

#define END_FIGHT(code, reason) do { \
    result->result = code; result->text = reason; goto failed; \
} while (0)

#define CHECK_FIGHT \
    CEntity* bot = obj->world->owner; \
    if (bot->health <= 0) END_FIGHT(2, "FIGHTING_END_BOT_DIE"); \
    if (g_flServer_game_time > obj->time) END_FIGHT(5, "FIGHTING_END_TIME_OUT"); \
    if (!obj->parentGoal) END_FIGHT(6, "NO_PARENT!"); \
    if (obj->world->mainObjective != obj && obj->world->mainObjective->parentGoal != obj) \
        END_FIGHT(11, "FIGHTING_END_NOT_MAIN"); \
    obj->ValidateEnemy(); \
    CEntity* enemy = obj->enemy; \
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy)

#define ACCEPT_FIGHT \
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && bot->teamNumber == enemy->teamNumber) \
        END_FIGHT(14, "FIGHTING_END_ENEMY_IS_NOT_ENEMY"); \
    obj->world->controlFlags |= BotMovement::FollowPath; \
    bot->enemy = obj->enemy; \
    if (obj->world->mainObjective == obj) obj->world->controlFlags |= BotMovement::AimEnemy; \
    result->result = 0; \
    return

void AICallback_FightingEvas_Check(CIdealObjective* obj, void*, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_FightingEvas_Check") {
        CIdealProcedure* result = (CIdealProcedure*)out;
        {
            CHECK_FIGHT;
            if (state && state->key) {
                float health = state->ReadFloat(6);
                if (health <= 0) END_FIGHT(1, "FIGHTING_END_ENEMY_DIE");
                if (!(int)state->lastValue) {
                    float seen = (int)state->ReadDword(12);
                    if (g_flServer_game_time - seen > 5) END_FIGHT(7, "FIGHTING_END_ENEMY_UNVISIBLE");
                }
                float distance = PointDistance(bot->origin, state->points[0]);
                if (distance > obj->value * 5.4 && distance > 500) END_FIGHT(8, "FIGHTING_END_ENEMY_TOO_FAR");
                if (distance < obj->value * 0.5) END_FIGHT(9, "FIGHTING_END_ENEMY_TOO_NEAR");
                ACCEPT_FIGHT;
            }
            END_FIGHT(6, "NO_ENEMY_Circumstance!");
        }
    failed:
        if (!result->result) result->result = -1;
    } SHINE_UNGUARD
}

void AICallback_FightingPros_Check(CIdealObjective* obj, void*, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_FightingPros_Check") {
        CIdealProcedure* result = (CIdealProcedure*)out;
        {
            CHECK_FIGHT;
            if (state && state->key) {
                if (!(int)state->lastValue) {
                    float seen = (int)state->ReadDword(11);
                    if (g_flServer_game_time - seen > 30) END_FIGHT(15, "FIGHTING_END_ENEMY_LOST");
                }
                float health = state->ReadFloat(6);
                if (health <= 0) END_FIGHT(1, "FIGHTING_END_ENEMY_DIE");
                float distance = PointDistance(bot->origin, state->points[0]);
                if (distance > obj->value * 5.4) END_FIGHT(8, "FIGHTING_END_ENEMY_TOO_FAR");
                if (distance < obj->value * 0.25 && obj->value - distance > 280)
                    END_FIGHT(9, "FIGHTING_END_ENEMY_TOO_NEAR");
                ACCEPT_FIGHT;
            }
            END_FIGHT(6, "NO_ENEMY_Circumstance!");
        }
    failed:
        if (!result->result) result->result = -1;
    } SHINE_UNGUARD
}

static inline float NodeDistance(const float* a, CWaypointNode* n) {
    float x = a[0] - n->origin[0], y = a[1] - n->origin[1], z = a[2] - n->origin[2];
    return ApproximateLength(x, y, z);
}

void AICallback_Landing_GetTargetsFild(CIdealObjective* obj) {
    SHINE_GUARD("AIF_OBJ_Landing_GetTargetsFild") {
        CEntity* bot = obj->world->owner;
        if (bot->flags & BotMovement::Grounded) {
            obj->point[0] = bot->origin[0];
            obj->point[1] = bot->origin[1];
            obj->point[2] = bot->origin[2];
            obj->waypoint = obj->world->owner->currentWaypoint;
            obj->moveTo = MOVE_TO_RPOINT;
            return;
        }
        CReferenceMap& graph = g_sServerCollisionWorld.waypointGraph;
        graph.ScanNearbyNavigationTargets(bot->origin, bot->velocity, g_ppServer_entities[0]);
        CWaypointNode* best = 0;
        float bestScore = -1000000;
        if (graph.sampleCount > 0) for (int i = 0; i < g_sServerCollisionWorld.waypointGraph.sampleCount; ++i) {
            if (g_sServerCollisionWorld.waypointGraph.trajectory[i].candidateCount <= 0) continue;
            for (int j = 0; j < g_sServerCollisionWorld.waypointGraph.trajectory[i].candidateCount; ++j) {
                CWaypointNode* node = g_sServerCollisionWorld.waypointGraph.trajectory[i].candidates[j];
                if (!graph.CheckWaypointLineOfSightToPoint(node->origin, 0, 0)) continue;
                float score = g_sServerCollisionWorld.waypointGraph.trajectory[i].velocity[2];
                double distance = NodeDistance(g_sServerCollisionWorld.waypointGraph.trajectory[i].position, node);
                // The original divides by the zero-based sample index even for sample zero.
                score -= (float)(distance / i) * 5;
                if (node->poiType == BotMovement::Ladder) score -= 200;
                if (!node->neighborCount) score -= 2000;
                else score += node->neighborCount * 80;
                if (!node->envPointCount) score -= 1000;
                else score += node->envPointCount * 8;
                if (!node->coverOrDuel) {
                    score -= 800;
                    score -= node->radius * node->radius / (node->envPointCount + 1);
                }
                if (node->contents & WP_JUMP_PAD) score -= 900;
                if (node->contents & WP_TELEPORT) score -= 300;
                if (node->contents & WP_TRIGGER_HURT) score -= 500;
                if (score > bestScore) {
                    best = node;
                    bestScore = score;
                }
            }
        }
        if (best) {
            obj->point[0] = best->origin[0];
            obj->point[1] = best->origin[1];
            obj->point[2] = best->origin[2];
            obj->waypoint = best;
            obj->moveTo = MOVE_TO_RPOINT;
        } else obj->moveTo = MOVE_TO_NONE;
    } SHINE_UNGUARD
}

extern "C" NetworkCvar g_cvar_ai_trace_stats;
void RecordStringAndValueOccurrence(char*, int);

#define TRACE_SITE(line) \
    if (g_cvar_ai_trace_stats.GetInteger()) \
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\BotAIProcedures\\ObjectiveProcs.cpp", line)

bool CheckBotEvasionStrafePosClear(CEntity* bot, float* dir) {
    float mins[3] = {-16, -16, 0}, maxs[3] = {16, 16, 64};
    if (!bot) return false;
    float start[3], raised[3], probe[3], bottom[3];
    start[0] = bot->origin[0]; start[1] = bot->origin[1]; start[2] = bot->origin[2];
    raised[0] = start[0]; raised[1] = start[1]; raised[2] = start[2] + 18;
    TRACE_SITE(0xc30);
    ServerTraceResult tr;
    tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, raised, bot, 0x2010103, 0);
    if (tr.fraction < 1) {
        raised[0] = tr.endPosition[0]; raised[1] = tr.endPosition[1]; raised[2] = tr.endPosition[2];
    }
    float z = dir[2], y = dir[1], x = dir[0];
    float square = z*z;
    square += x*x;
    square += y*y;
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - half * scale * scale;
    if (scale != 0) {
        dir[0] *= scale; dir[1] *= scale; dir[2] *= scale;
    }
    probe[0] = dir[0]*64 + raised[0];
    probe[1] = dir[1]*64 + raised[1];
    probe[2] = dir[2]*64 + raised[2];
    TRACE_SITE(0xc38);
    tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(raised, mins, maxs, probe, bot, 0x2010103, 0);
    if (tr.fraction < 1) return false;
    bottom[0] = probe[0]; bottom[1] = probe[1]; bottom[2] = probe[2] - 80;
    TRACE_SITE(0xc3e);
    tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(probe, mins, maxs, bottom, bot, 0x2010103, 0);
    if (tr.fraction == 1) return false;
    CWaypointNode* node = bot->currentWaypoint;
    if (node) {
        bool avoidTrigger = true;
        if (node->triggerCount && node->triggers[0]->entityType == 92) avoidTrigger = false;
        for (int i = 0; i < node->neighborCount; ++i) {
            CWaypointNode* neighbor = node->neighbors[i];
            if (neighbor->triggerCount) {
                // The DLL reads the trigger type, but skips the proximity test for every trigger.
                int type = ((volatile CEntity*)neighbor->triggers[0])->entityType;
                if (avoidTrigger && type == 92) continue;
            } else if (neighbor->CheckPointNearWaypointNode(bottom, 0)) return false;
        }
    }
    return true;
}

void AICallback_FightingDuel_Check(CIdealObjective* obj, void*, CIdealObject* out) {
    SHINE_GUARD("FightingDuel_Check") {
        CIdealProcedure* result = (CIdealProcedure*)out;
        {
            CEntity* bot = obj->world->owner;
            if (bot->health <= 0) END_FIGHT(2, "FIGHTING_END_BOT_DIE");
            if (g_flServer_game_time > obj->time) END_FIGHT(5, "FIGHTING_END_TIME_OUT");
            if (!obj->parentGoal) END_FIGHT(6, "NO_PARENT");
            if (obj->world->mainObjective != obj && obj->world->mainObjective->parentGoal != obj)
                END_FIGHT(11, "FIGHTING_END_NOT_MAIN");
            CEntity* enemy = obj->enemy;
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
            if (state && state->key) {
                float health = state->ReadFloat(6);
                if (health <= 0) END_FIGHT(1, "FIGHTING_END_ENEMY_DIE");
                if (!(int)state->lastValue) {
                    float dest[3], maxs[3], mins[3];
                    mins[0] = -4; mins[1] = -4; mins[2] = -4;
                    maxs[0] = 4; maxs[1] = 4; maxs[2] = 4;
                    dest[0] = state->points[0][0]; dest[1] = state->points[0][1]; dest[2] = state->points[0][2];
                    TRACE_SITE(0xd49);
                    ServerTraceResult tr;
                    tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                        bot->origin, mins, maxs, dest, obj->world->owner, 0x103, 0);
                    float seen = (int)state->ReadDword(12);
                    if (g_flServer_game_time - seen > 1.5) END_FIGHT(7, "FIGHTING_END_ENEMY_UNVISIBLE");
                    if (tr.fraction != 1 && tr.hitObject != enemy) {
                        CEntity* owner = obj->world->owner;
                        CWaypointNode* node = owner->currentWaypoint;
                        if (!node) END_FIGHT(7, "FIGHTING_END_ENEMY_UNVISIBLE");
                        if (node->number == obj->GetStorageDword(1)) END_FIGHT(7, "FIGHTING_END_ENEMY_UNVISIBLE");
                        Path(obj->world).stuck = -1;
                        int index = obj->GetStorageDword(1);
                        if (index > 0 && index < g_sServerCollisionWorld.waypointGraph.nodeCount) {
                            node = g_sServerCollisionWorld.waypointGraph.nodes[index];
                            float point[3];
                            point[0] = node->origin[0]; point[1] = node->origin[1]; point[2] = node->origin[2];
                            obj->moveTo = MOVE_TO_TARG_POI;
                            obj->point[0] = point[0]; obj->point[1] = point[1]; obj->point[2] = point[2];
                        }
                    }
                }
                float distance = PointDistance(bot->origin, state->points[0]);
                if (distance > obj->value * 1.8) END_FIGHT(8, "FIGHTING_END_ENEMY_TOO_FAR");
                if (distance < obj->value * 0.5) END_FIGHT(9, "FIGHTING_END_ENEMY_TOO_NEAR");
                ACCEPT_FIGHT;
            }
            END_FIGHT(6, "NO_ENEMY_Circumstance!");
        }
    failed:
        if (!result->result) result->result = -1;
    } SHINE_UNGUARD
}

void AICallback_FindItem_event_entry(CIdealObject* obj, int eventId) {
    SHINE_GUARD("AIF_OBJ_FindItem_event_entry") {
        IdealEventRecord* e = (IdealEventRecord*)eventId;
        if (!e) return;
        switch (e->type) {
        case AI_EVT_INTERNAL:
            if (e->subtype == IdealEvent::NeedToMove) {
                CIdealObjective* main = obj->world->mainObjective;
                if ((main && main->parentGoal == obj) || !Path(obj->world).stuck) {
                    if (obj->nextThink - g_flServer_game_time > 0.2)
                        obj->ScheduleNextThink(g_flServer_game_time + 0.2);
                } else obj->ScheduleNextThink(g_flServer_game_time);
            }
            break;
        case AI_EVT_ITEM_ACTION:
            if (e->subtype != IdealEvent::ItemDrop) return;
            obj->world->RefreshBotVisibleWaypoints();
            int visibleCount = obj->world->visibleWaypoints.count;
            float visibility = visibleCount * (1.0 / 48);
            if (visibility > 1) visibility = (visibility - 1) * 0.4 + 1;
            if (visibility > 2) visibility = (visibility - 2) * 0.4 + 2;
            CIdealObject* sentence = obj->GetSentence("S_TakeItem");
            CEntity* item = e->target;
            CEntity* bot = obj->world->owner;
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", item);
            if (!item || !state || state->key != (int)item) return;
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                e, sentence, obj, IdealOp::BestNonnegative, item, 0, 0, 0, 0);
            if (!op) return;
            op->type = IdealOp::BestNonnegative;
            int failures = (signed char)state->GetStorageByte(4, 3);
            float& priority = *(float*)&op->args[0];
            priority = 0;
            op->score = failures * -50;
            if (op->target->currentWaypoint) {
                CWaypointNode* node = item->currentWaypoint;
                float p = visibility * 0.4;
                p = -(1.0 - p);
                if ((node->contents & WP_TRIGGER_HURT) && node->triggerCount > 0 &&
                    IsHurtTriggerName(node->triggers[0]->className) &&
                    node->triggers[0]->touchDebounceTime > 10)
                    op->score = node->triggers[0]->touchDebounceTime * -800;
                if (node->searchGeneration == g_nWaypoint_search_gen) {
                    float hops = node->hops;
                    if (hops > 64) hops = 64;
                    p = sqrt(64 - hops) * 8;
                    p = p * visibility * 0.03;
                } else {
                    float height = bot->origin[2] - 100;
                    if (height > node->origin[2]) {
                        height -= node->origin[2];
                        if (height > 1000) height = 1000;
                        p += height * (2 - visibility * 0.8) * 0.005;
                    }
                }
                if ((bot->flags & BotMovement::Grounded) && state->lastValue > 0) {
                    float x = item->origin[0] - bot->origin[0];
                    if (fabs(x) <= 128.0) {
                        float y = item->origin[1] - bot->origin[1];
                        if (fabs(y) <= 128.0 && y*y + x*x <= 16384 &&
                            abs((int)(item->origin[2] - bot->origin[2])) < 32)
                            p *= 5;
                    }
                }
                priority = p;
            }
            op->world.InsertAfter(&obj->world->pendingOps);
        }
    } SHINE_UNGUARD
}

static inline float StrafeInverseLength(float square) {
    float source = square;
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&source >> 1);
    float scale = *(float*)&bits;
    float first = half * scale;
    return scale * (1.5f - first * scale);
}

static inline void NormalizeStrafeDirection(float* dir) {
    float scale = StrafeInverseLength(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

#define THINK_STRAFE(retreatChance) \
    obj->nextThink = g_flServer_game_time + 0.1; \
    CEntity* owner = obj->world->owner; \
    int active = obj->GetStorageDword(0); \
    int side = obj->GetStorageDword(1); \
    float last = (int)obj->GetStorageDword(2) / 20; \
    obj->ValidateEnemy(); \
    CIdealCircumstance* state; \
    if (!obj->enemy) { \
        obj->SetStorageDword(0, 0); \
        return; \
    } \
    if (!(state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", obj->enemy)) || !state->key) { \
        obj->SetStorageDword(0, 0); \
        return; \
    } \
    float point[3]; \
    point[0] = state->points[0][0]; \
    point[1] = state->points[0][1]; \
    point[2] = state->points[0][2]; \
    int visible = (int)state->lastValue; \
    float seen = state->ReadFloat(12); \
    if (active && !visible && seen < g_flServer_game_time + 1.5) { \
        obj->SetStorageDword(0, 0); \
        obj->world->path.stuck = -1; \
        return; \
    } \
    float delta[3], dir[3]; \
    delta[0] = point[0] - owner->origin[0]; \
    delta[1] = point[1] - owner->origin[1]; \
    delta[2] = point[2] - owner->origin[2]; \
    float distance = ApproximateLength(delta[0], delta[1], delta[2]); \
    float range = distance; \
    if (active) { \
        if (distance > 512) { \
            obj->SetStorageDword(0, 0); \
            obj->world->path.stuck = -1; \
            return; \
        } \
        if (!(owner->flags & BotMovement::Grounded)) { \
            obj->SetStorageDword(0, 0); \
            obj->world->path.stuck = -1; \
            return; \
        } \
    } else if (distance < 512) { \
        float roll = g_aFastRandTable256[g_byFastRandIndex++]; \
        if (roll > 0.8) { \
            obj->SetStorageDword(0, 1); \
            active = 1; \
        } \
    } \
    if (active) { \
        obj->world->path.stuck = 0; \
        obj->moveTo = MOVE_TO_ENEMY; \
        obj->world->controlFlags |= BotMovement::MoveObjective; \
        obj->world->controlFlags &= ~BotMovement::FollowPath; \
    } \
    int skill = obj->world->GetIndexedClampedDigitFromAIString(4); \
    float forward[3], back[3], up[3] = {0, 0, 1}; \
    forward[0] = delta[0]; \
    forward[1] = delta[1]; \
    forward[2] = delta[2]; \
    NormalizeStrafeDirection(forward); \
    back[0] = -forward[0]; back[1] = -forward[1]; back[2] = -forward[2]; \
    float delay = 0.4 + (10 - skill) * 0.02; \
    if (skill > 7) { \
        double jitter = RANDOM_UNIT - 0.5; \
        delay += (jitter + jitter) * 0.2; \
    } \
    if (last + delay < g_flServer_game_time && RANDOM_UNIT > 0.935) { \
        side = !side; \
        obj->SetStorageDword(1, side); \
        obj->SetStorageDword(2, (int)(g_flServer_game_time * 20)); \
    } \
    for (int i = 0; i < 2; ++i) { \
        float flat[3]; \
        flat[0] = forward[0]; \
        flat[1] = forward[1]; \
        flat[2] = forward[2]; \
        flat[2] = 0; \
        NormalizeStrafeDirection(flat); \
        dir[0] = flat[1]*up[2] - flat[2]*up[1]; \
        dir[1] = flat[2]*up[0] - flat[0]*up[2]; \
        dir[2] = flat[0]*up[1] - flat[1]*up[0]; \
        if (side) { \
            dir[0] = -dir[0]; dir[1] = -dir[1]; dir[2] = -dir[2]; \
        } \
        if (RANDOM_UNIT > retreatChance) { \
            dir[0] += back[0]; dir[1] += back[1]; dir[2] += back[2]; \
        } else if (range > 180) { \
            dir[0] += forward[0]; dir[1] += forward[1]; dir[2] += forward[2]; \
        } else if (range < 100) { \
            dir[0] += back[0]; dir[1] += back[1]; dir[2] += back[2]; \
        } \
        if (CheckBotEvasionStrafePosClear(owner, dir)) { \
            float* dest = obj->world->evasionTarget; \
            dest[0] = owner->origin[0] + dir[0] * 64; \
            dest[1] = owner->origin[1] + dir[1] * 64; \
            dest[2] = owner->origin[2] + dir[2] * 64; \
            return; \
        } \
        side = !side; \
        obj->SetStorageDword(1, side); \
    }

void AICallback_FightingEvas_Think(CIdealObjective* obj) {
    SHINE_GUARD("AIF_OBJ_FightingEvas_Think") {
        THINK_STRAFE(0.5)
    } SHINE_UNGUARD
}

void AICallback_FightingPros_Think(CIdealObjective* obj) {
    SHINE_GUARD("AIF_OBJ_FightingPros_Think") {
        THINK_STRAFE(0.9)
    } SHINE_UNGUARD
}

#undef THINK_STRAFE

static inline void NormalizePathDirection(float* v) {
    float square = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - half * scale * scale;
    if (scale) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

static inline void TargetPosition(CWaypointTargetDescriptor* target, float* out) {
    switch (target->type) {
    case CHANGE_BY_POINT:
        out[0] = target->position[0];
        out[1] = target->position[1];
        out[2] = target->position[2];
        break;
    default:
        GetEnvironmentPoint(target->node, target->subIndex, out);
    }
}

void AICallback_Polish1A_Check(CIdealObject* obj, void*, CIdealObject* out) {
    ((CIdealProcedure*)out)->result = 0;
    if (!obj) return;
    CIdealWorld* world = obj->world;
    if (world->path.direct || world->path.stuck) return;
    float quality = obj->GetIndexedFloat(0);
    if (quality < 1) quality = 1;
    else if (quality > 8) quality = 8;
    int start = world->path.cursor + 1;
    int end = world->path.cursor + 5;
    if (end > world->path.count) end = world->path.count;
    for (int i = start; i < end; ++i) {
        if (i >= 64) return;
        CWaypointTargetDescriptor* current = &world->path.targets[i];
        if (world->path.targets[i].type != CHANGE_BY_RPOINT ||
            (world->path.targets[i].flags & BotMovement::SkipPolish) ||
            !current->node || current->node->poiType == BotMovement::Ladder) continue;
        CWaypointNode* node = world->path.targets[i].node;
        unsigned char flags = node->envFlags[current->subIndex];
        int index;
        float random;
        if (flags & WaypointEnv::EdgeMask) {
            int tries = 0;
            random = g_aFastRandTable256[g_byFastRandIndex++];
            index = (int)(random * node->envPointCount);
            if (index >= node->envPointCount) index = 0;
            while ((flags & WaypointEnv::EdgeMask) && tries < quality) {
                ++tries;
                if (++index >= node->envPointCount) index = 0;
                flags = node->envFlags[index];
            }
            continue;
        }
        if (!i || i >= world->path.count - 1) continue;
        random = g_aFastRandTable256[g_byFastRandIndex++];
        index = (int)(random * node->envPointCount);
        if (index >= node->envPointCount) index = 0;
        flags = node->envFlags[index];
        int tries = 0;
        while ((flags & WaypointEnv::EdgeMask) && tries < quality) {
            ++tries;
            if (++index >= node->envPointCount) index = 0;
            flags = node->envFlags[index];
        }
        if (flags & WaypointEnv::EdgeMask) continue;
        float prev[3], point[3], next[3], test[3];
        TargetPosition(&world->path.targets[i-1], prev);
        if (current->type != CHANGE_BY_RPOINT && current->type != CHANGE_BY_GETTING_UP) continue;
        GetEnvironmentPoint(node, current->subIndex, point);
        GetEnvironmentPoint(node, index, test);
        TargetPosition(&world->path.targets[i+1], next);
        if (world->path.targets[i - 1].node->poiType != BotMovement::Ladder &&
            node->poiType != BotMovement::Ladder &&
            world->path.targets[i + 1].node->poiType != BotMovement::Ladder)
            prev[2] = point[2] = next[2] = test[2] = 0;
        float incoming[3], outgoing[3], altIn[3], altOut[3];
        incoming[0] = point[0] - prev[0];
        incoming[1] = point[1] - prev[1];
        incoming[2] = point[2] - prev[2];
        outgoing[0] = next[0] - point[0];
        outgoing[1] = next[1] - point[1];
        outgoing[2] = next[2] - point[2];
        NormalizePathDirection(incoming);
        NormalizePathDirection(outgoing);
        altIn[0] = test[0] - prev[0];
        altIn[1] = test[1] - prev[1];
        altIn[2] = test[2] - prev[2];
        altOut[0] = next[0] - test[0];
        altOut[1] = next[1] - test[1];
        altOut[2] = next[2] - test[2];
        NormalizePathDirection(altIn);
        NormalizePathDirection(altOut);
        if ((altIn[0]*altOut[0] + altIn[1]*altOut[1] + altIn[2]*altOut[2]) >
            (incoming[0]*outgoing[0] + incoming[1]*outgoing[1] + incoming[2]*outgoing[2]))
            current->subIndex = index;
    }
}

void AICallback_Polish1B_Check(CIdealObject* obj, void*, CIdealObject* out) {
    ((CIdealProcedure*)out)->result = 0;
    if (!obj) return;
    CIdealWorld* world = obj->world;
    if (world->path.direct || world->path.stuck) return;
    float quality = obj->GetIndexedFloat(0);
    if (quality < 1) quality = 1;
    else if (quality > 8) quality = 8;
    int start = world->path.cursor + 1;
    int end = world->path.cursor + 5;
    if (end > world->path.count) end = world->path.count;
    for (int i = start; i < end; ++i) {
        if (i == world->path.cursor) continue;
        if (i >= 64) return;
        CWaypointTargetDescriptor* current = &world->path.targets[i];
        if (current->type != CHANGE_BY_RPOINT || (world->path.targets[i].flags & BotMovement::SkipPolish) ||
            !current->node || current->node->poiType == BotMovement::Ladder) continue;
        unsigned char flags = world->path.targets[i].node->envFlags[world->path.targets[i].subIndex];
        int index;
        float random;
        if (!(flags & WaypointEnv::EdgeMask)) {
            int tries = 0;
            random = g_aFastRandTable256[g_byFastRandIndex++];
            index = (int)(random * current->node->envPointCount);
            if (index >= current->node->envPointCount) index = 0;
            while (!(flags & WaypointEnv::EdgeMask) && tries < quality) {
                ++tries;
                if (++index >= current->node->envPointCount) index = 0;
                flags = current->node->envFlags[index];
            }
            if (flags & WaypointEnv::EdgeLowBit) current->subIndex = index;
            continue;
        }
        if (!i || i >= world->path.count - 1) continue;
        random = g_aFastRandTable256[g_byFastRandIndex++];
        index = (int)(random * current->node->envPointCount);
        if (index >= current->node->envPointCount) index = 0;
        flags = current->node->envFlags[index];
        int tries = 0;
        while (!(flags & WaypointEnv::EdgeMask) && tries < quality) {
            ++tries;
            if (++index >= current->node->envPointCount) index = 0;
            flags = current->node->envFlags[index];
        }
        if (!(flags & WaypointEnv::EdgeMask)) continue;
        float prev[3], point[3], next[3], test[3];
        TargetPosition(&world->path.targets[i-1], prev);
        if (current->type != CHANGE_BY_RPOINT && current->type != CHANGE_BY_GETTING_UP) continue;
        GetEnvironmentPoint(current->node, current->subIndex, point);
        GetEnvironmentPoint(current->node, index, test);
        TargetPosition(&world->path.targets[i+1], next);
        if (world->path.targets[i - 1].node->poiType != BotMovement::Ladder &&
            current->node->poiType != BotMovement::Ladder &&
            world->path.targets[i + 1].node->poiType != BotMovement::Ladder)
            prev[2] = point[2] = next[2] = test[2] = 0;
        float incoming[3], outgoing[3], altIn[3], altOut[3];
        incoming[0] = point[0] - prev[0];
        incoming[1] = point[1] - prev[1];
        incoming[2] = point[2] - prev[2];
        outgoing[0] = next[0] - point[0];
        outgoing[1] = next[1] - point[1];
        outgoing[2] = next[2] - point[2];
        NormalizePathDirection(incoming);
        NormalizePathDirection(outgoing);
        altIn[0] = test[0] - prev[0];
        altIn[1] = test[1] - prev[1];
        altIn[2] = test[2] - prev[2];
        altOut[0] = next[0] - test[0];
        altOut[1] = next[1] - test[1];
        altOut[2] = next[2] - test[2];
        NormalizePathDirection(altIn);
        NormalizePathDirection(altOut);
        if ((altIn[0]*altOut[0] + altIn[1]*altOut[1] + altIn[2]*altOut[2]) >
            (incoming[0]*outgoing[0] + incoming[1]*outgoing[1] + incoming[2]*outgoing[2]))
            current->subIndex = index;
    }
}

void AICallback_FindItem_Think(CIdealObjective* obj, int eventId, int context) {
    SHINE_GUARD("AIF_OBJ_FindItem_Think") {
        CIdealCircumstance* nearest = (CIdealCircumstance*)obj->GetCircumstance("C_Nearst_Items", 0);
        CEntity* bot = obj->world->owner;
        if (!obj->world->path.stuck && obj->world->path.creationTime - g_flServer_game_time < 0.2 &&
            obj && obj->item) {
            CIdealCircumstance* itemState =
                (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", obj->item);
            if (itemState && itemState->key && ((CEntity*)itemState->key)->currentWaypoint) {
                int slot = (signed char)itemState->GetStorageByte(4, 1);
                CWaypointNode* prev = GetBotItemSlotStorageDword(slot, itemState);
                if (bot->currentWaypoint && bot->currentWaypoint != prev)
                    RecordBotItemSlotStorageEntry(bot->currentWaypoint, itemState);
            }
        }
        CIdealObjective* main = obj->world->mainObjective;
        if (main && main->parentGoal == obj) {
            ((CIdealProcedure*)context)->result = 0;
            obj->nextThink = g_flServer_game_time + 3;
            return;
        }
        float elapsed = g_flServer_game_time - obj->GetStorageFloat(0);
        obj->SetStorageFloat(0, g_flServer_game_time);
        if (obj->world && obj->world->mainObjective && obj->world->mainObjective->parentGoal) {
            CIdealObject* parent = ((CIdealObjective*)obj->world->mainObjective->parentGoal)->parentGoal;
            if (parent && parent == obj) {
                ((CIdealProcedure*)context)->result = 0;
                obj->nextThink = g_flServer_game_time + 3;
                return;
            }
        }
        if (obj->world->owner->health <= 0) {
            ((CIdealProcedure*)context)->result = 0;
            obj->nextThink = g_flServer_game_time + 0.2;
            return;
        }
        if (nearest && nearest->lastValue >= 0) {
            obj->world->RefreshBotVisibleWaypoints();
            int count = obj->world->visibleWaypoints.count;
            float scale = count / 48.0;
            if (scale > 1) scale = (scale - 1) * 0.4 + 1.0;
            if (scale > 2) scale = (scale - 2) * 0.4 + 2.0;
            CIdealObject* take = obj->GetSentence("S_TakeItem");
            CIdealObject* walk = obj->GetSentence("S_Walk");
            CEntity* owner = obj->world->owner;
            float origin[3];
            origin[0] = owner->origin[0];
            origin[1] = owner->origin[1];
            origin[2] = owner->origin[2];
            CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(
                (void*)eventId, 0, 0, IdealOp::BestNonnegative, 0, 0, 0, 0, 0);
            if (group) {
                group->world.InsertAfter(&obj->world->pendingOps);
                for (int n = 0; n < nearest->lastValue; ++n) {
                    CEntity* item = (CEntity*)nearest->ReadDword(n);
                    CIdealCircumstance* state =
                        (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", item);
                    if (!item || !state || state->key != (int)item) continue;
                    if (state->key) {
                        CEntity* attached = g_ppServer_entities[state->entityIndex];
                        if (!attached || attached->uniqueId != state->attachedId || attached->removedOrInvalid)
                            state->key = 0;
                    }
                    if (!state->key) continue;
                    double respawn = state->ReadFloat(1);
                    if (respawn > g_flServer_game_time + 5) continue;
                    if (item->currentWaypoint) {
                        float delta[3];
                        delta[0] = item->origin[0] - item->currentWaypoint->origin[0];
                        delta[1] = item->origin[1] - item->currentWaypoint->origin[1];
                        delta[2] = item->origin[2] - item->currentWaypoint->origin[2];
                        delta[2] *= 2;
                        if (delta[0] > 288 || delta[0] < -288 || delta[1] > 288 || delta[1] < -288 ||
                            delta[2] > 288 || delta[2] < -288 ||
                            delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2] > 82944) continue;
                    }
                    bool allowed = true;
                    for (int j = 0; j < state->pointCount; ++j) {
                        float delta[3];
                        delta[0] = state->points[j][0] - origin[0];
                        delta[1] = state->points[j][1] - origin[1];
                        delta[2] = state->points[j][2] - origin[2];
                        double dist = ApproximateLength(delta[2], delta[1], delta[0]);
                        if ((float)dist < 64) { allowed = false; break; }
                    }
                    if (!allowed) continue;
                    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                        (void*)eventId, take, obj, IdealOp::BestNonnegative, item, 0, 0, 0, 0);
                    if (!op) continue;
                    op->type = IdealOp::BestNonnegative;
                    int attempts = (signed char)state->GetStorageByte(4, 3);
                    (*(float*)&op->args[0]) = 0;
                    op->score = -50 * attempts;
                    CWaypointNode* node = op->target->currentWaypoint;
                    if (node) {
                        float weight = -(1.0 - scale * 0.4);
                        if ((node->contents & WP_TRIGGER_HURT) && node->triggerCount > 0 &&
                            IsHurtTriggerName(node->triggers[0]->className) &&
                            node->triggers[0]->touchDebounceTime > 10) {
                            op->score = node->triggers[0]->touchDebounceTime * -800;
                        } else {
                            float last = state->ReadFloat(3);
                            float age = g_flServer_game_time - last;
                            if (age > 300) age = 300;
                            op->score += age * 2;
                        }
                        if (node->searchGeneration == g_nWaypoint_search_gen) {
                            if (node->origin[2] > owner->origin[2] + 140) {
                                float rise = node->origin[2] - (owner->origin[2] + 140);
                                if (rise > 512) rise = 512;
                                else if (rise < -512) rise = -512;
                                weight += rise * 0.005;
                            }
                            float hops = node->hops;
                            if (hops > 64) hops = 64;
                            double bonus = (10.0 - sqrt(hops)) * 6.0;
                            weight += bonus * scale * 0.03;
                        } else {
                            if (owner->origin[2] - 100 > node->origin[2]) {
                                float drop = owner->origin[2] - 100 - node->origin[2];
                                if (drop > 512) drop = 512;
                                else if (drop < -300) drop = -300;
                                weight += drop * 0.006;
                            }
                            weight += scale * 0.7;
                        }
                        if ((owner->flags & BotMovement::Grounded) && state->lastValue > 0) {
                            float x = item->origin[0] - owner->origin[0];
                            if (fabs(x) <= 128) {
                                float y = item->origin[1] - owner->origin[1];
                                if (fabs(y) <= 128 && x*x + y*y <= 128*128 &&
                                    fabs(item->origin[2] - owner->origin[2]) < 48) {
                                    op->score += 100;
                                    weight *= 5;
                                }
                            }
                        }
                        (*(float*)&op->args[0]) = weight;
                    }
                    op->child.InsertAfter(&group->child);
                }
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    (void*)eventId, walk, obj, IdealOp::BestNonnegative, 0, 0, 0, 0, 0);
                if (op) {
                    float score = 0;
                    if (elapsed < 0.5) score = (0.55 - elapsed) * 1000.0;
                    else if (elapsed < 6) score = (6 - elapsed) * 9;
                    op->score = score;
                    op->child.InsertAfter(&group->child);
                }
            }
        }
        obj->moveTo = MOVE_TO_TARGITEM;
        ((CIdealProcedure*)context)->result = 0;
        obj->nextThink = g_flServer_game_time + 4;
    } SHINE_UNGUARD
}

extern "C" NetworkCvar g_cvar_w_sonic_shot_size;

static inline float NormalizeFightingDirection(float* v) {
    float square = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
    unsigned bits = *(unsigned*)&square;
    float length;
    if (!bits) goto zero;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    length = *(float*)&bits;
    if (!length) {
    zero:
        return 0;
    } else {
        float scale = 1.0f / length;
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
        return length;
    }
}

void EvaluateBotFightingWeaponScores(CIdealObjective* obj,
                                     int* duelOut, int* duelWeight, int* prosOut, int* prosWeight,
                                     int* evasOut, int* evasWeight) {
    SHINE_GUARD("GetFightingWeights_AND_Weapons") {
        obj->ValidateEnemy();
        CEntity* enemy = obj->enemy;
        if (!enemy) return;
        int duelBase = 0, prosBase = 0, evasBase = 0;
        CEntity* bot = obj->world->owner;
        float dir[3];
        dir[0] = bot->origin[0] - enemy->origin[0];
        dir[1] = bot->origin[1] - enemy->origin[1];
        dir[2] = bot->origin[2] - enemy->origin[2];
        CPlayerState* ps = bot->playerState;
        int weapons = ps->stats[Stat::WeaponMask];
        if (!dir[0] && !dir[1] && !dir[2]) dir[2] = 256;
        float distance = NormalizeFightingDirection(dir);
        if (distance < 512) {
            if (bot->health > 50) prosBase = (int)((bot->health - 50) * 10 + 70);
            else evasBase = 20;
        } else if (distance > 512 && distance < 1024) {
            duelBase = 10;
            if (bot->health < 20) evasBase = 30;
        } else {
            if (bot->health < 20) evasBase = 40;
            else duelBase = 20;
        }
        int duelWeapon = 0, prosWeapon = 0, evasWeapon = 0;
        float bestPros = -500, bestDuel = -300, bestEvas = -200;
        if (dir[2] > 0) duelBase += 10;
        if (dir[2] > 0.5) duelBase += 10;
        if (dir[2] > 0.7) duelBase += 10;
        float duel, pros, evas, adjusted;
        if ((weapons & WeaponBit::Rifle) && ps->ammo[Ammo::Slugs] > 0) {
            duel = 20; pros = 15; evas = 10;
            if (ps->ammo[Ammo::Slugs] > 5) { duel = 30; pros = 20; evas = 20; }
            if (distance > 512) { duel += 10; pros += 5; evas += 10; }
            if (distance > 1024) duel += 20;
            if (distance > 2048) duel += 40;
            duel += duelBase;
            if (duel > bestDuel) { bestDuel = duel; duelWeapon = 4; }
            pros += prosBase;
            if (pros > bestPros) { bestPros = pros; prosWeapon = 4; }
            // The original checks the duel score twice for weapon 4.
            if (duel > bestDuel) { bestDuel = duel; duelWeapon = 4; }
            evas += evasBase;
            if (evas > bestEvas) { bestEvas = evas; evasWeapon = 4; }
        }
        if ((weapons & WeaponBit::Shotgun) && ps->ammo[Ammo::Shells] > 0) {
            float closeDuel;
            pros = 10; evas = 2; closeDuel = 5;
            if (distance < 1024) pros += 10;
            if (ps->ammo[Ammo::Shells] > 10) pros += 10;
            if (distance < 512) { pros += 30; evas = 22; closeDuel = 20; }
            if (distance < 200) pros += 30;
            pros += prosBase;
            if (pros > bestPros) { bestPros = pros; prosWeapon = 2; }
            closeDuel += duelBase;
            if (closeDuel > bestDuel) { bestDuel = closeDuel; duelWeapon = 2; }
            evas += evasBase;
            if (evas > bestEvas) { bestEvas = evas; evasWeapon = 2; }
        }
        if ((weapons & WeaponBit::Supersonic) && g_cvar_w_sonic_shot_size.numericValue < ps->ammo[Ammo::Cells]) {
            duel = 20;
            if (ps->ammo[Ammo::Cells] > 2*g_cvar_w_sonic_shot_size.numericValue) duel += 10;
            if (distance < 512) duel -= 30;
            if (distance > 512) duel += 30;
            if (distance > 1024) duel += 30;
            if (distance > 2048) duel += 30;
            duel += duelBase;
            if (duel > bestDuel) { bestDuel = duel; duelWeapon = 8; }
            adjusted = 25;
            if (ps->ammo[Ammo::Cells] > 2*g_cvar_w_sonic_shot_size.numericValue) adjusted += 10;
            if (ps->ammo[Ammo::Cells] > 3*g_cvar_w_sonic_shot_size.numericValue) adjusted += 10;
            if (distance < 256) adjusted -= 20;
            if (distance > 256) adjusted += 30;
            if (distance > 512) adjusted += 30;
            if (distance > 1024) adjusted += 30;
            adjusted += evasBase;
            if (adjusted > bestEvas) { bestEvas = adjusted; evasWeapon = 8; }
        }
        if ((weapons & WeaponBit::RocketLauncher) && ps->ammo[Ammo::Rockets] > 0) {
            float bonus = 0;
            if (dir[2] > 0) bonus += 10;
            if (dir[2] > 0.5) bonus += 10;
            if (dir[2] > 0.7) bonus += 10;
            duel = bonus + 15; pros = bonus + 20; evas = bonus + 15;
            if (ps->ammo[Ammo::Rockets] > 5) { duel += 15; evas += 5; pros = 10; }
            if (distance < 150) { duel -= 30; pros -= 30; }
            else if (distance < 512) { duel += 30; pros += 30; evas += 50; }
            else if (distance < 1024) { duel += 10; evas += 20; }
            else duel -= 20;
            duel += duelBase;
            if (duel > bestDuel) { bestDuel = duel; duelWeapon = 5; }
            pros += prosBase;
            if (pros > bestPros) { bestPros = pros; prosWeapon = 5; }
            evas += evasBase;
            if (evas > bestEvas) { bestEvas = evas; evasWeapon = 5; }
        }
        if ((weapons & WeaponBit::GrenadeLauncher) && ps->ammo[Ammo::Grenades] > 0) {
            float grenadeDuel = 0;
            if (dir[2] < 0) {
                grenadeDuel -= 10;
                if (distance > 200) grenadeDuel -= 50;
            }
            if (dir[2] > 0) grenadeDuel += 30;
            if (dir[2] > 0.5) grenadeDuel += 30;
            if (dir[2] > 0.7) grenadeDuel += 30;
            adjusted = grenadeDuel + 15; pros = grenadeDuel; evas = grenadeDuel + 35;
            if (ps->ammo[Ammo::Grenades] > 5) { adjusted += 5; evas += 15; }
            if (distance < 256) { adjusted += 10; evas += 15; }
            else if (distance < 512) evas += 15;
            else if (distance < 1024) adjusted -= 10;
            else { adjusted -= 20; evas -= 15; }
            grenadeDuel = adjusted + duelBase;
            if (grenadeDuel > bestDuel) { bestDuel = grenadeDuel; duelWeapon = 3; }
            pros += prosBase;
            if (pros > bestPros) { bestPros = pros; prosWeapon = 3; }
            evas += evasBase;
            if (evas > bestEvas) { bestEvas = evas; evasWeapon = 3; }
        }
        if ((weapons & WeaponBit::MachineGun) && ps->ammo[Ammo::Bullets] > 0) {
            duel = 15; pros = 40; evas = 5;
            if (ps->ammo[Ammo::Bullets] > 15) { duel = 20; pros = 50; }
            if (ps->ammo[Ammo::Bullets] > 50) { duel += 15; pros += 20; }
            if (distance < 256) { duel += 20; pros += 20; }
            else if (distance < 512) { duel += 10; pros += 10; }
            duel += duelBase;
            if (duel > bestDuel) { bestDuel = duel; duelWeapon = 1; }
            pros += prosBase;
            if (pros > bestPros) { bestPros = pros; prosWeapon = 1; }
            evas += evasBase;
            if (evas > bestEvas) { bestEvas = evas; evasWeapon = 1; }
        }
        if ((weapons & WeaponBit::HyperBlaster) && ps->ammo[Ammo::Cells] > 0) {
            duel = 15; pros = 10; evas = 5;
            if (ps->ammo[Ammo::Cells] > 15) { duel = 30; pros = 20; evas = 10; }
            if (ps->ammo[Ammo::Cells] > 50) { duel += 10; pros += 5; evas += 25; }
            if (ps->ammo[Ammo::Cells] > 100) { duel += 10; pros += 5; }
            if (distance < 256) { duel += 20; pros += 20; evas += 15; }
            else if (distance < 512) { duel += 10; pros += 10; evas += 25; }
            duel += duelBase;
            if (duel > bestDuel) { bestDuel = duel; duelWeapon = 6; }
            pros += prosBase;
            if (pros > bestPros) { bestPros = pros; prosWeapon = 6; }
            evas += evasBase;
            if (evas > bestEvas) { bestEvas = evas; evasWeapon = 6; }
        }
        // This last branch also selects weapon 6.
        if ((weapons & WeaponBit::Elektra) && ps->ammo[Ammo::Elektra] > 0) {
            duel = 15; pros = 0; evas = 5;
            if (ps->ammo[Ammo::Elektra] > 15) { duel = 30; pros = 15; evas = 10; }
            if (ps->ammo[Ammo::Elektra] > 50) { duel += 10; pros += 45; evas += 25; }
            if (ps->ammo[Ammo::Elektra] > 100) { duel += 10; pros += 25; }
            float range = distance;
            if (range > 2000) range = 2000;
            float bonus = range * 0.04;
            duel += bonus;
            duel += duelBase;
            if (duel > bestDuel) { bestDuel = duel; duelWeapon = 6; }
            pros += prosBase;
            if (pros > bestPros) { bestPros = pros; prosWeapon = 6; }
            evas += evasBase;
            if (evas > bestEvas) { bestEvas = evas; evasWeapon = 6; }
        }
        // Return the base weights alongside the weapons chosen by the adjusted scores.
        if (duelOut) *duelOut = duelWeapon;
        if (duelWeight) *duelWeight = duelBase;
        if (prosOut) *prosOut = prosWeapon;
        if (prosWeight) *prosWeight = prosBase;
        if (evasOut) *evasOut = evasWeapon;
        if (evasWeight) *evasWeight = evasBase;
    } SHINE_UNGUARD
}
