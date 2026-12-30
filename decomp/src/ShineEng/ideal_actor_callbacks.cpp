#include "ideal_actor_callbacks.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "guard.h"
#include "player_move.h"
#include "server_services.h"
#include "server_trace.h"

extern "C" {
extern NetworkCvar g_cvar_w_grenade_delay, g_cvar_sv_gravity;
extern int g_eeControlLine, g_itemThinkLine;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl _strupr(char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) int __cdecl rand();
char* __cdecl strcpy(char*, const char*);
unsigned __cdecl strlen(const char*);
double __cdecl fabs(double);
double __cdecl sqrt(double);
double __cdecl cos(double);
double __cdecl sin(double);
}
#pragma intrinsic(strcpy, strlen, fabs, sqrt, cos, sin)

extern "C" {
IdealFloatSpec g_eeMainFloats[] = {{"THINK_DELAY", 0.2f, 0}, {0}};
char* g_eeCombatObjectives[] = {
    "OB_Fighting_Control", "OB_Fighting_Evas", "OB_Fighting_Pros", "OB_Fighting_Duel",
    "OB_Fighting", 0
};
char* g_eeWomanObjectives[] = {
    "EE_OB_WOMAN_Control", "EE_OB_WOMAN_Process", "EE_OB_WOMAN_Go", "EE_OB_WOMAN_Wait",
    "EE_OB_MAN_Control", "EE_OB_MAN_Process", "EE_OB_MAN_Go", 0
};
char* g_eeWomanModels[] = {"cat", "robo.smd", 0};

static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

static inline void Normalize(float* dir) {
    float scale = InverseLength(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

static inline bool WithinRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

static inline void CopyPosition(float* dst, float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

// The procedure dispatcher reads result/text from its third argument.
void AICallback_EE_MAN_Process_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    if (obj->world->owner->health <= 0) {
        out->result = 2;
        out->text = "MANPROCESS_END_BOT_DIE";
        return;
    }
    if (!obj->defended) {
        out->result = 3;
        out->text = "MANPROCESS_END_NO_WOMAN";
        return;
    }
    CIdealObject* state = obj->GetCircumstance("C_EnemyState", (CEntity*)obj->defended);
    if (!state) {
        out->result = 4;
        out->text = "MANPROCESS_END_NO_WOMANCIRC";
        return;
    }
    if (state->ReadFloat(6) <= 0) {
        out->result = 1;
        out->text = "MANPROCESS_END_WOMAN_DIE";
        return;
    }
    if ((int)obj->GetStorageDword(2) < g_flServer_game_time - 2) {
        if (obj->GetStorageDword(0) == 1) {
            out->result = 6;
            out->text = "MANPROCESS_END_ORGASM";
        } else {
            out->result = 5;
            out->text = "MANPROCESS_END_NOWOMANMSG";
        }
        return;
    }
    out->result = 0;
    char* name = "EE_OB_MAN_Go";
    switch (obj->GetStorageDword(0)) {
    case 1: name = "EE_OB_MAN_Play"; break;
    }
    CIdealObjective* child = (CIdealObjective*)obj->LookupIdealObjectInBucket(name, 0, 3, true);
    if (!child) {
        child = obj->world->AIFindOrCreateObjective(name, 1, 0, obj);
        if (!child) return;
        child->ScheduleNextThink(g_flServer_game_time + 0.05);
    }
    child->defended = obj->defended;
}

void AICallback_EnemyTracking_Think(CIdealObject* obj, void*, void* out) {
    SHINE_GUARD("AIF_OBJ_EnemyTracking_Think") {
        obj->GetCircumstance("C_Nearst_Items", 0);
        CIdealObject* parent = obj->world->mainObjective->parentGoal;
        float when;
        if (parent) {
            if (parent == obj) {
                ((CIdealProcedure*)out)->result = 0;
                obj->nextThink = g_flServer_game_time + 3;
                return;
            }
            parent = ((CIdealObjective*)parent)->parentGoal;
            if (parent && parent == obj) {
                ((CIdealProcedure*)out)->result = 0;
                when = g_flServer_game_time + 3;
                goto finish;
            }
        }
        ((CIdealProcedure*)out)->result = 0;
        when = g_flServer_game_time + 7.5;
    finish:
        obj->nextThink = when;
    } SHINE_UNGUARD
}

void AICallback_EE_MAN_Go_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 1;
    CIdealWorld* world = obj->world;
    if (obj != world->mainObjective) return;
    CEntity* target = (CEntity*)obj->defended;
    if (target == world->owner || !target || !target->currentWaypoint) return;
    CWaypointNode* waypoint = (CWaypointNode*)obj->waypoint;
    if (!waypoint || target->currentWaypoint->cluster != waypoint->cluster)
        world->path.stuck = -3;
}

static inline void FollowPath(CIdealObjective* obj, CEntity* owner) {
    if ((owner->flags & 0x200) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    obj->world->controlFlags |= 0x10000;
    obj->world->controlFlags |= 0x200;
}

void AICallback_EE_MAN_Go_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CEntity* owner = obj->world->owner;
    if (owner->health <= 0) {
        out->result = 2;
        out->text = "MANGO_END_BOT_DIE";
        return;
    }
    if (obj->parentGoal && obj->parentGoal->GetStorageDword(0)) {
        out->result = 2;
        out->text = "MANGO_END_NO_GO";
        return;
    }
    FollowPath(obj, owner);
    out->result = 0;
}

void AICallback_EE_MAN_Go_GetTargetsFild(CIdealObjective* obj) {
    CEntity* target = (CEntity*)obj->defended;
    if (!target || !target->currentWaypoint) return;
    CWaypointNode* node = target->currentWaypoint;
    obj->point[0] = node->origin[0];
    obj->point[1] = node->origin[1];
    obj->point[2] = node->origin[2];
    obj->waypoint = node;
    obj->moveTo = 2;
}

void AICallback_EE_MAN_Play_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    if (obj->world->owner->health <= 0) { out->result = -1; return; }
    if (!obj->parentGoal) { out->result = -1; return; }
    if (obj->parentGoal->GetStorageDword(0) != 1) { out->result = -1; return; }
    char* name = "EE_OB_MAN_Deer";
    switch (obj->parentGoal->GetStorageDword(1)) {
    case 0: name = "EE_OB_MAN_Deer"; break;
    case 1: name = "EE_OB_MAN_Bill"; break;
    case 2: name = "EE_OB_MAN_Skheta"; break;
    }
    if (!obj->LookupIdealObjectInBucket(name, 0, 3, true)) {
        CIdealObjective* child = obj->world->AIFindOrCreateObjective(name, 2, 0, obj);
        if (child) child->ScheduleNextThink(g_flServer_game_time + 0.05);
    }
    out->result = 0;
}

static inline CIdealObjective* ObjectiveAt(ShineIntrusiveLink* link) {
    return (CIdealObjective*)((char*)link - 0x20);
}

static inline void AimAtPartner(CIdealObjective* obj, CIdealProcedure* out, CEntity* bot,
                                CEntity* partner, float height) {
    out->result = 0;
    obj->moveTo = 0;
    obj->world->controlFlags |= 0x8000;
    float aim[3];
    CopyPosition(aim, partner->origin);
    aim[2] = bot->origin[2] + (int)obj->GetStorageDword(0) + height;
    obj->world->aimTarget[0] = aim[0];
    obj->world->aimTarget[1] = aim[1];
    obj->world->aimTarget[2] = aim[2];
    obj->world->allowedButtons &= ~0x800;
}

void AICallback_EE_MAN_Deer_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    bot->hullRadius = 4;
    bot->hullMinZ = 0;
    if (bot->health <= 0) { out->result = -1; return; }
    if (!obj->parentGoal || !((CIdealObjective*)obj->parentGoal)->parentGoal) {
        out->result = -2;
        return;
    }
    if (((CIdealObjective*)obj->parentGoal)->parentGoal->GetStorageDword(1)) {
        out->result = -3;
        return;
    }
    CIdealObjective* process = (CIdealObjective*)((CIdealObjective*)obj->parentGoal)->parentGoal;
    CEntity* partner = (CEntity*)process->defended;
    if (!partner) { out->result = -4; return; }
    bot->flags |= 0x40000;
    if ((bot->flags & 0x200) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    AimAtPartner(obj, out, bot, partner, 100);
}

void AICallback_EE_MAN_Bill_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    bot->hullRadius = 14;
    if (bot->health <= 0) { out->result = -1; return; }
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    if (!play || !play->parentGoal) { out->result = -2; return; }
    if (play->parentGoal->GetStorageDword(1) != 1) { out->result = -3; return; }
    CEntity* partner = (CEntity*)((CIdealObjective*)play->parentGoal)->defended;
    if (!partner) { out->result = -4; return; }
    bot->flags |= 0x40000;
    if ((bot->flags & 0x200) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    AimAtPartner(obj, out, bot, partner, 145);
}

void AICallback_EE_MAN_Skheta_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    bot->hullRadius = 5;
    bot->hullMinZ = 0;
    if (bot->health <= 0) { out->result = -1; return; }
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    if (!play || !play->parentGoal) { out->result = -2; return; }
    if (play->parentGoal->GetStorageDword(1) != 2) { out->result = -3; return; }
    CEntity* partner = (CEntity*)((CIdealObjective*)play->parentGoal)->defended;
    if (!partner) { out->result = -4; return; }
    if ((bot->flags & 0x200) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    bot->aiDistanceLimit = 511;
    bot->flags |= 0x40000;
    bot->hullRadius = 4;
    bot->hullMinZ = 0;
    AimAtPartner(obj, out, bot, partner, 145);
}

void MarkBotCombatObjectivesInactive(CIdealObject* obj) {
    if (!obj) return;
    ShineIntrusiveLink* head = &obj->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; ) {
        CIdealObjective* goal = ObjectiveAt(link);
        link = link->next;
        if (goal->deleted) continue;
        if (IsWeaponFireActionName(goal)) {
            goal->deleted = 1;
            continue;
        }
        for (int i = 0; g_eeCombatObjectives[i]; ++i)
            if (!_stricmp(goal->name, g_eeCombatObjectives[i])) {
                goal->deleted = 1;
                break;
            }
    }
}

