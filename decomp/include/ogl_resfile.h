#ifndef SHINE_DECOMP_OGL_RESFILE_H
#define SHINE_DECOMP_OGL_RESFILE_H

#include "ogl_types.h"

struct OGLAllocatorObject {
    virtual void* allocate(uint size);
    virtual void* reallocate(void* ptr, uint size);
    virtual void free_allocation(void* ptr);
    virtual void Slot0c();
    virtual void Slot10();
};

struct OGLResourceEntry {
    char name[64];          // +0x00
    uint stored_size;       // +0x40
    uint loaded_size;       // +0x44
    int file_offset;        // +0x48
    uint read_cursor;       // +0x4c
    uint dwMetadata;        // +0x50
    uint compression;       // +0x54
    void* cached_data;      // +0x58
    uint unknown5c;         // +0x5c
};

typedef char OGLResourceEntry_size_check[(sizeof(OGLResourceEntry) == 96) ? 1 : -1];

struct OGLResourceCacheEntry {
    char path[1024];            // +0x000
    void* file;                 // +0x400
    uint flags;                 // +0x404
    float last_used;            // +0x408
    OGLResourceEntry* entries;  // +0x40c
    int entry_count;            // +0x410
    int entry_capacity;         // +0x414
    uint access_mode;           // +0x418
    uint unknown41c;            // +0x41c

    OGLResourceCacheEntry();
    void DestructResourceCacheEntry();
};

typedef char OGLResourceCacheEntry_size_check[(sizeof(OGLResourceCacheEntry) == 1056) ? 1 : -1];

struct OGLResourceFileHandle {
    int cache_index;            // +0x000
    void* pFallback_handle;     // +0x004
    uint dwFallback_out_param;  // +0x008
    char error[1024];           // +0x00c

    void ReleaseResourceFileHandle();
    const char* GetResourceFileError();
    OGLResourceCacheEntry* GetResourceFileCacheEntry();
    int FindResourceEntryOrSetError(const char* entry_name);
    int FindResourceEntry(const char* entry_name);
    uint LoadResourceEntryByName(const char* entry_name);
    uint LoadResourceEntryToCache(int entry_index);
    uint ReadResourceEntryIntoBuffer(int entry_index, void* pDestBuf);
    uint ReadResourceEntryByNameIntoBuffer(const char* pszEntryName, void* pDestBuf);
    uint ReadResourceEntryChunkAllocated(int entry_index, uint dwChunkSize);
    uint ReadResourceEntryChunkByName(const char* pszEntryName, uint dwChunkSize);
    void* GetCachedResourceEntryBuffer(int entry_index);
    void* GetCachedResourceEntryBufferByName(const char* entry_name);
    uint GetResourceEntryLength(int nEntryIndex);
    uint GetResourceEntryLengthByName(const char* pszEntryName);
};

typedef char OGLResourceFileHandle_size_check[(sizeof(OGLResourceFileHandle) == 1036) ? 1 : -1];

#endif
