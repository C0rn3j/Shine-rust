#include "ogl_resfile.h"

extern "C" {
__declspec(dllimport) int __cdecl sprintf(char* buf, const char* fmt, ...);
__declspec(dllimport) void* __cdecl fopen(const char* path, const char* mode);
__declspec(dllimport) int __cdecl fseek(void* fp, long offset, int origin);
__declspec(dllimport) uint __cdecl fread(void* buf, uint size, uint count, void* fp);
__declspec(dllimport) uint __cdecl fwrite(const void* buf, uint size, uint count, void* fp);
extern char* __cdecl strcpy(char* dst, const char* src);
#pragma intrinsic(strcpy)

extern OGLResourceCacheEntry g_aResource_file_cache[8];
int __cdecl ResourceFileFallbackOpenStub(const char* path, int mode);
}

struct OGLResFileHeader {
    int magic;
    int version;
    int reserved;
    int entry_count;
    int first_dir_offset;
};

struct OGLResDirDiskEntry {
    char name[64];
    uint stored_size;
    int file_offset;
    int next_offset;
    uint unknown_4c;
    uint metadata;
    uint compression;
};

int OGLResourceFileHandle::OpenResourceFile(uint access_mode) {
    OGLResourceCacheEntry* slot = &g_aResource_file_cache[cache_index];
    if (slot->path[0] == '\0') {
        strcpy(error, "CResFile::Open - No Resource name");
        return 0;
    }
    if (slot->flags & 2) {
        return 1;
    }
    if (access_mode == 1) {
        slot->file = fopen(slot->path, "rb");
        if (!slot->file) {
            pFallback_handle = (void*)ResourceFileFallbackOpenStub(slot->path, (int)&dwFallback_out_param);
            if (!pFallback_handle) {
                sprintf(error, "CResFile::Open - Can't open for read resource file <%s>", slot->path);
                return 0;
            }
        }
    } else if (access_mode == 3) {
        slot->file = fopen(slot->path, "r+b");
        if (!slot->file) {
            sprintf(error, "CResFile::Open - Can't open for write resource file <%s>", slot->path);
            return 0;
        }
    } else if (access_mode & 4) {
        slot->file = fopen(slot->path, "w+b");
        if (!slot->file) {
            sprintf(error, "CResFile::Open - Can't create resource file <%s>", slot->path);
            return 0;
        }
    } else {
        sprintf(error, "CResFile::Open - Error access mode for file <%s>", slot->path);
        return 0;
    }

    slot->access_mode = access_mode;
    OGLResFileHeader hdr;
    if (access_mode & 1) {
        if (fread(&hdr, 1, sizeof(hdr), slot->file) != sizeof(hdr)) {
            sprintf(error, "CResFile::Open - Error read header in resource file <%s>", slot->path);
            return 0;
        }
        if (hdr.magic != 0x4b435053) {
            sprintf(error, "CResFile::Open - Error header-id in resource file <%s>", slot->path);
            return 0;
        }
        if (hdr.version != 1) {
            sprintf(error, "CResFile::Open - Error version number in resource file <%s>", slot->path);
            return 0;
        }
        slot->entries.InitializeSized(hdr.entry_count);
        if (slot->entries.count == 0) {
            sprintf(error, "CResFile::Open - Empty resource file <%s>", slot->path);
            return 0;
        }
        if (!slot->entries.data) {
            sprintf(error, "CResFile::Open - Can't allocate memory for directory in resource file <%s>", slot->path);
            return 0;
        }
        int num = 0;
        int offset = hdr.first_dir_offset;
        while (offset >= 0) {
            OGLResDirDiskEntry disk;
            // The DLL loads the stream after pushing the offset, then reloads it for fread.
            void* volatile& stream = slot->file;
            fseek(stream, offset, 0);
            void* fp = slot->file;
            if (fread(&disk, 1, sizeof(disk), fp) != sizeof(disk)) {
                sprintf(error, "CResFile::Open - Error read directory in resource file <%s>", slot->path);
                return 0;
            }
            strcpy(slot->entries[num].name, disk.name);
            slot->entries[num].stored_size = disk.stored_size;
            slot->entries[num].loaded_size = 0;
            slot->entries[num].file_offset = disk.file_offset;
            slot->entries[num].read_cursor = 0;
            slot->entries[num].dwMetadata = disk.metadata;
            slot->entries[num].compression = disk.compression;
            slot->entries[num].unknown5c = 0;
            slot->entries[num].cached_data = 0;
            num++;
            offset = disk.next_offset;
        }
        if (num != slot->entries.count) {
            sprintf(error, "CResFile::Open - Error number directory files in resource file <%s>", slot->path);
            return 0;
        }
    } else {
        hdr.magic = 0x4b435053;
        hdr.version = 1;
        hdr.entry_count = 0;
        hdr.first_dir_offset = -1;
        if (fwrite(&hdr, 1, sizeof(hdr), slot->file) != sizeof(hdr)) {
            sprintf(error, "CResFile::Open - Error write header in resource file <%s>", slot->path);
            return 0;
        }
    }
    slot->flags |= 2;
    return 1;
}
