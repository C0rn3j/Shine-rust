#include "ideal_classes.h"
#include "guard.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "path_host.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl toupper(int);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl _strdate(char*);
__declspec(dllimport) char* __cdecl _strtime(char*);
__declspec(dllimport) int __cdecl _mkdir(const char*);
char* __cdecl strcat(char*, const char*);
char* __cdecl strcpy(char*, const char*);
int __cdecl strcmp(const char*, const char*);
unsigned __cdecl strlen(const char*);
void* __cdecl memset(void*, int, unsigned);
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void __cdecl WriteIdealDebugLogFileFormatted(CIdealWorld*, const char*, ...);
void __cdecl WriteIdealDebugLogFormatted(CIdealWorld*, const char*, ...);
void __cdecl WriteFormattedAIDebugLog(CIdealWorld*, const char*, ...);
int __cdecl GetEntityActiveWeaponIndex(CEntity*);
double __cdecl sqrt(double);
extern NetworkCvar g_cvar_ai_trace_stats, g_cvar_ai_write_bot_log, g_cvar_ai_write_bot_errors;
extern NetworkCvar g_cvar_ai_ophistory, g_cvar_sv_gravity, g_cvar_w_missile_damage;
extern NetworkCvar g_cvar_tct_self_radius_damage_factor, g_cvar_tct_buhhh_kick_factor, g_cvar_pl_maxspeed;
}

struct IdealRuleSettings {
    char field00[0x50];
    int tactical;
};
struct IdealServerRules {
    char field00[0x48];
    IdealRuleSettings* settings;
};
extern IdealServerRules* g_pServer_game_rules;

bool CIdealWorld::CheckBotCanRocketJump() {
    if (!(owner->playerState->stats[7] & 0x20))
        return false;
    if (owner->playerState->ammo[1] <= 0)
        return false;
    if (GetEntityActiveWeaponIndex(owner) != 5)
        return false;
    if (!(owner->flags & 0x200))
        return false;
    if (owner->flags & 0x100400)
        return false;
    if (owner->health < 40)
        return false;
    if (g_pServer_game_rules->settings->tactical)
        return false;
    if (GetIndexedClampedDigitFromAIString(4) < 5)
        return false;
    if (g_cvar_tct_self_radius_damage_factor.numericValue > 0.7)
        return false;
    float health = owner->health;
    if (owner->playerState->stats[4])
        health *= 3.333;
    float damage = g_cvar_w_missile_damage.numericValue * g_cvar_tct_self_radius_damage_factor.numericValue;
    if (damage > health - 15)
        return false;
    return true;
}

float CIdealWorld::CalculateBotRocketJumpScore(float* start, float* end) {
    float delta[3];
    delta[0] = end[0] - start[0];
    delta[1] = end[1] - start[1];
    delta[2] = end[2] - start[2];
    float distance = sqrt(delta[0] * delta[0] + delta[1] * delta[1]);
    float speed = owner->GetEntityJumpSpeed();
    float damage = g_cvar_w_missile_damage.numericValue;
    damage *= g_cvar_tct_buhhh_kick_factor.numericValue * g_cvar_tct_self_radius_damage_factor.numericValue;
    float mass = owner->mass;
    if (mass < 50)
        mass = 50;
    double kick = 1600.0 / mass;
    float maxSpeed = g_cvar_pl_maxspeed.numericValue;
    float time = distance / maxSpeed;
    damage *= kick;
    return (speed + damage) * time -
        g_cvar_sv_gravity.numericValue * time * time * 0.5 - delta[2];
}

struct BuiltInAIProcedureEntry {
    char* name;
    void* callback;
    short hash;
};
extern BuiltInAIProcedureEntry g_aBuiltInAIProcedureTable[];
extern BuiltInAIProcedureEntry* g_idealProcedureCache[256];

static inline unsigned char NameHash(char* name) {
    if (!name)
        return 0;
    unsigned char hash = 0;
    char c;
    while ((c = *name++) != 0)
        hash += c & ~0x20;
    return hash;
}

static inline CIdealObject* NextObject(ShineIntrusiveLink*& link) {
    CIdealObject* object = (CIdealObject*)((char*)link - 0x20);
    link = link->next;
    return object;
}

CIdealObject* CIdealWorld::FindIdealObjectByName(char* name, CEntity* key, int type) {
    unsigned char hash = NameHash(name);
    return FindIdealObjectInHashBucket(name, (int)key, type, hash);
}

