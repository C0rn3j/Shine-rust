#include "ideal_xdata.h"
#include "ideal_event_types.h"
#include "factories/server_objects.h"
#include "class_metadata.h"
#include "guard.h"
#include "path_host.h"

struct _iobuf {
    char* _ptr;
    int _cnt;
    char* _base;
    int _flag, _file, _charbuf, _bufsiz;
    char* _tmpfname;
};

extern "C" {
extern CEntity** g_ppServer_entities;
extern char g_szScripts_resource_path[];
void* __cdecl memset(void*, int, unsigned);
int __cdecl strcmp(const char*, const char*);
char* __cdecl strcat(char*, const char*);
unsigned __cdecl strlen(const char*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fscanf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) int __cdecl fgetc(_iobuf*);
__declspec(dllimport) int __cdecl rand();
_iobuf *g_pFileIdealAssTeamInfo, *g_pFileIdealAssTeamInfoIn;
_iobuf *g_pFileIdealBotSay, *g_pFileIdealBotSayIn;
_iobuf *g_pFileIdealCtfTeamInfo, *g_pDomTeamInfoDumpFile;
_iobuf *g_pFileIdealEnemyPredict, *g_pFileIdealEnemyPredictIn;
}

CIdealExtendedData::CIdealExtendedData() {
    name = 0;
    owner = 0;
}

CIdealExtendedData::~CIdealExtendedData() {}

// These trivial methods share linker addresses with other classes.
int CIdealExtendedData::GetClassSize() { return sizeof(*this); }
void CIdealExtendedData::ResolveReferences() {}
void CIdealExtendedData::Load(char*) {}
void CIdealExtendedData::Save(char*) {}

