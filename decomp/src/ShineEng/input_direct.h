#ifndef SHINE_ENGINE_INPUT_DIRECT_H
#define SHINE_ENGINE_INPUT_DIRECT_H

#include "sound_interfaces.h"
#include "input_events.h"

extern "C" ShineEngineHost* g_pEngineHost;
struct IDirectInputA;
struct CDirectInputDevice;
struct InputGuid;
struct InputDeviceInstance;
typedef int (__stdcall *EnumInputCallback)(const InputDeviceInstance*, void*);

struct CDirectInputBase : DirectXError {
    IDirectInputA* m_DirectInput;
    void* module;

    CDirectInputBase();
    virtual ~CDirectInputBase();
    virtual long SetDirectInputInterfacePointer(IDirectInputA*);
    virtual void ReleaseDirectInputBaseInterfaces();
    long InitializeDirectInputInterface(void*);
    long CreateDirectInputDevice(const InputGuid&, CDirectInputDevice*);
    long EnumDirectInputDevices(unsigned, EnumInputCallback, void*, unsigned);
};

typedef char CheckDirectInputBase[sizeof(CDirectInputBase) == 12 ? 1 : -1];

// Primary slots 0c/10 update acquisition and poll; 18/20 acquire and release.
// The secondary DirectInput vptr at +8 generates the adjusting destructor thunk.
struct CDirectInputManager : CSystemServiceBase, CDirectInputBase {
    CDirectInputDevice* mouse;
    int mouseAcquired;

    CDirectInputManager();
    virtual ~CDirectInputManager();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot0c();
    virtual void Slot10();
    virtual inline void Slot18();
    virtual int GetStatus() { return 2; }
    virtual inline void Slot20();
};

struct CDirectInputLightGunDevice : CDirectInputManager {
    CDirectInputDevice* gun;
    int acquired;
    int fields24[3];
    void* gunModule;
    int handheldMode;
    unsigned char down[4], active[2];

    CDirectInputLightGunDevice();
    virtual ~CDirectInputLightGunDevice();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot0c();
    virtual void Slot10();
    virtual inline void Slot18();
    virtual int GetStatus() { return 3; }
    virtual inline void Slot20();
};
typedef char CheckDirectInputManager[sizeof(CDirectInputManager) == 0x1c ? 1 : -1];
typedef char CheckLightGunDevice[sizeof(CDirectInputLightGunDevice) == 0x40 ? 1 : -1];

typedef int (__stdcall *TrackerInitFn)(void**, char*);
typedef int (__stdcall *TrackerReleaseFn)(void*);
typedef int (__stdcall *TrackerModeFn)(void*, int, int);
typedef int (__stdcall *TrackerReadFn)(void*, double*);

struct CWin32TrackerDriver : CWin32TrackerBase {
    int index, enabled;
    void *module, *handle;
    int network;
    TrackerInitFn init;
    TrackerReleaseFn release;
    TrackerModeFn setMode;
    void *setTimeout, *reset, *setZero;
    TrackerReadFn read;
    void *connect, *disconnect;
    double orientation[3];

    CWin32TrackerDriver(int);
    virtual ~CWin32TrackerDriver();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot10();
    virtual void Slot14() {}
    virtual void Slot18() {}
    void LoadTrackerDriverDll();

    void ReleaseTracker() {
        if (handle) {
            int result = release(handle);
            if (result)
                g_pEngineHost->PrintFormatted(5, "fnTrackerRelease() returned %i\n", result);
        }
        handle = 0;
    }
};
typedef char CheckTrackerDriver[sizeof(CWin32TrackerDriver) == 0x58 ? 1 : -1];

struct CWin32JoystickDevice : CWin32JoystickBase {
    int initialized, deviceId, hasPov;
    unsigned lastButtons, lastPov;
    int axesMapped;
    unsigned flags, numButtons;

    CWin32JoystickDevice();
    virtual ~CWin32JoystickDevice();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot0c(CUserCmd*);
    virtual void Slot10();
    virtual void Slot14() {}
    virtual void Slot18() {}
    int PollWin32JoystickPosition();
    // Same queue entry points as CSystemServiceBase; neither reads this.
    void InputQueueEventType4(int, int, int, int, int, int);
    void InputQueueEventType5(int, int, int);
};
typedef char CheckJoystickDevice[sizeof(CWin32JoystickDevice) == 0x24 ? 1 : -1];

#endif
