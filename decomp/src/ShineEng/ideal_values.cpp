#include "ideal_object.h"
#include "factories/entity.h"

extern "C" {
extern CEntity** g_ppServer_entities;
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void* __cdecl memset(void*, int, unsigned);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) double __cdecl atof(const char*);
}
#pragma intrinsic(memset, strcat)

char* GetIdealObjectTypeName(int);

struct IdealStringPool {
    char* InternStringAndDecodeNewlines(char*);
};
extern IdealStringPool g_idealFallbackPool;

void CIdealObject::ScheduleNextThink(float time) {
    queue.Unlink();
    queue.Reset();
    nextThink = time;
    if (time > 0)
        world->InsertIdealObjectThinkNodeSorted(this);
}

IdealNamedFloatEntry* CIdealObject::AddIndexedNamedFloat(IdealFloatSpec* spec) {
    if (!spec)
        return 0;
    if (!spec->name)
        return 0;
    IdealNamedFloatEntry* entry = prototype->FindNamedFloat(spec->name);
    if (!entry) {
        entry = new IdealNamedFloatEntry;
        entry->name = spec->name;
        entry->value = spec->value;
        entry->next = prototype->named;
        prototype->named = entry;
    }
    entry->index = spec->index;
    return entry;
}

void CIdealObject::BuildIndexedFloatTable(IdealFloatSpec* specs) {
    if (!specs || !specs->name || !prototype)
        return;
    int count = 0;
    for (IdealFloatSpec* it = specs; it->name; ++it)
        if (count < it->index)
            count = it->index;
    ++count;
    if (prototype->floatCount < count) {
        if (prototype->indexed)
            EngineFreeIfNonNull(prototype->indexed);
        prototype->indexed = 0;
    }
    if (!prototype->indexed)
        prototype->indexed = (float*)AllocateAviObject(count * sizeof(float));
    prototype->floatCount = count;
    for (int i = 0; i < count; ++i)
        prototype->indexed[i] = 0;
    for (it = specs; it->name; ++it) {
        IdealNamedFloatEntry* entry = prototype->AddIndexedNamedFloat(it);
        if (entry)
            prototype->indexed[it->index] = entry->value;
    }
}

float CIdealObject::GetIndexedFloat(int i) {
    if (prototype && prototype->indexed && i >= 0 && i < prototype->floatCount)
        return prototype->indexed[i];
    return 0;
}

void CIdealObject::SetIndexedFloat(int i, float value) {
    if (prototype && prototype->indexed && i >= 0 && i < prototype->floatCount)
        prototype->indexed[i] = value;
}

int CIdealObject::SetNamedFloatFromText(char* label, char* text) {
    if (!label)
        return -1;
    if (*label != '&')
        return -2;
    char* keyName = label + 1;
    IdealNamedFloatEntry* entry = prototype->FindNamedFloat(keyName);
    if (!entry) {
        entry = new IdealNamedFloatEntry;
        char* interned = world ? world->InternIdealStringWithEscapes(keyName) : 0;
        entry->name = interned ? interned : g_idealFallbackPool.InternStringAndDecodeNewlines(keyName);
    }
    entry->value = (float)atof(text);
    // The original links even an existing entry back onto the head.
    entry->next = prototype->named;
    prototype->named = entry;
    return 0;
}

IdealNamedFloatEntry* CIdealObject::FindNamedFloat(char* label) {
    if (label)
        for (IdealNamedFloatEntry* it = prototype->named; it; it = it->next)
            if (it->name && !_stricmp(it->name, label))
                return it;
    return 0;
}

IdealNamedFloatEntry* CIdealObject::FindFloatByIndex(int i) {
    if (i >= 0 && i < prototype->floatCount)
        for (IdealNamedFloatEntry* it = prototype->named; it; it = it->next)
            if (it->index == i)
                return it;
    return 0;
}

bool CIdealObject::FormatDebugDescription(char* buffer) {
    if (!buffer)
        return false;
    char text[128];
    *buffer = 0;
    strcat(buffer, GetIdealObjectTypeName(type));
    sprintf(text, "(%i); ", type);
    strcat(buffer, text);
    if (deleted)
        strcat(buffer, "FREE! ");
    if (isTemplate && !useCount)
        strcat(buffer, "UNUSED! ");
    if (name) {
        sprintf(text, "%25s", name);
        strcat(buffer, text);
        strcat(buffer, "; ");
    }
    sprintf(text, "ID=%3i; Num=%3i; ", id, index);
    strcat(buffer, text);
    sprintf(text, "Ty=%2i; STy=%2i; ", objectType, subtype);
    strcat(buffer, text);
    if (key) {
        CEntity* entity = g_ppServer_entities[entityIndex];
        if (!entity || entity->uniqueId != attachedId || entity->removedOrInvalid)
            key = 0;
    }
    if (key && ((CEntity*)key)->className) {
        sprintf(text, "AO=%s;", ((CEntity*)key)->className);
        strcat(buffer, text);
    }
    return true;
}

// Reads and writes both allocate before checking the index. The sub-index
// wraps inside a dword and the block selection uses a signed right shift.
#define ENSURE_STORAGE(failure) \
    if (!storage) { \
        if (blockCount <= 0) failure; \
        storage = (IdealStorageBlock*)AllocateAviObject(blockCount * sizeof(*storage)); \
        memset(storage, 0, blockCount * sizeof(*storage)); \
    }
#define SLOT storage[i >> 2].slots[i & 3]
#define STORAGE_ACCESSORS(type, suffix, field) \
    type CIdealObject::GetStorage##suffix(int i) { \
        ENSURE_STORAGE(return 0) \
        if (i < 0 || i >= (blockCount << 2)) return 0; \
        return SLOT.field; \
    } \
    void CIdealObject::SetStorage##suffix(int i, type value) { \
        ENSURE_STORAGE(return) \
        if (i >= 0 && i < (blockCount << 2)) SLOT.field = value; \
    }
#define STORAGE_PART_ACCESSORS(type, suffix, field, mask) \
    type CIdealObject::GetStorage##suffix(int i, int part) { \
        ENSURE_STORAGE(return 0) \
        if (i < 0 || i >= (blockCount << 2)) return 0; \
        return SLOT.field[part & mask]; \
    } \
    void CIdealObject::SetStorage##suffix(int i, int part, type value) { \
        ENSURE_STORAGE(return) \
        if (i >= 0 && i < (blockCount << 2)) SLOT.field[part & mask] = value; \
    }
STORAGE_ACCESSORS(unsigned, Dword, number)
STORAGE_ACCESSORS(float, Float, real)
STORAGE_PART_ACCESSORS(unsigned char, Byte, bytes, 3)
STORAGE_PART_ACCESSORS(unsigned short, Word, words, 1)
