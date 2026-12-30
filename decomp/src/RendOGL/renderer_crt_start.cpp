// Both DLLs use the same VC6 startup library. Build a separate renderer object.
#include "../ShineEng/crt_start.cpp"

extern "C" __declspec(dllimport) int __stdcall DisableThreadLibraryCalls(void*);

extern "C" int __stdcall DllMain(void* module, unsigned long reason, void*) {
    if (reason == 1 && !rawDllMain) DisableThreadLibraryCalls(module);
    return 1;
}
