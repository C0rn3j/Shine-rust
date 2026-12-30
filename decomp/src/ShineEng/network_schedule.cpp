#include "console_variables.h"
#include "network_schedule.h"
#include "static_arrays.h"
#include "cycle_timer.h"

int CNetworkSubsystem::NetworkGetClientPortBase() { return 29200; }

struct ShineScheduledNetworkCallback {
    ShineScheduledNetworkCallback* next;
    double dueTime;
    void (__cdecl* callback)(void*);
    void* argument;
};

typedef char ScheduledCallbackSize[(sizeof(ShineScheduledNetworkCallback) == 24) ? 1 : -1];

struct NetworkVcrRecord {
    double time;
    int operation;
    ShineNetworkSocket* socket;
};

extern CNet g_networkMessages;
extern int g_lanSocketActive;
extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern int g_nServer_max_clients, g_nServer_allocated_client_slots, g_nServer_active;
extern int g_nNetActiveTransportDriver, g_nIs_dedicated_server;
extern int g_clientSignonStage;
extern int g_demoPlaybackIndex;
extern ShineNetworkSocket* g_pClientConnection;
extern NetworkCvar g_cvar_hostname, g_cvar_net_showObjsEfficiency;
extern NetworkCvar g_cvar_net_publishmystatus, g_cvar_net_crypt;
extern int g_explicitChanges;
extern ShineScheduledNetworkCallback* g_networkCallbacks;
extern WinsockLanDriver* g_lanDrivers[];
extern void* pfn_htons;
extern NetworkVcrRecord g_vcrRecord;
extern double g_dClient_frame_delta_sec;
extern char g_ipxAddress[], g_tcpAddress[];
void* __cdecl memset(void*, int, unsigned int);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(memset, strcpy)
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) void* __cdecl malloc(unsigned int);
void __cdecl SizeBufferInitialize(ShineSizeBuffer*, int);
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl SizeBufferWrite(ShineSizeBuffer*, const void*, int);
void __cdecl NetworkScheduleCallback(ShineScheduledNetworkCallback*, double);
void __cdecl NetworkStartServerDiscoveryCommand();
void __cdecl NetworkListenCommand();
void __cdecl NetworkDiscoverySendScheduled(void*);
void __cdecl NetworkDiscoveryPollScheduled(void*);
void __cdecl NetworkConnectionSendScheduled(void*);
void __cdecl NetworkConnectionPollScheduled(void*);
void __cdecl NetworkMasterListRequestScheduled(void*);
void __cdecl NetworkPollMasterListScheduled(void*);
void __cdecl NetworkCopyLoopbackConnectRequest(ShineSizeBuffer*);
int __cdecl CommandLineFindArgument(char*);

// 0x10168720..0x10168797: scheduling updates these records in place.
ShineScheduledNetworkCallback g_discoverySendScheduledCallback = {0, 0, NetworkDiscoverySendScheduled, 0};
ShineScheduledNetworkCallback g_discoveryPollScheduledCallback = {0, 0, NetworkDiscoveryPollScheduled, 0};
ShineScheduledNetworkCallback g_connectSendScheduledCallback = {0, 0, NetworkConnectionSendScheduled, 0};
ShineScheduledNetworkCallback g_connectPollScheduledCallback = {0, 0, NetworkConnectionPollScheduled, 0};
ShineScheduledNetworkCallback g_masterListRequestScheduledCallback = {0, 0, NetworkMasterListRequestScheduled, 0};
}

// Views of the receiver and the first word of the existing client runtime.
struct ClientRuntime;
extern ClientRuntime g_clientRuntime;
#define CLIENT_STATE (*reinterpret_cast<int*>(&g_clientRuntime))
#define NET_STATE (*reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages))
#define ACTIVE_DRIVER g_networkDrivers[g_nNetActiveTransportDriver]
#define FOR_EACH_DRIVER \
    for (g_nNetActiveTransportDriver = 0; g_nNetActiveTransportDriver < g_networkDriverCount; \
         ++g_nNetActiveTransportDriver)