void MarkBotWomanObjectivesInactive(CIdealObject* obj) {
    if (!obj) return;
    ShineIntrusiveLink* head = &obj->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; ) {
        CIdealObjective* goal = ObjectiveAt(link);
        link = link->next;
        if (goal->deleted) continue;
        for (int i = 0; g_eeWomanObjectives[i]; ++i)
            if (!_stricmp(goal->name, g_eeWomanObjectives[i])) {
                goal->deleted = 1;
                break;
            }
    }
}

void GrantPlayerFullWeaponsAndAmmo(CEntity* player) {
    if (!player || !player->playerState) return;
    CPlayerState* ps = player->playerState;
    for (int i = 0; i < 16; ++i) ps->ammo[i] = 200;
    ps->stats[7] = -1;
}

void ApplyBotImpulseDamageAtPosition(CEntity* entity, float damage, float* pos) {
    float saved[3];
    saved[0] = entity->origin[0];
    saved[1] = entity->origin[1];
    saved[2] = entity->origin[2];
    entity->origin[0] = pos[0];
    entity->origin[1] = pos[1];
    entity->origin[2] = pos[2];
    ApplyRadiusDamageToEntities(entity, entity, -damage - 10, entity, 8, 17);
    ApplyRadiusDamageToEntities(entity, entity, damage, entity, 8, 17);
    ApplyRadiusDamageToEntities(entity, entity, -damage - 2, entity, 8, 17);
    entity->origin[0] = saved[0];
    entity->origin[1] = saved[1];
    entity->origin[2] = saved[2];
}

int CheckBotPlayerWomanModelAndMarkObjectives(CIdealObject* obj) {
    if (!obj || !obj->world || !obj->world->owner) return 0;
    char model[256];
    strcpy(model, obj->world->owner->playerState->modelName);
    _strupr(model);
    char* ext = strstr(model, ".SMD");
    if (ext) *ext = 0;
    int start = strlen(model);
    while (start > 0 && model[start - 1] != '\\' && model[start - 1] != '/') --start;
    for (int i = 0; g_eeWomanModels[i]; ++i)
        if (!_stricmp(model + start, g_eeWomanModels[i])) return 1;
    return 0;
}

// The control callback reports the main callback name with its own line number.
#define EE_UNGUARD(line) \
    catch (char* message) { throw message; } \
    catch (...) { \
        g_pEngineHost->ReportContext("%s at line %i", functionName, line); \
        throw; \
    }

void AICallback_EE_Main_Init(CIdealObject* obj) {
    if (obj->type == 3) obj->BuildIndexedFloatTable(g_eeMainFloats);
}

void AICallback_EE_R_LOVE_Process(CIdealRule* rule) {
    if (rule->world->motionFlags & 8) return;
    // The original checks the rule only after reading its world flags.
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (op && op->prototype) {
        int type = op->prototype->objectType;
        if (type > 0 && (type <= 2 || type == 6)) op->score -= 40000;
    }
}

void AICallback_EE_WOMAN_Control_Think(CIdealObjective* obj) {
    SHINE_GUARD("AIF_OBJ_EE_Main_Think") {
        if (!obj->LookupIdealObjectInBucket("EE_OB_WOMAN_Process", 0, 3, true)) {
            CIdealObjective* goal = obj->world->AIFindOrCreateObjective("EE_OB_WOMAN_Process", 1, 0, obj);
            if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
            obj->nextThink = g_flServer_game_time + 5;
        } else {
            obj->nextThink = g_flServer_game_time + 2;
        }
        CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
        CIdealObjective* main = obj->world->mainObjective;
        if (obj->moveTo || _strnicmp(main->name, "EE_OB", 5)) {
            bot->hullRadius = 0;
            bot->hullMinZ = 0;
            bot->flags &= ~0x40000;
        }
    } EE_UNGUARD(g_eeControlLine)
}
#undef EE_UNGUARD

