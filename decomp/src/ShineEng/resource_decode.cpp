#include "eng_types.h"
#include "static_arrays.h"
#include "cycle_timer.h"

struct _iobuf;
extern "C" {
extern ShineEngineHost* g_pEngineHost;
void* __cdecl memset(void*, int, unsigned);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) unsigned __cdecl fread(void*, unsigned, unsigned, _iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
}

void DecodeResourceLzss(const unsigned char* compressed, unsigned char* dest, int size);
int RegisterPackage(const char*, int);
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

struct CResourceFile {
    int slot, fileState, entryCount;
    char error[1024];

    CResourceFile(const char* name);
    void Release();
    static void ClearAll();
    int Clear();
    int Find(const char* name);
    int ReadToCache(int index);
    int ReadNamedToCache(const char* name);
    int ReadIntoBuffer(int index, void* dest);
    int ReadNamedIntoBuffer(const char* name, void* dest);
    void* GetBuffer(int index);
    void* GetNamedBuffer(const char* name);
};

typedef char CheckSlotHeader[sizeof(ResourceSlotHeader) == sizeof(g_resourceCache[0].header) ? 1 : -1];
typedef char CheckResourceEntry[sizeof(ShineResourceDirectoryEntry) == 0x60 ? 1 : -1];
typedef char CheckResourceFile[sizeof(CResourceFile) == 0x40c ? 1 : -1];

static inline ResourceSlotHeader& Header(ResourceCacheSlot& cache) {
    return *(ResourceSlotHeader*)cache.header;
}

static inline ShineResourceDirectoryEntry& Entry(ResourceCacheSlot& cache, int index) {
    return ((ShineResourceDirectoryEntry*)cache.entries.data)[index];
}

static inline unsigned char* Allocate(unsigned size) {
    if (!size)
        return 0;
    return (unsigned char*)g_pMemoryAllocator->Allocate(size, (unsigned)"malloc");
}

CResourceFile::CResourceFile(const char* name) {
    error[0] = 0;
    int index;
    for (index = 0; index < 8; ++index) {
        if (!_stricmp(Header(g_resourceCache[index]).name, name))
            break;
    }
    if (index == 8) {
        float oldest = -1.0f;
        index = -1;
        for (int i = 0; i < 8; ++i) {
            ResourceSlotHeader& candidate = Header(g_resourceCache[i]);
            if (!(candidate.flags & 1) && (oldest == -1.0f || candidate.lastUse < oldest)) {
                oldest = candidate.lastUse;
                index = i;
            }
        }
        if (index < 0)
            g_pEngineHost->ErrorFormatted("CResFile::CResFile: Couldn't find free Cache items");
        slot = index;
        Clear();
        strcpy(Header(g_resourceCache[index]).name, name);
    }
    slot = index;
    Header(g_resourceCache[index]).flags |= 1;
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    Header(g_resourceCache[index]).lastUse = (float)SHINE_COUNTER_SECONDS(lo, hi);
}

void CResourceFile::Release() {
    ResourceCacheSlot& cache = g_resourceCache[slot];
    Header(cache).flags &= ~1;
    for (int i = 0; i < cache.entries.count; ++i)
        Entry(cache, i).cursor = 0;
}

static inline void ClearEntries(ShineArray& entries) {
    if (entries.data) {
        g_pMemoryAllocator->Free(entries.data);
        entries.data = 0;
    }
    entries.count = entries.capacity = 0;
}

static inline void ClearSlot(ResourceCacheSlot& cache) {
    for (int i = 0; i < cache.entries.count; ++i) {
        if (Entry(cache, i).data)
            g_pMemoryAllocator->Free(Entry(cache, i).data);
    }
    ClearEntries(cache.entries);
    if (Header(cache).file) {
        fclose(Header(cache).file);
        Header(cache).file = 0;
    }
    Header(cache).name[0] = 0;
    Header(cache).flags = 0;
}

