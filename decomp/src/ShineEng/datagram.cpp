#include "datagram.h"
#include "console_variables.h"
#include "server_services.h"

extern CNet g_networkMessages;
extern int g_lanSocketActive;
extern float g_uiSeconds;
extern WinsockLanDriver g_lanDriver;
extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern int g_nNetActiveTransportDriver, g_nNetActiveLanDriverIndex;
extern unsigned char g_datagramBuffer[8192];
extern char g_serverMapName[64];
extern NetworkCvar g_cvar_hostname;
extern int g_nServer_max_clients;
NetworkDriverView* g_networkDrivers[8] = { &g_datagramDriver };
int g_networkDriverCount = 1;
WinsockLanDriver* g_lanDrivers[8] = { &g_lanDriver };
int g_lanDriverCount = 1;
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl SizeBufferWrite(ShineSizeBuffer*, const void*, int);
int __cdecl CommandLineFindArgument(char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(strcpy, memset)
__declspec(dllimport) unsigned long __stdcall GetTickCount();
extern void* pfn_htons;
}
typedef unsigned short (__stdcall* HtonsFn)(unsigned short);

#define NET_STATE (*reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages))
#define ACTIVE_LAN g_lanDrivers[g_nNetActiveLanDriverIndex]
#define FOR_EACH_LAN \
    for (g_nNetActiveLanDriverIndex = 0; g_nNetActiveLanDriverIndex < g_lanDriverCount; \
         ++g_nNetActiveLanDriverIndex)

int DatagramDriver::Send(ShineNetworkSocket* socket, ShineSizeBuffer* msg) {
    if (g_lanDrivers[socket->lanDriver]->Send(socket->udpSocket, msg->data, msg->used,
                                             &socket->peerAddress) == -1)
        return -1;
    socket->lastSendTime = g_uiSeconds;
    ++packetsSent;
    return 1;
}

int DatagramDriver::Receive(ShineNetworkSocket* socket) {
    int size;
    if (g_lanSocketActive) {
        SocketAddress from;
        size = g_lanDrivers[socket->lanDriver]->Receive(socket->udpSocket, g_datagramBuffer,
                                                       sizeof(g_datagramBuffer), &from);
        if (!size)
            return 0;
        if (size == -1) {
            g_pEngineHost->PrintFormatted(5, "CNetDriverDgrm::mfGetMessage() - reading error\n");
            return -1;
        }
        if (g_lanDrivers[socket->lanDriver]->Compare(&from, &socket->peerAddress) == -1)
            return -1;
        if (socket->peerAddress.port != from.port)
            socket->peerAddress.port = from.port;
        if (*(int*)g_datagramBuffer == -1)
            return 0;
        SizeBufferResetExtended(&socket->channel.incoming);
        SizeBufferWrite(&socket->channel.incoming, g_datagramBuffer, size);
    } else if (socket->channel.localPort == 0x302) {
        SizeBufferWrite(&socket->channel.incoming, NET_STATE.clientMessage.data, NET_STATE.clientMessage.used);
        size = NET_STATE.clientMessage.used;
        SizeBufferResetExtended(&NET_STATE.clientMessage);
    } else if (socket->channel.localPort == 0x303) {
        SizeBufferWrite(&socket->channel.incoming, NET_STATE.serverMessage.data, NET_STATE.serverMessage.used);
        size = NET_STATE.serverMessage.used;
        SizeBufferResetExtended(&NET_STATE.serverMessage);
    } else
        size = 0;
    if (!NET_STATE.NetworkValidateGameMessageHeader(socket, &socket->channel.incoming))
        return 0;
    return size;
}

extern "C" void __cdecl NetworkPrintChannelStatistics(ShineNetworkSocket* socket) {
    g_pEngineHost->PrintFormatted(5, "channel %s statistics:\noutgoing sequence: %lu\n"
                                  "incomming sequnce: %lu\ntotal dropped: %lu\n",
                                  socket->peerText, socket->channel.outgoingSequence,
                                  socket->channel.incomingSequence, socket->channel.droppedPackets);
}

static inline int ComparePeerName(const char* a, const char* b, int limit) {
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
            break;
    }
    return 0;
}

static inline int SameText(const char* a, const char* b) {
    while (1) {
        if (*a != *b)
            return 0;
        if (!*a)
            return 1;
        ++a;
        ++b;
    }
}

