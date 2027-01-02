#ifndef SHINE_DECOMP_OGL_NAMES_H
#define SHINE_DECOMP_OGL_NAMES_H

#include "ogl_array.h"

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
    ~OGLInternedNameHandle() {}
    void InitializeInternedNameTable();
    void RegisterInternedNameEntry(OGLNameEntry* entry);
};

extern "C" {
__declspec(dllimport) int __cdecl toupper(int);
extern uint g_aNameCrcTable[256];
}

static inline uint UpdateNameHash(uint hash, uchar uppercase) {
    return (hash >> 8) ^ g_aNameCrcTable[(hash & 255) ^ uppercase];
}

static inline uint NameBucket(const char* name) {
    uint hash = 0;
    uchar c;
    while ((c = *name++) != 0) {
        c = (uchar)toupper(c);
        hash = UpdateNameHash(hash, c);
    }
    return hash & 8191;
}

#endif
