#include "server_rule_set.h"
#include "network_schedule.h"
#include "server_movement.h"
#include "console_variables.h"
#include "loading_text.h"
#include "guard.h"

extern "C" {
void __cdecl EngineFreeIfNonNull(void*);
extern EngineSlvBspCollisionFields* g_worldBsp;
extern float g_flServer_game_time;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*) throw();
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
}

inline ServerRuleProfile::~ServerRuleProfile() {
    ((RulePairs*)&vars)->GameRulesFreeConsoleVariablePairs();
}

// The profiles list calls the out-of-line array cleanup at 10052c90.
struct ProfilePointers : RulePointers { void FreeAndClear(); };

inline void RulePointers::Clear() {
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}

static inline void FreeRuleString(char* text) { EngineFreeIfNonNull(text); }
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

ServerRuleSet::~ServerRuleSet() {
    for (int i = 0; i < profiles.Count(); ++i)
        delete ((ServerRuleProfile**)profiles.data)[i];
    ((ProfilePointers*)&profiles)->FreeAndClear();
    for (i = 0; i < tasks.Count(); ++i)
        delete ((CRuleTask**)tasks.data)[i];
    tasks.Clear();
    ((RulePairs*)&modeVars[0])->GameRulesFreeConsoleVariablePairs();
    ((RulePairs*)&modeVars[1])->GameRulesFreeConsoleVariablePairs();
}

void ServerExtractMapNameAndIntermissionSpawn(char* mapName);

extern CNet g_networkMessages;
extern CServer g_server;
extern CClient* g_currentServerClient;
extern WinsockLanDriver g_lanDriver;
extern RuleCvarList g_rulePairs2;
extern "C" {
extern NetworkCvar g_cvar_hostname, g_cvar_sv_gravity, g_cvar_Skill, g_cvar_sv_RuleModGame;
extern float g_overlayTime, g_flServer_sim_time, g_lastMasterUpdate;
extern double g_dEngine_frame_delta_sec;
extern int g_nServerMapCycleCount;
extern EngineSlvBspCollisionFields*** g_modelTable;
extern CEntity** g_ppServer_entities;
extern CClient* g_pServer_clients;
char* __cdecl FormatSharedBuffer(char*, ...);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
void __cdecl ConsoleVariableSetFloatByName(char*, float);
void __cdecl InitializeBodyQuePool();
unsigned __cdecl strlen(const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned) throw();
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
}

struct MenuLocalizedText {
    int fields00[3];
    const char* text;
};
struct BrowserLocalizer {
    MenuLocalizedText* Lookup(int index);
};
extern "C" BrowserLocalizer g_localizer;

static inline const char* MapLabel(NameHandle name) {
    MenuLocalizedText* entry = g_localizer.Lookup(name.index);
    return entry ? entry->text : name.Text();
}

