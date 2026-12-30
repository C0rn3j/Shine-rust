#include "ogl_resfile.h"
#include "ogl_timer.h"

extern "C" {

// External CRT imports from MSVCRT.DLL.
__declspec(dllimport) int __cdecl sprintf(char* buf, const char* fmt, ...);
__declspec(dllimport) int __cdecl fclose(void* fp);
__declspec(dllimport) int __cdecl _stricmp(const char* a, const char* b);
__declspec(dllimport) int __cdecl fseek(void* fp, long offset, int origin);
__declspec(dllimport) uint __cdecl fread(void* buf, uint size, uint count, void* fp);

extern void* __cdecl memset(void* dst, int val, unsigned int count);
extern void* __cdecl memcpy(void* dst, const void* src, unsigned int count);
extern char* __cdecl strcpy(char* dst, const char* src);
#pragma intrinsic(memset, memcpy, strcpy)

static inline void* AllocBytes(uint size) {
    if (!size)
        return 0;
    return g_ppMemory_allocator->allocate(size, "malloc");
}

// 0x20084e20..0x20084e77: VC6 emits the array initializer, atexit
// registration, and shutdown helper for these eight cache entries.
OGLResourceCacheEntry g_aResource_file_cache[8];

extern int DAT_20561cb0;
extern int DAT_20561cb4;
extern uchar* DAT_20561cb8;
extern uchar* DAT_20561cc0;
extern uchar DAT_205660cc[4096];

// 0x20084e10: ResourceFileFallbackOpenStub
int __cdecl ResourceFileFallbackOpenStub(const char* path, int mode) {
    return 0;
}

// 0x20085070: ClearResourceFileCache
void __cdecl ClearResourceFileCache(void) {
    for (int i = 0; i < 8; i++) {
        OGLResourceCacheEntry* slot = &g_aResource_file_cache[i];
        for (int j = 0; j < slot->entries.Count(); j++) {
            if (slot->entries[j].cached_data != 0)
                g_ppMemory_allocator->free_allocation(slot->entries[j].cached_data);
        }
        slot->entries.Free();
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
    for (int i = 0; i < slot->entries.Count(); i++) {
        if (slot->entries[i].cached_data != 0)
            g_ppMemory_allocator->free_allocation(slot->entries[i].cached_data);
    }
    slot->entries.Free();
    if (slot->file != 0) {
        fclose(slot->file);
        slot->file = 0;
    }
    slot->path[0] = '\0';
    slot->flags = 0;
    return 1;
}

static inline int LzssGetByte(void) {
    if (DAT_20561cb0++ >= DAT_20561cb4)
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

// 0x20084ee0: OGLResourceFileHandle::OGLResourceFileHandle
OGLResourceFileHandle::OGLResourceFileHandle(char* name) {
    error[0] = 0;
    for (int i = 0; i < 8; ++i) {
        if (!_stricmp(g_aResource_file_cache[i].path, name)) break;
    }
    if (i == 8) {
        float best_time = -1.0f;
        i = -1;
        for (int j = 0; j < 8; ++j) {
            if (!(g_aResource_file_cache[j].flags & 1) &&
                (best_time == -1.0f || g_aResource_file_cache[j].last_used < best_time)) {
                best_time = g_aResource_file_cache[j].last_used;
                i = j;
            }
        }
        if (i < 0)
            g_pEngine_import->methods->fatal(g_pEngine_import, "CResFile::CResFile: Couldn't find free Cache items");
        cache_index = i;
        CloseResourceFileCacheEntry(&cache_index);
        strcpy(g_aResource_file_cache[i].path, name);
    }
    cache_index = i;
    g_aResource_file_cache[i].flags |= 1;
    uint lo, hi;
    SHINE_READ_COUNTER(lo, hi);
    g_aResource_file_cache[i].last_used = (float)((hi * 4294967296.0 + lo) * g_dblSeconds_per_cpu_cycle);
}

// 0x20085020: OGLResourceFileHandle::ReleaseResourceFileHandle
void OGLResourceFileHandle::ReleaseResourceFileHandle() {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    slot->flags &= ~1;
    for (int i = 0; i < slot->entries.Count(); i++)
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
    for (int i = 0; i < slot->entries.Count(); i++) {
        if (_stricmp(slot->entries[i].name, entry_name) == 0)
            return i;
    }
    sprintf(error, "CResFile::mfFileGetNum - Can't find file <%s> in resource file <%s>", entry_name, slot->path);
    return -1;
}

// 0x20085630: OGLResourceFileHandle::FindResourceEntry
int OGLResourceFileHandle::FindResourceEntry(const char* entry_name) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    for (int i = 0; i < slot->entries.Count(); i++) {
        if (_stricmp(slot->entries[i].name, entry_name) == 0)
            return i;
    }
    return -1;
}

// 0x200856a0: OGLResourceFileHandle::LoadResourceEntryToCache
uint OGLResourceFileHandle::LoadResourceEntryToCache(int entry_index) {
    int idx = entry_index;
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    if (idx < 0 || idx >= slot->entries.Count()) {
        sprintf(error, "CResFile::mfFileRead - error file number in resource file <%s>", slot->path);
        return 0;
    }
    if (slot->entries[idx].cached_data)
        return slot->entries[idx].loaded_size;
    if (slot->entries[idx].compression) {
        fseek(slot->file, slot->entries[idx].file_offset, 0);
        uint out_size;
        fread(&out_size, 1, 4, slot->file);
        slot->entries[idx].cached_data = AllocBytes(out_size);
        if (!slot->entries[idx].cached_data) {
            sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    out_size, slot->entries[idx].name, slot->path);
            return 0;
        }
        uchar* compressed = (uchar*)AllocBytes(slot->entries[idx].stored_size);
        if (!compressed) {
            sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    slot->entries[idx].stored_size, slot->entries[idx].name, slot->path);
            return 0;
        }
        fread(compressed, slot->entries[idx].stored_size - 4, 1, slot->file);
        switch (slot->entries[idx].compression) {
        case 2:
            DecompressResourceLzss(compressed, (uchar*)slot->entries[idx].cached_data, slot->entries[idx].stored_size - 4);
            break;
        }
        g_ppMemory_allocator->free_allocation(compressed);
        slot->entries[idx].loaded_size = out_size;
        return out_size;
    }
    slot->entries[idx].cached_data = AllocBytes(slot->entries[idx].stored_size);
    if (!slot->entries[idx].cached_data) {
        sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                slot->entries[idx].stored_size, slot->entries[idx].name, slot->path);
        return 0;
    }
    fseek(slot->file, slot->entries[idx].file_offset, 0);
    if (fread(slot->entries[idx].cached_data, 1, slot->entries[idx].stored_size, slot->file) != slot->entries[idx].stored_size) {
        sprintf(error, "CResFile::mfFileRead - Error read file <%s> in resource file <%s>",
                slot->entries[idx].name, slot->path);
        return 0;
    }
    slot->entries[idx].loaded_size = slot->entries[idx].stored_size;
    return slot->entries[idx].loaded_size;
}

