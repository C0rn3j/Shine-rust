#include "resource_cache.h"
#include "resource_file.h"

extern "C" {
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) unsigned __cdecl fread(void*, unsigned, unsigned, _iobuf*);
__declspec(dllimport) unsigned __cdecl fwrite(const void*, unsigned, unsigned, _iobuf*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
}

// The package fallback resolves to the same return-zero stub as RegisterPackage.
int OpenPackageFile(const char*, int*);

struct ShineResourceHeader {
    unsigned magic, version, reserved;
    int count, firstOffset;
};

struct ShineResourceDiskEntry {
    char name[64];
    unsigned storedSize;
    int offset, nextOffset;
    unsigned unused, metadata, compression;
};

typedef char CheckResourceHeader[sizeof(ShineResourceHeader) == 0x14 ? 1 : -1];
typedef char CheckDiskEntry[sizeof(ShineResourceDiskEntry) == 0x58 ? 1 : -1];

static inline void AllocateEntries(ShineArray& entries, int count) {
    entries.capacity = entries.count = count;
    entries.data = 0;
    // A separate byte count preserves VC6 register allocation in the later seek/read loop.
    unsigned bytes = entries.capacity * sizeof(ShineResourceDirectoryEntry);
    entries.data = g_pMemoryAllocator->Reallocate(entries.data, bytes, (unsigned)"TArray");
}

int CResourceFile::ResourceFileOpenAndReadDirectory(unsigned mode) {
    ResourceCacheSlot& cache = g_resourceCache[slot];
    ResourceSlotHeader& source = Header(cache);
    if (!source.name[0]) {
        strcpy(error, "CResFile::Open - No Resource name");
        return 0;
    }
    if (source.flags & 2)
        return 1;

    if (mode == 1) {
        source.file = fopen(source.name, "rb");
        if (!source.file) {
            fileState = OpenPackageFile(source.name, &entryCount);
            if (!fileState) {
                sprintf(error, "CResFile::Open - Can't open for read resource file <%s>", source.name);
                return 0;
            }
        }
    } else if (mode == 3) {
        source.file = fopen(source.name, "r+b");
        if (!source.file) {
            sprintf(error, "CResFile::Open - Can't open for write resource file <%s>", source.name);
            return 0;
        }
    } else if (mode & 4) {
        source.file = fopen(source.name, "w+b");
        if (!source.file) {
            sprintf(error, "CResFile::Open - Can't create resource file <%s>", source.name);
            return 0;
        }
    } else {
        sprintf(error, "CResFile::Open - Error access mode for file <%s>", source.name);
        return 0;
    }

    cache.state[0] = mode;
    ShineResourceHeader header;
    if (mode & 1) {
        if (fread(&header, 1, sizeof(header), source.file) != sizeof(header)) {
            sprintf(error, "CResFile::Open - Error read header in resource file <%s>", source.name);
            return 0;
        }
        if (header.magic != 0x4b435053) { // SPCK
            sprintf(error, "CResFile::Open - Error header-id in resource file <%s>", source.name);
            return 0;
        }
        if (header.version != 1) {
            sprintf(error, "CResFile::Open - Error version number in resource file <%s>", source.name);
            return 0;
        }

        AllocateEntries(cache.entries, header.count);
        if (!cache.entries.count) {
            sprintf(error, "CResFile::Open - Empty resource file <%s>", source.name);
            return 0;
        }
        if (!cache.entries.data) {
            sprintf(error, "CResFile::Open - Can't allocate memory for directory in resource file <%s>", source.name);
            return 0;
        }

        // SPCK links 0x58-byte disk records by absolute offset. The original
        // checks the advertised count only after following the entire chain.
        int count = 0;
        int offset = header.firstOffset;
        while (offset >= 0) {
            ShineResourceDiskEntry disk;
            fseek(source.file, offset, 0);
            if (fread(&disk, 1, sizeof(disk), source.file) != sizeof(disk)) {
                sprintf(error, "CResFile::Open - Error read directory in resource file <%s>", source.name);
                return 0;
            }
            strcpy(Entry(cache, count).name, disk.name);
            Entry(cache, count).storedSize = disk.storedSize;
            Entry(cache, count).loadedSize = 0;
            Entry(cache, count).offset = disk.offset;
            Entry(cache, count).cursor = 0;
            Entry(cache, count).metadata = disk.metadata;
            Entry(cache, count).compression = disk.compression;
            Entry(cache, count).field5c = 0;
            Entry(cache, count).data = 0;
            offset = disk.nextOffset;
            ++count;
        }
        if (count != cache.entries.count) {
            sprintf(error, "CResFile::Open - Error number directory files in resource file <%s>", source.name);
            return 0;
        }
    } else {
        // The original leaves the reserved word untouched on creation.
        header.magic = 0x4b435053;
        header.version = 1;
        header.count = 0;
        header.firstOffset = -1;
        if (fwrite(&header, 1, sizeof(header), source.file) != sizeof(header)) {
            sprintf(error, "CResFile::Open - Error write header in resource file <%s>", source.name);
            return 0;
        }
    }
    source.flags |= 2;
    return 1;
}
