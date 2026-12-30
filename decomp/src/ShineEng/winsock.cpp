#include "network_schedule.h"
#include "console_variables.h"

// Winsock 1.1 functions are resolved individually in WinsockLoadFunctions.
struct WinsockHost {
    char* name;
    char** aliases;
    short family, length;
    unsigned int** addresses;
};

extern "C" {
__declspec(dllimport) char* __stdcall GetCommandLineA();
__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);

void* pfn_htons;
int (__stdcall *pfn_WSAGetLastError)();
WinsockHost* (__stdcall *pfn_gethostbyname)(const char*);
int (__stdcall *pfn_gethostname)(char*, int);
int (__stdcall *pfn_WSAStartup)(unsigned short, void*);
int (__stdcall *pfn_WSACleanup)();
int (__stdcall *pfn_closesocket)(int);
int (__stdcall *pfn_bind)(int, const SocketAddress*, int);
int (__stdcall *pfn_ioctlsocket)(int, unsigned, unsigned*);
int (__stdcall *pfn_socket)(int, int, int);
unsigned (__stdcall *pfn_htonl)(unsigned);
int (__stdcall *pfn_recvfrom)(int, void*, int, int, SocketAddress*, int*);
int (__stdcall *pfn_setsockopt)(int, int, int, const void*, int);
int (__stdcall *pfn_sendto)(int, const void*, int, int, const SocketAddress*, int);
unsigned short (__stdcall *pfn_ntohs)(unsigned short);
unsigned (__stdcall *pfn_ntohl)(unsigned);
unsigned (__stdcall *pfn_inet_addr)(const char*);
int (__stdcall *pfn_getsockname)(int, SocketAddress*, int*);
WinsockHost* (__stdcall *pfn_gethostbyaddr)(const void*, int, int);
char* (__stdcall *pfn_inet_ntoa)(unsigned);
}

// The scheduler shares the raw htons pointer.
typedef unsigned short (__stdcall* HtonsFn)(unsigned short);
#define Htons ((HtonsFn)pfn_htons)

template<class T>
static inline T LoadFunction(void* module, const char* name, T& slot) {
    return slot = (T)GetProcAddress(module, name);
}

// Keep any resolved entries on failure. The command-line tests include
// the leading space and only recognize these two capitalizations.
extern "C" int __cdecl WinsockLoadFunctions() {
    char* args = GetCommandLineA();
    if (strstr(args, " -notcp") || strstr(args, " -NOTCP"))
        return 0;
    void* module = LoadLibraryA("wsock32.dll");
    if (!module)
        return 0;

#define RESOLVE(name) if (!LoadFunction(module, #name, pfn_##name)) return 0
    RESOLVE(bind);
    RESOLVE(closesocket);
    RESOLVE(gethostbyaddr);
    RESOLVE(gethostbyname);
    RESOLVE(gethostname);
    RESOLVE(getsockname);
    RESOLVE(htonl);
    RESOLVE(htons);
    RESOLVE(inet_addr);
    RESOLVE(inet_ntoa);
    RESOLVE(ioctlsocket);
    RESOLVE(ntohl);
    RESOLVE(ntohs);
    RESOLVE(recvfrom);
    RESOLVE(sendto);
    RESOLVE(setsockopt);
    RESOLVE(socket);
    RESOLVE(WSACleanup);
    RESOLVE(WSAGetLastError);
    RESOLVE(WSAStartup);
#undef RESOLVE
    return 1;
}

struct IdealRuleSettings {
    char field00[0x50];
    int tactical;
};
struct IdealServerRules {
    char field00[0x48];
    IdealRuleSettings* settings;
};
struct ServerGameServices {
    char* ResolveEntityModelOrInlineName(char*);
    int ServerFindOrPrecacheSoundIndex(char*);
    int ServerAllocateObjectIndex();
    struct CEntity* ServerCreateAndLinkObjectByClassName(char*);
    int GameRulesGetCurrentType();
    void PlaySound(CEntity*, int, const char*, int, float);
};

extern IdealServerRules* g_pServer_game_rules;
extern int g_lanSocketActive;
extern CNet g_networkMessages;
#define NET_STATE (*reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages))

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern ServerGameServices g_serverServices;
extern NetworkCvar g_cvar_hostname;
extern int g_nServer_max_clients, g_nArgc;
extern char** g_ppArgv;
extern char g_tcpAddress[], g_serverMapName[64];
char g_formattedAddress[24];

int __cdecl CommandLineFindArgument(char*);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) char* __cdecl strrchr(const char*, int);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
void* __cdecl memset(void*, int, unsigned);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
}

