#include "startup.h"
#include "entity_client.h"

struct _iobuf;
struct _timeb {
    long time;
    unsigned short millitm;
    short timezone, dstflag;
};

struct LogExceptionRecord {
    unsigned code, flags;
    LogExceptionRecord* nested;
    void* address;
};

struct LogExceptionPointers {
    LogExceptionRecord* record;
    void* context;
};

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern int g_nServer_active, g_nIs_dedicated_server;
extern ShineConsoleVariable g_cvar_Developer;
extern void* exceptionInfo;
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) long __cdecl ftell(_iobuf*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) void __cdecl _ftime(_timeb*);
__declspec(dllimport) char* __cdecl strncat(char*, const char*, unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
}

struct UIPathHost;
extern UIPathHost* g_pRealShineApp;
// The same app pointer supplies the shutdown receiver and the flag at +0x18.
struct LogAppView {
    void* vtable;
    int field04;
    void *inputDevice, *joystick, *headTracker, *weaponTracker;
    int initialized;
    void ShutdownFilesystemAndMemory();
    void ShutdownServerClients(int reason);
};

// Both calls load 0x1029f3c8 into ECX.
struct LogScreen {
    void RenderGameFrame(int flags);
    void SetSystemOverlayStatusMessage(char* message);
};

extern LogScreen g_logScreen;
extern ClientRuntime g_clientRuntime;
extern CConsole g_console;
extern char g_errorHistory[];
extern int g_errorHistoryCount;
extern _iobuf* g_shineLog;

void EndGameAndCleanup(const char* reason, int flags);
void ShowFatalErrorAndExit(const char* fmt, ...);
void ShowFatalErrorDialogAndExit(const char* fmt, ...);
void ShineLogWriteFormatted(int flush, const char* fmt, ...);

struct CSystemInterface : ShineEngineHost {
    virtual void LogMessage();
    virtual unsigned GetTimeMs();
    virtual int Slot4c(int, int);
    virtual void HandleHelpCommandLineArg(int argc, char** argv, int* index);
    virtual void SystemMessageCandidate(const char* message);
};

enum ESystemPrintLevel {
    PRINT_FATAL_1 = 1, PRINT_FATAL_2 = 2, PRINT_WARNING_YELLOW = 3,
    PRINT_LOG_AND_CONSOLE = 4, PRINT_CONSOLE = 5, PRINT_DEBUG_OUT = 6,
    PRINT_FILE_LOG = 7, PRINT_DEV_LOG_1 = 8, PRINT_DEV_LOG_2 = 9,
    PRINT_FILE_LOG_FLUSH = 10, PRINT_DEV_LOG_FLUSH_1 = 11, PRINT_DEV_LOG_FLUSH_2 = 12,
    PRINT_ERROR_POPUP = 13, PRINT_DEV_CONSOLE = 14, PRINT_GPF_FATAL = 15,
    PRINT_YELLOW_TEXT = 16, PRINT_WARNING_RED = 17, PRINT_WARNING_GREEN = 18,
    PRINT_OVERLAY_STATUS = 20
};

void CSystemInterface::LogMessage() {
    g_pEngineHost->PrintFormatted(PRINT_DEBUG_OUT, "Commandline options:\n");
}

// The original passes formatted text on as the format string again.
void SystemFatalErrorFormatted(const char* fmt, ...) {
    char text[2048];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    g_pEngineHost->AppendConsoleEdit(text);
    ShineLogWriteFormatted(1, text);
    EndGameAndCleanup(text, 0);
}

void CSystemInterface::SystemMessageCandidate(const char* message) {
    g_pEngineHost->AppendConsoleEdit(message);
    ShineLogWriteFormatted(1, message);
}

void ShineEngineHost::ReportContext(const char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    if (g_errorHistoryCount)
        strcat(g_errorHistory, "<-");
    strcat(g_errorHistory, text);
    ++g_errorHistoryCount;
}