CIdealObject* CIdealWorld::FindIdealObjectInPoolByName(int type, char* name, int key, CIdealObject* hint) {
    int start = 0;
    if (hint) start = hint->index;
    unsigned char hash = 0;
    if (name) hash = NameHash(name);
    if (type > 0 && type < 11) {
        ShineIntrusiveLink* head = &buckets[type];
        ShineIntrusiveLink* link = head->next;
        if (hint) link = hint->bucketLink.next;
        if (key) {
            if (name) {
                while (link != head) {
                    CIdealObject* obj = NextObject(link);
                    if (key == obj->key && hash == obj->mode && !_stricmp(obj->name, name) &&
                        !obj->deleted) return obj;
                }
            } else {
                while (link != head) {
                    CIdealObject* obj = NextObject(link);
                    if (key == obj->key && !obj->deleted) return obj;
                }
            }
        } else if (name) {
            while (link != head) {
                CIdealObject* obj = NextObject(link);
                if (hash == obj->mode && !_stricmp(obj->name, name) && !obj->deleted) return obj;
            }
        } else {
            while (link != head) {
                CIdealObject* obj = NextObject(link);
                if (!obj->deleted) return obj;
            }
        }
    } else {
        for (int i = start + 1; i < objectCount; ++i)
            if (objects[i] && !objects[i]->deleted && objects[i]->type == type &&
                (!key || key == objects[i]->key) &&
                (!name || (hash == objects[i]->mode && !_stricmp(objects[i]->name, name))))
                return objects[i];
    }
    return 0;
}

int g_idealTemplateLookupLine;

CIdealObject* CIdealWorld::FindIdealObjectTemplateByName(int type, char* name) {
    if (!name)
        return 0;
    g_idealTemplateLookupLine = 9874;
    unsigned char hash = NameHash(name);
    int slot = templateHashSlots[hash];
    if (slot < 512 && slot >= 0) {
        g_idealTemplateLookupLine = 9878;
        CIdealObject* object = secondary[slot];
        if (object) {
            g_idealTemplateLookupLine = 9881;
            if (hash == object->mode) {
                g_idealTemplateLookupLine = 9883;
                if (type == object->type && !_stricmp(object->name, name))
                    return object;
            } else
                templateHashSlots[hash] = 511;
        } else
            templateHashSlots[hash] = 511;
    } else
        templateHashSlots[hash] = 511;
    if (type > 0 && type < 11) {
        ShineIntrusiveLink* head = &templates[type];
        g_idealTemplateLookupLine = 9899;
        ShineIntrusiveLink* link = head->next;
        while (link != head) {
            CIdealObject* object = NextObject(link);
            if (!object->deleted && hash == object->mode && !_stricmp(object->name, name)) {
                templateHashSlots[hash] = object->index;
                return object;
            }
        }
    } else {
        for (int i = 0; i < secondaryCount; ++i) {
            if (secondary[i] && !secondary[i]->deleted && secondary[i]->type == type &&
                hash == secondary[i]->mode && !_stricmp(secondary[i]->name, name)) {
                templateHashSlots[hash] = i;
                return secondary[i];
            }
        }
    }
    return 0;
}

CIdealObject* CIdealWorld::FindIdealOperationByNameAndType(char* name, int key, unsigned char type) {
    unsigned char hash = NameHash(name);
    ShineIntrusiveLink* head = &buckets[type];
    ShineIntrusiveLink* link = head->next;
    if (key) {
        if (name) {
            while (link != head) {
                CIdealObject* object = NextObject(link);
                if (key == object->key && hash == object->mode && !_stricmp(object->name, name) &&
                    !object->deleted)
                    return object;
            }
        } else {
            while (link != head) {
                CIdealObject* object = NextObject(link);
                if (key == object->key && !object->deleted)
                    return object;
            }
        }
    } else if (name) {
        while (link != head) {
            CIdealObject* object = NextObject(link);
            if (hash == object->mode && !_stricmp(object->name, name) && !object->deleted)
                return object;
        }
    } else {
        while (link != head) {
            CIdealObject* object = NextObject(link);
            if (!object->deleted)
                return object;
        }
    }
    return 0;
}

