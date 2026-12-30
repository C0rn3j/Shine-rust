#include "ogl_array.h"

extern "C" {
__declspec(dllimport) int __cdecl toupper(int);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, uint);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) void* __cdecl memmove(void*, const void*, uint);
uint __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(strlen, strcpy, memset)
}

struct OGLNameEntry {
    int id;
    uint flags;
    OGLNameEntry* next;
    char name[64];
};

struct OGLInternedNameHandle {
    int id;
    static OGLTArray<OGLNameEntry*> entries;
    static OGLTArray<int> freeList;

    OGLInternedNameHandle(const char* str, int mode);
    void InitializeInternedNameTable();
    void RegisterInternedNameEntry(OGLNameEntry* entry);
};

OGLTArray<OGLNameEntry*> OGLInternedNameHandle::entries;
OGLTArray<int> OGLInternedNameHandle::freeList;

extern "C" {
OGLNameEntry g_aBuiltinNames[] = {{0, 1, 0, "None"}, {0, 0, 0, ""}};
OGLNameEntry* g_aNameBuckets[8192];
int g_nDuplicateNameIndex;
extern uint g_aNameCrcTable[256];
}

static inline uint NameBucket(const char* name) {
    uint hash = 0;
    uchar c;
    while ((c = *name++) != 0) {
        c = (uchar)toupper(c);
        hash = (hash >> 8) ^ g_aNameCrcTable[(hash & 255) ^ c];
    }
    return hash & 8191;
}

// 0x200860c0: dynamic entries reserve just enough space for the name.
extern "C" OGLNameEntry* __cdecl AllocateInternedNameEntry(
        const char* name, int id, uint flags, OGLNameEntry* next) {
    uint size = strlen(name) + 13;
    OGLNameEntry* entry = !size ? 0 : (OGLNameEntry*)g_ppMemory_allocator->allocate(size, "malloc");
    entry->id = id;
    entry->flags = flags;
    entry->next = next;
    strcpy(entry->name, name);
    return entry;
}

#define NAME_ASSERT(test, file, line) \
    if (!(test)) g_pEngine_import->methods->fatal(g_pEngine_import, \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", #test, file, line)

static inline void RemoveNameIndices(OGLTArray<int>& list, int Index, int Count) {
    int& mnUse = list.count;
    NAME_ASSERT(Index>=0, "..\\Shared\\TArray.h", 58);
    NAME_ASSERT(Index<=mnUse, "..\\Shared\\TArray.h", 59);
    NAME_ASSERT((Index+Count)<=mnUse, "..\\Shared\\TArray.h", 60);
    memmove(list.data + Index, list.data + Index + Count, (mnUse - (Index + Count)) * sizeof(int));
    mnUse -= Count;
}

// 0x20086130: preserves the original 64-byte strncpy and empty-name fallthrough.
OGLInternedNameHandle::OGLInternedNameHandle(const char* str, int mode) {
    NAME_ASSERT(str, "F:\\prejects\\shine2\\Shared\\Basic\\Names.cpp", 51);
    if (!entries.Count()) InitializeInternedNameTable();
    if (!*str) id = 0;
    char name[64];
    strncpy(name, str, sizeof(name));
    uint bucket = NameBucket(name);
    for (OGLNameEntry* entry = g_aNameBuckets[bucket]; entry; entry = entry->next) {
        if (!_stricmp(name, entry->name)) {
            id = entry->id;
            return;
        }
    }
    if (!mode) {
        id = 0;
        return;
    }
    if (freeList.Count()) {
        id = freeList[freeList.Count() - 1];
        RemoveNameIndices(freeList, freeList.Count() - 1, 1);
    } else {
        id = entries.AddOne();
    }
    g_aNameBuckets[bucket] = AllocateInternedNameEntry(str, id, 0, g_aNameBuckets[bucket]);
    entries[id] = g_aNameBuckets[bucket];
    if (mode == 2) entries[id]->flags |= 1;
}

// 0x200863b0
void OGLInternedNameHandle::InitializeInternedNameTable() {
    memset(g_aNameBuckets, 0, sizeof(g_aNameBuckets));
    for (int i = 0; g_aBuiltinNames[i].name[0]; ++i)
        RegisterInternedNameEntry(&g_aBuiltinNames[i]);
}

// 0x200863f0
void OGLInternedNameHandle::RegisterInternedNameEntry(OGLNameEntry* entry) {
    uint bucket = NameBucket(entry->name);
    entry->next = g_aNameBuckets[bucket];
    g_aNameBuckets[bucket] = entry;
    for (int i = entries.Count(); i <= entry->id; ++i)
        entries.Append(0);
    if (entries[entry->id]) g_nDuplicateNameIndex = entry->id;
    entries[entry->id] = entry;
}

// Reflected CRC-32 table. Expand the eight shifts at compile time so no
// startup routine is needed for the name hash.
template <uint N> struct NameCrc {
    enum {
        b1 = (N >> 1) ^ ((N & 1) ? 0xedb88320u : 0u),
        b2 = ((uint)b1 >> 1) ^ ((b1 & 1) ? 0xedb88320u : 0u),
        b3 = ((uint)b2 >> 1) ^ ((b2 & 1) ? 0xedb88320u : 0u),
        b4 = ((uint)b3 >> 1) ^ ((b3 & 1) ? 0xedb88320u : 0u),
        b5 = ((uint)b4 >> 1) ^ ((b4 & 1) ? 0xedb88320u : 0u),
        b6 = ((uint)b5 >> 1) ^ ((b5 & 1) ? 0xedb88320u : 0u),
        b7 = ((uint)b6 >> 1) ^ ((b6 & 1) ? 0xedb88320u : 0u),
        value = ((uint)b7 >> 1) ^ ((b7 & 1) ? 0xedb88320u : 0u)
    };
};

#define CRC4(i) NameCrc<i>::value, NameCrc<i+1>::value, NameCrc<i+2>::value, NameCrc<i+3>::value
#define CRC16(i) CRC4(i), CRC4(i+4), CRC4(i+8), CRC4(i+12)
uint g_aNameCrcTable[256] = {
    CRC16(0), CRC16(16), CRC16(32), CRC16(48),
    CRC16(64), CRC16(80), CRC16(96), CRC16(112),
    CRC16(128), CRC16(144), CRC16(160), CRC16(176),
    CRC16(192), CRC16(208), CRC16(224), CRC16(240)
};