// The registration units also emit the hierarchy accessors.
#define XDATA_HIERARCHY(T) \
    ShineClassHierarchyNode* T::GetNode() { return &T##Metadata::node; } \
    void T::PrintHierarchy(_iobuf* file) { T##Metadata::node.PrintTree(file, g_szEmptyString); }

XDATA_HIERARCHY(CIdealExtendedData)
XDATA_HIERARCHY(CIdealXData_ASS_TeamInfo)
XDATA_HIERARCHY(CIdealXData_BotSay)
XDATA_HIERARCHY(CIdealXData_CTF_TeamInfo)
XDATA_HIERARCHY(CIdealXData_DOM_TeamInfo)
XDATA_HIERARCHY(CIdealXData_EnemyPredict)
#undef XDATA_HIERARCHY

int CIdealExtendedData::Dispatch(int) {
    active = false;
    return -1;
}

CIdealXData_ASS_TeamInfo::CIdealXData_ASS_TeamInfo() {
    for (int i = 0; i < 24; ++i) {
        soldiers[i].entity = 0;
        soldiers[i].uniqueId = 0;
        soldiers[i].number = 0;
        soldiers[i].flag = false;
        soldiers[i].role = 0;
        soldiers[i].weapon = 6;
        soldiers[i].targetNumber = 0;
        soldiers[i].targetId = 0;
        soldiers[i].target = 0;
    }
}

CIdealXData_ASS_TeamInfo::~CIdealXData_ASS_TeamInfo() {}

int CIdealXData_ASS_TeamInfo::GetClassSize() { return sizeof(*this); }

CIdealXData_CTF_TeamInfo::CIdealXData_CTF_TeamInfo() {
    for (int i = 0; i < 24; ++i) {
        soldiers[i].entity = 0;
        soldiers[i].flag = 0;
        soldiers[i].subRole = 0;
        soldiers[i].state = 0;
        soldiers[i].uniqueId = 0;
        soldiers[i].number = 0;
        soldiers[i].role = 0;
        soldiers[i].weapon = 6;
        soldiers[i].targetNumber = 0;
        soldiers[i].targetId = 0;
        soldiers[i].target = 0;
    }
}

CIdealXData_CTF_TeamInfo::~CIdealXData_CTF_TeamInfo() {}

int CIdealXData_CTF_TeamInfo::GetClassSize() { return sizeof(*this); }

CIdealXData_DOM_TeamInfo::CIdealXData_DOM_TeamInfo() {
    for (int i = 0; i < 24; ++i) {
        soldiers[i].entity = 0;
        soldiers[i].uniqueId = 0;
        soldiers[i].number = 0;
        soldiers[i].secondary = 0;
        soldiers[i].secondaryId = 0;
        soldiers[i].secondaryNumber = 0;
        soldiers[i].value = 0;
        soldiers[i].fallbackA = 0;
        soldiers[i].fallbackAId = 0;
        soldiers[i].fallbackANumber = 0;
        soldiers[i].fallbackB = 0;
        soldiers[i].fallbackBId = 0;
        soldiers[i].fallbackBNumber = 0;
        soldiers[i].role = 0;
        soldiers[i].state = 0;
        soldiers[i].flag = 0;
        soldiers[i].order = 0;
        soldiers[i].targetNumber = 0;
        soldiers[i].targetId = 0;
        soldiers[i].target = 0;
    }
}

CIdealXData_DOM_TeamInfo::~CIdealXData_DOM_TeamInfo() {}

int CIdealXData_DOM_TeamInfo::GetClassSize() { return sizeof(*this); }

#define TEAM_COMMAND(id, method) case id: active = true; method(); break
#define COMMON_COMMANDS \
    TEAM_COMMAND(0, UpdateEvent); \
    TEAM_COMMAND(1, ReadSlot); \
    TEAM_COMMAND(2, FindByRole); \
    TEAM_COMMAND(3, WriteSlot)

int CIdealXData_ASS_TeamInfo::Dispatch(int command) {
    switch (command) {
    COMMON_COMMANDS;
    TEAM_COMMAND(4, FindByWeapon);
    default: active = false; return -1;
    }
    return 0;
}

int CIdealXData_CTF_TeamInfo::Dispatch(int command) {
    switch (command) {
    COMMON_COMMANDS;
    TEAM_COMMAND(4, FindByWeapon);
    default: active = false; return -1;
    }
    return 0;
}

int CIdealXData_DOM_TeamInfo::Dispatch(int command) {
    switch (command) {
    COMMON_COMMANDS;
    TEAM_COMMAND(4, SetTarget);
    TEAM_COMMAND(5, SetSecondary);
    TEAM_COMMAND(6, SetFallback);
    TEAM_COMMAND(7, FindByOrder);
    default: active = false; return -1;
    }
    return 0;
}

#undef COMMON_COMMANDS
#undef TEAM_COMMAND

#define VALIDATE_SLOT(T) \
void T::Validate(int i) { \
    if (!soldiers[i].entity) return; \
    short number = soldiers[i].number; \
    CEntity* entity; \
    if (number <= 0 || number >= 1024 || !(entity = g_ppServer_entities[number]) || \
        entity->removedOrInvalid || entity != soldiers[i].entity || entity->uniqueId != soldiers[i].uniqueId) \
        soldiers[i].entity = 0; \
}

VALIDATE_SLOT(CIdealXData_ASS_TeamInfo)
VALIDATE_SLOT(CIdealXData_CTF_TeamInfo)
VALIDATE_SLOT(CIdealXData_DOM_TeamInfo)
#undef VALIDATE_SLOT

#define FIND_SOLDIERS(T, method, field, limit) \
void T::method() { \
    int query = args[0]; \
    if (query < 0 || query > limit) { \
        for (int j = 0; j < 4; ++j) pointers[j] = 0; \
        return; \
    } \
    int count = 0; \
    for (int i = 0; i < 24; ++i) { \
        Validate(i); \
        if (soldiers[i].entity && soldiers[i].field == query) { \
            pointers[count] = soldiers[i].entity; \
            ++count; \
            if (count >= 4) break; \
        } \
    } \
    for (int k = count; k < 4; ++k) pointers[k] = 0; \
}

FIND_SOLDIERS(CIdealXData_ASS_TeamInfo, FindByRole, role, 4)
FIND_SOLDIERS(CIdealXData_ASS_TeamInfo, FindByWeapon, weapon, 7)
FIND_SOLDIERS(CIdealXData_CTF_TeamInfo, FindByRole, role, 4)
FIND_SOLDIERS(CIdealXData_CTF_TeamInfo, FindByWeapon, weapon, 7)
FIND_SOLDIERS(CIdealXData_DOM_TeamInfo, FindByRole, role, 4)
FIND_SOLDIERS(CIdealXData_DOM_TeamInfo, FindByOrder, order, 5)
#undef FIND_SOLDIERS

// A null input leaves the result slots untouched. Validate only the
// matching records, since validation may clear a stale entity pointer.
#define FOR_MATCHING_SOLDIER \
    if (!pointers[0]) return; \
    for (int i = 0; i < 24; ++i) \
        if (soldiers[i].entity == pointers[0])

void CIdealXData_ASS_TeamInfo::ReadSlot() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        args[0] = soldiers[i].role;
        args[2] = soldiers[i].state;
        args[3] = soldiers[i].flag;
        values[0] = (float)soldiers[i].weapon;
        return;
    }
    for (int j = 0; j < 4; ++j) args[j] = 0;
}

