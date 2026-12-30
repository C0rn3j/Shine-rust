#include "config.h"
#include "eng_types.h"
#include "static_arrays.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
void* __cdecl AllocateAviObject(unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
int __cdecl LookupLocalizedNameOverride(void*, char*, unsigned, char*);
}
#pragma intrinsic(strlen, strcpy)

extern CConfigFile* g_pConfigIni;
AppLocalization g_localization;

struct LocalizedString {
    int fields00[2];
    int index;
    char* value;
};

static inline void* ResizeOverrides(void* data, unsigned bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned)"TArray");
}

void AppLocalization::LocalizationStoreStringById(NameHandle name, const char* text) {
    ShineArray& entries = Localization::overrides;
    int oldCount = entries.count;
    if (oldCount - 1 < name.index) {
        entries.count = entries.capacity = name.index + 1;
        entries.data = ResizeOverrides(entries.data, entries.count * sizeof(LocalizedString*));
        while (oldCount < entries.count)
            ((LocalizedString**)entries.data)[oldCount++] = 0;
    }

    LocalizedString* entry = new LocalizedString;
    entry->index = name.index;
    entry->value = (char*)AllocateAviObject(strlen(text) + 1);
    strcpy(entry->value, text);
    ((LocalizedString**)entries.data)[name.index] = entry;
}

void AppLocalization::LocalizationLoadFile(const char* path) {
    CConfigFile* file = new CConfigFile(path, ';');
    const char* language = g_pConfigIni->GetString("Engine", "Language", "English");
    file->ForEachKey(language, LookupLocalizedNameOverride, 0);
    delete file;
}

extern "C" int __cdecl LookupLocalizedNameOverride(void*, char* key, unsigned, char* text) {
    NameHandle name(key, 1);
    LocalizedString* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((LocalizedString**)Localization::overrides.data)[name.index]) != 0) {
        if (_stricmp(text, entry->value)) {
            g_pEngineHost->PrintFormatted(3, "ReAssociate string '%s'\n", name.Text());
            delete entry->value;
            entry->value = (char*)AllocateAviObject(strlen(text) + 1);
            strcpy(entry->value, text);
        }
    } else {
        if (!text) {
            g_pEngineHost->PrintFormatted(4, "Can't find associate string with '%s'\n", key);
            return 0;
        }
        g_localization.LocalizationStoreStringById(name, text);
    }
    return 0;
}

void AppLocalization::LocalizationLoadDefaultFile() {
    LocalizationLoadFile("Strings.ini");
}
