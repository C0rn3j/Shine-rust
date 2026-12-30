#ifndef SHINE_ENGINE_CONFIG_H
#define SHINE_ENGINE_CONFIG_H

#include "pointer_array.h"

struct ConfigEntry;
struct ConfigArray : CPointerArray {
    ConfigArray() : CPointerArray(64, 64) {}
    virtual void FreeElement(void*);

    ConfigEntry* operator[](int i) {
        if (i >= count)
            Resize(i + 1);
        return (ConfigEntry*)items[i];
    }

    void Append(ConfigEntry* entry) {
        Resize(count + 1);
        items[count - 1] = entry;
    }
};

struct ConfigEntry {
    enum { Section = 1, Key = 2, Comment = 3 };
    char type;
    ConfigArray* comments;
    char* name;
    union {
        ConfigArray* entries;
        unsigned int length;
    };
    char* value;
};

typedef int (__cdecl* ConfigReadLine)(void*, char*, unsigned int);
typedef int (__cdecl* ConfigVisitName)(void*, char*);
typedef int (__cdecl* ConfigVisitKey)(void*, char*, unsigned int, char*);

struct CConfigFile : EngineObjectBase {
    ConfigArray sections;
    char commentChar;
    char filename[131];

    CConfigFile(const char*, char);
    virtual ~CConfigFile();
    int Load(const char*);
    int ParseLines(ConfigReadLine, void*);
    int Save(const char*);
    virtual int LogError(int line, const char* message, int position);
    int ForEachSection(const char*, ConfigVisitName, void*);
    int ForEachKey(const char*, ConfigVisitKey, void*);
    int ForEachComment(const char*, const char*, ConfigVisitName, void*);
    ConfigArray* FindSection(const char*);
    int FindKey(const char*, const char*, char**, unsigned int*);
    int SetBytes(const char*, const char*, const void*, unsigned int);
    int SetString(const char*, const char*, const char*);
    int AddComment(const char*, const char*, const char*);
    void ClearEntry(const char*, const char*);
    const char* GetString(const char*, const char*, const char*);
    float GetFloat(const char*, const char*, float);
    int GetInteger(const char*, const char*, int);
};

typedef char CheckConfigEntry[sizeof(ConfigEntry) == 20 ? 1 : -1];
typedef char CheckConfigFile[sizeof(CConfigFile) == 156 ? 1 : -1];

#endif
