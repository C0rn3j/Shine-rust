#include "../ShineMap/bsp.h"

extern "C" {
extern MapObject g_aMapObjects[];
extern int g_nMapObjects;
extern int sprintf(char*, const char*, ...);
extern char* strcpy(char*, const char*);
extern char* GetObjectString(MapObject* object, const char* key);
extern void SetObjectKeyValue(MapObject* object, const char* key, const char* value);
extern int CompareStringsPrefixNoCase(const char*, const char*, int);
extern int CompareStringsIgnoreCase(const char*, const char*);
extern void AbortCompiler(const char*, ...);

void AssignInlineModelKeys() {
    int model = 1;
    for (int i = 1; i < g_nMapObjects; i++) {
        MapObject* object = &g_aMapObjects[i];
        if (!object->pBrushes && !object->pPatches) continue;
        char value[10];
        sprintf(value, "*%i", model);
        model++;
        SetObjectKeyValue(object, "model", value);
    }
}

void AssignSwitchedLightStyles() {
    char names[223][64];
    int count = 0;
    for (int i = 1; i < g_nMapObjects; i++) {
        MapObject* object = &g_aMapObjects[i];
        char* classname = GetObjectString(object, "classname");
        if (CompareStringsPrefixNoCase(classname, "light", 5)) continue;
        char* target = GetObjectString(object, "targetname");
        if (!*target) continue;
        for (int j = 0; j < count; j++) {
            if (!CompareStringsIgnoreCase(names[j], target)) break;
        }
        if (j == count) {
            if (count == 223) AbortCompiler("stylenum == MAX_SWITCHED_LIGHTS");
            strcpy(names[j], target);
            count++;
        }
        char value[10];
        sprintf(value, "%i", j + 32);
        SetObjectKeyValue(object, "style", value);
    }
}
}
