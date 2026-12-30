#include "startup.h"
#include "server_services.h"
#include "server_movement.h"
#include "player_move.h"
#include "class_metadata.h"
#include "network_schedule.h"
#include "guard.h"

extern CNet g_networkMessages;
extern CClient* g_currentServerClient;
extern ClientRuntime g_clientRuntime;
extern CServer g_server;
extern RuleCvarList g_rulePairs1, g_rulePairs2;
struct AppWaypointGraph {
    void* vtable;
    void ClearWaypointNodesClustersAndGrid();
};
extern AppWaypointGraph g_waypointGraph;
struct IdealServerRules;
extern IdealServerRules* g_pServer_game_rules;
struct ServerRuleSet {
    ~ServerRuleSet();
};
struct RuleCvarPair {
    char* name;
    char* value;
};
extern float g_uiSeconds;
extern int g_eKey_dest;
unsigned char __fastcall HashDwordByteSum(unsigned);

struct ServerMessageState {
    void ServerPollClientMessages();
};

extern "C" {
extern ServerMessageState g_serverMessageState;
extern CClient* g_pServer_clients;
extern CEntity** g_ppServer_entities;
extern int g_nMax_server_entities, g_nNum_server_entities, g_nServer_max_clients, g_nServer_active;
extern int g_nLink_entities_on_move, g_nServer_frame, g_serverActivationValue;
extern int g_serverFrameLine, g_objectFrameLine;
extern float g_flServer_game_time, g_flServer_prev_game_time, g_flServer_sim_time;
extern float g_flServer_frame_time, g_lastMasterUpdate;
extern double g_dEngine_frame_delta_sec;
extern char g_szEmptyString[];
extern NetworkCvar g_cvar_sv_numplayers, g_cvar_sv_Inactivity, g_cvar_sv_NoPhysics;
extern NetworkCvar g_cvar_sv_weaponstay, g_cvar_sv_timeout, g_cvar_sv_maxRate;
extern NetworkCvar g_cvar_sv_loadtimeout, g_cvar_sv_PrecacheModels;
extern void (__cdecl* g_pfnClientDisconnect)(CEntity*);
extern void (__cdecl* g_pfnActiveClient)(CClient*);
extern void (__cdecl* g_pfnStartServerFrame)();
extern void (__cdecl* g_pfnEndServerFrame)();
extern int g_logServerOrigin;
extern _iobuf* g_serverOriginFile;
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
void __cdecl PlayerThink(CEntity*);
void __cdecl ResetPlayerStateOnRespawn(CPlayerState*);
void __cdecl AdvanceActiveMonsterThinkCursor();
void __cdecl EngineFreeIfNonNull(void*);
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl SizeBufferWrite(ShineSizeBuffer*, const void*, int);
void __cdecl ConsoleVariableClearModifiedFlags(int);
void __cdecl ConsoleVariableBuildModifiedInfoString(int, char*);
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) void* __cdecl memmove(void*, const void*, unsigned);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
}

// The network subsystem and message writers use the same receiver.
static inline CNetworkSubsystem& Network() {
    return (CNetworkSubsystem&)g_networkMessages;
}

template<class T> static inline void ReserveServerTable(T*& table, int& capacity) {
    T* old = table;
    capacity = 1024;
    table = (T*)g_pMemoryAllocator->Reallocate(old, capacity * sizeof(T), (unsigned)"TArray");
}

