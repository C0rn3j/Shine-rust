#include "ideal_classes.h"
#include "ideal_path_controls.h"
#include "ideal_actor_callbacks.h"
#include "ai_weapon_helpers.h"
#include "registration_targets.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "guard.h"
#include "game_flags.h"
#include "server_services.h"
#include "server_trace.h"
#include "factories/server_objects.h"
#include "waypoint_triggers.h"

extern int g_nWaypoint_search_gen;

extern "C" {
double __cdecl fabs(double);
double __cdecl sqrt(double);
#pragma intrinsic(fabs, sqrt)
extern int g_nAiCtfFlagStatusLine;
extern int g_nAiCtfMainThinkLine;
extern int g_nAiCtfCommanderCheckLine;
extern int g_nAiCtfCarrierCheckLine;
extern int g_nCtf_base_defender_check_line;
extern int g_nDomAiLine_Main_Think;
extern int g_nDomAiLine_Commander_Check;
extern int g_nDomAiLine_FREE_WALKER_Check;
extern int g_nDomAiLine_CHECK_POINT_Check;
extern int g_nDomAiLine_POINTS_DEFENDER_Check;
extern int g_nDomAiLine_ATTACK_ENEMY_POINTS_Check;
extern int g_nAiAssMainThinkLine;
extern int g_nAiAssCommanderCheckLine;
extern int g_nAiAssCarrierCheckLine;
extern int g_nAiAssBaseDefenderCheckLine;
extern int g_nAiAssBaseDefenderThinkLine;
extern int g_nAiEeControlThinkLine;

__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
unsigned GetEntityUsableWeaponsMask(CEntity*);
extern CEntity** g_ppServer_entities;
extern int g_nServer_max_clients;
CItemDef* FindItemDefinitionByClassName(char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl _strupr(char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) int __cdecl rand();
unsigned __cdecl strlen(const char*);
#pragma intrinsic(strcpy, strlen)

// These tables have separate writable storage for each game mode.
#define MAIN_FLOATS(pause) { \
    {"START_COMMANDER_PAUSE", 0.2f, 0}, {"COMMANDER_PAUSE", pause, 1}, \
    {"THINK_DELAY", 0.2f, 2}, {0} \
}
#define COMMANDER_FLOATS { \
    {"FAVOURITE_ENTERTAINMENT", 0, 0}, \
    {"CARRIER_PART_1", 0.2f, 1}, {"DEFENSE_PART_1", 0.2f, 2}, \
    {"DEFENSE_CARRIER_PART_1", 0.45f, 3}, {"FLAG_RETURN_PART_1", 0.15f, 4}, \
    {"CARRIER_PART_2", 0.1f, 5}, {"DEFENSE_PART_2", 0.2f, 6}, \
    {"DEFENSE_CARRIER_PART_2", 0.65f, 7}, {"FLAG_RETURN_PART_2", 0.15f, 8}, \
    {"CARRIER_PART_3", 0.4f, 9}, {"DEFENSE_PART_3", 0.1f, 10}, \
    {"DEFENSE_CARRIER_PART_3", 0.1f, 11}, {"FLAG_RETURN_PART_3", 0.4f, 12}, \
    {"CARRIER_PART_4", 0.1f, 13}, {"DEFENSE_PART_4", 0.2f, 14}, \
    {"DEFENSE_CARRIER_PART_4", 0.1f, 15}, {"FLAG_RETURN_PART_4", 0.6f, 16}, {0} \
}
IdealFloatSpec g_aCtfMainFloatTable[] = MAIN_FLOATS(60);
IdealFloatSpec g_aCtfCommanderFloatTable[] = COMMANDER_FLOATS;
IdealFloatSpec g_aDomMainFloatTable[] = MAIN_FLOATS(600);
IdealFloatSpec g_aDomCommanderFloatTable[] = COMMANDER_FLOATS;
IdealFloatSpec g_aAssMainFloatTable[] = MAIN_FLOATS(60);
IdealFloatSpec g_aAssCommanderFloatTable[] = COMMANDER_FLOATS;
#undef COMMANDER_FLOATS
#undef MAIN_FLOATS

static inline void InitTeam(CIdealObject* obj, char* name) {
    if (obj->type != 5) return;
    obj->extended = (CIdealExtendedData*)CIdealExtendedDataMetadata::registry.Create(
        name, (int*)0, (int*)0);
    if (obj->extended) obj->extended->owner = obj;
}

void AICallback_CTF_C_TeamState_Init(CIdealObject* obj) {
    InitTeam(obj, "CTF_TeamInfo");
}

void AICallback_DOM_C_TeamState_Init(CIdealCircumstance* obj) {
    InitTeam(obj, "DOM_TeamInfo");
}

void AICallback_ASS_C_TeamState_Init(CIdealObject* obj) {
    InitTeam(obj, "ASS_TeamInfo");
}

void AICallback_ASS_C_TeamState(CIdealCircumstance* obj) {
    obj->lastValue = 0;
}

static inline void InitMain(CIdealObject* obj, IdealFloatSpec* table) {
    if (obj->type != 3) return;
    obj->BuildIndexedFloatTable(table);
    float delay = obj->GetIndexedFloat(0);
    obj->SetStorageDword(0, (int)((int)g_flServer_game_time + delay));
}

void AICallback_CTF_Main_Init(CIdealObject* obj) {
    InitMain(obj, g_aCtfMainFloatTable);
}

void AICallback_DOM_Main_Init(CIdealObjective* obj) {
    InitMain(obj, g_aDomMainFloatTable);
}

void AICallback_ASS_Main_Init(CIdealObject* obj) {
    InitMain(obj, g_aAssMainFloatTable);
}

void AICallback_CTF_Commander_Init(CIdealObject* obj) {
    if (obj->type == 3) obj->BuildIndexedFloatTable(g_aCtfCommanderFloatTable);
}

void AICallback_DOM_Commander_Init(CIdealObjective* obj) {
    if (obj->type == 3) obj->BuildIndexedFloatTable(g_aDomCommanderFloatTable);
}

void AICallback_ASS_Commander_Init(CIdealObject* obj) {
    if (obj->type == 3) obj->BuildIndexedFloatTable(g_aAssCommanderFloatTable);
}

void AICallback_ASS_Main_Check(CIdealObjective* obj, void*, void* result) {
    ((CIdealProcedure*)result)->result = 0;
    if (obj->type == 3) {
        obj->parent = 0;
        obj->parentGoal = 0;
        obj->prevMainGoal = 0;
        obj->prevGoal = 0;
    }
}

bool CTFPlayerHasOwnTeamFlagInventory(CEntity* entity) {
    if (!entity || !entity->playerState) return false;
    CItemDef* flag;
    short team = entity->playerState->persistent[1];
    if (team == 1) {
        flag = FindItemDefinitionByClassName("team_CTF_redflag");
        if (!flag) return false;
    } else if (team == 2) {
        flag = FindItemDefinitionByClassName("team_CTF_blueflag");
        if (!flag) return false;
    } else return false;
    if (entity->playerState->powerups[flag->ammoType] != 0) return true;
    return false;
}

int GetCtfFlagCarryStatus(int team);

CEntity* CTFFindUnflaggedOpposingTeamFlag(int team) {
    char* name;
    if (team == 1) name = "team_CTF_blueflag";
    else if (team == 2) name = "team_CTF_redflag";
    else return 0;
    CEntity* flag = FindNextEntityByStringField(0, 0x8c, name);
    while (flag && (flag->spawnFlags & DROPPED_ITEM))
        flag = FindNextEntityByStringField(flag, 0x8c, name);
    return flag;
}

int GetClientActiveOverlayMode() {
    if (g_pAssault_red_flag_entity && !(g_pAssault_red_flag_entity->serverFlags & 1)) return 0;
    return 1 + (g_pAssault_dropped_flag_entity != 0);
}

CEntity* GetTeamFlagOrPlayerCountByIndex(int team) {
    if (team == 1) return g_pAssault_blue_flag_entity;
    return team == 2 ? g_pAssault_red_flag_entity : 0;
}

void AICallback_CTF_BaseDefender_Init(CIdealObject* obj) {
    CIdealObjective* main = obj->world->mainObjective;
    CEntity* owner = obj->world->owner;
    if (!main || _stricmp(main->name, "OB_TakeItem")) return;
    main->ValidateItem();
    CEntity* item = (CEntity*)main->item;
    if (!item) return;
    if (item->spawnParam == 34) {
        if (owner->teamNumber == 1) goto defend;
        return;
    }
    if (item->spawnParam != 35 || owner->teamNumber != 2) return;
defend:
    obj->world->SetIdealMainObjective((CIdealObjective*)obj);
}

static inline void Complete(CIdealProcedure* out, char* reason) {
    out->result = 1;
    out->text = reason;
}

static inline void FollowPath(CIdealObjective* obj) {
    obj->moveTo = MOVE_TO_RPOINT;
    if (obj == obj->world->mainObjective) {
        RequestPathFollowing(obj);
    }
}

static inline void CheckRole(CIdealObjective* obj, CIdealProcedure* out, int role, char* reason) {
    if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
    if (obj->parentGoal->GetStorageDword(2) != role) { Complete(out, reason); return; }
    out->result = 0;
    FollowPath(obj);
}

void AICallback_CTF_CarrierDefender_Check(CIdealObjective* obj, int, CIdealObject* out) {
    CheckRole(obj, (CIdealProcedure*)out, 2, "NOT_CTF_CARRIER_DEFENDER");
}

void AICallback_CTF_FlagReturn_Check(CIdealObjective* obj, int, CIdealObject* out) {
    CheckRole(obj, (CIdealProcedure*)out, 4, "NOT_CTF_RETURN_FLAG");
}

void AICallback_DOM_OWNER_DEFENDER_Check(CIdealObjective* obj, void*, CIdealObject* out) {
    CheckRole(obj, (CIdealProcedure*)out, 2, "NOT_DOM_OWNER_DEFENDER");
}

void AICallback_ASS_FlagReturn_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CheckRole(obj, out, 4, "NOT_ASS_RETURN_FLAG");
}

void AICallback_ASS_CarrierDefender_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
    if (obj->parentGoal->GetStorageDword(2) != 2) {
        Complete(out, "NOT_ASS_CARRIER_DEFENDER");
        return;
    }
    FollowPath(obj);
    out->result = 0;
}

void AICallback_DOM_OTHER_ATTACKER_Check(CIdealObjective* obj, void*, CIdealObject* result) {
    CIdealProcedure* out = (CIdealProcedure*)result;
    if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
    if (obj->parentGoal->GetStorageDword(2) != 3) {
        Complete(out, "NOT_DOM_OTHER_ATTACKER");
        return;
    }
    if (!obj->enemy) { Complete(out, "NO_ENEMY"); return; }
    CIdealObject* state = obj->GetCircumstance("C_EnemyState", (CEntity*)obj->enemy);
    if (state && state->ReadFloat(6) <= 0) { Complete(out, "ENEMY_DIE!"); return; }
    out->result = 0;
}

void AICallback_DOM_R_CHECK_POINT(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    int category = op->prototype->objectType;
    switch (category) {
    case 1:
        switch (op->prototype->subtype) {
        case 2: case 3: case 4: op->score -= 6000; break;
        }
        break;
    case 2: op->score -= 6000; break;
    case 6: op->score -= 36000; break;
    }
}

void AICallback_DOM_S_Check_Point(CIdealSentence* sentence) {
    if (!sentence) return;
    CIdealObject* parent = sentence->operation->source;
    CIdealObjective* goal = sentence->world->AIFindOrCreateObjective("DOM_OB_Check_Point", 1, 2, parent);
    if (goal) {
        goal->item = sentence->operation->target;
        goal->moveTo = MOVE_TO_TARGITEM;
        goal->parentGoal = parent;
    }
}

static inline void UpdateSoldier(CIdealObject* obj, IdealEventRecord* event, char* name, bool checkType) {
    if (!event || !event->target || (checkType && event->targetType != 41)) return;
    if (!obj->GetCircumstance("C_EnemyState", event->target)) return;
    CIdealObject* team = obj->GetCircumstance(name, 0);
    if (!team) return;
    CIdealExtendedData* data = team->extended;
    if (data) {
        data->pointers[0] = event;
        data->Dispatch(0);
    }
}

void AICallback_CTF_S_UpdateSoldier(CIdealObject* obj, int event) {
    UpdateSoldier(obj, (IdealEventRecord*)event, "CTF_C_TeamState", false);
}

void AICallback_DOM_S_UpdateSoldier(CIdealSentence* obj, DomAiEventPayload* event) {
    UpdateSoldier(obj, (IdealEventRecord*)event, "DOM_C_TeamState", true);
}

void AICallback_ASS_S_UpdateSoldier(CIdealObject* obj, int event) {
    UpdateSoldier(obj, (IdealEventRecord*)event, "ASS_C_TeamState", true);
}

static inline void InsertTeamMember(CEntity*& first, CEntity* item, float* pos, double zScale) {
    float x = item->origin[0] - pos[0];
    float y = item->origin[1] - pos[1];
    float z = (item->origin[2] - pos[2]) * zScale;
    item->chain = 0;
    item->projectileTimeOffset = z*z + y*y + x*x;
    if (!first) {
        first = item;
        return;
    }
    float dist = item->projectileTimeOffset;
    CEntity* previous = 0;
    CEntity* current = first;
    while (current) {
        if (current->projectileTimeOffset >= dist) break;
        previous = current;
        current = current->chain;
    }
    if (current && current != item) item->chain = current;
    if (previous) {
        if (previous != item) previous->chain = item;
        return;
    }
    first = item;
}

CEntity* FindNearestTeamItemEntity(float* pos, CEntity* self) {
    CEntity* first = 0;
    ShineIntrusiveLink* head = &g_sServerCollisionWorld.list5;
    for (ShineIntrusiveLink* link = head->next; link != head; ) {
        CEntity* bot = (CSBotObject*)((char*)link - 0x4f4);  // CSBotObject::botLink
        link = link->next;
        if (bot->removedOrInvalid || bot->entityType != 41) continue;
        if (g_serverServices.GameRulesGetCurrentType() < 3 || bot->teamNumber != self->teamNumber)
            continue;
        InsertTeamMember(first, bot, pos, 2);
    }
    for (int i = 0; i < g_nServer_max_clients + 1; ++i) {
        CEntity* client = g_ppServer_entities[i];
        if (!client || client->removedOrInvalid || !client->client || (client->flags & 0x400000) ||
            !client->className || !client->playerState) continue;
        if (g_serverServices.GameRulesGetCurrentType() < 3 || client->teamNumber != self->teamNumber)
            continue;
        InsertTeamMember(first, client, pos, 1);
    }
    return first;
}

void AICallback_C_MyTeam(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    CEntity* owner = obj->world->owner;
    float pos[3];
    pos[0] = owner->origin[0];
    pos[1] = owner->origin[1];
    pos[2] = owner->origin[2];
    CEntity* member = FindNearestTeamItemEntity(pos, owner);
    if (member) {
        obj->AllocateStorage();
        int count = 0;
        while (member && count < 24) {
            obj->WriteDword(count, (unsigned)member);
            member = member->chain;
            ++count;
        }
        obj->lastValue = count;
    } else {
        obj->lastValue = 0;
    }
}

#define TEAM_UNGUARD(line) \
    catch (char* message) { throw message; } \
    catch (...) { \
        g_pEngineHost->ReportContext("%s at line %i", functionName, line); \
        throw; \
    }

#define CHECK_COMMANDER(line, first) \
    if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; } \
    line = first; \
    if (obj->parentGoal->GetStorageDword(1) != 1) { Complete(out, "NOT_COMMANDER"); return; } \
    line = first + 7; \
    if (obj->world->mainObjective == obj) { \
        line = first + 9; \
        obj->world->SetIdealMainObjective((CIdealObjective*)obj->parentGoal); \
        line = first + 10; \
        obj->parentGoal->parent = 0; \
        line = first + 11; \
        ((CIdealObjective*)obj->parentGoal)->parentGoal = 0; \
        line = first + 12; \
        ((CIdealObjective*)obj->parentGoal)->prevMainGoal = 0; \
        line = first + 13; \
        ((CIdealObjective*)obj->parentGoal)->prevGoal = 0; \
    } \
    out->result = 0

void AICallback_CTF_Commander_Check(CIdealObjective* obj, int, CIdealObject* result) {
    SHINE_GUARD("AIF_OBJ_CTF_Commander_Check") {
        CIdealProcedure* out = (CIdealProcedure*)result;
        CHECK_COMMANDER(g_nAiCtfCommanderCheckLine, 557);
    } TEAM_UNGUARD(g_nAiCtfCommanderCheckLine)
}

void AICallback_DOM_Commander_Check(CIdealObjective* obj, void*, CIdealObject* result) {
    SHINE_GUARD("DOM_Commander_Check") {
        CIdealProcedure* out = (CIdealProcedure*)result;
        CHECK_COMMANDER(g_nDomAiLine_Commander_Check, 387);
    } TEAM_UNGUARD(g_nDomAiLine_Commander_Check)
}

void AICallback_ASS_Commander_Check(void* value, unsigned, void* result) {
    SHINE_GUARD("AIF_OBJ_ASS_Commander_Check") {
        CIdealObjective* obj = (CIdealObjective*)value;
        CIdealProcedure* out = (CIdealProcedure*)result;
        CHECK_COMMANDER(g_nAiAssCommanderCheckLine, 438);
    } TEAM_UNGUARD(g_nAiAssCommanderCheckLine)
}
#undef CHECK_COMMANDER

void AICallback_DOM_FREE_WALKER_Check(CIdealObjective* obj, void*, CIdealObject* result) {
    SHINE_GUARD("DOM_FREE_WALKER_Check") {
        CIdealProcedure* out = (CIdealProcedure*)result;
        obj->moveTo = MOVE_TO_TARGITEM;
        RequestPathFollowing(obj);
        obj->GetStorageDword(0);
        if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
        if (obj->parentGoal->GetStorageDword(2) != 0) {
            Complete(out, "NOT_DOM_FREE_WALKER");
            return;
        }
        out->result = 0;
    } TEAM_UNGUARD(g_nDomAiLine_FREE_WALKER_Check)
}

void AICallback_DOM_POINTS_DEFENDER_Check(CIdealObjective* obj, void*, CIdealObject* result) {
    SHINE_GUARD("DOM_POINTS_DEFENDER_Check") {
        CheckRole(obj, (CIdealProcedure*)result, 1, "NOT_DOM_POINTS_DEFENDER");
    } TEAM_UNGUARD(g_nDomAiLine_POINTS_DEFENDER_Check)
}