void CIdealXData_CTF_TeamInfo::ReadSlot() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        args[0] = soldiers[i].role;
        args[1] = soldiers[i].subRole;
        args[2] = soldiers[i].state;
        args[3] = soldiers[i].flag;
        values[0] = (float)soldiers[i].weapon;
        return;
    }
    for (int j = 0; j < 4; ++j) args[j] = 0;
}

void CIdealXData_DOM_TeamInfo::ReadSlot() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        args[0] = soldiers[i].role;
        args[1] = soldiers[i].state;
        args[2] = soldiers[i].order;
        args[3] = (int)soldiers[i].target;
        pointers[1] = soldiers[i].secondary;
        pointers[2] = soldiers[i].fallbackA;
        pointers[3] = soldiers[i].fallbackB;
        return;
    }
    for (int j = 0; j < 4; ++j) args[j] = 0;
}

void CIdealXData_ASS_TeamInfo::WriteSlot() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        soldiers[i].role = args[0];
        soldiers[i].flag = args[3] != 0;
        return;
    }
}

void CIdealXData_CTF_TeamInfo::WriteSlot() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        soldiers[i].role = (char)args[0];
        soldiers[i].subRole = (char)args[1];
        soldiers[i].state = args[2];
        soldiers[i].flag = args[3];
        return;
    }
}

void CIdealXData_DOM_TeamInfo::WriteSlot() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        soldiers[i].role = args[0];
        soldiers[i].state = args[1];
        soldiers[i].flag = args[2];
        soldiers[i].secondary = (CEntity*)pointers[1];
        soldiers[i].fallbackA = (CEntity*)pointers[2];
        soldiers[i].fallbackB = (CEntity*)pointers[3];
        return;
    }
}

#define SET_ENTITY(field, ptr) \
    soldiers[i].field = (CEntity*)(ptr); \
    if (soldiers[i].field) { \
        soldiers[i].field##Id = soldiers[i].field->uniqueId; \
        soldiers[i].field##Number = soldiers[i].field->number; \
    }

void CIdealXData_DOM_TeamInfo::SetTarget() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        SET_ENTITY(target, pointers[1])
        return;
    }
}

void CIdealXData_DOM_TeamInfo::SetSecondary() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        SET_ENTITY(secondary, pointers[1])
        return;
    }
}

void CIdealXData_DOM_TeamInfo::SetFallback() {
    FOR_MATCHING_SOLDIER {
        Validate(i);
        if (!soldiers[i].entity) continue;
        int useA = soldiers[i].useA;
        if (soldiers[i].fallbackA == pointers[1] || soldiers[i].fallbackB == pointers[1])
            continue;
        if (useA) {
            SET_ENTITY(fallbackA, pointers[1])
        } else {
            SET_ENTITY(fallbackB, pointers[1])
        }
        return;
    }
}
#undef FOR_MATCHING_SOLDIER

static inline int SoldierIndex(CEntity* entity) {
    return entity->entityType == 41 ? ((CSBotObject*)entity)->botSlot : entity->number + 48;
}

#define RECORD_SOLDIER \
    soldiers[i].entity = event->target; \
    soldiers[i].uniqueId = event->target->uniqueId; \
    soldiers[i].number = (short)event->target->number

#define ASSIGN_ROLES(first) \
    case first: commander = i; RECORD_SOLDIER; break; \
    case first + 1: RECORD_SOLDIER; soldiers[i].role = 0; break; \
    case first + 2: RECORD_SOLDIER; soldiers[i].role = 1; break; \
    case first + 3: RECORD_SOLDIER; soldiers[i].role = 2; break; \
    case first + 4: RECORD_SOLDIER; soldiers[i].role = 3; break; \
    case first + 5: RECORD_SOLDIER; soldiers[i].role = 4; break

#define UPDATE_STATE(first) \
    case first: RECORD_SOLDIER; soldiers[i].flag = 1; break; \
    case first + 1: RECORD_SOLDIER; soldiers[i].state = 1; break; \
    case first + 2: RECORD_SOLDIER; soldiers[i].state = 0; break; \
    case first + 5: RECORD_SOLDIER; soldiers[i].flag = 0; break

