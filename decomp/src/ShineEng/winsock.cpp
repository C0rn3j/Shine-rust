extern "C" {
__declspec(dllimport) char* __stdcall GetCommandLineA();
__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);

void *pfn_htons, *pfn_WSAGetLastError, *pfn_gethostbyname, *pfn_gethostname;
void *pfn_WSAStartup, *pfn_WSACleanup, *pfn_closesocket, *pfn_bind;
void *pfn_ioctlsocket, *pfn_socket, *pfn_htonl, *pfn_recvfrom;
void *pfn_setsockopt, *pfn_sendto, *pfn_ntohs, *pfn_ntohl;
void *pfn_inet_addr, *pfn_getsockname, *pfn_gethostbyaddr, *pfn_inet_ntoa;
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

#define RESOLVE(name) if (!(pfn_##name = GetProcAddress(module, #name))) return 0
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