extern "C" void __cdecl NetworkStatisticsCommand() {
    if (g_commandBuffer.CommandArgumentsGetCount() == 1) {
        g_pEngineHost->PrintFormatted(5, "unreliable messages sent   = %i\n", NET_STATE.unreliableSent);
        g_pEngineHost->PrintFormatted(5, "unreliable messages recv   = %i\n", NET_STATE.unreliableReceived);
        g_pEngineHost->PrintFormatted(5, "reliable messages sent     = %i\n", NET_STATE.reliableSent);
        g_pEngineHost->PrintFormatted(5, "reliable messages received = %i\n", NET_STATE.reliableReceived);
        g_pEngineHost->PrintFormatted(5, "packetsSent                = %i\n", g_datagramDriver.packetsSent);
        g_pEngineHost->PrintFormatted(5, "packetsReSent              = %i\n", g_datagramDriver.packetsResent);
        g_pEngineHost->PrintFormatted(5, "packetsReceived            = %i\n", g_datagramDriver.packetsReceived);
        g_pEngineHost->PrintFormatted(5, "droppedDatagrams           = %i\n", g_datagramDriver.droppedDatagrams);
        return;
    }
    ShineNetworkSocket* socket;
    if (SameText(g_commandBuffer.CommandArgumentsGetByIndex(1), "all")) {
        for (socket = NET_STATE.activeSockets; socket; socket = socket->next)
            NetworkPrintChannelStatistics(socket);
        return;
    }
    for (socket = NET_STATE.activeSockets; socket; socket = socket->next)
        if (!ComparePeerName(g_commandBuffer.CommandArgumentsGetByIndex(1), socket->peerText, 99999))
            break;
    if (!socket)
        for (socket = NET_STATE.freeSockets; socket; socket = socket->next)
            if (!ComparePeerName(g_commandBuffer.CommandArgumentsGetByIndex(1), socket->peerText, 99999))
                break;
    if (socket)
        NetworkPrintChannelStatistics(socket);
}

int DatagramDriver::Initialize() {
    driverIndex = g_nNetActiveTransportDriver;
    g_commandBuffer.CommandRegister("net_stats", NetworkStatisticsCommand);
    if (CommandLineFindArgument("-nolan"))
        return -1;
    for (int i = 0; i < g_lanDriverCount; ++i) {
        int socket = g_lanDrivers[i]->Initialize();
        if (socket != -1) {
            g_lanDrivers[i]->initialized = 1;
            g_lanDrivers[i]->controlSocket = socket;
        }
    }
    return 0;
}

void DatagramDriver::Shutdown() {
    for (int i = 0; i < g_lanDriverCount; ++i) {
        if (g_lanDrivers[i]->initialized) {
            g_lanDrivers[i]->Shutdown();
            g_lanDrivers[i]->initialized = 0;
        }
    }
}

void DatagramDriver::Close(ShineNetworkSocket* socket) {
    g_lanDrivers[0]->CloseSocket(socket->udpSocket);
}

void DatagramDriver::Listen(int enable) {
    for (int i = 0; i < g_lanDriverCount; ++i)
        if (g_lanDrivers[i]->initialized)
            g_lanDrivers[i]->Listen(enable);
}

static inline void CopyAddress(void* dest, const void* src, int size) {
    if (!(((unsigned)dest | (unsigned)src | size) & 3)) {
        for (int i = 0; i < (size >> 2); ++i)
            ((int*)dest)[i] = ((const int*)src)[i];
    } else {
        for (int j = 0; j < size; ++j)
            ((char*)dest)[j] = ((const char*)src)[j];
    }
}

static inline void CopyText(char* dest, const char* src) {
    while (*src)
        *dest++ = *src++;
    *dest = 0;
}

static inline int TextLength(const char* text) {
    int len = 0;
    while (text[len])
        ++len;
    return len;
}

static inline void AppendText(char* dest, const char* src) {
    int len = TextLength(dest);
    CopyText(dest + len, src);
}

#define MESSAGE NET_STATE.message

static inline void SendAcceptance(int fd, ShineNetworkSocket* socket, SocketAddress* address) {
    SizeBufferResetExtended(&MESSAGE);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(&MESSAGE, -1);
    g_networkMessages.NetworkMessageWriteByte(&MESSAGE, 0x81);
    g_networkMessages.NetworkMessageWrite16Bits(&MESSAGE, (short)socket->channel.localPort);
    ACTIVE_LAN->Send(fd, MESSAGE.data, MESSAGE.used, address);
    SizeBufferResetExtended(&MESSAGE);
}

