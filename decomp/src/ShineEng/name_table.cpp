#include "guard.h"
#include "static_arrays.h"

extern "C" {
__declspec(dllimport) int __cdecl toupper(int);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) void* __cdecl memmove(void*, const void*, unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(strlen, strcpy, memset)
}

struct NameEntry {
    int id;
    unsigned flags;
    NameEntry* next;
    char name[64];
};

typedef char CheckNameEntry[sizeof(NameEntry) == 76 ? 1 : -1];
typedef char CheckNameHandle[sizeof(NameHandle) == 4 ? 1 : -1];

struct NameHash {
    NameEntry* buckets[8192];
    int duplicateIndex;
};

extern "C" {
NameEntry g_aBuiltinNames[] = {{0, 1, 0, "None"}, {0, 0, 0, ""}};
NameHash g_nameHash;
extern unsigned g_aNameCrcTable[256];
}

static inline unsigned NameBucket(const char* name) {
    unsigned hash = 0;
    unsigned char c;
    while ((c = *name++) != 0) {
        c = (unsigned char)toupper(c);
        hash = (hash >> 8) ^ g_aNameCrcTable[(hash & 255) ^ c];
    }
    return hash & 8191;
}

// 0x1014c960: dynamic entries use a 12-byte header followed by the full string.
extern "C" NameEntry* __cdecl NameTableAllocateEntry(
        const char* name, int id, unsigned flags, NameEntry* next) {
    unsigned size = strlen(name) + 13;
    NameEntry* entry = !size ? 0 : (NameEntry*)g_pMemoryAllocator->Allocate(size, (unsigned)"malloc");
    entry->id = id;
    entry->flags = flags;
    entry->next = next;
    strcpy(entry->name, name);
    return entry;
}

extern "C" void __cdecl NameEntryFreeIfNonNull(NameEntry* entry) {
    if (entry)
        g_pMemoryAllocator->Free(entry);
}

