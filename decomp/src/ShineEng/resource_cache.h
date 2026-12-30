#ifndef SHINE_ENGINE_RESOURCE_CACHE_H
#define SHINE_ENGINE_RESOURCE_CACHE_H

#include "static_arrays.h"

struct _iobuf;
extern ResourceCacheSlot g_resourceCache[8];

struct ResourceSlotHeader {
    char name[1024];
    _iobuf* file;
    unsigned flags;
    float lastUse;
};

// In-memory directory entry. The disk record is only 0x58 bytes.
struct ShineResourceDirectoryEntry {
    char name[64];
    unsigned storedSize, loadedSize;
    int offset;
    unsigned cursor, metadata, compression;
    unsigned char* data;
    int field5c;
};

typedef char CheckSlotHeader[sizeof(ResourceSlotHeader) == sizeof(g_resourceCache[0].header) ? 1 : -1];
typedef char CheckResourceEntry[sizeof(ShineResourceDirectoryEntry) == 0x60 ? 1 : -1];

static inline ResourceSlotHeader& Header(ResourceCacheSlot& cache) {
    return *(ResourceSlotHeader*)cache.header;
}

static inline ShineResourceDirectoryEntry& Entry(ResourceCacheSlot& cache, int index) {
    return ((ShineResourceDirectoryEntry*)cache.entries.data)[index];
}

#endif