void AICallback_EE_WOMAN_Control_CheckChild(CIdealObject* obj, IdealEventRecord* event) {
    if (!event || !event->extraData || ((CIdealObject*)event->extraData)->type != 3) return;
    obj->ScheduleNextThink(g_flServer_game_time + 20);
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    bot->hullRadius = 5;
    bot->hullMinZ = 0;
}

// Slot60 uses six stack words in the shared base class. The bot implementation
// takes two float arguments in slots 3 and 4 and returns the queued event.
static inline void SendPartnerEvent(CEntity* source, CEntity* target, int subtype) {
    const int delayBits = 0x3e4ccccd;   // 0.2f
    const int weightBits = 0x3f800000;  // 1.0f
    IdealEventRecord* event = (IdealEventRecord*)source->Slot60(
        40, subtype, delayBits, weightBits, 2, 0);
    if (event) {
        event->SetTarget(target);
        event->SetSource(source);
    }
}

static inline void NotifyPartner(CIdealObject* process, int slot, CEntity* owner, int subtype) {
    if (process->GetStorageDword(slot))
        SendPartnerEvent((CEntity*)process->GetStorageDword(slot), owner, subtype);
}

void AICallback_EE_WOMAN_Process_Think(CIdealObject* obj) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    unsigned state = obj->GetStorageDword(0);
    if (!state) {
        obj->SetStorageDword(1, 0);
        obj->SetStorageDword(2, 0);
        ShineIntrusiveLink* head = &g_sServerCollisionWorld.list5;
        for (ShineIntrusiveLink* link = head->next; link != head; ) {
            CEntity* other = (CEntity*)((char*)link - 0x4f4);
            link = link->next;
            SendPartnerEvent(other, bot, 0);
        }
        obj->SetStorageDword(0, 1);
    } else if (state == 1) {
        if (!obj->GetStorageDword(1) && !obj->GetStorageDword(2)) {
            obj->SetStorageDword(0, 5);
        } else {
            NotifyPartner(obj, 1, bot, 1);
            NotifyPartner(obj, 2, bot, 1);
            obj->SetStorageDword(0, 2);
            if (!obj->LookupIdealObjectInBucket("EE_OB_WOMAN_Go", 0, 3, true)) {
                CIdealObjective* goal = obj->world->AIFindOrCreateObjective("EE_OB_WOMAN_Go", 2, 0, obj);
                if (goal) goal->ScheduleNextThink(g_flServer_game_time + 0.05);
            }
            obj->world->path.stuck = -1;
        }
    } else if (state == 3) {
        if (!obj->LookupIdealObjectInBucket("EE_OB_WOMAN_Wait", 0, 3, true)) {
            CIdealObjective* goal = obj->world->AIFindOrCreateObjective("EE_OB_WOMAN_Wait", 2, 0, obj);
            if (goal) goal->time = g_flServer_game_time + 20;
        }
    } else if (state == 4) {
        if (!obj->LookupIdealObjectInBucket("EE_OB_WOMAN_Play", 0, 3, true)) {
            CIdealObjective* goal = obj->world->AIFindOrCreateObjective("EE_OB_WOMAN_Play", 2, 0, obj);
            if (goal) {
                goal->ScheduleNextThink(g_flServer_game_time + 0.05);
                float fraction = (rand() & 32767) * (1.0f / 32767);
                goal->time = fraction * 40 + g_flServer_game_time + 60;
            }
        }
    }
    switch (obj->GetStorageDword(0)) {
    case 2:
    case 3:
        NotifyPartner(obj, 1, bot, 1);
        NotifyPartner(obj, 2, bot, 1);
        break;
    case 4:
        NotifyPartner(obj, 1, bot, 1);
        NotifyPartner(obj, 2, bot, 2);
        break;
    case 5:
        bot->hullRadius = 5;
        bot->hullMinZ = 0;
        break;
    }
    obj->nextThink = g_flServer_game_time + 1.3;
}

void AICallback_EE_WOMAN_Process_CheckChild(CIdealObject* obj, IdealEventRecord* event) {
    if (!event) return;
    CIdealObject* child = (CIdealObject*)event->extraData;
    if (!child || child->type != 3) return;
    if (!_stricmp(child->name, "EE_OB_WOMAN_Go") && obj->GetStorageDword(0) == 2)
        obj->SetStorageDword(0, 3);
    else if (!_stricmp(child->name, "EE_OB_WOMAN_Wait"))
        obj->SetStorageDword(0, 4);
    else if (!_stricmp(child->name, "EE_OB_WOMAN_Play"))
        obj->SetStorageDword(0, 5);
    obj->ScheduleNextThink(g_flServer_game_time + 0.2);
}

void AICallback_EE_WOMAN_Process_Check(CIdealObject* obj, void*, CIdealProcedure* out) {
    if (obj->world->owner->health <= 0) {
        out->result = 2;
        out->text = "WOMANPROCESS_END_BOT_DIE";
        return;
    }
    if (obj->GetStorageDword(0) == 5) {
        out->result = 3;
        out->text = "WOMANPROCESS_END_NO_MAN";
        return;
    }
    out->result = 0;
}

void AICallback_EE_WOMAN_Go_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    if (bot->health <= 0) {
        out->result = 2;
        out->text = "WOMANGO_END_BOT_DIE";
        return;
    }
    if (bot->currentWaypoint && bot->currentWaypoint == obj->waypoint) {
        out->result = 2;
        out->text = "WOMANGO_END_ATTARGPOI";
        return;
    }
    bot->hullRadius = 5;
    bot->hullMinZ = 0;
    FollowPath(obj, bot);
    out->result = 0;
}

void AICallback_EE_WOMAN_Wait_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CEntity* bot = obj->world->owner;
    if (bot->health <= 0) { out->result = 2; return; }
    obj->waypoint = 0;
    if ((bot->flags & 0x200) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    obj->moveTo = 0;
    if (g_flServer_game_time > obj->time) { out->result = 3; return; }
    CIdealObject* process = obj->parentGoal;
    if (!process) { out->result = -1; return; }
    bool ready = true, otherReady = true;
    CEntity* a = (CEntity*)process->GetStorageDword(1);
    CEntity* b = (CEntity*)process->GetStorageDword(2);
    if (a) {
        CIdealObject* state = obj->GetCircumstance("C_EnemyState", a);
        if (state && state->key && a->currentWaypoint != bot->currentWaypoint &&
            !WithinRadius(bot->origin, a->origin, 64)) ready = false;
    }
    if (b) {
        CIdealObject* state = obj->GetCircumstance("C_EnemyState", b);
        if (state && state->key && b->currentWaypoint != bot->currentWaypoint &&
            !WithinRadius(bot->origin, b->origin, 64)) otherReady = false;
    }
    if (ready && otherReady) { out->result = 4; return; }
    out->result = 0;
}

static inline void ChoosePlayAction(CIdealObject* obj) {
    float fraction = (rand() & 32767) * (1.0f / 32767);
    int action = (int)(fraction * 4);
    if (action == 4) action = 3;
    obj->SetStorageDword(0, action);
}

void AICallback_EE_WOMAN_Play_Init(CIdealObject* obj) {
    ChoosePlayAction(obj);
}