void AICallback_DOM_ATTACK_ENEMY_POINTS_Check(CIdealObjective* obj, void*, CIdealObject* result) {
    SHINE_GUARD("DOM_ATTACK_ENEMY_POINTS_Check") {
        CIdealProcedure* out = (CIdealProcedure*)result;
        obj->moveTo = MOVE_TO_TARGITEM;
        obj->GetStorageDword(0);
        if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
        if (obj->parentGoal->GetStorageDword(2) != 4) {
            Complete(out, "NOT_DOM_ATTACK_ENEMY_POINTS");
            return;
        }
        out->result = 0;
    } TEAM_UNGUARD(g_nDomAiLine_ATTACK_ENEMY_POINTS_Check)
}

void AICallback_DOM_CHECK_POINT_Check(CIdealObjective* obj, void*, CIdealObject* result) {
    SHINE_GUARD("DOM_CHECK_POINT_Check") {
        CIdealProcedure* out = (CIdealProcedure*)result;
        obj->moveTo = MOVE_TO_TARGITEM;
        RequestPathFollowing(obj);
        CEntity* owner = obj->world->owner;
        if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
        if (obj->world->mainObjective != obj) { Complete(out, "NOT_MAIN"); return; }
        if (owner->health <= 0) { Complete(out, "BOT_DIE"); return; }
        if (!obj->item) { Complete(out, "NOT_TARGET"); return; }
        if (((CEntity*)obj->item)->teamNumber == owner->teamNumber) {
            Complete(out, "POINT_ALREADY_CHECKED");
            return;
        }
        if (obj->world->path.stuck && obj->inaccessibleCounter > 3) {
            Complete(out, "NO_TRACE");
            CIdealObject* main = obj->LookupIdealObjectInBucket("DOM_OB_Main", 0, 3, true);
            if (main && obj->item) main->SetStorageDword(6, (unsigned)obj->item);
            return;
        }
        RequestPathFollowing(obj, true);
        obj->moveTo = MOVE_TO_TARGITEM;
        out->result = 0;
    } TEAM_UNGUARD(g_nDomAiLine_CHECK_POINT_Check)
}

extern unsigned g_aFastSqrtMantissaTable[];

// VC6 keeps different temporaries for the pointer and union forms of fast sqrt.
static inline float PointDistance(float* a, float* b) {
    float x = a[0] - b[0];
    float y = a[1] - b[1];
    float z = a[2] - b[2];
    float square = z*z + y*y + x*x;
    unsigned bits = *(unsigned*)&square;
    float distance;
    if (!bits) distance = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        distance = *(float*)&bits;
    }
    return distance;
}

static inline float FastDistance(float* a, float* b) {
    float x = a[0] - b[0];
    float y = a[1] - b[1];
    float z = a[2] - b[2];
    union { float square; unsigned bits; } value;
    value.square = z*z + y*y + x*x;
    unsigned bits = value.bits;
    float distance;
    if (!bits) distance = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        value.bits = bits;
        distance = value.square;
    }
    return distance;
}

static inline float DistanceToFlag(CEntity* owner, CEntity* flag) {
    return PointDistance(owner->origin, flag->origin);
}

void AICallback_CTF_BaseDefender_Check(CIdealObjective* obj, int, CIdealObject* result) {
    SHINE_GUARD("AIF_OBJ_CTF_BaseDefender_Check") {
        CIdealProcedure* out = (CIdealProcedure*)result;
        CEntity* owner = obj->world->owner;
        if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
        if (obj->parentGoal->GetStorageDword(2) != 1) {
            Complete(out, "NOT_CTF_BASE_DEFENDER");
            return;
        }
        if (obj->world->mainObjective == obj) {
            g_nCtf_base_defender_check_line = 1081;
            CEntity* flag = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
            if (flag) {
                g_nCtf_base_defender_check_line = 1085;
                float distance = DistanceToFlag(owner, flag);
                if (obj->world->path.stuck && distance < 250) {
                    g_nCtf_base_defender_check_line = 1090;
                    obj->world->SetIdealMainObjective((CIdealObjective*)obj->parentGoal);
                }
            }
        }
        obj->moveTo = MOVE_TO_RPOINT;
        RequestPathFollowing(obj);
        out->result = 0;
    } TEAM_UNGUARD(g_nCtf_base_defender_check_line)
}

void AICallback_ASS_BaseDefender_Check(void* value, unsigned, void* result) {
    SHINE_GUARD("AIF_OBJ_ASS_BaseDefender_Check") {
        CIdealObjective* obj = (CIdealObjective*)value;
        CIdealProcedure* out = (CIdealProcedure*)result;
        CEntity* owner = obj->world->owner;
        if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
        if (obj->parentGoal->GetStorageDword(2) != 1) {
            Complete(out, "NOT_ASS_BASE_DEFENDER");
            return;
        }
        if (obj->world->mainObjective == obj) {
            g_nAiAssBaseDefenderCheckLine = 840;
            CEntity* flag = GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
            if (flag) {
                g_nAiAssBaseDefenderCheckLine = 844;
                float distance = DistanceToFlag(owner, flag);
                if (obj->world->path.stuck && distance < 250) {
                    g_nAiAssBaseDefenderCheckLine = 849;
                    obj->world->SetIdealMainObjective((CIdealObjective*)obj->parentGoal);
                }
            }
        }
        FollowPath(obj);
        out->result = 0;
    } TEAM_UNGUARD(g_nAiAssBaseDefenderCheckLine)
}

void AICallback_EE_MAN_Control_Think(CIdealObject* value) {
    SHINE_GUARD("AIF_OBJ_EE_Main_Think") {
        CIdealObjective* obj = (CIdealObjective*)value;
        if (obj->GetStorageDword(0) == 1 && (int)obj->GetStorageDword(1) + 5 < g_flServer_game_time)
            obj->SetStorageDword(0, 0);
        obj->nextThink = g_flServer_game_time + 1;
        CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
        CIdealObjective* main = obj->world->mainObjective;
        if (obj->moveTo || _strnicmp(main->name, "EE_OB", 5)) {
            bot->hullRadius = 0;
            bot->hullMinZ = 0;
            bot->flags &= ~BotMovement::NoKnockback;
        }
    } TEAM_UNGUARD(g_nAiEeControlThinkLine)
}

static inline bool WithinFlagRange(float* a, float* b) {
    float x = a[0] - b[0];
    if (fabs(x) > 800) return false;
    float y = a[1] - b[1];
    if (fabs(y) > 800) return false;
    float z = a[2] - b[2];
    if (fabs(z) > 800) return false;
    if (z*z + y*y + x*x > 800*800) return false;
    return true;
}

void AICallback_CTF_BaseDefender_Think(CIdealObject* obj) {
    CEntity* owner = obj->world->owner;
    CEntity* flag = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
    obj->nextThink = g_flServer_game_time + 2;
    if (!flag) return;
    CIdealObjective* main = obj->world->mainObjective;
    if (main == obj) return;
    float distance = DistanceToFlag(owner, flag);
    bool defend = false;
    if (obj->world->path.stuck) defend = true;
    else if ((main->item == g_pCtf_blue_flag_entity || main->item == g_pCtf_red_flag_entity) &&
             main->moveTo == MOVE_TO_TARGITEM) {
        if (WithinFlagRange(owner->origin, ((CEntity*)main->item)->origin)) defend = false;
    } else defend = true;
    if (distance > 450 && defend) obj->world->SetIdealMainObjective((CIdealObjective*)obj);
}

void AICallback_ASS_BaseDefender_Think(void* value) {
    SHINE_GUARD("AIF_OBJ_ASS_BaseDefender_Think") {
        CIdealObjective* obj = (CIdealObjective*)value;
        CEntity* owner = obj->world->owner;
        g_nAiAssBaseDefenderThinkLine = 871;
        CEntity* flag = GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
        if (flag && obj->world->mainObjective != obj) {
            g_nAiAssBaseDefenderThinkLine = 877;
            float distance = DistanceToFlag(owner, flag);
            g_nAiAssBaseDefenderThinkLine = 879;
            bool defend = false;
            if (obj->world->path.stuck) defend = true;
            else {
                g_nAiAssBaseDefenderThinkLine = 883;
                if (g_pAssault_dropped_flag_entity && obj->world->mainObjective &&
                    obj->world->mainObjective->item == g_pAssault_dropped_flag_entity &&
                    obj->world->mainObjective->moveTo == MOVE_TO_TARGITEM &&
                    WithinFlagRange(owner->origin, ((CEntity*)obj->world->mainObjective->item)->origin))
                    defend = false;
            }
            if (distance > 900 && defend && obj->world->mainObjective != obj) {
                g_nAiAssBaseDefenderThinkLine = 896;
                obj->world->SetIdealMainObjective(obj);
            }
        }
        obj->nextThink = g_flServer_game_time + 4;
    } TEAM_UNGUARD(g_nAiAssBaseDefenderThinkLine)
}

void AICallback_EE_MAN_Control_CheckChild(CIdealObject* obj, IdealEventRecord* event) {
    if (!event || !event->extraData) return;
    CEntity* owner = obj->world->owner;
    if (((CIdealObject*)event->extraData)->type != 3) return;
    if (event->param == 6) {
        char model[256];
        strcpy(model, owner->playerState->modelName);
        _strupr(model);
        char* ext = strstr(model, ".SMD");
        if (ext) *ext = 0;
        int start = strlen(model);
        while (start > 0 && model[start - 1] != '\\' && model[start - 1] != '/') --start;
        if (!_stricmp(model + start, "LR300"))
            ServerSpawnTemporaryEventWithParameter(0x2f, owner->origin, 1);
    }
    obj->SetStorageDword(0, 0);
}

static inline void StartCarrier(CIdealObject* obj, char* goalName, char* mainName) {
    if (!obj) return;
    int team = obj->world->owner->playerState->persistent[1];
    char* name;
    if (team == 1) name = "team_CTF_blueflag";
    else if (team == 2) name = "team_CTF_redflag";
    else return;
    CEntity* flag = FindNextEntityByStringField(0, 0x8c, name);
    while (flag && (flag->spawnFlags & DROPPED_ITEM))
        flag = FindNextEntityByStringField(flag, 0x8c, name);
    if (!flag) return;
    obj->GetCircumstance("C_ItemState", flag);
    CIdealObject* parent = ((CIdealSentence*)obj)->operation->source;
    if (parent && parent->type != 3) parent = 0;
    CIdealObjective* goal = obj->world->AIFindOrCreateObjective(goalName, 1, 2, parent);
    if (goal) {
        goal->item = flag;
        goal->moveTo = MOVE_TO_TARGITEM;
    }
    CIdealObject* main = obj->LookupIdealObjectInBucket(mainName, 0, 3, true);
    if (main) main->SetStorageDword(3, 0);
}

void AICallback_CTF_S_Carrier(CIdealObject* obj) {
    StartCarrier(obj, "CTF_OB_Carrier", "CTF_OB_Main");
}

void AICallback_ASS_S_Carrier(CIdealObject* obj) {
    StartCarrier(obj, "ASS_OB_Carrier", "ASS_OB_Main");
}

void HandleDomMainEvent(CIdealObjective* obj, DomAiEventPayload* payload) {
    CEntity* owner = obj->world->owner;
    IdealEventRecord* event = (IdealEventRecord*)payload;
    if (!event) return;
    obj->GetStorageDword(1);
    // The event discriminator is read as a single byte.
    unsigned char type = ((volatile IdealEventRecord*)event)->type;
    switch (type) {
    case 19:
        switch (event->subtype) {
        case 20: {
            obj->SetStorageDword(5, (int)g_flServer_game_time);
            CIdealObject* commander = obj->LookupIdealObjectInBucket("DOM_OB_Commander", 0, 3, true);
            int rank = (int)event->weight;
            int number = event->param;
            if (event->target != owner) {
                if (rank > (int)obj->GetStorageDword(4) ||
                    (rank == obj->GetStorageDword(4) && number > owner->number)) {
                    obj->SetStorageDword(1, 0);
                    if (commander) commander->UnlinkAndDestroy();
                }
            } else {
                if (!commander) {
                    CIdealObjective* goal = obj->world->AIFindOrCreateObjective("DOM_OB_Commander", 1, 2, obj);
                    if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
                }
                obj->SetStorageDword(1, 1);
            }
            break;
        }
        case 26: obj->SetStorageDword(2, 0); break;
        case 27: obj->SetStorageDword(2, 1); break;
        case 28: obj->SetStorageDword(2, 2); break;
        case 29: obj->SetStorageDword(2, 3); break;
        case 30: obj->SetStorageDword(2, 4); break;
        case 31: obj->SetStorageDword(3, 1); break;
        case 32: obj->SetStorageDword(2, event->param); break;
        }
        break;
    }
}

void AICallback_CTF_Main_event_entry(CIdealObject* obj, void* payload) {
    CEntity* owner = obj->world->owner;
    IdealEventRecord* event = (IdealEventRecord*)payload;
    if (!event) return;
    obj->GetStorageDword(1);
    switch (event->type) {
    case 19:
        switch (event->subtype) {
        case 0: {
            obj->SetStorageDword(5, (int)g_flServer_game_time);
            CIdealObject* commander = obj->LookupIdealObjectInBucket("CTF_OB_Commander", 0, 3, true);
            int rank = (int)event->weight;
            int number = event->param;
            if (event->target != owner) {
                if (rank > (int)obj->GetStorageDword(4) ||
                    (rank == obj->GetStorageDword(4) && number > owner->number)) {
                    obj->SetStorageDword(1, 0);
                    if (commander) commander->UnlinkAndDestroy();
                }
            } else {
                if (!commander) {
                    CIdealObjective* goal = obj->world->AIFindOrCreateObjective("CTF_OB_Commander", 1, 2, obj);
                    if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
                }
                obj->SetStorageDword(1, 1);
            }
            break;
        }
        case 6: obj->SetStorageDword(2, 0); break;
        case 7: obj->SetStorageDword(2, 1); break;
        case 8: obj->SetStorageDword(2, 2); break;
        case 9: obj->SetStorageDword(2, 3); break;
        case 10: obj->SetStorageDword(2, 4); break;
        case 11: obj->SetStorageDword(3, 1); break;
        case 12: obj->SetStorageDword(2, event->param); break;
        }
        break;
    case 29:
        switch (event->subtype) {
        case 2: case 4: break;
        default: return;
        }
        if (event->target != g_pCtf_blue_flag_entity && event->target != g_pCtf_red_flag_entity) return;
        CWaypointNode* start = obj->world->owner->currentWaypoint;
        CIdealObject* sentence = obj->GetSentence("S_TakeItem");
        if (!sentence) return;
        CEntity* item = event->target;
        CWaypointNode* reached[256];
        if (start) start->CollectWaypointsBfs(reached, 256, 18);
        float score = 0;
        if (!item) return;
        CWaypointNode* node = item->currentWaypoint;
        if (!node) return;
        if (node->searchGeneration == g_nWaypoint_search_gen) {
            float hops = node->hops;
            if (hops > 64) hops = 64;
            hops = 64 - hops;
            hops = sqrt(hops) * 8.0;
            score = hops * 0.07;
        }
        CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
            event, sentence, obj, 3, item, 0, 0, 0, 0);
        if (op) {
            op->score += 250;
            op->world.InsertAfter(&obj->world->pendingOps);
            op->args[0] = *(int*)&score;
        }
    }
}

void AICallback_ASS_Main_event_entry(CIdealObject* obj, void* payload) {
    CEntity* owner = obj->world->owner;
    IdealEventRecord* event = (IdealEventRecord*)payload;
    if (!event) return;
    obj->GetStorageDword(1);
    switch (event->type) {
    case 19:
        switch (event->subtype) {
        case 40: {
            obj->SetStorageDword(5, (int)g_flServer_game_time);
            CIdealObject* commander = obj->LookupIdealObjectInBucket("ASS_OB_Commander", 0, 3, true);
            int rank = (int)event->weight;
            int number = event->param;
            if (event->target != owner) {
                if (rank > (int)obj->GetStorageDword(4) ||
                    (rank == obj->GetStorageDword(4) && number > owner->number)) {
                    obj->SetStorageDword(1, 0);
                    if (commander) commander->UnlinkAndDestroy();
                }
            } else if (rank < (int)obj->GetStorageDword(4)) {
                if (!commander) obj->world->AIFindOrCreateObjective("ASS_OB_Commander", 1, 2, obj);
                obj->SetStorageDword(1, 1);
            }
            break;
        }
        case 46: obj->SetStorageDword(2, 0); break;
        case 47: obj->SetStorageDword(2, 1); break;
        case 48: obj->SetStorageDword(2, 2); break;
        case 49: obj->SetStorageDword(2, 3); break;
        case 50: obj->SetStorageDword(2, 4); break;
        case 51: obj->SetStorageDword(3, 1); break;
        case 52: obj->SetStorageDword(2, event->param); break;
        }
        break;
    case 29:
        switch (event->subtype) {
        case 2: case 4: break;
        default: return;
        }
        if (event->target != g_pAssault_dropped_flag_entity) return;
        CWaypointNode* start = obj->world->owner->currentWaypoint;
        CIdealObject* sentence = obj->GetSentence("S_TakeItem");
        if (!sentence) return;
        CEntity* item = event->target;
        if (!item) return;
        CWaypointNode* reached[256];
        if (start) start->CollectWaypointsBfs(reached, 256, 18);
        float score = 0;
        CWaypointNode* node = item->currentWaypoint;
        if (!node) return;
        if (node->searchGeneration == g_nWaypoint_search_gen) {
            float hops = node->hops;
            if (hops > 64) hops = 64;
            hops = 64 - hops;
            hops = sqrt(hops) * 8.0;
            score = hops * 0.07;
        }
        CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
            event, sentence, obj, 3, item, 0, 0, 0, 0);
        if (op) {
            op->score += 250;
            op->world.InsertAfter(&obj->world->pendingOps);
            op->args[0] = *(int*)&score;
        }
    }
}

