#include "ai_weapon_helpers.h"
#include "bot_path.h"
#include "entity_client.h"
#include "guard.h"
#include "server_trace.h"
#include "server_services.h"

extern "C" {
extern NetworkCvar g_cvar_sv_gravity, g_cvar_pl_maxspeed;
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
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
        obj->moveTo = 0;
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
                        0, use, 0, 3, 0, 0, 0, 0, 0);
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
    case 0:
        if (bot->health > 90 && ps->autoHealActive) return false;
        break;
    case 1: case 2: case 3:
        if (bot->health > 95) return false;
        break;
    case 4:
        if (bot->health > 180) return false;
        break;
    case 5: if (ps->ammo[3] > 190.0) return false; break;
    case 6: if (ps->ammo[0] > 47.5) return false; break;
    case 7: if (ps->ammo[1] > 47.5) return false; break;
    case 8: if (ps->ammo[4] > 51.3) return false; break;
    case 9: if (ps->ammo[2] > 190.0) return false; break;
    case 10: if (ps->ammo[5] > 28.5) return false; break;
    case 11: if (ps->ammo[6] > 190.0) return false; break;
    // The first four weapon checks fall through in this order.
    case 14: if ((ps->stats[7] & 64) && ps->ammo[2] >= 200) return false;
    case 15: if ((ps->stats[7] & 256) && ps->ammo[2] >= 200) return false;
    case 17: if ((ps->stats[7] & 2) && ps->ammo[3] >= 200) return false;
    case 16: if ((ps->stats[7] & 128) && ps->ammo[6] >= 200) return false;
    case 18: if ((ps->stats[7] & 4) && ps->ammo[0] >= 50) return false; break;
    case 20: if ((ps->stats[7] & 8) && ps->ammo[4] >= 54) return false; break;
    case 22: if ((ps->stats[7] & 32) && ps->ammo[1] >= 50) return false; break;
    case 25: if ((ps->stats[7] & 16) && ps->ammo[5] >= 30) return false; break;
    case 29: case 30:
        if (ps->stats[4] > 180) return false;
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
        CIdealObject* state = obj->GetCircumstance("C_ItemState", (CEntity*)obj->item);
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
        if (child && child->thinkList.next && ((CIdealObject*)child->thinkList.next)->type == 3)
            obj->ScheduleNextThink(g_flServer_game_time + 0.2);
    } SHINE_UNGUARD
}