void CServer::InitializeGameProtocolAndRuleState() {
    SHINE_GUARD("CServer::mfInit") {
        g_pEngineHost->PrintFormatted(4, "  Shine protocol version: %.2f\n", 7.0);
        g_cvar_sv_numplayers.ConsoleVariableRegister();
        g_cvar_sv_Inactivity.ConsoleVariableRegister();
        g_cvar_sv_NoPhysics.ConsoleVariableRegister();
        g_cvar_sv_weaponstay.ConsoleVariableRegister();
        g_cvar_sv_timeout.ConsoleVariableRegister();
        g_cvar_sv_maxRate.ConsoleVariableRegister();
        g_cvar_sv_loadtimeout.ConsoleVariableRegister();
        g_cvar_sv_PrecacheModels.ConsoleVariableRegister();
        ((ServerMovement*)&fields848bc[4])->RegisterGameVariableBatch_1004a740();
        g_playerMoveLocals.RegisterVariablesOnce_1011e730();
        world.InitializeSevenListSentinels();
        ReserveServerTable(objectTable, objectCapacity);
        memset(objectTable, 0, objectCapacity * sizeof(CEntity*));
        ReserveServerTable(freeIndices.data, freeIndices.capacity);
        for (int i = 0; i < 256; ++i)
            objectBuckets[i].Reset();
        memset(freeIndices.data, 0, freeIndices.capacity * sizeof(int));
        ReserveServerTable(freeTimes, freeTimeCapacity);
        memset(freeTimes, 0, freeTimeCapacity * sizeof(float));
        events.Initialize(1024);
        InitializeServerRuleSets();
        ResetGameStateTables();
    } SHINE_UNGUARD
}

static inline void ClearRules(RuleCvarList& list) {
    for (int i = 0; i < list.count; ++i) {
        EngineFreeIfNonNull(((RuleCvarPair*)list.data)[i].value);
        EngineFreeIfNonNull(((RuleCvarPair*)list.data)[i].name);
    }
    if (list.data) {
        g_pMemoryAllocator->Free(list.data);
        list.data = 0;
    }
    list.count = list.capacity = 0;
}

void CServer::ServerFreeGameRulesAndObjectTables() {
    g_server.ClearObjectPointerTable();
    g_waypointGraph.ClearWaypointNodesClustersAndGrid();
    // The DLL leaves the first two slots unchanged after deletion.
    delete g_server.ruleSets[0];
    delete g_server.ruleSets[1];
    if (g_server.ruleSets[2]) {
        delete g_server.ruleSets[2];
        g_server.ruleSets[2] = 0;
    }
    if (g_server.ruleSets[3]) {
        delete g_server.ruleSets[3];
        g_server.ruleSets[3] = 0;
    }
    if (g_server.ruleSets[4]) {
        delete g_server.ruleSets[4];
        g_server.ruleSets[4] = 0;
    }
    if (g_server.ruleSets[5]) {
        delete g_server.ruleSets[5];
        g_server.ruleSets[5] = 0;
    }
    ClearRules(g_rulePairs1);
    ClearRules(g_rulePairs2);
    g_pServer_game_rules = 0;
    g_server.GameRulesClearMapsLoop();
}

static inline void QueuePrint(CClient* client, int level, int flags, char* text) {
    ShineSizeBuffer* msg = &client->connection->channel.outgoing;
    g_networkMessages.NetworkMessageWriteByte(msg, 4);
    g_networkMessages.NetworkMessageWriteByte(msg, level);
    g_networkMessages.NetworkMessageWriteByte(msg, flags);
    g_networkMessages.NetworkMessageWriteString(msg, text);
}

extern "C" void __cdecl ServerQueueClientFormattedPrint(CClient* client, int level, int flags,
                                                        const char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    QueuePrint(client, level, flags, text);
}

extern "C" void __cdecl ServerQueueCurrentClientFormattedPrint(int level, int flags,
                                                               const char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    QueuePrint(g_currentServerClient, level, flags, text);
}

extern "C" void __cdecl ServerQueueCurrentClientFormattedOpcode4(char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    QueuePrint(g_currentServerClient, 0, 5, text);
}

extern "C" void __cdecl ServerBroadcastFormattedPrint(CServer* server, int level, int flags,
                                                      const char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    for (int i = 0; i < server->maxClients; ++i) {
        if (server->clients[i].state && server->clients[i].active) {
            ShineSizeBuffer* msg = &server->clients[i].connection->channel.outgoing;
            g_networkMessages.NetworkMessageWriteByte(msg, 4);
            g_networkMessages.NetworkMessageWriteByte(msg, level);
            g_networkMessages.NetworkMessageWriteByte(msg, flags);
            g_networkMessages.NetworkMessageWriteString(msg, text);
        }
    }
}

// The server-side entry at 10053880 consists of ret 14h.
void ServerGameServices::PlaySound(CEntity*, int, const char*, int, float) {
}

