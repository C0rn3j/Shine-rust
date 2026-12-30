#include "rules_profile.h"
#include "guard.h"
#include "console_variables.h"
#include "path_host.h"
#include "network_schedule.h"
#include "entity_client.h"

struct ScriptToken {
    int id;
    const char* name;
};

extern "C" {
extern NetworkCvar g_cvar_FragLimit, g_cvar_TimeLimit, g_cvar_bot_damage_factor;
extern char g_szModels_resource_path[], g_szEmptyString[];
extern int g_nServer_max_clients;
struct CClient;
struct CServer;
extern CClient* g_pServer_clients;
extern float g_flServer_game_time, g_flMatch_start_time;
void __cdecl ServerBroadcastFormattedPrint(CServer*, int, int, const char*, ...);
void __cdecl PathCopyWithoutExtensionUnbounded(const char*, char*);
void __cdecl PathAppendDefaultExtensionUnbounded(char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
extern NetworkCvar g_cvar_sv_GameType, g_cvar_sv_RuleProfile, g_cvar_sv_RuleTask;
extern NetworkCvar g_cvar_sv_RuleTaskNum, g_cvar_sv_RuleModGame;
extern NetworkCvar g_cvar_sv_ScoreBlue, g_cvar_sv_ScoreRed, g_cvar_sv_DomStat, g_cvar_sv_DomPoints;
extern NetworkCvar g_cvar_g_allowPowerups, g_cvar_g_dropableItems, g_cvar_g_fallingDamage;
extern NetworkCvar g_cvar_g_forceRespawn, g_cvar_g_friendlyFire, g_cvar_g_sameMap, g_cvar_g_weaponsStay;
extern NetworkCvar g_cvar_usedefaultMGMsounds, g_cvar_DefaultDoorRunSound, g_cvar_DefaultDoorStartSound;
extern NetworkCvar g_cvar_DefaultDoorStopSound, g_cvar_DefaultDoorStaiSound, g_cvar_DefaultDoorBlockSound;
extern char g_szScripts_resource_path[];
void __cdecl StatusPrintToLocalConsole(char*, ...);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*) throw();
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
struct _iobuf;
long __cdecl FileGetLengthPreservePosition(_iobuf*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*) throw();
__declspec(dllimport) int __cdecl fclose(_iobuf*) throw();
__declspec(dllimport) unsigned __cdecl fread(void*, unsigned, unsigned, _iobuf*);
}

extern CNet g_networkMessages;
void SetupIntermissionCameraView();
void RespawnPlayerAtIntermissionCamera(CClient*);
extern const char* g_scriptWhitespace;
ScriptToken g_ruleTokens[] = {
    {1, ".StartScript"}, {2, ".EndScript"}, {3, ".Profile"}, {6, ".Task"},
    {5, ".ModGame"}, {4, "Version"}, {0, 0}
};
ScriptToken g_profileTokens[] = {{1, "ModGame"}, {2, "Vars"}, {0, 0}};
ScriptToken g_taskTokens[] = {
    {1, "Description"}, {2, "DescHistoric"}, {7, "TaskType"}, {8, "Map"},
    {10, "DescMap"}, {5, "BotMedium"}, {4, "BotEasy"}, {6, "BotHard"},
    {3, "WinText"}, {9, "Profile"}, {0, 0}
};
ScriptToken g_mapsLoopEntryTokens[] = {
    {1, "Map"}, {2, "Bot"}, {3, "Vars"}, {4, "GameType"}, {5, "Profile"}, {0, 0}
};
ScriptToken g_mapsLoopTokens[] = {{1, "Map"}, {0, 0}};
extern char g_ruleParseKey[];
extern CServerRules* g_pRulesBeingParsed;
void ScriptSkipWhitespaceAndChars(char**, const char*);
void ScriptSkipComments(char**);
char* ScriptExtractDelimitedText(char**, char, char);
char* ScriptExtractAssignmentValue(char**);
int ScriptReadNamedToken(char**, ScriptToken*, char**, char**);
float ParseFloatFromString(const char*);
void ResetDominationControlPoints();
void ResetGameModeFlagGlobals();
void GameRulesApplyConsoleVariablePairs(RulePairs*);

inline char* RuleString(NetworkCvar& variable) { return variable.stringValue; }
inline void FreeRuleString(char* text) { EngineFreeIfNonNull(text); }
inline char* AllocateRuleString(unsigned size) { return (char*)AllocateAviObject(size); }

int RuleParseKeyValue(char** cursor, char** key, char** value) {
    ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
    ScriptSkipComments(cursor);
    if (!**cursor)
        return -2;
    g_ruleParseKey[0] = 0;
    for (int i = 0; (*cursor)[i]; ++i) {
        if ((*cursor)[i] == ' ' || (*cursor)[i] == '=') {
            strncpy(g_ruleParseKey, *cursor, i);
            g_ruleParseKey[i] = 0;
            break;
        }
    }
    if (!*g_ruleParseKey)
        return 0;
    *key = g_ruleParseKey;
    *cursor += strlen(g_ruleParseKey);
    ScriptSkipWhitespaceAndChars(cursor, g_scriptWhitespace);
    if (**cursor == '=') {
        *value = ScriptExtractAssignmentValue(cursor);
    } else {
        *value = ScriptExtractDelimitedText(cursor, '(', ')');
        if (!*value)
            *value = ScriptExtractDelimitedText(cursor, '{', '}');
    }
    return 1;
}

inline void* RuleAllocateTagged(unsigned size, const char* tag) {
    if (!size)
        return 0;
    return g_pMemoryAllocator->Allocate(size, (unsigned)tag);
}

inline void* CRuleProfile::operator new(unsigned size) {
    void* p = RuleAllocateTagged(size, "new CRuleProfile");
    memset(p, 0, size);
    return p;
}

inline void* CServerRules::operator new(unsigned size) {
    void* p = RuleAllocateTagged(size, "new CServerRules");
    memset(p, 0, size);
    return p;
}

