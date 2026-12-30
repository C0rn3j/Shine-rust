#ifndef SHINE_APP_WIN32_H
#define SHINE_APP_WIN32_H

#include "system_win32.h"

struct AppDisplay {
    virtual void Slot00(); virtual void Slot04(); virtual void Slot08(); virtual void Slot0c();
    virtual void Slot10(); virtual void Slot14(); virtual void Slot18(); virtual void Slot1c();
    virtual void Slot20(); virtual void Slot24(); virtual ~AppDisplay(); virtual int Initialize(const char*);
    virtual void Slot30(); virtual void Shutdown(int); virtual int DriverType(); virtual void Slot3c();
    virtual void Slot40(); virtual void Slot44(); virtual void Slot48(); virtual void Slot4c();
    virtual void Slot50(); virtual void Slot54(); virtual void Slot58(); virtual void Slot5c();
    virtual void Slot60(); virtual void Slot64(); virtual void Slot68(); virtual void Slot6c();
    virtual void Slot70(); virtual void Slot74(); virtual void Slot78(); virtual void Slot7c();
    virtual void Slot80(); virtual void Slot84(); virtual void Slot88(); virtual void Slot8c();
    virtual void Slot90(); virtual void Slot94(); virtual void Slot98(); virtual void Slot9c();
    virtual void SlotA0(); virtual void SlotA4(); virtual void SlotA8(); virtual void SlotAc();
    virtual void SlotB0(); virtual void SlotB4(); virtual void SlotB8(); virtual void SlotBc();
    virtual void SlotC0(); virtual void SlotC4(); virtual void SlotC8(); virtual void SlotCc();
    virtual void SlotD0(); virtual void SlotD4(); virtual void SlotD8(); virtual void SlotDc();
    virtual void SlotE0(); virtual void SlotE4(); virtual void SlotE8(); virtual void SlotEc();
    virtual void SlotF0(); virtual void SlotF4(); virtual void SlotF8(); virtual void SlotFc();
    virtual void Slot100(); virtual void Slot104(); virtual void Slot108(); virtual void Slot10c();
    virtual void Slot110(); virtual void Slot114(int);
};

struct AppHud {
    void ClientInitializeHud();
    void ClientInitializeHudResources();
};

struct CRealShineApp : CWin32SystemDriver {
    CRealShineApp();
    virtual ~CRealShineApp();
    virtual void InitDevices(int argc, char** argv);
    virtual int ConstructInput();
    virtual int LoadInputConfig();
    void LoadInputBindingsFromConfig();
    void InitializeInputHook();
    virtual int Slot1c(int argc, int argv, int name);
    virtual void Slot20();
    virtual void RunEngineMainFrame(double elapsed);
    void UnloadDynamicLibraryModule();
    int InitializeInputAndAudioDevices();
    AppDisplay* LoadAndInitializeRenderDriver(int, int, char*, struct DisplayStartup*, const char*, void (__cdecl*)());
    int InitializeSelectedRenderer(int, int, int, int);
    void InitializeServerClientSlots();
    void InitializeGameCommandsAndServerSlots();
    void EnumerateStartupConfigEntries();
    int AdvanceEngineFrameClock(double elapsed);
    void ClearGameMemory(int full);

    double frameDelta, gameTime, rawTime, lastFrame;
    int frameCount;
    void* displayModule;
};
typedef char CheckRealShineApp[sizeof(CRealShineApp) == 0x48 ? 1 : -1];

#endif