static inline CEntity* ServerObject(int index) {
    if (index < 0 || index >= g_nMax_server_entities)
        g_pEngineHost->ErrorFormatted("OBJ_NUM: bad number %i", index);
    return g_ppServer_entities[index];
}

void CServer::ServerInitializeClientEntityAndPlayerState(int index) {
    CClient* client = &clients[index];
    int number = index + 1;
    if (!objectTable[number]) {
        CEntity*& slot = objectTable[number];
        slot = ((ServerGameServices*)this)->ServerCreateAndLinkObjectByType(0, 0, 0);
        objectTable[number]->number = number;
    }
    if (!client->allocatedPlayers[0])
        client->allocatedPlayers[0] = new CPlayerState;
    memset(client->allocatedPlayers[0], 0, sizeof(CPlayerState));
    client->allocatedPlayers[0]->clientEntityIndex = number;
    ServerObject(number);
    CEntity* entity = ServerObject(number);
    client->allocatedPlayers[0]->clientEntityIndex = number;
    entity->client = client;
    entity->playerState = client->allocatedPlayers[0];
    entity->uniqueId = nextUniqueId++;
    entity->number = number;
    entity->mass = 100;
    entity->think = PlayerThink;
    entity->nextThinkTime = g_flServer_game_time + 1.0f + 0.1;
    entity->movementType = 3;
    client->playerState = client->allocatedPlayers[client->playerSlot];
}

void CServer::ServerInitializeConnectedClient(int index) {
    SHINE_GUARD("CServer::mfConnectClient") {
        CClient* client = &clients[index];
        g_pEngineHost->PrintFormatted(14, "Client %s connected\n", client->connection->peerText);
        ShineNetworkSocket* socket = client->connection;
        int players = g_cvar_sv_numplayers.GetInteger();
        client->playerCount = players;
        if (players > 1)
            client->playerCount = 1;
        CPlayerState saved;
        CPlayerState* current = client->playerState;
        CPlayerState* allocated[1];
        for (int i = 0; i < 1; ++i)
            allocated[i] = client->allocatedPlayers[i];
        if (client->playerState && (loadingSave || restartOrLevelChange))
            saved = *client->playerState;
        memset(client, 0, sizeof(CClient));
        client->playerState = current;
        for (i = 0; i < 1; ++i)
            client->allocatedPlayers[i] = allocated[i];
        client->connection = socket;
        if (((SocketAddress*)&socket->peerAddress)->address == 0x0100007f)
            socket->channel.loopback = 1;
        else
            socket->channel.loopback = 2;
        socket->channel.field00 = 0;
        socket->channel.obfuscationConfigured = 0;
        client->state = 1;
        client->active = 0;
        players = g_cvar_sv_numplayers.GetInteger();
        client->playerCount = players;
        if (players > 1)
            client->playerCount = 1;
        client->playerSlot = 0;
        client->messageSize = -1;
        client->maxMessageSize = 16384;
        client->snapshotMsec = 50;
        client->messageOverflow = 0;
        client->nextSendTime = g_uiSeconds - 0.001;
        client->spawnCount = 0;
        if (loadingSave) {
            if (client->playerState)
                *client->playerState = saved;
        } else {
            ServerInitializeClientEntityAndPlayerState(index);
            strcpy(client->playerState->netName, "unconnected");
            if (restartOrLevelChange) {
                ResetPlayerStateOnRespawn(client->playerState);
                memcpy(client->playerState->stats, saved.stats, sizeof(saved.stats));
            } else
                ResetPlayerStateOnRespawn(client->playerState);
        }
        ServerQueueClientInitialState(client);
        g_idealFallbackPool.ServerQueueClientOpcode13String(client, "Music/MyMus.wav", 16, 0);
    } SHINE_UNGUARD
}

void CServer::ServerAcceptPendingConnections() {
    SHINE_GUARD("CServer::mfCheckForNewClients") {
        ShineNetworkSocket* socket;
        while ((socket = Network().NetworkPollNewConnection()) != 0) {
            for (int i = 0; i < maxClients; ++i)
                if (!clients[i].state)
                    break;
            if (i == maxClients) {
                g_pEngineHost->PrintFormatted(3, "Server: no free clients\n");
                return;
            }
            clients[i].connection = socket;
            ServerInitializeConnectedClient(i);
            ++Network().activeClients;
            Network().NetworkPublishMasterStatus();
        }
    } SHINE_UNGUARD
}

