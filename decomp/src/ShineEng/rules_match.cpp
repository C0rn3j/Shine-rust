// Leave the two array cleanups out of line in the nested profile destructor.
#pragma inline_depth(3)
#include "rules_profile.h"
#include "guard.h"
#include "path_host.h"

extern "C" {
extern char g_szScripts_resource_path[];
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
char* __cdecl strcpy(char*, const char*);
struct _iobuf;
long __cdecl FileGetLengthPreservePosition(_iobuf*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*) throw();
__declspec(dllimport) int __cdecl fclose(_iobuf*) throw();
__declspec(dllimport) unsigned __cdecl fread(void*, unsigned, unsigned, _iobuf*);
}
extern CServerRules* g_pRulesBeingParsed;

inline void FreeRuleString(char* text) { EngineFreeIfNonNull(text); }
inline char* AllocateRuleString(unsigned size) { return (char*)AllocateAviObject(size); }

inline void RulePointers::Clear() {
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}
// The profile clears its pairs explicitly, then the member destructor clears
// them again. Keep the two loops distinct for VC6's unwind and inlining choices.
struct LoadVariables : RulePointers {
    ~LoadVariables();
    void ClearPairs();
};

inline void LoadVariables::ClearPairs() {
    for (int i = 0; i < count; ++i) {
        char* value = ((RuleCvarPair*)data)[i].value;
        EngineFreeIfNonNull(value);
        char* key = ((RuleCvarPair*)data)[i].name;
        EngineFreeIfNonNull(key);
    }
    if (data) {
        void* buffer = data;
        if (buffer)
            g_pMemoryAllocator->Free(buffer);
        data = 0;
    }
    count = capacity = 0;
}

inline LoadVariables::~LoadVariables() {
    for (int i = 0; i < count; ++i) {
        char* value = ((RuleCvarPair*)data)[i].value;
        EngineFreeIfNonNull(value);
        char* key = ((RuleCvarPair*)data)[i].name;
        EngineFreeIfNonNull(key);
    }
    Clear();
}

struct LoadProfile {
    char name[64];
    int index;
    LoadVariables vars;
    int tactical;
    ~LoadProfile() { vars.ClearPairs(); }
};

typedef char CheckLoadProfile[sizeof(LoadProfile) == sizeof(CRuleProfile) ? 1 : -1];

void CServerRules::ServerRulesLoadScript() {
    SHINE_GUARD("CServerRules::mfInit") {
        char path[128];
        char* fileName;
        switch (gameType) {
        case RulesCTF:
        case RulesDomination:
        case RulesAssault: fileName = "CTFRules.scr"; break;
        case RulesTeam: fileName = "TeamRules.scr"; break;
        case RulesDeathmatch: fileName = "DMRules.scr"; break;
        case RulesSingle: fileName = "SingleRules.scr"; break;
        default: g_pEngineHost->ErrorFormatted("Unknown server rules %d\n", gameType);
        }
        g_pRulesBeingParsed = this;
        g_pRealShineApp->BuildPath(fileName, g_szScripts_resource_path, path);
        _iobuf* file = fopen(path, "rb");
        if (!file) {
            g_pEngineHost->PrintFormatted(3, "Can't open server rule script file '%s'\n", fileName);
            return;
        }
        unsigned length = FileGetLengthPreservePosition(file);
        char* script = AllocateRuleString(length + 1);
        if (!script) {
            g_pEngineHost->PrintFormatted(3, "Can't allocate buffer for rule script file '%s'\n", fileName);
            return;
        }
        // VC6 keeps the stream on the stack across the allocation.
        if (fread(script, 1, length, *(_iobuf* volatile*)&file) != length) {
            g_pEngineHost->PrintFormatted(3, "Can't load rule script file '%s'\n", fileName);
            FreeRuleString(script);
            fclose(file);
            return;
        }
        script[length] = 0;
        fclose(file);
        strcpy(scriptName, fileName);
        g_pEngineHost->PrintFormatted(4, "    Compile server rule script '%s'\n", scriptName);
        int success = ServerRulesParseScript(script);
        FreeRuleString(script);
        if (!success) {
            for (int i = 0; i < profiles.count; ++i) {
                // VC6 folds this repeated lookup and shares the null register
                // with both array resets. The profile is saved for unwinding.
                LoadProfile* profile = ((LoadProfile**)profiles.data)[i];
                if (profile)
                    profile = ((LoadProfile**)profiles.data)[i];
                delete profile;
            }
            profiles.Clear();
        }
    } SHINE_UNGUARD
}