enum {
    AF_INET = 2, SOCK_DGRAM = 2, IPPROTO_UDP = 17,
    SOL_SOCKET = 0xffff, SO_BROADCAST = 0x20,
    FIONREAD = 0x4004667f, FIONBIO = 0x8004667e,
    WSAEWOULDBLOCK = 10035, WSAECONNREFUSED = 10061
};

// 0x1012d110. VC6 places both switch tables after the return.
void WinsockLanDriver::PrintLastError() {
    char text[256];
    const char* message;
    switch (pfn_WSAGetLastError()) {
    case 10050: message = "The network subsystem has failed.\n"; break;
    case 10036: message = "A blocking Windows Sockets 1.1 call is in progress, or the\n"
                          "service provider is still processing a callback function.\n"; break;
    case 10014: message = "The name parameter is not a valid part of the\n user address space.\n"; break;
    case 10004: message = "A blocking Windows Socket 1.1 call was canceled through WSACancelBlockingCall.\n"; break;
    case 10093: message = "WSA not initialized\n"; break;
    case 11001: message = "Authoritative Answer Host not found.\n"; break;
    case 11002: message = "Non-Authoritative Host not found, or server failure.\n"; break;
    case 11003: message = "Nonrecoverable error occurred."; break;
    case 11004: message = "Valid name, no data record of requested type."; break;
    default: message = "Unknown WSA error.\n";
    }
    strcpy(text, "...WSAError: ");
    strcat(text, message);
    g_pEngineHost->PrintFormatted(4, text);
}

// 0x1012d260. Returns the address length, ignoring recvfrom's result.
extern "C" int __cdecl WinsockDiscardOnePendingDatagram(int socket) {
    unsigned pending;
    SocketAddress from;
    if (pfn_ioctlsocket(socket, FIONREAD, &pending) == -1 || !pending)
        return 0;
    int size = sizeof(from);
    pfn_recvfrom(socket, NET_STATE.message.data, NET_STATE.message.capacity, 0, &from, &size);
    return size;
}

void WinsockLanDriver::DrainListenSocket() {
    if (g_lanSocketActive)
        for (int i = 0; i < 256; ++i)
            if (!WinsockDiscardOnePendingDatagram(listenSocket))
                break;
}

static inline int StringsEqual(const char* a, const char* b) {
    while (1) {
        if (*a != *b)
            return 0;
        if (!*a)
            return 1;
        ++a;
        ++b;
    }
}

static inline void CopyText(char* dest, const char* src) {
    while (*src)
        *dest++ = *src++;
    *dest = 0;
}

static inline int TextLength(const char* text) {
    int count = 0;
    while (text[count])
        ++count;
    return count;
}

static inline char* LastColon(char* text) {
    int count = TextLength(text);
    char* end = text + count;
    while (count--)
        if (*--end == ':')
            return end;
    return 0;
}

// 0x1012d500
int WinsockLanDriver::Initialize() {
    if (!g_lanSocketActive)
        return 0;
    if (pfn_WSAStartup(0x101, startupData)) {
        g_pEngineHost->PrintFormatted(5, "Winsock initialization failed.\n");
        return -1;
    }
    int arg = CommandLineFindArgument("-udpport");
    if (!arg) {
        listenPort = 29199;
    } else if (arg < g_nArgc - 1) {
        listenPort = atoi(g_ppArgv[arg + 1]);
    } else {
        g_pEngineHost->PrintFormatted(4, "CNetLanWINSOCK::mfInit: you must specify a number after -udpport");
        PrintLastError();
        return -1;
    }

    char name[256];
    pfn_gethostname(name, sizeof(name));
    WinsockHost* host = pfn_gethostbyname(name);
    if (host) {
        localAddress = *host->addresses[0];
        if (StringsEqual(g_cvar_hostname.stringValue, "UNNAMED")) {
            char* p = name;
            while (*p && ((*p >= '0' && *p <= '9') || *p == '.'))
                ++p;
            if (*p) {
                for (int i = 0; i < 15; ++i)
                    if (name[i] == '.')
                        break;
                name[i] = 0;
            }
            ConsoleVariableSetStringByName("hostname", name);
        }
        controlSocketCopy = OpenSocket(0);
        if (controlSocketCopy == -1) {
            g_pEngineHost->PrintFormatted(4, "CNetLanWINSOCK::mfInit: Unable to open control socket\n");
            PrintLastError();
            return -1;
        }
        broadcastAddress.family = AF_INET;
        broadcastAddress.address = 0xffffffff;
        broadcastAddress.port = Htons(listenPort);
        SocketAddress addr;
        LocalAddress(controlSocketCopy, &addr);
        CopyText(g_tcpAddress, FormatAddress(&addr));
        char* colon = LastColon(g_tcpAddress);
        if (colon)
            *colon = 0;
        Listen(1);
        g_pEngineHost->PrintFormatted(5, "Winsock Initialized\n");
        return controlSocketCopy;
    } else {
        g_pEngineHost->PrintFormatted(4, "...CNetLanWINSOCK::mfInit: gethostbyname failed\n");
        PrintLastError();
        return -1;
    }
}