void AICallback_EE_WOMAN_Play_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    if (obj->world->owner->health <= 0) { out->result = -1; return; }
    if (!obj->parentGoal) { out->result = -1; return; }
    if (obj->time < g_flServer_game_time) { out->result = -1; return; }
    out->result = 0;
    char* name = "EE_OB_WOMAN_DrinkingDeer";
    switch (obj->GetStorageDword(0)) {
    case 0: name = "EE_OB_WOMAN_DrinkingDeer"; break;
    case 1: name = "EE_OB_WOMAN_MONIKA"; break;
    case 2: name = "EE_OB_WOMAN_SKHETA"; break;
    case 3: name = "EE_OB_WOMAN_BACKSKHETA"; break;
    }
    if (!obj->LookupIdealObjectInBucket(name, 0, 3, true)) {
        CIdealObjective* goal = obj->world->AIFindOrCreateObjective(name, 1, 0, obj);
        if (goal) {
            float fraction = (rand() & 32767) * (1.0f / 32767);
            goal->time = fraction * 15 + g_flServer_game_time + 18;
            goal->ScheduleNextThink(g_flServer_game_time + 0.05);
        }
    }
}

void AICallback_EE_WOMAN_Play_CheckChild(CIdealObject* obj, IdealEventRecord* event) {
    if (event && event->extraData && ((CIdealObject*)event->extraData)->type == 3)
        ChoosePlayAction(obj);
}

void AICallback_EE_WOMAN_Play_Think(CIdealObjective* obj) {
    CEntity* owner = obj->world->owner;
    obj->nextThink = g_flServer_game_time + 0.5;
    if (owner->health <= 0 || !obj->parentGoal) return;
    CIdealObject* process = obj->parentGoal;
    NotifyPartner(process, 1, owner, 2);
    NotifyPartner(process, 2, owner, 2);
}

float EvalTrigWeightCurve(float angle) {
    double offset = cos(angle) - 1.0;
    return (sqrt(sin(angle) + 1.02) + offset * offset * 0.1) * 0.7;
}

static inline bool ValidateAttachment(CIdealObject* obj) {
    if (obj->key) {
        CEntity* current = g_ppServer_entities[obj->entityIndex];
        if (current && current->uniqueId == obj->attachedId && !current->removedOrInvalid)
            return true;
        obj->key = 0;
    }
    return false;
}

void AICallback_C_EnemyState_Think(CIdealObject* obj) {
    if (!ValidateAttachment(obj)) { obj->deleted = 1; return; }
    CEntity* entity = (CEntity*)obj->key;
    if (entity->entityType != 41 && !entity->client) { obj->deleted = 1; return; }
    if (obj->ReadDword(8)) {
        float attacked = obj->ReadFloat(13);
        if (g_flServer_game_time - attacked > 5) obj->WriteDword(8, 0);
    }
    float fraction = g_aFastRandTable256[g_byFastRandIndex++];
    obj->nextThink = g_flServer_game_time + fraction * 0.2 + 0.4;
}

void AICallback_C_EnemyState_Init(CIdealObject* obj) {
    if (obj->type != 5) return;
    obj->WriteFloat(0, g_flServer_game_time);
    obj->SetStorageWord1(1, 1);
    obj->SetStorageWord0(1, 1);
    obj->SetStorageWord1(2, 0);
    obj->SetStorageWord0(2, 0);
    obj->SetStorageWord1(3, 0);
    obj->SetStorageWord0(3, 0);
    obj->SetStorageWord1(4, 0);
    obj->SetStorageWord0(4, 0);
    obj->SetStorageWord1(5, 0);
    obj->SetStorageWord0(5, 0);
    obj->WriteFloat(6, 100);
    obj->WriteFloat(7, 0);
    obj->WriteDword(8, 0);
    obj->WriteDword(9, 0);
    obj->WriteDword(10, 0);
    obj->WriteFloat(11, g_flServer_game_time - 100);
    obj->WriteFloat(12, g_flServer_game_time - 100);
    obj->WriteFloat(16, 0);
    obj->WriteFloat(17, 0);
    obj->WriteFloat(18, 400);
}

void AICallback_C_ItemState_Think(CIdealObject* obj) {
    g_itemThinkLine = 281;
    if (!ValidateAttachment(obj)) {
        g_itemThinkLine = 283;
        obj->deleted = 1;
        return;
    }
    g_itemThinkLine = 286;
    if (!obj->key) {
        g_itemThinkLine = 288;
        obj->deleted = 1;
        return;
    }
    g_itemThinkLine = 291;
    CEntity* entity = (CEntity*)obj->key;
    if (entity->entityType != 55 && entity->entityType != 56) {
        g_itemThinkLine = 294;
        obj->deleted = 1;
        return;
    }
    g_itemThinkLine = 297;
    float delay = g_aFastRandTable256[g_byFastRandIndex++];
    obj->nextThink = g_flServer_game_time + delay + 5;
}

void AICallback_C_NearstEnemy(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    CEntity* owner = obj->world->owner;
    float pos[3];
    pos[0] = owner->origin[0];
    pos[1] = owner->origin[1];
    pos[2] = owner->origin[2];
    CEntity* enemy = SortEnemyEntitiesByDistance(pos, owner);
    if (enemy) {
        obj->AllocateStorage();
        int count = 0;
        while (enemy && count < 24) {
            obj->WriteDword(count, (unsigned)enemy);
            enemy = enemy->chain;
            ++count;
        }
        obj->lastValue = count;
    } else {
        obj->lastValue = 0;
    }
}

void AICallback_C_RocketState_Think(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    ValidateAttachment(obj);
    float created = obj->ReadFloat(0);
    float lastSeen = obj->ReadFloat(1);
    CEntity* owner = obj->world->owner;
    if (g_flServer_game_time - created > 10) { obj->deleted = 1; return; }
    if (g_flServer_game_time - lastSeen > 5) { obj->deleted = 1; return; }
    if (obj->lastValue == 0) {
        if (obj->ReadFloat(3) + 1 < g_flServer_game_time) { obj->deleted = 1; return; }
        float vx = obj->points[1][0], vy = obj->points[1][1], vz = obj->points[1][2];
        float x = obj->points[3][0] - owner->origin[0];
        float y = obj->points[3][1] - owner->origin[1];
        float z = obj->points[3][2] - owner->origin[2];
        float square = z*z + y*y + x*x;
        unsigned bits = *(unsigned*)&square;
        float distance;
        float length;
        if (!bits) goto zero;
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        length = *(float*)&bits;
        if (length == 0) {
        zero:
            distance = 0;
        } else {
            float scale = 1 / length;
            x *= scale;
            y *= scale;
            z *= scale;
            distance = length;
        }
        float scale = InverseLength(vz*vz + vy*vy + vx*vx);
        if (scale != 0) {
            vx *= scale;
            vy *= scale;
            vz *= scale;
        }
        if (z*vz + y*vy + x*vx > 0.1 && distance > 256) {
            obj->deleted = 1;
            return;
        }
    }
    obj->nextThink = g_flServer_game_time + 0.3;
}