inline void* CRuleTask::operator new(unsigned size) {
    void* p = RuleAllocateTagged(size, "new CRuleTask");
    memset(p, 0, size);
    return p;
}

inline void RulePointers::Extend(int n) {
    count += n;
    if (count > capacity) {
        capacity = count + (count >> 2) + 32;
        void* old = data;
        unsigned size = capacity * sizeof(void*);
        data = g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
    }
}

inline void RulePointers::AppendPointer(void* item) {
    int i = count;
    Extend(1);
    ((void**)data)[i] = item;
}

inline void RulePointers::Clear() {
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}

inline CRuleProfile::CRuleProfile(char* text, int number) {
    strcpy(name, text);
    index = number;
}

inline CRuleTask::CRuleTask(char* text, int number) {
    strcpy(name, text);
    index = number;
    description = 0;
    historicDescription = 0;
    winText = 0;
    type = 0;
}

inline CServerRules::CServerRules(int mode) {
    gameType = mode;
    flags = 0;
    profiles.AppendPointer(new CRuleProfile("Custom", 0));
}

void RuleServer::InitializeServerRuleSets() {
    SHINE_GUARD("CServer::mfInitRules") {
        g_cvar_sv_GameType.ConsoleVariableRegister();
        g_cvar_sv_RuleProfile.ConsoleVariableRegister();
        g_cvar_sv_RuleTask.ConsoleVariableRegister();
        g_cvar_sv_RuleTaskNum.ConsoleVariableRegister();
        g_cvar_sv_RuleModGame.ConsoleVariableRegister();
        g_cvar_sv_ScoreBlue.ConsoleVariableRegister();
        g_cvar_sv_ScoreRed.ConsoleVariableRegister();
        g_cvar_sv_DomStat.ConsoleVariableRegister();
        g_cvar_sv_DomPoints.ConsoleVariableRegister();
        g_cvar_g_allowPowerups.ConsoleVariableRegister();
        g_cvar_g_dropableItems.ConsoleVariableRegister();
        g_cvar_g_fallingDamage.ConsoleVariableRegister();
        g_cvar_g_forceRespawn.ConsoleVariableRegister();
        g_cvar_g_friendlyFire.ConsoleVariableRegister();
        g_cvar_g_sameMap.ConsoleVariableRegister();
        g_cvar_g_weaponsStay.ConsoleVariableRegister();
        g_cvar_usedefaultMGMsounds.ConsoleVariableRegister();
        g_cvar_DefaultDoorRunSound.ConsoleVariableRegister();
        g_cvar_DefaultDoorStartSound.ConsoleVariableRegister();
        g_cvar_DefaultDoorStopSound.ConsoleVariableRegister();
        g_cvar_DefaultDoorStaiSound.ConsoleVariableRegister();
        g_cvar_DefaultDoorBlockSound.ConsoleVariableRegister();
        state.deathmatch = new CServerRules(RulesDeathmatch);
        state.deathmatch->ServerRulesLoadScript();
        state.ctf = new CServerRules(RulesCTF);
        state.ctf->ServerRulesLoadScript();
        state.single = new CServerRules(RulesSingle);
        state.single->ServerRulesLoadScript();
        state.team = new CServerRules(RulesTeam);
        state.team->ServerRulesLoadScript();
        state.domination = new CServerRules(RulesDomination);
        state.domination->ServerRulesLoadScript();
        state.assault = new CServerRules(RulesAssault);
        state.assault->ServerRulesLoadScript();
    } SHINE_UNGUARD
}

int ServerGameServices::GameRulesGetCurrentType() {
    CServerRules* rules = ((RuleServer*)this)->state.active;
    if (!rules)
        return RulesNone;
    return rules->gameType;
}

void RuleServer::GameRulesSelectGameTypeAndTask() {
    if (!_stricmp(RuleString(g_cvar_sv_GameType), "Deathmatch") ||
        !_stricmp(RuleString(g_cvar_sv_GameType), "DM")) {
        StatusPrintToLocalConsole("Set \\b255/140/140|DM\\b255/255/255| server rules\n");
        state.active = state.deathmatch;
    } else if (!_stricmp(RuleString(g_cvar_sv_GameType), "CTF")) {
        StatusPrintToLocalConsole("Set \\b255/140/140|CTF\\b255/255/255| server rules\n");
        state.active = state.ctf;
    } else if (!_stricmp(RuleString(g_cvar_sv_GameType), "Domination")) {
        StatusPrintToLocalConsole("Set \\b255/140/140|Domination\\b255/255/255| server rules\n");
        ResetDominationControlPoints();
        state.active = state.domination;
    } else if (!_stricmp(RuleString(g_cvar_sv_GameType), "Assault")) {
        StatusPrintToLocalConsole("Set \\b255/140/140|Assault\\b255/255/255| server rules\n");
        ResetGameModeFlagGlobals();
        state.active = state.assault;
    } else if (!_strnicmp(RuleString(g_cvar_sv_GameType), "Team", 4)) {
        StatusPrintToLocalConsole("Set \\b255/140/140|Team DM\\b255/255/255| server rules\n");
        state.active = state.team;
    } else {
        StatusPrintToLocalConsole("Set \\b255/140/140|Single Player\\b255/255/255| server rules\n");
        state.active = state.single;
    }
    g_cvar_sv_ScoreBlue.ConsoleVariableSetStringValue("0");
    g_cvar_sv_ScoreRed.ConsoleVariableSetStringValue("0");
    if (_stricmp(RuleString(g_cvar_sv_RuleTask), "None") && *RuleString(g_cvar_sv_RuleTask))
        state.active->GameRulesSelectTaskByName(RuleString(g_cvar_sv_RuleTask));
    else
        state.active->GameRulesSelectTaskByIndex(g_cvar_sv_RuleTaskNum.integerValue);
}