void CServer::ServerDropCurrentClient(int immediate, const char* reason) {
    SHINE_GUARD("CServer::mfDropClient") {
        if (g_currentServerClient->connection) {
            if (!immediate && Network().NetworkSocketHasNoPendingReliableBytesWrapper(
                    g_currentServerClient->connection)) {
                g_networkMessages.NetworkMessageWriteByte(&g_currentServerClient->connection->channel.queuedReliable, 2);
                ShineNetworkSocket* socket = g_currentServerClient->connection;
                Network().NetworkBuildAndSendGameMessage(socket, socket->channel.queuedReliable.used,
                                                         socket->channel.queuedReliable.data);
            }
            CEntity* entity = objectTable[g_currentServerClient->playerState->clientEntityIndex];
            if (entity && g_currentServerClient->active && g_pfnClientDisconnect)
                g_pfnClientDisconnect(entity);
            ServerBroadcastFormattedPrint(this, 1, 5, "Client '%s' removed (%s)\n",
                                          g_currentServerClient->playerState->netName, reason);
            Network().NetworkCloseSocketRecord(g_currentServerClient->connection);
            g_currentServerClient->connection = 0;
            g_currentServerClient->state = 0;
            g_currentServerClient->playerState->netName[0] = 0;
            --Network().activeClients;
            Network().NetworkPublishMasterStatus();
            if (g_nServer_active) {
                CClient* client = clients;
                for (int i = 0; i < maxClients; ++i, ++client) {
                    if (!client->state)
                        continue;
                    ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
                    g_networkMessages.NetworkMessageWriteByte(msg, 8);
                    g_networkMessages.NetworkMessageWriteByte(msg, g_currentServerClient - clients);
                    g_networkMessages.NetworkMessageWriteString(msg, g_szEmptyString);
                }
            }
        }
    } SHINE_UNGUARD
}

void CServer::ServerRunFrame() {
    float dt = (float)g_dEngine_frame_delta_sec;
    SHINE_GUARD("CServer::mfFrame") {
        g_serverFrameLine = 734;
        ServerResetFrameDatagram();
        g_serverFrameLine = 736;
        ServerUpdateClientLatencies(-1);
        g_serverFrameLine = 739;
        ServerAcceptPendingConnections();
        int playing = 0;
        CClient* client = g_pServer_clients;
        for (int i = 0; i < g_nServer_max_clients; ++i, ++client)
            if (client->state && client->active && ++playing > 1)
                break;
        int stopped;
        if (playing <= 1 && (paused || g_eKey_dest))
            stopped = 1;
        else {
            stopped = 0;
            g_flServer_sim_time += dt;
            ++g_nServer_frame;
            g_flServer_prev_game_time = g_flServer_game_time;
            g_flServer_game_time = g_flServer_sim_time;
            g_flServer_frame_time = dt;
        }
        g_serverFrameLine = 768;
        g_serverMessageState.ServerPollClientMessages();
        if (!stopped && !g_cvar_sv_NoPhysics.integerValue) {
            g_serverFrameLine = 775;
            events.PruneExpired();
            g_serverFrameLine = 776;
            ServerRunObjectFrame();
        }
        g_serverFrameLine = 780;
        GameRulesUpdateMatchStateAndLimits();
        g_serverFrameLine = 782;
        world.waypointGraph.RecalculateWaypointsOnVarChange();
        g_serverFrameLine = 785;
        ServerSendClientMessages();
        if (g_flServer_sim_time - g_lastMasterUpdate >= 300.0f) {
            g_serverFrameLine = 790;
            Network().NetworkPublishMasterStatus();
            g_lastMasterUpdate = g_flServer_sim_time;
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_serverFrameLine);
        throw;
    }
}