void AICallback_C_RocketState_Init(CIdealObject* obj) {
    if (obj->type != 5) return;
    obj->WriteFloat(0, g_flServer_game_time);
    obj->WriteFloat(1, g_flServer_game_time - 1);
    obj->WriteFloat(3, g_flServer_game_time + 10);
}

void SimulateProjectileBallisticTrajectory(float* start, float* velocity, float limit,
                                          float floorZ, float* end, float* finalVelocity) {
    float normal[3], speed[3], pos[3];
    float elapsed = 0;
    normal[0] = 0;
    normal[1] = 0;
    normal[2] = 1;
    pos[0] = start[0];
    pos[1] = start[1];
    pos[2] = start[2];
    speed[0] = velocity[0];
    speed[1] = velocity[1];
    speed[2] = velocity[2];
    float gravity = g_cvar_sv_gravity.numericValue * 0.1;
    gravity *= 0.5;
    while (elapsed < limit) {
        elapsed += 0.1;
        speed[2] -= gravity;
        pos[0] += speed[0] * 0.1f;
        pos[1] += speed[1] * 0.1f;
        pos[2] += speed[2] * 0.1f;
        if (speed[2] < 0 && pos[2] < floorZ) {
            pos[2] = floorZ;
            g_playerMoveLocals.ClipVelocityVector(speed, normal, speed, 1.5f);
            if (speed[2] < 50) {
                end[0] = pos[0];
                end[1] = pos[1];
                end[2] = pos[2];
                finalVelocity[0] = 0;
                finalVelocity[1] = 0;
                finalVelocity[2] = 0;
                return;
            }
        }
        speed[2] -= gravity;
    }
    end[0] = pos[0];
    end[1] = pos[1];
    end[2] = pos[2];
    finalVelocity[0] = speed[0];
    finalVelocity[1] = speed[1];
    finalVelocity[2] = speed[2];
}

void AICallback_C_GrenadeState_Think(CIdealObject* obj) {
    if (obj->type != 5) return;
    ValidateAttachment(obj);
    float start = obj->ReadFloat(0);
    float seen = obj->ReadFloat(1);
    float delay = g_cvar_w_grenade_delay.numericValue;
    if (g_flServer_game_time - start > delay + 0.6) { obj->deleted = 1; return; }
    if (g_flServer_game_time - seen > delay) { obj->deleted = 1; return; }
    if (obj->ReadFloat(5) + 0.6 < g_flServer_game_time) { obj->deleted = 1; return; }
    obj->nextThink = g_flServer_game_time + 0.2;
}

void AICallback_C_GrenadeState_Init(CIdealObject* obj) {
    if (obj->type != 5) return;
    obj->WriteFloat(0, g_flServer_game_time);
    obj->WriteFloat(1, g_flServer_game_time);
    obj->WriteFloat(2, g_flServer_game_time);
    obj->WriteFloat(5, g_flServer_game_time + 2.5);
    if (obj->key) obj->WriteFloat(3, -30000);
}

float ComputeProjectileDodgeDangerScore(float path, float explosion) {
    float danger = 0;
    if (path < 100) {
        danger = (160 - path) * 0.06;
        danger *= danger;
        if (path < 48) {
            float close = (48 - path) * 0.5;
            danger += close * close;
        }
    }
    if (explosion < 200) {
        float blast = (200 - explosion) * 0.07;
        danger += blast * blast;
    }
    return danger;
}

// The two collectors use different expiry slots. A separate inline call changes
// VC6's register allocation for the parameter checks.
#define COLLECT_REFPOINTS(name, slot) \
int name(void*, CIdealObject* obj, CIdealCircumstance* projectile) { \
    if (!obj || !projectile) return 0; \
    float point[3]; \
    int count = 0; \
    CEntity* owner = obj->world->owner; \
    for (; projectile; projectile = (CIdealCircumstance*)projectile->chain) { \
        if (obj->world->markedCount >= 32) break; \
        float ownerX = owner->origin[0]; \
        point[0] = projectile->points[2][0]; \
        point[1] = projectile->points[2][1]; \
        point[2] = projectile->points[2][2]; \
        float x = ownerX - point[0]; \
        if (fabs(x) > 512) continue; \
        float y = owner->origin[1] - point[1]; \
        if (fabs(y) > 512) continue; \
        float z = owner->origin[2] - point[2]; \
        if (fabs(z) > 512) continue; \
        if (z*z + y*y + x*x > 512*512) continue; \
        if (projectile->ReadFloat(slot) - g_flServer_game_time >= 3) continue; \
        CWaypointNode* node = g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph( \
            point, owner->currentWaypoint, 0, 0, 0); \
        if (node && WithinRadius(node->origin, point, 512) && \
            obj->world->AddIdealObjectUniqueEntry(node)) ++count; \
    } \
    return count; \
}

COLLECT_REFPOINTS(CollectNearbyGrenadeRefpoints, 5)
COLLECT_REFPOINTS(CollectNearbyRocketRefpoints, 3)
#undef COLLECT_REFPOINTS