// ASS and CTF use the sender's slot for type 38, or slot zero if the
// sender is missing. DOM always uses the target's slot.
void CIdealXData_ASS_TeamInfo::UpdateEvent() {
    IdealEventRecord* event = (IdealEventRecord*)pointers[0];
    if (!event) return;
    event->ValidateEntities();
    if (!event->target || !event->target->playerState) return;
    int i = 0;
    if (event->type == AI_EVT_COMBAT_ORDER) {
        if (event->source) i = SoldierIndex(event->source);
    } else {
        i = SoldierIndex(event->target);
    }
    if (i < 0 || i >= 24) return;
    int subtype = event->subtype;
    switch (event->type) {
    case 19:
        switch (subtype) { ASSIGN_ROLES(40); }
        break;
    case 21:
        switch (subtype) { UPDATE_STATE(20); }
        break;
    case 38:
        switch (subtype) {
        case 0: soldiers[i].weapon = 7; break;
        case 22: soldiers[i].weapon = 1; break;
        case 23: soldiers[i].weapon = 0; break;
        case 21:
            soldiers[i].weapon = 5;
            SET_ENTITY(target, event->target)
            break;
        case 24: soldiers[i].weapon = 6; break;
        }
        break;
    }
}

void CIdealXData_CTF_TeamInfo::UpdateEvent() {
    IdealEventRecord* event = (IdealEventRecord*)pointers[0];
    if (!event) return;
    event->ValidateEntities();
    if (!event->target || !event->target->playerState) return;
    int i = 0;
    if (event->type == AI_EVT_COMBAT_ORDER) {
        if (event->source) i = SoldierIndex(event->source);
    } else {
        i = SoldierIndex(event->target);
    }
    if (i < 0 || i >= 24) return;
    int subtype = event->subtype;
    switch (event->type) {
    case 19:
        switch (subtype) { ASSIGN_ROLES(0); }
        break;
    case 21:
        switch (subtype) { UPDATE_STATE(0); }
        break;
    case 38:
        switch (subtype) {
        case 0: soldiers[i].weapon = 7; break;
        case 1: soldiers[i].weapon = 1; break;
        case 2: soldiers[i].weapon = 0; break;
        case 3: soldiers[i].weapon = 4; break;
        case 4:
            soldiers[i].weapon = 5;
            SET_ENTITY(target, event->target)
            break;
        case 5: soldiers[i].weapon = 2; break;
        case 6: soldiers[i].weapon = 6; break;
        }
        break;
    }
}

void CIdealXData_DOM_TeamInfo::UpdateEvent() {
    IdealEventRecord* event = (IdealEventRecord*)pointers[0];
    if (!event) return;
    CEntity* bot = owner->world->owner;
    event->ValidateEntities();
    if (!event->target || !event->target->playerState) return;
    int i = SoldierIndex(event->target);
    if (i < 0 || i >= 24) return;
    int subtype = event->subtype;
    switch (event->type) {
    case 19:
        switch (subtype) {
        ASSIGN_ROLES(20);
        case 34: pointers[0] = bot; pointers[1] = event->source; SetFallback(); break;
        case 35: pointers[0] = bot; pointers[1] = event->source; SetSecondary(); break;
        case 36: pointers[0] = bot; pointers[1] = event->source; SetTarget(); break;
        }
        break;
    case 21:
        switch (subtype) {
        case 10: RECORD_SOLDIER; break;
        case 11: RECORD_SOLDIER; soldiers[i].flag = 1; break;
        case 12: RECORD_SOLDIER; soldiers[i].flag = 0; break;
        case 15: RECORD_SOLDIER; break;
        }
        break;
    case 38:
        if (event->source && event->source != bot) return;
        switch (subtype) {
        case 0: soldiers[i].order = 5; break;
        case 11:
            if (soldiers[i].order != 1) {
                soldiers[i].fallbackA = 0;
                soldiers[i].fallbackB = 0;
            }
            soldiers[i].order = 1;
            break;
        case 12: soldiers[i].order = 0; break;
        case 13: {
            soldiers[i].order = 4;
            for (int j = 0; j < 24; ++j)
                if (j != i && soldiers[j].entity && soldiers[j].order == 4)
                    soldiers[j].order = 0;
            break;
        }
        case 14:
            soldiers[i].order = 2;
            SET_ENTITY(target, event->target)
            break;
        }
        break;
    }
}

#undef ASSIGN_ROLES
#undef UPDATE_STATE
#undef RECORD_SOLDIER
#undef SET_ENTITY