void CServer::ServerUpdateClientAverageLatency(CClient* client) {
    if (!client->state || !client->active) {
        client->ping = 0.999f;
        return;
    }
    float total = 0;
    int count = 0;
    for (int i = 0; i < 32; ++i) {
        CClientFrame* frame = &client->frames[i];
        if (frame->ackTime > 0) {
            total += frame->ackTime - frame->sentTime;
            ++count;
        }
    }
    if (count)
        total /= count;
    client->ping = total;
    if (client->ping > 0.999)
        client->ping = 0.999f;
    else if (client->ping < 0)
        client->ping = 0;
}

void CServer::ServerUpdateClientLatencies(int index) {
    if (index >= 0)
        ServerUpdateClientAverageLatency(&clients[index]);
    else {
        CClient* client = g_pServer_clients;
        for (int i = 0; i < maxClients; ++i, ++client)
            ServerUpdateClientAverageLatency(client);
    }
}

void CServer::ServerResetFrameDatagram() {
    SizeBufferResetExtended(&frameDatagram);
}

struct EntityDeltaState;
struct PlayerDeltaState;
struct NetworkDelta : CNet {
    void NetworkMessageParseDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkMessageWriteDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkWritePlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkReadPlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkWriteCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
    void NetworkReadCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
};

static inline void WriteObjectDelta(ShineSizeBuffer* msg, ServerSnapshotEntity* from,
                                    ServerSnapshotEntity* to, int force) {
    ((NetworkDelta&)g_networkMessages).NetworkMessageWriteDeltaObject(
        msg, (EntityDeltaState*)from, (EntityDeltaState*)to, force);
}

void CServer::ServerWriteSnapshotObjectDeltas(ShineSizeBuffer* msg, CClientFrame* from, CClientFrame* to) {
    int oldCount = !from ? 0 : from->entityCount;
    ServerSnapshotEntity* oldState = 0;
    ServerSnapshotEntity* newState;
    int newIndex = 0, oldIndex = 0;
    while (newIndex < to->entityCount || oldIndex < oldCount) {
        int newNumber, oldNumber;
        if (newIndex >= to->entityCount)
            newNumber = 99999;
        else {
            newState = &snapshotEntities[(to->firstEntity + newIndex) & 2047];
            newNumber = newState->number;
        }
        if (oldIndex >= oldCount)
            oldNumber = 99999;
        else {
            oldState = &snapshotEntities[(from->firstEntity + oldIndex) & 2047];
            oldNumber = oldState->number;
        }
        if (newNumber == oldNumber) {
            WriteObjectDelta(msg, oldState, newState, 0);
            ++oldIndex;
            ++newIndex;
            continue;
        }
        if (newNumber < oldNumber) {
            WriteObjectDelta(msg, &baselineEntities[newNumber], newState, 1);
            ++newIndex;
            continue;
        }
        if (newNumber > oldNumber) {
            WriteObjectDelta(msg, oldState, 0, 1);
            ++oldIndex;
        }
    }
    g_networkMessages.NetworkMessageWriteBits(msg, 0, 10);
}

extern "C" int __cdecl CompareSnapshotEntities(const void* a, const void* b) {
    CEntity* first = *(CEntity* const*)a;
    CEntity* second = *(CEntity* const*)b;
    if (first->number == second->number)
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "oa->s.Id != ob->s.Id", "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Server.cpp", 985);
    return first->number < second->number ? -1 : 1;
}

int CServer::ServerQueueClientSnapshotMessage(CClient* client) {
    SHINE_GUARD("CServer::mfSendClientDatagram") {
        ShineSizeBuffer msg, reliable;
        unsigned char data[8192], reliableData[8192];
        char info[1024];
        // The typed calls keep separate VC6 stack cleanups in the guarded path.
        void (__cdecl* reset)(ShineSizeBuffer*) = SizeBufferResetExtended;
        reset(&msg);
        reset(&reliable);
        msg.data = data;
        msg.capacity = sizeof(data);
        reliable.data = reliableData;
        reliable.capacity = sizeof(reliableData);
        if (g_logServerOrigin) {
            g_serverOriginFile = fopen("srv_org", "a");
            CEntity* player = objectTable[client->playerState->clientEntityIndex];
            fprintf(g_serverOriginFile, "%10.3f %10.3f\n", player->netOrigin[1], player->netOrigin[2]);
            fflush(g_serverOriginFile);
            fclose(g_serverOriginFile);
        }
        ConsoleVariableBuildModifiedInfoString(4, info);
        if (info[0]) {
            g_networkMessages.NetworkMessageWriteByte(&reliable, 16);
            g_networkMessages.NetworkMessageWriteString(&reliable, info);
            Network().NetworkSocketAppendBuffer6134(client->connection, &reliable);
        }
        CEntity* entity = objectTable[client->playerState->clientEntityIndex];
        if (entity)
            ServerBuildClientSnapshot(entity, &msg);
        if (msg.used + frameDatagram.used < msg.capacity)
            SizeBufferWrite(&msg, frameDatagram.data, frameDatagram.used);
        if (Network().NetworkSocketAppendBuffer4114(client->connection, &msg) == -1) {
            ServerDropCurrentClient(1, "Dropped due to write fail");
            return 0;
        }
        ++client->frameSequence;
        return 1;
    } SHINE_UNGUARD
}

