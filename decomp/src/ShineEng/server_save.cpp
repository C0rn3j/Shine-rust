#include "startup.h"
#include "console_variables.h"
#include "path_host.h"
#include "rules_profile.h"
#include "server_movement.h"
#include "system_win32.h"

struct _iobuf {
    char* _ptr;
    int _cnt;
    char* _base;
    int _flag, _file, _charbuf, _bufsiz;
    char* _tmpfname;
};

extern int g_eKey_dest;
extern CReferenceMap g_sBotWaypointGraph;
extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern int g_demoPlaybackIndex, g_nServer_active, g_nMax_server_entities;
extern float g_flServer_game_time, g_flMatch_start_time;
extern CvarLink g_registeredCvars;
_iobuf *g_pFileServerSaveGame, *g_pFileServerLoadGame;
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fscanf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
char* __cdecl ConsoleVariableGetStringByName(char*);
float __cdecl ConsoleVariableGetNumericValueByName(char*);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
int __cdecl FileLoadAllocatedNullTerminated(char*, void**);
}

void CServer::ServerWriteSaveGameFiles(char* directory) {
    if (!directory) return;
    char path[1024];
    g_pRealShineApp->BuildPath("CSObjects.map", directory, path);
    g_pFileServerSaveGame = fopen(path, "w");
    if (!g_pFileServerSaveGame) return;
    for (int i = 0; i < edictCount; ++i) {
        CEntity* object = objectTable[i];
        if (object && !object->removedOrInvalid)
            object->ServerObjectWriteSaveRecord(g_pFileServerSaveGame, directory);
    }
    fflush(g_pFileServerSaveGame);
    fclose(g_pFileServerSaveGame);
    events.Save(directory);

    g_pRealShineApp->BuildPath("CServer.sve", directory, path);
    g_pFileServerSaveGame = fopen(path, "w");
    if (!g_pFileServerSaveGame) return;
    fprintf(g_pFileServerSaveGame, "%i\n", 2);
    fprintf(g_pFileServerSaveGame, "%s\n", ConsoleVariableGetStringByName("sv_RuleProfile"));
    fprintf(g_pFileServerSaveGame, "%s\n", ConsoleVariableGetStringByName("sv_gametype"));
    fprintf(g_pFileServerSaveGame, "%s\n", ConsoleVariableGetStringByName("sv_ruletask"));
    fprintf(g_pFileServerSaveGame, "%.0f\n", ConsoleVariableGetNumericValueByName("sv_ruletasknum"));
    fprintf(g_pFileServerSaveGame, "%s\n", mapName);
    fprintf(g_pFileServerSaveGame, "%i\n", g_worldCollision.bsp->areaCount);
    int cells = g_worldCollision.bsp->areaCount * g_worldCollision.bsp->areaCount;
    for (i = 0; i < cells; ++i)
        fprintf(g_pFileServerSaveGame, "%i ", g_worldCollision.bsp->connections.data[i]);
    fprintf(g_pFileServerSaveGame, "\n");
    fprintf(g_pFileServerSaveGame, "%f\n", matchTime);
    fprintf(g_pFileServerSaveGame, "%f\n", g_flServer_game_time);

    int count = 0;
    for (i = 0; i < 256; ++i)
        if (lightStyles[i] && *lightStyles[i]) count = i + 1;
    fprintf(g_pFileServerSaveGame, "%i\n", count);
    for (i = 0; i < count; ++i) {
        if (lightStyles[i] && *lightStyles[i])
            fprintf(g_pFileServerSaveGame, "%s\n", lightStyles[i]);
        else
            fprintf(g_pFileServerSaveGame, "\n");
    }
    fprintf(g_pFileServerSaveGame, "%i\n", world.waypointGraph.nodeCount);
    for (CvarLink* link = g_registeredCvars.next; link != &g_registeredCvars; link = link->next) {
        NetworkCvar* var = (NetworkCvar*)(link - 3);
        if (var->flags & 0x1000) {
            fprintf(g_pFileServerSaveGame, "%s ", var->name);
            fprintf(g_pFileServerSaveGame, "%s\n", var->stringValue);
        }
    }
    fflush(g_pFileServerSaveGame);
    fclose(g_pFileServerSaveGame);
}

static inline LogAppView* App() { return reinterpret_cast<LogAppView*>(g_pRealShineApp); }

