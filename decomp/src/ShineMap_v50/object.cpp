#include "../ShineMap/bsp.h"

extern "C" {
extern int strcmp(const char*, const char*);
extern char* DuplicateCompilerString(const char*);
extern void FreeCompilerMemory(void*);
extern double ConvertStringToDouble(const char*);
extern int ScanFormattedString(const char*, const char*, ...);
extern char g_emptyObjectString[];

void SetObjectKeyValue(MapObject* object, const char* key, const char* value) {
    MapKeyValue* pair;
    for (pair = object->pProperties; pair; pair = pair->pNext) {
        if (!strcmp(pair->pKey, key)) {
            FreeCompilerMemory(pair->pValue);
            pair->pValue = DuplicateCompilerString(value);
            return;
        }
    }
    pair = (MapKeyValue*)AllocateCompilerMemory(sizeof(MapKeyValue));
    pair->pNext = object->pProperties;
    object->pProperties = pair;
    pair->pKey = DuplicateCompilerString(key);
    pair->pValue = DuplicateCompilerString(value);
}

char* GetObjectString(MapObject* object, const char* key) {
    for (MapKeyValue* pair = object->pProperties; pair; pair = pair->pNext)
        if (!strcmp(pair->pKey, key)) return pair->pValue;
    return g_emptyObjectString;
}

double GetObjectNumber(MapObject* object, const char* key) {
    return ConvertStringToDouble(GetObjectString(object, key));
}

void GetObjectVector(MapObject* object, const char* key, float* out) {
    char* text = GetObjectString(object, key);
    double x, y, z;
    x = y = z = 0;
    ScanFormattedString(text, "%lf %lf %lf", &x, &y, &z);
    out[0] = x;
    out[1] = y;
    out[2] = z;
}
}
