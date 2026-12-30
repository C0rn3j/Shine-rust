#include "ogl_resfile.h"

extern "C" {

// External CRT imports from MSVCRT.DLL.
__declspec(dllimport) int __cdecl sprintf(char* buf, const char* fmt, ...);
__declspec(dllimport) int __cdecl fclose(void* fp);
__declspec(dllimport) int __cdecl _stricmp(const char* a, const char* b);

extern void* __cdecl memset(void* dst, int val, unsigned int count);
#pragma intrinsic(memset)

extern OGLAllocatorObject* g_ppMemory_allocator;
extern OGLResourceCacheEntry g_aResource_file_cache[8];

extern int DAT_20561cb0;
extern int DAT_20561cb4;
extern uchar* DAT_20561cb8;
extern uchar* DAT_20561cc0;
extern uchar DAT_205660cc[4096];

// 0x20084e10: ResourceFileFallbackOpenStub
int __cdecl ResourceFileFallbackOpenStub(void) {
    return 0;
}

// 0x20084e80: ResetResourceCacheEntryHeader (OGLResourceCacheEntry ctor)
OGLResourceCacheEntry::OGLResourceCacheEntry() {
    entries = 0;
    entry_capacity = 0;
    entry_count = 0;
}

// 0x20085070: ClearResourceFileCache
void __cdecl ClearResourceFileCache(void) {
    for (int i = 0; i < 8; i++) {
        OGLResourceCacheEntry* slot = &g_aResource_file_cache[i];
        for (int j = 0; j < slot->entry_count; j++) {
            if (slot->entries[j].cached_data != 0)
                g_ppMemory_allocator->free_allocation(slot->entries[j].cached_data);
        }
        if (slot->entries != 0) {
            g_ppMemory_allocator->free_allocation(slot->entries);
            slot->entries = 0;
        }
        slot->entry_capacity = 0;
        slot->entry_count = 0;
        if (slot->file != 0) {
            fclose(slot->file);
            slot->file = 0;
        }
        slot->path[0] = '\0';
        slot->flags = 0;
    }
}

// 0x20085510: CloseResourceFileCacheEntry
int __fastcall CloseResourceFileCacheEntry(int* pEntry) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[*pEntry];
    for (int i = 0; i < slot->entry_count; i++) {
        if (slot->entries[i].cached_data != 0)
            g_ppMemory_allocator->free_allocation(slot->entries[i].cached_data);
    }
    if (slot->entries != 0) {
        g_ppMemory_allocator->free_allocation(slot->entries);
        slot->entries = 0;
    }
    slot->entry_capacity = 0;
    slot->entry_count = 0;
    if (slot->file != 0) {
        fclose(slot->file);
        slot->file = 0;
    }
    slot->path[0] = '\0';
    slot->flags = 0;
    return 1;
}

static int LzssGetByte(void) {
    DAT_20561cb0++;
    if (DAT_20561cb0 > DAT_20561cb4)
        return -1;
    return *DAT_20561cb8++;
}

// 0x20085df0: DecompressResourceLzssSharedState
void __cdecl DecompressResourceLzssSharedState(void) {
    int i, j, k, r, c;
    unsigned int flags;

    for (i = 0; i < 0xfee; i++)
        DAT_205660cc[i] = ' ';
    r = 0xfee;
    flags = 0;
    for (;;) {
        if (((flags >>= 1) & 0x100) == 0) {
            if ((c = LzssGetByte()) == -1)
                break;
            flags = c | 0xff00;
        }
        if (flags & 1) {
            if ((c = LzssGetByte()) == -1)
                break;
            *DAT_20561cc0++ = (uchar)c;
            DAT_205660cc[r++] = (uchar)c;
            r &= 0xfff;
        } else {
            if ((i = LzssGetByte()) == -1)
                break;
            if ((j = LzssGetByte()) == -1)
                break;
            i |= ((j & 0xf0) << 4);
            j = (j & 0x0f) + 2;
            for (k = 0; k <= j; k++) {
                c = DAT_205660cc[(i + k) & 0xfff];
                *DAT_20561cc0++ = (uchar)c;
                DAT_205660cc[r++] = (uchar)c;
                r &= 0xfff;
            }
        }
    }
}

// 0x20085f70: DecompressResourceLzss
void __cdecl DecompressResourceLzss(uchar* pCompressed, uchar* pDestination, int nCompressedSize) {
    DAT_20561cb8 = pCompressed;
    DAT_20561cc0 = pDestination;
    DAT_20561cb4 = nCompressedSize;
    DAT_20561cb0 = 0;
    DecompressResourceLzssSharedState();
}

} // extern "C"