static inline void ScoreCarrierDefender(CIdealRule* rule, bool assault) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    CEntity* owner = rule->world->owner;
    if (!owner) return;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* flag = assault ? GetTeamFlagOrPlayerCountByIndex(owner->teamNumber)
                            : CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
    if (!flag || !rule->GetCircumstance("C_ItemState", flag)) return;
    int powerup = assault ? 3 : 2;
    if (owner->teamNumber == 2) powerup = assault ? 2 : 3;
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy) return;
        CIdealObject* state = rule->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        CEntity* target = (CEntity*)state->ReadDword(8);
        CIdealObjective* parent = (CIdealObjective*)rule->parent;
        if (!parent) return;
        if (target) {
            if (target->teamNumber == owner->teamNumber) op->score += 200;
            if (target->playerState && target->playerState->powerups[powerup] > 0) op->score += 200;
        }
        if (target == parent->carrying) op->score += 600;
        else op->score -= 300;
        switch (op->prototype->subtype) {
        case 2: if (target != parent->carrying) op->score += 200; break;
        case 3: if (target == parent->carrying) op->score += 200; break;
        }
        break;
    }
    }
}

void AICallback_CTF_R_CarrierDefender(CIdealRule* rule) {
    ScoreCarrierDefender(rule, false);
}

void AICallback_ASS_R_CarrierDefender(CIdealRule* rule) {
    ScoreCarrierDefender(rule, true);
}

void AICallback_DOM_R_OWNER_DEFENDER(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    CEntity* owner = rule->world->owner;
    if (!owner) return;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy) return;
        CIdealObject* state = rule->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        CEntity* target = (CEntity*)state->ReadDword(8);
        CIdealObjective* parent = (CIdealObjective*)rule->parent;
        if (!parent) return;
        if (target && target->teamNumber == owner->teamNumber) op->score += 200;
        if (target == parent->defended) op->score += 800;
        else op->score -= 300;
        switch (op->prototype->subtype) {
        case 2: if (target == parent->defended) op->score += 200; break;
        case 3: if (target == parent->defended) op->score += 300; break;
        case 4: op->score -= 300; break;
        }
        break;
    }
    case 2: op->score -= 900; break;
    case 6: op->score -= 800; break;
    }
}

void AICallback_DOM_R_OtherAttacker(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op || !rule->world->owner) return;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy) return;
        CIdealObject* state = rule->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        CIdealObjective* parent = (CIdealObjective*)rule->parent;
        if (!parent) return;
        switch (op->prototype->subtype) {
        case 1:
            if (enemy == parent->enemy) op->score += 500;
            else op->score -= 150;
            break;
        case 2: op->score += 200; break;
        case 3: op->score += 300; break;
        case 4: op->score -= 300; break;
        }
        break;
    }
    case 2: op->score -= 300; break;
    case 6: op->score -= 500; break;
    }
}

void AICallback_ASS_R_Carrier(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CEntity* flag = GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
    if (!flag || !obj->GetCircumstance("C_ItemState", flag)) return;
    int carrying = 0;
    if (obj->parent) carrying = obj->parent->GetStorageDword(1);
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 1: op->score -= 50; break;
        case 2: case 3: case 4: op->score -= 700; break;
        }
        break;
    case 2: op->score = op->score - 200 + carrying * 200; break;
    case 6: op->score += carrying * 400; break;
    }
}

static inline CWaypointNode* RandomClusterPoint(CWaypointCluster* cluster) {
    int count = cluster->pointCount;
    float fraction = (rand() & 32767) * (1.0f / 32767);
    int index = (int)(fraction * count);
    if (index >= count) index = 0;
    return cluster->points[index];
}

static inline void SetObjectivePoint(CIdealObjective* obj, CWaypointNode* node, EMoveToType move,
                                     CEntity* item, bool setItem = true) {
    float point[3];
    point[0] = node->origin[0];
    point[1] = node->origin[1];
    point[2] = node->origin[2];
    obj->waypoint = node;
    if (move == MOVE_TO_TARGITEM) obj->item = item;
    obj->moveTo = move;
    if (move == MOVE_TO_RPOINT && setItem) obj->item = item;
    obj->point[0] = point[0];
    obj->point[1] = point[1];
    obj->point[2] = point[2];
}

void AICallback_DOM_OWNER_DEFENDER_GetTargetsFild(CIdealObjective* obj) {
    if (!obj->defended || !obj->GetCircumstance("C_EnemyState", (CEntity*)obj->defended)) return;
    CWaypointNode* node = ((CEntity*)obj->defended)->currentWaypoint;
    if (node) {
        SetObjectivePoint(obj, node, MOVE_TO_RPOINT, 0, false);
    }
}

void AICallback_CTF_BaseDefender_GetTargetsFild(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    CEntity* flag = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
    if (!flag || !flag->currentWaypoint) return;
    CWaypointNode* node = RandomClusterPoint(flag->currentWaypoint->cluster);
    SetObjectivePoint(obj, node, MOVE_TO_RPOINT, flag);
}

void AICallback_DOM_POINTS_DEFENDER_GetTargetsFild(CIdealObjective* obj) {
    CEntity* item = (CEntity*)obj->GetStorageDword(1);
    CEntity* other = (CEntity*)obj->GetStorageDword(2);
    if (obj->GetStorageDword(0) != 1) {
        obj->SetStorageDword(0, 2);
        item = (CEntity*)obj->GetStorageDword(2);
        other = (CEntity*)obj->GetStorageDword(1);
    }
    if (!item) {
        if (!other) return;
        item = other;
    }
    if (!item->currentWaypoint) return;
    CWaypointNode* node = RandomClusterPoint(item->currentWaypoint->cluster);
    SetObjectivePoint(obj, node, MOVE_TO_RPOINT, item);
}

static inline CWaypointNode* FlagWaypoint(CEntity* flag) {
    return g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph(
        flag->origin, flag->currentWaypoint, flag->groundEntity, &flag->waypointEnvironment, 0);
}

void AICallback_ASS_CarrierDefender_GetTargetsFild(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    int other = 2;
    if (owner->teamNumber == 2) other = 1;
    GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
    GetTeamFlagOrPlayerCountByIndex(other);
    if (obj->carrying && obj->GetCircumstance("C_EnemyState", (CEntity*)obj->carrying)) {
        CWaypointNode* node = ((CEntity*)obj->carrying)->currentWaypoint;
        if (node) SetObjectivePoint(obj, node, MOVE_TO_RPOINT, 0, false);
        return;
    }
    if (GetClientActiveOverlayMode() == 1 && obj->carrying) {
        CWaypointNode* node = ((CEntity*)obj->carrying)->currentWaypoint;
        if (!node) return;
        obj->point[0] = node->origin[0];
        obj->point[1] = node->origin[1];
        obj->point[2] = node->origin[2];
        obj->waypoint = node;
        obj->moveTo = MOVE_TO_RPOINT;
        obj->world->path.stuck = -3;
    } else if (g_pAssault_red_flag_entity) {
        if (!g_pAssault_red_flag_entity->currentWaypoint) {
            CEntity* flag = g_pAssault_red_flag_entity;
            g_pAssault_red_flag_entity->currentWaypoint =
                g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph(
                    flag->origin, 0, flag->groundEntity, &flag->waypointEnvironment, 0);
        }
        if (!g_pAssault_red_flag_entity->currentWaypoint) return;
        obj->moveTo = MOVE_TO_RPOINT;
        obj->waypoint = g_pAssault_red_flag_entity->currentWaypoint;
        obj->point[0] = g_pAssault_red_flag_entity->currentWaypoint->origin[0];
        obj->point[1] = g_pAssault_red_flag_entity->currentWaypoint->origin[1];
        obj->point[2] = g_pAssault_red_flag_entity->currentWaypoint->origin[2];
    }
}

void AICallback_CTF_CarrierDefender_GetTargetsFild(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    int own = owner->teamNumber;
    int other = 2;
    CEntity* ownFlag = g_pCtf_blue_flag_entity;
    CEntity* opposing = g_pCtf_red_flag_entity;
    if (own == 2) {
        other = 1;
        ownFlag = g_pCtf_red_flag_entity;
        opposing = g_pCtf_blue_flag_entity;
    }
    if (!ownFlag || !opposing) return;
    // The second team read precedes both flag searches.
    int team = ((volatile CEntity*)owner)->teamNumber;
    CTFFindUnflaggedOpposingTeamFlag(own);
    CEntity* stand = CTFFindUnflaggedOpposingTeamFlag(other);
    if (obj->carrying && obj->GetCircumstance("C_EnemyState", (CEntity*)obj->carrying)) {
        CWaypointNode* node = ((CEntity*)obj->carrying)->currentWaypoint;
        if (node) SetObjectivePoint(obj, node, MOVE_TO_RPOINT, 0, false);
        return;
    }
    if (team == 1) {
        opposing = g_pCtf_red_flag_entity;
        other = 2;
    } else {
        opposing = g_pCtf_blue_flag_entity;
        other = 1;
    }
    if (GetCtfFlagCarryStatus(other) != 1) {
        CWaypointNode* node = FlagWaypoint(opposing);
        if (node) SetObjectivePoint(obj, node, MOVE_TO_TARGITEM, opposing);
    } else if (stand) {
        obj->waypoint = stand->currentWaypoint;
        if (!stand->currentWaypoint) return;
        obj->point[0] = stand->currentWaypoint->origin[0];
        obj->point[1] = stand->currentWaypoint->origin[1];
        obj->point[2] = stand->currentWaypoint->origin[2];
    }
}

void AICallback_ASS_FlagReturn_GetTargetsFild(CIdealObjective* obj) {
    CEntity* flag = g_pAssault_blue_flag_entity;
    if (!flag) return;
    if (!flag->currentWaypoint) flag->currentWaypoint = FlagWaypoint(flag);
    if (!flag->currentWaypoint) return;
    CWaypointNode* node = RandomClusterPoint(flag->currentWaypoint->cluster);
    if (node) {
        SetObjectivePoint(obj, node, MOVE_TO_RPOINT, flag);
    }
}

void AICallback_ASS_Carrier_GetTargetsFild(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    CEntity* flag = g_pAssault_blue_flag_entity;
    if (GetClientActiveOverlayMode() == 1) {
        CItemDef* def = FindItemDefinitionByClassName("team_CTF_redflag");
        if (owner->playerState->powerups[def->ammoType] != 0 && flag) {
            SetObjectivePoint(obj, FlagWaypoint(flag), MOVE_TO_TARGITEM, flag);
        }
    } else if (obj->world->mainObjective == obj) {
        obj->world->SetIdealMainObjective((CIdealObjective*)obj->parentGoal);
    }
}

void AICallback_CTF_Carrier_GetTargetsFild(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    CEntity* flag;
    char* name;
    int team;
    if (owner->teamNumber == 1) {
        flag = g_pCtf_red_flag_entity;
        name = "team_CTF_blueflag";
        team = 2;
    } else {
        flag = g_pCtf_blue_flag_entity;
        name = "team_CTF_redflag";
        team = 1;
    }
    if (!flag) return;
    if (GetCtfFlagCarryStatus(team) == 1) {
        int powerup = ((CSFlagObject*)flag)->itemDef->ammoType;
        CEntity* stand = FindNextEntityByStringField(0, 0x8c, name);
        while (stand && (stand->spawnFlags & DROPPED_ITEM))
            stand = FindNextEntityByStringField(stand, 0x8c, name);
        if (owner->playerState->powerups[powerup] != 0 && stand) {
            SetObjectivePoint(obj, FlagWaypoint(stand), MOVE_TO_TARGITEM, stand);
            return;
        }
    }
    if (obj->world->mainObjective == obj)
        obj->world->SetIdealMainObjective((CIdealObjective*)obj->parentGoal);
}

void AICallback_CTF_CarrierDefender_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 1;
    CIdealObject* team = obj->GetCircumstance("CTF_C_TeamState", 0);
    if (!team || !team->extended) return;
    CIdealExtendedData* data = team->extended;
    CEntity* flag = g_pCtf_red_flag_entity;
    CEntity* owner = obj->world->owner;
    if (owner->teamNumber == 2) flag = g_pCtf_blue_flag_entity;
    if (!flag) return;
    int powerup = ((CSFlagObject*)flag)->itemDef->ammoType;
    data->args[0] = 0;
    data->Dispatch(2);
    CEntity* carrier = 0;
    for (int i = 0; i < 4; ++i) {
        if (!data->pointers[i]) continue;
        carrier = (CEntity*)data->pointers[i];
        if (obj->GetCircumstance("C_EnemyState", carrier) &&
            carrier->playerState->powerups[powerup] > 0) break;
    }
    if (!carrier) return;
    if (carrier->playerState->powerups[powerup] == 0) carrier = (CEntity*)data->pointers[0];
    obj->carrying = carrier;
    if (obj == obj->world->mainObjective && carrier != owner && carrier->currentWaypoint &&
        (!obj->waypoint || carrier->currentWaypoint->cluster != ((CWaypointNode*)obj->waypoint)->cluster))
        obj->world->path.stuck = -3;
}

void AICallback_CTF_R_FlagReturn(CIdealObjective* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* flag = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
    if (!flag || !obj->GetCircumstance("C_ItemState", flag)) return;
    int flagType = 35;
    if (owner->teamNumber == 2) flagType = 34;
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    CIdealObjective* parent = (CIdealObjective*)obj->parent;
    switch (op->prototype->objectType) {
    case 1:
        if (enemy && parent) {
            if (enemy != parent->enemy) op->score -= 800;
            else op->score += 800;
        }
        break;
    case 6: {
        if (parent && obj->world->mainObjective && parent->enemy == obj->world->mainObjective->enemy) {
            if (item && item->entityType == flagType && (item->spawnFlags & DROPPED_ITEM))
                op->score += 14000;
            else op->score -= 700;
        }
        break;
    }
    }
}

void AICallback_ASS_BaseDefender_GetTargetsFild(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    CEntity* flag = GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
    if (!flag || !flag->currentWaypoint) return;
    float distance = DistanceToFlag(owner, flag);
    if (distance > 400) {
        CWaypointNode* node = RandomClusterPoint(flag->currentWaypoint->cluster);
        SetObjectivePoint(obj, node, MOVE_TO_RPOINT, flag);
    } else if (g_pAssault_blue_flag_entity && g_pAssault_blue_flag_entity->currentWaypoint) {
        obj->point[0] = g_pAssault_blue_flag_entity->currentWaypoint->origin[0];
        obj->point[1] = g_pAssault_blue_flag_entity->currentWaypoint->origin[1];
        obj->point[2] = g_pAssault_blue_flag_entity->currentWaypoint->origin[2];
        obj->moveTo = MOVE_TO_RPOINT;
        obj->item = flag;
        obj->waypoint = g_pAssault_blue_flag_entity->currentWaypoint;
    }
}

void AICallback_ASS_CarrierDefender_Think(CIdealObjective* obj, void* event) {
    obj->nextThink = g_flServer_game_time + 1;
    CIdealObject* team = obj->GetCircumstance("ASS_C_TeamState", 0);
    if (!team || !team->extended) return;
    CIdealExtendedData* data = team->extended;
    int powerup = FindItemDefinitionByClassName("team_CTF_redflag")->ammoType;
    CEntity* owner = obj->world->owner;
    data->args[0] = 0;
    data->Dispatch(2);
    CEntity* carrier = 0;
    for (int i = 0; i < 4; ++i) {
        if (!data->pointers[i]) continue;
        carrier = (CEntity*)data->pointers[i];
        if (obj->GetCircumstance("C_EnemyState", carrier) &&
            carrier->playerState->powerups[powerup] > 0) break;
    }
    if (!carrier) return;
    if (carrier->playerState->powerups[powerup] == 0) carrier = (CEntity*)data->pointers[0];
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", carrier);
    obj->carrying = carrier;
    if (obj != obj->world->mainObjective || carrier == owner) return;
    int status = GetClientActiveOverlayMode();
    if (status == 1) {
        CWaypointNode* node = ((CEntity*)obj->carrying)->currentWaypoint;
        if (node && (!obj->waypoint || node->cluster != ((CWaypointNode*)obj->waypoint)->cluster))
            obj->world->path.stuck = -3;
        return;
    }
    if ((GetEntityUsableWeaponsMask(owner) && owner->health > 60) || status == 2) {
        float point[3];
        point[0] = state->points[0][0];
        point[1] = state->points[0][1];
        point[2] = state->points[0][2];
        float x = point[0] - owner->origin[0];
        float y, z;
        if (fabs(x) > 700 || fabs(y = point[1] - owner->origin[1]) > 700 ||
            fabs(z = point[2] - owner->origin[2]) > 700 || z*z + y*y + x*x > 490000) {
            CIdealObjective* main = obj->world->mainObjective;
            if (!main || _stricmp(main->name, "OB_TakeItem") ||
                obj->world->mainObjective->item == g_pAssault_dropped_flag_entity) return;
            CIdealObject* sentence = obj->GetSentence("S_TakeItem");
            if (!sentence) return;
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                event, sentence, obj, 3, g_pAssault_dropped_flag_entity, 0, 0, 0, 0);
            if (op) {
                op->score += 2500;
                op->world.InsertAfter(&obj->world->pendingOps);
                op->args[0] = 0x3f800000; // 1.0f
            }
        }
    }
}

static inline void PursueCarrier(CIdealObjective* obj, CEntity* owner, CEntity* enemy, float score) {
    obj->enemy = enemy;
    CIdealObject* sentence = obj->GetSentence("S_NewPros");
    if (!sentence) return;
    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
        0, sentence, obj, 2, enemy, 0, GetEntityActiveWeaponIndex(owner), (int)"OB_FightingPros", 0);
    if (op) {
        op->score = score;
        op->child.InsertAfter(&op->child);
        op->world.InsertAfter(&obj->world->pendingOps);
    }
}