ShineNetworkSocket* DatagramDriver::DatagramPollDiscoveryAndConnect() {
    SocketAddress from, local;
    int fd = ACTIVE_LAN->PollListenSocket();
    if (fd == -1)
        return 0;
    SizeBufferResetExtended(&MESSAGE);
    int size = ACTIVE_LAN->Receive(fd, MESSAGE.data, MESSAGE.capacity, &from);
    if ((unsigned)size < 4)
        return 0;
    MESSAGE.used = size;
    g_networkMessages.NetworkMessageResetReadCursor(&MESSAGE);
    if (g_networkMessages.NetworkMessageRead32(&MESSAGE) != -1)
        return 0;
    int command = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
    if (command == 2) {
        if (!SameText(g_networkMessages.NetworkMessageReadString(&MESSAGE), "SHINE"))
            return 0;
        SizeBufferResetExtended(&MESSAGE);
        g_networkMessages.NetworkMessageWrite32Bits_100011b0(&MESSAGE, -1);
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, 0x83);
        ACTIVE_LAN->LocalAddress(fd, &local);
        g_networkMessages.NetworkMessageWriteString(&MESSAGE, ACTIVE_LAN->FormatAddress(&local));
        g_networkMessages.NetworkMessageWriteString(&MESSAGE, g_cvar_hostname.stringValue);
        g_networkMessages.NetworkMessageWriteString(&MESSAGE, g_serverMapName);
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, NET_STATE.activeClients);
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, g_nServer_max_clients);
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, 3);
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, g_serverServices.GameRulesGetCurrentType());
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, g_pServer_game_rules->settings->tactical);
        ACTIVE_LAN->Send(fd, MESSAGE.data, MESSAGE.used, &from);
        SizeBufferResetExtended(&MESSAGE);
        return 0;
    }
    if (command == 0x60) {
        MESSAGE.data[4] = 0x61;
        ACTIVE_LAN->Send(fd, MESSAGE.data, MESSAGE.used, &from);
        return 0;
    }
    if (command != 1)
        return 0;
    if (!SameText(g_networkMessages.NetworkMessageReadString(&MESSAGE), "SHINE"))
        return 0;
    if (g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE) != 3)
        return 0;
    int port = g_networkMessages.NetworkMessageReadSigned16(&MESSAGE);
    ShineNetworkSocket* socket;
    for (socket = NET_STATE.activeSockets; socket; socket = socket->next) {
        if (socket->transportDriver != g_nNetActiveTransportDriver)
            continue;
        if (!ACTIVE_LAN->Compare(&from, &socket->peerAddress)) {
            if (NET_STATE.netTime - socket->connectTime >= 2.0) {
                NET_STATE.NetworkCloseSocketRecord(socket);
                return 0;
            }
            fd = socket->udpSocket;
            SendAcceptance(fd, socket, &from);
            return 0;
        }
    }
    socket = NET_STATE.NetworkAllocateSocketRecord();
    if (!socket)
        return 0;
    fd = ACTIVE_LAN->OpenClientPort();
    if (fd == -1) {
        NET_STATE.NetworkFreeSocketRecord(socket);
        return 0;
    }
    if (ACTIVE_LAN->Connect(fd, &from) == -1) {
        ACTIVE_LAN->CloseSocket(fd);
        NET_STATE.NetworkFreeSocketRecord(socket);
        return 0;
    }
    socket->udpSocket = fd;
    socket->lanDriver = g_nNetActiveLanDriverIndex;
    CopyText(socket->peerText, ACTIVE_LAN->FormatAddress(&from));
    ACTIVE_LAN->LocalAddress(fd, &local);
    socket->channel.localPort = ACTIVE_LAN->GetPort(&local);
    socket->channel.peerPort = (unsigned short)port;
    CopyAddress(&socket->peerAddress, &from, sizeof(from));
    SendAcceptance(fd, socket, &from);
    return socket;
}

ShineNetworkSocket* DatagramDriver::PollDiscovery() {
    ShineNetworkSocket* socket = 0;
    FOR_EACH_LAN {
        if (ACTIVE_LAN->initialized) {
            socket = DatagramPollDiscoveryAndConnect();
            if (socket)
                break;
        }
    }
    return socket;
}