void CServer::ServerDistributeReliableDatagram() {
    if (reliableMulticast.used) {
        CClient* client = clients;
        for (int i = 0; i < maxClients; ++i, ++client)
            if (client->state)
                SizeBufferWrite(&client->connection->channel.queuedReliable,
                                reliableMulticast.data, reliableMulticast.used);
        SizeBufferResetExtended(&reliableMulticast);
    }
}

void CServer::ServerQueueClientKeepAlive(CClient* client) {
    ShineSizeBuffer msg;
    unsigned char data[4];
    msg.data = data;
    msg.capacity = sizeof(data);
    msg.used = 0;
    msg.bit_offset = 0;
    g_networkMessages.NetworkMessageWriteByte(&msg, 1);
    if (Network().NetworkSocketAppendBuffer4114(client->connection, &msg) == -1)
        ServerDropCurrentClient(1, "Dropped due to write fail");
    client->lastMessageTime = g_uiSeconds;
}

void CServer::ServerSendClientMessages() {
    SHINE_GUARD("CServer::mfSendClientMessages") {
        ServerDistributeReliableDatagram();
        int i;
        for (i = 0, g_currentServerClient = clients; i < maxClients; ++i, ++g_currentServerClient) {
            if (!g_currentServerClient->state)
                continue;
            if (g_uiSeconds <= g_currentServerClient->nextSendTime)
                continue;
            if (g_currentServerClient->active) {
                ServerQueueClientSnapshotMessage(g_currentServerClient);
                ShineNetworkSocket* socket = g_currentServerClient->connection;
                Network().NetworkBuildAndSendGameMessage(socket, socket->channel.outgoing.used,
                                                         socket->channel.outgoing.data);
                g_currentServerClient->lastOutgoingBytes = g_currentServerClient->connection->channel.outgoing.used;
                g_currentServerClient->lastReliableBytes = g_currentServerClient->connection->channel.queuedReliable.used;
                SizeBufferResetExtended(&g_currentServerClient->connection->channel.outgoing);
            } else {
                if (Network().NetworkSocketHasNoPendingReliableBytesWrapper(g_currentServerClient->connection)
                    && g_currentServerClient->connection->channel.fragment.used) {
                    ShineSizeBuffer* src = &g_currentServerClient->connection->channel.fragment;
                    ShineSizeBuffer* dst = &g_currentServerClient->connection->channel.queuedReliable;
                    void (__cdecl* write)(ShineSizeBuffer*, const void*, int) = SizeBufferWrite;
                    if (src->used > 224) {
                        g_networkMessages.NetworkMessageWriteByte(dst, 24);
                        g_networkMessages.NetworkMessageWrite16Bits(dst, 224);
                        write(dst, src->data, 224);
                        unsigned char* rest = src->data + 224;
                        memmove(src->data, rest, src->used - 224);
                        src->used -= 224;
                    } else {
                        g_networkMessages.NetworkMessageWriteByte(dst, 25);
                        g_networkMessages.NetworkMessageWrite16Bits(dst, src->used);
                        write(dst, src->data, src->used);
                        SizeBufferResetExtended(src);
                    }
                }
                if (g_uiSeconds - g_currentServerClient->lastMessageTime > 0.5)
                    ServerQueueClientKeepAlive(g_currentServerClient);
                if (Network().NetworkSocketHasQueuedOrPendingData(g_currentServerClient->connection)) {
                    ShineNetworkSocket* socket = g_currentServerClient->connection;
                    Network().NetworkBuildAndSendGameMessage(socket, socket->channel.outgoing.used,
                                                             socket->channel.outgoing.data);
                    SizeBufferResetExtended(&g_currentServerClient->connection->channel.outgoing);
                }
            }
        }
        void (__cdecl* clearModified)(int) = ConsoleVariableClearModifiedFlags;
        clearModified(4);
    } SHINE_UNGUARD
}