#define NAME_CHECK(test, text, file, line)                                    \
    if (!(test)) g_pEngineHost->ErrorFormatted(                               \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", text, file, line)

static inline void RemoveNameIndices(ShineArray& list, int index, int count) {
    NAME_CHECK(index >= 0, "Index>=0", "..\\Shared\\TArray.h", 58);
    NAME_CHECK(index <= list.count, "Index<=mnUse", "..\\Shared\\TArray.h", 59);
    NAME_CHECK(index + count <= list.count, "(Index+Count)<=mnUse", "..\\Shared\\TArray.h", 60);
    memmove((int*)list.data + index, (int*)list.data + index + count,
            (list.count - (index + count)) * sizeof(int));
    list.count -= count;
}

static inline void* ResizeEntries(void* data, unsigned size) {
    return g_pMemoryAllocator->Reallocate(data, size, (unsigned)"TArray");
}

static inline int AddNameSlot(ShineArray& list) {
    int index = list.count++;
    if (list.count > list.capacity) {
        list.capacity = list.count + (list.count >> 2) + 32;
        list.data = ResizeEntries(list.data, list.capacity * sizeof(NameEntry*));
    }
    return index;
}

static inline NameEntry*& EntryAt(int index) {
    return ((NameEntry**)NameTable::entries.data)[index];
}

// 0x1014c9f0: empty strings fall through. The 64-byte lookup copy can
// lack a terminator; insertion uses the original string.
NameHandle::NameHandle(const char* str, int mode) {
    NAME_CHECK(str, "str", "F:\\prejects\\shine2\\Shared\\Basic\\Names.cpp", 51);
    if (!NameTable::entries.count)
        Initialize();
    if (!*str)
        index = 0;
    char name[64];
    strncpy(name, str, sizeof(name));
    unsigned bucket = NameBucket(name);
    for (NameEntry* entry = g_nameHash.buckets[bucket]; entry; entry = entry->next) {
        if (!_stricmp(name, entry->name)) {
            index = entry->id;
            return;
        }
    }
    if (!mode) {
        index = 0;
        return;
    }
    ShineArray& freeList = NameTable::freeList;
    if (freeList.count) {
        index = ((int*)freeList.data)[freeList.count - 1];
        RemoveNameIndices(freeList, freeList.count - 1, 1);
    } else {
        index = AddNameSlot(NameTable::entries);
    }
    g_nameHash.buckets[bucket] = NameTableAllocateEntry(str, index, 0, g_nameHash.buckets[bucket]);
    EntryAt(index) = g_nameHash.buckets[bucket];
    if (mode == 2)
        EntryAt(index)->flags |= 1;
}

void NameHandle::Initialize() {
    memset(g_nameHash.buckets, 0, sizeof(g_nameHash.buckets));
    for (int i = 0; g_aBuiltinNames[i].name[0]; ++i)
        InsertStaticEntry(&g_aBuiltinNames[i]);
}

void NameHandle::InsertStaticEntry(NameEntry* entry) {
    unsigned bucket = NameBucket(entry->name);
    entry->next = g_nameHash.buckets[bucket];
    g_nameHash.buckets[bucket] = entry;
    for (int i = NameTable::entries.count; i <= entry->id; ++i) {
        int slot = AddNameSlot(NameTable::entries);
        EntryAt(slot) = 0;
    }
    if (EntryAt(entry->id))
        g_nameHash.duplicateIndex = entry->id;
    EntryAt(entry->id) = entry;
}

// 0x1014cdc0 compares only adjacent names within each chain.
extern "C" void __cdecl NameTableValidate() {
    NAME_CHECK(NameTable::entries.count, "mNames.Num()", "F:\\prejects\\shine2\\Shared\\Basic\\Names.cpp", 163);
    if (g_nameHash.duplicateIndex)
        g_pEngineHost->ErrorFormatted("Hardcoded name %i was duplicated", g_nameHash.duplicateIndex);
    for (int i = 0; i < 8192; ++i) {
        for (NameEntry* entry = g_nameHash.buckets[i]; entry; entry = entry->next) {
            if (entry->next && !_stricmp(entry->name, entry->next->name))
                g_pEngineHost->ErrorFormatted("Name '%s' was duplicated", entry->name);
        }
    }
    g_pEngineHost->PrintFormatted(4, "Name subsystem initialized\n");
}

extern "C" void __cdecl NameSubsystemShutdown() {
    for (int i = 0; i < NameTable::entries.count; ++i) {
        NameEntry* entry = EntryAt(i);
        if (entry && !(entry->flags & 1))
            NameEntryFreeIfNonNull(entry);
    }
    g_pEngineHost->PrintFormatted(4, "  Name subsystem shutdown\n");
}

// Reflected CRC-32, expanded at compile time for the initialized lookup table.
template <unsigned N> struct NameCrc {
    enum {
        b1 = (N >> 1) ^ ((N & 1) ? 0xedb88320u : 0u),
        b2 = ((unsigned)b1 >> 1) ^ ((b1 & 1) ? 0xedb88320u : 0u),
        b3 = ((unsigned)b2 >> 1) ^ ((b2 & 1) ? 0xedb88320u : 0u),
        b4 = ((unsigned)b3 >> 1) ^ ((b3 & 1) ? 0xedb88320u : 0u),
        b5 = ((unsigned)b4 >> 1) ^ ((b4 & 1) ? 0xedb88320u : 0u),
        b6 = ((unsigned)b5 >> 1) ^ ((b5 & 1) ? 0xedb88320u : 0u),
        b7 = ((unsigned)b6 >> 1) ^ ((b6 & 1) ? 0xedb88320u : 0u),
        value = ((unsigned)b7 >> 1) ^ ((b7 & 1) ? 0xedb88320u : 0u)
    };
};

#define CRC4(i) NameCrc<i>::value, NameCrc<i+1>::value, NameCrc<i+2>::value, NameCrc<i+3>::value
#define CRC16(i) CRC4(i), CRC4(i+4), CRC4(i+8), CRC4(i+12)
unsigned g_aNameCrcTable[256] = {
    CRC16(0), CRC16(16), CRC16(32), CRC16(48),
    CRC16(64), CRC16(80), CRC16(96), CRC16(112),
    CRC16(128), CRC16(144), CRC16(160), CRC16(176),
    CRC16(192), CRC16(208), CRC16(224), CRC16(240)
};