void WinsockLanDriver::Shutdown() {
    Listen(0);
    CloseSocket(controlSocketCopy);
    pfn_WSACleanup();
}

int WinsockLanDriver::SendMasterStatus() {
    ShineSizeBuffer* msg = &NET_STATE.message;
    SizeBufferResetExtended(msg);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, -1);
    g_networkMessages.NetworkMessageWriteByte(msg, 0x5c);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, localAddress);
    g_networkMessages.NetworkMessageWrite16Bits(msg, listenPort);
    g_networkMessages.NetworkMessageWriteString(msg, g_cvar_hostname.stringValue);
    g_networkMessages.NetworkMessageWriteString(msg, g_serverMapName);
    g_networkMessages.NetworkMessageWriteByte(msg, NET_STATE.activeClients);
    g_networkMessages.NetworkMessageWriteByte(msg, g_nServer_max_clients);
    g_networkMessages.NetworkMessageWriteByte(msg, 3);
    g_networkMessages.NetworkMessageWriteByte(msg, g_serverServices.GameRulesGetCurrentType());
    g_networkMessages.NetworkMessageWriteByte(msg, g_pServer_game_rules->settings->tactical);
    return Send(listenSocket, msg->data, msg->used, &NET_STATE.masterAddress) != -1;
}

int WinsockLanDriver::SendMasterShutdown() {
    ShineSizeBuffer* msg = &NET_STATE.message;
    SizeBufferResetExtended(msg);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, -1);
    g_networkMessages.NetworkMessageWriteByte(msg, 0x5d);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, localAddress);
    g_networkMessages.NetworkMessageWrite16Bits(msg, listenPort);
    return Send(listenSocket, msg->data, msg->used, &NET_STATE.masterAddress) != -1;
}

// Listen(0) leaves the listener open, even when called by Shutdown.
void WinsockLanDriver::Listen(int enable) {
    if (enable && listenSocket == -1) {
        listenSocket = OpenSocket(listenPort);
        if (listenSocket == -1)
            g_pEngineHost->ErrorFormatted("CNetLanWINSOCK::mfListen: Unable to open accept socket\n");
    }
}

int WinsockLanDriver::OpenSocket(int port) {
    SocketAddress addr;
    unsigned nonblocking = 1;
    int socket = pfn_socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    if (socket == -1)
        return -1;
    if (pfn_ioctlsocket(socket, FIONBIO, &nonblocking) == -1)
        goto failed;
    addr.family = AF_INET;
    addr.address = 0;
    addr.port = Htons(port);
    if (pfn_bind(socket, &addr, sizeof(addr)))
        goto failed;
    return socket;
failed:
    pfn_closesocket(socket);
    return -1;
}

int WinsockLanDriver::OpenClientPort() {
    for (int i = 0; i < 256; ++i) {
        int port = NET_STATE.NetworkGetClientPortBase() + i;
        int socket = OpenSocket(port);
        if (socket != -1)
            return socket;
    }
    return -1;
}

void WinsockLanDriver::CloseSocket(int socket) {
    if (socket == broadcastSocket)
        broadcastSocket = 0;
    pfn_closesocket(socket);
}

int WinsockLanDriver::PollListenSocket() {
    if (listenSocket != -1) {
        unsigned pending = 0;
        if (pfn_ioctlsocket(listenSocket, FIONREAD, &pending) != -1 && pending)
            return listenSocket;
    }
    return -1;
}

int WinsockLanDriver::Receive(int socket, void* data, int length, SocketAddress* from) {
    int size = sizeof(*from);
    int result = pfn_recvfrom(socket, data, length, 0, from, &size);
    if (result == -1) {
        int error = pfn_WSAGetLastError();
        if (error == WSAEWOULDBLOCK || error == WSAECONNREFUSED)
            return 0;
    }
    return result;
}