void AICallback_ASS_FlagReturn_Think(CIdealObjective* obj, int event) {
    obj->nextThink = g_flServer_game_time + 1;
    int powerup = FindItemDefinitionByClassName("team_CTF_redflag")->ammoType;
    CEntity* owner = obj->world->owner;
    if (obj->world->mainObjective != obj) {
        obj->enemy = 0;
        CIdealCircumstance* nearby = (CIdealCircumstance*)obj->GetCircumstance("C_Nearst_Enemy", 0);
        if (nearby && nearby->lastValue > 0) {
            for (int i = 0; i < nearby->lastValue; ++i) {
                CEntity* enemy = (CEntity*)nearby->ReadDword(i);
                if (!enemy->playerState || enemy->playerState->powerups[powerup] <= 0) continue;
                CIdealObject* state = obj->GetCircumstance("C_EnemyState", enemy);
                if (!state || state->ReadFloat(11) < 30) continue;
                CIdealObjective* main = obj->world->mainObjective;
                if (main && obj->enemy == main->enemy && !_stricmp(main->name, "OB_FightingPros")) return;
                PursueCarrier(obj, owner, enemy, 3700);
                return;
            }
        }
    }
    CIdealObject* sentence = obj->GetSentence("S_TakeItem");
    if (sentence && g_pAssault_dropped_flag_entity && GetClientActiveOverlayMode() == 2) {
        CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
            (void*)event, sentence, obj, 3, g_pAssault_dropped_flag_entity, 0, 0, 0, 0);
        if (op) {
            op->score += 1500;
            op->world.InsertAfter(&obj->world->pendingOps);
            return;
        }
    }
    if ((GetClientActiveOverlayMode() == 0 && owner->playerState->stats[7] > 1 &&
         owner->health > 30 && obj->world->mainObjective != obj &&
         (rand() & 32767) * (1.0f / 32767) > 0.9) || GetClientActiveOverlayMode() == 1)
        obj->world->SetIdealMainObjective(obj);
}

void AICallback_CTF_FlagReturn_Think(CIdealObjective* obj, int event) {
    obj->nextThink = g_flServer_game_time + 1;
    CEntity* owner = obj->world->owner;
    int powerup = 2;
    CEntity* flag = g_pCtf_blue_flag_entity;
    CEntity* other = g_pCtf_red_flag_entity;
    if (owner->teamNumber == 2) {
        flag = g_pCtf_red_flag_entity;
        other = g_pCtf_blue_flag_entity;
        powerup = 3;
    }
    if (!flag || !other) return;
    if (obj->world->mainObjective != obj) {
        obj->enemy = 0;
        CIdealCircumstance* nearby = (CIdealCircumstance*)obj->GetCircumstance("C_Nearst_Enemy", 0);
        if (nearby && nearby->lastValue > 0) {
            for (int i = 0; i < nearby->lastValue; ++i) {
                CEntity* enemy = (CEntity*)nearby->ReadDword(i);
                CIdealObject* state = obj->GetCircumstance("C_EnemyState", enemy);
                if (!state || !state->key || !enemy->playerState ||
                    enemy->playerState->powerups[powerup] <= 0) continue;
                // Keep both time checks and the single-precision timestamp spill.
                volatile float seen = state->ReadFloat(11);
                if (g_flServer_game_time - 30 > seen) {
                    if (owner->health > 45 && seen > g_flServer_game_time - 15.0 &&
                        GetEntityUsableWeaponsMask(owner) && (owner->flags & BotMovement::Grounded)) {
                        CIdealObjective* main = obj->world->mainObjective;
                        if (main != obj && main->parentGoal != obj) {
                            obj->enemy = enemy;
                            obj->world->SetIdealMainObjective(obj);
                        }
                    }
                    break;
                }
                PursueCarrier(obj, owner, enemy, 700);
                return;
            }
        }
    }
    obj->enemy = 0;
    CIdealObject* sentence = obj->GetSentence("S_TakeItem");
    if (!sentence) return;
    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
        (void*)event, sentence, obj, 3, flag, 0, 0, 0, 0);
    if (op) {
        op->score += 1500;
        op->world.InsertAfter(&obj->world->pendingOps);
    }
}

static inline void ReplyToPartner(CEntity* target, CEntity* owner) {
    // Slot60 takes six words. Its third and fourth arguments encode 0.11f and 1.0f.
    IdealEventRecord* reply = (IdealEventRecord*)target->Slot60(39, 0, 0x3de147ae, 0x3f800000, 2, 0);
    if (reply) reply->SetSource(owner);
}

void AICallback_EE_MAN_Control_EventEntry(CIdealObject* obj, int argument) {
    CEntity* owner = obj->world->owner;
    IdealEventRecord* event = (IdealEventRecord*)argument;
    if (!event || owner->health <= 0 || event->type != 40) return;
    switch (event->subtype) {
    case 0:
        if (!event->target || obj->GetStorageDword(0) != 0) return;
        obj->SetStorageDword(0, 1);
        obj->SetStorageDword(1, (int)g_flServer_game_time);
        ReplyToPartner(event->target, owner);
        break;
    case 1: {
        if (!event->target || owner->health <= 1) return;
        if (obj->GetStorageDword(0) != 1 && obj->GetStorageDword(0) != 0) return;
        obj->SetStorageDword(0, 2);
        ReplyToPartner(event->source, owner);
        CIdealObject* process = obj->LookupIdealObjectInBucket("EE_OB_MAN_Process", 0, 3, true);
        obj->SetStorageDword(0, 2);
        if (process) return;
        CIdealObjective* goal = obj->world->AIFindOrCreateObjective("EE_OB_MAN_Process", 1, 0, obj);
        if (goal) {
            goal->ScheduleNextThink(g_flServer_game_time + 0.05);
            goal->defended = event->target;
            goal->SetStorageDword(2, (int)(g_flServer_game_time + 1));
        }
        break;
    }
    }
}

void AICallback_CTF_FlagReturn_GetTargetsFild(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    int other = 2;
    CEntity* ownFlag = g_pCtf_blue_flag_entity;
    CEntity* opposing = g_pCtf_red_flag_entity;
    if (owner->teamNumber == 2) {
        other = 1;
        ownFlag = g_pCtf_red_flag_entity;
        opposing = g_pCtf_blue_flag_entity;
    }
    if (!ownFlag || !opposing) return;
    CEntity* enemy = (CEntity*)obj->enemy;
    if (enemy && enemy->playerState) {
        CIdealObject* state = obj->GetCircumstance("C_EnemyState", enemy);
        if (state && state->key) {
            float seen = state->ReadFloat(11);
            CIdealObject* prediction = obj->GetCircumstance("C_EnemyPredict", enemy);
            if (prediction) {
                CIdealExtendedData* data = prediction->extended;
                float time = g_flServer_game_time + 1;
                data->values[0] = time;
                data->Dispatch(0);
                float point[3];
                point[0] = data->vectors[0][0];
                point[1] = data->vectors[0][1];
                point[2] = data->vectors[0][2];
                float travel = PointDistance(point, owner->origin) * (1.0f / 280);
                if (travel > 2 || g_flServer_game_time - 3 < seen) {
                    if (travel > 4) {
                        data->values[0] = travel + time;
                        data->Dispatch(0);
                        point[0] = data->vectors[0][0];
                        point[1] = data->vectors[0][1];
                        point[2] = data->vectors[0][2] + 32;
                    }
                    CWaypointNode* node = g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph(
                        point, 0, 0, 0, 0);
                    if (node) {
                        obj->moveTo = MOVE_TO_RPOINT;
                        obj->waypoint = node;
                        return;
                    }
                }
            }
        }
    }
    CEntity* flag = CTFFindUnflaggedOpposingTeamFlag(other);
    if (flag && flag->currentWaypoint) {
        CWaypointNode* node = RandomClusterPoint(flag->currentWaypoint->cluster);
        if (node) SetObjectivePoint(obj, node, MOVE_TO_RPOINT, flag);
    }
}

static inline bool WithinPointRange(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}
static inline bool WithinOwnerRange(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + (x*x + y*y) > radius*radius) return false;
    return true;
}

static inline void SwitchPoint(CIdealObjective* obj) {
    if (obj->GetStorageDword(0) == 1) obj->SetStorageDword(0, 2);
    else obj->SetStorageDword(0, 1);
}

void AICallback_DOM_POINTS_DEFENDER_Think(CIdealObjective* obj, void* event) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* owner = obj->world->owner;
    CEntity* item = (CEntity*)obj->GetStorageDword(1);
    CEntity* other = (CEntity*)obj->GetStorageDword(2);
    if (obj->GetStorageDword(0) != 1) {
        obj->SetStorageDword(0, 2);
        item = (CEntity*)obj->GetStorageDword(2);
        other = (CEntity*)obj->GetStorageDword(1);
    }
    if (!item) {
        if (other) item = other;
    } else if (!other) other = item;
    if (item->teamNumber == owner->teamNumber && WithinPointRange(owner->origin, item->origin, 200)) {
        SwitchPoint(obj);
        return;
    }
    if (item->teamNumber != owner->teamNumber) {
        CIdealObject* sentence = obj->GetSentence("DOM_S_Check_Point");
        CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
            event, sentence, obj, 3, item, 0, 0, 0, 0);
        if (op) {
            op->score = 18000;
            op->world.InsertAfter(&obj->world->pendingOps);
            op->args[0] = 0x3f800000; // 1.0f
        }
        return;
    }
    if (other->teamNumber != owner->teamNumber) {
        SwitchPoint(obj);
        return;
    }
    if (!WithinPointRange(owner->origin, item->origin, 1000) && obj->world->mainObjective != obj) {
        obj->world->SetIdealMainObjective(obj);
        obj->SetStorageDword(3, (int)g_flServer_game_time);
    }
}

void AICallback_ASS_R_FlagReturn(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* flag = GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
    if (!flag || !obj->GetCircumstance("C_ItemState", flag)) return;
    int powerup = 2;
    int flagType = 35;
    if (owner->teamNumber == 2) {
        powerup = 3;
        flagType = 34;
    }
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    int status = GetClientActiveOverlayMode();
    CIdealObjective* parent = (CIdealObjective*)obj->parent;
    switch (op->prototype->objectType) {
    case 1:
        if (enemy && enemy->playerState && enemy->playerState->powerups[powerup] > 0) {
            if (op->prototype->subtype == 3) op->score += 4800;
            else op->score -= 1100;
        } else op->score -= 1100;
        if (obj->world->mainObjective && !_stricmp(obj->world->mainObjective->name, "OB_FightingPros") &&
            enemy == parent->enemy) {
            if (!obj->world->path.stuck) op->score -= 4000;
            else op->score += 400;
        }
        if (!obj->world->path.stuck && enemy && parent) {
            if (enemy != parent->enemy) op->score -= 800;
            else op->score += 800;
        }
        break;
    case 2:
        if (status) op->score -= 3100;
        if (parent == obj->world->mainObjective) {
            if (!obj->world->path.stuck) op->score -= 1100;
            else op->score -= 300;
        }
        if (!_stricmp(obj->world->mainObjective->name, "OB_FightingPros")) {
            if (!obj->world->path.stuck) op->score -= 1400;
            else op->score -= 400;
        }
        break;
    case 6:
        if (!status) return;
        if (item && item->spawnParam == 34 && !(item->spawnFlags & DROPPED_ITEM)) {
            op->score -= 3100;
            return;
        }
        if (!parent || !obj->world->mainObjective || parent->enemy != obj->world->mainObjective->enemy)
            return;
        if (!_stricmp(obj->world->mainObjective->name, "OB_FightingPros") && !obj->world->path.stuck)
            op->score -= 5400;
        else if (item && item->spawnParam == flagType && (item->spawnFlags & DROPPED_ITEM))
            op->score += 15400;
        else op->score -= 14000;
        break;
    }
}

static inline void CountCarrierFailures(CIdealObjective* obj) {
    if (obj->world->mainObjective == obj) {
        if (!obj->world->path.stuck) obj->SetStorageDword(1, 0);
        else {
            int misses = obj->GetStorageDword(1) + 1;
            if (misses > 20) misses = 20;
            obj->SetStorageDword(1, misses);
        }
    }
}

static inline float ItemPointDistance(CIdealCircumstance* state, int i, CEntity* owner) {
    float x = state->points[i][0] - owner->origin[0];
    float y = state->points[i][1] - owner->origin[1];
    float z = state->points[i][2] - owner->origin[2];
    float square = z*z + y*y + x*x;
    unsigned bits = *(unsigned*)&square;
    float distance;
    if (!bits) distance = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        distance = *(float*)&bits;
    }
    return distance;
}

static inline float FlagPointDistance(CIdealCircumstance* state, int i, CEntity* owner) {
    float x = state->points[i][0] - owner->origin[0];
    float y = state->points[i][1] - owner->origin[1];
    float z = state->points[i][2] - owner->origin[2];
    union { float square; unsigned bits; } value;
    value.square = z*z + y*y + x*x;
    unsigned bits = value.bits;
    float distance;
    if (!bits) distance = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        value.bits = bits;
        distance = value.square;
    }
    return distance;
}

#define CHECK_ITEM_POINTS(item, measure) \
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", item); \
    if (state) { \
        for (int i = 0; i < state->pointCount; ++i) { \
            float distance = measure(state, i, owner); \
            if (distance < 64) return; \
        } \
    }

#define TAKE_FLAG(line, first) \
    obj->parentGoal->GetStorageDword(3); \
    bool take = true; \
    if (obj->world->mainObjective) { \
        if (!_stricmp(obj->world->mainObjective->name, "OB_TakeItem") && \
            obj->world->mainObjective->item == flag) take = false; \
        if (!_stricmp(obj->world->mainObjective->name, "OB_Landing")) take = false; \
        CHECK_ITEM_POINTS(flag, FlagPointDistance); \
        if (!take) return; \
    } \
    line = first; \
    CIdealObject* sentence = obj->GetSentence("S_TakeItem"); \
    if (sentence) { \
        line = first + 4; \
        CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry( \
            (void*)event, sentence, obj, 3, flag, 0, 0, 0, 0); \
        if (op) { \
            op->score += 1700; \
            line = first + 9; \
            op->world.InsertAfter(&obj->world->pendingOps); \
        } \
    }

void AICallback_ASS_Carrier_Check(void* value, int event, void* result) {
    SHINE_GUARD("AIF_OBJ_ASS_Carrier_Check") {
        CIdealObjective* obj = (CIdealObjective*)value;
        CIdealProcedure* out = (CIdealProcedure*)result;
        obj->moveTo = MOVE_TO_TARGITEM;
        RequestPathFollowing(obj);
        float time = (int)obj->GetStorageDword(0);
        if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
        CountCarrierFailures(obj);
        ((CIdealProcedure*)result)->result = 0;
        CEntity* owner = obj->world->owner;
        CEntity* flag = g_pAssault_dropped_flag_entity;
        if (!flag) flag = g_pAssault_red_flag_entity;
        if (!flag) return;
        CItemDef* def = FindItemDefinitionByClassName("team_CTF_redflag");
        int powerup = def->ammoType;
        if (!owner->playerState->powerups[powerup] && obj->parentGoal->GetStorageDword(2) != 0) {
            Complete((CIdealProcedure*)result, "NOT_ASS_CARRIER");
            return;
        }
        if (GetClientActiveOverlayMode() != 1) {
            obj->parentGoal->GetStorageDword(3);
            bool take = true;
            if (obj->world->mainObjective) {
                if (!_stricmp(obj->world->mainObjective->name, "OB_TakeItem") &&
                    obj->world->mainObjective->item == flag) return;
                if (!_stricmp(obj->world->mainObjective->name, "OB_Landing")) return;
                CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", flag);
                if (state) {
                    for (int i = 0; i < state->pointCount; ++i) {
                        float distance = ItemPointDistance(state, i, owner);
                        if (distance < 64) return;
                    }
                    if (!take) return;
                }
            }
            g_nAiAssCarrierCheckLine = 743;
            CIdealObject* sentence = obj->GetSentence("S_TakeItem");
            if (sentence) {
                g_nAiAssCarrierCheckLine = 747;
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    (void*)event, sentence, obj, 3, flag, 0, 0, 0, 0);
                if (op) {
                    op->score += 1700;
                    g_nAiAssCarrierCheckLine = 752;
                    op->world.InsertAfter(&obj->world->pendingOps);
                }
            }
        } else {
            g_nAiAssCarrierCheckLine = 758;
            if (owner->playerState->powerups[powerup] && obj->world->mainObjective != obj &&
                time + 4 <= g_flServer_game_time && g_pAssault_blue_flag_entity) {
                CHECK_ITEM_POINTS(g_pAssault_blue_flag_entity, ItemPointDistance);
                obj->SetStorageDword(0, (int)g_flServer_game_time);
                obj->world->SetIdealMainObjective(obj);
            }
        }
    } TEAM_UNGUARD(g_nAiAssCarrierCheckLine)
}

void AICallback_CTF_Carrier_Check(CIdealObjective* obj, int event, CIdealObject* result) {
    SHINE_GUARD("AIF_OBJ_CTF_Carrier_Check") {
        CIdealProcedure* out = (CIdealProcedure*)result;
        obj->moveTo = MOVE_TO_TARGITEM;
        RequestPathFollowing(obj);
        float time = (int)obj->GetStorageDword(0);
        if (!obj->parentGoal) { Complete(out, "NO_PARENT_OBJ"); return; }
        out->result = 0;
        CEntity* owner = obj->world->owner;
        int (__cdecl* flagStatus)(int) = GetCtfFlagCarryStatus;
        int team = owner->teamNumber;
        CountCarrierFailures(obj);
        int own;
        CEntity* flag;
        char* name;
        int other;
        if (team == 1) {
            name = "team_CTF_blueflag";
            other = 2;
            own = 1;
            flag = g_pCtf_red_flag_entity;
        } else {
            name = "team_CTF_redflag";
            other = 1;
            own = 2;
            flag = g_pCtf_blue_flag_entity;
        }
        if (!flag) return;
        // A typed call keeps the two VC6 stack cleanups separate inside the guard.
        int status = flagStatus(other);
        int ownStatus = GetCtfFlagCarryStatus(own);
        if (!owner->playerState->powerups[((CSFlagObject*)flag)->itemDef->ammoType] &&
            obj->parentGoal->GetStorageDword(2) != 0) {
            Complete(out, "NOT_CTF_CARRIER");
            return;
        }
        if (status != 1) {
            TAKE_FLAG(g_nAiCtfCarrierCheckLine, 931);
        } else {
            g_nAiCtfCarrierCheckLine = 946;
            int powerup = ((CSFlagObject*)flag)->itemDef->ammoType;
            g_nAiCtfCarrierCheckLine = 947;
            if (owner->playerState->powerups[powerup] && obj->world->mainObjective != obj &&
                time + 1.5 <= g_flServer_game_time) {
                CEntity* stand = 0;
                do {
                    stand = FindNextEntityByStringField(stand, 0x8c, name);
                    if (!stand) return;
                } while (stand->spawnFlags & DROPPED_ITEM);
                if (stand) {
                    float extra = 0;
                    if (!GetEntityUsableWeaponsMask(owner)) extra = 100;
                    if (owner->health < 55) extra += (100 - owner->health) * 2;
                    if (ownStatus == 1 && WithinPointRange(owner->origin, stand->origin, 400 + extra) &&
                        !_stricmp(obj->world->mainObjective->name, "OB_TakeItem")) return;
                    CHECK_ITEM_POINTS(stand, ItemPointDistance);
                    obj->SetStorageDword(0, (int)g_flServer_game_time);
                    obj->world->SetIdealMainObjective(obj);
                }
            }
        }
    } TEAM_UNGUARD(g_nAiCtfCarrierCheckLine)
}
#undef CHECK_ITEM_POINTS
#undef TAKE_FLAG