float FastSqrtDistanceSq(unsigned bits) {
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

bool IsPointWithinCubeAndSphere(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

bool IsVecWithinCubeAndSphere(float* v, float radius) {
    if (v[0] <= radius && v[0] >= -radius &&
        v[1] <= radius && v[1] >= -radius &&
        v[2] <= radius && v[2] >= -radius &&
        v[2]*v[2] + v[1]*v[1] + v[0]*v[0] <= radius*radius)
        return true;
    return false;
}

IdealFloatSpec g_deviationFloats[] = {
    {"ENEMY_VIS_DANGER", 0.2f, 0},
    {"ENEMY_DIST_DANGER", 1, 1},
    {"ENEMY_CRITICAL_DIST", 512, 2},
    {"BOT_ENEMY_DANGER", 1, 3},
    {"ENEMY_WEAPON_DANGER", 1, 4},
    {"ENEMY_CRITICAL_WEAPON", 6, 5},
    {"BASE_SKILL", 9, 6},
    {"NO_CHANGE_WEIGHT", 50, 7},
    {"STOP_WEIGHT", 60, 8},
    {"STOP_AND_JUMP_WEIGHT", 100, 9},
    {"JUMP_TO_TRACE_FORWARD_WEIGHT", 280, 10},
    {"JUMP_TO_TRACE_BACKWARD_WEIGHT", 80, 11},
    {"JUMP_TO_TRACE_FORWARD1_WEIGHT", 180, 12},
    {"JUMP_TO_TRACE_BACKWARD1_WEIGHT", 60, 13},
    {"JUMP_FORWARD_WEIGHT", 50, 14},
    {"JUMP_BACKWARD_WEIGHT", 50, 15},
    {"JUMP_LEFT_WEIGHT", 70, 16},
    {"JUMP_RIGHT_WEIGHT", 70, 17},
    {"BREAKWAY_FACTOR", 1, 18},
    {0}
};

void AICallback_OTHER_Deviation_Init(CIdealObject* obj) {
    if (obj) obj->BuildIndexedFloatTable(g_deviationFloats);
}

void AICallback_OTHER_Deviation_EventEntry(CIdealObject* obj, void* data) {
    SHINE_GUARD("AIF_OBJ_OTHER_Deviation_EventEntry") {
        IdealEventRecord* event = (IdealEventRecord*)data;
        if (!event || event->type == 3) return;
        if (event->type == 22 && obj->nextThink > g_flServer_game_time + 0.05)
            obj->ScheduleNextThink(g_flServer_game_time + 0.05);
    } SHINE_UNGUARD
}

void AICallback_C_EnemyPredict_Init(CIdealObject* obj) {
    if (obj->type != 5) return;
    obj->extended = (CIdealExtendedData*)CIdealExtendedDataMetadata::registry.Create(
        "EnemyPredict", (int*)0, (int*)0);
    if (obj->extended) obj->extended->owner = obj;
}

int CountActiveBotWeaponFireActions(char* name, CEntity* enemy, CIdealObject* obj) {
    int count = 0;
    ShineIntrusiveLink* head = &obj->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; ) {
        CIdealObjective* goal = ObjectiveAt(link);
        link = link->next;
        if (!goal->deleted && IsWeaponFireActionName(goal) &&
            (goal->enemy != enemy || _stricmp(goal->name, name))) {
            goal->UnlinkAndDestroy();
            ++count;
        }
    }
    return count;
}

bool IsWeaponFireActionName(CIdealObject* obj) {
    if (!obj) return false;
    if (!_stricmp(obj->name, "OB_PISTOL_Fire")) return true;
    if (!_stricmp(obj->name, "OB_MACHINEGUN_Fire")) return true;
    if (!_stricmp(obj->name, "OB_SHOTGUN_Fire")) return true;
    if (!_stricmp(obj->name, "OB_RIFLE_Fire")) return true;
    if (!_stricmp(obj->name, "OB_HYPERBLASTER_Fire")) return true;
    if (!_stricmp(obj->name, "OB_GLAUNCHER_Fire")) return true;
    if (!_stricmp(obj->name, "OB_RLAUNCHER_Fire")) return true;
    if (!_stricmp(obj->name, "OB_SUPERSONIC_Fire")) return true;
    if (!_stricmp(obj->name, "OB_ELEKTRA_Fire")) return true;
    return false;
}

int CheckBotWeaponFireConditions(CIdealObjective* obj, CEntity* owner, int ammo, char** reason) {
    if (reason) *reason = g_szEmptyString;
    obj->ValidateEnemy();
    CEntity* enemy = (CEntity*)obj->enemy;
    if (!enemy) { *reason = "NO_ENEMY!"; return 6; }
    if (ammo <= 0) { *reason = "FIGHTING_END_NOT_AMMO"; return 4; }
    if (obj->world->mainObjective == obj) { *reason = "IS_MAIN"; return 6; }
    CIdealObject* state = obj->GetCircumstance("C_EnemyState", enemy);
    if (!state || !state->key) { *reason = "FIGHTING_END_ENEMY_REMOVED"; return 13; }
    if (state->ReadFloat(6) < 1) { *reason = "FIGHTING_END_ENEMY_DIE"; return 1; }
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && enemy->teamNumber == owner->teamNumber) {
        *reason = "FIGHTING_END_ENEMY_IS_NOT_ENEMY!!!";
        return -1;
    }
    ShineIntrusiveLink* head = &obj->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; link = link->next) {
        CIdealObjective* other = ObjectiveAt(link);
        if (other != obj && other->parentGoal == obj->parentGoal && IsWeaponFireActionName(other)) {
            *reason = "OTHER_FIRE";
            return 6;
        }
    }
    return 0;
}

bool CheckOrRequestBotWeapon(int weapon, CEntity* bot, CIdealObject* obj) {
    if (GetEntityActiveWeaponIndex(bot) != weapon) {
        unsigned buttons = obj->world->actionButtons;
        switch (weapon) {
        case 0: buttons |= 0x8000; break;
        case 1: buttons |= 0x10000; break;
        case 2: buttons |= 0x20000; break;
        case 3: buttons |= 0x40000; break;
        case 4: buttons |= 0x80000; break;
        case 5: buttons |= 0x100000; break;
        case 6: buttons |= 0x200000; break;
        case 7: buttons |= 0x400000; break;
        case 8: buttons |= 0x800000; break;
        }
        obj->world->actionButtons = buttons;
        return false;
    }
    return true;
}
}

extern int g_nWaypoint_search_gen;
extern "C" float GetItemRespawnDurationById(int);
extern "C" void AICallback_C_ItemState(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    ValidateAttachment(obj);
    CEntity* item = (CEntity*)obj->key;
    if (!item) {
        obj->deleted = 1;
        obj->lastValue = 0;
        return;
    }
    ++g_nWaypoint_search_gen;
    float center[3];
    center[0] = item->maxs[0] + item->mins[0];
    center[1] = item->maxs[1] + item->mins[1];
    center[2] = item->maxs[2] + item->mins[2];
    center[0] = center[0] * 0.5f + item->origin[0];
    center[1] = center[1] * 0.5f + item->origin[1];
    center[2] = center[2] * 0.5f + item->origin[2];
    center[2] += 30;
    item->currentWaypoint = g_sServerCollisionWorld.waypointGraph.SearchIdealWaypointGraph(
        center, item->currentWaypoint, item->groundEntity, &item->waypointEnvironment, 0);
    if (obj->world->owner->BotTraceVisibilityToObject((CEntity*)obj->key)) {
        obj->lastValue = 1;
        obj->WriteFloat(2, g_flServer_game_time);
        float next = obj->ReadFloat(1);
        if (next < g_flServer_game_time) {
            if (((CEntity*)obj->key)->serverFlags & 1) {
                float delay = GetItemRespawnDurationById(item->spawnParam);
                next += delay;
                if (next < g_flServer_game_time) next = g_flServer_game_time + delay;
                obj->WriteFloat(1, next);
            }
        } else if (!(((CEntity*)obj->key)->serverFlags & 1)) {
            obj->WriteFloat(1, g_flServer_game_time - 1);
        }
        return;
    } else {
        obj->lastValue = 0;
    }
}