void RuleServer::GameRulesApplyProfileAndAnnounceMode() {
    state.active->GameRulesSelectProfile(g_cvar_sv_RuleProfile.stringValue);
    if (state.active->task && state.active->task->description)
        state.taskState = 1;
    else
        state.taskState = 0;
    if (state.active->settings->tactical == 1) {
        g_cvar_sv_RuleModGame.ConsoleVariableSetStringValue("Tactical");
        g_pEngineHost->PrintFormatted(5, "Set \\b140/140/255|Tactical\\b255/255/255| mode\n");
    } else {
        g_cvar_sv_RuleModGame.ConsoleVariableSetStringValue("Arcade");
        g_pEngineHost->PrintFormatted(5, "Set \\b140/255/140|Arcade\\b255/255/255| mode\n");
    }
}

void CServerRules::GameRulesSetCustomArcadeOrTactical() {
    StatusPrintToLocalConsole("Current GameMode: %s\n", RuleString(g_cvar_sv_RuleModGame));
    if (!_stricmp(RuleString(g_cvar_sv_RuleModGame), "Arcade"))
        settings->tactical = 0;
    else
        settings->tactical = 1;
}

CRuleProfile* CServerRules::ServerRulesFindProfile(char* name) {
    for (int i = 0; i < profiles.count; ++i) {
        CRuleProfile* profile = ((CRuleProfile**)profiles.data)[i];
        if (profile && !_stricmp(name, profile->name))
            return ((CRuleProfile**)profiles.data)[i];
    }
    return 0;
}

void CServerRules::GameRulesSelectProfile(char* name) {
    settings = 0;
    // The original requires a non-null name. Only the search initializes i;
    // the final _stricmp is unconditional.
    int i;
    if (name) {
        RulePointers* list = task && task->profiles.count ? &task->profiles : &profiles;
        for (i = 0; i < list->count; ++i) {
            CRuleProfile* profile = ((CRuleProfile**)list->data)[i];
            if (!_stricmp(profile->name, name)) {
                settings = profile;
                break;
            }
        }
    }
    if (!settings) {
        if (!i && !*(CRuleProfile**)profiles.data) {
            CRuleProfile* custom = new CRuleProfile("Custom", 0);
            profiles.AppendPointer(custom);
        }
        settings = *(CRuleProfile**)profiles.data;
    }
    if (!_stricmp(name, "Custom"))
        GameRulesSetCustomArcadeOrTactical();
    GameRulesApplyConsoleVariablePairs(&modeVars[settings->tactical]);
    GameRulesApplyConsoleVariablePairs(&settings->vars);
}

void CServerRules::GameRulesSelectTaskByName(char* name) {
    task = 0;
    if (name && *name) {
        for (int i = 0; i < tasks.count; ++i) {
            CRuleTask* current = ((CRuleTask**)tasks.data)[i];
            if (!_stricmp(current->name, name)) {
                task = current;
                break;
            }
        }
    }
}

void CServerRules::GameRulesSelectTaskByIndex(int i) {
    if (i >= 0 && i < tasks.count)
        task = ((CRuleTask**)tasks.data)[i];
    else
        task = 0;
    if (task) {
        StatusPrintToLocalConsole("Current Task: %s\n", task->name);
        if (task->type == RulesDeathmatch)
            g_pServer_game_rules->gameType = RulesDeathmatch;
        else if (task->type == RulesTeam)
            g_pServer_game_rules->gameType = RulesTeam;
        else if (task->type == RulesCTF)
            g_pServer_game_rules->gameType = RulesCTF;
        else if (task->type == RulesDomination) {
            g_pServer_game_rules->gameType = RulesDomination;
            ResetDominationControlPoints();
        } else if (task->type == RulesAssault) {
            g_pServer_game_rules->gameType = RulesAssault;
            ResetGameModeFlagGlobals();
        }
    }
}

inline void RulePairs::GameRulesFreeConsoleVariablePairs() {
    for (int i = 0; i < count; ++i) {
        FreeRuleString((*this)[i].value);
        FreeRuleString((*this)[i].name);
    }
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}

inline CRuleProfile::~CRuleProfile() {
    vars.GameRulesFreeConsoleVariablePairs();
}

void RuleParseStringPairs(char* script, RulePairs* vars) {
    SHINE_GUARD("CServerRules::mfCompileVarsPak") {
        vars->GameRulesFreeConsoleVariablePairs();
        RuleCvarPair pair;
        char *name, *value;
        while (RuleParseKeyValue(&script, &name, &value) >= 0) {
            if (!name)
                continue;
            pair.name = AllocateRuleString(strlen(name) + 1);
            strcpy(pair.name, name);
            pair.value = AllocateRuleString(strlen(value) + 1);
            strcpy(pair.value, value);
            int i = vars->count++;
            if (vars->count > vars->capacity) {
                vars->capacity = vars->count + (vars->count >> 2) + 32;
                void* old = vars->data;
                unsigned size = vars->capacity * sizeof(pair);
                vars->data = g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
            }
            (*vars)[i] = pair;
        }
    } SHINE_UNGUARD
}

void CServerRules::ServerRulesParseModeStringPairs(int tactical, char* script) {
    SHINE_GUARD("CServerRules::mfCompileModGame") {
        RulePairs* vars = &modeVars[tactical];
        RuleParseStringPairs(script, vars);
    } SHINE_UNGUARD
}

void GameRulesApplyConsoleVariablePairs(RulePairs* vars) {
    SHINE_GUARD("CServerRules::mfSetVarsPak") {
        for (int i = 0; i < vars->count; ++i)
            ConsoleVariableSetStringByName((*vars)[i].name, (*vars)[i].value);
    } SHINE_UNGUARD
}

int CRuleProfile::RuleProfileParse(char* script) {
    SHINE_GUARD("CRuleProfile::mfCompile") {
        char *name, *value;
        int token;
        while ((token = ScriptReadNamedToken(&script, g_profileTokens, &name, &value)) >= 0) {
            switch (token) {
            case 1:
                if (!_stricmp(value, "Arcade"))
                    tactical = 0;
                else
                    tactical = 1;
                break;
            case 2:
                RuleParseStringPairs(value, &vars);
                break;
            }
        }
        return 1;
    } SHINE_UNGUARD
}