static inline const char* LoadingLabel(const NameHandle& name) {
    AppLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((AppLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

static inline void Loading(int slot, const char* text) {
    g_appScreen.ClientSetAndDrawLoadingText(text, slot, 1, -1, g_loadingProgress);
}

void CServer::ServerSpawnMap(char* map) {
    SHINE_GUARD("CServer::mfSpawnServer") {
        if (!*g_cvar_hostname.stringValue)
            ConsoleVariableSetStringByName("hostname", "UNNAMED");
        g_overlayTime = 0;
        g_worldBsp = 0;
        g_nServerMapCycleCount = 0;
        g_lanDriver.DrainListenSocket();
        g_pEngineHost->PrintFormatted(5, "Start server: %s\n", map);
        g_loadingProgress = 5;
        g_appScreen.ClientSetAndDrawLoadingText(0, 0, 0, 0, 0);
        Loading(0, FormatSharedBuffer("%s \"%s\"", MapLabel(NameHandle("LoadingServer", 0)), map));
        g_loadingProgress += 5;
        if (serverActive)
            ((MapServer*)this)->ServerBroadcastReconnectCommand();
        g_cvar_sv_gravity.ConsoleVariableSetFloatValue(800);

        // VC6 keeps the empty list size live through the conditional free.
        int empty = 0;
        for (int pair = empty; pair < g_rulePairs2.count; ++pair) {
            FreeRuleString(((RuleCvarPair*)g_rulePairs2.data)[pair].value);
            FreeRuleString(((RuleCvarPair*)g_rulePairs2.data)[pair].name);
        }
        int size = empty;
        void* old = g_rulePairs2.data;
        if (old != (void*)size) {
            g_pMemoryAllocator->Free(old);
            size = 0;
            g_rulePairs2.data = 0;
        }
        g_rulePairs2.count = g_rulePairs2.capacity = size;

        if (g_cvar_Skill.numericValue < 0)
            ConsoleVariableSetFloatByName("skill", 0);
        if (g_cvar_Skill.numericValue > 3)
            ConsoleVariableSetFloatByName("skill", 3);
        ((RuleServer*)&g_server)->GameRulesSelectGameTypeAndTask();
        ((RuleServer*)&g_server)->GameRulesApplyProfileAndAnnounceMode();
        g_idealFallbackPool.ServerInitializeGameImportsAndItemCount();
        frameDatagram.capacity = sizeof(frameStorage);
        frameDatagram.used = 0;
        frameDatagram.data = frameStorage;
        reliableMulticast.capacity = sizeof(reliableStorage);
        reliableMulticast.used = 0;
        reliableMulticast.data = reliableStorage;
        loadState = 1;
        paused = 0;
        ((ServerGameServices*)this)->ServerPrecacheEffector("<default>", 0);
        ((ServerGameServices*)this)->ServerPrecacheSound("<default>");
        ((ServerGameServices*)this)->ServerPrecacheModel("<default>");
        matchTime = 1;
        char path[64];
        int length = strlen(map);
        if (_stricmp(map + length - 4, ".slv")) {
            strcpy(mapName, map);
            sprintf(path, "%s.slv", map);
        } else {
            strncpy(mapName, map, length - 4);
            mapName[length - 4] = 0;
            strcpy(path, map);
        }
        ((ServerGameServices*)this)->ServerPrecacheModel(path);
        int model = ((ServerGameServices*)this)->ServerFindOrPrecacheModelIndex(path);
        g_worldBsp = (*g_modelTable)[modelIndices[model]];
        if (!g_worldBsp->loaded) {
            g_worldBsp = 0;
            serverActive = 0;
            g_pEngineHost->PrintFormatted(13, "Couldn't spawn map %s\n", path);
            return;
        }
        char title[256];
        ServerExtractMapNameAndIntermissionSpawn(title);
        Loading(1, FormatSharedBuffer("%s \"%s\"", MapLabel(NameHandle("ServerName", 0)), title));
        g_loadingProgress += 5;
        CServerRules* rules = ((RuleServer*)this)->state.active;
        CRuleTask* current = rules->task;
        const char* type;
        const char* task = 0;
        if (!current && ((RuleServer*)this)->state.active->gameType != RulesSingle) {
            switch (((RuleServer*)this)->state.active->gameType) {
            case RulesDeathmatch: type = Localized(NameHandle("GameType_Deathmatch", 0)); break;
            case RulesCTF: type = Localized(NameHandle("GameType_CTF", 0)); break;
            case RulesTeam: type = Localized(NameHandle("GameType_TeamDeathmatch", 0)); break;
            case RulesAssault: type = Localized(NameHandle("GameType_Assault", 0)); break;
            case RulesDomination: type = Localized(NameHandle("GameType_Domination", 0)); break;
            default: type = Localized(NameHandle("GameType_Unknown", 0)); break;
            }
        } else {
            type = Localized(NameHandle("GameType_Single", 0));
            switch (current->type) {
            case RulesDeathmatch: task = Localized(NameHandle("GameType_Deathmatch", 0)); break;
            case RulesCTF: task = Localized(NameHandle("GameType_CTF", 0)); break;
            case RulesTeam: task = Localized(NameHandle("GameType_TeamDeathmatch", 0)); break;
            case RulesDomination: task = Localized(NameHandle("GameType_Domination", 0)); break;
            case RulesAssault: task = Localized(NameHandle("GameType_Assault", 0)); break;
            }
        }
        if (task)
            Loading(2, FormatSharedBuffer("%s \"%s: %s\"", LoadingLabel(NameHandle("ServerRules", 0)), type, task));
        else
            Loading(2, FormatSharedBuffer("%s \"%s\"", LoadingLabel(NameHandle("ServerRules", 0)), type));
        g_loadingProgress += 5;
        char* mode = g_cvar_sv_RuleModGame.stringValue;
        Loading(3, FormatSharedBuffer("%s \"%s\"", LoadingLabel(NameHandle("GameMode", 0)), mode));
        g_loadingProgress += 5;
        g_worldCollision.WorldInitializeInlineModels(0);
        world.ServerWorldInitializeAreaTree();
        for (int i = 1; i < g_worldBsp->submodelCount; ++i) {
            char name[5];
            sprintf(name, "*%i", i);
            ((ServerGameServices*)this)->ServerPrecacheModel(name);
        }
        g_flServer_game_time = g_flServer_sim_time;
        memset(freeTimes, 0, freeTimeCapacity * sizeof(float));
        g_idealFallbackPool.EntityLoadAndSpawnMapEntities(g_worldBsp->entityText);
        g_idealFallbackPool.ServerCallActiveObjectVirtual74();
        g_ppServer_entities[0]->mins[0] = g_worldBsp->mins[0];
        g_ppServer_entities[0]->mins[1] = g_worldBsp->mins[1];
        g_ppServer_entities[0]->mins[2] = g_worldBsp->mins[2];
        g_ppServer_entities[0]->maxs[0] = g_worldBsp->maxs[0];
        g_ppServer_entities[0]->maxs[1] = g_worldBsp->maxs[1];
        g_ppServer_entities[0]->maxs[2] = g_worldBsp->maxs[2];
        serverActive = 1;
        loadState = 2;
        g_dEngine_frame_delta_sec = 0.1;
        ServerRunObjectFrame();
        ServerRunObjectFrame();
        ServerCaptureObjectBaselines();
        InitializeBodyQuePool();
        for (i = 0, g_currentServerClient = clients; i < maxClients; ++i, ++g_currentServerClient)
            if (g_currentServerClient->state)
                ServerInitializeConnectedClient(g_currentServerClient - g_pServer_clients);
        g_pEngineHost->PrintFormatted(5, "Level '%s' spawned.\n", mapName);
        g_loadingProgress += 6;
        Loading(5, LoadingLabel(NameHandle("ServerLoaded", 0)));
        g_loadingProgress += 7;
        Loading(6, LoadingLabel(NameHandle("AwaitingConnection", 0)));
        ((CNetworkSubsystem&)g_networkMessages).masterPublishFailed = 0;
        ((CNetworkSubsystem&)g_networkMessages).NetworkPublishMasterStatus();
        g_lastMasterUpdate = g_flServer_sim_time;
    } SHINE_UNGUARD
}