void DatagramDriver::DatagramPollLanDiscovery(int send) {
    SocketAddress from, local;
    ACTIVE_LAN->LocalAddress(ACTIVE_LAN->controlSocket, &local);
    if (send) {
        SizeBufferResetExtended(&MESSAGE);
        g_networkMessages.NetworkMessageWrite32Bits_100011b0(&MESSAGE, -1);
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, 2);
        g_networkMessages.NetworkMessageWriteString(&MESSAGE, "SHINE");
        g_networkMessages.NetworkMessageWriteByte(&MESSAGE, 3);
        ACTIVE_LAN->Broadcast(ACTIVE_LAN->controlSocket, MESSAGE.data, MESSAGE.used);
        SizeBufferResetExtended(&MESSAGE);
    }
    for (;;) {
        int size = ACTIVE_LAN->Receive(ACTIVE_LAN->controlSocket, MESSAGE.data, MESSAGE.capacity, &from);
        if (size <= 0)
            return;
        if ((unsigned)size < 4)
            continue;
        MESSAGE.used = size;
        if (NET_STATE.hostCount == 8)
            continue;
        g_networkMessages.NetworkMessageResetReadCursor(&MESSAGE);
        if (g_networkMessages.NetworkMessageRead32(&MESSAGE) != -1)
            continue;
        if (g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE) != 0x83)
            continue;
        ACTIVE_LAN->ParseAddress(g_networkMessages.NetworkMessageReadString(&MESSAGE), &from);
        int i;
        for (i = 0; i < NET_STATE.hostCount; ++i)
            if (!ACTIVE_LAN->Compare(&from, &NET_STATE.hosts[i].address))
                break;
        if (i < NET_STATE.hostCount)
            continue;
        ++NET_STATE.hostCount;
        CopyText(NET_STATE.hosts[i].host, g_networkMessages.NetworkMessageReadString(&MESSAGE));
        CopyText(NET_STATE.hosts[i].map, g_networkMessages.NetworkMessageReadString(&MESSAGE));
        NET_STATE.hosts[i].players = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
        NET_STATE.hosts[i].maxPlayers = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
        if (g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE) != 3) {
            CopyText(NET_STATE.hosts[i].addressText, NET_STATE.hosts[i].host);
            NET_STATE.hosts[i].addressText[14] = 0;
            CopyText(NET_STATE.hosts[i].host, "*");
            AppendText(NET_STATE.hosts[i].host, NET_STATE.hosts[i].addressText);
        }
        NET_STATE.hosts[i].gameType = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
        NET_STATE.hosts[i].tactical = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
        CopyAddress(&NET_STATE.hosts[i].address, &from, sizeof(from));
        NET_STATE.hosts[i].transportDriver = g_nNetActiveTransportDriver;
        NET_STATE.hosts[i].lanDriver = g_nNetActiveLanDriverIndex;
        CopyText(NET_STATE.hosts[i].addressText, ACTIVE_LAN->FormatAddress(&from));
        for (int j = 0; j < NET_STATE.hostCount; ++j) {
            if (j != i && !ComparePeerName(NET_STATE.hosts[i].host, NET_STATE.hosts[j].host, 99999)) {
                int len = TextLength(NET_STATE.hosts[i].host);
                if (len < 63 && NET_STATE.hosts[i].host[len - 1] > '8') {
                    NET_STATE.hosts[i].host[len] = '0';
                    NET_STATE.hosts[i].host[len + 1] = 0;
                } else
                    ++NET_STATE.hosts[i].host[len - 1];
                j = -1;
            }
        }
    }
}

void DatagramDriver::Discover(int flags) {
    FOR_EACH_LAN {
        if (NET_STATE.hostCount == 8)
            break;
        if (ACTIVE_LAN->initialized)
            DatagramPollLanDiscovery(flags);
    }
}

int DatagramDriver::SendMasterStatus() {
    return g_lanDrivers[0]->SendMasterStatus();
}

int DatagramDriver::SendMasterShutdown() {
    return g_lanDrivers[0]->SendMasterShutdown();
}