// 0x10002840
double CNetworkSubsystem::NetworkStoreCurrentTimestamp() {
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    netTime = SHINE_COUNTER_SECONDS(lo, hi);
    return netTime;
}

// 0x10002b20
extern "C" void __cdecl NetworkMaxPlayersCommand() {
    NetworkCommandView* commands = reinterpret_cast<NetworkCommandView*>(&g_commandBuffer);
    if (commands->CommandArgumentsGetCount() != 2) {
        g_pEngineHost->PrintFormatted(5, "\"maxplayers\" is \"%u\"\n", g_nServer_max_clients);
        return;
    }
    if (g_nServer_active) {
        g_pEngineHost->PrintFormatted(5, "maxplayers can not be changed while a server is running.\n");
        return;
    }
    int count = atoi(commands->CommandArgumentsGetByIndex(1));
    if (count < 1)
        count = 1;
    if (count > g_nServer_allocated_client_slots) {
        count = g_nServer_allocated_client_slots;
        g_pEngineHost->PrintFormatted(5, "\"maxplayers\" set to \"%u\"\n", count);
    }
    if (count == 1 && g_nServer_max_clients > 1)
        commands->CommandBufferAppendText("listen 0");
    else if (count > 1 && g_nServer_max_clients == 1)
        commands->CommandBufferAppendText("listen 1");
    g_nServer_max_clients = count;
}

// 0x10002c00
void CNetworkSubsystem::ServerListPrintHeader() {
    g_pEngineHost->PrintFormatted(5, "\\t10 Server\t200 Map\\t400 Users\n");
    g_pEngineHost->PrintFormatted(5, "\\t10 ---------------\\t200 ---------------\\t400 -----\n");
    printCursor = 0;
}

// 0x10002c40
void CNetworkSubsystem::ServerListPrintNewEntries() {
    int i;
    for (i = printCursor; i < hostCount; ++i) {
        if (hosts[i].maxPlayers)
            g_pEngineHost->PrintFormatted(5, "\\t10 \\b200/200 200/255|%s\\t200 %s\\t400 %2u/%2u\n",
                                          hosts[i].host, hosts[i].map, hosts[i].players, hosts[i].maxPlayers);
        else
            g_pEngineHost->PrintFormatted(5, "\\t10 \\b200/200/200/255|%s\\t200 %s\n", hosts[i].host, hosts[i].map);
    }
    printCursor = i;
}

// 0x10002ce0
void CNetworkSubsystem::ServerListPrintFooter() {
    if (hostCount)
        g_pEngineHost->PrintFormatted(5, "== end list ==\n\n");
    else
        g_pEngineHost->PrintFormatted(5, "\\b255/0/0/255|No Shine servers found.\n\n");
}

// 0x10002d20
void CNetworkSubsystem::NetworkRunScheduledCallbacks() {
    NetworkStoreCurrentTimestamp();
    if (g_cvar_net_showObjsEfficiency.integerValue)
        g_pEngineHost->PrintFormatted(20, "CustomReadMasks: %d\n", g_explicitChanges);
    // Callbacks may reschedule themselves. Read next again after the call.
    for (ShineScheduledNetworkCallback* item = g_networkCallbacks; item; item = item->next) {
        if (item->dueTime > netTime)
            break;
        g_networkCallbacks = item->next;
        item->callback(item->argument);
        if (item->next == item)
            break;
    }
    if (NET_STATE.masterQueryActive && !g_nServer_active)
        NetworkPollMasterListScheduled(0);
}

// 0x10002db0
extern "C" void __cdecl NetworkScheduleCallback(ShineScheduledNetworkCallback* item, double delay) {
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    item->dueTime = SHINE_COUNTER_SECONDS(lo, hi) + delay;
    ShineScheduledNetworkCallback* previous = 0;
    ShineScheduledNetworkCallback* next = g_networkCallbacks;
    while (next) {
        if (next == item) return;
        if (item->dueTime <= next->dueTime) break;
        previous = next;
        if (next->next == next) break;
        next = next->next;
    }
    if (!previous) {
        item->next = g_networkCallbacks;
        g_networkCallbacks = item;
    } else {
        item->next = next;
        previous->next = item;
    }
}

