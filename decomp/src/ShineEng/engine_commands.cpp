#include "engine_commands.h"
#include "player_stats.h"
#include "item_kinds.h"
#include "config.h"
#include "entity_client.h"
#include "guard.h"
#include "ideal_object.h"
#include "input_events.h"
#include "memory_pool.h"
#include "network_schedule.h"
#include "path_host.h"
#include "resource_file.h"
#include "server_services.h"
#include "server_waypoints.h"
#include "item_defs.h"
#include "server_movement.h"
#include "system_win32.h"
#include "world_collision.h"
#include "binding_keys.h"

extern "C" {
unsigned __cdecl strlen(const char*);
int __cdecl strcmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) int __cdecl wsprintfA(char*, const char*, ...);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl strncat(char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl strchr(const char*, int);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) char* __cdecl _strlwr(char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
__declspec(dllimport) int __cdecl atoi(const char*);
int __cdecl abs(int);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
void __cdecl ConsoleVariableSetFloatByName(char*, float);
void __cdecl DropCarriedCtfFlag(CEntity*);
extern int (__cdecl* g_pfnBot_spawn_callback)(CEntity*, int);
void __cdecl EngineFreeIfNonNull(void*);
void* __cdecl AllocateAviObject(unsigned);
void __cdecl UIConsoleAppendFormattedText(UiComposite*, const char*, ...);
char* __cdecl ConsoleVariableGetStringByName(char*);
void __cdecl ServerQueueCurrentClientFormattedPrint(int, int, const char*, ...);
void __cdecl ServerQueueCurrentClientFormattedOpcode4(char*, ...);
void __cdecl ServerBroadcastFormattedPrint(CServer*, int, int, const char*, ...);
void __cdecl DispatchPlayerWeaponAction(CEntity*);
void __cdecl ApplyMedipackTacticalHealing(CEntity*);
int __cdecl SelectEntityNextWeapon(CEntity*, int);
void __cdecl PathCopyWithBackslashes(char*, const char*);
char* __cdecl ParseNextTextToken(char*);
extern void (__cdecl* g_pfnClient_disconnect_callback)(CEntity*);
extern CClient *g_pServer_clients, *g_currentClient;
extern CEntity **g_ppServer_entities, *g_pServerCurrentClientEntity;
extern int g_nMax_server_entities, g_nServer_max_clients, g_nServer_active;
extern int g_nNum_server_entities;
extern int g_spawnCommandLine;
extern int g_allowMapCvarOverrides;
extern float* g_entityFreeTimes;
extern int (__cdecl* g_pfnLittle_long)(int);
extern char* g_levelSearchPattern;
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) long __cdecl ftell(_iobuf*);
extern char* g_apszServer_lightstyle_strings[];
extern int g_serverPaused, g_serverAwaitingBegin, g_restrictCheats, g_noClip;
extern int g_nExitRequested, g_clientSignonStage, g_demoPlaybackIndex, g_nDemo_playing;
extern int g_nServerMapCycleCount, g_tcpAvailable, g_ipxAvailable;
extern int g_mapLoopCount, g_mapLoopIndex, g_serverActiveFlag;
extern char g_levelCommand[], g_levelArguments[];
extern CWorldEventHeap g_Ideal_ai_event_heap;
// This table stores replayable "bot ..." command lines for level changes.
extern char g_serverMapCycle[][128], g_demoNames[][16], g_serverMapName[];
extern char g_tcpAddress[], g_ipxAddress[], g_szEmptyString[];
extern int g_messageActive, g_teamMessage, g_joinMenu, g_botMenu, g_tauntMenu;
extern int g_zoomed;
extern float g_flMatch_start_time, g_flServer_sim_time, g_flClient_game_time, g_zoomTime;
extern ShineSizeBuffer g_serverReliable;
extern NetworkCvar g_cvar_Developer, g_cvar_Pausable, g_cvar_fov, g_cvar_vr_WeaponTracker;
extern NetworkCvar g_cvar_con_Enable, g_cvar_con_predict;
extern NetworkCvar g_cvar_con_ScreenStatFont;
extern NetworkCvar* g_lastCvarMatch;
char* __cdecl ConsoleVariableFindNextPrefixMatch(char*);
extern NetworkCvar g_cvar_cl_Name, g_cvar_cl_Color;
extern NetworkCvar g_cvar_hostname, g_cvar_TeamPlay;
extern char g_chatMessages[16][2048];
extern int g_chatIndex;
extern char g_botMapDirectory[];
extern int g_dwWaypointDebugDumpFlags;
extern int g_notificationTimes[];
extern char *g_waypointHelp[], *g_botHelp[];
extern char *g_mapPattern, *g_filePattern, g_mapDirectory[];
extern char g_saveDirectory[];
extern int g_saveSlot;
extern _iobuf* g_pFileAiBotsDump;
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl _strdate(char*);
__declspec(dllimport) char* __cdecl _strtime(char*);
extern float g_flServer_game_time, g_waypointLoadTime;
}

extern UiComposite g_uiComposite;
extern int g_idealWaypointCount;
struct IdealServerRules;
extern IdealServerRules* g_pServer_game_rules;
extern "C" ServerGameServices g_serverServices;
extern CConfigFile* g_pConfigIni;
extern float g_uiSeconds;
extern ClientRuntime g_clientRuntime;
extern CClientGame g_clientGame;
extern ShineIntrusiveLink g_botList;
extern EngineObjectTable g_objectTable;
extern ShineArray g_inputKeyBindings;
extern CNet g_networkMessages;
extern CServer g_server;
extern char g_idealLogDirectory[];
extern int g_eKey_dest;
void CommandForwardToServer();
int IdealCountLeadingScriptWhitespace(char*);
int IdealSkipScriptTokenAndWhitespace(char*);

extern CReferenceMap g_sBotWaypointGraph;

struct CommandTracker {
    virtual void Slot00();
    virtual void Start();
    virtual void Stop();
};

struct CommandFindData {
    unsigned attributes;
    long created, accessed, written;
    unsigned size;
    char name[260];
};
extern "C" {
__declspec(dllimport) long __cdecl _findfirst(const char*, CommandFindData*);
__declspec(dllimport) int __cdecl _findnext(long, CommandFindData*);
__declspec(dllimport) int __cdecl _rmdir(const char*);
__declspec(dllimport) int __cdecl _mkdir(const char*);
__declspec(dllimport) int __stdcall DeleteFileA(const char*);
}

extern "C" {
CItemDef* __cdecl FindItemDefinitionByClassName(char*);
CEntity* __cdecl SpawnDroppedItemEntity(CEntity*, CItemDef*);
int __cdecl GetPlayerWeaponAmmoCount(CEntity*, CItemDef*);
}

static inline CEntity* ClientEntity(int index) {
    if (index < 0 || index >= g_nMax_server_entities)
        g_pEngineHost->ErrorFormatted("OBJ_NUM: bad number %i", index);
    return g_ppServer_entities[index];
}

static inline LogAppView* App() {
    return reinterpret_cast<LogAppView*>(g_pRealShineApp);
}

static inline CNetworkSubsystem& Network() {
    return *reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages);
}

void StatusPrintToLocalConsole(char* format, ...) {
    char text[2048];
    vsprintf(text, format, (char*)(&format + 1));
    g_pEngineHost->PrintFormatted(5, text);
}

void HandleStatusCommand() {
    void (__cdecl* print)(char*, ...);
    if (g_commandBuffer.source == 1) {
        if (!g_nServer_active) {
            CommandForwardToServer();
            return;
        }
        print = StatusPrintToLocalConsole;
    } else {
        print = ServerQueueCurrentClientFormattedOpcode4;
    }
    print("host:    %s\n", ConsoleVariableGetStringByName("hostname"));
    print("version: %4.2f\n", 2.0);
    if (g_tcpAvailable)
        print("tcp/ip:  %s\n", g_tcpAddress);
    if (g_ipxAvailable)
        print("ipx:     %s\n", g_ipxAddress);
    print("map:     %s\n", g_serverMapName);
    // The executable passes the getter itself, then uses two extra leading
    // arguments for both per-client lines, even for the local print function.
    print("players: %i active (%i max)\n\n", &CNetworkSubsystem::GetActiveClientCount, g_nServer_max_clients);
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (!client->state)
            continue;
        double now = Network().netTime;
        int seconds = (int)(now - client->connection->connectTime);
        int minutes = seconds / 60;
        int hours;
        if (minutes) {
            seconds -= minutes * 60;
            hours = minutes / 60;
            if (hours)
                minutes -= hours * 60;
        } else
            hours = 0;
        print(0, 5, "%-16.16s  %3i  %2i:%02i:%02i\n",
              client->playerState->netName, client->playerState->frags, hours, minutes, seconds);
        print(0, 5, "   %s\n", client->connection->peerText);
    }
}

void HandleQuitCommand() {
    g_clientRuntime.ClientDisconnectAndReset("Quit", 0);
    App()->ShutdownServerClients(0);
    g_nExitRequested = 1;
}

void HandleNoTargetCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_restrictCheats && !g_currentClient->spawnCount)
        return;
    g_pServerCurrentClientEntity->flags = (int)(float)((int)g_pServerCurrentClientEntity->flags ^ 128);
    if (!(g_pServerCurrentClientEntity->flags & 128))
        ServerQueueCurrentClientFormattedPrint(0, 5, "notarget OFF\n");
    else
        ServerQueueCurrentClientFormattedPrint(0, 5, "notarget ON\n");
}

void HandleGodCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_pServerCurrentClientEntity->playerState->stats[Stat::Health] <= 0)
        return;
    if (g_restrictCheats && !g_currentClient->spawnCount)
        return;
    if (g_cvar_Developer.integerValue < 1) {
        g_pEngineHost->PrintFormatted(3, "Cheat codes are disabled\n");
        return;
    }
    g_pServerCurrentClientEntity->flags ^= 64;
    if (!(g_pServerCurrentClientEntity->flags & 64))
        ServerQueueCurrentClientFormattedPrint(0, 5, "godmode OFF\n");
    else
        ServerQueueCurrentClientFormattedPrint(0, 5, "godmode ON\n");
}

void HandleFlyCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_restrictCheats && !g_currentClient->spawnCount)
        return;
    if (g_pServerCurrentClientEntity->movementType != 5) {
        g_pServerCurrentClientEntity->movementType = 5;
        ServerQueueCurrentClientFormattedPrint(0, 5, "flymode ON\n");
    } else {
        g_pServerCurrentClientEntity->movementType = 3;
        ServerQueueCurrentClientFormattedPrint(0, 5, "flymode OFF\n");
    }
}

void HandlePingCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    ServerQueueCurrentClientFormattedPrint(0, 5, "Client ping times:\n");
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client)
        if (client->state)
            ServerQueueCurrentClientFormattedPrint(0, 5, "%4i %s\n", client->ping, client->playerState->netName);
}

static inline ShineSizeBuffer* ClientMessage() {
    return &g_currentClient->connection->channel.queuedReliable;
}

void ServerGetScoreCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_commandBuffer.CommandArgumentsGetCount() != 2) {
        g_pEngineHost->PrintFormatted(5, "GetScore <ClientNum>: Get ping for current client\n");
        return;
    }
    int slot, entity;
    float ping;
    CPlayerState* ps;
    char* arg = g_commandBuffer.CommandArgumentsGetByIndex(1);
    sscanf(arg, "%i", &slot);
    if (slot < g_nServer_max_clients) {
        CClient* client = &g_pServer_clients[slot];
        if (!client->state)
            return;
        ping = client->ping;
        ps = client->playerState;
        entity = slot + 1;
    } else {
        int id = slot - g_nServer_max_clients;
        ShineIntrusiveLink* link = g_botList.next;
        while (link != &g_botList) {
            CSBotObject* bot = (CSBotObject*)((char*)link - 0x4f4);
            link = link->next;
            if (bot->botSlot == id) {
                entity = bot->number;
                ps = bot->playerState;
                ping = 0;
                goto found;
            }
        }
        return;
    }
found:
    if (!ps)
        return;
    g_networkMessages.NetworkMessageWriteByte(ClientMessage(), 9);
    g_networkMessages.NetworkMessageWriteByte(ClientMessage(), slot);
    g_networkMessages.NetworkMessageWrite32Bits_100011d0(ClientMessage(),
        g_ppServer_entities[entity]->playerState->spawnTime);
    g_networkMessages.NetworkMessageWriteByte(ClientMessage(), 10);
    g_networkMessages.NetworkMessageWrite16Bits(ClientMessage(), entity);
    g_networkMessages.NetworkMessageWriteByte(ClientMessage(), slot);
    g_networkMessages.NetworkMessageWrite16Bits(ClientMessage(), g_ppServer_entities[entity]->playerState->frags);
    g_networkMessages.NetworkMessageWrite32Bits_100011d0(ClientMessage(), ping);
}