void AICallback_CTF_R_Carrier(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* flag = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
    if (!flag || !obj->GetCircumstance("C_ItemState", flag)) return;
    CIdealObject* parent = obj->parent;
    int carrying = 0;
    if (parent) carrying = parent->GetStorageDword(1);
    CEntity* opposing = g_pCtf_red_flag_entity;
    int powerup = 3;
    int other = 2;
    int team = 1;
    if (owner->teamNumber == 2) {
        other = 1;
        powerup = 2;
        team = 2;
        opposing = g_pCtf_blue_flag_entity;
    }
    int status = GetCtfFlagCarryStatus(other);
    int ownStatus = GetCtfFlagCarryStatus(team);
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    switch (op->prototype->objectType) {
    case 1: {
        if (status != 1 && obj->world->mainObjective &&
            !_stricmp(obj->world->mainObjective->name, "OB_TakeItem")) {
            obj->world->mainObjective->ValidateItem();
            CEntity* target = (CEntity*)obj->world->mainObjective->item;
            if (target && target == opposing && op->prototype->subtype != 1) {
                op->inactive = 1;
                return;
            }
        }
        CIdealObject* state = obj->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        CEntity* target = (CEntity*)state->ReadDword(8);
        switch (op->prototype->subtype) {
        case 1:
            op->score -= 50;
            if (target == owner) op->score += 150;
            break;
        case 2: case 3: case 4: op->score -= 700; break;
        }
        break;
    }
    case 2: op->score = op->score - 200 + carrying * 200; break;
    case 6:
        op->score += carrying * 400;
        if (!item) return;
        if (!ownStatus && !owner->playerState->powerups[powerup] &&
            !GetEntityUsableWeaponsMask(owner) && item->spawnParam > 12 && item->spawnParam <= 28)
            op->score += 4000;
        if (status == 1 && ownStatus == 1 && owner->playerState->powerups[powerup]) {
            CEntity* stand = CTFFindUnflaggedOpposingTeamFlag(team);
            if (item != stand && stand && WithinPointRange(item->origin, stand->origin, 1200)) {
                float distance = DistanceToFlag(item, stand);
                if (distance > 900) distance = 900;
                float score = (900 - distance) * 10;
                if (item->spawnParam >= 0 && item->spawnParam <= 4) score *= 1.5;
                if (item->spawnParam >= 29 && item->spawnParam <= 30) score *= 2;
                op->score += score;
            }
        }
        break;
    }
}

__declspec(dllimport) double __cdecl ceil(double);
void __cdecl WriteIdealTraceLogFileFormatted(CIdealWorld*, const char*, ...);

// CEntity::Slot60 passes the lifetime and weight as two 32-bit words.
static inline IdealEventRecord* TeamOrder(CEntity* soldier, int subtype) {
    const int duration = 0x3e4ccccd;  // 0.2f
    const int weight = 0x3f800000;    // 1.0f
    return (IdealEventRecord*)soldier->Slot60(19, subtype, duration, weight, 2, 0);
}

static inline void AssignRole(CIdealExtendedData* data, CEntity* bot, int role, CEntity* owner) {
    data->pointers[0] = bot;
    data->args[0] = role;
    data->args[3] = 0;
    data->Dispatch(3);
    IdealEventRecord* order = TeamOrder(bot, 52);
    if (order) {
        order->param = role;
        order->SetTarget(owner);
    }
}

void AICallback_ASS_Commander_Think(CIdealObjective* obj, int, CIdealProcedure* result) {
    obj->nextThink = g_flServer_game_time + 0.2;
    if (obj->parentGoal->GetStorageDword(1) != 1) return;
    CEntity* owner = obj->world->owner;
    CIdealCircumstance* team = (CIdealCircumstance*)obj->GetCircumstance("C_MyTeam", 0);
    if (team) {
        for (int i = 0; i < team->lastValue; ++i) {
            CEntity* bot = (CEntity*)team->ReadDword(i);
            if (!bot) continue;
            CIdealObject* state = obj->GetCircumstance("C_EnemyState", bot);
            if (!state || !state->key) continue;
            IdealEventRecord* order = TeamOrder(bot, 40);
            if (order) {
                order->param = owner->number;
                if (obj->parentGoal) order->weight = (int)obj->parentGoal->GetStorageDword(4);
                order->SetTarget(owner);
            }
        }
    }
    int number = obj->world->owner->teamNumber;
    int mode = 1;
    if (GetClientActiveOverlayMode()) mode = 4;
    CIdealObject* state = obj->GetCircumstance("ASS_C_TeamState", 0);
    if (!state) return;
    CIdealExtendedData* data = state->extended;
    if (!data) return;
    if (!team) return;
    int count = (int)team->lastValue;
    int available = 0;
    CItemDef* definition = FindItemDefinitionByClassName("team_CTF_redflag");
    int powerup = definition->ammoType;
    CEntity* members[24];
    for (int i = 0; i < count; ++i) {
        CEntity* bot = members[i] = (CEntity*)team->ReadDword(i);
        if (!bot) continue;
        CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
        if (!enemy || !enemy->key) members[i] = 0;
        else if (bot->entityType != 41) members[i] = 0;
        else if (number == 1 && bot->playerState && bot->playerState->powerups[powerup]) members[i] = 0;
        else ++available;
    }
    int first, second, needFirst, needSecond;
    if (number == 1) {
        if (mode == 1) {
            first = 0;
            second = 2;
            needFirst = (int)ceil(available * 0.1);
            needSecond = (int)ceil(available * 0.9);
        } else {
            first = 2;
            second = 0;
            needFirst = available;
            needSecond = 0;
        }
    } else if (mode == 1) {
        first = 1;
        second = 4;
        needFirst = available;
        needSecond = 0;
    } else {
        first = 4;
        second = 1;
        if (available > 3) {
            needFirst = available - 1;
            needSecond = 1;
        } else {
            needFirst = available;
            needSecond = 0;
        }
    }
    for (i = 0; i < count; ++i) {
        CEntity* bot = members[i];
        if (!bot) continue;
        data->pointers[0] = bot;
        data->Dispatch(1);
        int role = (int)data->values[0];
        if (role != 6 && (role == first || role == second)) {
            AssignRole(data, bot, role, owner);
            members[i] = 0;
            --available;
            if (role == first) --needFirst;
            else --needSecond;
            if (available <= 0) break;
        } else {
            if (needFirst > 0) role = first;
            else if (needSecond > 0) role = second;
            else continue;
            AssignRole(data, bot, role, owner);
            members[i] = 0;
            if (role == first) --needFirst;
            else --needSecond;
            if (available <= 0) break;
        }
    }
    result->result = 0;
    int counts[6];
    for (i = 0; i <= 4; ++i) {
        data->args[0] = i;
        data->Dispatch(2);
        int n = 0;
        for (int j = 0; j < 4; ++j) if (data->pointers[j]) ++n;
        counts[i] = n;
    }
    WriteIdealTraceLogFileFormatted(obj->world, "ASS_COMMAND: %i %i %i %i %i\n",
                                    counts[0], counts[1], counts[2], counts[3], counts[4]);
}

// Keep the line stores adjacent to the checks in the guarded callbacks.
#define REMOVE_MODE_OBJECTS(mode, line, first) \
    char description[1024]; \
    line = first; \
    for (int i = 0; i < obj->world->objectCount; ++i) { \
        line = first + 2; \
        if (!obj->world->objects[i]) continue; \
        line = first + 4; \
        if (obj->world->objects[i] == obj) continue; \
        line = first + 6; \
        if (obj->world->objects[i]->deleted) continue; \
        line = first + 8; \
        if (obj->world->objects[i]->type == 8) continue; \
        line = first + 10; \
        if (!obj->world->objects[i]->name) continue; \
        line = first + 12; \
        if (!_strnicmp(obj->world->objects[i]->name, mode, 3)) { \
            obj->world->objects[i]->FormatDebugDescription(description); \
            WriteIdealTraceLogFileFormatted(obj->world, mode "_Main_Think: delete object %s\n", description); \
            line = first + 16; \
            obj->world->objects[i]->UnlinkAndDestroy(); \
        } \
    } \
    line = first + 24; \
    for (i = 0; i < obj->world->secondaryCount; ++i) { \
        line = first + 26; \
        if (!obj->world->secondary[i]) continue; \
        line = first + 28; \
        if (obj->world->secondary[i]->deleted) continue; \
        line = first + 30; \
        if (!obj->world->secondary[i]->name) continue; \
        line = first + 32; \
        if (!_strnicmp(obj->world->secondary[i]->name, mode, 3)) { \
            obj->world->secondary[i]->FormatDebugDescription(description); \
            WriteIdealTraceLogFileFormatted(obj->world, mode "_Main_Think: delete template %s\n", description); \
            line = first + 36; \
            obj->world->secondary[i]->UnlinkAndDestroy(); \
        } \
    } \
    obj->deleted = 1; \
    return

static inline IdealEventRecord* DomOrder(CEntity* bot, int type, int subtype) {
    if (bot->entityType != 41 || bot->spawnParam != 2) return 0;
    return bot->QueueEvent(&((CSVPIdealBotObject*)bot)->world.eventHeap,
                           type, subtype, 0.2f, 1, 2, 0, 1024, 256);
}

#define ELECT_COMMANDER(order) \
    CEntity* owner = obj->world->owner; \
    if ((int)obj->GetStorageDword(0) < g_flServer_game_time || \
        (int)obj->GetStorageDword(5) < g_flServer_game_time - 3) { \
        float pause = obj->GetIndexedFloat(1); \
        float fraction = (rand() & 32767) * (1.0f / 32767); \
        obj->SetStorageDword(0, (int)(fraction * pause + pause * 0.5 + g_flServer_game_time)); \
        obj->SetStorageDword(4, (int)g_flServer_game_time); \
        CIdealCircumstance* team = (CIdealCircumstance*)obj->GetCircumstance("C_MyTeam", 0); \
        if (team) { \
            for (int i = 0; i < team->lastValue; ++i) { \
                CEntity* bot = (CEntity*)team->ReadDword(i); \
                if (!bot) continue; \
                CIdealObject* state = obj->GetCircumstance("C_EnemyState", bot); \
                if (!state || !state->key) continue; \
                IdealEventRecord* msg = order; \
                if (msg) { \
                    msg->param = owner->number; \
                    if (obj->parentGoal) msg->weight = (int)obj->parentGoal->GetStorageDword(4); \
                    msg->SetTarget(owner); \
                } \
            } \
        } \
    }

#define REPORT_TO_TEAM(order) \
    if (team) { \
        for (int i = 0; i < team->lastValue; ++i) { \
            CEntity* bot = (CEntity*)team->ReadDword(i); \
            if (!bot) continue; \
            CIdealObject* state = obj->GetCircumstance("C_EnemyState", bot); \
            if (!state || !state->key) continue; \
            IdealEventRecord* msg = order; \
            if (msg) msg->SetTarget(owner); \
        } \
    }

static inline void StartTeamGoal(CIdealObjective* obj, char* name) {
    CIdealObjective* goal = obj->world->AIFindOrCreateObjective(name, 1, 0, obj);
    if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
}

static inline void UpdateCommander(CIdealObjective* obj, char* name) {
    CIdealObject* commander = obj->LookupIdealObjectInBucket(name, 0, 3, true);
    if (!obj->GetStorageDword(1)) {
        if (commander) commander->UnlinkAndDestroy();
    } else if (!commander) StartTeamGoal(obj, name);
}

static inline void QueueCarrier(CIdealObjective* obj, int event, char* name) {
    CIdealObject* sentence = obj->GetSentence(name);
    if (sentence) {
        CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
            (void*)event, sentence, obj, 3, 0, 0, 0, 0, 0);
        if (op) op->world.InsertAfter(&obj->world->pendingOps);
    }
}

#define ASSIGN_FLAG_ROLE(mode) \
    UpdateCommander(obj, mode "_OB_Commander"); \
    int role = obj->GetStorageDword(2); \
    char* name = mode "_OB_Carrier"; \
    switch (role) { \
    case 0: name = mode "_OB_Carrier"; break; \
    case 1: name = mode "_OB_BaseDefender"; break; \
    case 2: name = mode "_OB_CarrierDefender"; break; \
    case 4: name = mode "_OB_FlagReturn"; break; \
    } \
    if (!obj->LookupIdealObjectInBucket(name, 0, 3, true)) StartTeamGoal(obj, name)

void AICallback_ASS_Main_Think(void* value, int event) {
    SHINE_GUARD("AIF_OBJ_ASS_Main_Think") {
        CIdealObjective* obj = (CIdealObjective*)value;
        if (g_serverServices.GameRulesGetCurrentType() != 6) {
            REMOVE_MODE_OBJECTS("ASS", g_nAiAssMainThinkLine, 80);
        }
        ELECT_COMMANDER(TeamOrder(bot, 40));
        bool carrying = false;
        if (owner->playerState && CTFPlayerHasOwnTeamFlagInventory(owner)) carrying = true;
        CIdealCircumstance* team = (CIdealCircumstance*)obj->GetCircumstance("C_MyTeam", 0);
        if (carrying) {
            REPORT_TO_TEAM(TeamOrder(bot, 41));
            if (!obj->world->mainObjective || _stricmp(obj->world->mainObjective->name, "ASS_OB_Carrier"))
                QueueCarrier(obj, event, "ASS_S_Carrier");
        }
        ASSIGN_FLAG_ROLE("ASS");
        float delay = obj->GetIndexedFloat(2);
        obj->nextThink = g_flServer_game_time + delay;
    } TEAM_UNGUARD(g_nAiAssMainThinkLine)
}

void AICallback_DOM_Main_Think(CIdealObjective* value) {
    SHINE_GUARD("DOM_Main_Think") {
        CIdealObjective* obj = value;
        if (g_serverServices.GameRulesGetCurrentType() != 5) {
            REMOVE_MODE_OBJECTS("DOM", g_nDomAiLine_Main_Think, 47);
        }
        ELECT_COMMANDER(DomOrder(bot, 19, 20));
        CIdealCircumstance* team = (CIdealCircumstance*)obj->GetCircumstance("C_MyTeam", 0);
        REPORT_TO_TEAM(DomOrder(bot, 21, 11));
        UpdateCommander(obj, "DOM_OB_Commander");
        int role = obj->GetStorageDword(2);
        char* name = "DOM_OB_FREE_WALKER";
        switch (role) {
        case 0: name = "DOM_OB_FREE_WALKER"; break;
        case 1: name = "DOM_OB_POINTS_DEFENDER"; break;
        case 2: name = "DOM_OB_OWNER_DEFENDER"; break;
        case 3: name = "DOM_OB_OTHER_ATTACKER"; break;
        case 4: name = "DOM_OB_ATTACK_ENEMY_POINTS"; break;
        }
        if (!obj->LookupIdealObjectInBucket(name, 0, 3, true)) StartTeamGoal(obj, name);
        float delay = obj->GetIndexedFloat(2);
        obj->nextThink = g_flServer_game_time + delay;
    } TEAM_UNGUARD(g_nDomAiLine_Main_Think)
}

void AICallback_CTF_Main_Think(CIdealObjective* value, int event) {
    SHINE_GUARD("AIF_OBJ_CTF_Main_Think") {
        CIdealObjective* obj = value;
        if (g_serverServices.GameRulesGetCurrentType() != 3) {
            REMOVE_MODE_OBJECTS("CTF", g_nAiCtfMainThinkLine, 134);
        }
        ELECT_COMMANDER(TeamOrder(bot, 0));
        bool carrying = false;
        if (owner->playerState && CTFPlayerHasOwnTeamFlagInventory(owner)) carrying = true;
        CIdealCircumstance* team = (CIdealCircumstance*)obj->GetCircumstance("C_MyTeam", 0);
        if (carrying) {
            REPORT_TO_TEAM(TeamOrder(bot, 1));
            if (!obj->world->mainObjective || _stricmp(obj->world->mainObjective->name, "CTF_OB_Carrier")) {
                int (__cdecl* flagStatus)(int) = GetCtfFlagCarryStatus;
                int other = 2, own = 1;
                if (owner->teamNumber == 2) { other = 1; own = 2; }
                // A typed call keeps the two VC6 stack cleanups separate inside the guard.
                int status = flagStatus(other);
                int ownStatus = GetCtfFlagCarryStatus(own);
                if (status != 1 || ownStatus != 1 || _stricmp(obj->world->mainObjective->name, "OB_TakeItem") ||
                    !obj->LookupIdealObjectInBucket("CTF_OB_Carrier", 0, 3, true))
                    QueueCarrier(obj, event, "CTF_S_Carrier");
            }
        }
        ASSIGN_FLAG_ROLE("CTF");
        int other = 2;
        CEntity* flag = g_pCtf_red_flag_entity;
        if (owner->teamNumber == 2) { other = 1; flag = g_pCtf_blue_flag_entity; }
        int status = GetCtfFlagCarryStatus(other);
        if (!status) {
            CIdealObject* state = obj->GetCircumstance("C_ItemState", flag);
            if (state && state->ReadFloat(1) > g_flServer_game_time)
                state->WriteFloat(1, g_flServer_game_time - 1);
        } else if (status == 1) {
            CIdealObject* state = obj->GetCircumstance("C_ItemState", flag);
            if (state && state->ReadFloat(1) < g_flServer_game_time)
                state->WriteFloat(1, g_flServer_game_time + 12);
        }
        float delay = obj->GetIndexedFloat(2);
        obj->nextThink = g_flServer_game_time + delay;
    } TEAM_UNGUARD(g_nAiCtfMainThinkLine)
}

#undef ASSIGN_FLAG_ROLE
#undef REPORT_TO_TEAM
#undef ELECT_COMMANDER
#undef REMOVE_MODE_OBJECTS
#undef TEAM_UNGUARD