static inline void InsertByDistance(CEntity*& first, CEntity* item, float* pos, double zScale) {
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

extern "C" CEntity* SortItemEntitiesByDistance(float* pos) {
    CEntity* first = 0;
    ShineIntrusiveLink* head = &g_sServerCollisionWorld.list4;
    for (ShineIntrusiveLink* link = head->next; link != head; ) {
        CEntity* item = (CEntity*)((char*)link - 0x4ec);
        link = link->next;
        if (item->removedOrInvalid || (item->entityType != 55 && item->entityType != 56)) continue;
        InsertByDistance(first, item, pos, 1.25);
    }
    return first;
}

extern "C" int g_nServer_max_clients;
extern "C" CEntity* SortEnemyEntitiesByDistance(float* pos, CEntity* self) {
    CEntity* first = 0;
    ShineIntrusiveLink* head = &g_sServerCollisionWorld.list5;
    for (ShineIntrusiveLink* link = head->next; link != head; ) {
        CEntity* bot = (CEntity*)((char*)link - 0x4f4);
        link = link->next;
        if (bot->removedOrInvalid || bot->entityType != 41 || bot == self) continue;
        if (g_serverServices.GameRulesGetCurrentType() >= 3 && bot->teamNumber == self->teamNumber)
            continue;
        InsertByDistance(first, bot, pos, 2);
    }
    for (int i = 0; i < g_nServer_max_clients + 1; ++i) {
        CEntity* client = g_ppServer_entities[i];
        if (!client || client->removedOrInvalid || !client->client || (client->flags & 0x400000) ||
            !client->className || !client->playerState) continue;
        if (g_serverServices.GameRulesGetCurrentType() >= 3 && client->teamNumber == self->teamNumber)
            continue;
        InsertByDistance(first, client, pos, 1);
    }
    return first;
}

extern "C" NetworkCvar g_cvar_ai_trace_stats;
void RecordStringAndValueOccurrence(char*, int);
extern "C" float EvaluateBotDeviationStepCost(float* origin, float* step, CEntity* pass) {
    float below[3], half[3], maxs[3], mins[3], end[3], start[3];
    float gravity = g_cvar_sv_gravity.numericValue;
    CopyPosition(start, origin);
    start[2] += 18;
    mins[0] = -16;
    mins[1] = -16;
    mins[2] = 0;
    maxs[0] = 16;
    maxs[1] = 16;
    maxs[2] = 64;
    half[0] = step[0] * 0.5f + start[0];
    half[1] = step[1] * 0.5f + start[1];
    half[2] = step[2] * 0.5f + start[2] - gravity * 0.125;
    end[0] = start[0] + step[0];
    end[1] = start[1] + step[1];
    end[2] = start[2] + step[2];
    end[2] -= gravity * 0.5;
    CopyPosition(below, end);
    below[2] -= 300;
    char* file = "F:\\prejects\\shine2\\ShineDll\\engine\\server\\game\\gameobjects\\bots\\botaiprocedures\\DeviationFromRocketsOProcs.cpp";
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 1564);
    ServerTraceResult trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        start, mins, maxs, end, pass, 0x103, 0);
    if (trace.startSolid || trace.fraction < 0.75) return 1000000;
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 1570);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        half, mins, maxs, below, pass, 0x103, 0);
    if (trace.startSolid || trace.fraction == 1) return 1000000;
    float cost = 0;
    CReferenceMap& graph = g_sServerCollisionWorld.waypointGraph;
    graph.ScanNearbyNavigationTargets(origin, step, g_ppServer_entities[0]);
    if (graph.sampleCount > 0) {
        int visible = 0;
        for (int i = 0; i < graph.sampleCount; ++i) {
            CBotTrajectorySample* sample = &graph.trajectory[i];
            if (origin[2] - 160 > sample->position[2]) {
                if (!visible) cost += 6;
                break;
            }
            if (sample->candidateCount <= 0) continue;
            if (sample->candidates[0]->triggerCount && sample->candidates[0]->triggers[0]->className &&
                !_stricmp(sample->candidates[0]->triggers[0]->className, "trigger_hurt")) {
                cost += 1;
                continue;
            }
            if (graph.CheckWaypointLineOfSightToPoint(sample->candidates[0]->origin, 0, 0)) {
                if (sample->candidates[0]->hasWater) cost += 4;
                ++visible;
            }
        }
    }
    return cost;
}

extern "C" void EvaluateGrenadeDeviationDistancesWithGravity(CIdealCircumstance*, float*, float, float*, float*, float*);
extern "C" void EvaluateRocketDeviationDistancesWithGravity(CIdealCircumstance*, float*, float, float*, float*, float*);

// Grenades are scored only on dry nodes. The rocket callback evaluates
// danger before testing for water, even when it discards the result.
extern "C" float ScoreGrenadeDeviationDirection(float* origin, float* step, CIdealCircumstance* projectiles, CEntity* pass) {
    // Midpoint and downward probe; bounding box maximum and minimum.
    float samplePoints[2][3], bounds[2][3], end[3];
    float start[3];
    struct { float path, speed, blast; } distance;
    float gravity = g_cvar_sv_gravity.numericValue;
    CopyPosition(start, origin);
    start[2] += 18;
    bounds[1][0] = -16;
    bounds[1][1] = -16;
    bounds[1][2] = 0;
    bounds[0][0] = 16;
    bounds[0][1] = 16;
    bounds[0][2] = 64;
    samplePoints[0][0] = step[0] * 0.5f + start[0];
    samplePoints[0][1] = step[1] * 0.5f + start[1];
    samplePoints[0][2] = step[2] * 0.5f + start[2] - gravity * 0.125;
    end[0] = start[0] + step[0];
    end[1] = start[1] + step[1];
    end[2] = start[2] + step[2];
    end[2] -= gravity * 0.5;
    CopyPosition(samplePoints[1], end);
    samplePoints[1][2] -= 300;
    char* file = "F:\\prejects\\shine2\\ShineDll\\engine\\server\\game\\gameobjects\\bots\\botaiprocedures\\DeviationFromRocketsOProcs.cpp";
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 299);
    ServerTraceResult trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        start, bounds[1], bounds[0], end, pass, 0x103, 0);
    if (trace.startSolid || trace.fraction < 0.75) return 1000000;
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 305);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        samplePoints[0], bounds[1], bounds[0], samplePoints[1], pass, 0x103, 0);
    if (trace.startSolid || trace.fraction == 1) return 1000000;
    float cost = 0, best = 1000000;
    float square = step[2]*step[2] + step[1]*step[1] + step[0]*step[0];
    unsigned bits = *(unsigned*)&square;
    if (!bits) distance.speed = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        distance.speed = *(float*)&bits;
    }
    CReferenceMap& graph = g_sServerCollisionWorld.waypointGraph;
    graph.ScanNearbyNavigationTargets(origin, step, g_ppServer_entities[0]);
    if (graph.sampleCount > 0) {
        int visible = 0;
        for (int i = 0; i < graph.sampleCount; ++i) {
            CBotTrajectorySample* sample = &graph.trajectory[i];
            if (origin[2] - 200 > sample->position[2]) {
                if (!visible) cost += 6;
                break;
            }
            if (sample->candidateCount <= 0) continue;
            if (sample->candidates[0]->triggerCount && sample->candidates[0]->triggers[0]->className &&
                !_stricmp(sample->candidates[0]->triggers[0]->className, "trigger_hurt")) {
                cost += 1;
                continue;
            }
            if (graph.CheckWaypointLineOfSightToPoint(sample->candidates[0]->origin, 0, 0)) {
                EvaluateGrenadeDeviationDistancesWithGravity(projectiles, step, distance.speed, origin, &distance.path, &distance.blast);
                if (distance.blast > 200 && distance.path > 64) best = 0;
                if (sample->candidates[0]->hasWater) cost += 4;
                else {
                    float danger = ComputeProjectileDodgeDangerScore(distance.path, distance.blast);
                    if (danger < best) best = danger;
                }
                ++visible;
            }
        }
    }
    return cost * 100 + best;
}