void AICallback_Fighting_Event_Entry(CIdealObjective* obj, void* event, void* out) {
    SHINE_GUARD("AIF_OBJ_Fighting_Event_Entry") {
        IdealEventRecord* e = (IdealEventRecord*)event;
        if (!e) return;
        obj->ValidateEnemy();
        switch (e->type) {
        case 6:
            if (e->target && e->target == obj->enemy) {
                ((CIdealProcedure*)out)->result = 0;
                obj->deleted = 1;
            }
            break;
        case 27:
            switch (e->subtype) {
            case 1: case 4:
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
        if ((world->motionFlags & 8) && (main = world->mainObjective) &&
            ((main->getTargets && !main->moveTo) || Path(world).stuck)) {
            double gravity = g_cvar_sv_gravity.numericValue;
            if (fabs(world->owner->velocity[2]) > gravity * 0.3 && _stricmp(main->name, "OB_Landing")) {
                CIdealObject* landing = obj->GetSentence("S_Landing");
                if (landing) {
                    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                        context, landing, 0, 3, 0, 0, 0, 0, 0);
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
    if (!(obj->world->motionFlags & 8)) FAIL_CHECK("NOT_FLY");
    obj->world->controlFlags |= 0x10000;
    obj->world->controlFlags |= 0x200;
    obj->moveTo = 2;
}

static inline bool NearPoint(float* a, float* b, double radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    return z*z + y*y + x*x <= (float)(radius*radius);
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
        NearPoint(((CWaypointNode*)obj->waypoint)->origin, point, 80)) FAIL_CHECK("AT_TARGET_POI");
    result->result = 0;
    obj->world->controlFlags |= 0x10000;
    obj->world->controlFlags |= 0x2000;
    obj->world->controlFlags |= 0x200;
    obj->moveTo = 2;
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
        case 27:
            if ((e->subtype == 3 || e->subtype == 1 || e->subtype == 4 || e->subtype == 5) &&
                obj->nextThink - g_flServer_game_time > 0.1)
                obj->ScheduleNextThink(g_flServer_game_time);
            break;
        case 29:
            if (e->source && e->source == bot && e->subtype == 1)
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
             (nav->path.direct || (nav->path.targets[nav->path.cursor].node->poiType != 7 &&
                                   !nav->path.targets[nav->path.cursor].type)))) {
            if (!bot->currentWaypoint || bot->currentWaypoint->navFlags)
                world->actionButtons |= 0x800;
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

#define ADD_STYLE(sentenceName, goal, weapon, weight) \
    if (weight != -1000) { \
        CIdealObject* sentence = obj->GetSentence(sentenceName); \
        if (sentence) { \
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry( \
                0, sentence, obj, 2, (CEntity*)obj->enemy, 0, weapon, (int)goal, 0); \
            if (op) { \
                op->score = (float)weight; \
                op->child.InsertAfter(&group->child); \
            } \
        } \
    }

#define QUEUE_STYLES \
    CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0); \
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
        if (!child || child->type != 3) return;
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
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", (CEntity*)obj->enemy);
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
                if (RANDOM_UNIT > 0.8 && !(bot->flags & 0x400))
                    obj->world->actionButtons |= 0x800;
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
    CEntity* enemy = (CEntity*)obj->enemy; \
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy)

#define ACCEPT_FIGHT \
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && bot->teamNumber == enemy->teamNumber) \
        END_FIGHT(14, "FIGHTING_END_ENEMY_IS_NOT_ENEMY"); \
    obj->world->controlFlags |= 0x200; \
    bot->enemy = (CEntity*)obj->enemy; \
    if (obj->world->mainObjective == obj) obj->world->controlFlags |= 0x4000; \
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
        if (bot->flags & 0x200) {
            obj->point[0] = bot->origin[0];
            obj->point[1] = bot->origin[1];
            obj->point[2] = bot->origin[2];
            obj->waypoint = obj->world->owner->currentWaypoint;
            obj->moveTo = 2;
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
                if (node->poiType == 7) score -= 200;
                if (!node->neighborCount) score -= 2000;
                else score += node->neighborCount * 80;
                if (!node->envPointCount) score -= 1000;
                else score += node->envPointCount * 8;
                if (!node->coverOrDuel) {
                    score -= 800;
                    score -= node->radius * node->radius / (node->envPointCount + 1);
                }
                if (node->contents & 1) score -= 900;
                if (node->contents & 4) score -= 300;
                if (node->contents & 2) score -= 500;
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
            obj->moveTo = 2;
        } else obj->moveTo = 0;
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
            CEntity* enemy = (CEntity*)obj->enemy;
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
                            obj->moveTo = 1;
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
        case 27:
            if (e->subtype == 3) {
                CIdealObjective* main = obj->world->mainObjective;
                if ((main && main->parentGoal == obj) || !Path(obj->world).stuck) {
                    if (obj->nextThink - g_flServer_game_time > 0.2)
                        obj->ScheduleNextThink(g_flServer_game_time + 0.2);
                } else obj->ScheduleNextThink(g_flServer_game_time);
            }
            break;
        case 29:
            if (e->subtype != 2) return;
            obj->world->RefreshBotVisibleWaypoints();
            int visibleCount = obj->world->visibleCount;
            float visibility = visibleCount * (1.0 / 48);
            if (visibility > 1) visibility = (visibility - 1) * 0.4 + 1;
            if (visibility > 2) visibility = (visibility - 2) * 0.4 + 2;
            CIdealObject* sentence = obj->GetSentence("S_TakeItem");
            CEntity* item = e->target;
            CEntity* bot = obj->world->owner;
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", item);
            if (!item || !state || state->key != (int)item) return;
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(e, sentence, obj, 2, item, 0, 0, 0, 0);
            if (!op) return;
            op->type = 2;
            int failures = (signed char)state->GetStorageByte(4, 3);
            float& priority = *(float*)&op->args[0];
            priority = 0;
            op->score = failures * -50;
            if (op->target->currentWaypoint) {
                CWaypointNode* node = item->currentWaypoint;
                float p = visibility * 0.4;
                p = -(1.0 - p);
                if ((node->contents & 2) && node->triggerCount > 0 && node->triggers[0]->className &&
                    !_stricmp(node->triggers[0]->className, "trigger_hurt") &&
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
                if ((bot->flags & 0x200) && state->lastValue > 0) {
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
