#include "eng_types.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern char g_szEmptyString[];
extern int __cdecl EXEget_nCmdShow();
extern char* __cdecl EXEget_lpCmdLine();
extern __declspec(dllimport) int* __cdecl __p___argc();
extern __declspec(dllimport) char*** __cdecl __p___argv();
extern int __cdecl RunShineEngine(int argc, char** argv);
extern int __cdecl EngineExceptionFilter(unsigned long code, void* exceptionInfo);
extern unsigned long __cdecl _exception_code();
extern void* __cdecl _exception_info();

void* ghWnd;
void* g_hInstance;
int g_nCmdShow;
char* g_lpCmdLine;
static void* exceptionInfo;
static int argc;
static char* argv[50];
static char* programName = g_szEmptyString;

void SPI_jnmInit() {}

int RNIGetCompatibleVersion() {
    return 0x20000;
}

int __stdcall DllMain(void* module, unsigned long reason, void* reserved) {
    if (reason == 1)
        g_hInstance = module;
    return 1;
}

void SPI_jnmShineRun() {
    g_nCmdShow = EXEget_nCmdShow();
    g_lpCmdLine = EXEget_lpCmdLine();
    RunShineEngine(*__p___argc(), *__p___argv());
}

void ShineRun() {
    __try {
        g_nCmdShow = EXEget_nCmdShow();
        g_lpCmdLine = EXEget_lpCmdLine();
        argc = 1;
        argv[0] = programName;
        // Tokenize in place. Quotes have no special meaning; signed bytes
        // outside printable ASCII delimit tokens, as does a space.
        char* p = g_lpCmdLine;
        while (*p && argc < 50) {
            while (*p && (*p <= ' ' || *p > '~'))
                ++p;
            if (!*p)
                break;
            argv[argc++] = p;
            while (*p && *p > ' ' && *p <= '~')
                ++p;
            if (!*p)
                break;
            *p++ = 0;
        }
        RunShineEngine(argc, argv);
    } __except (EngineExceptionFilter(_exception_code(), exceptionInfo = _exception_info())) {
        g_pEngineHost->vtable->ReportException(g_pEngineHost, "RunShineEngine");
    }
}
}