// 0x10002e60
extern "C" void __cdecl NetworkStartServerDiscoveryCommand() {
    if (NET_STATE.discoveryActive) return;
    if (!NET_STATE.silent && !NET_STATE.field3c) {
        g_pEngineHost->PrintFormatted(5, "\n\\t10\\b0/255/255/255|Looking for Shine servers...\n");
        NET_STATE.ServerListPrintHeader();
    }
    NET_STATE.discoveryActive = 1;
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    NET_STATE.discoveryStart = SHINE_COUNTER_SECONDS(lo, hi);
    NetworkScheduleCallback(&g_discoverySendScheduledCallback, 0.5);
    NetworkScheduleCallback(&g_discoveryPollScheduledCallback, 0.7);
    NET_STATE.hostCount = 0;
}

// 0x10002f30
extern "C" void __cdecl NetworkDiscoverySendScheduled(void*) {
    FOR_EACH_DRIVER {
        if ((NET_STATE.searchLocal || g_nNetActiveTransportDriver) && ACTIVE_DRIVER->initialized)
            ACTIVE_DRIVER->Discover(1);
    }
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    if (SHINE_COUNTER_SECONDS(lo, hi) - NET_STATE.discoveryStart < 0.5)
        NetworkScheduleCallback(&g_discoverySendScheduledCallback, 0.75);
}

// 0x10002ff0
extern "C" void __cdecl NetworkDiscoveryPollScheduled(void*) {
    FOR_EACH_DRIVER {
        if ((NET_STATE.searchLocal || g_nNetActiveTransportDriver) && ACTIVE_DRIVER->initialized)
            ACTIVE_DRIVER->Discover(0);
    }
    if (!NET_STATE.silent && !NET_STATE.field3c)
        NET_STATE.ServerListPrintNewEntries();
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    if (SHINE_COUNTER_SECONDS(lo, hi) - NET_STATE.discoveryStart < 1.5) {
        NetworkScheduleCallback(&g_discoveryPollScheduledCallback, 0.1);
        return;
    }
    if (!NET_STATE.silent && !NET_STATE.field3c)
        NET_STATE.ServerListPrintFooter();
    NET_STATE.discoveryActive = 0;
    NET_STATE.silent = 0;
    NET_STATE.searchLocal = 1;
}

// 0x100030f0
void CNetworkSubsystem::NetworkScheduleConnectionAttempt(char* address) {
    if (connectAttemptActive) return;
    connectAttemptActive = 1;
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    connectStart = SHINE_COUNTER_SECONDS(lo, hi);
    pendingConnectSocket = 0;
    strcpy(connectAddress, address);
    g_connectSendScheduledCallback.argument = connectAddress;
    NetworkScheduleCallback(&g_connectSendScheduledCallback, 0.1);
    NetworkScheduleCallback(&g_connectPollScheduledCallback, 0.75);
}

// 0x100031b0
extern "C" void __cdecl NetworkConnectionSendScheduled(void* argument) {
    char* address = (char*)argument;
    if (!NET_STATE.connectAttemptActive)
        return;
    if (!g_lanSocketActive) {
        NET_STATE.pendingConnectSocket = NET_STATE.NetworkAllocateSocketRecord();
        NET_STATE.pendingConnectSocket->channel.localPort = 0x303;
        SizeBufferResetExtended(&NET_STATE.message);
        g_networkMessages.NetworkMessageWrite32Bits_100011b0(&NET_STATE.message, -1);
        g_networkMessages.NetworkMessageWriteByte(&NET_STATE.message, 1);
        g_networkMessages.NetworkMessageWriteString(&NET_STATE.message, "SHINE");
        g_networkMessages.NetworkMessageWriteByte(&NET_STATE.message, 3);
        g_networkMessages.NetworkMessageWrite16Bits(&NET_STATE.message, 0x303);
        NetworkCopyLoopbackConnectRequest(&NET_STATE.message);
        return;
    }
    FOR_EACH_DRIVER {
        if (ACTIVE_DRIVER->initialized && !ACTIVE_DRIVER->SendConnectRequest(address)) {
            g_pEngineHost->PrintFormatted(5, "Couldn't resolve \"%s\", connect failed\n", address);
            NET_STATE.connectAttemptActive = 0;
            return;
        }
    }
    NetworkScheduleCallback(&g_connectSendScheduledCallback, 5.0);
}