// 0x20085910: OGLResourceFileHandle::LoadResourceEntryByName
uint OGLResourceFileHandle::LoadResourceEntryByName(const char* entry_name) {
    int entry_index = FindResourceEntryOrSetError(entry_name);
    return LoadResourceEntryToCache(entry_index);
}

// 0x20085930: OGLResourceFileHandle::ReadResourceEntryIntoBuffer
uint OGLResourceFileHandle::ReadResourceEntryIntoBuffer(int entry_index, void* dest) {
    int idx = entry_index;
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    if (idx < 0 || idx >= slot->entries.Count()) {
        sprintf(error, "CResFile::mfFileRead - error file number in resource file <%s>", slot->path);
        return 0;
    }
    if (!dest) {
        sprintf(error, "CResFile::mfFileRead - data is NULL for file <%s> in resource file <%s>",
                slot->entries[idx].name, slot->path);
        return 0;
    }
    if (slot->entries[idx].compression) {
        fseek(slot->file, slot->entries[idx].file_offset, 0);
        uint out_size;
        fread(&out_size, 1, 4, slot->file);
        uchar* compressed = (uchar*)AllocBytes(slot->entries[idx].stored_size);
        if (!compressed) {
            sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    slot->entries[idx].stored_size, slot->entries[idx].name, slot->path);
            return 0;
        }
        fread(compressed, slot->entries[idx].stored_size - 4, 1, slot->file);
        switch (slot->entries[idx].compression) {
        case 2:
            DecompressResourceLzss(compressed, (uchar*)dest, slot->entries[idx].stored_size - 4);
            break;
        }
        g_ppMemory_allocator->free_allocation(compressed);
        slot->entries[idx].loaded_size = out_size;
        return out_size;
    }
    fseek(slot->file, slot->entries[idx].file_offset, 0);
    if (fread(dest, 1, slot->entries[idx].stored_size, slot->file) != slot->entries[idx].stored_size) {
        sprintf(error, "CResFile::mfFileRead - Error read file <%s> in resource file <%s>",
                slot->entries[idx].name, slot->path);
        return 0;
    }
    slot->entries[idx].loaded_size = slot->entries[idx].stored_size;
    return slot->entries[idx].loaded_size;
}