// 0x20084ea0: OGLResourceCacheEntry::DestructResourceCacheEntry
void OGLResourceCacheEntry::DestructResourceCacheEntry() {
    if (entries != 0) {
        g_ppMemory_allocator->free_allocation(entries);
        entries = 0;
    }
    entry_capacity = 0;
    entry_count = 0;
}

// 0x20085020: OGLResourceFileHandle::ReleaseResourceFileHandle
void OGLResourceFileHandle::ReleaseResourceFileHandle() {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    slot->flags &= ~1;
    for (int i = 0; i < slot->entry_count; i++)
        slot->entries[i].read_cursor = 0;
}

// 0x20085180: OGLResourceFileHandle::GetResourceFileError
const char* OGLResourceFileHandle::GetResourceFileError() {
    if (error[0] != '\0')
        return error;
    return 0;
}

// 0x20085190: OGLResourceFileHandle::GetResourceFileCacheEntry
OGLResourceCacheEntry* OGLResourceFileHandle::GetResourceFileCacheEntry() {
    return &g_aResource_file_cache[cache_index];
}

// 0x200855b0: OGLResourceFileHandle::FindResourceEntryOrSetError
int OGLResourceFileHandle::FindResourceEntryOrSetError(const char* entry_name) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    for (int i = 0; i < slot->entry_count; i++) {
        if (_stricmp(slot->entries[i].name, entry_name) == 0)
            return i;
    }
    sprintf(error, "CResFile::mfFileGetNum - Can't find file <%s> in resource file <%s>", entry_name, slot->path);
    return -1;
}

// 0x20085630: OGLResourceFileHandle::FindResourceEntry
int OGLResourceFileHandle::FindResourceEntry(const char* entry_name) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    for (int i = 0; i < slot->entry_count; i++) {
        if (_stricmp(slot->entries[i].name, entry_name) == 0)
            return i;
    }
    return -1;
}

// 0x20085910: OGLResourceFileHandle::LoadResourceEntryByName
uint OGLResourceFileHandle::LoadResourceEntryByName(const char* entry_name) {
    int entry_index = FindResourceEntryOrSetError(entry_name);
    return LoadResourceEntryToCache(entry_index);
}

// 0x20085b50: OGLResourceFileHandle::ReadResourceEntryByNameIntoBuffer
uint OGLResourceFileHandle::ReadResourceEntryByNameIntoBuffer(const char* pszEntryName, void* pDestBuf) {
    return ReadResourceEntryIntoBuffer(FindResourceEntryOrSetError(pszEntryName), pDestBuf);
}

// 0x20085ce0: OGLResourceFileHandle::ReadResourceEntryChunkByName
uint OGLResourceFileHandle::ReadResourceEntryChunkByName(const char* pszEntryName, uint dwChunkSize) {
    return ReadResourceEntryChunkAllocated(FindResourceEntryOrSetError(pszEntryName), dwChunkSize);
}

// 0x20085d00: OGLResourceFileHandle::GetCachedResourceEntryBuffer
void* OGLResourceFileHandle::GetCachedResourceEntryBuffer(int entry_index) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    if (entry_index < 0 || entry_index >= slot->entry_count) {
        sprintf(error, "CResFile::mfFileGetBuf - error file number in resource file <%s>", slot->path);
        return 0;
    }
    return slot->entries[entry_index].cached_data;
}

// 0x20085d50: OGLResourceFileHandle::GetCachedResourceEntryBufferByName
void* OGLResourceFileHandle::GetCachedResourceEntryBufferByName(const char* entry_name) {
    int entry_index = FindResourceEntryOrSetError(entry_name);
    return GetCachedResourceEntryBuffer(entry_index);
}

// 0x20085d70: OGLResourceFileHandle::GetResourceEntryLength
uint OGLResourceFileHandle::GetResourceEntryLength(int nEntryIndex) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    if (nEntryIndex < 0 || nEntryIndex >= slot->entry_count) {
        sprintf(error, "CResFile::mfFileLength - error file number in resource file <%s>", slot->path);
        return 0xffffffff;
    }
    if (slot->entries[nEntryIndex].loaded_size != 0)
        return slot->entries[nEntryIndex].loaded_size;
    return slot->entries[nEntryIndex].stored_size;
}

// 0x20085dd0: OGLResourceFileHandle::GetResourceEntryLengthByName
uint OGLResourceFileHandle::GetResourceEntryLengthByName(const char* pszEntryName) {
    int entry_index = FindResourceEntryOrSetError(pszEntryName);
    return GetResourceEntryLength(entry_index);
}