#define DUMP_TEAM(T, prefix) \
void T::Slot08(int stream) { \
    _iobuf* file = (_iobuf*)stream; \
    char text[512]; \
    fprintf(file, "  --- " #T " ---\n"); \
    fprintf(file, "commanderNum = %i\n", commander); \
    fprintf(file, "soldiers:\n"); \
    for (int i = 0; i < 24; ++i) { \
        if (!soldiers[i].entity) continue; \
        owner->FormatEntityDescription(text, soldiers[i].entity); \
        fprintf(file, "%2i) %s; ", i, text); \
        char* role = g_szEmptyString; \
        switch (soldiers[i].role) { \
        case 0: role = prefix "_CARRIER"; break; \
        case 1: role = prefix "_BASE_DEFENDER"; break; \
        case 2: role = prefix "_CARRIER_DEFENDER"; break; \
        case 3: role = prefix "_ATTACK_ENEMY_CARRIER"; break; \
        case 4: role = prefix "_RETURN_FLAG"; break; \
        } \
        fprintf(file, "soldier_TEAM_STATE = %s\n", role); \
    } \
}

DUMP_TEAM(CIdealXData_ASS_TeamInfo, "ASS")
DUMP_TEAM(CIdealXData_CTF_TeamInfo, "CTF")
#undef DUMP_TEAM

void CIdealXData_ASS_TeamInfo::Save(char* path) {
    if (!path) return;
    g_pFileIdealAssTeamInfo = fopen(path, "w");
    if (!g_pFileIdealAssTeamInfo) return;
    fprintf(g_pFileIdealAssTeamInfo, "%s\n", name);
    fprintf(g_pFileIdealAssTeamInfo, "%i\n", commander);
    for (int i = 0; i < 24; ++i) {
        AssSoldier& s = soldiers[i];
        fprintf(g_pFileIdealAssTeamInfo, "%i %i %i %i %i %i %i %i\n",
                s.uniqueId, s.number, s.flag, s.role, s.state, s.weapon, s.targetNumber, s.targetId);
    }
    fflush(g_pFileIdealAssTeamInfo);
    fclose(g_pFileIdealAssTeamInfo);
}

void CIdealXData_CTF_TeamInfo::Save(char* path) {
    if (!path) return;
    g_pFileIdealCtfTeamInfo = fopen(path, "w");
    if (!g_pFileIdealCtfTeamInfo) return;
    fprintf(g_pFileIdealCtfTeamInfo, "%s\n", name);
    fprintf(g_pFileIdealCtfTeamInfo, "%i\n", commander);
    for (int i = 0; i < 24; ++i) {
        CtfSoldier& s = soldiers[i];
        fprintf(g_pFileIdealCtfTeamInfo, "%i %i %i %i %i %i %i %i %i\n",
                s.uniqueId, s.number, s.flag, s.role, s.subRole, s.state, s.weapon, s.targetNumber, s.targetId);
    }
    fflush(g_pFileIdealCtfTeamInfo);
    fclose(g_pFileIdealCtfTeamInfo);
}

void CIdealXData_DOM_TeamInfo::Save(char* path) {
    if (!path) return;
    g_pDomTeamInfoDumpFile = fopen(path, "w");
    if (!g_pDomTeamInfoDumpFile) return;
    fprintf(g_pDomTeamInfoDumpFile, "%s\n", name);
    fprintf(g_pDomTeamInfoDumpFile, "%i\n", commander);
    for (int i = 0; i < 24; ++i) {
        DomSoldier& s = soldiers[i];
        fprintf(g_pDomTeamInfoDumpFile, "%i %i %i %i\n", s.uniqueId, s.number, s.secondaryId, s.secondaryNumber);
        fprintf(g_pDomTeamInfoDumpFile, "%f.2\n", s.value);
        fprintf(g_pDomTeamInfoDumpFile, "%i %i %i %i\n", s.fallbackAId, s.fallbackANumber, s.fallbackBId, s.fallbackBNumber);
        fprintf(g_pDomTeamInfoDumpFile, "%i %i %i %i %i %i %i\n",
                s.role, s.state, s.flag, s.order, s.useA, s.targetNumber, s.targetId);
    }
    fflush(g_pDomTeamInfoDumpFile);
    fclose(g_pDomTeamInfoDumpFile);
}

void CIdealXData_ASS_TeamInfo::Load(char* path) {
    if (!path) return;
    g_pFileIdealAssTeamInfoIn = fopen(path, "r");
    if (!g_pFileIdealAssTeamInfoIn) return;
    char className[1024];
    fscanf(g_pFileIdealAssTeamInfoIn, "%s\n", className);
    if (strcmp(className, name)) {
        g_pEngineHost->PrintFormatted(3, "Error? incorrect classname in %s\n", path);
        fclose(g_pFileIdealAssTeamInfoIn);
        return;
    }
    fscanf(g_pFileIdealAssTeamInfoIn, "%i\n", &commander);
    for (int i = 0; i < 24; ++i) {
        int number, flag, role, state, weapon, targetNumber;
        fscanf(g_pFileIdealAssTeamInfoIn, "%i %i %i %i %i %i %i %i\n", &soldiers[i].uniqueId,
               &number, &flag, &role, &state, &weapon, &targetNumber, &soldiers[i].targetId);
        soldiers[i].flag = flag != 0;
        soldiers[i].role = role;
        soldiers[i].state = state;
        soldiers[i].weapon = weapon;
        soldiers[i].targetNumber = targetNumber;
        soldiers[i].number = (short)number;
    }
    fclose(g_pFileIdealAssTeamInfoIn);
}

CIdealXData_BotSay::CIdealXData_BotSay() {
    last = 0;
    previous = 0;
    entryCount = 0;
    for (int i = 0; i < 256; ++i)
        buckets[i].Reset();
    memset(entries, 0, sizeof(entries));
}

CIdealXData_BotSay::~CIdealXData_BotSay() {
    for (int i = 0; i < entryCount; ++i) {
        if (entries[i]) {
            delete entries[i];
            entries[i] = 0;
        }
    }
}

int CIdealXData_BotSay::GetClassSize() {
    int size = sizeof(*this);
    for (int i = 0; i < entryCount; ++i)
        if (entries[i]) size += sizeof(BotSayEntry);
    return size;
}

int CIdealXData_BotSay::Dispatch(int command) {
    switch (command) {
    case 1: LoadTable(); break;
    case 2: SelectMessage(); break;
    default: active = false; return -1;
    }
    active = true;
    return 0;
}

extern "C" int ReadEscapedLineFromFile(char* buffer, _iobuf* file) {
    if (!buffer || !file) return -1;
    int i = 0, c;
    while ((c = fgetc(file)) != -1) {
        if (c == '\n' || !c) {
            buffer[i] = 0;
            return 0;
        }
        if (c == '\\') {
            c = fgetc(file);
            if (c == 'n') c = '\n';
        }
        buffer[i++] = (char)c;
    }
    buffer[i] = 0;
    return 1;
}

extern "C" char* ParseQuotedTokenFromString(char* input, char* output) {
    if (!input || !output) return 0;
    bool quoted = false;
    int i = 0;
    while (input[i] == ' ' || input[i] == '\t' || input[i] == '\n') ++i;
    if (!input[i]) {
        *output = 0;
        return 0;
    }
    int n = 0;
    for (;;) {
        if (input[i] == '"') {
            quoted = !quoted;
            ++i;
        }
        if (input[i] == '"') continue;
        if (!quoted && (input[i] == ' ' || input[i] == '\t' || input[i] == '\n' || !input[i])) break;
        output[n++] = input[i++];
    }
    output[n] = 0;
    return input[i] ? input + i : 0;
}

static inline bool IsBotSayComment(char* key) {
    return key && (key[0] == ';' || (key[0] == '/' && key[1] == '/'));
}

void CIdealXData_BotSay::LoadTable() {
    if (!pointers[0]) return;
    char path[256];
    g_pRealShineApp->BuildPath((char*)pointers[0], g_szScripts_resource_path, path);
    strcat(path, ".ini");
    _iobuf* file = fopen(path, "r");
    if (!file) {
        g_pRealShineApp->BuildPath((char*)pointers[1], g_szScripts_resource_path, path);
        strcat(path, ".ini");
        // The second open shadows the outer stream in the original.
        _iobuf* file = fopen(path, "r");
        if (!file) return;
    }
    int done;
    do {
        char line[2048], key[1024], value[1024], comment[1024];
        line[0] = 0;
        done = ReadEscapedLineFromFile(line, file);
        key[0] = 0;
        value[0] = 0;
        comment[0] = 0;
        char* next = ParseQuotedTokenFromString(line, key);
        if (next) next = ParseQuotedTokenFromString(next, value);
        if (next) ParseQuotedTokenFromString(next, comment);
        if (IsBotSayComment(key)) continue;
        AddEntry(key, value, comment);
    } while (!done);
    if (file) fclose(file);
}

static inline unsigned char BotSayHash(char* key) {
    if (!key) return 0;
    unsigned char hash = 0;
    char ch;
    while ((ch = *key++) != 0) hash += ch;
    return hash;
}

BotSayEntry* CIdealXData_BotSay::AddEntry(char* key, char* value, char* comment) {
    if (!key || !value || entryCount >= 4096 || !owner || !owner->world) return 0;
    BotSayEntry* entry = new BotSayEntry;
    if (!entry) return 0;
    entries[entryCount] = entry;
    ++entryCount;
    entry->hash = BotSayHash(key);
    entry->key = owner->world->InternIdealStringWithEscapes(key);
    entry->value = owner->world->InternIdealStringWithEscapes(value);
    entry->comment = 0;
    if (comment && *comment) entry->comment = owner->world->InternIdealStringWithEscapes(comment);
    entry->flags = 0x80;
    entry->time = 0;
    entry->length = (unsigned char)strlen(value);
    entry->InsertAfter(&buckets[entry->hash]);
    return entry;
}

void CIdealXData_BotSay::SelectMessage() {
    BotSayEntry* choices[64];
    float weights[64];
    if (!pointers[0]) return;
    char* key = (char*)pointers[0];
    pointers[1] = 0;
    pointers[2] = 0;
    ShineIntrusiveLink* head = &buckets[BotSayHash(key)];
    int count = 0;
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        BotSayEntry* entry = (BotSayEntry*)p;
        if (entry->key && !strcmp(key, entry->key)) {
            choices[count++] = entry;
            if (count >= 64) break;
        }
    }
    if (!count) {
        pointers[1] = 0;
        return;
    }
    int i;
    for (i = 0; i < count; ++i) {
        weights[i] = 100;
        if (choices[i]->length < 100)
            weights[i] = (float)(100.0 - choices[i]->length * 0.5);
        else
            weights[i] = 50;
        if (choices[i]->value == last) weights[i] *= 0.1;
        if (choices[i]->value == previous) weights[i] *= 0.3;
    }
    float total = 0;
    for (i = 0; i < count; ++i) {
        total += weights[i];
        weights[i] = total;
    }
    float pick = total * ((rand() & 32767) * (1.0f / 32767));
    for (i = 0; i < count; ++i) {
        if (weights[i] >= pick) {
            pointers[1] = choices[i]->value;
            pointers[2] = choices[i]->comment;
            previous = last;
            last = choices[i]->value;
            return;
        }
    }
    pointers[1] = choices[0]->value;
    pointers[2] = choices[0]->comment;
}