int GetCtfFlagCarryStatus(int team) {
    if (team == 1 && g_pCtf_blue_flag_entity) {
        g_nAiCtfFlagStatusLine = 83;
        if (g_pCtf_blue_flag_entity->spawnFlags & DROPPED_ITEM) return 2;
        g_nAiCtfFlagStatusLine = 85;
        if ((signed char)g_pCtf_blue_flag_entity->serverFlags & SVF_NOCLIENT) return 1;
        return 0;
    } else if (team == 2 && g_pCtf_red_flag_entity) {
        g_nAiCtfFlagStatusLine = 94;
        if (g_pCtf_red_flag_entity->spawnFlags & DROPPED_ITEM) return 2;
        g_nAiCtfFlagStatusLine = 96;
        if ((signed char)g_pCtf_red_flag_entity->serverFlags & SVF_NOCLIENT) return 1;
        return 0;
    }
    return 0;
}

static inline void CopyTeamPoint(float* dest, float* src) {
    dest[0] = src[0]; dest[1] = src[1]; dest[2] = src[2];
}

static inline float EnemyPointDistance(float* a, float* b) {
    float x = b[0];
    x = a[0] - x;
    float y = a[1] - b[1];
    float z = a[2] - b[2];
    union { float square; unsigned bits; } value;
    value.square = z*z + y*y + x*x;
    unsigned bits = value.bits;
    float distance;
    if (!bits) distance = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        value.bits = bits;
        distance = value.square;
    }
    return distance;
}

static inline void ScoreCluster(CIdealOperationEntry* op, CWaypointCluster* home, CWaypointCluster* target,
                                float same = 200, float adjacent = 150) {
    if (target == home) op->score += same;
    else {
        for (int i = 0; i < home->neighborCount; ++i) {
            if (home->neighbors[i] == target) {
                op->score += adjacent;
                break;
            }
        }
    }
}

void AICallback_DOM_R_PointsDefender(CIdealRule* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)obj->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CIdealObjective* parent = (CIdealObjective*)obj->parent;
    if (!parent) return;
    CEntity* point = (CEntity*)parent->GetStorageDword(1);
    CEntity* other = (CEntity*)parent->GetStorageDword(2);
    if (parent->GetStorageDword(0) != 1) {
        parent->SetStorageDword(0, 2);
        point = (CEntity*)parent->GetStorageDword(2);
        other = (CEntity*)parent->GetStorageDword(1);
    }
    if (!point) {
        if (!other) return;
        point = other;
    }
    CPlayerState* player = owner->playerState;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        float pos[3];
        CopyTeamPoint(pos, state->points[0]);
        float distance = EnemyPointDistance(point->origin, pos);
        if (distance < 1000) op->score += distance * 0.35;
        CWaypointNode* home = point->currentWaypoint;
        if (home) {
            CWaypointNode* node = (CWaypointNode*)state->ReadDword(15);
            if (node) {
                CWaypointCluster* target = node->cluster;
                CWaypointCluster* base = home->cluster;
                if (base && target) ScoreCluster(op, base, target);
            }
        }
        switch (op->prototype->subtype) {
        case 1:
            if (!player->stats[7]) op->score -= 100;
            break;
        case 2:
            if (distance > 700) {
                float bonus = (distance - 700) * 0.5;
                if (bonus > 300) bonus = 300 - bonus;
                op->score += bonus;
            }
            break;
        case 3:
            if (distance < 1000) { distance *= 0.2; op->score += distance; }
            break;
        case 4: {
            float range = FastDistance(owner->origin, point->origin);
            if (range > 600) {
                float bonus = (range - 600) * 0.5;
                if (bonus > 700) bonus = 700;
                op->score += bonus;
            }
            break;
        }
        }
        break;
    }
    case 6: {
        if (!item) return;
        if (obj->world->mainObjective == obj->parent || obj->world->mainObjective->parentGoal == obj->parent)
            op->score -= 2500;
        CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
        if (!state || !state->key) return;
        float distance = FastDistance(point->origin, item->origin);
        if (distance < 400) op->score += 200;
        else {
            if (distance > 1000) distance = 1000;
            op->score -= (distance - 400) * 14;
        }
        if (point->currentWaypoint && item->currentWaypoint)
            ScoreCluster(op, point->currentWaypoint->cluster, item->currentWaypoint->cluster);
        break;
    }
    }
}

void AICallback_CTF_R_BaseDefender(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CPlayerState* player = owner->playerState;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* point = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
    if (!point || !obj->GetCircumstance("C_ItemState", point)) return;
    int powerup = 2;
    if (owner->teamNumber == 2) powerup = 3;
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        float pos[3];
        CopyTeamPoint(pos, state->points[0]);
        float distance = EnemyPointDistance(point->origin, pos);
        if (distance < 1000) op->score += distance * 0.35;
        CWaypointNode* home = point->currentWaypoint;
        if (home) {
            CWaypointNode* node = (CWaypointNode*)state->ReadDword(15);
            if (node) {
                CWaypointCluster* target = node->cluster;
                CWaypointCluster* base = home->cluster;
                if (base && target) ScoreCluster(op, base, target);
            }
        }
        if (enemy->playerState && enemy->playerState->powerups[powerup]) op->score += 1000;
        switch (op->prototype->subtype) {
        case 1:
            if (!player->stats[7]) op->score -= 100;
            break;
        case 2:
            if (distance > 700) {
                float bonus = (distance - 700) * 0.5;
                if (bonus > 300) bonus = 300 - bonus;
                op->score += bonus;
            }
            break;
        case 3:
            if (distance < 1000) { distance *= 0.2; op->score += distance; }
            break;
        case 4: {
            float range = FastDistance(owner->origin, point->origin);
            if (range > 600) {
                float bonus = (range - 600) * 0.5;
                if (bonus > 700) bonus = 700;
                op->score += bonus;
            }
            break;
        }
        }
        break;
    }
    case 2: {
        float distance = PointDistance(owner->origin, point->origin);
        if (distance > 200) op->score -= 2000;
        break;
    }
    case 6: {
        if (!item) return;
        if (obj->world->mainObjective == obj->parent)
            op->score -= 1200;
        CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
        if (!state || !state->key) return;
        float distance = FastDistance(point->origin, item->origin);
        if (distance < 400) op->score += 400;
        else {
            if (distance > 1200) distance = 1200;
            op->score -= (distance - 400) * 12;
        }
        if (point->currentWaypoint && item->currentWaypoint)
            ScoreCluster(op, point->currentWaypoint->cluster, item->currentWaypoint->cluster);
        break;
    }
    }
}

void AICallback_ASS_R_BaseDefender(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CPlayerState* player = owner->playerState;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* point = GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
    if (!point || !obj->GetCircumstance("C_ItemState", point)) return;
    int powerup = 2;
    if (owner->teamNumber == 2) powerup = 3;
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    CIdealObject* parent = obj->parent;
    float range = FastDistance(owner->origin, point->origin);
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        float pos[3];
        CopyTeamPoint(pos, state->points[0]);
        float distance = EnemyPointDistance(point->origin, pos);
        if (distance < 1200) op->score += (1200 - distance) * 4.35;
        CWaypointNode* home = point->currentWaypoint;
        if (home) {
            CWaypointNode* node = (CWaypointNode*)state->ReadDword(15);
            if (node) {
                CWaypointCluster* target = node->cluster;
                CWaypointCluster* base = home->cluster;
                if (base && target) ScoreCluster(op, base, target, 400, 250);
            }
        }
        if (enemy->playerState && enemy->playerState->powerups[powerup]) op->score += 11500;
        switch (op->prototype->subtype) {
        case 1:
            if (!player->stats[7]) op->score -= 100;
            break;
        case 2:
            if (distance > 700) {
                float bonus = (distance - 700) * 0.5;
                if (bonus > 300) bonus = 300 - bonus;
                op->score += bonus;
            }
            break;
        case 3:
            if (distance < 1000) op->score += (1000 - distance) * 2;
            break;
        case 4: {
            if (range > 600) {
                float bonus = (range - 600) * 0.5;
                if (bonus > 700) bonus = 700;
                op->score -= bonus;
            }
            break;
        }
        }
        break;
    }
    case 2:
        if (parent == obj->world->mainObjective && !obj->world->path.stuck) op->score -= 1000;
        if (!obj->world->path.stuck) {
            op->score -= 3000;
            if (range < 200) op->score += 200 - range;
        } else op->score -= 1100;
        if (!_stricmp(obj->world->mainObjective->name, "OB_FightingPros")) {
            if (!obj->world->path.stuck) op->score -= 1400;
            else op->score -= 400;
        }
        break;
    case 6: {
        if (!item) return;
        if (obj->world->mainObjective == parent && !obj->world->path.stuck)
            op->score -= 15000;
        CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
        if (!state || !state->key) return;
        float distance = FastDistance(point->origin, item->origin);
        if (distance < 700) op->score += 200;
        else {
            if (distance > 1500) distance = 1500;
            op->score = op->score - (distance - 700) * 1.5 + (distance - range - 800);
        }
        if (obj->world->mainObjective && obj->world->mainObjective->name) {
            if (!_stricmp(obj->world->mainObjective->name, "OB_Walk")) op->score += 300;
            else if (!_stricmp(obj->world->mainObjective->name, "OB_FightingPros")) op->score -= 1500;
        }
        if (point->currentWaypoint && item->currentWaypoint)
            ScoreCluster(op, point->currentWaypoint->cluster, item->currentWaypoint->cluster);
        break;
    }
    }
}

float ScoreBotItemGoalVariantD(int, CEntity*, CIdealObject*, CEntity*);
float EvaluateBotCombatPower(CEntity*);
float EvaluateEnemyThreatPower(CIdealObject*, float*);

static inline void RelativePoint(float* point, float* origin) {
    point[0] -= origin[0]; point[1] -= origin[1]; point[2] -= origin[2];
}

void AICallback_R_Gregor_BaseGetItem(CIdealObject* obj, int, int, int) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CPlayerState* player = owner->playerState;
    switch (op->prototype->objectType) {
    case 1: {
        CEntity* enemy = op->target;
        float delta[3];
        float threat = 0;
        float power = EvaluateBotCombatPower(owner);
        float health = 75;
        if (enemy) {
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
            if (state && state->key) {
                delta[0] = state->points[0][0];
                delta[1] = state->points[0][1];
                delta[2] = state->points[0][2];
                delta[0] -= owner->origin[0];
                delta[1] -= owner->origin[1];
                delta[2] -= owner->origin[2];
                threat = EvaluateEnemyThreatPower(state, delta);
                health = state->ReadFloat(6);
            }
        }
        switch (op->prototype->subtype) {
        case 2: case 3:
            if (!player->stats[7]) op->score -= 120;
            else if (!(player->stats[7] & 0xe8)) op->score -= 70;
            if (player->stats[4] < 20 && owner->health < 30) op->score -= 100;
            else if (player->stats[4] >= 50 && owner->health >= 25) op->score += 50;
            else op->score -= 50;
            if (owner->health < 20) op->score -= 100;
            else if (owner->health < 50) op->score -= 10;
            if (!enemy) return;
            if (health < owner->health) op->score += 40;
            if (health < 75) {
                switch (op->prototype->subtype) {
                case 3: op->score += 100 - health; // fall through
                case 2: op->score += 100 - health;
                }
            }
            if (power > threat) op->score += (power - threat) * 0.1 + 40;
            else if (power < threat * 0.8) op->score -= (threat - power) * 0.1 + 40;
            break;
        case 4:
            op->score += (50 - player->stats[4]) + (40 - owner->health) * 2;
            if (health > owner->health) op->score += 20;
            break;
        }
        break;
    }
    case 6: {
        if (!op->target || op->target->entityType != 55) return;
        if (CheckEntityNeedsItemOrAmmo(op->target->spawnParam, owner)) {
            CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
            if (state) {
                float time = state->ReadFloat(1);
                if (time > g_flServer_game_time + 5) op->score -= 1500;
                else if (time > g_flServer_game_time) op->score -= (time + 5 - g_flServer_game_time) * 100;
            }
            float score = ScoreBotItemGoalVariantD(op->target->spawnParam, owner, obj, op->target);
            op->score += (*(float*)&op->args[0] + 1) * score;
        } else op->score -= 1000;
        break;
    }
    }
}

void AICallback_R_Gregor_TakeItem(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    CEntity* owner = obj->world->owner;
    if (!op) return;
    CIdealObjective* parent = (CIdealObjective*)obj->parent;
    float penalty = 0;
    CEntity* item = 0;
    float distance = 0, score = 0;
    if (parent && parent->type == 3) {
        parent->ValidateItem();
        item = (CEntity*)parent->item;
        if (item) {
            float range = FastDistance(owner->origin, item->origin);
            distance = range;
            if (range < 1000) {
                score = ScoreBotItemGoalVariantD(item->spawnParam, owner, obj, item);
                penalty = (double)(1000 - range) * score * 0.005;
                if (range < 300) penalty *= 2;
                if (owner->health < 75 && item->entityType >= 0 && item->entityType <= 4)
                    penalty = (100 - owner->health) * penalty * 0.03;
            }
        }
    }
    CIdealWorld* world = obj->world;
    if (!world->path.stuck || world->path.creationTime == g_flServer_game_time) {
        float bonus;
        if (world->path.direct) bonus = 200;
        else bonus = (world->path.cursor - world->path.count + 64) * 10;
        penalty += bonus;
    }
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 2: case 3: case 4:
            op->score -= penalty;
            if (!item) return;
            if (!GetEntityUsableWeaponsMask(owner)) {
                if (item->spawnParam >= 13 && item->spawnParam <= 28) op->score -= penalty;
                if (item->spawnParam == 20) op->score -= 100;
            }
            if (item->spawnParam >= 0 && item->spawnParam <= 4) {
                // The original samples health here without applying another penalty.
                volatile float health = owner->health;
            }
        }
        break;
    case 2:
        switch (op->prototype->subtype) {
        case 0: case 1: case 2: op->score -= 400;
        }
        break;
    case 6:
        switch (op->prototype->subtype) {
        case 0: {
            CEntity* target = op->target;
            if (target && target->entityType == 55) {
                float range = FastDistance(owner->origin, target->origin);
                if (range < distance) penalty = score + 150;
                else penalty = range / (distance + 1) * score + 130;
            }
            op->score -= penalty;
            break;
        }
        case 1: case 2:
            op->score = op->score - 100 - penalty * 0.05;
        }
        break;
    }
}

static inline float NormalizeDirection(float* delta, float* dir) {
    float length = sqrt(delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2]);
    if (!length) {
        dir[0] = dir[1] = dir[2] = 0;
        return 0;
    }
    float scale = 1.0 / length;
    dir[0] = delta[0] * scale;
    dir[1] = delta[1] * scale;
    dir[2] = delta[2] * scale;
    return length;
}

static inline void GetCombatDirections(CEntity* bot, CEntity* item, float* toItem,
                                       float* toEnemy, float& itemDist, float& enemyDist) {
    float itemDelta[3], enemyDelta[3];
    itemDelta[0] = item->origin[0] - bot->origin[0];
    itemDelta[1] = item->origin[1] - bot->origin[1];
    itemDelta[2] = item->origin[2] - bot->origin[2];
    enemyDelta[0] = bot->enemy->origin[0] - bot->origin[0];
    enemyDelta[1] = bot->enemy->origin[1] - bot->origin[1];
    enemyDelta[2] = bot->enemy->origin[2] - bot->origin[2];
    enemyDist = NormalizeDirection(enemyDelta, toEnemy);
    itemDist = NormalizeDirection(itemDelta, toItem);
}

float GetEnemyEstimatedEffectiveHealth(CIdealObject*);

void AICallback_R_Gregor_Fighting(CIdealObject* obj, int) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CPlayerState* ps = owner->playerState;
    CEntity* enemy = owner->enemy;
    CIdealCircumstance* current = 0;
    if (enemy) current = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
    float health = 75;
    if (current && current->key) health = GetEnemyEstimatedEffectiveHealth(current);
    switch (op->prototype->objectType) {
    case 1: {
        if (op->prototype->subtype == 1) op->score -= 200;
        CEntity* target = op->target;
        if (!target) return;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", target);
        if (!state || !current || !state->key || !current->key) return;
        int seen = (int)current->lastValue;
        int visible = (int)state->lastValue;
        if (!visible && enemy != target) op->score -= 250;
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        if (target->entityType != 41 && enemy->entityType == 41) op->score += skill * 28 - 100;
        if (target != enemy && obj->parent) {
            float time = g_flServer_game_time - (((CIdealObjective*)obj->parent)->time - 35);
            if (time > 10) time = 10;
            else if (time < 0) time = 0;
            int attention = obj->world->GetIndexedClampedDigitFromAIString(3);
            if (seen) {
                float cost = (12 - time - attention) * (attention * 10);
                if (cost > 0) {
                    if (time < 0.3) cost *= 3;
                    op->score -= cost;
                }
            }
        }
        {
            CEntity* targetEnemy = (CEntity*)state->ReadDword(8);
            CEntity* currentEnemy = (CEntity*)current->ReadDword(8);
            float delta[3], previous[3];
            CopyTeamPoint(delta, state->points[0]);
            CopyTeamPoint(previous, current->points[0]);
            RelativePoint(delta, owner->origin);
            RelativePoint(previous, owner->origin);
            float oldRange = previous[0]*previous[0] + previous[1]*previous[1] + previous[2]*previous[2];
            float range = delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2];
            if (oldRange > range * 1.5) op->score += oldRange * 0.2 / (range + 1000) + 100;
            else if (oldRange * 1.5 < range) op->score -= range * 0.2 / (oldRange + 1000) + 100;
            if (!seen && visible == 1) {
                op->score += 250;
                if (range < 200000) op->score += (200000 - range) * 0.004;
            }
            float ratio = range / oldRange;
            if (ratio > 10) ratio = 10;
            else if (ratio < 0.1) ratio = 0.1;
            if (targetEnemy == owner) {
                op->score += ratio * 20;
                if (currentEnemy != owner) op->score += 50;
            }
            if (currentEnemy != owner) {
                float first = target->playerState->frags - owner->playerState->frags;
                float second = enemy->playerState->frags - owner->playerState->frags;
                op->score += (first - second) * 12;
            }
            float oldPower = EvaluateEnemyThreatPower(current, previous);
            float power = EvaluateEnemyThreatPower(state, delta);
            if (power > oldPower * 1.2) {
                float bonus = power * ratio / oldPower;
                if (bonus > 6) bonus = 6;
                op->score += bonus * 30;
            } else if (power * 1.2 < oldPower) {
                float cost = oldPower * ratio / power;
                if (cost > 6) cost = 6;
                op->score -= cost * 30;
            }
            op->score -= (100 - health) * 3;
            float nextHealth = GetEnemyEstimatedEffectiveHealth(state);
            op->score += (100 - nextHealth) * 2;
        }
        break;
    }
    case 6: {
        if (op->prototype->subtype) return;
        CEntity* item = op->target;
        if (!item || item->entityType != 55) return;
        op->score -= (80 - health) * 8;
        switch (item->spawnParam) {
        case 14: case 15: case 16: case 17: case 18: case 20: case 22: case 25:
            if (!ps->stats[7]) op->score += 250;
            else {
                unsigned mask = ps->stats[7];
                float ammo = (int)(((mask >> 3) & 1) * ps->ammo[4] * 7 +
                             ((mask >> 4) & 1) * ps->ammo[5] * 8 +
                             ((mask >> 5) & 1) * ps->ammo[1] * 10 +
                             ((mask >> 6) & 1) * ps->ammo[2] +
                             ((mask >> 1) & 1) * ps->ammo[3] +
                             ((mask >> 2) & 1) * ps->ammo[0]);
                if (ammo < 120) op->score += 120 - ammo;
            }
            break;
        case 5:
            if (ps->stats[2] == 1 && ps->ammo[3] < 80)
                op->score += 80 - ps->ammo[3];
            break;
        case 6:
            if (ps->stats[2] == 2 && ps->ammo[0] < 10)
                op->score += (10 - ps->ammo[0]) * 4;
            break;
        case 7:
            if (ps->stats[2] == 5 && ps->ammo[1] < 17)
                op->score += (17 - ps->ammo[1]) * 10;
            break;
        case 8:
            if (ps->stats[2] == 3 && ps->ammo[4] < 7)
                op->score += (7 - ps->ammo[4]) * 10;
            break;
        case 9:
            if (ps->stats[2] == 6 && ps->ammo[2] < 120)
                op->score += (120 - ps->ammo[2]) * 2;
            break;
        case 10:
            if (ps->stats[2] == 4 && ps->ammo[5] < 5)
                op->score += (5 - ps->ammo[5]) * 10;
            break;
        case 11:
            if (ps->stats[2] == 7 && ps->ammo[6] < 50)
                op->score += (50 - ps->ammo[6]) * 10;
            break;
        }
        break;
    }
    }
}

