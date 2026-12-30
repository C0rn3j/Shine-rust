#include "../static_arrays.h"

struct CWorldCollision {
    unsigned char trace[0xb0];
    int headnode;
    unsigned char fieldsb4[0x7ee8 - 0xb4];

    CWorldCollision() : headnode(0) {}
};

CWorldCollision g_worldCollision;

struct SocketAddress;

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
    unsigned char broadcastAddress[16];
    int broadcastSocket, listenSocket;

    WinsockLanDriver() {
        listenSocket = -1;
        broadcastSocket = 0;
    }
};

WinsockLanDriver g_lanDriver;
extern "C" int __cdecl WinsockLoadFunctions();
int g_lanSocketActive = WinsockLoadFunctions();

ShineAllocator* g_pMemoryAllocator;

struct MemoryPoolBase : ShineAllocator {
    unsigned char buckets[0x2065c];
    int initialized;
    int stats[10];

    MemoryPoolBase() {
        g_pMemoryAllocator = this;
        initialized = 0;
        stats[0] = 0;
        stats[1] = 0;
        stats[2] = 0;
        stats[3] = 0;
        stats[4] = 0;
        stats[5] = 0;
        stats[7] = 0;
        stats[8] = 0;
    }
};

struct CMemoryPool : MemoryPoolBase {
    virtual void* Allocate(int, unsigned int);
    virtual void* Reallocate(void*, unsigned int, unsigned int);
    virtual void Free(void*);
    virtual void DumpStatus();
    virtual void VerifyFreeList();
    virtual void* GetSlot(unsigned int);
    virtual void Initialize();
    virtual void Shutdown();

    CMemoryPool() {
        Initialize();
    }
};

CMemoryPool g_memoryPool;