void CIdealXData_BotSay::Load(char* path) {
    if (!path) return;
    g_pFileIdealBotSayIn = fopen(path, "r");
    if (!g_pFileIdealBotSayIn) return;
    char className[1024], key[1024], value[1024], comment[1024];
    fscanf(g_pFileIdealBotSayIn, "%s\n", className);
    if (strcmp(className, name)) {
        g_pEngineHost->PrintFormatted(3, "Error? incorrect classname in %s\n", path);
        fclose(g_pFileIdealBotSayIn);
        return;
    }
    fscanf(g_pFileIdealBotSayIn, "%i\n", &entryCount);
    int count = entryCount;
    entryCount = 0;
    for (int i = 0; i < count; ++i) {
        float time;
        fscanf(g_pFileIdealBotSayIn, "%f\n", &time);
        fscanf(g_pFileIdealBotSayIn, "%s\n", key);
        fscanf(g_pFileIdealBotSayIn, "%s\n", value);
        fscanf(g_pFileIdealBotSayIn, "%s\n", comment);
        if (!strcmp(comment, "NULL")) comment[0] = 0;
        BotSayEntry* entry = AddEntry(key, value, comment);
        if (entry) entry->time = time;
        if (g_pFileIdealBotSayIn->_flag & 0x10) break;
    }
    fclose(g_pFileIdealBotSayIn);
}

