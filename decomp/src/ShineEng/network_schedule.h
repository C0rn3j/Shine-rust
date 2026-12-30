#ifndef SHINE_NETWORK_SCHEDULE_H
#define SHINE_NETWORK_SCHEDULE_H

#include "eng_types.h"
#include "commands.h"

struct SocketChannel {
    int field00, obfuscationConfigured, peerSetting, droppedPackets, loopback;
    int incomingSequence, incomingAcknowledged, incomingReliableAck, incomingReliableSequence;
    int outgoingSequence, outgoingReliableSequence, lastReliableSendSequence;
    ShineSizeBuffer outgoing;
    unsigned char outgoingStorage[8192];
    ShineSizeBuffer queuedReliable;
    unsigned char queuedStorage[8192];
    ShineSizeBuffer incoming;
    unsigned char incomingStorage[65536];
    int unacknowledgedSize;
    unsigned char unacknowledgedData[8192];
    ShineSizeBuffer fragment;
    unsigned char fragmentStorage[65536];
    unsigned short localPort, peerPort;
};

struct SocketAddress {
    unsigned short family, port;
    unsigned int address;
    char sin_zero[8];
};

struct ShineNetworkSocket {
    ShineNetworkSocket* next;
    double connectTime, lastMessageTime, lastSendTime;
    int inactive, canSend, sendNext, transportDriver, lanDriver, udpSocket;
    int driverData, ackSequence, sendSequence, sendLength;
    unsigned char sendMessage[8192];
    int unreliableSendSequence, unreliableReceiveSequence, receiveLength;
    unsigned char receiveMessage[8192];
    SocketAddress peerAddress;
    char peerText[128];
    SocketChannel channel;
};

typedef char NetworkSocketSize[(sizeof(ShineNetworkSocket) == 0x2a1a0) ? 1 : -1];
typedef char NetworkChannelSize[(sizeof(SocketChannel) == 0x260b8) ? 1 : -1];

// Server slot shared by frame shutdown and outgoing messages.
struct CPlayerState;
struct CClientFrame {
    int areaBytes;
    unsigned char areaMask[32], playerState[0x67c];
    int entityCount, firstEntity;
    float sentTime, ackTime;
    int messageSize;
};
typedef char CheckClientFrame[sizeof(CClientFrame) == 0x6b4 ? 1 : -1];
struct CClient {
    int state, active;
    int field08, spawnCount, serverCommandSequence, field14;
    double lastMessageTime;
    ShineNetworkSocket* connection;
    int lastReliableBytes, lastOutgoingBytes, lastPlayerBytes, lastEntityBytes, suppressCount;
    unsigned char fields38[8192];
    int playerSlot, messageSize;
    union {
        int rateOrProtocol;
        int playerCount; // sv_numplayers, clamped to the single allocated slot
    };
    union {
        CPlayerState* allocatedPlayerState;
        CPlayerState* allocatedPlayers[1];
    };
    CPlayerState* playerState;
    int predictItems, field2050;
    CClientFrame frames[32];
    float nextSendTime;
    int messageOverflow;
    float ping;
    int maxMessageSize, snapshotMsec, frameSequence, deltaSequence, lastServerMessage, baselineSequence;
};
typedef char CheckClientSlot[sizeof(CClient) == 0xf6f8 ? 1 : -1];

struct ShineServerListEntry {
    char host[64], map[64], addressText[64];
    int players, maxPlayers;
    int transportDriver, lanDriver;
    SocketAddress address;
    int gameType, tactical, ping;
    unsigned lastProbe;
};

// The subsystem starts at 1019c6d8. Its allocatedSockets field overlaps
// the start of g_net, and the Winsock imports precede the loopback buffers.
struct CNetworkSubsystem {
    int GetActiveClientCount() { return activeClients; }
    int activeClients, field04;
    double netTime;
    ShineSizeBuffer message;
    ShineNetworkSocket *freeSockets, *activeSockets;
    int allocatedSockets, field3c, listen, printCursor;
    int discoveryActive, silent, searchLocal;
    float discoveryStart;
    int connectAttemptActive;
    float connectStart;
    ShineNetworkSocket* pendingConnectSocket;
    char connectAddress[256];
    SocketAddress resolvedAddress;
    int vcrFile, recording, hostCount;
    ShineServerListEntry hosts[8];
    int reliableSent, reliableReceived, unreliableSent, unreliableReceived;
    int masterQueryActive, masterRequestPending;
    ShineServerListEntry* masterListEntries;
    ShineNetworkSocket* masterSocket;
    int masterListCursor, masterListCount, masterListCapacity;
    int masterPublishFailed;
    SocketAddress masterAddress;
    void* winsockFunctions[20];
    ShineSizeBuffer connectRequest;
    unsigned char connectRequestData[256];
    ShineSizeBuffer connectReply;
    unsigned char connectReplyData[256];
    ShineSizeBuffer clientMessage;
    unsigned char clientMessageData[8192];
    ShineSizeBuffer serverMessage;
    unsigned char serverMessageData[8192];

