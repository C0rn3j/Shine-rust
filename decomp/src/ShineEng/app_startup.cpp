#include "app_win32.h"
#include "config.h"
#include "guard.h"

struct WinMemoryStatus {
    unsigned length, load, totalPhysical, availablePhysical;
    unsigned totalPageFile, availablePageFile, totalVirtual, availableVirtual;
};

struct WinSystemInfo {
    unsigned architecture, pageSize;
    void *minAddress, *maxAddress;
    unsigned activeMask, processorCount, processorType, allocationGranularity;
    unsigned short level, revision;
};

extern "C" {
extern int g_nIs_dedicated_server;
void __cdecl InitializeCommandLineArguments(int, char**);
int __cdecl CommandLineFindArgument(char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) void __cdecl srand(unsigned);
__declspec(dllimport) unsigned __stdcall timeGetTime();
__declspec(dllimport) void __stdcall GlobalMemoryStatus(WinMemoryStatus*);
__declspec(dllimport) void __stdcall GetSystemInfo(WinSystemInfo*);
__declspec(dllimport) int __stdcall GetComputerNameA(char*, unsigned*);
__declspec(dllimport) int __stdcall GetUserNameA(char*, unsigned*);
}
extern CConfigFile* g_pConfigIni;
extern "C" AppDisplay* g_pIRender3D;

int CRealShineApp::ConstructInput() {
    ShineEngineHost::ConstructInput();
    InitializeInputHook();
    LoadInputBindingsFromConfig();
    return 1;
}

int CRealShineApp::LoadInputConfig() {
    ShineEngineHost::LoadInputConfig();
    return 1;
}

void CRealShineApp::Slot20() {
    if (g_pIRender3D) {
        g_pIRender3D->Shutdown(0);
        delete g_pIRender3D;
        g_pIRender3D = 0;
    }
    if (keyboard) {
        keyboard->Shutdown();
        delete keyboard;
        keyboard = 0;
    }
    if (mouse) {
        mouse->Shutdown();
        delete mouse;
        mouse = 0;
    }
    if (joystick) {
        ((CWin32JoystickBase*)joystick)->Shutdown();
        delete (CWin32JoystickBase*)joystick;
        joystick = 0;
    }
    if (headTracker) {
        ((CWin32TrackerBase*)headTracker)->Shutdown();
        delete (CWin32TrackerBase*)headTracker;
        headTracker = 0;
    }
    if (weaponTracker) {
        ((CWin32TrackerBase*)weaponTracker)->Shutdown();
        delete (CWin32TrackerBase*)weaponTracker;
        weaponTracker = 0;
    }
    UnloadDynamicLibraryModule();
}

extern "C" int RunShineEngine(int argc, char** argv) {
    char text[80];
    CConfigFile* profiles = new CConfigFile("Profiles.ini", ';');
    strcpy(text, profiles->GetString("CurProfile", "Profile", "Shine"));
    strcat(text, ".ini");
    g_pConfigIni = new CConfigFile(text, ';');
    delete profiles;
    InitializeCommandLineArguments(argc, argv);
    if (CommandLineFindArgument("-dedicated"))
        g_nIs_dedicated_server = 1;
    g_pRealShineApp = (UIPathHost*)new CRealShineApp;
    srand(timeGetTime());
    ((CRealShineApp*)g_pRealShineApp)->InitDevices(argc, argv);
    g_pEngineHost->PrintFormatted(4, "\n========Shine Initialized=========\n\n");
    g_pEngineHost->PrintFormatted(4, "System Report...\n\n");
    WinMemoryStatus memory;
    memory.length = sizeof(memory);
    GlobalMemoryStatus(&memory);
    g_pEngineHost->PrintFormatted(4, "  Total physical memory: %dK\n", memory.totalPhysical >> 10);
    // The original compares the byte count directly against 16 KiB.
    if (memory.totalPhysical <= 16384)
        g_pEngineHost->PrintFormatted(4, " (too small)\n");
    else
        g_pEngineHost->PrintFormatted(4, "\n");
    g_pEngineHost->PrintFormatted(4, "  Total virtual memory: %dK\n", memory.totalVirtual >> 10);
    WinSystemInfo system;
    GetSystemInfo(&system);
    g_pEngineHost->PrintFormatted(4, "  Number of processors: %d\n", system.processorCount);
    unsigned length = sizeof(text);
    GetComputerNameA(text, &length);
    g_pEngineHost->PrintFormatted(4, "  Computer Name: %s\n", text);
    length = sizeof(text);
    GetUserNameA(text, &length);
    g_pEngineHost->PrintFormatted(4, "  User Name: %s\n\n", text);
    g_pEngineHost->PrintFormatted(4, "\nShine-2 Engine version %4.2f (%s <%s>).\n",
                                  1.0, "Nov 16 2001", "16:13:20");
    g_pEngineHost->PrintFormatted(4, "Copyright (c) 2000 K&M company.\n\n");
    g_pEngineHost->PrintFormatted(4, "--------------------------------------\n");
    ((CRealShineApp*)g_pRealShineApp)->PumpFrame();
    ((LogAppView*)g_pRealShineApp)->ShutdownFilesystemAndMemory();
    return 0;
}