static inline int CompareClientName(const char* a, const char* b, int limit) {
    int c1, c2;
    while (1) {
        c1 = *a++;
        c2 = *b++;
        if (!limit--)
            return 0;
        if (c1 != c2) {
            if (c1 >= 'a' && c1 <= 'z')
                c1 -= 'a' - 'A';
            if (c2 >= 'a' && c2 <= 'z')
                c2 -= 'a' - 'A';
            if (c1 != c2)
                return -1;
        }
        if (!c1)
            return 0;
    }
}

void HandleKickCommand() {
    if (g_commandBuffer.source == 1) {
        if (!g_nServer_active) {
            CommandForwardToServer();
            return;
        }
    } else if (g_restrictCheats && !g_currentClient->spawnCount)
        return;
    CClient* sender = g_currentClient;
    int i;
    for (i = 0, g_currentClient = g_pServer_clients; i < g_nServer_max_clients; ++i, ++g_currentClient) {
        if (g_currentClient->state && !CompareClientName(g_currentClient->playerState->netName,
                                                        g_commandBuffer.CommandArgumentsGetByIndex(1), 99999))
            break;
    }
    if (i < g_nServer_max_clients) {
        char* from;
        if (g_commandBuffer.source == 1) {
            if (!g_clientRuntime.enabled)
                from = "Console";
            else
                from = g_cvar_cl_Name.stringValue;
        } else
            from = sender->playerState->netName;
        char* reason = 0;
        if (g_commandBuffer.CommandArgumentsGetCount() > 2) {
            reason = ParseNextTextToken(g_commandBuffer.CommandArgumentsGetRawTail());
            while (*reason && *reason == ' ')
                ++reason;
        }
        if (reason)
            ServerQueueCurrentClientFormattedPrint(0, 5, "Kicked by %s: %s\n", from, reason);
        else
            ServerQueueCurrentClientFormattedPrint(0, 5, "Kicked by %s\n", from);
        g_server.ServerDropCurrentClient(0, "Client kick off");
    }
    g_currentClient = sender;
}

static inline int TextLength(const char* text) {
    int i = 0;
    while (text[i])
        ++i;
    return i;
}

static inline void CopyText(char* dst, const char* src) {
    while (*src)
        *dst++ = *src++;
    *dst = 0;
}

static inline void AppendText(char* dst, const char* src) {
    CopyText(dst + TextLength(dst), src);
}

void HandleTellCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_commandBuffer.CommandArgumentsGetCount() < 3)
        return;
    CClient* sender = g_currentClient;
    char text[80];
    CopyText(text, sender->playerState->netName);
    AppendText(text, ": ");
    char* message = g_commandBuffer.CommandArgumentsGetRawTail();
    int offset = 0;
    while (g_commandBuffer.CommandArgumentsGetByIndex(1)[offset])
        ++offset;
    message += offset;
    while (*message == ' ')
        ++message;
    if (*message != '"')
        AppendText(text, message);
    else {
        AppendText(text, message + 1);
        text[TextLength(text) - 1] = 0;
    }
    AppendText(text, "\n");
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (client->state && client->active &&
            !CompareClientName(client->playerState->netName, g_commandBuffer.CommandArgumentsGetByIndex(1), 99999)) {
            g_currentClient = client;
            ServerQueueCurrentClientFormattedPrint(0, 5, text);
            break;
        }
    }
    g_currentClient = sender;
}

void NetworkPlayerNameCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() != 2) {
        g_pEngineHost->PrintFormatted(5, "\"name\" is \"%s\"\n", g_cvar_cl_Name.stringValue);
        return;
    }
    char* name = g_commandBuffer.CommandArgumentsGetByIndex(1);
    int length = 0;
    while (name[length])
        ++length;
    if (length > 127)
        name[127] = 0;
    if (g_commandBuffer.source == 1) {
        char* old = g_cvar_cl_Name.stringValue;
        char* next = name;
        while (1) {
            if (*old != *next)
                break;
            if (!*old)
                return;
            ++old;
            ++next;
        }
        ConsoleVariableSetStringByName("cl_name", name);
        if (g_clientRuntime.enabled == 2)
            CommandForwardToServer();
    } else {
        if (g_currentClient->playerState->netName[0] &&
            strcmp(g_currentClient->playerState->netName, "unconnected") &&
            strcmp(g_currentClient->playerState->netName, name))
            ServerBroadcastFormattedPrint(&g_server, 0, 5, "'%s' renamed to '%s'\n",
                                          g_currentClient->playerState->netName, name);
        strncpy(g_currentClient->playerState->netName, name, 128);
        g_networkMessages.NetworkMessageWriteByte(&g_serverReliable, 8);
        g_networkMessages.NetworkMessageWriteByte(&g_serverReliable, g_currentClient - g_pServer_clients);
        g_networkMessages.NetworkMessageWriteString(&g_serverReliable, g_currentClient->playerState->netName);
    }
}

void GameCmdColor() {
    if (g_commandBuffer.CommandArgumentsGetCount() == 1) {
        g_pEngineHost->PrintFormatted(5, "\"color\" is \"%i\"\n", g_cvar_cl_Color.integerValue);
        return;
    }
    int color = atoi(g_commandBuffer.CommandArgumentsGetByIndex(1));
    ServerGameServices& services = g_serverServices;
    if (g_pServer_game_rules && services.GameRulesGetCurrentType() >= 3 && color != 1 && color != 2)
        color = 1;
    int effect = color * 3;
    if (g_commandBuffer.source == 1) {
        ConsoleVariableSetFloatByName("cl_color", (float)color);
        if (g_clientRuntime.enabled == 2)
            CommandForwardToServer();
    } else {
        CEntity* player = ClientEntity(g_currentClient->playerState->clientEntityIndex);
        DropCarriedCtfFlag(player);
        g_currentClient->playerState->persistent[2] = (short)color;
        if (g_pServer_game_rules && services.GameRulesGetCurrentType() >= 3)
            g_currentClient->playerState->persistent[1] = (short)color;
        else
            g_currentClient->playerState->persistent[1] = 0;
        player->boneEffectCount = (unsigned char)effect;
        player->teamNumber = g_currentClient->playerState->persistent[1];
        if (services.GameRulesGetCurrentType() >= 3)
            g_pfnBot_spawn_callback(player, 0);
        g_networkMessages.NetworkMessageWriteByte(&g_serverReliable, 15);
        g_networkMessages.NetworkMessageWriteByte(&g_serverReliable, g_currentClient - g_pServer_clients);
        g_networkMessages.NetworkMessageWriteByte(&g_serverReliable, g_currentClient->playerState->persistent[2]);
        g_networkMessages.NetworkMessageWrite16Bits(&g_serverReliable, g_currentClient->playerState->clientEntityIndex);
    }
}

void HandleNoclipCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_restrictCheats && !g_currentClient->spawnCount)
        return;
    if (g_pServerCurrentClientEntity->movementType != 8) {
        g_noClip = 1;
        g_pServerCurrentClientEntity->movementType = 8;
        ServerQueueCurrentClientFormattedPrint(0, 5, "noclip ON\n");
    } else {
        g_noClip = 0;
        g_pServerCurrentClientEntity->movementType = 3;
        ServerQueueCurrentClientFormattedPrint(0, 5, "noclip OFF\n");
    }
}

void HandleNextMapCommand() {
    char map[64];
    int connect = 0;
    if (!g_nServer_active)
        connect = 1;
    if (g_commandBuffer.source != 1)
        return;
    if (g_mapLoopCount) {
        if (g_mapLoopIndex++ >= g_mapLoopCount)
            g_mapLoopIndex = 0;
        char* name = g_server.GameRulesApplyCurrentMapsLoopEntry();
        if (!name) {
            g_pEngineHost->PrintFormatted(3, "No maps in loop\n");
            return;
        }
        strcpy(map, name);
        App()->ClearGameMemory(0);
    } else {
        strcpy(map, g_serverMapName);
        App()->ClearGameMemory(1);
        for (int i = 0; i < g_nServerMapCycleCount; ++i)
            g_commandBuffer.CommandBufferAppendText(g_serverMapCycle[i]);
    }
    strcpy(g_levelCommand, map);
    strcat(g_levelCommand, "\n");
    g_server.ServerSpawnMap(map);
    if (g_nServer_active) {
        if (connect)
            g_commandBuffer.CommandExecuteText("connect 127.0.0.1", 1);
        g_flMatch_start_time = g_flServer_sim_time;
    }
}

void HandleMapsLoopCommand() {
    char map[64];
    if (g_commandBuffer.source != 1)
        return;
    if (g_commandBuffer.CommandArgumentsGetCount() < 2) {
        g_pEngineHost->PrintFormatted(5, "mapsloop <name> : start a new maps list\n");
        return;
    }
    g_server.GameRulesLoadMapsLoopScript(g_commandBuffer.CommandArgumentsGetByIndex(1));
    if (!g_mapLoopCount)
        return;
    g_demoPlaybackIndex = -1;
    App()->ShutdownServerClients(0);
    g_eKey_dest = 0;
    g_levelCommand[0] = 0;
    for (int i = 0; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
        strcat(g_levelCommand, g_commandBuffer.CommandArgumentsGetByIndex(i));
        strcat(g_levelCommand, " ");
    }
    strcat(g_levelCommand, "\n");
    g_serverActiveFlag = 0;
    strcpy(map, g_commandBuffer.CommandArgumentsGetByIndex(1));
    g_commandBuffer.CommandBufferAppendText("nextmap\n");
}

void HandleLevCommand() {
    char map[64];
    if (g_commandBuffer.source != 1)
        return;
    g_server.GameRulesClearMapsLoop();
    if (g_commandBuffer.CommandArgumentsGetCount() < 2) {
        g_pEngineHost->PrintFormatted(5, "lev <name> [parameters...] : start a new level\n");
        return;
    }
    g_demoPlaybackIndex = -1;
    App()->ShutdownServerClients(0);
    g_eKey_dest = 0;
    if (strlen(g_commandBuffer.CommandArgumentsGetByIndex(1)) >= sizeof(map)) {
        strncpy(map, g_commandBuffer.CommandArgumentsGetByIndex(1), 63);
        map[63] = 0;
    } else {
        strcpy(map, g_commandBuffer.CommandArgumentsGetByIndex(1));
    }
    g_levelCommand[0] = 0;
    for (int i = 0; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
        strcat(g_levelCommand, g_commandBuffer.CommandArgumentsGetByIndex(i));
        strcat(g_levelCommand, " ");
    }
    strcat(g_levelCommand, "\n");
    g_serverActiveFlag = 0;
    App()->ClearGameMemory(0);
    g_server.ServerSpawnMap(map);
    if (!g_nServer_active)
        return;
    if (g_clientRuntime.enabled) {
        strcpy(g_levelArguments, g_szEmptyString);
        for (i = 2; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
            strcat(g_levelArguments, g_commandBuffer.CommandArgumentsGetByIndex(i));
            strcat(g_levelArguments, " ");
        }
        g_commandBuffer.CommandExecuteText("connect 127.0.0.1", 1);
    }
    g_flMatch_start_time = g_flServer_sim_time;
}

void HandleRestartCommand() {
    char map[64];
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(3, "Only the server may restart\n");
        return;
    }
    if (g_commandBuffer.source != 1)
        return;
    strcpy(map, g_serverMapName);
    if (g_commandBuffer.CommandArgumentsGetCount() != 2)
        App()->ClearGameMemory(0);
    else
        App()->ClearGameMemory(1);
    for (int i = 0; i < g_nServerMapCycleCount; ++i)
        g_commandBuffer.CommandBufferAppendText(g_serverMapCycle[i]);
    g_server.ServerSpawnMap(map);
    g_flMatch_start_time = g_flServer_sim_time;
}