// The registered value and built-in table entries are procedure addresses.
CIdealObject* CIdealWorld::ResolveIdealObjectClassOrTemplate(char* name) {
    ShineAiCallbackRegistration* registered = CIdeal_AI_WorldMetadata::registry.Find(name, -1, -1);
    if (registered)
        return (CIdealObject*)registered->callback;
    unsigned char hash = NameHash(name);
    if (g_idealProcedureCache[hash] && g_idealProcedureCache[hash]->hash == hash &&
        !_stricmp(g_idealProcedureCache[hash]->name, name))
        return (CIdealObject*)g_idealProcedureCache[hash]->callback;
    BuiltInAIProcedureEntry* entry;
    for (entry = g_aBuiltInAIProcedureTable; entry->name; ++entry) {
        if (hash == entry->hash && !_stricmp(entry->name, name)) {
            g_idealProcedureCache[hash] = entry;
            return (CIdealObject*)entry->callback;
        }
    }
    for (entry = g_aBuiltInAIProcedureTable; entry->name; ++entry) {
        entry->hash = NameHash(entry->name);
        if (hash == entry->hash && !_stricmp(entry->name, name)) {
            g_idealProcedureCache[hash] = entry;
            return (CIdealObject*)entry->callback;
        }
    }
    WriteIdealDebugLogFileFormatted(this, "AI procedure not found: %s\n", name);
    return 0;
}

static const char worldContext[] = "unguarded";

CIdealObject* CIdealWorld::FindOrCreateNamedAIProcedure(char* name, CIdealObject* parent) {
    if (!name) return 0;
    unsigned char hash = NameHash(name);
    CIdealProcedure* proc = (CIdealProcedure*)FindIdealObjectInHashBucket(name, 0, 8, hash);
    while (proc) {
        if (proc->sharing < 250 && !proc->key) break;
        proc = (CIdealProcedure*)FindIdealObjectInPoolByName(8, name, 0, proc);
    }
    if (proc) {
        ++proc->sharing;
        return proc;
    }
    proc = (CIdealProcedure*)AllocateIdealObjectIndexedSlot(8);
    if (!proc) return 0;
    proc->name = name;
    proc->mode = NameHash(name);
    InitializeIdealObjectFromTemplate(proc);
    if (++proc->calls > 30) g_pEngineHost->ErrorFormatted("CIdealObject CallCounter overflow!");
    proc->LinkToTypeBucket();
    if (proc->deleted) {
        if (proc->calls) --proc->calls;
        if (!proc->calls && proc->deleted) {
            if (g_cvar_ai_write_bot_log.integerValue)
                proc->DebugMessage("mfUnProtect used at: %s (%s line %i)\n", proc->name, worldContext, 4255);
            proc->UnlinkAndDestroy();
        }
        return 0;
    }
    if (proc->calls) --proc->calls;
    proc->resolved = 0;
    ShineAiCallbackRegistration* registered = CIdeal_AI_WorldMetadata::registry.Find(name, -1, -1);
    if (registered) {
        proc->resolved = (CIdealObject*)registered->callback;
    } else {
        BuiltInAIProcedureEntry** slot = &g_idealProcedureCache[hash];
        if (*slot && (*slot)->hash == hash && !_stricmp((*slot)->name, name)) {
            proc->name = name;
            proc->resolved = (CIdealObject*)(*slot)->callback;
        }
        if (!proc->resolved) {
            for (BuiltInAIProcedureEntry* entry = g_aBuiltInAIProcedureTable; entry->name; ++entry) {
                if (hash == entry->hash && !_stricmp(entry->name, name)) {
                    proc->resolved = (CIdealObject*)entry->callback;
                    proc->name = entry->name;
                    *slot = entry;
                    break;
                }
            }
        }
        if (!proc->resolved) {
            for (BuiltInAIProcedureEntry* entry = g_aBuiltInAIProcedureTable; entry->name; ++entry) {
                entry->hash = NameHash(entry->name);
                if (hash == entry->hash && !_stricmp(entry->name, name)) {
                    proc->resolved = (CIdealObject*)entry->callback;
                    proc->name = entry->name;
                    *slot = entry;
                    break;
                }
            }
        }
    }
    if (!proc->resolved) {
        WriteIdealDebugLogFileFormatted(this, "AI procedure not found: %s\n", name);
        proc->UnlinkAndDestroy();
        return 0;
    }
    proc->procedureType = 1;
    proc->parent = parent;
    return proc;
}

