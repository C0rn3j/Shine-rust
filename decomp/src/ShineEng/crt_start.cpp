typedef int (__cdecl *OnExit)();
typedef void (__cdecl *Initializer)();
typedef int (__stdcall *DllEntry)(void*, unsigned long, void*);

extern "C" {
extern OnExit* exitBegin;
extern OnExit* exitEnd;
__declspec(dllimport) OnExit __cdecl _onexit(OnExit);
OnExit __cdecl __dllonexit(OnExit, OnExit**, OnExit**);

OnExit __cdecl RegisterDllExit(OnExit handler) {
    if (exitBegin == (OnExit*)-1)
        return _onexit(handler);
    return __dllonexit(handler, &exitBegin, &exitEnd);
}

int __cdecl atexit(Initializer handler) {
    return RegisterDllExit((OnExit)handler) ? 0 : -1;
}

__declspec(dllimport) void* __cdecl malloc(unsigned);
__declspec(dllimport) void __cdecl free(void*);
__declspec(dllimport) extern int _adjust_fdiv;
extern int adjustFdiv;
extern int processCount;
extern Initializer __xc_a[], __xc_z[];
extern DllEntry rawDllMain;
void __cdecl _initterm(Initializer*, Initializer*);
int __stdcall DllMain(void*, unsigned long, void*);

int __stdcall _CRT_INIT(void*, unsigned long reason, void*) {
    if (reason == 0) {
        if (processCount <= 0) return 0;
        --processCount;
    }
    adjustFdiv = _adjust_fdiv;
    if (reason == 1) {
        exitBegin = (OnExit*)malloc(32 * sizeof(OnExit));
        if (!exitBegin) return 0;
        *exitBegin = 0;
        exitEnd = exitBegin;
        _initterm(__xc_a, __xc_z);
        ++processCount;
    } else if (reason == 0 && exitBegin) {
        OnExit* p = exitEnd;
        while (--p >= exitBegin)
            if (*p) (*p)();
        free(exitBegin);
        exitBegin = 0;
    }
    return 1;
}

int __stdcall _DllMainCRTStartup(void* module, unsigned long reason, void* reserved) {
    int result = 1;
    if (reason == 0 && !processCount) return 0;
    if (reason == 1 || reason == 2) {
        if (rawDllMain && !rawDllMain(module, reason, reserved)) return 0;
        result = _CRT_INIT(module, reason, reserved);
        if (!result) return result;
    }
    result = DllMain(module, reason, reserved);
    if (reason == 1 && !result)
        _CRT_INIT(module, 0, reserved);
    if (reason == 0 || reason == 3) {
        if (!_CRT_INIT(module, reason, reserved)) result = 0;
        if (result && rawDllMain) result = rawDllMain(module, reason, reserved);
    }
    return result;
}
}