// 0x100032e0
extern "C" void __cdecl NetworkConnectionPollScheduled(void*) {
    int result;
    if (!NET_STATE.connectAttemptActive) {
        NET_STATE.NetworkCloseSocketRecord(NET_STATE.pendingConnectSocket);
        NET_STATE.pendingConnectSocket = 0;
        return;
    }
    if (!g_lanSocketActive) {
        if (!NET_STATE.connectReply.used)
            return;
        SizeBufferResetExtended(&NET_STATE.message);
        SizeBufferWrite(&NET_STATE.message, NET_STATE.connectReply.data, NET_STATE.connectReply.used);
        SizeBufferResetExtended(&NET_STATE.connectReply);
        g_networkMessages.NetworkMessageResetReadCursor(&NET_STATE.message);
        if (g_networkMessages.NetworkMessageRead32(&NET_STATE.message) != -1)
            return;
        if (g_networkMessages.NetworkMessageReadUnsignedByte(&NET_STATE.message) != 0x81)
            return;
        NET_STATE.pendingConnectSocket->channel.peerPort =
            g_networkMessages.NetworkMessageReadSigned16(&NET_STATE.message);
        NET_STATE.pendingConnectSocket->channel.localPort = 0x303;
        result = 1;
    } else {
        result = g_networkDrivers[NET_STATE.pendingConnectSocket->transportDriver]->PollConnectReply();
    }
    if (result) {
        if (result != -1) {
            g_pEngineHost->PrintFormatted(5, "Connection accepted\n");
            NET_STATE.pendingConnectSocket->lastMessageTime = NET_STATE.NetworkStoreCurrentTimestamp();
            g_pClientConnection = NET_STATE.pendingConnectSocket;
            g_clientSignonStage = 0;
            NET_STATE.connectAttemptActive = 0;
            NET_STATE.pendingConnectSocket = 0;
            g_demoPlaybackIndex = -1;
            CLIENT_STATE = 2;
        } else {
            g_pEngineHost->PrintFormatted(5, "Connection request error\n");
            NET_STATE.connectAttemptActive = 0;
            NET_STATE.NetworkCloseSocketRecord(NET_STATE.pendingConnectSocket);
            NET_STATE.pendingConnectSocket = 0;
            return;
        }
    } else {
        NetworkScheduleCallback(&g_connectPollScheduledCallback, 0.5);
    }
}

typedef unsigned short (__stdcall* HtonsFn)(unsigned short);
#define RESOLVE_MASTER(onFailure) \
    if (!masterAddress.address) { \
        if (g_lanDrivers[0]->Resolve("hiredteam.cm.ru", &masterAddress) == -1) { \
            memset(&masterAddress, 0, sizeof(masterAddress)); \
            onFailure; \
            return; \
        } \
        masterAddress.port = ((HtonsFn)pfn_htons)(0x73dc); \
    }

// 0x10003470
void CNetworkSubsystem::NetworkPublishMasterStatus() {
    if (!g_lanSocketActive || !g_cvar_net_publishmystatus.integerValue || masterPublishFailed)
        return;
    RESOLVE_MASTER(masterPublishFailed = 1)
    if (!g_networkDrivers[0]->SendMasterStatus())
        masterPublishFailed = 1;
}

// 0x10003500
void CNetworkSubsystem::NetworkPublishMasterShutdownCandidate() {
    if (!g_cvar_net_publishmystatus.integerValue || masterPublishFailed || !g_lanSocketActive)
        return;
    RESOLVE_MASTER(masterPublishFailed = 1)
    if (!g_networkDrivers[0]->SendMasterShutdown())
        masterPublishFailed = 1;
}

