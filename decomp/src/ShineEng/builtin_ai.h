#ifndef SHINE_BUILTIN_AI_H
#define SHINE_BUILTIN_AI_H

// Script procedures have different calling signatures. Lookup compares
// the name as well as the hash, which is populated lazily.
struct BuiltInAIProcedureEntry {
    char* name;
    void* callback;
    short hash;
};
typedef char CheckBuiltInAIProcedure[sizeof(BuiltInAIProcedureEntry) == 12 ? 1 : -1];
extern BuiltInAIProcedureEntry g_aBuiltInAIProcedureTable[153];
extern BuiltInAIProcedureEntry* g_idealProcedureCache[256];
extern "C" float g_aFastRandTable256[256];

#endif