extern "C" float ScoreRocketDeviationDirection(float* origin, float* step, CIdealCircumstance* projectiles, CEntity* pass) {
    // Midpoint and downward probe; bounding box maximum and minimum.
    float samplePoints[2][3], bounds[2][3], end[3];
    float start[3];
    struct { float path, speed, blast; } distance;
    float gravity = g_cvar_sv_gravity.numericValue;
    CopyPosition(start, origin);
    start[2] += 18;
    bounds[1][0] = -16;
    bounds[1][1] = -16;
    bounds[1][2] = 0;
    bounds[0][0] = 16;
    bounds[0][1] = 16;
    bounds[0][2] = 64;
    samplePoints[0][0] = step[0] * 0.5f + start[0];
    samplePoints[0][1] = step[1] * 0.5f + start[1];
    samplePoints[0][2] = step[2] * 0.5f + start[2] - gravity * 0.125;
    end[0] = start[0] + step[0];
    end[1] = start[1] + step[1];
    end[2] = start[2] + step[2];
    end[2] -= gravity * 0.5;
    CopyPosition(samplePoints[1], end);
    samplePoints[1][2] -= 300;
    char* file = "F:\\prejects\\shine2\\ShineDll\\engine\\server\\game\\gameobjects\\bots\\botaiprocedures\\DeviationFromRocketsOProcs.cpp";
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 1018);
    ServerTraceResult trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        start, bounds[1], bounds[0], end, pass, 0x103, 0);
    if (trace.startSolid || trace.fraction < 0.75) return 1000000;
    if (g_cvar_ai_trace_stats.integerValue) RecordStringAndValueOccurrence(file, 1024);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        samplePoints[0], bounds[1], bounds[0], samplePoints[1], pass, 0x103, 0);
    if (trace.startSolid || trace.fraction == 1) return 1000000;
    float cost = 0, best = 1000000;
    float square = step[2]*step[2] + step[1]*step[1] + step[0]*step[0];
    unsigned bits = *(unsigned*)&square;
    if (!bits) distance.speed = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        distance.speed = *(float*)&bits;
    }
    CReferenceMap& graph = g_sServerCollisionWorld.waypointGraph;
    graph.ScanNearbyNavigationTargets(origin, step, g_ppServer_entities[0]);
    if (graph.sampleCount > 0) {
        int visible = 0;
        for (int i = 0; i < graph.sampleCount; ++i) {
            CBotTrajectorySample* sample = &graph.trajectory[i];
            if (origin[2] - 160 > sample->position[2]) {
                if (!visible) cost += 6;
                break;
            }
            if (sample->candidateCount <= 0) continue;
            if (sample->candidates[0]->triggerCount && sample->candidates[0]->triggers[0]->className &&
                !_stricmp(sample->candidates[0]->triggers[0]->className, "trigger_hurt")) {
                cost += 1;
                continue;
            }
            if (graph.CheckWaypointLineOfSightToPoint(sample->candidates[0]->origin, 0, 0)) {
                EvaluateRocketDeviationDistancesWithGravity(projectiles, step, distance.speed, origin, &distance.path, &distance.blast);
                if (distance.blast > 200 && distance.path > 64) best = 0;
                float danger = ComputeProjectileDodgeDangerScore(distance.path, distance.blast);
                if (sample->candidates[0]->hasWater) cost += 4;
                else {
                    if (danger < best) best = danger;
                }
                ++visible;
            }
        }
    }
    return cost * 100 + best;
}

extern "C" NetworkCvar g_cvar_pl_maxairspeed, g_cvar_pl_maxspeed;

extern "C" void PredictBotProjectileTargetPos(CEntity* target, float lead, float* out) {
    float dir[3], motion[3], velocity[3];
    CopyPosition(velocity, target->velocity);
    CopyPosition(dir, velocity);
    dir[2] = 0;
    Normalize(dir);
    motion[0] = dir[1];
    motion[1] = -dir[0];
    motion[2] = 0;
    if (!(target->flags & 0x200)) {
        velocity[2] -= g_cvar_sv_gravity.numericValue * lead * 0.5;
        float speed = g_cvar_pl_maxairspeed.numericValue;
        float offset = speed * lead * ((rand() & 32767) * (1.0f / 32767) - 0.5) * 0.1;
        dir[0] = motion[0] * offset;
        dir[1] = motion[1] * offset;
        dir[2] = motion[2] * offset;
    } else {
        float speed = g_cvar_pl_maxspeed.numericValue;
        float offset = speed * lead * ((rand() & 32767) * (1.0f / 32767) - 0.5) * 0.1;
        dir[0] = motion[0] * offset;
        dir[1] = motion[1] * offset;
        dir[2] = motion[2] * offset;
        if (target->groundEntity) {
            velocity[0] += target->groundEntity->velocity[0];
            velocity[1] += target->groundEntity->velocity[1];
            velocity[2] += target->groundEntity->velocity[2];
        }
    }
    motion[0] = velocity[0] * lead;
    motion[1] = velocity[1] * lead;
    motion[2] = velocity[2] * lead;
    motion[0] = dir[0] + motion[0];
    float side = dir[1];
    motion[1] = side + motion[1];
    motion[2] = dir[2] + motion[2];
    out[0] = target->origin[0] + motion[0];
    out[1] = target->origin[1] + motion[1];
    out[2] = target->origin[2] + motion[2];
}

extern "C" void AICallback_C_GrenadeState(CIdealCircumstance* obj) {
    if (obj->type != 5) return;
    ValidateAttachment(obj);
    CEntity* grenade = (CEntity*)obj->key;
    if (!grenade) { obj->deleted = 1; return; }
    if (grenade->entityType != 12) { obj->deleted = 1; return; }
    obj->lastValue = 0;
    float prediction[2][3];
    float* velocity = prediction[0];
    float* position = prediction[1];
    float floorZ = obj->ReadFloat(3);
    float remaining = obj->ReadFloat(5) - g_flServer_game_time;
    if (obj->world->owner->BotTraceVisibilityToObject((CEntity*)obj->key)) {
        obj->lastValue = 1;
        obj->WriteFloat(1, g_flServer_game_time);
        obj->points[6][0] = grenade->velocity[0];
        obj->points[6][1] = grenade->velocity[1];
        obj->points[6][2] = grenade->velocity[2];
        obj->points[3][0] = grenade->origin[0];
        obj->points[3][1] = grenade->origin[1];
        obj->points[3][2] = grenade->origin[2];
        if (grenade->flags & 0x200) {
            obj->points[6][0] = obj->points[6][1] = obj->points[6][2] = 0;
            obj->WriteFloat(3, grenade->origin[2]);
            floorZ = grenade->origin[2];
        }
        SimulateProjectileBallisticTrajectory(grenade->origin, grenade->velocity, remaining,
                                              floorZ, position, velocity);
        CopyPosition(obj->points[2], position);
    } else {
        float elapsed = g_flServer_game_time - obj->lastTime;
        CopyPosition(velocity, obj->points[6]);
        CopyPosition(position, obj->points[3]);
        if (elapsed > remaining) elapsed = remaining;
        SimulateProjectileBallisticTrajectory(position, velocity, elapsed, floorZ, position, velocity);
        CopyPosition(obj->points[6], velocity);
        CopyPosition(obj->points[3], position);
    }
}
