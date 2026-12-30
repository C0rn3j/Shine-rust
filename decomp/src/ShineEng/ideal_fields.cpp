#include "ideal_object.h"
#include "factories/entity.h"
#include "startup.h"
#include "class_metadata.h"
#include "path_host.h"

extern "C" {
void* __cdecl memset(void*, int, unsigned);
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
}
#pragma intrinsic(memset, strcpy)

extern CServer g_server;
extern CWaypointNode* g_idealWaypoints[];
extern int g_idealWaypointCount;
char* GetIdealObjectTypeName(int);
extern "C" void* __cdecl AllocateAviObject(unsigned);

struct IdealSerializedFields {
    char className[64];
    int deleted, isTemplate, type, entityIndex, useCount, index;
    int calls, priority, subtype, objectType, interval;
    short skill, thinkName, initName;
    int blocks;
    char* extendedName;
    float indexed[256];
    short flags[256], indices[256];
    float values[256];
    char* names[256];
    unsigned data[31 * 4];
};
typedef char CheckSerializedFields[sizeof(IdealSerializedFields) == 0x126c ? 1 : -1];
IdealSerializedFields g_idealSave;
ShineTypedFieldDescriptor g_idealMapFields[] = {
    {"classname", 0, 41}, {"name", 0x28, 3}, {"skill", 0x44, 32},
    {"priority", 0x1a, 19}, {"subtype", 0x18, 19}, {"type", 0x19, 19},
    {"think_procedure", 0x46, 32}, {"thinktime", 0x1b, 20},
    {"init_procedure", 0x60, 32}, {"cachesize", 0x0e, 20},
    {"spawnflags", 0x0f, 20}, {"datasize", 0x62, 20}, {0, 0, 41}
};