// 0x10003590
void CNetworkSubsystem::NetworkBeginMasterListQuery() {
    if (g_nServer_active || !g_lanSocketActive)
        return;
    RESOLVE_MASTER((void)0)
    masterListCount = 0;
    masterQueryActive = 1;
    masterRequestPending = 1;
    masterListCursor = 0;
    masterListCapacity = 1024;
    if (!masterListEntries)
        masterListEntries = (ShineServerListEntry*)malloc(masterListCapacity * sizeof(ShineServerListEntry));
    memset(masterListEntries, 0, masterListCapacity * sizeof(ShineServerListEntry));
    NetworkScheduleCallback(&g_masterListRequestScheduledCallback, 0.1);
}
#undef RESOLVE_MASTER

// 0x10003690
extern "C" void __cdecl NetworkMasterListRequestScheduled(void*) {
    if (NET_STATE.masterQueryActive && NET_STATE.masterRequestPending && g_networkDrivers[0]->RequestMasterList())
        NetworkScheduleCallback(&g_masterListRequestScheduledCallback, 0.5);
}

// 0x100036d0
extern "C" void __cdecl NetworkPollMasterListScheduled(void*) {
    if (NET_STATE.masterQueryActive && g_networkDrivers[0]->PollMasterList() == -1)
        NET_STATE.masterRequestPending = 0;
}

// 0x10003700
extern "C" void __cdecl NetworkCopyLoopbackConnectRequest(ShineSizeBuffer* src) {
    SizeBufferResetExtended(&NET_STATE.connectRequest);
    SizeBufferWrite(&NET_STATE.connectRequest, src->data, src->used);
}

// 0x10003730
extern "C" void __cdecl NetworkCopyToLoopbackBufferD188(ShineSizeBuffer* src) {
    SizeBufferResetExtended(&NET_STATE.connectReply);
    SizeBufferWrite(&NET_STATE.connectReply, src->data, src->used);
}

// 0x10003760
extern "C" void __cdecl NetworkCopyToLoopbackBufferD2A8(ShineSizeBuffer* src) {
    SizeBufferResetExtended(&NET_STATE.clientMessage);
    SizeBufferWrite(&NET_STATE.clientMessage, src->data, src->used);
}

// 0x10003790
extern "C" void __cdecl NetworkCopyToLoopbackBufferF2C8(ShineSizeBuffer* src) {
    SizeBufferResetExtended(&NET_STATE.serverMessage);
    SizeBufferWrite(&NET_STATE.serverMessage, src->data, src->used);
}

// 0x100037c0
extern "C" ShineNetworkSocket* __cdecl NetworkPollLocalConnectRequest() {
    if (!NET_STATE.connectRequest.used)
        return 0;
    SizeBufferResetExtended(&NET_STATE.message);
    SizeBufferWrite(&NET_STATE.message, NET_STATE.connectRequest.data, NET_STATE.connectRequest.used);
    SizeBufferResetExtended(&NET_STATE.connectRequest);
    g_networkMessages.NetworkMessageResetReadCursor(&NET_STATE.message);
    if (g_networkMessages.NetworkMessageRead32(&NET_STATE.message) != -1)
        return 0;
    if (g_networkMessages.NetworkMessageReadUnsignedByte(&NET_STATE.message) != 1)
        return 0;
    const char* game = "SHINE";
    char* name = g_networkMessages.NetworkMessageReadString(&NET_STATE.message);
    while (1) {
        if (*name != *game)
            return 0;
        if (!*name)
            break;
        ++name;
        ++game;
    }
    if (g_networkMessages.NetworkMessageReadUnsignedByte(&NET_STATE.message) != 3)
        return 0;
    int port = g_networkMessages.NetworkMessageReadSigned16(&NET_STATE.message);
    ShineNetworkSocket* socket = NET_STATE.NetworkAllocateSocketRecord();
    if (!socket)
        return 0;
    socket->channel.localPort = 0x302;
    socket->channel.peerPort = port;
    SizeBufferResetExtended(&NET_STATE.message);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(&NET_STATE.message, -1);
    g_networkMessages.NetworkMessageWriteByte(&NET_STATE.message, 0x81);
    g_networkMessages.NetworkMessageWrite16Bits(&NET_STATE.message, (short)socket->channel.localPort);
    NetworkCopyToLoopbackBufferD188(&NET_STATE.message);
    SizeBufferResetExtended(&NET_STATE.message);
    return socket;
}