void CResourceFile::ClearAll() {
    for (int i = 0; i < 8; ++i)
        ClearSlot(g_resourceCache[i]);
}

void AttemptShinePackageRegistration(const char* directory) {
    char path[128];
    strcpy(path, directory);
    strcat(path, "/Shine.spk");
    RegisterPackage(path, 1); // Resolves to a return-zero stub in this build.
}

int CResourceFile::Clear() {
    ClearSlot(g_resourceCache[slot]);
    return 1;
}

int CResourceFile::Find(const char* name) {
    ResourceCacheSlot& cache = g_resourceCache[slot];
    for (int i = 0; i < cache.entries.count; ++i) {
        if (!_stricmp(Entry(cache, i).name, name))
            return i;
    }
    sprintf(error, "CResFile::mfFileGetNum - Can't find file <%s> in resource file <%s>",
            name, Header(cache).name);
    return -1;
}

// Both read paths return the declared size for compressed entries. Only
// selector 2 invokes a decoder, and neither compressed fread is checked.
int CResourceFile::ReadToCache(int index) {
    ResourceCacheSlot& cache = g_resourceCache[slot];
    if (index < 0 || index >= cache.entries.count) {
        sprintf(error, "CResFile::mfFileRead - error file number in resource file <%s>", Header(cache).name);
        return 0;
    }
    if (Entry(cache, index).data)
        return Entry(cache, index).loadedSize;
    if (Entry(cache, index).compression) {
        fseek(Header(cache).file, Entry(cache, index).offset, 0);
        int size;
        fread(&size, 1, 4, Header(cache).file);
        Entry(cache, index).data = Allocate(size);
        if (!Entry(cache, index).data) {
            sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    size, Entry(cache, index).name, Header(cache).name);
            return 0;
        }
        unsigned char* compressed = Allocate(Entry(cache, index).storedSize);
        if (!compressed) {
            sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    Entry(cache, index).storedSize, Entry(cache, index).name, Header(cache).name);
            return 0;
        }
        fread(compressed, Entry(cache, index).storedSize - 4, 1, Header(cache).file);
        switch (Entry(cache, index).compression) {
        case 2:
            DecodeResourceLzss(compressed, Entry(cache, index).data, Entry(cache, index).storedSize - 4);
            break;
        }
        g_pMemoryAllocator->Free(compressed);
        Entry(cache, index).loadedSize = size;
        return size;
    }
    Entry(cache, index).data = Allocate(Entry(cache, index).storedSize);
    if (!Entry(cache, index).data) {
        sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                Entry(cache, index).storedSize, Entry(cache, index).name, Header(cache).name);
        return 0;
    }
    fseek(Header(cache).file, Entry(cache, index).offset, 0);
    if (fread(Entry(cache, index).data, 1, Entry(cache, index).storedSize, Header(cache).file)
            != Entry(cache, index).storedSize) {
        sprintf(error, "CResFile::mfFileRead - Error read file <%s> in resource file <%s>",
                Entry(cache, index).name, Header(cache).name);
        return 0;
    }
    Entry(cache, index).loadedSize = Entry(cache, index).storedSize;
    return Entry(cache, index).loadedSize;
}

int CResourceFile::ReadNamedToCache(const char* name) {
    return ReadToCache(Find(name));
}