// Base 3 selects the shared save buffer. Each field describes one line
// of the text format: 20 numbers or 10 names, with a shorter final line.
#define SAVE_GROUP(label, base, stride, type, i, count) \
    {#label #i, base + i * stride, type, 3, count}
#define SAVE_NUMBERS(label, base, stride, type) \
    SAVE_GROUP(label, base, stride, type, 0, 20), \
    SAVE_GROUP(label, base, stride, type, 20, 20), \
    SAVE_GROUP(label, base, stride, type, 40, 20), \
    SAVE_GROUP(label, base, stride, type, 60, 20), \
    SAVE_GROUP(label, base, stride, type, 80, 20), \
    SAVE_GROUP(label, base, stride, type, 100, 20), \
    SAVE_GROUP(label, base, stride, type, 120, 20), \
    SAVE_GROUP(label, base, stride, type, 140, 20), \
    SAVE_GROUP(label, base, stride, type, 160, 20), \
    SAVE_GROUP(label, base, stride, type, 180, 20), \
    SAVE_GROUP(label, base, stride, type, 200, 20), \
    SAVE_GROUP(label, base, stride, type, 220, 20), \
    SAVE_GROUP(label, base, stride, type, 240, 16)
#define SAVE_NAMES(i) SAVE_GROUP(VarsNames, 0xc7c, 4, 14, i, 10)
ShineTypedFieldDescriptor g_idealSaveFields[] = {
    {"classname", 0, 40, 3}, {"NOfVars", 0x0c, 20}, {"hash", 0x0d, 20},
    {"CacheSize", 0x0e, 20}, {"SpawnFlags", 0x0f, 20},
    SAVE_NUMBERS(VarsTable, 0x7c, 4, 13),
    SAVE_NUMBERS(VarsFlags, 0x47c, 2, 17),
    SAVE_NUMBERS(VarsInds, 0x67c, 2, 17),
    SAVE_NUMBERS(VarsValues, 0x87c, 4, 13),
    SAVE_NAMES(0), SAVE_NAMES(10), SAVE_NAMES(20), SAVE_NAMES(30), SAVE_NAMES(40),
    SAVE_NAMES(50), SAVE_NAMES(60), SAVE_NAMES(70), SAVE_NAMES(80), SAVE_NAMES(90),
    SAVE_NAMES(100), SAVE_NAMES(110), SAVE_NAMES(120), SAVE_NAMES(130), SAVE_NAMES(140),
    SAVE_NAMES(150), SAVE_NAMES(160), SAVE_NAMES(170), SAVE_NAMES(180), SAVE_NAMES(190),
    SAVE_NAMES(200), SAVE_NAMES(210), SAVE_NAMES(220), SAVE_NAMES(230), SAVE_NAMES(240),
    SAVE_GROUP(VarsNames, 0xc7c, 4, 14, 250, 6),
    {"parent", 0x18, 35}, {"myTemplate", 0x1c, 35}, {"name", 0x28, 3},
    {"AttachedSObject_global_id", 0x2c, 0}, {"AttachedSObject", 0x30, 34},
    {"obj_free", 0x40, 0, 3}, {"b_is_Temlate", 0x44, 0, 3}, {"ClassTag", 0x48, 0, 3},
    {"AttachedSObject_Num", 0x4c, 0, 3}, {"IOUsingCounter", 0x50, 0, 3},
    {"Num", 0x54, 0, 3}, {"IOCallCounter", 0x58, 0, 3}, {"priority", 0x5c, 0, 3},
    {"ObjectSubType", 0x60, 0, 3}, {"ObjectType", 0x64, 0, 3}, {"ThinkTime", 0x68, 0, 3},
    {"global_id", 0x3c, 0}, {"_skill_string", 0x6c, 32, 3},
    {"_think_procedure_name", 0x6e, 32, 3}, {"_init_procedure_name", 0x70, 32, 3},
    {"DataSize", 0x74, 0, 3}, {"ExDataName", 0x78, 3, 3},
    {"think_procedure", 0x54, 35}, {"nextthink", 0x60, 2}, {"init_procedure", 0x64, 35},
    {0, 0, 41}
};
#undef SAVE_NAMES
#undef SAVE_NUMBERS
#undef SAVE_GROUP

CEntity* CServer::ServerFindLiveObjectById(int id) {
    for (int i = 0; i < edictCount; ++i) {
        CEntity* entity = objectTable[i];
        if (entity && !entity->removedOrInvalid && entity->uniqueId == id)
            return objectTable[i];
    }
    return 0;
}

CIdealObject* CIdealWorld::FindIdealObjectByUniqueId(int id) {
    for (int i = 0; i < objectCount; ++i) {
        CIdealObject* obj = objects[i];
        if (obj && !obj->deleted && obj->id == id)
            return objects[i];
    }
    for (i = 0; i < secondaryCount; ++i) {
        CIdealObject* obj = secondary[i];
        if (obj && !obj->deleted && obj->id == id)
            return secondary[i];
    }
    return 0;
}

int IdealCountLeadingScriptWhitespace(char* text) {
    if (!text)
        return 0;
    int i = 0;
    while (text[i] == '\n' || text[i] == '\t' || text[i] == ' ')
        ++i;
    return i;
}

int IdealSkipScriptTokenAndWhitespace(char* text) {
    if (!text)
        return 0;
    int i = 0;
    while (text[i] != '\n' && text[i] != '\t' && text[i] != ' ' && text[i])
        ++i;
    while (text[i] == '\n' || text[i] == '\t' || text[i] == ' ')
        ++i;
    return i;
}

int CIdealObject::ParseKeyValue(char* key, char* value) {
    return FindCaseInsensitiveEntry(key, value, g_idealMapFields, 0);
}

void CIdealObject::ApplyNamedFloats(void* input) {
    CSObjectParser* parser = (CSObjectParser*)input;
    if (!parser)
        return;
    for (int i = 0; i < parser->count; ++i) {
        char* key = parser->pairs[i].key;
        char* value = parser->pairs[i].value;
        if (ParseKeyValue(key, value) == -1 && *key == '&')
            SetNamedFloatFromText(key, value);
    }
    // The map field table uses the parent, chain and time slots as staging
    // space for the script parameters before the object joins the world.
    unsigned char newSubtype = ((unsigned char*)&parent)[0];
    unsigned char newType = ((unsigned char*)&parent)[1];
    unsigned char newPriority = ((unsigned char*)&parent)[2];
    unsigned char interval = ((unsigned char*)&parent)[3];
    short skillIndex = ((unsigned short*)&chain)[0];
    short thinkIndex = ((unsigned short*)&chain)[1];
    short initIndex = *(unsigned short*)&nextThink;
    unsigned char blocks = ((unsigned char*)&nextThink)[2];
    subtype = newSubtype;
    objectType = newType;
    priority = newPriority;
    thinkInterval = interval;
    parent = 0;
    skill = skillIndex;
    thinkName = thinkIndex;
    initName = initIndex;
    blockCount = blocks;
    nextThink = 0;
    chain = 0;
}

void* CIdealObject::GetFieldBase(ShineTypedFieldDescriptor* field, void* scratch) {
    if (!field)
        return 0;
    if (!field->base)
        return this;
    return field->base == 3 ? scratch : 0;
}

void CIdealObject::WriteIfPresent(void* file) {
    if (file)
        WriteFields(file);
}

void CIdealObject::Slot18(int directory) {
    bucketLink.InsertAfter(isTemplate ? &world->templates[type] : &world->buckets[type]);
    if (nextThink > 0)
        world->InsertIdealObjectThinkNodeSorted(this);
    if (extended) {
        char path[1024], filename[32];
        sprintf(filename, "%i.xfile", index);
        g_pRealShineApp->BuildPath(filename, (char*)directory, path);
        extended->Load(path);
        extended->ResolveReferences();
    }
}

unsigned char CIdealObject::Slot20(int directory) {
    if (extended) {
        char path[1024], filename[32];
        sprintf(filename, "%i.xfile", index);
        g_pRealShineApp->BuildPath(filename, (char*)directory, path);
        extended->Save(path);
    }
    return 1;
}

void CIdealObject::ApplyFields(void* source) {
    CSObjectParser* parser = (CSObjectParser*)source;
    if (parser) {
        Slot24();
        for (int i = 0; i < parser->count; ++i)
            ReadFields(parser->pairs[i].key, parser->pairs[i].value);
        Slot28();
    }
}

int CIdealObject::ReadFields(char* key, char* value) {
    return FindCaseInsensitiveEntry(key, value, g_idealSaveFields, &g_idealSave) != 0;
}

void CIdealObject::Slot24() {
    memset(&g_idealSave, 0, sizeof(g_idealSave));
}

int CIdealObject::Slot2c() {
    return (int)&g_idealSave;
}

int CIdealObject::Slot30() {
    memset(&g_idealSave, 0, sizeof(g_idealSave));
    strcpy(g_idealSave.className, GetIdealObjectTypeName(type));
    g_idealSave.deleted = deleted;
    g_idealSave.isTemplate = isTemplate;
    g_idealSave.type = type;
    g_idealSave.entityIndex = entityIndex;
    g_idealSave.useCount = useCount;
    g_idealSave.index = index;
    g_idealSave.calls = calls;
    g_idealSave.priority = priority;
    g_idealSave.subtype = subtype;
    g_idealSave.objectType = objectType;
    g_idealSave.interval = thinkInterval;
    g_idealSave.skill = skill;
    g_idealSave.thinkName = thinkName;
    g_idealSave.initName = initName;
    g_idealSave.blocks = blockCount;
    if (extended)
        g_idealSave.extendedName = extended->name;
    if (indexed)
        for (int i = 0; i < floatCount; ++i)
            g_idealSave.indexed[i] = indexed[i];
    int n = 0;
    for (IdealNamedFloatEntry* entry = named; entry; entry = entry->next, ++n) {
        g_idealSave.flags[n] = entry->flags;
        g_idealSave.indices[n] = entry->index;
        g_idealSave.names[n] = entry->name;
        g_idealSave.values[n] = entry->value;
    }
    if (storage)
        for (unsigned j = 0; j < blockCount * 4U; ++j)
            g_idealSave.data[j] = GetStorageDword(j);
    return (int)&g_idealSave;
}

void CIdealObject::WriteFields(void* file) {
    WriteFieldTable((_iobuf*)file, g_idealSaveFields, (void*)CIdealObject::Slot30());
}

int CIdealObject::Slot28() {
    deleted = g_idealSave.deleted;
    isTemplate = g_idealSave.isTemplate;
    type = g_idealSave.type;
    entityIndex = g_idealSave.entityIndex;
    useCount = g_idealSave.useCount;
    index = g_idealSave.index;
    calls = g_idealSave.calls;
    priority = g_idealSave.priority;
    subtype = g_idealSave.subtype;
    objectType = g_idealSave.objectType;
    thinkInterval = g_idealSave.interval;
    skill = g_idealSave.skill;
    thinkName = g_idealSave.thinkName;
    initName = g_idealSave.initName;
    blockCount = g_idealSave.blocks;
    if (g_idealSave.extendedName)
        extended = (CIdealExtendedData*)CIdealExtendedDataMetadata::registry.Create(
            g_idealSave.extendedName, (int*)0, (int*)0);
    if (extended)
        extended->owner = this;
    if (floatCount) {
        indexed = (float*)AllocateAviObject(floatCount * sizeof(float));
        // The original loop advances through the saved values without
        // storing them to the new allocation.
        for (int i = 0; i < floatCount; ++i)
            g_idealSave.indexed[i] = g_idealSave.indexed[i];
    }
    int last = -1;
    for (int n = 0; n < 256; ++n)
        if (g_idealSave.flags[n] || g_idealSave.indices[n] ||
            g_idealSave.names[n] || g_idealSave.values[n] != 0)
            last = n;
    for (n = 0; n <= last; ++n) {
        IdealNamedFloatEntry* entry = new IdealNamedFloatEntry;
        entry->name = g_idealSave.names[n];
        entry->value = g_idealSave.values[n];
        entry->flags = g_idealSave.flags[n];
        entry->index = g_idealSave.indices[n];
        entry->next = named;
        named = entry;
    }
    if (blockCount) {
        for (unsigned j = 0; j < blockCount * 4U; ++j) {
            if (g_idealSave.data[j]) {
                if (blockCount > 0) {
                    if (!storage)
                        storage = (IdealStorageBlock*)AllocateAviObject(blockCount * sizeof(*storage));
                    memset(storage, 0, blockCount * sizeof(*storage));
                }
                for (j = 0; j < blockCount * 4U; ++j)
                    SetStorageDword(j, g_idealSave.data[j]);
                break;
            }
        }
    }
    return (int)&g_idealSave;
}

void CIdealObject::ResolveSerializedFields() {
    ResolveReferences(g_idealSaveFields);
}

int CIdealObject::ResolveReferences(ShineTypedFieldDescriptor* table) {
    for (ShineTypedFieldDescriptor* p = table; p->name; ++p) {
        switch (p->type) {
        case 34: {
            int value = *(int*)((char*)this + p->offset);
            CEntity* ref = g_server.ServerFindLiveObjectById(value);
            *(CEntity**)((char*)this + p->offset) = ref;
            break;
        }
        case 35:
            if (world) {
                int value = *(int*)((char*)this + p->offset);
                CIdealObject* ref = world->FindIdealObjectByUniqueId(value);
                *(CIdealObject**)((char*)this + p->offset) = ref;
            }
            break;
        case 36:
            if (world)
                for (int i = 0; i < p->count; ++i)
                    *(CIdealObject**)((char*)this + (p->offset + i * 4)) =
                        world->FindIdealObjectByUniqueId(*(int*)((char*)this + (p->offset + i * 4)));
            break;
        case 37: {
            int value = *(int*)((char*)this + p->offset);
            CWaypointNode** node = (CWaypointNode**)((char*)this + p->offset);
            if (value >= 0 && value < g_idealWaypointCount)
                *node = g_idealWaypoints[value];
            break;
        }
        }
    }
    return 0;
}