    int NetworkGetClientPortBase();
    double NetworkStoreCurrentTimestamp();
    ShineNetworkSocket* NetworkAllocateSocketRecord();
    void NetworkFreeSocketRecord(ShineNetworkSocket* socket);
    void ServerListPrintHeader();
    void ServerListPrintNewEntries();
    void ServerListPrintFooter();
    void NetworkRunScheduledCallbacks();
    void NetworkScheduleConnectionAttempt(char*);
    void NetworkPublishMasterStatus();
    void NetworkPublishMasterShutdownCandidate();
    void NetworkBeginMasterListQuery();
    ShineNetworkSocket* NetworkPollNewConnection();
    void NetworkCloseSocketRecord(ShineNetworkSocket*);
    int NetworkReceiveSocketMessage(ShineNetworkSocket*);
    int NetworkSocketAppendBuffer6134(ShineNetworkSocket*, ShineSizeBuffer*);
    int NetworkSocketAppendBuffer4114(ShineNetworkSocket*, ShineSizeBuffer*);
    int NetworkSocketHasNoPendingReliableBytesWrapper(ShineNetworkSocket*);
    void NetworkSubsystemInitialize();
    void NetworkSubsystemShutdown();
    int NetworkSocketHasNoPendingReliableBytes(ShineNetworkSocket*);
    int NetworkHasPendingReliableData(ShineNetworkSocket*);
    int NetworkSocketHasQueuedOrPendingData(ShineNetworkSocket*);
    int NetworkBuildAndSendGameMessage(ShineNetworkSocket*, int, unsigned char*);
    int NetworkValidateGameMessageHeader(ShineNetworkSocket*, ShineSizeBuffer*);
    int NetworkBroadcastReconnect(ShineSizeBuffer*, int);
    void NetworkInitHook(); // Shared empty function at 100041f0, called with ECX = this.
};

typedef char NetworkSubsystemSize[(sizeof(CNetworkSubsystem) == 0x4c10) ? 1 : -1];
typedef char ServerListEntrySize[(sizeof(ShineServerListEntry) == 240) ? 1 : -1];

struct NetworkDriverView {
    virtual int Initialize();
    virtual void Listen(int enable);
    virtual void Discover(int);
    virtual int Connect(SocketAddress*);
    virtual int SendConnectRequest(char*);
    virtual ShineNetworkSocket* PollDiscovery();
    virtual int Receive(ShineNetworkSocket*);
    virtual int Send(ShineNetworkSocket*, ShineSizeBuffer*);
    virtual void Close(ShineNetworkSocket*);
    virtual void Shutdown();
    virtual int PollConnectReply();
    virtual int SendMasterStatus();
    virtual int SendMasterShutdown();
    virtual int RequestMasterList();
    virtual int PollMasterList();
    int field04, initialized, controlSocket;
};

typedef CCommandBuffer NetworkCommandView;
extern "C" NetworkDriverView* g_networkDrivers[];
extern "C" int g_networkDriverCount;

struct WinsockLanDriver {
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Listen(int);
    virtual int OpenSocket(int);
    virtual void CloseSocket(int);
    virtual int Connect(int, SocketAddress*);
    virtual int PollListenSocket();
    virtual int Receive(int, void*, int, SocketAddress*);
    virtual int Send(int, void*, int, SocketAddress*);
    virtual int Broadcast(int, void*, int);
    virtual char* FormatAddress(SocketAddress*);
    virtual int ParseAddress(char*, SocketAddress*);
    virtual int LocalAddress(int, SocketAddress*);
    virtual int ReverseResolve(SocketAddress*, char*);
    virtual int Resolve(char*, SocketAddress*);
    virtual int Compare(SocketAddress*, SocketAddress*);
    virtual int GetPort(SocketAddress*);
    virtual int SetPort(SocketAddress*, int);
    virtual int OpenClientPort();
    virtual int SendMasterStatus();
    virtual int SendMasterShutdown();

    int field04, initialized, controlSocket;
    unsigned char startupData[400];
    int listenPort, localAddress, controlSocketCopy;
    SocketAddress broadcastAddress;
    int broadcastSocket, listenSocket;

    void PrintLastError();
    void DrainListenSocket();
    int EnableBroadcast(int);

    WinsockLanDriver() {
        listenSocket = -1;
        broadcastSocket = 0;
    }
};

#endif
