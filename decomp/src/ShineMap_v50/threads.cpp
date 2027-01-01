struct SYSTEM_INFO {
    unsigned dwOemId;
    unsigned dwPageSize;
    void* lpMinimumApplicationAddress;
    void* lpMaximumApplicationAddress;
    unsigned dwActiveProcessorMask;
    unsigned dwNumberOfProcessors;
    unsigned dwProcessorType;
    unsigned dwAllocationGranularity;
    unsigned short wProcessorLevel;
    unsigned short wProcessorRevision;
};
struct CRITICAL_SECTION {
    void* DebugInfo;
    long LockCount;
    long RecursionCount;
    void* OwningThread;
    void* LockSemaphore;
    unsigned SpinCount;
};
typedef unsigned long (__stdcall *LPTHREAD_START_ROUTINE)(void*);

extern "C" {
__declspec(dllimport) void __stdcall GetSystemInfo(SYSTEM_INFO*);
__declspec(dllimport) void __stdcall InitializeCriticalSection(CRITICAL_SECTION*);
__declspec(dllimport) void __stdcall DeleteCriticalSection(CRITICAL_SECTION*);
__declspec(dllimport) void __stdcall EnterCriticalSection(CRITICAL_SECTION*);
__declspec(dllimport) void __stdcall LeaveCriticalSection(CRITICAL_SECTION*);
__declspec(dllimport) void* __stdcall CreateThread(void*, unsigned, LPTHREAD_START_ROUTINE, void*, unsigned, unsigned long*);
__declspec(dllimport) unsigned __stdcall WaitForSingleObject(void*, unsigned);

extern void AbortCompiler(const char*, ...);
extern void PrintCompilerMessage(const char*, ...);
extern void PrintVerboseMessage(const char*, ...);
extern double GetTimerSeconds();
extern void UpdateConsoleProgressBar(int);
extern void SetConsoleCursorPos(int, int);
extern void SetConsoleForegroundColor(int);
extern void WriteColoredConsoleText(const char*, ...);
extern void DrawConsoleBox(int, int, int, int);

extern int g_nWorkerThreads;
extern int g_bThreaded;
extern int g_bThreadLocked;
extern int g_nDispatchCount;
extern int g_nDispatchIndex;
extern int g_nDispatchMode;
extern int g_nLastBar;
extern int g_nLastPercent;
extern void (*g_pfnJobCallback)(int);
extern CRITICAL_SECTION g_csThreadLock;

static inline void ThreadLock() {
    if (g_bThreaded) {
        EnterCriticalSection(&g_csThreadLock);
        if (g_bThreadLocked) AbortCompiler("Recursive ThreadLock");
        g_bThreadLocked = 1;
    }
}

static inline void ThreadUnlock() {
    if (g_bThreaded) {
        if (!g_bThreadLocked) AbortCompiler("ThreadUnlock without lock");
        g_bThreadLocked = 0;
        LeaveCriticalSection(&g_csThreadLock);
    }
}

void RunIndexedWorkerLoop() {
    while (1) {
        ThreadLock();
        if (g_nDispatchIndex == g_nDispatchCount) {
            ThreadUnlock();
            return;
        }
        int bar = (g_nDispatchIndex * 255) / g_nDispatchCount;
        if (bar != g_nLastBar) {
            g_nLastBar = bar;
            UpdateConsoleProgressBar(bar + 2);
        }
        int pct = (g_nDispatchIndex * 100) / g_nDispatchCount;
        if (pct != g_nLastPercent) {
            g_nLastPercent = pct;
            SetConsoleCursorPos(45, 4);
            SetConsoleForegroundColor(6);
            WriteColoredConsoleText("%3d Perc", pct);
        }
        int index = g_nDispatchIndex;
        g_nDispatchIndex++;
        ThreadUnlock();
        if (index == -1) return;
        g_pfnJobCallback(index);
    }
}

void RunWorkerThreads(int count, int mode, void (*threadProc)(int)) {
    void* handles[64];
    unsigned long ids[64];
    int start = (int)GetTimerSeconds();
    g_nDispatchIndex = 0;
    g_nDispatchCount = count;
    g_nLastBar = -1;
    g_nDispatchMode = mode;
    g_bThreaded = 1;
    UpdateConsoleProgressBar(0);
    InitializeCriticalSection(&g_csThreadLock);
    if (g_nWorkerThreads == 1) {
        threadProc(0);
    } else {
        for (int i = 0; i < g_nWorkerThreads; i++) {
            handles[i] = CreateThread(0, 0, (LPTHREAD_START_ROUTINE)threadProc, (void*)i, 0, &ids[i]);
        }
        for (i = 0; i < g_nWorkerThreads; i++) {
            WaitForSingleObject(handles[i], 0xffffffff);
        }
    }
    DeleteCriticalSection(&g_csThreadLock);
    g_bThreaded = 0;
    int end = (int)GetTimerSeconds();
    PrintVerboseMessage("(%i)\n", end - start);
    UpdateConsoleProgressBar(0);
    SetConsoleForegroundColor(7);
    DrawConsoleBox(40, 1, 39, 3);
}

void DetectWorkerThreadCount() {
    SYSTEM_INFO info;
    if (g_nWorkerThreads == -1) {
        GetSystemInfo(&info);
        g_nWorkerThreads = info.dwNumberOfProcessors;
        if (g_nWorkerThreads < 1 || g_nWorkerThreads > 32) {
            g_nWorkerThreads = 1;
        }
    }
    PrintCompilerMessage("%i threads\n", g_nWorkerThreads);
}

void DispatchIndexedJobs(int count, int showProgress, void* callback, const char* label) {
    SYSTEM_INFO info;
    if (g_nWorkerThreads == -1) {
        GetSystemInfo(&info);
        g_nWorkerThreads = info.dwNumberOfProcessors;
        if (g_nWorkerThreads < 1 || g_nWorkerThreads > 32) {
            g_nWorkerThreads = 1;
        }
        PrintCompilerMessage("%i threads\n", g_nWorkerThreads);
    }
    g_pfnJobCallback = (void (*)(int))callback;
    SetConsoleCursorPos(45, 2);
    SetConsoleForegroundColor(6);
    WriteColoredConsoleText("%s...", label);
    RunWorkerThreads(count, showProgress, (void (*)(int))RunIndexedWorkerLoop);
}
}