IdealEventSlot* CIdealWorld::AllocateIdealEventSlot(float expires) {
    // Slot zero is reserved. At capacity, reuse the tail only if it expires first.
    if (usedEvents >= 63 && eventList.prev != &eventList) {
        IdealEventSlot* slot = (IdealEventSlot*)eventList.prev;
        if (slot->expires > expires)
            return 0;
        eventIndices[usedEvents] = slot->index;
        slot->link.Unlink();
        slot->link.Reset();
        slot->event = 0;
        --usedEvents;
    }
    int index = eventIndices[++usedEvents];
    if (index >= eventCount)
        eventCount = index + 1;
    return &eventSlots[index];
}

void CIdealWorld::ResetIdealEventAndBucketState() {
    eventList.Reset();
    eventCount = 0;
    usedEvents = 0;
    for (int i = 0; i < 64; ++i) {
        eventIndices[i] = i;
        eventSlots[i].index = i;
        eventSlots[i].event = 0;
    }
}

struct IdealStringPage {
    short used;
    char text[510];
};

int CIdealWorld::GetIdealWorldMemorySize() {
    int total, heap, templatesSize;
    int i;
    CWorldEventHeap* events = &eventHeap;
    heap = events->GetClassSize() + 0x3078;
    total = 0;
    templatesSize = 0;
    for (i = 0; i < objectCount; ++i)
        if (objects[i] && !objects[i]->deleted)
            total += objects[i]->GetClassSize();
    for (i = 0; i < secondaryCount; ++i)
        if (secondary[i] && !secondary[i]->deleted)
            templatesSize += secondary[i]->GetClassSize();
    total = heap + total + templatesSize + sizeof(*this);
    for (i = 0; i < 64; ++i)
        if (pages[i])
            total += sizeof(IdealStringPage);
    return total;
}

struct CWaypointNode {
    void* vtable;
    int markedGeneration;
    char field08[0xe4 - 8];
    int searchGeneration;
    char fieldE8[0xff - 0xe8];
    unsigned char hops;
    int CollectWaypointsBfs(CWaypointNode**, int, int);
};
extern int g_nWaypoint_search_gen, g_nMarkedWaypointGeneration;

void CIdealWorld::RefreshBotVisibleWaypoints() {
    if (visibleOrigin != owner->currentWaypoint) {
        visibleOrigin = owner->currentWaypoint;
        if (!owner->currentWaypoint) {
            visibleCount = 0;
            return;
        }
        visibleCount = owner->currentWaypoint->CollectWaypointsBfs(visibleNodes, 256, 32);
        for (int i = 0; i < visibleCount; ++i)
            visibleHops[i] = visibleNodes[i]->hops;
    } else {
        ++g_nWaypoint_search_gen;
        for (int i = 0; i < visibleCount; ++i) {
            visibleNodes[i]->hops = visibleHops[i];
            visibleNodes[i]->searchGeneration = g_nWaypoint_search_gen;
        }
    }
}

bool CIdealWorld::AddIdealObjectUniqueEntry(CWaypointNode* node) {
    if (!node)
        return true;
    if (markedCount >= 32)
        return false;
    for (int i = 0; i < markedCount; ++i)
        if (markedNodes[i] == node)
            return true;
    markedNodes[markedCount++] = node;
    return true;
}

void CIdealWorld::StampMarkedWaypointGeneration() {
    ++g_nMarkedWaypointGeneration;
    for (int i = 0; i < markedCount; ++i)
        if (markedNodes[i])
            markedNodes[i]->markedGeneration = g_nMarkedWaypointGeneration;
}

struct CBotInputController {
    void SendBotDebugPrintToClients(char*, int);
};

void CIdealWorld::ForwardToFunc100f8020(char* message, int flags) {
    ((CBotInputController*)((char*)this + 0x588))->SendBotDebugPrintToClients(message, flags);
}

struct IdealTraceEntry {
    int fields[5];
};

void CIdealWorld::AllocateIdealWorldTraceBuffer() {
    if (g_cvar_ai_ophistory.numericValue != 0) {
        if (trace)
            EngineFreeIfNonNull(trace);
        trace = (IdealTraceEntry*)AllocateAviObject(1024 * sizeof(*trace));
        if (trace) {
            for (int i = 0; i < 1024; ++i) {
                trace[i].fields[2] = 0;
                trace[i].fields[0] = 0;
                trace[i].fields[1] = 0;
            }
            traceCount = 0;
        }
    }
}