CRuleTask::~CRuleTask() {
    for (int i = 0; i < easy.count; ++i)
        FreeRuleString(((char**)easy.data)[i]);
    easy.Clear();
    for (i = 0; i < medium.count; ++i)
        FreeRuleString(((char**)medium.data)[i]);
    medium.Clear();
    for (i = 0; i < hard.count; ++i)
        FreeRuleString(((char**)hard.data)[i]);
    hard.Clear();
    if (description) {
        FreeRuleString(description);
        description = 0;
    }
    if (historicDescription) {
        FreeRuleString(historicDescription);
        historicDescription = 0;
    }
    if (winText) {
        FreeRuleString(winText);
        winText = 0;
    }
    profiles.Clear();
}

int CServerRules::ServerRulesParseScript(char* script) {
    SHINE_GUARD("CServerRules::mfCompile") {
        int started = 0;
        char *name, *value;
        while (1) {
            int token = ScriptReadNamedToken(&script, g_ruleTokens, &name, &value);
            if (token < 0)
                return token;
            if (!started && token != 1)
                continue;
            switch (token) {
            case 1:
                started = 1;
                break;
            case 2:
                return 1;
            case 4: {
                float version = ParseFloatFromString(value);
                if (version != 1.0) {
                    // The original call supplies only the script name.
                    g_pEngineHost->PrintFormatted(3, "Rule Script '%s' version (%f) must be %f\n", scriptName);
                    return 0;
                }
                break;
            }
            case 3: {
                if (!name || !*name) {
                    g_pEngineHost->PrintFormatted(3, "Missing Profile name in rule script '%s'\n", scriptName);
                    return 0;
                }
                CRuleProfile* profile = new CRuleProfile(name, profiles.Count());
                if (profile->RuleProfileParse(value))
                    profiles.AppendPointer(profile);
                else
                    delete profile;
                break;
            }
            case 6: {
                if (!name || !*name) {
                    g_pEngineHost->PrintFormatted(3, "Missing Task name in rule script '%s'\n", scriptName);
                    return 0;
                }
                CRuleTask* item = new CRuleTask(name, tasks.Count());
                if (item->RuleTaskParse(value))
                    tasks.AppendPointer(item);
                else
                    delete item;
                break;
            }
            case 5: {
                if (!name || !*name) {
                    g_pEngineHost->PrintFormatted(3, "Missing ModGame name in rule script '%s'\n", scriptName);
                    return 0;
                }
                int tactical = _stricmp(name, "Arcade") != 0;
                if (!value || !*value) {
                    g_pEngineHost->PrintFormatted(3, "Missing ModGame name in rule script '%s'\n", scriptName);
                    return 0;
                }
                ServerRulesParseModeStringPairs(tactical, value);
                break;
            }
            }
        }
    } SHINE_UNGUARD
}

// The three text tokens have separate diagnostics and share the same ownership rules.
#define LOAD_TASK_TEXT(field, label, allocationLabel)                           \
    g_pRealShineApp->BuildPath(text, g_szScripts_resource_path, path);         \
    file = fopen(path, "rb");                                                  \
    if (!file) {                                                              \
        g_pEngineHost->PrintFormatted(3, "Can't open Task's '%s' " label " '%s'\n", name, text); \
        break;                                                                \
    }                                                                         \
    length = FileGetLengthPreservePosition(file);                              \
    buffer = AllocateRuleString(length + 1);                                   \
    if (!buffer) {                                                            \
        g_pEngineHost->PrintFormatted(3, "Can't allocate buffer for task's '%s' " allocationLabel " '%s'\n", name, text); \
        fclose(file);                                                         \
        break;                                                                \
    }                                                                         \
    if (fread(buffer, 1, length, file) != length) {                            \
        g_pEngineHost->PrintFormatted(3, "Can't load task's '%s' " label " '%s'\n", name, text); \
        FreeRuleString(buffer);                                               \
        fclose(file);                                                         \
        break;                                                                \
    }                                                                         \
    buffer[length] = 0;                                                       \
    fclose(file);                                                             \
    field = buffer

int CRuleTask::RuleTaskParse(char* script) {
    SHINE_GUARD("CRuleTask::mfCompile") {
        char path[256];
        char *key, *value;
        int token;
        while ((token = ScriptReadNamedToken(&script, g_taskTokens, &key, &value)) >= 0) {
            char* text = 0;
            if (key)
                text = key;
            else if (value)
                text = value;
            _iobuf* file;
            unsigned length;
            char* buffer;
            switch (token) {
            case 1:
                LOAD_TASK_TEXT(description, "description", "description");
                break;
            case 2:
                LOAD_TASK_TEXT(historicDescription, "historic description", "description");
                break;
            case 3:
                LOAD_TASK_TEXT(winText, "win text", "win text");
                break;
            case 4:
                if (text && *text) {
                    buffer = AllocateRuleString(strlen(text) + 1);
                    strcpy(buffer, text);
                    easy.AppendPointer(buffer);
                } else
                    g_pEngineHost->PrintFormatted(3, "Missing BotEasy parameter for RuleTask '%s'", name);
                break;
            case 5:
                if (text && *text) {
                    buffer = AllocateRuleString(strlen(text) + 1);
                    strcpy(buffer, text);
                    medium.AppendPointer(buffer);
                } else
                    g_pEngineHost->PrintFormatted(3, "Missing BotMedium parameter for RuleTask '%s'", name);
                break;
            case 6:
                if (text && *text) {
                    buffer = AllocateRuleString(strlen(text) + 1);
                    strcpy(buffer, text);
                    hard.AppendPointer(buffer);
                } else
                    g_pEngineHost->PrintFormatted(3, "Missing BotHard parameter for RuleTask '%s'", name);
                break;
            case 7:
                if (!text || !*text)
                    g_pEngineHost->PrintFormatted(3, "Missing TaskType parameter for RuleTask '%s'", name);
                else if (!_stricmp(text, "Deathmatch") || !_stricmp(text, "DM"))
                    type = RulesDeathmatch;
                else if (!_strnicmp(text, "Team", 4) || !_stricmp(text, "TDM"))
                    type = RulesTeam;
                else if (!_strnicmp(text, "CTF", 4))
                    type = RulesCTF;
                else if (!_stricmp(text, "Domination"))
                    type = RulesDomination;
                else if (!_stricmp(text, "Assault"))
                    type = RulesAssault;
                else if (!_stricmp(text, "ProtectRules"))
                    type = 1;
                else if (!_stricmp(text, "FragsFromPlace"))
                    type = 7;
                else if (!_stricmp(text, "FragToFlag"))
                    type = 8;
                else if (!_stricmp(text, "BotSniper"))
                    type = 9;
                else if (!_stricmp(text, "ProtectFriend"))
                    type = 10;
                else
                    g_pEngineHost->PrintFormatted(3, "Unknown TaskType '%s' for RuleTask '%s'", text, name);
                break;
            case 8:
                if (text && *text)
                    strcpy(map, text);
                else
                    g_pEngineHost->PrintFormatted(3, "Empty Map for RuleTask '%s'\n", name);
                break;
            case 10:
                if (text && *text)
                    strcpy(mapDescription, text);
                else
                    g_pEngineHost->PrintFormatted(3, "Missing Map's Name for RuleTask '%s'\n", name);
                break;
            case 9:
                if (text && *text) {
                    CRuleProfile* profile = g_pRulesBeingParsed->ServerRulesFindProfile(text);
                    if (!profile)
                        g_pEngineHost->PrintFormatted(3, "Can't find profile '%s' for RuleTask '%s'\n", text, name);
                    else
                        profiles.AppendPointer(profile);
                } else
                    g_pEngineHost->PrintFormatted(3, "Missing Profile parameter for RuleTask '%s'\n", name);
                break;
            }
        }
        return 1;
    } SHINE_UNGUARD
}
#undef LOAD_TASK_TEXT