void AICallback_R_Gregor_FightingEvas(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CPlayerState* player = owner->playerState;
    switch (op->prototype->objectType) {
    // The separate penalties compile to a single jump-table destination.
    case 1: op->score -= 1000; break;
    case 2: op->score -= 1000; break;
    case 5: op->score -= 1000; break;
    case 6: {
        if (op->prototype->subtype) return;
        op->score -= 100;

        if (owner->enemy) {
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", owner->enemy);
            if (!state || !op->target || !state->key) return;
            int seen = (int)state->lastValue;
            float time = state->ReadFloat(11);
            float distance;
            if (seen == 1 || g_flServer_game_time - time > 3) {
                float itemDir[3], enemyDir[3], range;
                GetCombatDirections(owner, op->target, itemDir, enemyDir, distance, range);

                if (range > distance * 0.7) return;
                op->score -= (enemyDir[0]*itemDir[0] + enemyDir[1]*itemDir[1] + enemyDir[2]*itemDir[2]) * 100;
                if (distance < 90000)
                    op->score += (300 - distance * 0.0033333334f) * (*(float*)&op->args[0] + 1) * 0.5;
            }
        }
        if (!op->target || op->target->entityType != 55) return;
        switch (op->target->spawnParam) {
        case 14: case 15: case 16: case 17: case 18: case 20: case 22: case 25:
            if (!player->stats[7]) op->score += 250;
            break;
        case 0:
            if (!player->autoHealActive) {
                op->score += 100;
                if (owner->health < 50) op->score += 50;
                if (owner->health < 25) op->score += 200;
            }
            break;
        case 1: case 2: case 3: case 4:
            if (owner->health < 25) op->score += 200;
            else if (owner->health < 50) op->score = op->score + (owner->health - 50) * 4 + 100;
            break;
        }
        break;
    }
    }
}

void AICallback_R_Gregor_FightingDuel(CIdealObject* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)rule)->field74;
    if (!op) return;
    CEntity* owner = rule->world->owner;
    if (!owner) return;
    switch (op->prototype->objectType) {
    case 1: case 2: case 5:
        op->score -= 1000;
        break;
    case 6:
        if (op->prototype->subtype != 0) return;
        op->score -= 500;
        if (!owner->enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)rule->GetCircumstance("C_EnemyState", owner->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float seen = state->ReadFloat(11);
        // As in the Baster rules, the recent-visibility path skips the distance
        // calculation. The final comparison still reads that slot in the DLL.
        float distance;
        if (visible == 1 && g_flServer_game_time - seen <= 3) {
            op->score -= 200;
        } else {
            float toItem[3], toEnemy[3], itemDir[3], enemyDir[3];
            toItem[0] = op->target->origin[0] - owner->origin[0];
            toItem[1] = op->target->origin[1] - owner->origin[1];
            toItem[2] = op->target->origin[2] - owner->origin[2];
            toEnemy[0] = owner->enemy->origin[0] - owner->origin[0];
            toEnemy[1] = owner->enemy->origin[1] - owner->origin[1];
            toEnemy[2] = owner->enemy->origin[2] - owner->origin[2];
            float enemyDistance = NormalizeDirection(toEnemy, enemyDir);
            distance = NormalizeDirection(toItem, itemDir);
            if (enemyDistance > distance * 2.2 && distance > 100) return;
            float alignment = (enemyDir[0]*itemDir[0] + enemyDir[1]*itemDir[1] + enemyDir[2]*itemDir[2]);
            op->score += (1 - alignment * alignment) * 200;
        }
        if (distance < 250000)
            op->score += ((*(float*)&op->args[0]) + 1) * (500 - distance * 0.002f) * 0.4;
        break;
    }
}

void AICallback_R_Gregor_FightingPros(CIdealObject* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)rule)->field74;
    if (!op) return;
    CEntity* owner = rule->world->owner;
    if (!owner) return;
    switch (op->prototype->objectType) {
    case 1: case 2: case 5:
        op->score -= 1000;
        break;
    case 6:
        if (op->prototype->subtype != 0) return;
        op->score -= 1000;
        if (!op->target) return;
        float goal = ScoreBotItemGoalVariantD(op->target->spawnParam, owner, rule, op->target);
        if (!owner->enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)rule->GetCircumstance("C_EnemyState", owner->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float seen = state->ReadFloat(11);
        // As in the Baster rules, the recent-visibility path skips the distance
        // calculation. The final comparison still reads that slot in the DLL.
        float distance;
        if (visible == 1 && g_flServer_game_time - seen <= 3) {
            op->score -= 300;
        } else {
            float toItem[3], toEnemy[3], itemDir[3], enemyDir[3];
            toItem[0] = op->target->origin[0] - owner->origin[0];
            toItem[1] = op->target->origin[1] - owner->origin[1];
            toItem[2] = op->target->origin[2] - owner->origin[2];
            toEnemy[0] = owner->enemy->origin[0] - owner->origin[0];
            toEnemy[1] = owner->enemy->origin[1] - owner->origin[1];
            toEnemy[2] = owner->enemy->origin[2] - owner->origin[2];
            float enemyDistance = NormalizeDirection(toEnemy, enemyDir);
            distance = NormalizeDirection(toItem, itemDir);
            if (enemyDistance > distance * 1.7) return;
            op->score += (enemyDir[0]*itemDir[0] + enemyDir[1]*itemDir[1] + enemyDir[2]*itemDir[2]) * goal;
        }
        if (distance < 40000)
            op->score += ((*(float*)&op->args[0]) + 1) * (200 - distance * 0.005f) * 0.5;
        break;
    }
}

// Rows are indexed by the state of both flags. The DLL also stores row 0.
#define ROLE_PRIORITIES { \
    {0, 1, 2, 4}, {0, 1, 2, 4}, {1, 2, 0, 4}, {4, 0, 1, 2}, {4, 1, 2, 0} \
}
int g_aCtfRolePriorityTable[5][4] = ROLE_PRIORITIES;
// A second copy follows the Assault commander table. No use identified.
int g_aAssRolePriorityTable[5][4] = ROLE_PRIORITIES;
#undef ROLE_PRIORITIES

static inline void SendCtfOrder(CEntity* bot, int role, CEntity* owner) {
    IdealEventRecord* order = TeamOrder(bot, 12);
    if (order) {
        order->param = role;
        order->SetTarget(owner);
    }
}

void AICallback_CTF_Commander_Think(CIdealObjective* obj, int, CIdealObject* result) {
    obj->nextThink = g_flServer_game_time + 0.2;
    if (obj->parentGoal->GetStorageDword(1) != 1) return;
    CEntity* owner = obj->world->owner;
    CIdealCircumstance* team = (CIdealCircumstance*)obj->GetCircumstance("C_MyTeam", 0);
    int i, j;
    if (team) {
        for (int talk = 0; talk < team->lastValue; ++talk) {
            CEntity* bot = (CEntity*)team->ReadDword(talk);
            if (!bot) continue;
            CIdealObject* state = obj->GetCircumstance("C_EnemyState", bot);
            if (!state || !state->key || bot->entityType != 41 || bot->spawnParam != 2) continue;
            IdealEventRecord* order = DomOrder(bot, 19, 0);
            if (order) {
                order->param = owner->number;
                if (obj->parentGoal) order->weight = (int)obj->parentGoal->GetStorageDword(4);
                order->SetTarget(owner);
            }
        }
    }
    int number = obj->world->owner->teamNumber;
    int other;
    CSFlagObject* flag;
    if (number == 1) {
        other = 2;
        flag = (CSFlagObject*)g_pCtf_red_flag_entity;
    } else {
        other = 1;
        flag = (CSFlagObject*)g_pCtf_blue_flag_entity;
    }
    if (!flag) return;
    int status = GetCtfFlagCarryStatus(number);
    int opposing = GetCtfFlagCarryStatus(other);
    int mode;
    if (opposing != 1 && status == 0) mode = 1;
    else if (opposing == 1 && status == 0) mode = 2;
    else if (opposing == 0) mode = 3;
    else mode = 4;
    CIdealObject* state = obj->GetCircumstance("CTF_C_TeamState", 0);
    if (!state) return;
    CIdealExtendedData* data = state->extended;
    if (!data || !team) return;
    int count = (int)team->lastValue;
    int available = 0;
    int powerup = flag->itemDef->ammoType;
    CEntity* members[24];
    for (i = 0; i < count; ++i) {
        CEntity* bot = members[i] = (CEntity*)team->ReadDword(i);
        CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
        if (!enemy || !enemy->key) {
            members[i] = 0;
            continue;
        }
        if (!bot) continue;
        if (bot->entityType != 41) {
            members[i] = 0;
            continue;
        }
        if (bot->playerState && bot->playerState->powerups[powerup]) {
            SendCtfOrder(bot, 0, owner);
            members[i] = 0;
        } else ++available;
    }
    // The DLL rounds all five entries, leaving slot 3 uninitialized.
    // The priority table only selects roles 0, 1, 2 and 4.
    float quotas[5];
    switch (mode) {
    case 1:
        quotas[0] = obj->GetIndexedFloat(1);
        quotas[1] = obj->GetIndexedFloat(2);
        quotas[2] = obj->GetIndexedFloat(3);
        quotas[4] = obj->GetIndexedFloat(4);
        break;
    case 2:
        quotas[0] = obj->GetIndexedFloat(5);
        quotas[1] = obj->GetIndexedFloat(6);
        quotas[2] = obj->GetIndexedFloat(7);
        quotas[4] = obj->GetIndexedFloat(8);
        break;
    case 3:
        quotas[0] = obj->GetIndexedFloat(9);
        quotas[1] = obj->GetIndexedFloat(10);
        quotas[2] = obj->GetIndexedFloat(11);
        quotas[4] = obj->GetIndexedFloat(12);
        break;
    case 4:
        quotas[0] = obj->GetIndexedFloat(13);
        quotas[1] = obj->GetIndexedFloat(14);
        quotas[2] = obj->GetIndexedFloat(15);
        quotas[4] = obj->GetIndexedFloat(16);
        break;
    }
    for (i = 0; i < 5; ++i) quotas[i] = (float)ceil(available * quotas[i]);
    while (available > 0) {
        int assigned[4];
        for (i = 0; i < 4; ++i) {
            int role = g_aCtfRolePriorityTable[mode][i];
            assigned[i] = 0;
            data->args[0] = role;
            data->Dispatch(4);
            CEntity* soldiers[4];
            int n = 0;
            for (int a = 0; a < 4; ++a) {
                soldiers[a] = (CEntity*)data->pointers[a];
                if (soldiers[a]) ++n;
            }
            if (n > 0) {
                for (a = 0; a < n; ++a) {
                    CEntity* bot = soldiers[a];
                    data->pointers[0] = bot;
                    data->Dispatch(1);
                    if (!data->args[3]) {
                        data->args[0] = role;
                        data->args[3] = 0;
                        data->Dispatch(3);
                        SendCtfOrder(bot, role, owner);
                        for (int k = 0; k < count; ++k) {
                            if (members[k] == bot) {
                                members[k] = 0;
                                --available;
                                break;
                            }
                        }
                        ++assigned[i];
                        if (available <= 0) break;
                    }
                }
            }
        }
        if (available <= 0) break;
        for (j = 0; j < 4; ++j) {
            int role = g_aCtfRolePriorityTable[mode][j];
            if (assigned[j] < quotas[role]) {
                for (int b = 0; b < count; ++b) {
                    CEntity* bot = members[b];
                    if (!bot) continue;
                    data->pointers[0] = bot;
                    data->Dispatch(1);
                    if (!data->args[3]) {
                        data->args[0] = role;
                        data->Dispatch(3);
                        SendCtfOrder(bot, role, owner);
                        members[b] = 0;
                        --available;
                        ++assigned[j];
                        if (assigned[j] >= quotas[role]) break;
                        if (available <= 0) break;
                    }
                }
            }
            if (available <= 0) break;
        }
    }
    ((CIdealProcedure*)result)->result = 0;
    int counts[6];
    for (i = 0; i <= 4; ++i) {
        data->args[0] = i;
        data->Dispatch(2);
        int n = 0;
        for (int c = 0; c < 4; ++c) if (data->pointers[c]) ++n;
        counts[i] = n;
    }
    WriteIdealTraceLogFileFormatted(obj->world, "CTF_COMMAND: %i %i %i %i %i\n",
                                    counts[0], counts[1], counts[2], counts[3], counts[4]);
}

static inline bool HazardousPoint(CWaypointNode* node, float limit) {
    return node->triggerCount > 0 && (node->contents & WP_TRIGGER_HURT) && node->triggers[0] &&
           node->triggers[0]->className && !_stricmp(node->triggers[0]->className, "trigger_hurt") &&
           node->triggers[0]->touchDebounceTime > limit;
}

static inline bool CheckingDomPoint(CIdealObjective* main) {
    return main && !_stricmp(main->name, "DOM_OB_Check_Point");
}

void AICallback_DOM_FREE_WALKER_Think(CIdealObjective* obj, void* event, CIdealProcedure* out) {
    CIdealObjective* main = obj->world->mainObjective;
    if (main && main->parentGoal == obj) {
        out->result = 0;
        obj->nextThink = g_flServer_game_time + 1;
        return;
    }
    if (CheckingDomPoint(obj->world->mainObjective)) {
        obj->world->mainObjective->parentGoal = obj;
        out->result = 0;
        obj->nextThink = g_flServer_game_time + 1;
        return;
    }
    CEntity* owner = obj->world->owner;
    if (!owner->playerState) return;
    int number = owner->teamNumber;
    int count = 0, owned = 0;
    CEntity* points[64];
    for (CEntity* p = g_pDom_cpoint_list_head; p; p = p->targetObject) {
        if (p->teamNumber != number) points[count++] = p;
        else ++owned;
    }
    if (count > 0) {
        obj->world->RefreshBotVisibleWaypoints();
        float scale = obj->world->visibleCount * (1.0 / 48);
        if (scale > 1) scale = (scale - 1) * 0.4 + 1;
        if (scale > 2) scale = (scale - 2) * 0.4 + 2;
        CIdealObject* sentence = obj->GetSentence("DOM_S_Check_Point");
        CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(
            event, 0, 0, 2, 0, 0, 0, 0, 0);
        if (group) {
            group->world.InsertAfter(&obj->world->pendingOps);
            CIdealObject* goal = obj->LookupIdealObjectInBucket("DOM_OB_Main", 0, 3, true);
            for (int i = 0; i < count; ++i) {
                CEntity* point = points[i];
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    event, sentence, obj, 2, point, 0, 0, 0, 0);
                if (!op) continue;
                op->args[0] = 0x3f800000; // 1.0f
                op->score = 1000;
                op->type = 2;
                if (goal && point == (CEntity*)goal->GetStorageDword(6)) op->score -= 1000;
                if (!point->currentWaypoint) {
                    float center[3];
                    center[0] = point->maxs[0] + point->mins[0];
                    center[1] = point->maxs[1] + point->mins[1];
                    center[2] = point->maxs[2] + point->mins[2];
                    center[0] = center[0] * 0.5f + point->origin[0];
                    center[1] = center[1] * 0.5f + point->origin[1];
                    center[2] = center[2] * 0.5f + point->origin[2];
                    center[2] += 30;
                    CEntity* parent = point->ServerObjectFindAttachmentParent();
                    point->currentWaypoint = g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph(
                        center, point->currentWaypoint, parent, &point->waypointEnvironment, 0);
                }
                if (point->currentWaypoint) {
                    op->score = 0;
                    CWaypointNode* node = point->currentWaypoint;
                    float weight = scale * 0.4;
                    weight = -(1.0 - weight);
                    if (HazardousPoint(node, 1))
                        op->score = node->triggers[0]->touchDebounceTime * -800;
                    op->score = 500;
                    if (owned < count) op->score = 1500;
                    if (!op->target->teamNumber) op->score += 300;
                    if (WithinPointRange(point->origin, owner->origin, 1024))
                        op->score += PointDistance(point->origin, owner->origin) * 2;
                    if (WithinPointRange(point->origin, owner->origin, 512)) op->score += 1200;
                    if (WithinPointRange(point->origin, owner->origin, 260)) op->score += 5800;
                    if (node->searchGeneration == g_nWaypoint_search_gen) {
                        op->score += (64 - node->hops) * 180;
                        float hops = node->hops;
                        if (hops > 64) hops = 64;
                        hops = sqrt(64 - hops) * 8.0;
                        weight = hops * scale * 0.03;
                    } else {
                        float drop = owner->origin[2] - 100;
                        if (drop > node->origin[2]) {
                            drop -= node->origin[2];
                            if (drop > 1000) drop = 1000;
                            weight += drop * (2.0 - scale * 0.8) * 0.005;
                        }
                    }
                    *(float*)&op->args[0] = weight;
                }
                op->child.InsertAfter(&group->child);
            }
        }
    }
    obj->moveTo = MOVE_TO_TARGITEM;
    out->result = 0;
    obj->nextThink = g_flServer_game_time + 1.5;
}