void CIdealWorld::FreeIdealWorldTraceBuffer() {
    if (trace)
        EngineFreeIfNonNull(trace);
    trace = 0;
    traceCount = 0;
}

IdealTraceEntry* CIdealWorld::AllocateIdealScratchEntry() {
    if (!trace)
        return 0;
    if (traceCount >= 1024)
        return 0;
    IdealTraceEntry* entry = &trace[traceCount];
    entry->fields[2] = 0;
    entry->fields[0] = 0;
    entry->fields[1] = 0;
    entry->fields[4] = 0;
    entry->fields[3] = 0;
    ++traceCount;
    return entry;
}

static inline unsigned short& FreeSlot(unsigned short* indices, int slot) {
    return indices[slot];
}

void CIdealWorld::CountActiveIdealObjects() {
    // Each count is the first free position in the corresponding index array.
    int i, slot;
    freeCount = 0;
    for (i = 0; i < 512; ++i)
        if (objects[i])
            ++freeCount;
    slot = freeCount;
    for (i = 0; i < 512; ++i)
        if (!objects[i])
            FreeSlot(freeIndices, slot++) = i;
    freeTemplateCount = 0;
    for (i = 0; i < 512; ++i)
        if (secondary[i])
            ++freeTemplateCount;
    slot = freeTemplateCount;
    for (i = 0; i < 512; ++i)
        if (!secondary[i])
            FreeSlot(freeTemplates, slot++) = i;
}

extern int g_nMax_server_entities;

int CIdealWorld::SpawnIdealObjectFromKeyValues(char* text, int flags) {
    g_nMax_server_entities = 1024;
    CSObjectParser* parser = new CSObjectParser;
    while (text) {
        parser->Reset();
        text = parser->Parse(text);
        if (!parser->className[0])
            continue;
        CIdealObject* object = FindOrCreateIdealObjectByTypeName(parser->className);
        if (!object)
            continue;
        object->id = -1;
        object->ApplyFields(parser);
        if (object->id == -1) {
            delete object;
            continue;
        }
        int index = object->index;
        if (object->isTemplate) {
            if (!secondary[index])
                secondary[index] = object;
        } else {
            if (!objects[index])
                objects[index] = object;
        }
    }
    delete parser;
    int i;
    for (i = 0; i < 512; ++i)
        if (objects[i])
            objectCount = i + 1;
    for (i = 0; i < 512; ++i)
        if (secondary[i])
            secondaryCount = i + 1;
    for (i = 0; i < objectCount; ++i)
        if (objects[i])
            objects[i]->ResolveSerializedFields();
    for (i = 0; i < secondaryCount; ++i)
        if (secondary[i])
            secondary[i]->ResolveSerializedFields();
    for (i = 0; i < objectCount; ++i)
        if (objects[i])
            objects[i]->Slot18(flags);
    for (i = 0; i < secondaryCount; ++i)
        if (secondary[i])
            secondary[i]->Slot18(flags);
    CountActiveIdealObjects();
    return 0;
}

char* CIdealWorld::AllocateIdealStringPage(int bytes) {
    if (bytes < 510) {
        for (int i = 0; i < 64; ++i) {
            if (pages[i]) {
                if (509 - pages[i]->used >= bytes) {
                    char* result = pages[i]->text + pages[i]->used;
                    pages[i]->used += bytes;
                    return result;
                }
            } else {
                pages[i] = new IdealStringPage;
                pages[i]->used = bytes;
                memset(pages[i]->text, 0, sizeof(pages[i]->text));
                return pages[i]->text;
            }
        }
    }
    return 0;
}

char* CIdealWorld::FindIdealInternedString(char* text) {
    if (!text)
        return 0;
    char first = toupper(*text);
    for (int i = 0; i < stringCount; ++i)
        if (strings[i] && first == toupper(*strings[i]) && !_stricmp(strings[i], text))
            return strings[i];
    for (int page = 0; page < 64; ++page) {
        if (!pages[page])
            continue;
        // The engine also reuses matching suffixes inside an existing string.
        for (int j = 0; j < pages[page]->used - 1; ++j)
            if (pages[page]->text[j] && first == toupper(pages[page]->text[j]) &&
                !_stricmp(&pages[page]->text[j], text))
                return &pages[page]->text[j];
    }
    return 0;
}