// 0x10003920
ShineNetworkSocket* CNetworkSubsystem::NetworkPollNewConnection() {
    NetworkStoreCurrentTimestamp();
    if (!g_lanSocketActive)
        return NetworkPollLocalConnectRequest();
    FOR_EACH_DRIVER {
        if (!ACTIVE_DRIVER->initialized || (g_nNetActiveTransportDriver && !listen))
            continue;
        ShineNetworkSocket* socket = ACTIVE_DRIVER->PollDiscovery();
        if (socket) {
            if (recording) {
                g_vcrRecord.time = g_dClient_frame_delta_sec;
                g_vcrRecord.operation = 1;
                g_vcrRecord.socket = socket;
            }
            return socket;
        }
    }
    if (recording) {
        g_vcrRecord.time = g_dClient_frame_delta_sec;
        g_vcrRecord.operation = 1;
        g_vcrRecord.socket = 0;
    }
    return 0;
}

// 0x100039f0
void CNetworkSubsystem::NetworkCloseSocketRecord(ShineNetworkSocket* socket) {
    if (!socket || socket->inactive)
        return;
    NetworkStoreCurrentTimestamp();
    // Local sockets stay on the active list when the LAN driver is disabled.
    if (g_lanSocketActive) {
        g_networkDrivers[0]->Close(socket);
        NetworkFreeSocketRecord(socket);
    }
}

// 0x10003a30
int CNetworkSubsystem::NetworkReceiveSocketMessage(ShineNetworkSocket* socket) {
    if (!socket)
        return -1;
    if (socket->inactive) {
        g_pEngineHost->PrintFormatted(14, "CNet::mfGetMessage: disconnected socket\n");
        return -1;
    }
    NetworkStoreCurrentTimestamp();
    SizeBufferResetExtended(&socket->channel.incoming);
    return g_networkDrivers[socket->transportDriver]->Receive(socket);
}

// 0x10003a90
int CNetworkSubsystem::NetworkSocketAppendBuffer6134(ShineNetworkSocket* socket, ShineSizeBuffer* src) {
    SizeBufferWrite(&socket->channel.queuedReliable, src->data, src->used);
    return 1;
}

// 0x10003ac0
int CNetworkSubsystem::NetworkSocketAppendBuffer4114(ShineNetworkSocket* socket, ShineSizeBuffer* src) {
    SizeBufferWrite(&socket->channel.outgoing, src->data, src->used);
    return 1;
}

// 0x10003af0
int CNetworkSubsystem::NetworkSocketHasNoPendingReliableBytesWrapper(ShineNetworkSocket* socket) {
    return NetworkSocketHasNoPendingReliableBytes(socket);
}

// 0x10003b00: also used as a two-argument stub by the reconnect broadcast.
int WinsockLanDriver::Connect(int, SocketAddress*) {
    return 0;
}