void AICallback_DOM_ATTACK_ENEMY_POINTS_Think(CIdealObjective* obj, void* event, CIdealProcedure* out) {
    CIdealObjective* main = obj->world->mainObjective;
    if (main) {
        if (!_stricmp(main->name, "DOM_OB_Check_Point")) {
            CEntity* item = (CEntity*)main->item;
            main->parentGoal = obj;
            for (int i = 0; i < 3; ++i) if (item == (CEntity*)obj->GetStorageDword(i)) goto remembered;
            {
                int slot = obj->GetStorageDword(7);
                if (slot < 0 || slot >= 3) slot = 0;
                obj->SetStorageDword(slot, (int)item);
                if (++slot >= 3) slot = 0;
                obj->SetStorageDword(7, slot);
            }
        }
    remembered:
        if (main->parentGoal == obj) {
            out->result = 0;
            obj->nextThink = g_flServer_game_time + 1;
            return;
        }
    }
    CEntity* owner = obj->world->owner;
    if (!owner->playerState) return;
    int number = owner->teamNumber;
    int count = 0, owned = 0;
    CEntity* points[64];
    for (CEntity* p = g_pDom_cpoint_list_head; p; p = p->targetObject) {
        if (p->teamNumber != number) points[count++] = p;
        else ++owned;
    }
    if (count > 0) {
        obj->world->RefreshBotVisibleWaypoints();
        float scale = obj->world->visibleCount * (1.0 / 48);
        if (scale > 1) scale = (scale - 1) * 0.4 + 1;
        if (scale > 2) scale = (scale - 2) * 0.4 + 2;
        CIdealObject* sentence = obj->GetSentence("DOM_S_Check_Point");
        CIdealObject* goal = obj->LookupIdealObjectInBucket("DOM_OB_Main", 0, 3, true);
        CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(
            event, 0, 0, 2, 0, 0, 0, 0, 0);
        if (group) {
            group->world.InsertAfter(&obj->world->pendingOps);
            CIdealExtendedData* data = obj->GetCircumstance("DOM_C_TeamState", 0)->extended;
            CEntity* soldiers[4];
            if (data) {
                data->args[0] = 1;
                data->Dispatch(2);
                for (int j = 0; j < 4; ++j) soldiers[j] = (CEntity*)data->pointers[j];
            } else {
                for (int j = 0; j < 4; ++j) soldiers[j] = 0;
            }
            for (int i = 0; i < count; ++i) {
                CEntity* point = points[i];
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    event, sentence, obj, 2, point, 0, 0, 0, 0);
                if (!op) continue;
                op->args[0] = 0;
                op->score = 1000;
                op->type = 2;
                if (goal && point == (CEntity*)goal->GetStorageDword(6)) op->score -= 1000;
                if (!point->currentWaypoint) {
                    float center[3];
                    center[0] = point->maxs[0] + point->mins[0];
                    center[1] = point->maxs[1] + point->mins[1];
                    center[2] = point->maxs[2] + point->mins[2];
                    center[0] = center[0] * 0.5f + point->origin[0];
                    center[1] = center[1] * 0.5f + point->origin[1];
                    center[2] = center[2] * 0.5f + point->origin[2];
                    center[2] += 30;
                    CEntity* parent = point->ServerObjectFindAttachmentParent();
                    point->currentWaypoint = g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph(
                        center, point->currentWaypoint, parent, &point->waypointEnvironment, 0);
                }
                CWaypointNode* node = point->currentWaypoint;
                if (node) {
                    float weight = -(1.0 - scale * 0.4);
                    if (HazardousPoint(node, 10))
                        op->score = node->triggers[0]->touchDebounceTime * -800;
                    if (owned < count) op->score += 1000;
                    if (!op->target->teamNumber) op->score += 500;
                    if (WithinPointRange(point->origin, owner->origin, 1024))
                        op->score += PointDistance(point->origin, owner->origin) * 2;
                    if (WithinPointRange(point->origin, owner->origin, 260)) op->score += 5800;
                    if (node->searchGeneration == g_nWaypoint_search_gen) {
                        op->score = (64 - node->hops) * 180;
                        if (data) {
                            int assigned = 0;
                            for (int j = 0; j < 4; ++j) {
                                if (!soldiers[j]) continue;
                                data->pointers[0] = soldiers[j];
                                data->Dispatch(1);
                                if (data->pointers[2] == point || data->pointers[3] == point) ++assigned;
                            }
                            if (assigned) op->score -= assigned * 200;
                            else op->score += 250;
                        }
                        for (int j = 0; j < 3; ++j) {
                            if (point == (CEntity*)obj->GetStorageDword(j)) {
                                op->score -= 350;
                                break;
                            }
                        }
                        float hops = node->hops;
                        if (hops > 64) hops = 64;
                        hops = sqrt(64 - hops) * 8.0;
                        weight = hops * scale * 0.03;
                    } else {
                        float drop = owner->origin[2] - 100;
                        if (drop > node->origin[2]) {
                            drop -= node->origin[2];
                            if (drop > 1000) drop = 1000;
                            weight += drop * (2.0 - scale * 0.8) * 0.005;
                        }
                    }
                    *(float*)&op->args[0] = weight;
                }
                op->child.InsertAfter(&group->child);
            }
        }
    }
    obj->moveTo = MOVE_TO_TARGITEM;
    out->result = 0;
    obj->nextThink = g_flServer_game_time + 1;
}

void AICallback_DOM_OWNER_DEFENDER_Think(CIdealObjective* obj, void* event) {
    obj->nextThink = g_flServer_game_time + 1;
    CEntity* defended = (CEntity*)obj->defended;
    CEntity* owner = obj->world->owner;
    CIdealObjective* main = obj->world->mainObjective;
    if (main && _stricmp(main->name, "DOM_OB_Check_Point")) {
        int number = owner->teamNumber;
        int count = 0;
        CEntity* points[64];
        for (CEntity* p = g_pDom_cpoint_list_head; p; p = p->targetObject) {
            if (p->teamNumber != number && defended && WithinPointRange(defended->origin, p->origin, 500))
                points[count++] = p;
        }
        if (count > 0) {
            obj->world->RefreshBotVisibleWaypoints();
            float scale = obj->world->visibleCount * (1.0 / 48);
            if (scale > 1) scale = (scale - 1) * 0.4 + 1;
            if (scale > 2) scale = (scale - 2) * 0.4 + 2;
            CIdealObject* sentence = obj->GetSentence("DOM_S_Check_Point");
            obj->LookupIdealObjectInBucket("DOM_OB_Main", 0, 3, true);
            CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(
                event, 0, 0, 2, 0, 0, 0, 0, 0);
            if (group) {
                group->world.InsertAfter(&obj->world->pendingOps);
                CIdealObject* goal = obj->LookupIdealObjectInBucket("DOM_OB_Main", 0, 3, true);
                for (int i = 0; i < count; ++i) {
                    CEntity* point = points[i];
                    CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                        event, sentence, obj, 2, point, 0, 0, 0, 0);
                    if (!op) continue;
                    op->args[0] = 0;
                    op->type = 2;
                    if (!point->currentWaypoint) {
                        float center[3];
                        center[0] = point->maxs[0] + point->mins[0];
                        center[1] = point->maxs[1] + point->mins[1];
                        center[2] = point->maxs[2] + point->mins[2];
                        center[0] = center[0] * 0.5f + point->origin[0];
                        center[1] = center[1] * 0.5f + point->origin[1];
                        center[2] = center[2] * 0.5f + point->origin[2];
                        center[2] += 30;
                        CEntity* parent = point->ServerObjectFindAttachmentParent();
                        point->currentWaypoint = g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph(
                            center, point->currentWaypoint, parent, &point->waypointEnvironment, 0);
                    }
                    op->score = 1000;
                    if (goal && point == (CEntity*)goal->GetStorageDword(6)) op->score -= 1000;
                    CWaypointNode* node = point->currentWaypoint;
                    if (node) {
                        float weight = -(1.0 - scale * 0.4);
                        if (node->triggerCount > 0 && (node->contents & WP_TRIGGER_HURT) && node->triggers[0] &&
                            node->triggers[0]->className && !_stricmp(node->triggers[0]->className, "trigger_hurt") &&
                            node->triggers[0]->touchDebounceTime > 10)
                            op->score -= node->triggers[0]->touchDebounceTime * 100;
                        op->score += 1000;
                        if (!op->target->teamNumber) op->score += 500;
                        if (WithinPointRange(point->origin, owner->origin, 1024))
                            op->score += PointDistance(point->origin, owner->origin) * 2;
                        if (WithinPointRange(point->origin, owner->origin, 580)) op->score += 1500;
                        if (WithinOwnerRange(point->origin, owner->origin, 300)) op->score += 5800;
                        if (node->searchGeneration == g_nWaypoint_search_gen) {
                            op->score = (64 - node->hops) * 180;
                            float hops = node->hops;
                            if (hops > 64) hops = 64;
                            hops = sqrt(64 - hops) * 8.0;
                            weight = hops * scale * 0.03;
                        } else {
                            float drop = owner->origin[2] - 100;
                            if (drop > node->origin[2]) {
                                drop -= node->origin[2];
                                if (drop > 1000) drop = 1000;
                                weight += drop * (2.0 - scale * 0.8) * 0.005;
                            }
                        }
                        *(float*)&op->args[0] = weight;
                    }
                    op->child.InsertAfter(&group->child);
                }
            }
        }
    }
    CIdealWorld* world = obj->world;
    main = world->mainObjective;
    if (obj == main && defended != owner) {
        if (!defended) return;
        CWaypointNode* node = defended->currentWaypoint;
        if (node && (!obj->waypoint || node->cluster != ((CWaypointNode*)obj->waypoint)->cluster)) {
            obj->point[0] = node->origin[0];
            obj->point[1] = node->origin[1];
            obj->point[2] = node->origin[2];
            obj->waypoint = node;
            obj->moveTo = MOVE_TO_RPOINT;
            world->path.stuck = -3;
        }
    } else if (defended) {
        if (!_stricmp(main->name, "DOM_OB_Check_Point") &&
            WithinPointRange(((CEntity*)main->item)->origin, defended->origin, 500)) return;
        if (obj != obj->world->mainObjective && !WithinPointRange(defended->origin, owner->origin, 300))
            obj->world->SetIdealMainObjective(obj);
    }
}

static inline bool ItemIs(CEntity* item, ShineClassHierarchyNode* type) {
    if (!type) return false;
    for (ShineClassHierarchyNode* node = item->GetNode(); node && node != node->parent; node = node->parent) {
        if (node == type) return true;
    }
    return false;
}

void AICallback_ASS_R_Main(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CPlayerState* player = owner->playerState;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* point = GetTeamFlagOrPlayerCountByIndex(owner->teamNumber);
    if (!point || !obj->GetCircumstance("C_ItemState", point)) return;
    int own = 2, other = 3;
    CEntity* ownFlag = 0;
    CEntity* opposing = g_pAssault_dropped_flag_entity;
    if (!opposing) opposing = g_pAssault_red_flag_entity;
    if (GetClientActiveOverlayMode() == 1) opposing = 0;
    if (owner->teamNumber == 2) {
        ownFlag = opposing;
        opposing = 0;
        own = 3;
        other = 2;
    }
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    bool carrying = false;
    if (owner->playerState->powerups[other]) carrying = true;
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy || !ownFlag) return;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        if (enemy->playerState && enemy->playerState->powerups[own]) op->score += 250;
        float pos[3];
        CopyTeamPoint(pos, state->points[0]);
        float distance = FastDistance(point->origin, pos);
        if (distance < 200) op->score += distance * 0.35;
        distance = FastDistance(ownFlag->origin, pos);
        if (distance < 300) op->score += distance * 0.35;
        CWaypointNode* home = point->currentWaypoint;
        if (home) {
            CWaypointNode* node = (CWaypointNode*)state->ReadDword(15);
            if (node) {
                CWaypointCluster* target = node->cluster;
                CWaypointCluster* base = home->cluster;
                if (base && target) ScoreCluster(op, base, target);
            }
        }
        switch (op->prototype->subtype) {
        case 2:
            if (carrying) op->score -= 3000;
            break;
        case 3:
            if (carrying) op->score -= 3000;
            if (enemy->playerState && enemy->playerState->powerups[own]) op->score += 4500;
            if (owner->playerState && owner->playerState->powerups[other]) op->score -= 450;
            break;
        case 4:
            if (carrying) op->score -= 3000;
            if (enemy->playerState && enemy->playerState->powerups[own]) op->score -= 450;
            if (owner->playerState && owner->playerState->powerups[other]) op->score += 450;
            break;
        }
        break;
    }
    case 2:
        if (op->prototype->subtype != 3 && carrying) op->score -= 5000;
        break;
    case 6: {
        if (carrying) op->score -= 25000;
        if (!item) return;
        CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
        if (!state || !state->key) return;
        if (item == ownFlag) {
            if (item->spawnFlags & DROPPED_ITEM) {
                op->score += 300;
                if (WithinPointRange(item->origin, owner->origin, 512)) op->score += 450;
            } else op->score -= 2000;
        }
        if (item == opposing) {
            if (item->spawnFlags & DROPPED_ITEM) op->score += 1250;
            if (GetEntityUsableWeaponsMask(owner)) {
                op->score += 3000;
                op->score += owner->health * owner->health;
                op->score += player->stats[4] * owner->health;
            }
            if (WithinPointRange(item->origin, owner->origin, 512)) op->score += 1250;
            op->score += 200;
            if (GetClientActiveOverlayMode() == 1) op->score += 1200;
        }
        break;
    }
    }
}

void AICallback_CTF_R_Main(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* owner = obj->world->owner;
    if (!owner) return;
    CPlayerState* player = owner->playerState;
    CEntity* enemy = op->target;
    if (enemy && !enemy->playerState) enemy = 0;
    CEntity* point = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
    if (!point || !obj->GetCircumstance("C_ItemState", point)) return;
    int own = 2, other = 3;
    CEntity* ownFlag = g_pCtf_blue_flag_entity;
    CEntity* opposing = g_pCtf_red_flag_entity;
    if (owner->teamNumber == 2) {
        ownFlag = g_pCtf_red_flag_entity;
        opposing = g_pCtf_blue_flag_entity;
        own = 3;
        other = 2;
    }
    CEntity* item = op->target;
    if (item && item->entityType != 55) item = 0;
    bool carrying = false;
    if (owner->playerState->powerups[other]) carrying = true;
    switch (op->prototype->objectType) {
    case 1: {
        if (!enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
        if (!state || !state->key) return;
        if (enemy->playerState && enemy->playerState->powerups[own]) op->score += 350;
        else {
            float pos[3];
            CopyTeamPoint(pos, state->points[0]);
            float distance = EnemyPointDistance(point->origin, pos);
            if (distance < 400) op->score += (400 - distance) * 0.35 + 100;
        }
        CWaypointNode* home = point->currentWaypoint;
        if (home) {
            CWaypointNode* node = (CWaypointNode*)state->ReadDword(15);
            if (node) {
                CWaypointCluster* target = node->cluster;
                CWaypointCluster* base = home->cluster;
                if (base && target) ScoreCluster(op, base, target);
            }
        }
        switch (op->prototype->subtype) {
        case 2:
            if (carrying) op->score -= 3000;
            break;
        case 3:
            if (carrying) op->score -= 3000;
            if (enemy->playerState && enemy->playerState->powerups[own]) op->score += 450;
            if (owner->playerState && owner->playerState->powerups[other]) op->score -= 450;
            break;
        case 4:
            if (carrying) op->score -= 3000;
            if (enemy->playerState && enemy->playerState->powerups[own]) op->score -= 450;
            if (owner->playerState && owner->playerState->powerups[other]) op->score += 450;
            break;
        }
        break;
    }
    case 2:
        if (op->prototype->subtype != 3 && carrying) op->score -= 5000;
        break;
    case 6: {
        if (!item) return;
        if (carrying) {
            int status = GetCtfFlagCarryStatus(owner->teamNumber);
            float distance = 1000;
            CEntity* stand = CTFFindUnflaggedOpposingTeamFlag(owner->teamNumber);
            if (stand) distance = FastDistance(item->origin, stand->origin);
            if (status == 1 && distance < 1200) {
                if (distance > 400) {
                    if (distance > 1000) distance = 1000;
                    op->score -= (distance - 400) * 2;
                }
            } else {
                if (ItemIs(item, &CS_WeaponItem_ObjectMetadata::node)) {
                    if (GetEntityUsableWeaponsMask(owner)) op->inactive = 1;
                } else if (ItemIs(item, &CS_ArmorItem_ObjectMetadata::node)) {
                    if (player->stats[4] > 10 || owner->health > 30) op->inactive = 1;
                    op->score -= (player->stats[4] + 10) * 200;
                } else if (ItemIs(item, &CS_HealthItem_ObjectMetadata::node)) {
                    if (owner->health > 10) op->inactive = 1;
                } else op->inactive = 1;
                op->score -= 32000;
            }
        }
        CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
        if (!state || !state->key) return;
        if (item == ownFlag) {
            if (item->spawnFlags & DROPPED_ITEM) {
                op->score += 300;
                if (WithinPointRange(item->origin, owner->origin, 512)) op->score += 450;
                if (WithinPointRange(item->origin, owner->origin, 300)) op->score += 1450;
            } else op->score -= 2000;
        }
        if (item == opposing) {
            if (carrying) op->score -= 2100;
            else {
                if (WithinPointRange(item->origin, owner->origin, 512)) op->score += 250;
                op->score += 200;
                if (GetCtfFlagCarryStatus(owner->teamNumber) == 1) op->score += 5200;
            }
        }
        break;
    }
    }
}

}