inline void* SMapsLoop::operator new(unsigned size) {
    void* p = RuleAllocateTagged(size, "new SMapsLoop");
    memset(p, 0, size);
    return p;
}

int GameRulesParseMapsLoopEntry(char*, SMapsLoop*, char*);

void RuleServer::GameRulesLoadMapsLoopScript(char* name) {
    GameRulesClearMapsLoop();
    char path[128];
    g_pRealShineApp->BuildPath(name, g_szModels_resource_path, path);
    PathCopyWithoutExtensionUnbounded(path, path);
    PathAppendDefaultExtensionUnbounded(path, ".txt");
    _iobuf* file = fopen(path, "rb");
    if (!file) {
        g_pEngineHost->PrintFormatted(3, "Can't open MapsLoop script file '%s'\n", path);
        g_pRealShineApp->BuildPath(name, g_szScripts_resource_path, path);
        PathCopyWithoutExtensionUnbounded(path, path);
        PathAppendDefaultExtensionUnbounded(path, ".txt");
        file = fopen(path, "rb");
        if (!file) {
            g_pEngineHost->PrintFormatted(3, "Can't open MapsLoop script file '%s'\n", path);
            return;
        }
    }
    g_pEngineHost->PrintFormatted(5, "Compiling MapsLoop script file '%s'\n", path);
    unsigned length = FileGetLengthPreservePosition(file);
    char* script = (char*)AllocateAviObject(length + 1);
    char* buffer = script;
    if (!script) {
        g_pEngineHost->PrintFormatted(3, "Can't allocate buffer for MapsLoop script file '%s'\n", name);
        fclose(file);
        return;
    }
    if (fread(script, 1, length, file) != length) {
        g_pEngineHost->PrintFormatted(3, "Can't load MapsLoop script file '%s'\n", name);
        EngineFreeIfNonNull(script);
        fclose(file);
        return;
    }
    script[length] = 0;
    fclose(file);
    char *key, *value;
    int token;
    while ((token = ScriptReadNamedToken(&script, g_mapsLoopTokens, &key, &value)) >= 0) {
        switch (token) {
        case 1: {
            SMapsLoop* entry = new SMapsLoop;
            if (GameRulesParseMapsLoopEntry(value, entry, name))
                state.maps.AppendPointer(entry);
            break;
        }
        }
    }
    EngineFreeIfNonNull(buffer);
}

int GameRulesParseMapsLoopEntry(char* script, SMapsLoop* entry, char* name) {
    strcpy(entry->profile, "Arcade");
    strcpy(entry->gameType, "DM");
    char *key, *value;
    int token;
    while ((token = ScriptReadNamedToken(&script, g_mapsLoopEntryTokens, &key, &value)) >= 0) {
        char* text = 0;
        if (key)
            text = key;
        else if (value)
            text = value;
        switch (token) {
        case 1:
            if (!text || !*text) {
                g_pEngineHost->PrintFormatted(3, "Missing Map parameter for MapsLoop '%s'\n", name);
                return 0;
            }
            strncpy(entry->map, text, 63);
            break;
        case 2: {
            if (!text || !*text) {
                g_pEngineHost->PrintFormatted(3, "Missing Bot parameter for MapsLoop '%s'\n", name);
                return 0;
            }
            char* bot = AllocateRuleString(strlen(text) + 1);
            strcpy(bot, text);
            entry->bots.AppendPointer(bot);
            break;
        }
        case 3:
            if (!text || !*text) {
                g_pEngineHost->PrintFormatted(3, "Missing Vars parameter for MapsLoop '%s'\n", name);
                return 0;
            }
            RuleParseStringPairs(value, &entry->vars);
            break;
        case 4:
            if (!text || !*text) {
                g_pEngineHost->PrintFormatted(3, "Missing GameType parameter for MapsLoop '%s'\n", name);
                return 0;
            }
            strncpy(entry->gameType, text, 63);
            break;
        case 5:
            if (!text || !*text) {
                g_pEngineHost->PrintFormatted(3, "Missing Profile parameter for MapsLoop '%s'\n", name);
                return 0;
            }
            strncpy(entry->profile, text, 63);
            break;
        }
    }
    return 1;
}