int DatagramDriver::RequestMasterList() {
    if (!NET_STATE.masterSocket) {
        int fd = g_lanDrivers[0]->OpenClientPort();
        if (fd == -1)
            return 0;
        ShineNetworkSocket* socket = NET_STATE.NetworkAllocateSocketRecord();
        if (!socket) {
            g_lanDrivers[0]->CloseSocket(fd);
            return 0;
        }
        socket->udpSocket = fd;
        socket->lanDriver = g_nNetActiveLanDriverIndex;
        NET_STATE.masterSocket = socket;
    }
    SizeBufferResetExtended(&NET_STATE.message);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(&NET_STATE.message, -1);
    g_networkMessages.NetworkMessageWriteByte(&NET_STATE.message, 0x5e);
    g_networkMessages.NetworkMessageWrite16Bits(&NET_STATE.message, NET_STATE.masterListCursor);
    return g_lanDrivers[0]->Send(NET_STATE.masterSocket->udpSocket, NET_STATE.message.data,
                                 NET_STATE.message.used, &NET_STATE.masterAddress) != -1;
}

extern "C" void __cdecl NetworkProbeListedServers() {
    ShineSizeBuffer msg;
    unsigned char data[256];
    memset(&msg, 0, sizeof(msg));
    msg.data = data;
    msg.capacity = sizeof(data);
    for (int i = 0; i < NET_STATE.masterListCount; ++i) {
        ShineServerListEntry* entry = &NET_STATE.masterListEntries[i];
        if (GetTickCount() - entry->lastProbe >= 2000) {
            SizeBufferResetExtended(&msg);
            g_networkMessages.NetworkMessageWrite32Bits_100011b0(&msg, -1);
            g_networkMessages.NetworkMessageWriteByte(&msg, 0x60);
            g_networkMessages.NetworkMessageWrite32Bits_100011d0(&msg, g_uiSeconds);
            g_lanDrivers[0]->Send(NET_STATE.masterSocket->udpSocket, msg.data, msg.used, &entry->address);
            entry->lastProbe = GetTickCount();
        }
    }
}

int DatagramDriver::PollMasterList() {
    SocketAddress from;
    memset(&from, 0, sizeof(from));
    ShineNetworkSocket* socket = NET_STATE.masterSocket;
    if (!socket)
        return 0;
    NetworkProbeListedServers();
    SizeBufferResetExtended(&MESSAGE);
    int size = g_lanDrivers[0]->Receive(socket->udpSocket, MESSAGE.data, MESSAGE.capacity, &from);
    if (!size || size == -1)
        return size;
    MESSAGE.used = size;
    g_networkMessages.NetworkMessageResetReadCursor(&MESSAGE);
    if (g_networkMessages.NetworkMessageRead32(&MESSAGE) != -1)
        return 0;
    int command = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
    if (command == 0x61) {
        for (int i = 0; i < NET_STATE.masterListCount; ++i) {
            ShineServerListEntry* entry = &NET_STATE.masterListEntries[i];
            if (!g_lanDrivers[0]->Compare(&entry->address, &from)) {
                entry->ping = (int)((g_uiSeconds - g_networkMessages.NetworkMessageReadFloat32(&MESSAGE)) * 1000.0);
                if (entry->ping > 999 || entry->ping < 0)
                    entry->ping = 999;
                return 1;
            }
        }
        return 0;
    }
    if (command != 0x5f)
        return 0;
    int count = (char)g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
    if (count == -1)
        return -1;
    if (NET_STATE.masterListCount >= NET_STATE.masterListCapacity)
        return -1;
    if (g_networkMessages.NetworkMessageReadSigned16(&MESSAGE) >= NET_STATE.masterListCursor) {
        for (int i = 0; i < count; ++i) {
            ShineServerListEntry* entry = &NET_STATE.masterListEntries[NET_STATE.masterListCount];
            strcpy(entry->host, g_networkMessages.NetworkMessageReadString(&MESSAGE));
            strcpy(entry->map, g_networkMessages.NetworkMessageReadString(&MESSAGE));
            g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
            entry->players = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
            entry->maxPlayers = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
            entry->address.address = g_networkMessages.NetworkMessageRead32(&MESSAGE);
            entry->address.port = ((HtonsFn)pfn_htons)(g_networkMessages.NetworkMessageReadSigned16(&MESSAGE));
            entry->address.family = 2;
            entry->gameType = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
            entry->tactical = g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE);
            entry->ping = 999;
            entry->lastProbe = 0;
            ++NET_STATE.masterListCount;
            g_pEngineHost->PrintFormatted(5, "%s %s %lu/%lu addr %s\n", entry->host, entry->map,
                                          entry->players, entry->maxPlayers,
                                          g_lanDrivers[0]->FormatAddress(&entry->address));
        }
        NET_STATE.masterListCursor = g_networkMessages.NetworkMessageReadSigned16(&MESSAGE);
    }
    return 1;
}