int CResourceFile::ReadIntoBuffer(int index, void* dest) {
    ResourceCacheSlot& cache = g_resourceCache[slot];
    if (index < 0 || index >= cache.entries.count) {
        sprintf(error, "CResFile::mfFileRead - error file number in resource file <%s>", Header(cache).name);
        return 0;
    }
    if (!dest) {
        sprintf(error, "CResFile::mfFileRead - data is NULL for file <%s> in resource file <%s>",
                Entry(cache, index).name, Header(cache).name);
        return 0;
    }
    if (Entry(cache, index).compression) {
        fseek(Header(cache).file, Entry(cache, index).offset, 0);
        int size;
        fread(&size, 1, 4, Header(cache).file);
        unsigned char* compressed = Allocate(Entry(cache, index).storedSize);
        if (!compressed) {
            sprintf(error, "CResFile::mfFileRead - Can't allocate %i memory for file <%s> in resource file <%s>",
                    Entry(cache, index).storedSize, Entry(cache, index).name, Header(cache).name);
            return 0;
        }
        fread(compressed, Entry(cache, index).storedSize - 4, 1, Header(cache).file);
        switch (Entry(cache, index).compression) {
        case 2:
            DecodeResourceLzss(compressed, (unsigned char*)dest, Entry(cache, index).storedSize - 4);
            break;
        }
        g_pMemoryAllocator->Free(compressed);
        Entry(cache, index).loadedSize = size;
        return size;
    }
    fseek(Header(cache).file, Entry(cache, index).offset, 0);
    if (fread(dest, 1, Entry(cache, index).storedSize, Header(cache).file) != Entry(cache, index).storedSize) {
        sprintf(error, "CResFile::mfFileRead - Error read file <%s> in resource file <%s>",
                Entry(cache, index).name, Header(cache).name);
        return 0;
    }
    Entry(cache, index).loadedSize = Entry(cache, index).storedSize;
    return Entry(cache, index).loadedSize;
}

int CResourceFile::ReadNamedIntoBuffer(const char* name, void* dest) {
    return ReadIntoBuffer(Find(name), dest);
}

void* CResourceFile::GetBuffer(int index) {
    ResourceCacheSlot& cache = g_resourceCache[slot];
    if (index < 0 || index >= cache.entries.count) {
        sprintf(error, "CResFile::mfFileGetBuf - error file number in resource file <%s>", Header(cache).name);
        return 0;
    }
    return Entry(cache, index).data;
}

void* CResourceFile::GetNamedBuffer(const char* name) {
    return GetBuffer(Find(name));
}

enum { LzssWindow = 4096, LzssMaxMatch = 18 };
int g_lzssRead, g_lzssSize;
const unsigned char* g_lzssInput;
unsigned char* g_lzssOutput;
unsigned char g_lzssRing[LzssWindow];

static inline int ReadLzssByte() {
    if (g_lzssRead++ >= g_lzssSize)
        return -1;
    return *g_lzssInput++;
}

void DecodeResourceLzssGlobalState() {
    // The last 18 bytes retain their contents between calls.
    memset(g_lzssRing, ' ', LzssWindow - LzssMaxMatch);
    int cursor = LzssWindow - LzssMaxMatch;
    unsigned flags = 0;
    for (;;) {
        int c;
        if (((flags >>= 1) & 0x100) == 0) {
            if ((c = ReadLzssByte()) == -1)
                break;
            flags = c | 0xff00;
        }
        if (flags & 1) {
            if ((c = ReadLzssByte()) == -1)
                break;
            *g_lzssOutput++ = c;
            g_lzssRing[cursor++] = c;
            cursor &= LzssWindow - 1;
        } else {
            int offset = ReadLzssByte();
            if (offset == -1)
                break;
            int last = ReadLzssByte();
            if (last == -1)
                break;
            offset |= (last & 0xf0) << 4;
            last = (last & 15) + 2;
            for (int i = 0; i <= last; ++i) {
                c = g_lzssRing[(offset + i) & (LzssWindow - 1)];
                *g_lzssOutput++ = c;
                g_lzssRing[cursor++] = c;
                cursor &= LzssWindow - 1;
            }
        }
    }
}

void DecodeResourceLzss(const unsigned char* compressed, unsigned char* dest, int size) {
    g_lzssInput = compressed;
    g_lzssOutput = dest;
    g_lzssSize = size;
    g_lzssRead = 0;
    DecodeResourceLzssGlobalState();
}