void CServer::ServerQueueClientObjectBaselines(CClient* client) {
    ServerSnapshotEntity empty;
    memset(&empty, 0, sizeof(empty));
    SHINE_GUARD("CServer::mfGameContextSnapShot") {
        ShineSizeBuffer* msg = &client->connection->channel.fragment;
        for (int i = 0; i < edictCount; ++i) {
            CEntity* entity = ServerObject(i);
            if (!entity || entity->removedOrInvalid)
                continue;
            if (i > maxClients && !entity->modelIndex && !entity->renderEffects && !entity->clefIndex
                && entity->eventId <= 32 && !entity->loopSound)
                continue;
            ServerSnapshotEntity* baseline = &baselineEntities[entity->number];
            empty.number = baseline->number = entity->number;
            g_networkMessages.NetworkMessageWriteByte(msg, 17);
            WriteObjectDelta(msg, &empty, baseline, 1);
        }
        g_networkMessages.NetworkMessageWriteByte(msg, 27);
        if (msg->bit_offset) {
            ++msg->used;
            msg->bit_offset = 0;
        }
        g_networkMessages.NetworkMessageWriteByte(msg, 19);
        g_networkMessages.NetworkMessageWriteByte(msg, 3);
    } SHINE_UNGUARD
}

void CServer::ServerCaptureObjectBaselines() {
    SHINE_GUARD("CServer::mfCreateBaseState") {
        for (int i = 0; i < edictCount; ++i) {
            CEntity* entity = ServerObject(i);
            if (!entity || entity->removedOrInvalid)
                continue;
            ServerSnapshotEntity* baseline = &baselineEntities[entity->number];
            if (!(entity->serverFlags & 8)) {
                entity->netOrigin[0] = entity->origin[0];
                entity->netOrigin[1] = entity->origin[1];
                entity->netOrigin[2] = entity->origin[2];
            }
            if (!(entity->serverFlags & 16)) {
                entity->netAngles[0] = entity->angles[0];
                entity->netAngles[1] = entity->angles[1];
                entity->netAngles[2] = entity->angles[2];
            }
            memcpy(baseline, &entity->number, sizeof(*baseline));
        }
    } SHINE_UNGUARD
}

extern "C" void __cdecl ServerBroadcastReconnectCommand() {
    unsigned char data[128];
    ShineSizeBuffer msg;
    msg.data = data;
    msg.used = 0;
    msg.capacity = sizeof(data);
    g_networkMessages.NetworkMessageWriteByte(&msg, 5);
    g_networkMessages.NetworkMessageWriteString(&msg, "reconnect\n");
    Network().NetworkBroadcastReconnect(&msg, 5);
    if (g_clientRuntime.enabled)
        g_commandBuffer.CommandExecuteText("reconnect\n", 1);
}

void CServer::ServerInvokeActiveClientCallbacks() {
    active = g_serverActivationValue;
    int i = 0;
    g_currentServerClient = clients;
    if (maxClients <= 0)
        return;
    void (__cdecl* callback)(CClient*) = g_pfnActiveClient;
    do {
        if (g_currentServerClient->state && callback) {
            callback(g_currentServerClient);
            callback = g_pfnActiveClient;
        }
        ++g_currentServerClient;
    } while (++i < maxClients);
}