// 0x20085b50: OGLResourceFileHandle::ReadResourceEntryByNameIntoBuffer
uint OGLResourceFileHandle::ReadResourceEntryByNameIntoBuffer(const char* pszEntryName, void* pDestBuf) {
    return ReadResourceEntryIntoBuffer(FindResourceEntryOrSetError(pszEntryName), pDestBuf);
}

// 0x20085b70: OGLResourceFileHandle::ReadResourceEntryChunkAllocated
uint OGLResourceFileHandle::ReadResourceEntryChunkAllocated(int entry_index, uint size) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    if (entry_index < 0 || entry_index >= slot->entries.Count()) {
        sprintf(error, "CResFile::mfFileRead2 - error file number in resource file <%s>", slot->path);
        return 0;
    }
    void* buf = AllocBytes(size);
    if (!buf) {
        sprintf(error, "CResFile::mfFileRead2 - Can't allocate %i memory for file <%s> in resource file <%s>",
                size, slot->entries[entry_index].name, slot->path);
        return 0;
    }
    if (slot->entries[entry_index].cached_data) {
        memcpy(buf, (uchar*)slot->entries[entry_index].cached_data + slot->entries[entry_index].read_cursor, size);
        slot->entries[entry_index].read_cursor += size;
        return (uint)buf;
    }
    fseek(slot->file, slot->entries[entry_index].file_offset + slot->entries[entry_index].read_cursor, 0);
    if (fread(buf, 1, size, slot->file) != size) {
        sprintf(error, "CResFile::mfFileRead2 - Error read file <%s> in resource file <%s>",
                slot->entries[entry_index].name, slot->path);
        return 0;
    }
    slot->entries[entry_index].read_cursor += size;
    return (uint)buf;
}

// 0x20085ce0: OGLResourceFileHandle::ReadResourceEntryChunkByName
uint OGLResourceFileHandle::ReadResourceEntryChunkByName(const char* pszEntryName, uint dwChunkSize) {
    return ReadResourceEntryChunkAllocated(FindResourceEntryOrSetError(pszEntryName), dwChunkSize);
}

// 0x20085d00: OGLResourceFileHandle::GetCachedResourceEntryBuffer
void* OGLResourceFileHandle::GetCachedResourceEntryBuffer(int entry_index) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    if (entry_index < 0 || entry_index >= slot->entries.Count()) {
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
    if (nEntryIndex < 0 || nEntryIndex >= slot->entries.Count()) {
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