void HandleChangeLevelCommand() {
    char map[64];
    if (g_commandBuffer.CommandArgumentsGetCount() != 2) {
        g_pEngineHost->PrintFormatted(5, "changelevel <levelname> : continue game on a new level\n");
        return;
    }
    if (!g_nServer_active || g_nDemo_playing) {
        g_pEngineHost->PrintFormatted(5, "Only the server may changelevel\n");
        return;
    }
    g_server.ServerInvokeActiveClientCallbacks();
    strcpy(map, g_commandBuffer.CommandArgumentsGetByIndex(1));
    App()->ClearGameMemory(0);
    for (int i = 0; i < g_nServerMapCycleCount; ++i)
        g_commandBuffer.CommandBufferAppendText(g_serverMapCycle[i]);
    g_server.restartOrLevelChange = 1;
    g_server.ServerSpawnMap(map);
}

void ClientReconnectCommand() {
    g_clientSignonStage = 0;
    g_flMatch_start_time = g_flServer_sim_time;
}

void HandleConnectCommand() {
    char address[64];
    if (g_commandBuffer.CommandArgumentsGetCount() != 2) {
        g_pEngineHost->PrintFormatted(5, "connect \"name\"\n");
        return;
    }
    g_nServerMapCycleCount = 0;
    g_demoPlaybackIndex = -1;
    if (g_nDemo_playing)
        g_clientRuntime.ClientStopDemoPlayback();
    strcpy(address, g_commandBuffer.CommandArgumentsGetByIndex(1));
    g_clientRuntime.ClientDisconnectAndScheduleNetworkRequest(address);
    ClientReconnectCommand();
}

void HandleDisconnectCommand() {
    g_objectTable.ClearObjectFields4And8();
    g_clientRuntime.ClientDisconnectAndReset("Disconnect", 0);
    if (g_nServer_active)
        App()->ShutdownServerClients(0);
    App()->ClearGameMemory(0);
    g_uiComposite.UiSetMenuState(1);
    g_worldCollision.bsp = 0;
    g_demoPlaybackIndex = -1;
}

void HandleVersionCommand() {
    g_pEngineHost->PrintFormatted(5, "Version %4.2f\n", 2.0);
    g_pEngineHost->PrintFormatted(5, "Exe: 16:13:21 Nov 16 2001\n");
}

static inline void SendChatEvent(CSBotObject* bot, int subtype, CEntity* target, CEntity* source) {
    // Slot60 still has a six-word prototype in the shared entity header.
    const int duration = 0x3e19999a, weight = 0x3f800000; // 0.15f, 1.0f
    IdealEventRecord* event = (IdealEventRecord*)bot->Slot60(38, subtype, duration, weight, 2, 0);
    if (event) {
        event->param = (int)g_chatMessages[g_chatIndex];
        event->SetTarget(target);
        event->SetSource(source);
    }
}

void ServerHandleChatCommand(int teamOnly) {
    int fromServer = 0;
    if (g_commandBuffer.source == 1) {
        if (!g_clientRuntime.enabled) {
            fromServer = 1;
            teamOnly = 0;
        } else {
            CommandForwardToServer();
            return;
        }
    }
    if (g_commandBuffer.CommandArgumentsGetCount() < 2)
        return;
    CClient* sender = g_currentClient;
    int team = sender->playerState->persistent[1];
    char* message = g_commandBuffer.CommandArgumentsGetRawTail();
    if (*message == '"') {
        ++message;
        message[TextLength(message) - 1] = 0;
    }
    char text[256];
    if (!fromServer)
        sprintf(text, "%c%s: ", 1, sender->playerState->netName);
    else
        sprintf(text, "%c<%s> ", 1, g_cvar_hostname.stringValue);
    int available = 254 - TextLength(text);
    if (TextLength(message) > available)
        message[available] = 0;
    strcat(text, message);
    strcat(text, "\n");
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (!client || !client->state || !client->active)
            continue;
        if (g_cvar_TeamPlay.integerValue && teamOnly &&
            client->playerState->persistent[1] != sender->playerState->persistent[1])
            continue;
        g_currentClient = client;
        ServerQueueCurrentClientFormattedPrint(0, 5, text);
    }
    g_currentClient = sender;
    ++g_chatIndex;
    if (g_chatIndex < 0 || g_chatIndex >= 16)
        g_chatIndex = 0;
    strcpy(g_chatMessages[g_chatIndex], text);
    if (!g_nServer_active)
        return;
    CEntity* target = ClientEntity(sender->playerState->clientEntityIndex);
    ShineIntrusiveLink* link = g_botList.next;
    char marker[2];
    marker[0] = (char)254;
    marker[1] = 0;
    char* args = strstr(text, marker);
    if (!args || !*++args)
        return;
    int type, subtype, unused, index;
    int count = sscanf(args, "%i %i %i %i", &type, &subtype, &unused, &index);
    CEntity* source = 0;
    if (index > 0 && index < 1024)
        source = g_ppServer_entities[index];
    if (count != 4 || type != 38)
        return;
    while (link != &g_botList) {
        CSBotObject* bot = (CSBotObject*)((char*)link - 0x4f4);
        link = link->next;
        if (g_cvar_TeamPlay.integerValue && bot->teamNumber != team)
            continue;
        if (source)
            SendChatEvent(bot, subtype, target, source);
        else {
            ShineIntrusiveLink* other = g_botList.next;
            while (other != &g_botList) {
                CSBotObject* member = (CSBotObject*)((char*)other - 0x4f4);
                other = other->next;
                if (g_cvar_TeamPlay.integerValue && member->teamNumber != team)
                    continue;
                SendChatEvent(member, subtype, target, member);
            }
        }
    }
}

void HandleSayCommand() { ServerHandleChatCommand(0); }

void HandleMessageCommand() {
    g_messageActive = 1;
    g_teamMessage = 0;
}

void HandleTeamMessageCommand() {
    g_messageActive = 1;
    g_teamMessage = 1;
}

void HandleJoinMenuCommand() { g_joinMenu = 1; }
void HandleBotCommand() { g_botMenu = 1; }
void HandleTauntCommand() { g_tauntMenu = 1; }
void HandleSayTeamCommand() { ServerHandleChatCommand(1); }

void HandleKillCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_pServerCurrentClientEntity->health <= 0.0f) {
        ServerQueueCurrentClientFormattedPrint(0, 5, "Can't suicide -- allready dead!\n");
        return;
    }
    if (g_pfnClient_disconnect_callback)
        g_pfnClient_disconnect_callback(g_pServerCurrentClientEntity);
}

void HandlePauseCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (!g_cvar_Pausable.numericValue) {
        ServerQueueCurrentClientFormattedPrint(0, 5, "Pause not allowed.\n");
        return;
    }
    int count = 0;
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client)
        if (client->state && client->active)
            ++count;
    if (count > 1)
        return;
    g_serverPaused ^= 1;
    if (g_serverPaused)
        ServerBroadcastFormattedPrint(&g_server, 0, 5, "%s paused the game\n", g_pServerCurrentClientEntity->playerState->netName);
    else
        ServerBroadcastFormattedPrint(&g_server, 0, 5, "%s unpaused the game\n", g_pServerCurrentClientEntity->playerState->netName);
    g_networkMessages.NetworkMessageWriteByte(&g_serverReliable, 18);
    g_networkMessages.NetworkMessageWriteByte(&g_serverReliable, g_serverPaused);
}

void ServerSpawnClientCommand() {
    SHINE_GUARD("CRealShineApp::mfSpawn_f") {
        if (g_commandBuffer.source == 1) {
            g_pEngineHost->PrintFormatted(5, "spawn is not valid from the console\n");
            return;
        }
        // The catch handler reports these original source line numbers.
        g_spawnCommandLine = 1131;
        if (g_currentClient->active) {
            g_pEngineHost->PrintFormatted(5, "Spawn not valid -- allready spawned\n");
            return;
        }
        if (g_serverAwaitingBegin)
            g_serverPaused = 0;
        else {
            CEntity* ent = ClientEntity(g_currentClient->playerState->clientEntityIndex);
            g_spawnCommandLine = 1147;
            ent->playerState->spawnTime = g_flServer_sim_time;
            g_flServer_game_time = g_flServer_sim_time;
            g_spawnCommandLine = 1153;
            ent->teamNumber = ent->playerState->persistent[1];
            if (g_pfnBot_spawn_callback) {
                g_spawnCommandLine = 1156;
                g_pfnBot_spawn_callback(ent, 0);
                g_currentClient->rateOrProtocol = 1;
            }
        }
        g_spawnCommandLine = 1162;
        ShineSizeBuffer* msg = ClientMessage();
        CClient* client = g_pServer_clients;
        for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
            g_spawnCommandLine = 1168;
            g_networkMessages.NetworkMessageWriteByte(msg, 8);
            g_spawnCommandLine = 1169;
            g_networkMessages.NetworkMessageWriteByte(msg, i);
            if (client->playerState)
                g_networkMessages.NetworkMessageWriteString(msg, client->playerState->netName);
            else
                g_networkMessages.NetworkMessageWriteString(msg, g_szEmptyString);
            g_spawnCommandLine = 1174;
            g_networkMessages.NetworkMessageWriteByte(msg, 15);
            g_spawnCommandLine = 1175;
            g_networkMessages.NetworkMessageWriteByte(msg, i);
            if (client->playerState) {
                g_spawnCommandLine = 1178;
                g_networkMessages.NetworkMessageWriteByte(msg, client->playerState->persistent[2]);
                g_spawnCommandLine = 1179;
                g_networkMessages.NetworkMessageWrite16Bits(msg, client->playerState->clientEntityIndex);
            } else {
                g_spawnCommandLine = 1183;
                g_networkMessages.NetworkMessageWriteByte(msg, 0);
                g_spawnCommandLine = 1184;
                g_networkMessages.NetworkMessageWrite16Bits(msg, 0);
            }
        }
        ShineIntrusiveLink* head = &g_botList;
        ShineIntrusiveLink* link = head->next;
        while (link != head) {
            CSBotObject* bot = (CSBotObject*)((char*)link - 0x4f4);
            link = link->next;
            int slot = bot->botSlot + g_nServer_max_clients;
            g_networkMessages.NetworkMessageWriteByte(msg, 8);
            g_networkMessages.NetworkMessageWriteByte(msg, slot);
            g_spawnCommandLine = 1197;
            g_networkMessages.NetworkMessageWriteString(msg, bot->playerState->netName);
            g_networkMessages.NetworkMessageWriteByte(msg, 15);
            g_networkMessages.NetworkMessageWriteByte(msg, slot);
            g_spawnCommandLine = 1200;
            g_networkMessages.NetworkMessageWriteByte(msg, bot->playerState->persistent[2]);
            g_spawnCommandLine = 1201;
            g_networkMessages.NetworkMessageWrite16Bits(msg, bot->playerState->clientEntityIndex);
        }
        for (i = 0; i < 256; ++i) {
            if (g_apszServer_lightstyle_strings[i]) {
                g_spawnCommandLine = 1209;
                g_networkMessages.NetworkMessageWriteByte(msg, 7);
                g_spawnCommandLine = 1210;
                g_networkMessages.NetworkMessageWriteByte(msg, (char)i);
                g_spawnCommandLine = 1211;
                g_networkMessages.NetworkMessageWriteString(msg, g_apszServer_lightstyle_strings[i]);
            }
        }
        CEntity* player = ClientEntity(g_currentClient - g_pServer_clients + 1);
        g_spawnCommandLine = 1225;
        player->playerState->viewAngles[0] = player->angles[0];
        g_spawnCommandLine = 1226;
        player->playerState->viewAngles[1] = player->angles[1];
        g_spawnCommandLine = 1227;
        player->playerState->viewAngles[2] = 0;
        g_spawnCommandLine = 1229;
        g_server.ServerQueueClientObjectBaselines(g_currentClient);
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_spawnCommandLine);
        throw;
    }
}

void HandlePrespawnCommand() {
    if (g_commandBuffer.source == 1) {
        g_pEngineHost->PrintFormatted(5, "prespawn is not valid from the console\n");
        return;
    }
    if (g_currentClient->active) {
        g_pEngineHost->PrintFormatted(5, "prespawn not valid -- allready spawned\n");
        return;
    }
    ShineSizeBuffer* msg = &g_currentClient->connection->channel.queuedReliable;
    g_networkMessages.NetworkMessageWriteByte(msg, 19);
    g_networkMessages.NetworkMessageWriteByte(msg, 2);
}