void CIdealXData_BotSay::Save(char* path) {
    if (!path) return;
    g_pFileIdealBotSay = fopen(path, "w");
    if (!g_pFileIdealBotSay) return;
    fprintf(g_pFileIdealBotSay, "%s\n", name);
    fprintf(g_pFileIdealBotSay, "%i\n", entryCount);
    for (int i = 0; i < entryCount; ++i) {
        fprintf(g_pFileIdealBotSay, "%.2f\n", entries[i]->time);
        fprintf(g_pFileIdealBotSay, "%s\n", entries[i]->key);
        fprintf(g_pFileIdealBotSay, "%s\n", entries[i]->value);
        if (entries[i]->comment)
            fprintf(g_pFileIdealBotSay, "%s\n", entries[i]->comment);
        else
            fprintf(g_pFileIdealBotSay, "NULL\n");
    }
    fflush(g_pFileIdealBotSay);
    fclose(g_pFileIdealBotSay);
}

CIdealXData_EnemyPredict::CIdealXData_EnemyPredict() {
    memset(times, 0, sizeof(times));
    memset(points, 0, sizeof(points));
    pointCount = 0;
    startTime = 0;
    startPoint[0] = startPoint[1] = startPoint[2] = 0;
}

CIdealXData_EnemyPredict::~CIdealXData_EnemyPredict() {}