int WinsockLanDriver::EnableBroadcast(int socket) {
    int enable = 1;
    if (pfn_setsockopt(socket, SOL_SOCKET, SO_BROADCAST, &enable, sizeof(enable)) < 0)
        return -1;
    broadcastSocket = socket;
    return 0;
}

int WinsockLanDriver::Broadcast(int socket, void* data, int length) {
    if (socket != broadcastSocket) {
        if (broadcastSocket)
            g_pEngineHost->ErrorFormatted("CNetLanWINSOCK::mfBroadcast: Attempted to use multiple broadcasts sockets\n");
        if (EnableBroadcast(socket) == -1) {
            g_pEngineHost->PrintFormatted(5, "Unable to make socket broadcast capable\n");
            return -1;
        }
    }
    return Send(socket, data, length, &broadcastAddress);
}

int WinsockLanDriver::Send(int socket, void* data, int length, SocketAddress* to) {
    int result = pfn_sendto(socket, data, length, 0, to, sizeof(*to));
    if (result == -1 && pfn_WSAGetLastError() == WSAEWOULDBLOCK)
        return 0;
    return result;
}

char* WinsockLanDriver::FormatAddress(SocketAddress* addr) {
    unsigned ip = addr->address;
    sprintf(g_formattedAddress, "%s:%d", pfn_inet_ntoa(ip), pfn_ntohs(addr->port));
    return g_formattedAddress;
}

int WinsockLanDriver::ParseAddress(char* text, SocketAddress* addr) {
    int a, b, c, d, port;
    sscanf(text, "%d.%d.%d.%d:%d", &a, &b, &c, &d, &port);
    unsigned ip = ((((((unsigned)a << 8) | b) << 8) | c) << 8) | d;
    addr->family = AF_INET;
    addr->address = pfn_htonl(ip);
    addr->port = Htons(port);
    return 0;
}

static inline void ClearAddress(void* dest, int size) {
    if (!(((unsigned)dest | size) & 3)) {
        for (int i = 0; i < (size >> 2); ++i)
            ((int*)dest)[i] = 0;
    } else {
        for (int j = 0; j < size; ++j)
            ((char*)dest)[j] = 0;
    }
}

int WinsockLanDriver::LocalAddress(int socket, SocketAddress* addr) {
    int size = sizeof(*addr);
    ClearAddress(addr, sizeof(*addr));
    pfn_getsockname(socket, addr, &size);
    unsigned ip = addr->address;
    if (!ip || ip == pfn_inet_addr("127.0.0.1"))
        addr->address = localAddress;
    return 0;
}

int WinsockLanDriver::ReverseResolve(SocketAddress* addr, char* name) {
    WinsockHost* host = pfn_gethostbyaddr(&addr->address, sizeof(addr->address), AF_INET);
    if (host) {
        char* src = host->name;
        // Exactly 127 characters exhaust the count without triggering the
        // extra decrement, so this path omits the terminator in that case.
        int left = 127;
        while (*src && left--)
            *name++ = *src++;
        if (left)
            *name = 0;
    } else {
        CopyText(name, FormatAddress(addr));
    }
    return 0;
}

int WinsockLanDriver::Resolve(char* text, SocketAddress* addr) {
    char name[256];
    memset(name, 0, sizeof(name));
    unsigned short port = Htons(listenPort);
    char* colon = strrchr(text, ':');
    if (!colon) {
        strcpy(name, text);
    } else {
        strncpy(name, text, colon - text);
        port = Htons(atoi(colon + 1));
        if (!port)
            port = Htons(listenPort);
    }
    unsigned ip = pfn_inet_addr(name);
    if (ip != 0xffffffff) {
        addr->port = port;
        addr->address = ip;
        addr->family = AF_INET;
        return 0;
    }
    WinsockHost* host = pfn_gethostbyname(name);
    if (!host) {
        g_pEngineHost->PrintFormatted(6, "CNetLanWINSOCK.mfGetAddrFromName(): couldn't resolve \"%s\"\n", name);
        return -1;
    }
    addr->family = AF_INET;
    addr->port = port;
    addr->address = *host->addresses[0];
    return 0;
}

int WinsockLanDriver::Compare(SocketAddress* a, SocketAddress* b) {
    if (a->family != b->family)
        return -1;
    if (a->address != b->address)
        return -1;
    return a->port != b->port;
}

int WinsockLanDriver::GetPort(SocketAddress* addr) {
    return pfn_ntohs(addr->port);
}

int WinsockLanDriver::SetPort(SocketAddress* addr, int port) {
    addr->port = Htons(port);
    return 0;
}