void ShineEngineHost::ReportException(const char* fmt, ...) {
    char text[2048], report[8192];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    if (g_errorHistoryCount)
        strcat(g_errorHistory, "<-");
    strcat(g_errorHistory, text);
    strcpy(report, "Shine Critical Error!\nHistory:\n");

    // Walk the accumulated contexts backwards, starting at the terminator.
    int pos = strlen(g_errorHistory);
    int separator = 0;
    while (pos) {
        int end = pos;
        while (true) {
            if (pos == 0)
                break;
            if (g_errorHistory[pos] == '-' && g_errorHistory[pos - 1] == '<')
                break;
            pos--;
        }
        if (separator && end - pos > 0)
            strcat(report, " --> ");
        separator = 1;
        if (end - pos > 0) {
            if (pos)
                strncat(report, g_errorHistory + pos + 1, end - pos);
            else
                strncat(report, g_errorHistory, end + 1);
        }
        if (!pos)
            break;
        pos -= 2;
    }

    // ShineRun saves the Win32 exception pointers in its filter.
    LogExceptionPointers* info = (LogExceptionPointers*)exceptionInfo;
    if (info && info->record) {
        LogExceptionRecord* record = info->record;
        const char* description;
        switch (record->code) {
        case 0x80000002: description = "Datatype misalignment"; break;
        case 0x80000001: description = "Guard page"; break;
        case 0x80000003: description = "Breakpoint"; break;
        case 0xc0000005: description = "Access violation"; break;
        case 0x80000004: description = "Single step"; break;
        case 0xc0000006: description = "In page error"; break;
        case 0xc000008c: description = "Array bounds exceeded"; break;
        case 0xc000001d: description = "Illegal instruction"; break;
        case 0xc0000025: description = "Noncontinuable exception"; break;
        case 0xc0000026: description = "Invalid disposition"; break;
        case 0xc0000008: description = "Invalid handle"; break;
        case 0xc000008d: description = "Float denormal operand"; break;
        case 0xc000008e: description = "Float divide by zero"; break;
        case 0xc000008f: description = "Float inexact result"; break;
        case 0xc0000090: description = "Float invalid operation"; break;
        case 0xc0000091: description = "Float overflow"; break;
        case 0xc0000092: description = "Float stack check"; break;
        case 0xc0000093: description = "Float underflow"; break;
        case 0xc0000094: description = "Integer divide by zero"; break;
        case 0xc0000095: description = "Integer overflow"; break;
        case 0xc0000096: description = "Privileged instruction"; break;
        case 0xc00000fd: description = "Stack overflow"; break;
        default: description = "Unknown exception"; break;
        }
        sprintf(text, "\n\n(Exception Code: 0x%x: { %s },   Address: 0x%x)",
                record->code, description, (unsigned)record->address);
        strcat(report, text);
    }
    PrintFormatted(PRINT_GPF_FATAL, report);
}

void ShineEngineHost::ErrorFormatted(const char* fmt, ...) {
    char text[2048];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    PrintFormatted(PRINT_FATAL_2, text);
}