int ServerGameServices::ServerAllocateObjectIndex() {
    CServer* server = (CServer*)this;
    int cursor = server->freeCursor;
    float cutoff = g_flServer_game_time - 2;
    if (cutoff < 1)
        cutoff = 1;
    int index = -1;
    for (int i = cursor; i < 1024; ++i) {
        if (server->freeTimes[server->freeIndices[i]] < cutoff) {
            index = i;
            break;
        }
    }
    if (index == -1)
        index = cursor;
    int temp = server->freeIndices[cursor];
    server->freeIndices[cursor] = server->freeIndices[index];
    server->freeIndices[index] = temp;
    int number = server->freeIndices[server->freeCursor];
    ++server->freeCursor;
    if (number >= server->edictCount)
        server->edictCount = number + 1;
    return number;
}

static inline void LinkObject(CServer* server, CEntity* entity) {
    unsigned char bucket = HashDwordByteSum((unsigned)entity);
    entity->list.Unlink();
    entity->list.Reset();
    entity->list.InsertAfter(&server->objectBuckets[bucket]);
}

CEntity* ServerGameServices::ServerCreateAndLinkObjectByClassName(char* name) {
    if (!name)
        return new CEntity;
    int type = 0, subtype = 0;
    CEntity* entity = (CEntity*)ServerFactories::registry.Create(name, &type, &subtype);
    if (entity) {
        if (entity->removedOrInvalid) {
            delete entity;
            return 0;
        }
        entity->className = name;
        entity->entityType = type;
        entity->spawnParam = subtype;
        LinkObject((CServer*)this, entity);
    } else {
        entity = new CEntity;
        entity->className = name;
        LinkObject((CServer*)this, entity);
    }
    return entity;
}

CEntity* ServerGameServices::ServerCreateAndLinkObjectByType(int type, int subtype, int spawnParam) {
    SHINE_GUARD("CServer::mfCreateObject") {
        CEntity* entity = (CEntity*)ServerFactories::registry.Create(type, subtype);
        if (entity) {
            if (entity->removedOrInvalid) {
                delete entity;
                return 0;
            }
        } else {
            entity = new CEntity;
            if (!entity)
                return 0;
        }
        entity->entityType = type;
        entity->spawnParam = subtype;
        LinkObject((CServer*)this, entity);
        if (spawnParam)
            entity->Slot90(spawnParam);
        return entity;
    } SHINE_UNGUARD
}

CEntity* ServerGameServices::ServerCreateAndLinkObjectByNameAndType(char* name, int type, int subtype) {
    SHINE_GUARD("CServer::mfCreateObject2") {
        CEntity* entity = (CEntity*)ServerFactories::registry.Create(name, type, subtype);
        if (!entity)
            return 0;
        if (entity->removedOrInvalid) {
            delete entity;
            return 0;
        }
        LinkObject((CServer*)this, entity);
        return entity;
    } SHINE_UNGUARD
}

void CServer::ServerRunObjectFrame() {
    SHINE_GUARD("CServer::Fussy_Life_Of_Objects()") {
        g_objectFrameLine = 2076;
        AdvanceActiveMonsterThinkCursor();
        g_objectFrameLine = 2079;
        if (g_pfnStartServerFrame)
            g_pfnStartServerFrame();
        CEntity* entity = g_ppServer_entities[0];
        for (int i = 0; i < g_nNum_server_entities; entity = g_ppServer_entities[++i]) {
            if (!entity)
                continue;
            if (entity->removedOrInvalid) {
                g_objectFrameLine = 2093;
                entity->ServerDestroyIndexedObject();
                continue;
            }
            if (entity->client && entity != g_ppServer_entities[entity->client->playerState->clientEntityIndex])
                continue;
            if (g_flServer_game_time - entity->eventTime > 0.3) {
                if (entity->eventId > 32) {
                    entity->eventId = 32;
                    if (entity->playerState) {
                        entity->playerState->externalEvent = 32;
                        entity->playerState->events[0] = 32;
                        entity->playerState->events[1] = 32;
                    }
                }
                if (entity->freeOnEventExpire) {
                    entity->ServerDestroyIndexedObject();
                    continue;
                }
            }
            g_objectFrameLine = 2119;
            if (!entity->freeOnEventExpire)
                entity->RunMovement();
        }
        g_objectFrameLine = 2123;
        if (g_pfnEndServerFrame)
            g_pfnEndServerFrame();
        if (g_nLink_entities_on_move)
            --g_nLink_entities_on_move;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_objectFrameLine);
        throw;
    }
}
