#include "config.h"
#include "eng_types.h"
#include "static_arrays.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
void* __cdecl AllocateAviObject(unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strlen, strcpy)
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}

// The by-value handle has an empty destructor, also used by both unwind paths.
struct NameHandle {
    int index;
    NameHandle(const char*, int);
    ~NameHandle() {}

    const char* Text() const {
        // The interned spelling follows the entry's 12-byte header.
        return ((char**)NameTable::entries.data)[index] + 12;
    }
};

struct ProfileString {
    int index;
    char* value;
};

// The receiver at 103a98f4 uses StringTable's static array at 103a98e8.
struct ProfileStrings : StringTable {
    void AppendStringEntryToTArray103a98e8(NameHandle, const char*);
    void ProfilesLoadFile(const char*);
    void ProfilesLoadDefaultFile();
};

extern "C" ProfileStrings g_profiles;
extern "C" int __cdecl LookupNameTableEntry(void*, char*, unsigned, char*);

static inline void* ResizeProfileEntries(void* data, unsigned bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned)"TArray");
}

// 0x10126480
void ProfileStrings::AppendStringEntryToTArray103a98e8(NameHandle name, const char* text) {
    int oldCount = entries.count;
    if (oldCount - 1 < name.index) {
        entries.count = entries.capacity = name.index + 1;
        entries.data = ResizeProfileEntries(entries.data, entries.count * sizeof(ProfileString*));
        while (oldCount < entries.count)
            ((ProfileString**)entries.data)[oldCount++] = 0;
    }

    ProfileString* entry = new ProfileString;
    entry->index = name.index;
    entry->value = (char*)AllocateAviObject(strlen(text) + 1);
    strcpy(entry->value, text);
    ((ProfileString**)entries.data)[name.index] = entry;
}

// 0x10126570
void ProfileStrings::ProfilesLoadFile(const char* path) {
    CConfigFile* file = new CConfigFile(path, ';');
    file->ForEachKey("Users", LookupNameTableEntry, 0);
    delete file;
}

// 0x10126600
extern "C" int __cdecl LookupNameTableEntry(void*, char* key, unsigned, char* text) {
    NameHandle name(key, 1);
    ProfileString* entry;
    if (name.index < StringTable::entries.count &&
        (entry = ((ProfileString**)StringTable::entries.data)[name.index]) != 0) {
        if (_stricmp(text, entry->value)) {
            g_pEngineHost->PrintFormatted(3, "ReAssociate string '%s'\n", name.Text());
            delete entry->value;
            entry->value = (char*)AllocateAviObject(strlen(text) + 1);
            strcpy(entry->value, text);
        }
    } else {
        g_profiles.AppendStringEntryToTArray103a98e8(name, text);
    }
    return 0;
}

// 0x10126710
void ProfileStrings::ProfilesLoadDefaultFile() {
    ProfilesLoadFile("Profiles.ini");
}