static inline void CopyEscaped(char* dest, char* text, int bytes) {
    // Only \n is decoded. Any other escape consumes both bytes and emits a backslash.
    for (int i = 0; i < bytes; ++i) {
        if (text[i] == '\\' && i < bytes - 1) {
            ++i;
            if (text[i] == 'n')
                *dest++ = '\n';
            else
                *dest++ = '\\';
        } else
            *dest++ = text[i];
    }
}

char* CIdealWorld::InternIdealStringWithEscapes(char* text) {
    int bytes = strlen(text) + 1;
    char* result = FindIdealInternedString(text);
    if (result)
        return result;
    if (*text) {
        BuiltInAIProcedureEntry* p = g_aBuiltInAIProcedureTable;
        unsigned char hash = NameHash(text);
        for (; p->name; ++p) {
            if (!p->hash)
                p->hash = NameHash(p->name);
            if (hash == p->hash && *p->name == *text && !_stricmp(p->name, text))
                return p->name;
        }
    }
    result = AllocateIdealStringPage(bytes);
    if (!result)
        return 0;
    CopyEscaped(result, text, bytes);
    return result;
}

short CIdealWorld::RegisterIdealStringPagePointer(char* text) {
    if (stringCount >= 512)
        return 0;
    if (!text)
        return 0;
    strings[stringCount] = text;
    ++stringCount;
    return stringCount - 1;
}

int CIdealWorld::InternIdealString(char* text) {
    if (!text)
        return 0;
    char first = toupper(*text);
    for (int i = 0; i < stringCount; ++i)
        if (strings[i] && first == toupper(*strings[i]) && !_stricmp(strings[i], text))
            return i;
    for (int page = 0; page < 64; ++page) {
        if (!pages[page])
            continue;
        for (int j = 0; j < pages[page]->used - 1; ++j)
            if (pages[page]->text[j] && first == toupper(pages[page]->text[j]) &&
                !_stricmp(&pages[page]->text[j], text))
                return RegisterIdealStringPagePointer(&pages[page]->text[j]);
    }
    if (*text) {
        BuiltInAIProcedureEntry* p = g_aBuiltInAIProcedureTable;
        unsigned char hash = NameHash(text);
        for (; p->name; ++p) {
            if (!p->hash)
                p->hash = NameHash(p->name);
            if (hash == p->hash && *p->name == *text && !_stricmp(p->name, text))
                return RegisterIdealStringPagePointer(p->name);
        }
    }
    int bytes = strlen(text) + 1;
    char* result = AllocateIdealStringPage(bytes);
    if (!result)
        return 0;
    CopyEscaped(result, text, bytes);
    return RegisterIdealStringPagePointer(result);
}

void CIdealWorld::OpenBotIdealDebugLogFile() {
    char path[256];
    if (!log) {
        GetBotLogPath(path);
        strcat(path, ".log");
        log = fopen(path, "a");
        if (log)
            WriteBotIdealDebugLogHeader();
    }
}

extern char g_idealLogDirectory[];

void CIdealWorld::InitializeIdealDebugLogDirectory(int flags) {
    char path[1024], time[256], date[256];
    _strtime(time);
    _strdate(date);
    int length = strlen(time);
    if (length > 250)
        length = 250;
    int i, j = 0;
    for (i = 0; i < length; ++i)
        if (time[i] != ':')
            time[j++] = time[i];
    time[j] = 0;
    length = strlen(date);
    if (length > 250)
        length = 250;
    j = 0;
    for (i = 0; i < length; ++i)
        if (date[i] != '/')
            date[j++] = date[i];
    date[j] = 0;
    strcat(date, "_");
    strcat(date, time);
    strcat(date, ".CRUSH");
    char empty = g_szEmptyString[0];
    g_pRealShineApp->BuildPath(&empty, g_idealLogDirectory, path);
    strcat(path, "/");
    strcat(path, date);
    if (!_mkdir(path))
        DumpIdealWorldStateToLogFile(path, flags);
}

void CIdealWorld::EnsureIdealDebugLogFileOpen() {
    char path[256];
    if (!log2) {
        GetBotLogPath(path);
        strcat(path, ".err");
        log2 = fopen(path, "a");
    }
}

void CIdealWorld::EnsureIdealTraceLogFileOpen() {
    char path[256];
    if (!outputFile) {
        GetBotLogPath(path);
        strcat(path, ".out");
        outputFile = fopen(path, "a");
    }
}