void HandleBeginClientGameCommand() {
    if (g_commandBuffer.source == 1) {
        g_pEngineHost->PrintFormatted(5, "begin is not valid from the console\n");
        return;
    }
    ShineSizeBuffer* msg = &g_currentClient->connection->channel.queuedReliable;
    DispatchPlayerWeaponAction(ClientEntity(g_currentClient->playerState->clientEntityIndex));
    g_server.ServerBuildClientSnapshot(ClientEntity(g_currentClient->playerState->clientEntityIndex), msg);
    g_currentClient->active = 1;
    g_serverAwaitingBegin = 0;
}

void CmdGiveItem() {
    if (g_commandBuffer.CommandArgumentsGetCount() < 2)
        return;
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    if (g_cvar_Developer.integerValue < 1) {
        g_pEngineHost->PrintFormatted(3, "Cheat codes are disabled\n");
        return;
    }
    CPlayerState* ps = g_currentClient->playerState;
    CEntity* ent = ClientEntity(ps->clientEntityIndex);
    int amount = 0;
    if (ps && ps->stats[Stat::Health] <= 0)
        return;
    if (g_commandBuffer.CommandArgumentsGetCount() >= 3)
        amount = abs(atoi(g_commandBuffer.CommandArgumentsGetByIndex(2)));
    // At 1014066e the original reads the stack slot reserved by push ecx
    // without first writing it on the successful lookup path.
    int all;
    CItemDef* item = FindItemDefinitionByClassName(g_commandBuffer.CommandArgumentsGetByIndex(1));
    if (!item) {
        if (_stricmp(g_commandBuffer.CommandArgumentsGetByIndex(1), "all")) {
            g_pEngineHost->PrintFormatted(5, "Unknown item '%s'\n", g_commandBuffer.CommandArgumentsGetByIndex(1));
            return;
        }
        all = 1;
    }
    if (all) {
        ps->stats[Stat::WeaponMask] = -1;
        item = FindItemDefinitionByClassName("ammo_bullets");
        if (item) ps->ammo[3] = item->maxQuantity;
        item = FindItemDefinitionByClassName("ammo_shells");
        if (item) ps->ammo[0] = item->maxQuantity;
        item = FindItemDefinitionByClassName("ammo_grenades");
        if (item) ps->ammo[4] = item->maxQuantity;
        item = FindItemDefinitionByClassName("ammo_rockets");
        if (item) ps->ammo[1] = item->maxQuantity;
        item = FindItemDefinitionByClassName("ammo_cells");
        if (item) ps->ammo[2] = item->maxQuantity;
        item = FindItemDefinitionByClassName("ammo_slugs");
        if (item) ps->ammo[5] = item->maxQuantity;
        item = FindItemDefinitionByClassName("ammo_elektra");
        if (item) ps->ammo[6] = item->maxQuantity;
        if (ent->health < 100.0f) {
            ent->health = 100.0f;
            ps->stats[Stat::Health] = 100;
        }
    } else {
        if (item->type == ITEM_WEAPON) {
            // The single-weapon give path selects the ownership bit by ammo type.
            ps->stats[Stat::WeaponMask] |= 1 << item->ammoType;
            if (!item->ammoName)
                return;
            item = FindItemDefinitionByClassName(item->ammoName);
        }
        if (item->type == ITEM_AMMO) {
            if (!amount)
                amount = item->pickupAmount;
            ps->ammo[item->ammoType] += amount;
            if (ps->ammo[item->ammoType] > item->maxQuantity)
                ps->ammo[item->ammoType] = item->maxQuantity;
        }
    }
}

void HandleDropCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() < 2)
        return;
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    CPlayerState* ps = g_currentClient->playerState;
    CItemDef* item = FindItemDefinitionByClassName(g_commandBuffer.CommandArgumentsGetByIndex(1));
    if (item && item->type == ITEM_WEAPON)
        SpawnDroppedItemEntity(g_ppServer_entities[ps->clientEntityIndex], item);
}

static inline int LookupKey(char* name) {
    if (strlen(name) == 1)
        return *name;
    for (int i = 0; g_bindingKeyNames[i].name; ++i)
        if (!_stricmp(name, g_bindingKeyNames[i].name))
            return g_bindingKeyNames[i].code;
    return -1;
}

void HandleBindCommand() {
    char command[256];
    if (g_commandBuffer.CommandArgumentsGetCount() < 3) {
        StatusPrintToLocalConsole("Use: bind <key> <action>\n");
        return;
    }
    char* name = g_commandBuffer.CommandArgumentsGetByIndex(1);
    strcpy(command, g_commandBuffer.CommandArgumentsGetByIndex(2));
    for (int i = 3; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
        strcat(command, " ");
        strcat(command, g_commandBuffer.CommandArgumentsGetByIndex(i));
    }
    if (strlen(name) == 1) {
        g_objectTable.InputRegisterKeyBinding(*name, 0, command, 0, command);
        return;
    }
    for (i = 0; g_bindingKeyNames[i].name; ++i)
        if (!_stricmp(name, g_bindingKeyNames[i].name)) {
            g_objectTable.InputRegisterKeyBinding(g_bindingKeyNames[i].code, 0, command, 0, command);
            return;
        }
    g_pEngineHost->PrintFormatted(3, "'%s' isn't a key\n", name);
}

void InputIsBoundCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() < 2) {
        StatusPrintToLocalConsole("Use: IsBinded <key>\n");
        return;
    }
    char* name = g_commandBuffer.CommandArgumentsGetByIndex(1);
    int key = LookupKey(name);
    if (key < 0) {
        g_pEngineHost->PrintFormatted(3, "'%s' isn't a key\n", name);
        return;
    }
    if (key > g_objectTable.lastKey) {
        StatusPrintToLocalConsole("'%s' is not binded\n", name);
        return;
    }
    InputBinding* binding = static_cast<InputBinding**>(g_inputKeyBindings.data)[key];
    if (!binding) {
        StatusPrintToLocalConsole("'%s' is not binded\n", name);
        return;
    }
    StatusPrintToLocalConsole("'%s' is binded to '%s'\n", name, binding->command);
}

void InputUnbindCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() < 2) {
        StatusPrintToLocalConsole("Use: UnBind <key>\n");
        return;
    }
    char* name = g_commandBuffer.CommandArgumentsGetByIndex(1);
    int key = LookupKey(name);
    if (key < 0) {
        g_pEngineHost->PrintFormatted(3, "'%s' isn't a key\n", name);
        return;
    }
    if (key > g_objectTable.lastKey) {
        StatusPrintToLocalConsole("'%s' is not binded\n", name);
        return;
    }
    if (!static_cast<InputBinding**>(g_inputKeyBindings.data)[key]) {
        StatusPrintToLocalConsole("'%s' is not binded\n", name);
        return;
    }
    g_objectTable.InputClearKeyBindingChain(key);
}

void HandleStartDemosCommand() {
    if (!g_clientRuntime.enabled)
        return;
    int count = g_commandBuffer.CommandArgumentsGetCount() - 1;
    if (count > 8) {
        g_pEngineHost->PrintFormatted(5, "Max %i demos in demoloop\n", 8);
        count = 8;
    }
    g_pEngineHost->PrintFormatted(5, "%i demo(s) in loop\n", count);
    for (int i = 1; i < count + 1; ++i)
        strncpy(g_demoNames[i - 1], g_commandBuffer.CommandArgumentsGetByIndex(i), 15);
    if (!g_nServer_active && g_demoPlaybackIndex != -1 && !g_nDemo_playing) {
        g_demoPlaybackIndex = 0;
        g_clientRuntime.ClientQueueNextDemoPlayback();
    } else {
        g_demoPlaybackIndex = -1;
    }
}

void HandleDemosCommand() {
    if (!g_clientRuntime.enabled)
        return;
    if (g_demoPlaybackIndex == -1)
        g_demoPlaybackIndex = 1;
    g_clientRuntime.ClientQueueNextDemoPlayback();
}

void HandleStopDemoCommand() {
    if (g_clientRuntime.enabled && g_nDemo_playing)
        g_clientRuntime.ClientStopDemoPlayback();
}

void HandleStatMemCommand() { static_cast<CMemoryPool*>(g_pMemoryAllocator)->DumpStatus(); }
extern "C" CEntity* __cdecl ServerAllocateGenericIndexedObject();

void ListMapsCommand() {
    char path[128], title[128], pattern[128];
    CommandFindData file;
    g_pRealShineApp->BuildPath(g_levelSearchPattern, g_mapDirectory, pattern);
    PathCopyWithBackslashes(pattern, pattern);
    long search = _findfirst(pattern, &file);
    if (search == -1) {
        g_pEngineHost->PrintFormatted(5, "Maps coluldn't be found in directory <%s>\n", g_mapDirectory);
        return;
    }
    g_pEngineHost->PrintFormatted(5, "Maps list from directory <%s>  ...\n", g_mapDirectory);
    g_pEngineHost->PrintFormatted(5, "Name\\t200 Len\\t340 Title\n");
    g_pEngineHost->PrintFormatted(5, "-----\\t200 ----\\t340 ------\n");
    do {
        if ((file.attributes & 16) || file.name[0] == '.')
            continue;
        g_idealFallbackPool.ServerInitializeGameImportsAndItemCount();
        strcpy(path, g_mapDirectory);
        // The original tests the terminator both times.
        if (path[strlen(path)] != '\\' || path[strlen(path)] != '/')
            strcat(path, "/");
        strcat(path, file.name);
        _iobuf* fp = fopen(path, "r");
        if (!fp)
            continue;
        fseek(fp, 0, 2);
        long length = ftell(fp);
        if (!length) {
            fclose(fp);
            continue;
        }
        fclose(fp);
        CResourceFile* map = new CResourceFile(path);
        strcpy(title, "\\b255/255/0/255| {No name}");
        int header[2];
        if (!map->ResourceFileOpenAndReadDirectory(1))
            strcpy(title, "\\b255/0/0/255| (Isn't map file)");
        else if (map->ReadNamedIntoBuffer("SHeader", header) != 8)
            strcpy(title, "\\b255/0/0/255| (Isn't slv file)");
        else {
            for (int i = 0; i < 2; ++i)
                header[i] = g_pfnLittle_long(header[i]);
            if (header[0] != 0x50534253)
                strcpy(title, "\\b255/0/0/255| (Isn't a .slv file)");
            else if (header[1] != 50 && header[1] != 51)
                strcpy(title, "\\b255/0/0/255| (Wrong version)");
            else {
                map->ReadNamedToCache("SObjects");
                char* data = (char*)map->GetNamedBuffer("SObjects");
                g_allowMapCvarOverrides = 0;
                CSObjectParser parser;
                while (1) {
                    if (!data)
                        break;
                    CEntity* entity = ServerAllocateGenericIndexedObject();
                    parser.Reset();
                    data = parser.Parse(data);
                    entity->ApplyMapKeyValuePairs(&parser);
                    if (!_stricmp(entity->className, "worldspawn")) {
                        if (entity->message)
                            strcpy(title, entity->message);
                        entity->ServerDestroyIndexedObject();
                        break;
                    }
                    int number = entity->number;
                    entity->ServerDestroyIndexedObject();
                    g_entityFreeTimes[number] = g_flServer_game_time - 2.1;
                }
                g_allowMapCvarOverrides = 1;
            }
        }
        map->Clear();
        if (map) {
            map->Release();
            operator delete(map);
        }
        g_pEngineHost->PrintFormatted(5, "%s\\t200 %.3fk\\t340 %s\n", file.name, length / 1024.0, title);
    } while (_findnext(search, &file) != -1);
    g_pEngineHost->PrintFormatted(5, "--- End list ---\n\n");
}

void HandleToggleMenuCommand() { g_uiComposite.UiSetMenuState(1); }

void ServerScoreCommand() {
    if (!g_nServer_active) {
        CommandForwardToServer();
        return;
    }
    char text[1024], line[256];
    memset(text, 0, sizeof(text));
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (client->state && client->playerState) {
            wsprintfA(line, "%s  %i\n", client->playerState->netName, client->playerState->frags);
            strcat(text, line);
        }
    }
    if (g_commandBuffer.source != 0) {
        g_pEngineHost->PrintFormatted(5, text);
        return;
    }
    ShineSizeBuffer* msg = &g_pServerCurrentClientEntity->client->connection->channel.queuedReliable;
    g_networkMessages.NetworkMessageWriteByte(msg, 4);
    g_networkMessages.NetworkMessageWriteByte(msg, 0);
    g_networkMessages.NetworkMessageWriteByte(msg, 5);
    g_networkMessages.NetworkMessageWriteString(msg, text);
}

void HandleSelectWeaponByIndexCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() != 2)
        return;
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    CPlayerState* ps = g_currentClient->playerState;
    int weapon = atoi(g_commandBuffer.CommandArgumentsGetByIndex(1));
    if (ps->stats[Stat::WeaponMask] & (1 << weapon))
        SelectEntityNextWeapon(ClientEntity(ps->clientEntityIndex), weapon);
}

void HandleSelectPreviousWeaponCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    CPlayerState* ps = g_currentClient->playerState;
    if (ps->stats[Stat::Weapon] <= 0)
        ps->stats[Stat::Weapon] = 0;
    int current = ps->stats[Stat::Weapon];
    int weapon;
    CItemDef* item = 0;
    for (int i = 1; i < 256; ++i) {
        weapon = (current + 256 - i) % 256;
        if (g_items[weapon].type == ITEM_WEAPON && (ps->stats[Stat::WeaponMask] & (1 << weapon)) &&
            GetPlayerWeaponAmmoCount(ClientEntity(ps->clientEntityIndex), &g_items[weapon])) {
            item = &g_items[weapon];
            break;
        }
    }
    if (item)
        SelectEntityNextWeapon(ClientEntity(ps->clientEntityIndex), weapon);
}

void HandleSelectNextWeaponCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    CPlayerState* ps = g_currentClient->playerState;
    int current = ps->stats[Stat::Weapon];
    int weapon;
    CItemDef* item = 0;
    for (int i = 1; i < 256; ++i) {
        weapon = (current + i) % 256;
        if (g_items[weapon].type == ITEM_WEAPON && (ps->stats[Stat::WeaponMask] & (1 << weapon)) &&
            GetPlayerWeaponAmmoCount(ClientEntity(ps->clientEntityIndex), &g_items[weapon])) {
            item = &g_items[weapon];
            break;
        }
    }
    if (item)
        SelectEntityNextWeapon(ClientEntity(ps->clientEntityIndex), weapon);
}

void HandleZoomOnCommand() {
    if (g_commandBuffer.source == 1) {
        g_zoomed = 1;
        g_zoomTime = g_flClient_game_time;
        CommandForwardToServer();
    }
    if (g_commandBuffer.source == 0)
        g_currentClient->playerState->weaponStateTime = 22.0f;
}

static inline float FloatValue(NetworkCvar& variable) {
    return variable.numericValue;
}

void HandleZoomOffCommand() {
    if (g_commandBuffer.source == 1) {
        g_zoomed = 0;
        g_zoomTime = g_flClient_game_time;
        CommandForwardToServer();
    }
    if (g_commandBuffer.source == 0)
        g_currentClient->playerState->weaponStateTime = FloatValue(g_cvar_fov);
}

void HandleGetMasterDataCommand() {
    if (g_commandBuffer.source == 1) {
        if (Network().masterQueryActive) {
            g_commandBuffer.CommandExecuteText("stopmasterdata", 1);
            g_commandBuffer.CommandBufferAppendText("getmasterdata\n");
        } else {
            Network().NetworkBeginMasterListQuery();
        }
    }
}

void HandleStopMasterDataCommand() {
    if (g_commandBuffer.source == 1)
        Network().masterQueryActive = 0;
}

void PrintConsoleGradientText(int r1, int g1, int b1, int a1, int r2, int g2, int b2, int a2, char* text) {
    if (!text)
        return;
    char buffer[64];
    float step = 4.0f / (int)strlen(text);
    float r = (float)(r1 & 255), g = (float)(g1 & 255);
    float b = (float)(b1 & 255), a = (float)(a1 & 255);
    float dr = ((r2 & 255) - r) * step, dg = ((g2 & 255) - g) * step;
    float db = ((b2 & 255) - b) * step, da = ((a2 & 255) - a) * step;
    char ch;
    while ((ch = *text++) != 0) {
        sprintf(buffer, "\\b%i/%i/%i/%i|%c", (int)r, (int)g, (int)b, (int)a, ch);
        g_pEngineHost->PrintFormatted(5, "%s", buffer);
        if (!(ch = *text++))
            return;
        g_pEngineHost->PrintFormatted(5, "%c", ch);
        if (!(ch = *text++))
            return;
        g_pEngineHost->PrintFormatted(5, "%c", ch);
        if (!(ch = *text++))
            return;
        g_pEngineHost->PrintFormatted(5, "%c", ch);
        r += dr;
        g += dg;
        b += db;
        a += da;
    }
}

void PrintWaypointReferenceMapHelp() {
    for (char** line = g_waypointHelp; *line; ++line)
        PrintConsoleGradientText(255, 255, 125, 255, 0, 125, 255, 255, *line);
}