char* RuleServer::GameRulesApplyCurrentMapsLoopEntry() {
    if (!state.maps.count)
        return 0;
    g_cvar_FragLimit.ConsoleVariableSetStringValue("0.0");
    g_cvar_TimeLimit.ConsoleVariableSetStringValue("0.0");
    g_cvar_sv_DomStat.ConsoleVariableSetStringValue("0.0");
    g_cvar_sv_DomPoints.ConsoleVariableSetStringValue("0.0");
    if (state.mapIndex < 0 || state.mapIndex >= state.maps.count)
        state.mapIndex = 0;
    SMapsLoop* entry = ((SMapsLoop**)state.maps.data)[state.mapIndex];
    GameRulesApplyConsoleVariablePairs(&entry->vars);
    g_cvar_bot_damage_factor.ConsoleVariableSetStringValue("1.0");
    g_cvar_sv_GameType.ConsoleVariableSetStringValue(entry->gameType);
    g_cvar_sv_RuleProfile.ConsoleVariableSetStringValue(entry->profile);
    g_cvar_sv_RuleTask.ConsoleVariableSetStringValue("None");
    g_cvar_sv_RuleTaskNum.ConsoleVariableSetStringValue("0");
    GameRulesSelectGameTypeAndTask();
    for (int i = 0; i < entry->bots.count; ++i) {
        char command[256];
        sprintf(command, "bot %s\n", ((char**)entry->bots.data)[i]);
        g_commandBuffer.CommandBufferAppendText(command);
    }
    return entry->map;
}

void RuleServer::GameRulesClearMapsLoop() {
    state.mapIndex = -1;
    for (int i = 0; i < state.maps.Count(); ++i)
        delete ((SMapsLoop**)state.maps.data)[i];
    state.maps.Clear();
}

SMapsLoop::~SMapsLoop() {
    for (int i = 0; i < bots.count; ++i)
        FreeRuleString(((char**)bots.data)[i]);
    bots.Clear();
    vars.GameRulesFreeConsoleVariablePairs();
}

void RuleServer::GameRulesFinishIntermission() {
    intermissionTime = 0;
    CRuleTask* task = state.active->task;
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (!client->state || !client->active)
            continue;
        client->playerState->intermissionReady = 0;
        g_flMatch_start_time = g_flServer_game_time;
        if (task) {
            ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
            g_networkMessages.NetworkMessageWriteByte(msg, 22);
            g_networkMessages.NetworkMessageWriteString(msg, g_szEmptyString);
            if (state.result)
                g_networkMessages.NetworkMessageWrite16Bits(msg, 16);
            else
                g_networkMessages.NetworkMessageWrite16Bits(msg, 32);
        } else {
            ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
            g_networkMessages.NetworkMessageWriteByte(msg, 22);
            g_networkMessages.NetworkMessageWriteString(msg, g_szEmptyString);
            g_networkMessages.NetworkMessageWrite16Bits(msg, 257);
        }
    }
    if (!task)
        g_commandBuffer.CommandBufferAppendText("nextmap\n");
}

void RuleServer::GameRulesBeginMatchEndAnnouncement(int outcome, char* format, ...) {
    if (queuedTime)
        return;
    state.result = outcome;
    queuedTime = time;
    char message[2048];
    vsprintf(message, format, (char*)(&format + 1));
    if (state.endMessage)
        FreeRuleString(state.endMessage);
    state.endMessage = AllocateRuleString(strlen(message) + 1);
    strcpy(state.endMessage, message);
    ServerBroadcastFormattedPrint((CServer*)this, 1, 5, message);
}

void RuleServer::GameRulesUpdateIntermissionReadiness() {
    if (!state.active)
        return;
    int players = 0, ready, waiting, mask;
    CClient* client;
    if (state.active->gameType == RulesSingle) {
        if (exitTime == 0)
            exitTime = time;
        ready = 0;
        client = g_pServer_clients;
        for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
            if (client->state && client->active) {
                ++players;
                if (client->playerState->intermissionReady)
                    ++ready;
            }
        }
        if (ready || time > exitTime + 10 || !players)
            GameRulesFinishIntermission();
        return;
    }
    ready = 0;
    waiting = 0;
    mask = 0;
    client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (client->state && client->active) {
            ++players;
            if (client->playerState->intermissionReady) {
                ++ready;
                if (i < 32)
                    mask |= 1 << i;
            } else
                ++waiting;
        }
    }
    client = g_pServer_clients;
    for (i = 0; i < g_nServer_max_clients; ++i, ++client)
        if (client->state && client->active)
            client->playerState->stats[9] = (short)mask;
    if (time < intermissionTime + 7 && players)
        return;
    if (!ready && players) {
        readyToExit = 0;
        return;
    }
    if (waiting && players) {
        if (!readyToExit) {
            readyToExit = 1;
            exitTime = time;
        }
        if (time < exitTime + 10)
            return;
    }
    GameRulesFinishIntermission();
}

void RuleServer::GameRulesStartIntermission() {
    if (intermissionTime)
        return;
    intermissionTime = time;
    SetupIntermissionCameraView();
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client)
        if (client->state && client->active)
            RespawnPlayerAtIntermissionCamera(client);
}

#include "startup.h"

extern "C" {
extern NetworkCvar g_cvar_CaptureLimit, g_cvar_PointsOfVictory;
extern float g_flServer_sim_time;
extern float g_flComment_one_left_blue_timer, g_flComment_one_left_red_timer;
extern float g_flComment_blue_leads_timer, g_flComment_red_leads_timer, g_flComment_tie_nowin_timer;
extern unsigned g_nLocalizationTokenCursor;
extern char g_szLocalizationTokenRing[16][64];
char* __cdecl FormatSharedBuffer(char*, ...);
void __cdecl ServerCreateGlobalSoundEvent(int, char*, float);
__declspec(dllimport) int __cdecl rand();
char* __cdecl strcat(char*, const char*);
void InitializePlayerModelAndRespawnState(CEntity*);
extern char* g_matchStartSounds[3];
}
extern ShineIntrusiveLink g_botList;

struct RuleLocalizedText {
    int fields00[3];
    char* text;
};