int DatagramDriver::PollConnectReply() {
    ShineNetworkSocket* socket = NET_STATE.pendingConnectSocket;
    SocketAddress from;
    SizeBufferResetExtended(&MESSAGE);
    int size = g_lanDrivers[socket->lanDriver]->Receive(NET_STATE.pendingConnectSocket->udpSocket,
                                                       MESSAGE.data, MESSAGE.capacity, &from);
    if (!size)
        return 0;
    if (size == -1)
        return -1;
    if ((unsigned)size < 4)
        return 0;
    if (g_lanDrivers[socket->lanDriver]->Compare(&from, &NET_STATE.resolvedAddress) == -1)
        return 0;
    MESSAGE.used = size;
    g_networkMessages.NetworkMessageResetReadCursor(&MESSAGE);
    g_networkMessages.NetworkMessageRead32(&MESSAGE);
    if (g_networkMessages.NetworkMessageReadUnsignedByte(&MESSAGE) != 0x81)
        return 0;
    CopyAddress(&socket->peerAddress, &from, sizeof(from));
    socket->channel.peerPort = g_networkMessages.NetworkMessageReadSigned16(&MESSAGE);
    SizeBufferResetExtended(&MESSAGE);
    if (g_lanDrivers[socket->lanDriver]->Connect(socket->udpSocket, &socket->peerAddress) == -1) {
        g_pEngineHost->PrintFormatted(5, "Unable to connect to game socket\n");
        return 0;
    }
    return 1;
}

int DatagramDriver::DatagramSendConnectRequest(SocketAddress* address) {
    if (!NET_STATE.pendingConnectSocket) {
        int fd = ACTIVE_LAN->OpenClientPort();
        if (fd == -1)
            return 0;
        ShineNetworkSocket* socket = NET_STATE.NetworkAllocateSocketRecord();
        if (!socket)
            goto closeSocket;
        socket->udpSocket = fd;
        socket->lanDriver = g_nNetActiveLanDriverIndex;
        if (ACTIVE_LAN->Connect(fd, address) == -1) {
            NET_STATE.NetworkFreeSocketRecord(socket);
closeSocket:
            ACTIVE_LAN->CloseSocket(fd);
            return 0;
        }
        NET_STATE.pendingConnectSocket = socket;
        SocketAddress local;
        ACTIVE_LAN->LocalAddress(socket->udpSocket, &local);
        socket->channel.localPort = ACTIVE_LAN->GetPort(&local);
    }
    g_pEngineHost->PrintFormatted(5, "connecting to %s...\n", NET_STATE.connectAddress);
    SizeBufferResetExtended(&MESSAGE);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(&MESSAGE, -1);
    g_networkMessages.NetworkMessageWriteByte(&MESSAGE, 1);
    g_networkMessages.NetworkMessageWriteString(&MESSAGE, "SHINE");
    g_networkMessages.NetworkMessageWriteByte(&MESSAGE, 3);
    g_networkMessages.NetworkMessageWrite16Bits(&MESSAGE, (short)NET_STATE.pendingConnectSocket->channel.localPort);
    ACTIVE_LAN->Send(NET_STATE.pendingConnectSocket->udpSocket, MESSAGE.data, MESSAGE.used, address);
    return 1;
}

int DatagramDriver::SendConnectRequest(char* address) {
    for (int i = 0; i < g_lanDriverCount; ++i)
        if (g_lanDrivers[i]->initialized)
            if (g_lanDrivers[i]->Resolve(address, &NET_STATE.resolvedAddress) != -1)
                return Connect(&NET_STATE.resolvedAddress);
    return 0;
}

int DatagramDriver::Connect(SocketAddress* address) {
    int result = 0;
    FOR_EACH_LAN {
        if (ACTIVE_LAN->initialized) {
            result = DatagramSendConnectRequest(address);
            if (result)
                break;
        }
    }
    return result;
}