void CmdWriteWaypointMap() {
    SHINE_GUARD("CRealShineApp::mfBuildRMap_f") {
        char time[128], path[256], name[256];
        PrintWaypointReferenceMapHelp();
        g_dwWaypointDebugDumpFlags = 0;
        if (!g_nServer_active) {
            g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
            return;
        }
        g_pEngineHost->PrintFormatted(5, "Building reference map for level %s\n", g_serverMapName);
        strcpy(name, g_serverMapName);
        strcat(name, "_rmp.map");
        if (g_commandBuffer.CommandArgumentsGetCount() >= 2) {
            for (int i = 1; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
                if (!_strnicmp("n=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2)) {
                    strcpy(name, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
                } else if (!_strnicmp("d=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2)) {
                    g_pEngineHost->PrintFormatted(5, "The option 'd' is found: the debug markers are created\n");
                    if (strlen(g_commandBuffer.CommandArgumentsGetByIndex(i)) == 2)
                        g_dwWaypointDebugDumpFlags = 1;
                    else {
                        switch (g_commandBuffer.CommandArgumentsGetByIndex(i)[2]) {
                        case '0': g_dwWaypointDebugDumpFlags = 0; break;
                        case '2': g_dwWaypointDebugDumpFlags = 2; break;
                        case '3': g_dwWaypointDebugDumpFlags = 3; break;
                        case '4': g_dwWaypointDebugDumpFlags = 4; break;
                        case '5': g_dwWaypointDebugDumpFlags = 5; break;
                        case '6': g_dwWaypointDebugDumpFlags = 6; break;
                        case '7': g_dwWaypointDebugDumpFlags = 7; break;
                        default: g_dwWaypointDebugDumpFlags = 1; break;
                        }
                    }
                }
            }
        }
        g_pRealShineApp->BuildPath(name, g_botMapDirectory, path);
        _strtime(time);
        g_sBotWaypointGraph.RebuildWaypointReferenceMap();
        g_pEngineHost->PrintFormatted(5, "Writing map at file  %s...", path);
        g_sBotWaypointGraph.DumpWaypointGraphToFile(path);
        g_pEngineHost->PrintFormatted(5, "ok\n");
        g_waypointLoadTime = g_flServer_game_time;
    } SHINE_UNGUARD
}

void CmdSaveWaypointMap() {
    char name[256], path[256];
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    if (!g_idealWaypointCount) {
        g_pEngineHost->PrintFormatted(5, "The map is empty...\n");
        return;
    }
    g_pEngineHost->PrintFormatted(5, "Saving reference map for level %s\n", g_serverMapName);
    strcpy(name, g_serverMapName);
    strcat(name, "_rmp.map");
    if (g_commandBuffer.CommandArgumentsGetCount() >= 2) {
        for (int i = 1; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
            if (!_strnicmp("n=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2)) {
                strcpy(name, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            } else if (!_strnicmp("d=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2)) {
                g_pEngineHost->PrintFormatted(5, "The option 'd' is found: the debug markers are created\n");
                if (strlen(g_commandBuffer.CommandArgumentsGetByIndex(i)) == 2)
                    g_dwWaypointDebugDumpFlags = 1;
                else {
                    switch (g_commandBuffer.CommandArgumentsGetByIndex(i)[2]) {
                    case '0': g_dwWaypointDebugDumpFlags = 0; break;
                    case '2': g_dwWaypointDebugDumpFlags = 2; break;
                    case '3': g_dwWaypointDebugDumpFlags = 3; break;
                    case '4': g_dwWaypointDebugDumpFlags = 4; break;
                    case '5': g_dwWaypointDebugDumpFlags = 5; break;
                    case '6': g_dwWaypointDebugDumpFlags = 6; break;
                    case '7': g_dwWaypointDebugDumpFlags = 7; break;
                    default: g_dwWaypointDebugDumpFlags = 1; break;
                    }
                }
            }
        }
    }
    g_pRealShineApp->BuildPath(name, g_botMapDirectory, path);
    g_pEngineHost->PrintFormatted(5, "Writing map at file  %s...", path);
    g_sBotWaypointGraph.DumpWaypointGraphToFile(path);
    g_pEngineHost->PrintFormatted(5, "ok\n");
}

void BuildAllWaypointMaps() {
    if (g_commandBuffer.source != 1)
        return;
    char pattern[128];
    CommandFindData file;
    g_pRealShineApp->BuildPath(g_mapPattern, g_mapDirectory, pattern);
    PathCopyWithBackslashes(pattern, pattern);
    g_demoPlaybackIndex = -1;
    g_pEngineHost->PrintFormatted(3, "Executing this command may leave your own copy of Hired Team:trial in unworkable state, you should reinstall it from CD then. \n");
    if (g_cvar_Developer.numericValue < 2.0f) {
        g_pEngineHost->PrintFormatted(5, "variable \"developer\" is non 2 - command not executed\n");
        return;
    }
    long search = _findfirst(pattern, &file);
    if (search == -1) {
        g_pEngineHost->PrintFormatted(5, "Maps coluldn't be found in directory <%s>\n", g_mapDirectory);
        return;
    }
    do {
        if (!(file.attributes & 16) && file.name[0] != '.') {
            App()->ShutdownServerClients(0);
            App()->ClearGameMemory(0);
            g_server.ServerSpawnMap(file.name);
            if (!g_nServer_active) {
                g_eKey_dest = 1;
            } else {
                CmdWriteWaypointMap();
                App()->ShutdownServerClients(0);
            }
        }
    } while (_findnext(search, &file) != -1);
    g_pEngineHost->PrintFormatted(5, "--- End list ---\n\n");
}

void CmdLoadWaypointMap() {
    char name[256];
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    g_pEngineHost->PrintFormatted(5, "Ref_Map.mfReset... \n");
    g_sBotWaypointGraph.ClearWaypointNodesClustersAndGrid();
    strcpy(name, g_serverMapName);
    strcat(name, "_rmp.map");
    if (g_commandBuffer.CommandArgumentsGetCount() >= 2)
        for (int i = 1; i < g_commandBuffer.CommandArgumentsGetCount(); ++i)
            if (!_strnicmp("n=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                strcpy(name, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
    g_sBotWaypointGraph.LoadWaypointReferenceMap(name);
    g_waypointLoadTime = g_flServer_game_time;
}

void CmdLinkSpecialEntitiesToWaypoints() {
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    g_sBotWaypointGraph.LinkSpecialEntitiesToWaypoints();
}

void CmdClearAllWaypointNodeLinks() {
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    g_sBotWaypointGraph.ClearAllWaypointNodeLinks();
}

void PrintBotCreationBanner() {
    for (char** line = g_botHelp; *line; ++line)
        PrintConsoleGradientText(255, 255, 125, 255, 0, 125, 255, 255, *line);
}

struct CommandBotModel {
    virtual void Slot00(); virtual void Slot04(); virtual void Slot08(); virtual void Slot0c();
    virtual void Slot10(); virtual void Slot14(); virtual void Slot18(); virtual void Slot1c();
    virtual void Slot20(); virtual void Slot24(); virtual void Slot28(); virtual void Slot2c();
    virtual void Slot30(); virtual void Slot34(); virtual void Slot38(); virtual void Slot3c();
    virtual void Slot40(); virtual void Slot44(); virtual void Slot48(); virtual void Slot4c();
    virtual void Slot50(); virtual void Slot54(); virtual void Slot58(); virtual void Slot5c();
    virtual void Slot60(); virtual int GetGroupCount(int);
};
extern "C" char*** g_modelTable;
extern "C" CEntity* __cdecl SelectFallbackPlayerSpawnPoint(int);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

// VC6 inlines the common parser and specializes each callback. The bornbot
// path uses the fallback string pool and places the bot in front of the player.
static __forceinline void SpawnConsoleBot(int born) {
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    unsigned char available[48];
    memset(available, 1, sizeof(available));
    ShineIntrusiveLink* link = g_botList.next;
    while (link != &g_botList) {
        CSBotObject* other = (CSBotObject*)((char*)link - 0x4f4);
        link = link->next;
        available[other->botSlot] = 0;
    }
    int slot = -1;
    for (int k = 0; k < 48; ++k)
        if (available[k]) {
            slot = k;
            break;
        }
    if (slot == -1) {
        g_pEngineHost->PrintFormatted(5, "Hmmm... Too many bots on map...\n");
        return;
    }
    if (!g_sBotWaypointGraph.IsWaypointGraphLoadedForCurrentMap()) {
        g_pEngineHost->PrintFormatted(5, "Ref_Map.mfReset... \n");
        g_sBotWaypointGraph.ClearWaypointNodesClustersAndGrid();
        char path[256];
        strcpy(path, g_serverMapName);
        strcat(path, "_rmp.map");
        g_sBotWaypointGraph.LoadWaypointReferenceMap(path);
        g_waypointLoadTime = g_flServer_game_time;
    }
    char file[128] = { g_szEmptyString[0] };
    char name[128] = { g_szEmptyString[0] };
    char teamText[128] = { g_szEmptyString[0] };
    char model[128] = { g_szEmptyString[0] };
    char skill[128] = { g_szEmptyString[0] };
    char colorText[128] = { g_szEmptyString[0] };
    unsigned char named = 0, withFile = 0;
    int team = -1;
    unsigned char god = 0;
    if (g_commandBuffer.CommandArgumentsGetCount() > 1) {
        for (int i = 1; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
            if (!_strnicmp("f=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2)) {
                withFile = 1;
                strcpy(file, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            } else if (!_strnicmp("t=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2)) {
                strcpy(teamText, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
                team = atoi(teamText);
            } else if (!_strnicmp("n=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2)) {
                named = 1;
                strcpy(name, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            } else if (!_strnicmp("s=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                strcpy(skill, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            else if (!_strnicmp("m=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                strcpy(model, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            else if (!_strnicmp("c=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                strcpy(colorText, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            else if (!_strnicmp("g=1", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                god = 1;
            else if (!_strnicmp("/?", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                goto help;
            else {
                if (!named)
                    strcpy(name, g_commandBuffer.CommandArgumentsGetByIndex(i));
                if (!withFile)
                    strcpy(file, g_commandBuffer.CommandArgumentsGetByIndex(i));
            }
        }
        CSVPIdealBotObject* bot = (CSVPIdealBotObject*)g_server.ServerAllocateIndexedObjectByType(41, 2, 0);
        bot->botSlot = slot;
        if (*skill) {
            bot->skillDigits = ((CIdealWorld*)&bot->world)->InternIdealStringWithEscapes(skill);
            if (!bot->skillDigits)
                bot->skillDigits = g_idealFallbackPool.InternStringAndDecodeNewlines(skill);
        }
        bot->target = 0;
        strcpy(g_serverMapCycle[g_nServerMapCycleCount], "bot ");
        strcat(g_serverMapCycle[g_nServerMapCycleCount], g_commandBuffer.rawTail);
        if (!*file && !*name) {
            strcpy(file, "mario");
            strcpy(name, bot->BotChooseRandomUnusedName());
            strcat(g_serverMapCycle[g_nServerMapCycleCount], " n=");
            strcat(g_serverMapCycle[g_nServerMapCycleCount], name);
        } else if (*name && !*file)
            strcpy(file, name);
        else {
            if (!*name) {
                if (!born)
                    strcpy(name, bot->BotChooseRandomUnusedName());
                strcat(g_serverMapCycle[g_nServerMapCycleCount], " n=");
                strcat(g_serverMapCycle[g_nServerMapCycleCount], name);
                if (born)
                    strcpy(name, bot->BotChooseRandomUnusedName());
            }
            if (!*file)
                strcpy(file, "mario");
        }
        strcat(g_serverMapCycle[g_nServerMapCycleCount], "\n");
        ++g_nServerMapCycleCount;
        if (born) {
            bot->target = g_idealFallbackPool.InternStringAndDecodeNewlines(name);
            bot->aiFile = g_idealFallbackPool.InternStringAndDecodeNewlines(file);
        } else {
            CIdealWorld* world = (CIdealWorld*)&bot->world;
            bot->target = world->InternIdealStringWithEscapes(name);
            if (!bot->target)
                bot->target = g_idealFallbackPool.InternStringAndDecodeNewlines(name);
            bot->aiFile = world->InternIdealStringWithEscapes(file);
            if (!bot->aiFile)
                bot->aiFile = g_idealFallbackPool.InternStringAndDecodeNewlines(file);
        }
        CEntity* spot = SelectFallbackPlayerSpawnPoint(1);
        bot->origin[0] = spot->origin[0];
        bot->origin[1] = spot->origin[1];
        bot->origin[2] = spot->origin[2] + 1.0f;
        bot->angles[0] = spot->angles[0];
        bot->angles[1] = spot->angles[1];
        bot->angles[2] = spot->angles[2];
        if (bot->playerState)
            delete bot->playerState;
        CPlayerState* ps = bot->playerState = new CPlayerState;
        memset(ps, 0, sizeof(*ps));
        int color;
        unsigned char withColor = 0;
        if (team < 0 && *colorText) {
            color = atoi(colorText);
            withColor = 1;
            if (color < 0)
                color = 0;
        } else
            color = team;
        ServerGameServices& services = g_serverServices;
        if (g_pServer_game_rules && services.GameRulesGetCurrentType() >= 3 && color != 1 && color != 2)
            color = 2;
        ps->persistent[2] = color;
        int effect = color * 3;
        if (g_pServer_game_rules && services.GameRulesGetCurrentType() >= 3) {
            if (born && team != 2) {
                team = color = 1;
                effect = color * 3;
            }
            ps->persistent[1] = team;
        } else
            ps->persistent[1] = 0;
        ps->persistent[2] = color;
        bot->boneEffectCount = effect;
        bot->teamNumber = ps->persistent[1];
        if (*model) {
            _strlwr(model);
            if (!strstr(model, "players/") && !strstr(model, "players\\")) {
                strcpy(ps->modelName, "players/");
                strcat(ps->modelName, model);
            } else
                strncpy(ps->modelName, model, 63);
            if (!strstr(ps->modelName, ".smd"))
                strcat(ps->modelName, ".smd");
        }
        bot->OnSpawn();
        if (!bot->removedOrInvalid) {
            bot->playerState->spawnTime = g_flServer_sim_time;
            if (named)
                strcpy(bot->playerState->netName, name);
            bot->BotBroadcastPlayerInfo();
            if (god)
                bot->flags |= 64;
            if (withColor) {
                int colors = ((CommandBotModel*)(*g_modelTable)[bot->modelIndex])->GetGroupCount(0) / 3;
                if (color >= colors)
                    color = colors - 1;
                ps->persistent[2] = color;
                bot->boneEffectCount = (unsigned char)color * 3;
            }
            if (born) {
                float forward[3];
                AnglesToForwardRightUpVectors(g_pServerCurrentClientEntity->angles, forward, 0, 0);
                float* origin = g_pServerCurrentClientEntity->origin;
                bot->origin[0] = forward[0] * 40.0f + origin[0];
                bot->origin[1] = forward[1] * 40.0f + origin[1];
                bot->origin[2] = forward[2] * 40.0f + origin[2];
                if (g_cvar_Developer.integerValue >= 2)
                    g_pEngineHost->PrintFormatted(
                        5,
                        "\xf0\xee\xe1\xee\xf2 %s \xf3\xf1\xef\xe5\xf8\xed\xee \xe2\xfb\xea\xe0\xea\xe0\xeb\xf1\xff...\n",
                        bot->playerState->netName);
            }
        } else if (born && g_cvar_Developer.integerValue >= 2)
            g_pEngineHost->PrintFormatted(
                3, "\xd3\xe2\xfb! \xd0\xee\xe1\xee\xf2 %s \xed\xe5 \xe2\xfb\xea\xe0\xea\xe0\xeb\xf1\xff...\n",
                bot->playerState->netName);
        return;
    }
help:
    PrintBotCreationBanner();
}

void SpawnBotFromConsoleCommand() { SpawnConsoleBot(0); }
void SpawnBornBotFromConsoleCommand() { SpawnConsoleBot(1); }

void RemoveBotFromConsoleCommand() {
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    CEntity* ent = 0;
    if (g_commandBuffer.CommandArgumentsGetCount() <= 1)
        g_nServerMapCycleCount = 0;
    for (int i = 0; i < g_nNum_server_entities; ent = g_ppServer_entities[++i]) {
        if (!ent || ent->removedOrInvalid)
            continue;
        if (ent->entityType == 41) {
            if (_stricmp(ent->className, "bot"))
                continue;
            if (g_commandBuffer.CommandArgumentsGetCount() > 1 && ent->playerState &&
                _stricmp(ent->playerState->netName, g_commandBuffer.CommandArgumentsGetByIndex(1)))
                continue;
            ent->removedOrInvalid = 1;
            while (1) {
                int j = 0;
                while (1) {
                    if (j >= g_nServerMapCycleCount)
                        goto nextEntity;
                    char token[64], name[64], fallback[64];
                    unsigned char named = 0, unnamed = 0;
                    int offset = IdealCountLeadingScriptWhitespace(g_serverMapCycle[j]);
                    offset += IdealSkipScriptTokenAndWhitespace(g_serverMapCycle[j] + offset);
                    while (sscanf(g_serverMapCycle[j] + offset, "%s", token) != -1) {
                        if (token[1] == '=') {
                            if (token[0] == 'n' || token[0] == 'N') {
                                strcpy(name, token + 2);
                                named = true;
                            }
                        } else {
                            strcpy(fallback, token);
                            unnamed = true;
                        }
                        offset += IdealSkipScriptTokenAndWhitespace(g_serverMapCycle[j] + offset);
                    }
                    char* match;
                    if (named)
                        match = name;
                    else if (unnamed)
                        match = fallback;
                    else
                        match = 0;
                    if (match && !_stricmp(match, ent->playerState->netName))
                        break;
                    ++j;
                }
                int count = g_nServerMapCycleCount;
                for (; j < count; ++j) {
                    strcpy(g_serverMapCycle[j], g_serverMapCycle[j + 1]);
                    --g_nServerMapCycleCount;
                }
            }
        } else if (ent->entityType == 90 && (ent->spawnParam == 2 || ent->spawnParam == 3 || ent->spawnParam == 4)) {
            ent->removedOrInvalid = 1;
        }
nextEntity:
        continue;
    }
}

void DumpBotStateFromConsoleCommand() {
    char date[256], time[256], folder[1024], path[1024];
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    _strtime(time);
    _strdate(date);
    int length = strlen(time);
    if (length > 250)
        length = 250;
    int out = 0;
    for (int i = 0; i < length; ++i)
        if (time[i] != ':')
            time[out++] = time[i];
    time[out] = 0;
    length = strlen(date);
    if (length > 250)
        length = 250;
    out = 0;
    for (i = 0; i < length; ++i)
        if (date[i] != '/')
            date[out++] = date[i];
    date[out] = 0;
    strcat(date, "_");
    strcat(date, time);
    strcat(date, ".AI");
    char empty = g_szEmptyString[0];
    g_pRealShineApp->BuildPath(&empty, g_idealLogDirectory, folder);
    strcat(folder, "/");
    strcat(folder, date);
    if (_mkdir(folder))
        return;
    g_pRealShineApp->BuildPath("WorldEventHeap.ai", folder, path);
    g_pFileAiBotsDump = fopen(path, "w");
    CWorldEventHeap* heap = &g_Ideal_ai_event_heap;
    heap->Slot08((int)g_pFileAiBotsDump);
    fflush(g_pFileAiBotsDump);
    fclose(g_pFileAiBotsDump);
    ShineIntrusiveLink* link = g_botList.next;
    g_server.ServerWriteDiagnosticDumps(folder);
    g_clientGame.ClientWriteGameMemoryDump(folder);
    while (link != &g_botList) {
        CSVPIdealBotObject* bot = (CSVPIdealBotObject*)((char*)link - 0x4f4);
        if (bot->spawnParam == 2)
            reinterpret_cast<CIdealWorld*>(&bot->world)->DumpIdealWorldStateToLogFile(folder, 0);
        link = link->next;
    }
}

void HandleObserverCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    ClientEntity(g_currentClient->playerState->clientEntityIndex)->flags |= 0x400000;
}

void HandleSetTeamCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() < 2)
        return;
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    int team = atoi(g_commandBuffer.CommandArgumentsGetByIndex(1));
    if (team >= 0 && team < 10)
        g_pServerCurrentClientEntity->teamNumber = team;
}

void HandleUseMedipackCommand() {
    if (g_commandBuffer.source == 1) {
        CommandForwardToServer();
        return;
    }
    ApplyMedipackTacticalHealing(ClientEntity(g_currentClient->playerState->clientEntityIndex));
}

void HandleVrResetTrackersCommand() {
    if (App()->headTracker) {
        static_cast<CommandTracker*>(App()->headTracker)->Stop();
        static_cast<CommandTracker*>(App()->headTracker)->Start();
        static_cast<CommandTracker*>(App()->weaponTracker)->Stop();
        if (g_cvar_vr_WeaponTracker.integerValue)
            static_cast<CommandTracker*>(App()->weaponTracker)->Start();
    }
}

void DeleteDirectoryRecursive(char* path, int depth) {
    if (depth > 12)
        return;
    char pattern[128], filename[256], child[256];
    CommandFindData file;
    g_pRealShineApp->BuildPath(g_filePattern, path, pattern);
    PathCopyWithBackslashes(pattern, pattern);
    long search = _findfirst(pattern, &file);
    while (search != -1) {
        if (file.name[0] == '.') {
            if (_findnext(search, &file))
                break;
        } else if (file.attributes & 16) {
            g_pRealShineApp->BuildPath(file.name, path, child);
            DeleteDirectoryRecursive(child, depth + 1);
            if (_rmdir(child)) {
                if (_findnext(search, &file))
                    break;
            } else {
                search = _findfirst(pattern, &file);
            }
        } else {
            g_pRealShineApp->BuildPath(file.name, path, filename);
            PathCopyWithBackslashes(filename, filename);
            if (!DeleteFileA(filename)) {
                if (_findnext(search, &file))
                    break;
            } else {
                search = _findfirst(pattern, &file);
            }
        }
    }
}

static inline int CopySaveUser(char* user, char* name) {
    int i = 0;
    while (*name) {
        if (name[0] == '\\' && name[1] == 'c') {
            while (*name && *name != '|')
                ++name;
            if (*name == '|')
                ++name;
        }
        user[i++] = *name++;
    }
    return i;
}

void HandleSaveGameCommand() {
    if (!g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "The server is not active...\n");
        return;
    }
    char user[256] = { g_szEmptyString[0] }, path[1024], directory[32];
    int slot = -1;
    int length = CopySaveUser(user, g_pServerCurrentClientEntity->playerState->netName);
    user[length] = 0;
    if (g_commandBuffer.CommandArgumentsGetCount() > 1) {
        for (int i = 1; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
            if (!_strnicmp("s=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                slot = atoi(g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            else if (!_strnicmp("u=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                strcpy(user, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
        }
    }
    if (slot == -1)
        slot = g_saveSlot = (g_saveSlot + 1) % 16;
    g_pRealShineApp->BuildPath(g_szEmptyString, g_saveDirectory, path);
    strcat(path, user);
    strcat(path, "/");
    if (_mkdir(path) != 2) {
        sprintf(directory, "slot%i", slot);
        strcat(path, directory);
        DeleteDirectoryRecursive(path, 0);
        if (_mkdir(path) != 2) {
            g_pEngineHost->PrintFormatted(3, "game saved on the directory %s\n", path);
            g_server.ServerWriteSaveGameFiles(path);
        }
    }
}

void HandleLoadGameCommand() {
    if (g_commandBuffer.source != 1 || g_commandBuffer.CommandArgumentsGetCount() < 2)
        return;
    g_server.GameRulesClearMapsLoop();
    char user[256] = { g_szEmptyString[0] }, path[1024], directory[32];
    int slot = -1, length = 0;
    if (g_pServerCurrentClientEntity && g_pServerCurrentClientEntity->playerState) {
        char* name = g_pServerCurrentClientEntity->playerState->netName;
        while (*name) {
            if (name[0] == '\\' && name[1] == 'c') {
                while (*name && *name != '|')
                    ++name;
                if (*name == '|')
                    ++name;
            }
            user[length++] = *name++;
        }
    }
    user[length] = 0;
    if (g_commandBuffer.CommandArgumentsGetCount() > 1) {
        for (int i = 1; i < g_commandBuffer.CommandArgumentsGetCount(); ++i) {
            if (!_strnicmp("s=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                slot = atoi(g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            else if (!_strnicmp("u=", g_commandBuffer.CommandArgumentsGetByIndex(i), 2))
                strcpy(user, g_commandBuffer.CommandArgumentsGetByIndex(i) + 2);
            else
                slot = atoi(g_commandBuffer.CommandArgumentsGetByIndex(i));
        }
    }
    g_pRealShineApp->BuildPath(g_szEmptyString, g_saveDirectory, path);
    strcat(path, user);
    strcat(path, "/");
    sprintf(directory, "slot%i", slot);
    strcat(path, directory);
    g_pEngineHost->PrintFormatted(3, "game load from the directory %s\n", path);
    g_server.ServerLoadSaveGameFiles(path);
    if (g_nServer_active) {
        g_serverAwaitingBegin = 1;
        if (g_clientRuntime.enabled) {
            strcpy(g_levelArguments, g_szEmptyString);
            g_commandBuffer.CommandExecuteText("connect 127.0.0.1", 1);
        }
    }
}

void HandleClearCacheCommand() {
    char directory[1024];
    g_pRealShineApp->BuildPath(g_szEmptyString, g_idealLogDirectory, directory);
    DeleteDirectoryRecursive(directory, 0);
}

void HandlePlayIntroCommand() {
    if (!g_nServer_active && g_clientRuntime.enabled) {
        g_commandBuffer.CommandExecuteText("aviplay intronmg.avi full", 1);
        g_commandBuffer.CommandExecuteText("aviplay introhtt.avi full", 1);
    }
}

void CConsole::Initialize() {
    logoTexture = -1;
    maxNotifyLines = g_pConfigIni->GetInteger("Console", "LineMessageMax", 32);
    historyCapacity = g_pConfigIni->GetInteger("Console", "LinesHistory", 64);
    backgroundType = g_pConfigIni->GetInteger("Console", "TypeBG", 1);
    const char* color = g_pConfigIni->GetString("Console", "ForeColor", "1 1 1");
    sscanf(color, "%f %f %f", &foreColor[0], &foreColor[1], &foreColor[2]);
    color = g_pConfigIni->GetString("Console", "BackColor", "0.1 0.1 0.1");
    sscanf(color, "%f %f %f", &backColor[0], &backColor[1], &backColor[2]);
    const char* fontName = g_pConfigIni->GetString("Console", "Font", "auto");
    gameStringDelay = g_pConfigIni->GetFloat("Console", "GameStringDelay", 5.0f);
    maxGameStrings = g_pConfigIni->GetInteger("Console", "GameStrings", 5);
    if (!_stricmp(fontName, "auto"))
        font = -1;
    else
        g_pEngineHost->ErrorFormatted("Bad value for CONFONT in configuration file.\n"
                                      "Use 'auto', 'tiny', 'courier', or 'police'\n");
    maxLines = g_pConfigIni->GetInteger("Console", "MaxLines", 128);
    if (maxNotifyLines <= 0)
        maxNotifyLines = 1;
    else if (maxNotifyLines >= maxLines)
        maxNotifyLines = maxLines - 1;
    notifyLines = (char**)AllocateAviObject(maxNotifyLines * sizeof(char*));
    for (int i = 0; i < maxNotifyLines; ++i) {
        notifyLines[i] = (char*)AllocateAviObject(512);
        notifyLines[i][0] = 0;
    }
    notifyCount = 0;
    lines = (char**)AllocateAviObject(maxLines * sizeof(char*));
    for (i = 0; i < maxLines; ++i) {
        lines[i] = (char*)AllocateAviObject(512);
        lines[i][0] = 0;
    }
    scrollLine = 0;
    lineCount = 0;
    input = (char*)AllocateAviObject(512);
    input[0] = 0;
    inputCapacity = 511;
    inputCursor = 0;
    history = (char**)AllocateAviObject(historyCapacity * sizeof(char*));
    for (i = 0; i < historyCapacity; ++i) {
        history[i] = (char*)AllocateAviObject(512);
        history[i][0] = 0;
    }
    historyCount = 0;
    historyIndex = 0;
    partialLine = (char*)AllocateAviObject(512);
    partialLine[0] = 0;
    notifyExpireTime = reinterpret_cast<ShineEngineHost*>(g_pRealShineApp)->GetTimeMs();
    active = 1;
    blinkOn = 0;
    cursorPosition = 0;
    nextBlinkTime = reinterpret_cast<ShineEngineHost*>(g_pRealShineApp)->GetTimeMs();
    g_cvar_con_predict.ConsoleVariableRegister();
    g_cvar_con_ScreenStatFont.ConsoleVariableRegister();
    g_cvar_con_Enable.ConsoleVariableRegister();
    if (g_cvar_con_predict.numericValue == 2.0f)
        predictEnabled = 1;
    matchCount = 0;
    selectedIndex = 0;
    initialized = 1;
}

void CConsole::FreeConsoleHistoryBuffers() {
    initialized = 0;
    for (int i = 0; i < maxNotifyLines; ++i)
        if (notifyLines[i])
            EngineFreeIfNonNull(notifyLines[i]);
    if (notifyLines) {
        EngineFreeIfNonNull(notifyLines);
        for (i = 0; i < maxLines; ++i)
            if (lines[i])
                EngineFreeIfNonNull(lines[i]);
    }
    if (lines)
        EngineFreeIfNonNull(lines);
    if (partialLine)
        EngineFreeIfNonNull(partialLine);
}

void CConsole::ActivateInput() {
    if (g_cvar_con_Enable.integerValue) {
        active = 1;
        g_eKey_dest = 1;
        g_zoomed = 0;
        if (g_cvar_con_predict.numericValue == 2.0f)
            predictEnabled = 1;
    }
}

void ConsoleAppendNotification(CConsole* console, const char* format, ...) {
    char text[1024];
    vsprintf(text, format, (char*)(&format + 1));
    int index = 0;
    if (console->notifyCount >= console->maxNotifyLines) {
        for (int i = 1; i < console->maxNotifyLines; ++i) {
            strcpy(console->notifyLines[i - 1], console->notifyLines[i]);
            if (index < console->maxGameStrings - 1) {
                g_notificationTimes[index] = g_notificationTimes[index + 1];
                ++index;
            }
        }
        --console->notifyCount;
    }
    strncpy(console->notifyLines[console->notifyCount], text, 511);
    g_notificationTimes[index] = (int)g_uiSeconds;
    ++console->notifyCount;
    console->notifyExpireTime = g_pEngineHost->GetTimeMs() + 4000;
}

void CConsole::AppendFormatted(const char* format, ...) {
    char text[1024];
    vsprintf(text, format, (char*)(&format + 1));
    if (g_uiComposite.field45c)
        UIConsoleAppendFormattedText(&g_uiComposite, text);
    while (1) {
        char* newline = strchr(text, '\n');
        if (newline) {
            if (lineCount >= maxLines) {
                for (int i = 1; i < maxLines; ++i)
                    strcpy(lines[i - 1], lines[i]);
                --lineCount;
            }
            strncpy(lines[lineCount], partialLine, 511);
            int length = 511 - strlen(partialLine);
            if (length > newline - text)
                length = newline - text;
            strncat(lines[lineCount], text, length);
            strcpy(text, newline + 1);
            partialLine[0] = 0;
            ConsoleAppendNotification(this, lines[lineCount]);
            scrollLine = ++lineCount;
        } else
            break;
    }
    strncat(partialLine, text, 511 - strlen(partialLine));
}

void CConsole::Execute(char* command) {
    char copy[128];
    AppendFormatted("sh> %s\n", command);
    if (command && *command) {
        // The extra whitespace is only added to the temporary copy.
        strcpy(copy, command);
        strcat(copy, " \n");
        g_commandBuffer.CommandBufferAppendText(command);
        if (historyCount > historyCapacity - 2) {
            for (int i = 0; i < historyCapacity - 2; ++i)
                strcpy(history[i], history[i + 1]);
            strncpy(history[historyCapacity - 2], command, 511);
        } else {
            strncpy(history[historyCount], command, 511);
            ++historyCount;
        }
    }
    if (g_cvar_con_predict.numericValue == 2.0f)
        predictEnabled = 1;
}

extern CommandEntry* g_commandPrefixMatch;

void CConsole::GetConsoleAutocompleteItemColor(ConsoleCompletion* item, unsigned* r, unsigned* g, unsigned* b) {
    if (item->type & 1) {
        if (item->variable->flags & 16) {
            *r = 0;
            *g = 255;
            *b = 0;
        } else if (item->variable->flags & 32) {
            *r = 0;
            *g = 255;
            *b = 255;
        } else {
            *r = 150;
            *g = 255;
            *b = 100;
        }
    } else {
        *r = 255;
        *g = 255;
        *b = 0;
    }
}

static inline char* CompletionName(ConsoleCompletion* match) {
    if (match->type & 1)
        return match->variable->name;
    return match->command->name;
}

void CConsole::ConsoleAutocompleteInput() {
    char prefix[128];
    unsigned r, b, g;
    TrimConsoleInputBackspaceMarker();
    matchCount = 0;
    strcpy(prefix, input);
    g_commandPrefixMatch = 0;
    g_lastCvarMatch = 0;
    char color[128];
    if (!predictEnabled) {
        if (g_cvar_con_predict.numericValue == 0.0f)
            return;
        char* name = CommandFindNextPrefixMatch(input);
        if (!name) {
            name = ConsoleVariableFindNextPrefixMatch(input);
            if (!name)
                return;
            NetworkCvar* var = ConsoleVariableFindByName(name);
            if (var->flags & 16) {
                r = 0;
                g = 255;
                b = 0;
            } else if (var->flags & 32) {
                r = 0;
                g = 255;
                b = 255;
            } else {
                r = 180;
                g = 180;
                b = 180;
            }
        } else {
            r = 255;
            g = 255;
            b = 0;
        }
        sprintf(color, "\\b%i/%i/%i/%i|", r, g, b, 255);
        strcat(input, color);
        strcat(input, name + inputCursor);
    } else {
        g_commandPrefixMatch = 0;
        while (1) {
            if (CommandFindNextPrefixMatch(prefix)) {
                matches[matchCount].command = g_commandPrefixMatch;
                matches[matchCount].type = 2;
                ++matchCount;
            } else
                break;
        }
        g_lastCvarMatch = 0;
        while (1) {
            if (ConsoleVariableFindNextPrefixMatch(prefix)) {
                matches[matchCount].variable = g_lastCvarMatch;
                matches[matchCount].type = 1;
                ++matchCount;
            } else
                break;
        }
        if (!matchCount)
            return;
        if (_strnicmp(input, CompletionName(&matches[selectedIndex]), inputCursor)) {
            scrollOffset = 0;
            selectedIndex = 0;
        }
        GetConsoleAutocompleteItemColor(&matches[selectedIndex], &r, &g, &b);
        sprintf(color, "\\b%i/%i/%i/%i|", r, g, b, 255);
        strcat(input, color);
        strcat(input, CompletionName(&matches[selectedIndex]) + inputCursor);
    }
}

int CConsole::HandleConsoleKeyInput(int key) {
    int handled = 1;
    char tail[128];
    switch (key) {
    case 10:
        ConsoleParseInputPrefix();
        Execute(input);
        input[0] = 0;
        inputCursor = 0;
        historyIndex = historyCount;
        cursorPosition = 0;
        break;
    case 8:
        TrimConsoleInputBackspaceMarker();
        if (cursorPosition > 0) {
            strcpy(input + cursorPosition - 1, input + cursorPosition);
            --inputCursor;
            --cursorPosition;
        }
        ConsoleAutocompleteInput();
        break;
    case 27:
        if (predictEnabled && matchCount) {
            predictEnabled = 0;
            matchCount = 0;
            break;
        }
        // Fall through to the same action as Tab.
    case 9:
        ClearAndInitialize();
        break;
    case 1001:
        if (predictEnabled && matchCount > 1) {
            if (selectedIndex + 1 != matchCount) {
                ++selectedIndex;
                ConsoleAutocompleteInput();
            }
            break;
        }
        if (historyIndex < historyCount)
            ++historyIndex;
        strcpy(input, history[historyIndex]);
        inputCursor = strlen(input);
        cursorPosition = inputCursor;
        break;
    case 1000:
        if (predictEnabled && matchCount > 1) {
            if (selectedIndex <= 0) {
                selectedIndex = 0;
                break;
            }
            --selectedIndex;
            ConsoleAutocompleteInput();
            break;
        }
        if (historyIndex > 0)
            --historyIndex;
        strcpy(input, history[historyIndex]);
        inputCursor = strlen(input);
        cursorPosition = inputCursor;
        break;
    case 1002:
        ConsoleParseInputPrefix();
        if (cursorPosition)
            --cursorPosition;
        break;
    case 1007:
        if (strchr(input, '|')) {
            ConsoleParseInputPrefix();
            strcat(input, " ");
            ++inputCursor;
        }
        cursorPosition = inputCursor;
        break;
    case 1006:
        ConsoleParseInputPrefix();
        cursorPosition = 0;
        break;
    case 1009:
        TrimConsoleInputBackspaceMarker();
        if (cursorPosition >= 0 && inputCursor > cursorPosition) {
            strcpy(input + cursorPosition, input + cursorPosition + 1);
            --inputCursor;
        }
        ConsoleAutocompleteInput();
        break;
    case 1003:
        ConsoleParseInputPrefix();
        if (cursorPosition < inputCursor)
            ++cursorPosition;
        break;
    case 1004:
        if (scrollLine >= 8)
            --scrollLine;
        break;
    case 1005:
        if (scrollLine != lineCount)
            ++scrollLine;
        break;
    default:
        if (key >= 32 && key < 256) {
            TrimConsoleInputBackspaceMarker();
            if (inputCursor < inputCapacity) {
                strcpy(tail, input + cursorPosition);
                input[cursorPosition] = (char)key;
                input[cursorPosition + 1] = 0;
                strcat(input, tail);
                ++cursorPosition;
                ++inputCursor;
                ConsoleAutocompleteInput();
            }
        } else
            handled = 0;
        break;
    }
    return handled;
}

void RegisterGameCommands() {
    g_commandBuffer.CommandRegister("status", HandleStatusCommand);
    g_commandBuffer.CommandRegister("quit", HandleQuitCommand);
    g_commandBuffer.CommandRegister("god", HandleGodCommand);
    g_commandBuffer.CommandRegister("notarget", HandleNoTargetCommand);
    g_commandBuffer.CommandRegister("fly", HandleFlyCommand);
    g_commandBuffer.CommandRegister("lev", HandleLevCommand);
    g_commandBuffer.CommandRegister("mapsloop", HandleMapsLoopCommand);
    g_commandBuffer.CommandRegister("nextmap", HandleNextMapCommand);
    g_commandBuffer.CommandRegister("restart", HandleRestartCommand);
    g_commandBuffer.CommandRegister("changelevel", HandleChangeLevelCommand);
    g_commandBuffer.CommandRegister("connect", HandleConnectCommand);
    g_commandBuffer.CommandRegister("disconnect", HandleDisconnectCommand);
    g_commandBuffer.CommandRegister("reconnect", ClientReconnectCommand);
    g_commandBuffer.CommandRegister("name", NetworkPlayerNameCommand);
    g_commandBuffer.CommandRegister("noclip", HandleNoclipCommand);
    g_commandBuffer.CommandRegister("version", HandleVersionCommand);
    g_commandBuffer.CommandRegister("say", HandleSayCommand);
    g_commandBuffer.CommandRegister("say_team", HandleSayTeamCommand);
    g_commandBuffer.CommandRegister("message", HandleMessageCommand);
    g_commandBuffer.CommandRegister("teammessage", HandleTeamMessageCommand);
    g_commandBuffer.CommandRegister("joinmenu", HandleJoinMenuCommand);
    g_commandBuffer.CommandRegister("botcommand", HandleBotCommand);
    g_commandBuffer.CommandRegister("taunt", HandleTauntCommand);
    g_commandBuffer.CommandRegister("tell", HandleTellCommand);
    g_commandBuffer.CommandRegister("color", GameCmdColor);
    g_commandBuffer.CommandRegister("kill", HandleKillCommand);
    g_commandBuffer.CommandRegister("pause", HandlePauseCommand);
    g_commandBuffer.CommandRegister("spawn", ServerSpawnClientCommand);
    g_commandBuffer.CommandRegister("begin", HandleBeginClientGameCommand);
    g_commandBuffer.CommandRegister("prespawn", HandlePrespawnCommand);
    g_commandBuffer.CommandRegister("kick", HandleKickCommand);
    g_commandBuffer.CommandRegister("ping", HandlePingCommand);
    g_commandBuffer.CommandRegister("getscore", ServerGetScoreCommand);
    // Both names point at the same stub (100041f0) in the registration table.
    g_commandBuffer.CommandRegister("load", SPI_jnmInit);
    g_commandBuffer.CommandRegister("save", SPI_jnmInit);
    g_commandBuffer.CommandRegister("give", CmdGiveItem);
    g_commandBuffer.CommandRegister("drop", HandleDropCommand);
    g_commandBuffer.CommandRegister("bind", HandleBindCommand);
    g_commandBuffer.CommandRegister("unbind", InputUnbindCommand);
    g_commandBuffer.CommandRegister("isbinded", InputIsBoundCommand);
    g_commandBuffer.CommandRegister("startdemos", HandleStartDemosCommand);
    g_commandBuffer.CommandRegister("demos", HandleDemosCommand);
    g_commandBuffer.CommandRegister("stopdemo", HandleStopDemoCommand);
    g_commandBuffer.CommandRegister("statmem", HandleStatMemCommand);
    g_commandBuffer.CommandRegister("dir", ListMapsCommand);
    g_commandBuffer.CommandRegister("Togglemenu", HandleToggleMenuCommand);
    g_commandBuffer.CommandRegister("score", ServerScoreCommand);
    g_commandBuffer.CommandRegister("weapprev", HandleSelectPreviousWeaponCommand);
    g_commandBuffer.CommandRegister("weapnext", HandleSelectNextWeaponCommand);
    g_commandBuffer.CommandRegister("weapon", HandleSelectWeaponByIndexCommand);
    g_commandBuffer.CommandRegister("zoomon", HandleZoomOnCommand);
    g_commandBuffer.CommandRegister("zoomoff", HandleZoomOffCommand);
    g_commandBuffer.CommandRegister("getmasterdata", HandleGetMasterDataCommand);
    g_commandBuffer.CommandRegister("stopmasterdata", HandleStopMasterDataCommand);
    g_commandBuffer.CommandRegister("screenshot", HandleScreenshotCommand);
    g_commandBuffer.CommandRegister("build_all_rmaps", BuildAllWaypointMaps);
    g_commandBuffer.CommandRegister("buildrmap", CmdWriteWaypointMap);
    g_commandBuffer.CommandRegister("loadrmap", CmdLoadWaypointMap);
    g_commandBuffer.CommandRegister("savermap", CmdSaveWaypointMap);
    g_commandBuffer.CommandRegister("RecalcJumpPads", CmdLinkSpecialEntitiesToWaypoints);
    g_commandBuffer.CommandRegister("ClearMGMFrames", CmdClearAllWaypointNodeLinks);
    g_commandBuffer.CommandRegister("bot", SpawnBotFromConsoleCommand);
    g_commandBuffer.CommandRegister("bornbot", SpawnBornBotFromConsoleCommand);
    g_commandBuffer.CommandRegister("removebot", RemoveBotFromConsoleCommand);
    g_commandBuffer.CommandRegister("ai_botsdump", DumpBotStateFromConsoleCommand);
    g_commandBuffer.CommandRegister("observer", HandleObserverCommand);
    g_commandBuffer.CommandRegister("usemedipack", HandleUseMedipackCommand);
    g_commandBuffer.CommandRegister("vr_ResetTrackers", HandleVrResetTrackersCommand);
    g_commandBuffer.CommandRegister("setteam", HandleSetTeamCommand);
    g_commandBuffer.CommandRegister("savegame", HandleSaveGameCommand);
    g_commandBuffer.CommandRegister("loadgame", HandleLoadGameCommand);
    g_commandBuffer.CommandRegister("ClearCache", HandleClearCacheCommand);
    g_commandBuffer.CommandRegister("PlayIntro", HandlePlayIntroCommand);
    g_commandBuffer.CommandRegister("aviplay", CommandPlayAvi);
}