void CIdealWorld::CloseIdealWorldLogFiles() {
    if (log) {
        fflush(log);
        fclose(log);
        log = 0;
    }
    if (log2) {
        fflush(log2);
        fclose(log2);
        log2 = 0;
    }
    if (outputFile) {
        fflush(outputFile);
        fclose(outputFile);
        outputFile = 0;
    }
}

struct IdealDebugRecord {
    char module[32];
    int line, count;
};
extern IdealDebugRecord g_idealDebugRecords[256];
extern int g_idealDebugCount;

void ResetIdealDebugCounter10346278() {
    g_idealDebugCount = 0;
}

void RecordStringAndValueOccurrence(char* text, int value) {
    if (!text)
        return;
    int length = strlen(text);
    char* module = length < 30 ? text : text + length - 29;
    for (int i = 0; i < g_idealDebugCount; ++i) {
        if (!strcmp(g_idealDebugRecords[i].module, module) && g_idealDebugRecords[i].line == value) {
            ++g_idealDebugRecords[i].count;
            return;
        }
    }
    if (g_idealDebugCount < 256) {
        g_idealDebugRecords[g_idealDebugCount].line = value;
        g_idealDebugRecords[g_idealDebugCount].count = 1;
        strcpy(g_idealDebugRecords[g_idealDebugCount].module, module);
        ++g_idealDebugCount;
    }
}

void CIdealWorld::FlushIdealDebugCounterLog() {
    if (!g_cvar_ai_trace_stats.integerValue || !g_cvar_ai_write_bot_log.integerValue)
        return;
    // The original log headings are Windows-1251.
    WriteIdealDebugLogFormatted(this, "        \xcd\xe0\xea\xee\xef\xeb\xe5\xed\xed\xe0\xff \xf1\xf2\xe0\xf2\xe8\xf1\xf2\xe8\xea\xe0 \xef\xee \xf2\xf0\xe0\xf1\xf1\xe8\xf0\xee\xe2\xea\xe5\n");
    int total = 0;
    int i;
    for (i = 0; i < g_idealDebugCount; ++i)
        total += g_idealDebugRecords[i].count;
    WriteFormattedAIDebugLog(this, "    :: \xc2\xf1\xe5\xe3\xee \xf2\xf0\xe0\xf1\xf1\xe8\xf0\xee\xe2\xee\xea: %i\n", total);
    WriteFormattedAIDebugLog(this, "__________\xcc\xe5\xf1\xf2\xe0 \xe2\xfb\xe7\xee\xe2\xe0 \xf2\xf0\xe0\xf1\xf1\xe8\xf0\xee\xe2\xee\xea__________\n");
    WriteFormattedAIDebugLog(this, "module                        | line|counter\n");
    for (i = 0; i < g_idealDebugCount; ++i)
        WriteFormattedAIDebugLog(this, "%30s|%5i|%5i\n", g_idealDebugRecords[i].module,
            g_idealDebugRecords[i].line, g_idealDebugRecords[i].count);
    WriteFormattedAIDebugLog(this, "_______________________\n");
}

static inline bool Logging() {
    return g_cvar_ai_write_bot_log.integerValue || g_cvar_ai_write_bot_errors.integerValue;
}

int CIdealWorld::FlushIdealWorldDebugLogs() {
    // The cleanup pass still runs when logging is disabled.
    int removed = 0;
    int i = 0;
    if (!Logging()) {
        do {
            if (objects[i] && objects[i]->deleted) {
                objects[i]->calls = 0;
                objects[i]->UnlinkAndDestroy();
                ++removed;
            }
        } while (++i < objectCount);
    } else {
        do {
            if (objects[i] && objects[i]->calls > 0) {
                if (Logging()) {
                    char description[256];
                    objects[i]->FormatDebugDescription(description);
                    WriteIdealDebugLogFormatted(this, "Object with NON ZERO CallCounter!!! %s\n", description);
                    WriteIdealDebugLogFileFormatted(this, "Object with NON ZERO CallCounter!!! %s\n", description);
                }
                objects[i]->calls = 0;
            }
            if (objects[i] && objects[i]->deleted) {
                if (Logging()) {
                    char description[256];
                    objects[i]->FormatDebugDescription(description);
                    WriteIdealDebugLogFormatted(this, "Deleting of lost object: %s\n", description);
                    WriteIdealDebugLogFileFormatted(this, "Deleting of lost object: %s\n", description);
                }
                objects[i]->UnlinkAndDestroy();
                ++removed;
            }
        } while (++i < objectCount);
    }
    return removed;
}