void CServer::ServerLoadSaveGameFiles(char* directory) {
    if (!directory) return;
    char path[1024], key[1024], value[1024];
    g_pRealShineApp->BuildPath("CServer.sve", directory, path);
    g_pFileServerLoadGame = fopen(path, "r");
    if (!g_pFileServerLoadGame) return;
    int version;
    fscanf(g_pFileServerLoadGame, "%i\n", &version);
    if (version != 2) {
        fclose(g_pFileServerLoadGame);
        g_pEngineHost->AppendConsoleEdit("Savegame is version %i, not %i\n", version, 2);
        return;
    }
    GameRulesClearMapsLoop();
    g_demoPlaybackIndex = -1;
    App()->ShutdownServerClients(0);
    g_eKey_dest = 0;
    active = 0;
    App()->ClearGameMemory(0);
    fscanf(g_pFileServerLoadGame, "%s", key);
    ConsoleVariableSetStringByName("sv_RuleProfile", key);
    fscanf(g_pFileServerLoadGame, "%s", key);
    ConsoleVariableSetStringByName("sv_gametype", key);
    fscanf(g_pFileServerLoadGame, "%s", key);
    ConsoleVariableSetStringByName("sv_ruletask", key);
    fscanf(g_pFileServerLoadGame, "%s", key);
    ConsoleVariableSetStringByName("sv_ruletasknum", key);
    reinterpret_cast<RuleServer*>(this)->GameRulesSelectGameTypeAndTask();
    fscanf(g_pFileServerLoadGame, "%s", key);
    strncpy(mapName, key, 63);
    mapName[63] = 0;
    ServerSpawnMap(mapName);
    if (!g_nServer_active) return;
    int areas;
    fscanf(g_pFileServerLoadGame, "%i", &areas);
    if (areas != g_worldCollision.bsp->areaCount) {
        App()->ShutdownServerClients(0);
        return;
    }
    for (int i = 0; i < areas * areas; ++i) {
        int connection;
        fscanf(g_pFileServerLoadGame, "%i", &connection);
        g_worldCollision.bsp->connections.data[i] = connection;
    }
    g_worldCollision.RebuildWorldAreaPortalConnections();
    fscanf(g_pFileServerLoadGame, "%f\n", &matchTime);
    fscanf(g_pFileServerLoadGame, "%f\n", &g_flServer_game_time);
    int count = 0;
    fscanf(g_pFileServerLoadGame, "%i", &count);
    for (i = 0; i < count; ++i) {
        fscanf(g_pFileServerLoadGame, "%s", value);
        if (*value)
            lightStyles[i] = g_idealFallbackPool.InternStringAndDecodeNewlines(value);
        else
            lightStyles[i] = 0;
    }
    g_flMatch_start_time = matchTime;
    int nodes;
    fscanf(g_pFileServerLoadGame, "%i\n", &nodes);
    if (nodes) {
        g_sBotWaypointGraph.ClearWaypointNodesClustersAndGrid();
        char reference[256];
        strcpy(reference, mapName);
        strcat(reference, "_rmp.map");
        world.waypointGraph.LoadWaypointReferenceMap(reference);
        world.waypointGraph.mapLoadTime = g_flServer_game_time;
    }
    while (!(g_pFileServerLoadGame->_flag & 0x10)) {
        fscanf(g_pFileServerLoadGame, "%s %s", key, value);
        if (g_pFileServerLoadGame->_flag & 0x20) break;
        if (*key) ConsoleVariableSetStringByName(key, value);
    }
    fclose(g_pFileServerLoadGame);
    for (i = 0; i < g_nMax_server_entities; ++i) {
        if (objectTable[i]) {
            objectTable[i]->ServerDestroyIndexedObject();
            objectTable[i] = 0;
        }
    }
    g_pRealShineApp->BuildPath("CSObjects.map", directory, path);
    void* data = 0;
    int length = FileLoadAllocatedNullTerminated(path, &data);
    if (!data) {
        App()->ShutdownServerClients(0);
        return;
    }
    if (!length) {
        App()->ShutdownServerClients(0);
        return;
    }
    loadState = 1;
    ServerLoadSerializedObjects((char*)data, directory);
    if (data) g_pMemoryAllocator->Free(data);
    loadState = 2;
}