// 0x10003b10
void CNetworkSubsystem::NetworkSubsystemInitialize() {
    if (CommandLineFindArgument("-record"))
        recording = 1;
    if (CommandLineFindArgument("-listen") || !CLIENT_STATE)
        listen = 1;
    allocatedSockets = g_nServer_allocated_client_slots;
    if (CLIENT_STATE)
        ++allocatedSockets;
    g_cvar_net_showObjsEfficiency.ConsoleVariableRegister();
    g_cvar_net_crypt.ConsoleVariableRegister();
    NetworkStoreCurrentTimestamp();
    for (int i = 0; i < allocatedSockets; ++i) {
        ShineNetworkSocket* socket = (ShineNetworkSocket*)g_pMemoryAllocator->Allocate(
            sizeof(ShineNetworkSocket), (unsigned int)"malloc");
        socket->next = freeSockets;
        freeSockets = socket;
        socket->inactive = 1;
    }
    SizeBufferInitialize(&message, 8192);
    g_cvar_hostname.ConsoleVariableRegister();
    g_cvar_net_publishmystatus.ConsoleVariableRegister();
    if (g_nIs_dedicated_server)
        g_cvar_net_publishmystatus.ConsoleVariableSetFloatValue(1.0f);
    if (!g_lanSocketActive) {
#define INIT_LOOPBACK(member) \
        memset(member##Data, 0, sizeof(member##Data)); \
        memset(&member, 0, sizeof(member)); \
        member.data = member##Data; \
        member.capacity = sizeof(member##Data);
        INIT_LOOPBACK(connectRequest)
        INIT_LOOPBACK(connectReply)
        INIT_LOOPBACK(clientMessage)
        INIT_LOOPBACK(serverMessage)
#undef INIT_LOOPBACK
        NetworkInitHook();
        return;
    }
    NetworkCommandView* commands = reinterpret_cast<NetworkCommandView*>(&g_commandBuffer);
    commands->CommandRegister("serlist", NetworkStartServerDiscoveryCommand);
    commands->CommandRegister("listen", NetworkListenCommand);
    commands->CommandRegister("maxplayers", NetworkMaxPlayersCommand);
    FOR_EACH_DRIVER {
        int socket = ACTIVE_DRIVER->Initialize();
        if (socket == -1)
            continue;
        ACTIVE_DRIVER->initialized = 1;
        ACTIVE_DRIVER->controlSocket = socket;
        if (listen)
            ACTIVE_DRIVER->Listen(1);
    }
    if (g_ipxAddress[0])
        g_pEngineHost->PrintFormatted(4, "  IPX address: %s\n", g_ipxAddress);
    if (g_tcpAddress[0])
        g_pEngineHost->PrintFormatted(4, "  TCP/IP address: %s\n", g_tcpAddress);
    NetworkInitHook();
}

// 0x10003db0
void CNetworkSubsystem::NetworkSubsystemShutdown() {
    NetworkStoreCurrentTimestamp();
    for (ShineNetworkSocket* socket = activeSockets; socket; socket = socket->next)
        NetworkCloseSocketRecord(socket);
    if (!g_lanSocketActive)
        return;
    FOR_EACH_DRIVER {
        if (ACTIVE_DRIVER->initialized == 1) {
            ACTIVE_DRIVER->Shutdown();
            ACTIVE_DRIVER->initialized = 0;
        }
    }
    if (vcrFile != -1)
        g_pEngineHost->PrintFormatted(5, "Closing vcrfile.\n");
}

// 0x10003e50
int CNetworkSubsystem::NetworkSocketHasNoPendingReliableBytes(ShineNetworkSocket* socket) {
    return socket->channel.unacknowledgedSize == 0;
}

// 0x10003e70
int CNetworkSubsystem::NetworkHasPendingReliableData(ShineNetworkSocket* socket) {
    if (socket->channel.incomingAcknowledged > socket->channel.lastReliableSendSequence &&
        socket->channel.incomingReliableAck != socket->channel.outgoingReliableSequence)
        return 1;
    if (!socket->channel.unacknowledgedSize && socket->channel.queuedReliable.used)
        return 1;
    return 0;
}

// 0x10003ec0
int CNetworkSubsystem::NetworkSocketHasQueuedOrPendingData(ShineNetworkSocket* socket) {
    if (socket->channel.queuedReliable.used || socket->channel.outgoing.used ||
        socket->channel.unacknowledgedSize)
        return 1;
    return 0;
}

#undef FOR_EACH_DRIVER
#undef ACTIVE_DRIVER
#undef NET_STATE
#undef CLIENT_STATE