void ShineEngineHost::PrintFormatted(int level, const char* fmt, ...) {
    char text[2048], colored[256];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    switch (level) {
    case PRINT_FATAL_1:
    case PRINT_FATAL_2:
        EndGameAndCleanup("Fatal Error", 1);
        g_pEngineHost->AppendConsoleEdit(text);
        ShineLogWriteFormatted(1, text);
        if (g_pRealShineApp && ((LogAppView*)g_pRealShineApp)->initialized)
            ((LogAppView*)g_pRealShineApp)->ShutdownFilesystemAndMemory();
        ShowFatalErrorAndExit(text);
        break;
    case PRINT_GPF_FATAL:
        if (g_nServer_active)
            ((LogAppView*)g_pRealShineApp)->ShutdownServerClients(1);
        g_clientRuntime.ClientDisconnectAndReset("General Protection Fault", 1);
        g_pEngineHost->AppendConsoleEdit(text);
        ShineLogWriteFormatted(1, text);
        if (g_pRealShineApp && ((LogAppView*)g_pRealShineApp)->initialized)
            ((LogAppView*)g_pRealShineApp)->ShutdownFilesystemAndMemory();
        ShowFatalErrorDialogAndExit(text);
        break;
    case PRINT_ERROR_POPUP:
        if (g_pEngineHost)
            SystemFatalErrorFormatted(text);
        break;
    case PRINT_WARNING_YELLOW:
    case PRINT_YELLOW_TEXT:
    case PRINT_WARNING_RED:
    case PRINT_WARNING_GREEN:
        g_pEngineHost->AppendConsoleEdit(text);
        ShineLogWriteFormatted(1, text);
        if (g_console.initialized) {
            if (level == PRINT_WARNING_YELLOW)
                sprintf(colored, "\\b%i/%i/%i/%i|WARNING: ", 255, 255, 0, 255);
            else if (level == PRINT_YELLOW_TEXT)
                sprintf(colored, "\\b%i/%i/%i/%i|", 255, 255, 0, 255);
            else if (level == PRINT_WARNING_RED)
                sprintf(colored, "\\b%i/%i/%i/%i|WARNING: ", 255, 0, 0, 255);
            else if (level == PRINT_WARNING_GREEN)
                sprintf(colored, "\\b%i/%i/%i/%i|WARNING: ", 0, 255, 0, 255);
            strcat(colored, text);
            g_console.AppendFormatted(colored);
            g_logScreen.RenderGameFrame(10);
        }
        break;
    case PRINT_LOG_AND_CONSOLE:
        g_pEngineHost->AppendConsoleEdit(text);
        ShineLogWriteFormatted(1, text);
        if (g_console.initialized) {
            g_console.AppendFormatted(text);
            g_logScreen.RenderGameFrame(10);
        }
        break;
    case PRINT_CONSOLE:
        if (g_console.initialized && !g_nIs_dedicated_server) {
            g_console.AppendFormatted(text);
            g_logScreen.RenderGameFrame(10);
        } else
            g_pEngineHost->AppendConsoleEdit(text);
        break;
    case PRINT_OVERLAY_STATUS:
        g_logScreen.SetSystemOverlayStatusMessage(text);
        break;
    case PRINT_DEV_CONSOLE:
        if (g_cvar_Developer.integerValue && g_console.initialized) {
            g_console.AppendFormatted(text);
            g_logScreen.RenderGameFrame(10);
        } else
            g_pEngineHost->AppendConsoleEdit(text);
        break;
    case PRINT_DEBUG_OUT:
        g_pEngineHost->AppendConsoleEdit(text);
        break;
    case PRINT_FILE_LOG:
        ShineLogWriteFormatted(0, text);
        break;
    case PRINT_DEV_LOG_1:
        if (g_cvar_Developer.integerValue >= 1)
            ShineLogWriteFormatted(0, text);
        break;
    case PRINT_DEV_LOG_2:
        if (g_cvar_Developer.integerValue >= 2)
            ShineLogWriteFormatted(0, text);
        break;
    case PRINT_FILE_LOG_FLUSH:
        ShineLogWriteFormatted(1, text);
        break;
    case PRINT_DEV_LOG_FLUSH_1:
        if (g_cvar_Developer.integerValue >= 1)
            ShineLogWriteFormatted(1, text);
        break;
    case PRINT_DEV_LOG_FLUSH_2:
        if (g_cvar_Developer.integerValue >= 2)
            ShineLogWriteFormatted(1, text);
        break;
    }
}

void ShineLogWriteFormatted(int flush, const char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    // The size limit is checked only on first open, even on a flush.
    if (!g_shineLog) {
        g_shineLog = fopen("ShineLog.txt", "a+");
        fseek(g_shineLog, 0, 2);
        long length = ftell(g_shineLog);
        fseek(g_shineLog, 0, 0);
        if (length > 0x10000) {
            fclose(g_shineLog);
            g_shineLog = fopen("ShineLog.txt", "w");
        }
    }
    fprintf(g_shineLog, "%s", text);
    if (flush)
        fflush(g_shineLog);
}

unsigned CSystemInterface::GetTimeMs() {
    _timeb now;
    _ftime(&now);
    return (unsigned)now.time * 1000 + now.millitm;
}