int CIdealXData_EnemyPredict::GetClassSize() { return sizeof(*this); }

int CIdealXData_EnemyPredict::Dispatch(int command) {
    SHINE_GUARD("CIdealXData_EnemyPredict::mfCallProcedure") {
        switch (command) {
        case 0:
            active = true;
            EvaluatePoint();
            break;
        default:
            active = false;
            return -1;
        }
        return 0;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s", functionName);
        g_pEngineHost->ReportContext("%i", command);
        throw;
    }
}

#define COPY_POINT(dst, src) \
    dst[0] = src[0]; dst[1] = src[1]; dst[2] = src[2]

void CIdealXData_EnemyPredict::EvaluatePoint() {
    // The original reads the previous time before assigning it when
    // the requested time falls in the first interval.
    float time = values[0], fromTime, t = 0;
    float from[3], to[3], delta[3];
    int index = 0;
    COPY_POINT(from, startPoint);
    if (time <= startTime) {
        args[0] = 0;
        COPY_POINT(vectors[0], from);
        return;
    }
    for (int i = 0; i < pointCount; ++i) {
        index = i;
        if (time <= times[i]) {
            COPY_POINT(to, points[i]);
            t = (time - fromTime) / (times[i] - fromTime);
            break;
        }
        COPY_POINT(from, points[i]);
        fromTime = times[i];
    }
    if (t == 0) {
        COPY_POINT(vectors[0], from);
    } else {
        float* output = vectors[0];
        delta[0] = to[0] - from[0];
        delta[1] = to[1] - from[1];
        delta[2] = to[2] - from[2];
        output[0] = from[0] + delta[0] * t;
        output[1] = from[1] + delta[1] * t;
        output[2] = from[2] + delta[2] * t;
    }
    args[0] = index;
}
#undef COPY_POINT

void CIdealXData_EnemyPredict::Slot08(int stream) {
    _iobuf* file = (_iobuf*)stream;
    fprintf(file, "  --- CIdealXData_EnemyPredict ---\n");
    fprintf(file, "StartTime = %f; StartPoi: (%6.1f, %6.1f, %6.1f)\n",
            startTime, startPoint[0], startPoint[1], startPoint[2]);
    fprintf(file, "NOfPredictPoints = %i\n", pointCount);
    for (int i = 0; i < pointCount; ++i)
        fprintf(file, "%2i) PredictTime = %5.1f; PredictPoi: (%6.1f, %6.1f, %6.1f)\n",
                i, times[i], points[i][0], points[i][1], points[i][2]);
}

void CIdealXData_EnemyPredict::Save(char* path) {
    if (!path) return;
    g_pFileIdealEnemyPredict = fopen(path, "w");
    if (!g_pFileIdealEnemyPredict) return;
    fprintf(g_pFileIdealEnemyPredict, "%s\n", name);
    fprintf(g_pFileIdealEnemyPredict, "%f\n", startTime);
    fprintf(g_pFileIdealEnemyPredict, "%f %f %f\n", startPoint[0], startPoint[1], startPoint[2]);
    fprintf(g_pFileIdealEnemyPredict, "%i\n", pointCount);
    for (int i = 0; i < 32; ++i)
        fprintf(g_pFileIdealEnemyPredict, "%f   %f %f %f\n", times[i], points[i][0], points[i][1], points[i][2]);
    fflush(g_pFileIdealEnemyPredict);
    fclose(g_pFileIdealEnemyPredict);
}

void CIdealXData_EnemyPredict::Load(char* path) {
    if (!path) return;
    g_pFileIdealEnemyPredictIn = fopen(path, "r");
    if (!g_pFileIdealEnemyPredictIn) return;
    char className[1024];
    fscanf(g_pFileIdealEnemyPredictIn, "%s\n", className);
    if (strcmp(className, name)) {
        g_pEngineHost->PrintFormatted(3, "Error? incorrect classname in %s\n", path);
        fclose(g_pFileIdealEnemyPredictIn);
        return;
    }
    fscanf(g_pFileIdealEnemyPredictIn, "%f\n", &startTime);
    fscanf(g_pFileIdealEnemyPredictIn, "%f %f %f\n", &startPoint[0], &startPoint[1], &startPoint[2]);
    fscanf(g_pFileIdealEnemyPredictIn, "%i\n", &pointCount);
    for (int i = 0; i < 32; ++i)
        fscanf(g_pFileIdealEnemyPredictIn, "%f   %f %f %f\n", &times[i], &points[i][0], &points[i][1], &points[i][2]);
    fclose(g_pFileIdealEnemyPredictIn);
}