inline char* RuleLocalized(NameHandle name) {
    RuleLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((RuleLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return (char*)name.Text();
}

inline char* RuleToken(char* key) {
    unsigned index = g_nLocalizationTokenCursor & 15;
    g_szLocalizationTokenRing[index][0] = '$';
    strcpy(g_szLocalizationTokenRing[index] + 1, key);
    strcat(g_szLocalizationTokenRing[index], "$");
    ++g_nLocalizationTokenCursor;
    return g_szLocalizationTokenRing[index];
}

inline CSBotObject* NextRuleBot(ShineIntrusiveLink*& link) {
    CSBotObject* bot = (CSBotObject*)((char*)link - 0x4f4);
    link = link->next;
    return bot;
}

#define RULE_ONE_LEFT(remaining, bit, timer, sound, label)                      \
    if ((remaining) <= 1 && !(announcementFlags & bit)) {                       \
        if (timer == 0) timer = matchTime + 2;                                  \
        else if (g_flServer_sim_time > timer) {                                 \
            announcementFlags |= bit;                                           \
            ServerCreateGlobalSoundEvent(-1, sound, 0);                         \
            ServerBroadcastFormattedPrint((CServer*)&g_serverServices, 1, 20,   \
                "\n\n\n\n\n\n%s", RuleToken(label));                            \
        }                                                                       \
    } else timer = 0

#define RULE_LEAD(condition, timer, clearBits, setBits, sound)                  \
    if (condition) {                                                            \
        if (timer == 0) timer = matchTime + 2;                                  \
        else if (g_flServer_sim_time > timer) {                                 \
            announcementFlags &= ~clearBits;                                    \
            announcementFlags |= setBits;                                       \
            ServerCreateGlobalSoundEvent(-1, sound, 0);                         \
        }                                                                       \
    } else timer = 0

#define RULE_DELAYED_LEAD()                                                     \
    RULE_LEAD(blue > red && !(announcementFlags & 256), g_flComment_blue_leads_timer, 512, 256, "coment/blueleads.wav"); \
    RULE_LEAD(blue < red && !(announcementFlags & 512), g_flComment_red_leads_timer, 256, 512, "coment/redleads.wav"); \
    RULE_LEAD(blue == red && (announcementFlags & 768), g_flComment_tie_nowin_timer, 768, 0, "coment/nowin.wav")

void CServer::GameRulesUpdateMatchStateAndLimits() {
    RuleWorldState& state = ((RuleServer*)this)->state;
    int blueFrags = 0, redFrags = 0;
    int i, frags = 0;
    CClient* client;
    // A briefing freezes active clients until one signals readiness.
    if (state.taskState == 1) {
        int i;
        if (!state.active)
            return;
        char* description = state.active->task->description;
        if (!description) {
            state.taskState = 0;
            return;
        }
        client = g_pServer_clients;
        for (i = 0; i < g_nServer_max_clients; ++i, ++client) {
            if (!client->state || !client->active)
                continue;
            CPlayerState* ps = client->playerState;
            ps->movementType = 2;
            ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
            g_networkMessages.NetworkMessageWriteByte(msg, 22);
            g_networkMessages.NetworkMessageWriteString(msg, description);
            g_networkMessages.NetworkMessageWrite16Bits(msg, 14);
            state.taskState = 2;
        }
    } else if (state.taskState == 2) {
        int i;
        client = g_pServer_clients;
        for (i = 0; i < g_nServer_max_clients; ++i, ++client)
            if (client->state && client->active && client->playerState->intermissionReady)
                break;
        if (i != g_nServer_max_clients) {
            client = g_pServer_clients;
            for (i = 0; i < g_nServer_max_clients; ++i, ++client) {
                if (!client->state || !client->active)
                    continue;
                client->playerState->intermissionReady = 0;
                client->playerState->movementType = 0;
                ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
                g_networkMessages.NetworkMessageWriteByte(msg, 22);
                g_networkMessages.NetworkMessageWriteString(msg, g_szEmptyString);
                g_networkMessages.NetworkMessageWrite16Bits(msg, 0);
                ((CEntity**)state.objects.data)[client->playerState->clientEntityIndex]->modelIndex = 0;
                InitializePlayerModelAndRespawnState(((CEntity**)state.objects.data)[client->playerState->clientEntityIndex]);
            }
            state.taskState = 0;
            int cue = rand() % 3;
            ServerCreateGlobalSoundEvent(-1, g_matchStartSounds[cue], 0);
        }
    }
    if (intermissionTime) {
        ((RuleServer*)this)->GameRulesUpdateIntermissionReadiness();
        return;
    }
    if (intermissionQueuedTime) {
        if (matchTime - intermissionQueuedTime >= 1) {
            intermissionQueuedTime = 0;
            ((RuleServer*)this)->GameRulesStartIntermission();
        }
        return;
    }
    if (!state.active)
        return;
    int mode = state.active->gameType;
    CRuleTask* task = state.active->task;
    timeLimitHit = 0;
    scoreLimitHit = 0;
    if (task) {
        if (task->type == RulesDeathmatch) mode = RulesDeathmatch;
        else if (task->type == RulesTeam) mode = RulesTeam;
        else if (task->type == RulesCTF) mode = RulesCTF;
        else if (task->type == RulesDomination) mode = RulesDomination;
        else if (task->type == RulesAssault) mode = RulesAssault;
        else return;
    }
    for (i = 0; i < state.maxClients; ++i)
        if (state.clients[i].state && state.clients[i].active)
            break;
    int teamNum = (i == state.maxClients || !state.clients[i].playerState) ? 0 : state.clients[i].playerState->persistent[1];
    ShineIntrusiveLink* link;
    CSBotObject* bot;
    int& blue = g_cvar_sv_ScoreBlue.integerValue;
    int& red = g_cvar_sv_ScoreRed.integerValue;
    int& limit = g_cvar_FragLimit.integerValue;
    if (mode == RulesDeathmatch) {
        // The score display uses DomPoints even in deathmatch.
        int high = -99999;
        for (i = 0; i < state.maxClients; ++i) {
            if (state.clients[i].state && state.clients[i].active) {
                frags = state.clients[i].playerState->frags;
                if (frags > high) high = frags;
            }
        }
        for (link = g_botList.next; link != &g_botList; ) {
            bot = NextRuleBot(link);
            frags = bot->playerState->frags;
            if (frags > high) high = frags;
        }
        if (g_cvar_sv_DomPoints.integerValue != high)
            g_cvar_sv_DomPoints.ConsoleVariableSetFloatValue((float)high);
    } else if (mode == RulesTeam) {
        for (i = 0; i < state.maxClients; ++i) {
            if (!state.clients[i].state || !state.clients[i].active)
                continue;
            CPlayerState* ps = state.clients[i].playerState;
            if (ps->persistent[1] == 1) blueFrags += ps->frags;
            else if (ps->persistent[1] == 2) redFrags += ps->frags;
        }
        for (link = g_botList.next; link != &g_botList; ) {
            bot = NextRuleBot(link);
            frags = bot->playerState->frags;
            if (bot->playerState->persistent[1] == 1) blueFrags += frags;
            else if (bot->playerState->persistent[1] == 2) redFrags += frags;
        }
        if (blue != blueFrags) g_cvar_sv_ScoreBlue.ConsoleVariableSetFloatValue((float)blueFrags);
        if (red != redFrags) g_cvar_sv_ScoreRed.ConsoleVariableSetFloatValue((float)redFrags);
    }
    if (mode == RulesTeam) {
        if (blue > red && !(announcementFlags & 256)) {
            announcementFlags &= ~512;
            announcementFlags |= 256;
            ServerCreateGlobalSoundEvent(-1, "coment/blueleads.wav", 0);
        } else if (blue < red && !(announcementFlags & 512)) {
            announcementFlags &= ~256;
            announcementFlags |= 512;
            ServerCreateGlobalSoundEvent(-1, "coment/redleads.wav", 0);
        } else if (blue == red && (announcementFlags & 768)) {
            announcementFlags &= ~768;
            ServerCreateGlobalSoundEvent(-1, "coment/nowin.wav", 0);
        }
        if (limit) {
            if (blue >= limit) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("BlueHit")));
                return;
            }
            if (red >= limit) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("RedHit")));
                return;
            }
            RULE_ONE_LEFT(limit - blue, 2, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");
            RULE_ONE_LEFT(limit - red, 4, g_flComment_one_left_red_timer, "coment/1frag.wav", "1frag");
        }
    } else if (mode == RulesCTF) {
        RULE_DELAYED_LEAD();
        int& captures = g_cvar_CaptureLimit.integerValue;
        if (captures) {
            if (blue >= captures) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("BlueCaptureHit")));
                return;
            }
            if (red >= captures) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("RedCaptureHit")));
                return;
            }
            RULE_ONE_LEFT(captures - blue, 8, g_flComment_one_left_blue_timer, "coment/1flag.wav", "1flag");
            RULE_ONE_LEFT(captures - red, 16, g_flComment_one_left_red_timer, "coment/1flag.wav", "1flag");
        }
    } else if (mode == RulesDeathmatch) {
        if (limit) {
            for (i = 0; i < state.maxClients; ++i) {
                if (!clients[i].state || !clients[i].active)
                    continue;
                frags = clients[i].playerState->frags;
                if (frags >= limit) {
                    scoreLimitHit = 1;
                    ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\n",
                        RuleLocalized(NameHandle("FragHit", 0))), clients[i].playerState->netName);
                }
                RULE_ONE_LEFT(limit - frags, 32, g_flComment_one_left_blue_timer, "coment/1frag.wav", "1frag");
            }
            for (link = g_botList.next; link != &g_botList; ) {
                bot = NextRuleBot(link);
                frags = bot->playerState->frags;
                if (frags >= limit) {
                    scoreLimitHit = 1;
                    ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(0, FormatSharedBuffer("%s\n",
                        RuleLocalized(NameHandle("FragHit", 0))), bot->playerState->netName);
                }
                if (limit - frags <= 1 && !(announcementFlags & 64)) {
                    announcementFlags |= 64;
                    ServerCreateGlobalSoundEvent(-1, "coment/1frag.wav", 0);
                    ServerBroadcastFormattedPrint((CServer*)&g_serverServices, 1, 20, "\n\n\n\n\n\n%s", RuleToken("1frag"));
                }
            }
        }
    } else if (mode == RulesDomination || mode == RulesAssault) {
        RULE_DELAYED_LEAD();
        int& points = g_cvar_PointsOfVictory.integerValue;
        if (points) {
            if (blue >= points) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("BlueCaptureHit")));
                return;
            }
            if (red >= points) {
                scoreLimitHit = 1;
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("RedCaptureHit")));
                return;
            }
        }
    }
    if (!g_cvar_TimeLimit.numericValue || g_flServer_game_time - g_flMatch_start_time < g_cvar_TimeLimit.numericValue * 60)
        return;
    timeLimitHit = 1;
    switch (mode) {
    case RulesDeathmatch: {
        // If no client is active here, retain the previous frag count.
        for (i = 0; i < state.maxClients; ++i) {
            if (state.clients[i].state && state.clients[i].active) {
                frags = state.clients[i].playerState->frags;
                break;
            }
        }
        for (link = g_botList.next; link != &g_botList; ) {
            bot = NextRuleBot(link);
            if (frags < bot->playerState->frags) {
                ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(0, FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
                return;
            }
        }
        ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(1, FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
        break;
    }
    case RulesCTF:
    case RulesTeam:
    case RulesDomination:
    case RulesAssault: {
        if (blue > red)
            ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 1), FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
        else if (red > blue)
            ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement((unsigned char)(teamNum == 2), FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
        else
            ((RuleServer*)this)->GameRulesBeginMatchEndAnnouncement(0, FormatSharedBuffer("%s\n", RuleToken("TimeLimitHit")));
    }
    }
}
#undef RULE_DELAYED_LEAD
#undef RULE_LEAD
#undef RULE_ONE_LEFT

RuleServer::RuleServer() {}
