#include "sound_interfaces.h"
#include "input_events.h"
#include "entity_client.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern int g_nApp_active;
extern void *ghWnd, *g_hInstance;
extern NetworkCvar g_cvar_vid_Width, g_cvar_vid_Height;
int __cdecl CommandLineFindArgument(char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) int __stdcall FreeLibrary(void*);
}

struct InputGuid {
    unsigned data1;
    unsigned short data2, data3;
    unsigned char data4[8];
};
struct InputDeviceInstance {
    unsigned size;
    InputGuid instance, product;
    unsigned type;
    char instanceName[260], productName[260];
};
struct InputDeviceData {
    unsigned offset, data, time, sequence;
};
struct InputProperty {
    unsigned size, headerSize, object, how, value;
};
struct InputJoystickState {
    int x, y, z, rx, ry, rz, sliders[2];
    unsigned pov[4];
    unsigned char buttons[32];
};
typedef char CheckInputGuid[sizeof(InputGuid) == 16 ? 1 : -1];
typedef char CheckInputDeviceData[sizeof(InputDeviceData) == 16 ? 1 : -1];
typedef char CheckInputProperty[sizeof(InputProperty) == 20 ? 1 : -1];
typedef char CheckInputJoystickState[sizeof(InputJoystickState) == 80 ? 1 : -1];
struct InputDataFormat;
typedef int (__stdcall *EnumInputCallback)(const InputDeviceInstance*, void*);
extern "C" {
extern const InputGuid IID_IDirectInputDevice2A, GUID_SysMouse;
extern const InputDataFormat c_dfDIMouse, c_dfDIJoystick;
}

// DirectInput 7 ANSI interfaces. Only the slots used here have full prototypes.
struct IDirectInputDeviceA {
    virtual long __stdcall QueryInterface(const InputGuid&, void**);
    virtual unsigned __stdcall AddRef();
    virtual unsigned __stdcall Release();
    virtual void __stdcall GetCapabilities();
    virtual void __stdcall EnumObjects();
    virtual void __stdcall GetProperty();
    virtual long __stdcall SetProperty(unsigned, const InputProperty*);
    virtual long __stdcall Acquire();
    virtual long __stdcall Unacquire();
    virtual long __stdcall GetDeviceState(unsigned, void*);
    virtual long __stdcall GetDeviceData(unsigned, InputDeviceData*, unsigned*, unsigned);
    virtual long __stdcall SetDataFormat(const InputDataFormat*);
    virtual void __stdcall SetEventNotification();
    virtual long __stdcall SetCooperativeLevel(void*, unsigned);
    virtual void __stdcall GetObjectInfo();
    virtual void __stdcall GetDeviceInfo();
    virtual void __stdcall RunControlPanel();
    virtual void __stdcall Initialize();
};
struct IDirectInputDevice2A : IDirectInputDeviceA {
    virtual void __stdcall CreateEffect();
    virtual void __stdcall EnumEffects();
    virtual void __stdcall GetEffectInfo();
    virtual void __stdcall GetForceFeedbackState();
    virtual void __stdcall SendForceFeedbackCommand();
    virtual void __stdcall EnumCreatedEffectObjects();
    virtual void __stdcall Escape();
    virtual long __stdcall Poll();
};
struct IDirectInputA {
    virtual void __stdcall QueryInterface();
    virtual unsigned __stdcall AddRef();
    virtual unsigned __stdcall Release();
    virtual long __stdcall CreateDevice(const InputGuid&, IDirectInputDeviceA**, void*);
    virtual long __stdcall EnumDevices(unsigned, EnumInputCallback, void*, unsigned);
};
typedef long (__stdcall *CreateInput)(void*, unsigned, IDirectInputA**, void*);

struct CDirectInputDevice : DirectXError {
    IDirectInputDeviceA* m_DirectInputDevice;
    IDirectInputDevice2A* m_DirectInputDevice2;

    CDirectInputDevice();
    virtual ~CDirectInputDevice();
    void ReleaseDirectInputDevicePair();
    long BindDirectInputDeviceInterface(IDirectInputDeviceA*);
    long AcquireDirectInputDevice();
    long GetDirectInputDeviceData(InputDeviceData*, unsigned*, unsigned);
    long GetDirectInputDeviceState(unsigned, void*);
    long SetDirectInputCooperativeLevel(void*, unsigned);
    long SetDirectInputDataFormat(const InputDataFormat*);
    long SetDirectInputDeviceProperty(unsigned, const InputProperty*);
    long UnacquireDirectInputDevice();
    long PollDirectInputDevice2();
};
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
typedef char CheckDirectInputDevice[sizeof(CDirectInputDevice) == 12 ? 1 : -1];

#define INPUT_ASSERT(expr, line) \
    if (!(expr)) g_pEngineHost->ErrorFormatted( \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", #expr, \
        "F:\\prejects\\shine2\\ShineDll\\system\\win32\\directx\\DirectInput.cpp", line)

CDirectInputBase::CDirectInputBase() {
    m_DirectInput = 0;
    module = 0;
}

CDirectInputBase::~CDirectInputBase() {
    ReleaseDirectInputBaseInterfaces();
}

long CDirectInputBase::SetDirectInputInterfacePointer(IDirectInputA* input) {
    ReleaseDirectInputBaseInterfaces();
    if (input)
        m_DirectInput = input;
    return 0;
}

void CDirectInputBase::ReleaseDirectInputBaseInterfaces() {
    if (m_DirectInput)
        m_DirectInput->Release();
    m_DirectInput = 0;
    if (module)
        FreeLibrary(module);
}

long CDirectInputBase::InitializeDirectInputInterface(void* instance) {
    if (m_DirectInput)
        m_DirectInput->Release();
    module = LoadLibraryA("dinput.dll");
    if (!module)
        return SetDirectXErrorCodeAndDescription(0x80004005);
    CreateInput create = (CreateInput)GetProcAddress(module, "DirectInputCreateA");
    if (!create)
        return SetDirectXErrorCodeAndDescription(0x80004005);
    return SetDirectXErrorCodeAndDescription(create(instance, 0x700, &m_DirectInput, 0));
}

long CDirectInputBase::CreateDirectInputDevice(const InputGuid& guid, CDirectInputDevice* device) {
    IDirectInputDeviceA* input;
    long result = m_DirectInput->CreateDevice(guid, &input, 0);
    if (result)
        return result;
    return device->BindDirectInputDeviceInterface(input);
}

long CDirectInputBase::EnumDirectInputDevices(unsigned type, EnumInputCallback lpCallback,
                                              void* ref, unsigned flags) {
    INPUT_ASSERT(m_DirectInput, 100);
    INPUT_ASSERT(lpCallback, 101);
    return SetDirectXErrorCodeAndDescription(m_DirectInput->EnumDevices(type, lpCallback, ref, flags));
}

CDirectInputDevice::CDirectInputDevice() {
    m_DirectInputDevice = 0;
    m_DirectInputDevice2 = 0;
}

CDirectInputDevice::~CDirectInputDevice() {
    ReleaseDirectInputDevicePair();
}

void CDirectInputDevice::ReleaseDirectInputDevicePair() {
    if (m_DirectInputDevice)
        m_DirectInputDevice->Release();
    if (m_DirectInputDevice2)
        m_DirectInputDevice2->Release();
    m_DirectInputDevice = 0;
    m_DirectInputDevice2 = 0;
}

long CDirectInputDevice::BindDirectInputDeviceInterface(IDirectInputDeviceA* device) {
    ReleaseDirectInputDevicePair();
    m_DirectInputDevice = device;
    return SetDirectXErrorCodeAndDescription(device->QueryInterface(
        IID_IDirectInputDevice2A, (void**)&m_DirectInputDevice2));
}

long CDirectInputDevice::AcquireDirectInputDevice() {
    INPUT_ASSERT(m_DirectInputDevice, 159);
    return SetDirectXErrorCodeAndDescription(m_DirectInputDevice->Acquire());
}

long CDirectInputDevice::GetDirectInputDeviceData(InputDeviceData* rgdod, unsigned* count, unsigned flags) {
    INPUT_ASSERT(m_DirectInputDevice, 206);
    INPUT_ASSERT(rgdod, 207);
    return SetDirectXErrorCodeAndDescription(
        m_DirectInputDevice->GetDeviceData(sizeof(InputDeviceData), rgdod, count, flags));
}

long CDirectInputDevice::GetDirectInputDeviceState(unsigned size, void* lpvData) {
    INPUT_ASSERT(m_DirectInputDevice, 221);
    INPUT_ASSERT(lpvData, 222);
    return SetDirectXErrorCodeAndDescription(m_DirectInputDevice->GetDeviceState(size, lpvData));
}

long CDirectInputDevice::SetDirectInputCooperativeLevel(void* window, unsigned flags) {
    INPUT_ASSERT(m_DirectInputDevice, 256);
    return m_DirectInputDevice->SetCooperativeLevel(window, flags);
}

long CDirectInputDevice::SetDirectInputDataFormat(const InputDataFormat* format) {
    INPUT_ASSERT(m_DirectInputDevice, 262);
    return SetDirectXErrorCodeAndDescription(m_DirectInputDevice->SetDataFormat(format));
}

// COM slot 0x18 is SetProperty. The driver uses the DIPROP integer IDs.
long CDirectInputDevice::SetDirectInputDeviceProperty(unsigned prop, const InputProperty* pdiph) {
    INPUT_ASSERT(m_DirectInputDevice, 274);
    INPUT_ASSERT(pdiph, 275);
    return SetDirectXErrorCodeAndDescription(m_DirectInputDevice->SetProperty(prop, pdiph));
}

long CDirectInputDevice::UnacquireDirectInputDevice() {
    INPUT_ASSERT(m_DirectInputDevice, 310);
    return SetDirectXErrorCodeAndDescription(m_DirectInputDevice->Unacquire());
}

long CDirectInputDevice::PollDirectInputDevice2() {
    INPUT_ASSERT(m_DirectInputDevice2, 316);
    return SetDirectXErrorCodeAndDescription(m_DirectInputDevice2->Poll());
}
#undef INPUT_ASSERT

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

CDirectInputManager::CDirectInputManager() {
    mouseAcquired = 0;
}

CDirectInputManager::~CDirectInputManager() {}

int CDirectInputManager::Initialize() {
    InputProperty buffer;
    buffer.size = sizeof(buffer);
    buffer.headerSize = 16;
    buffer.object = 0;
    buffer.how = 0;
    buffer.value = 16;

    mouse = new CDirectInputDevice;
    if (!mouse)
        return 0;
    g_pEngineHost->PrintFormatted(4, "...Using DirectInput driver...\n");
    if (InitializeDirectInputInterface(g_hInstance) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to initialize DirectInput driver...\n");
        return 0;
    }
    g_pEngineHost->PrintFormatted(4, "...Create DirectInput device...\n");
    if (CreateDirectInputDevice(GUID_SysMouse, mouse) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to create DirectInput mouse device...\n");
        return 0;
    }
    g_pEngineHost->PrintFormatted(4, "...Set data format for DirectInput device...\n");
    if (mouse->SetDirectInputDataFormat(&c_dfDIMouse) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to set data format for DirectInput mouse device...\n");
        return 0;
    }
    g_pEngineHost->PrintFormatted(4, "...Set cooperative level for DirectInput device...\n");
    if (mouse->SetDirectInputCooperativeLevel(ghWnd, 5) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to set cooperative mode for DirectInput mouse device...\n");
        return 0;
    }
    g_pEngineHost->PrintFormatted(4, "...Set property for DirectInput device...\n");
    if (mouse->SetDirectInputDeviceProperty(1, &buffer) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to set property for DirectInput mouse device...\n");
        return 0;
    }
    return CSystemServiceBase::Initialize();
}

void CDirectInputManager::Slot18() {
    mouse->AcquireDirectInputDevice();
    mouseAcquired = 1;
}

void CDirectInputManager::Slot20() {
    mouse->UnacquireDirectInputDevice();
    mouseAcquired = 0;
}

void CDirectInputManager::Shutdown() {
    if (mouse) {
        if (!mouseAcquired)
            mouse->UnacquireDirectInputDevice();
        mouse->ReleaseDirectInputDevicePair();
    }
    if (m_DirectInput)
        ReleaseDirectInputBaseInterfaces();
}

const long inputLost = 0x8007001e;

// Motion accumulates throughout the batch, but only the last button is queued.
void CDirectInputManager::Slot10() {
    int button = 0, transition = 0, x = 0, y = 0;
    InputDeviceData event;
    for (;;) {
        unsigned count = 1;
        long result = mouse->GetDirectInputDeviceData(&event, &count, 0);
        if (result == inputLost) {
            mouse->AcquireDirectInputDevice();
            mouseAcquired = 1;
            break;
        }
        if (result < 0 || !count)
            break;
        switch (event.offset) {
        case 0: x += event.data; break;
        case 4: y += event.data; break;
        case 12: transition = (event.data & 0x80) ? 1 : 2; button = 1; break;
        case 13: transition = (event.data & 0x80) ? 1 : 2; button = 3; break;
        case 14: transition = (event.data & 0x80) ? 1 : 2; button = 2; break;
        }
    }
    if (button) {
        if (transition == 1)
            InputQueueEventType4(button - 1, x, y, 0, 0, 0);
        else
            InputQueueEventType5(button - 1, x, y);
    } else if (x || y)
        InputQueueEventType3(x, y);
}

void CDirectInputManager::Slot0c() {
    if (g_nApp_active) {
        if (!mouseAcquired)
            CDirectInputManager::Slot18();
        Slot10();
    } else if (mouseAcquired)
        CDirectInputManager::Slot20();
}

typedef void (__cdecl *GetHandheldMode)(int*);
typedef void (__cdecl *SetHandheldMode)(int);
typedef void (__cdecl *SetCalibrationMode)(void*, int);
typedef void (__cdecl *SetResolutionRange)(int, int);
typedef void (__cdecl *UnlockResolution)();
InputGuid g_lightGunGuid;
GetHandheldMode g_pfnGS_GetHandheldMode;
SetHandheldMode g_pfnGS_SetHandheldMode;
SetCalibrationMode g_pfnGS_SetCalibrationMode;
SetResolutionRange g_pfnGS_SetResolutionRange;
UnlockResolution g_pfnGS_UnlockResolution;

CDirectInputLightGunDevice::CDirectInputLightGunDevice() {
    acquired = 0;
    gunModule = 0;
}

CDirectInputLightGunDevice::~CDirectInputLightGunDevice() {
    if (gunModule) {
        if (g_pfnGS_SetHandheldMode)
            g_pfnGS_SetHandheldMode(handheldMode);
        FreeLibrary(gunModule);
    }
}

void __stdcall InvokeDirectInputCallback(void* device, int event) {
    g_pfnGS_SetCalibrationMode(device, event);
}

int __stdcall EnumActLabsLightGunDeviceCallback(const InputDeviceInstance* device, void*) {
    if (!_stricmp(device->productName, "ACT LABS GS")) {
        g_lightGunGuid = device->instance;
        return 0;
    }
    return 1;
}

int CDirectInputLightGunDevice::Initialize() {
    InputProperty buffer;
    buffer.size = sizeof(buffer);
    buffer.headerSize = 16;
    buffer.object = 0;
    buffer.how = 0;
    buffer.value = 16;

    gun = new CDirectInputDevice;
    if (!gun)
        return 0;
    mouse = new CDirectInputDevice;
    if (!mouse)
        return 0;
    g_pEngineHost->PrintFormatted(4, "...Using DirectInput driver...\n");
    if (InitializeDirectInputInterface(g_hInstance) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to initialize DirectInput driver...\n");
        return 0;
    }
    g_pEngineHost->PrintFormatted(4, "...Searching ACT-LABS GS...");
    EnumDirectInputDevices(4, EnumActLabsLightGunDeviceCallback, 0, 1);
    if (!g_lightGunGuid.data1) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        return 0;
    }
    if (CreateDirectInputDevice(GUID_SysMouse, mouse) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to create DirectInput mouse device...\n");
        return 0;
    }
    if (mouse->SetDirectInputDataFormat(&c_dfDIMouse) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to set data format for DirectInput mouse device...\n");
        return 0;
    }
    if (mouse->SetDirectInputCooperativeLevel(ghWnd, 5) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to set cooperative mode for DirectInput mouse device...\n");
        return 0;
    }
    if (mouse->SetDirectInputDeviceProperty(1, &buffer) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to set property for DirectInput mouse device...\n");
        return 0;
    }
    if (!gunModule) {
        gunModule = LoadLibraryA("ActGSDev.DLL");
        if (!gunModule)
            return 0;
        g_pfnGS_GetHandheldMode = (GetHandheldMode)GetProcAddress(gunModule, "GS_GetHandheldMode");
        if (g_pfnGS_GetHandheldMode)
            g_pfnGS_GetHandheldMode(&handheldMode);
        g_pfnGS_SetHandheldMode = (SetHandheldMode)GetProcAddress(gunModule, "GS_SetHandheldMode");
        if (g_pfnGS_SetHandheldMode)
            g_pfnGS_SetHandheldMode(1);
        g_pfnGS_SetCalibrationMode = (SetCalibrationMode)GetProcAddress(gunModule, "GS_SetCalibrationMode");
        g_pfnGS_SetResolutionRange = (SetResolutionRange)GetProcAddress(gunModule, "GS_SetResolutionRange");
        g_pfnGS_UnlockResolution = (UnlockResolution)GetProcAddress(gunModule, "GS_UnlockResolution");
    }
    if (CreateDirectInputDevice(g_lightGunGuid, gun) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to create DirectInput GS device...\n");
        return 0;
    }
    if (gun->m_DirectInputDevice->QueryInterface(IID_IDirectInputDevice2A,
                                                 (void**)&gun->m_DirectInputDevice2) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to create DirectInput2 GS device...\n");
        return 0;
    }
    if (gun->SetDirectInputDataFormat(&c_dfDIJoystick) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to set data format for DirectInput GS device...\n");
        return 0;
    }
    if (gun->SetDirectInputCooperativeLevel(ghWnd, 5) < 0) {
        g_pEngineHost->PrintFormatted(4, " ( Fail )\n");
        g_pEngineHost->PrintFormatted(4, "...Failed to set cooperative mode for DirectInput GS device...\n");
        return 0;
    }
    g_pEngineHost->PrintFormatted(4, " ( Ok )\n");
    InputProperty calibration;
    calibration.size = sizeof(calibration);
    calibration.headerSize = 16;
    calibration.object = 0;
    calibration.how = 0;
    calibration.value = 1;
    if (gun->SetDirectInputDeviceProperty(10, &calibration) < 0) {
        g_pEngineHost->PrintFormatted(4, "...Failed to set property for DirectInput GS device...\n");
        return 0;
    }
    CDirectInputLightGunDevice::Slot18();
    down[0] = 0;
    down[1] = 0;
    down[2] = 0;
    down[3] = 0;
    g_pfnGS_SetResolutionRange((int)g_cvar_vid_Width.numericValue, (int)g_cvar_vid_Height.numericValue);
    g_commandBuffer.CommandBufferAppendText("r_hand 0\n");
    g_commandBuffer.CommandBufferAppendText("cl_CrosshaireType 0\n");
    g_commandBuffer.CommandBufferAppendText("cl_Identitytarget 0\n");
    return CSystemServiceBase::Initialize();
}

void CDirectInputLightGunDevice::Shutdown() {
    g_pfnGS_UnlockResolution();
    if (gun) {
        if (!acquired)
            gun->UnacquireDirectInputDevice();
        gun->ReleaseDirectInputDevicePair();
    }
    CDirectInputManager::Shutdown();
}

void CDirectInputLightGunDevice::Slot18() {
    gun->AcquireDirectInputDevice();
    mouse->AcquireDirectInputDevice();
    acquired = 1;
}

void CDirectInputLightGunDevice::Slot20() {
    gun->UnacquireDirectInputDevice();
    mouse->UnacquireDirectInputDevice();
    acquired = 0;
}

void CDirectInputLightGunDevice::Slot0c() {
    if (g_nApp_active) {
        if (!acquired)
            CDirectInputLightGunDevice::Slot18();
        Slot10();
    } else if (acquired)
        CDirectInputLightGunDevice::Slot20();
}

void CDirectInputLightGunDevice::Slot10() {
    CDirectInputManager::Slot10();
    active[0] = 0;
    active[1] = 0;
    if (!gun || gun->PollDirectInputDevice2() < 0)
        return;
    InputJoystickState state;
    long result = gun->GetDirectInputDeviceState(sizeof(state), &state);
    if (result == inputLost) {
        gun->AcquireDirectInputDevice();
        return;
    }
    if (result < 0)
        return;
    // Both guns share a joystick report, with the second gun using Z and Rz.
    if (state.pov[0] & 1) {
        active[0] = 1;
        if (state.buttons[0] & 0x80) {
            if (!down[0]) {
                down[0] = 1;
                InputQueueEventType8(1, state.x, state.y, 0, 0, 0);
            }
        } else if (down[0]) {
            down[0] = 0;
            InputQueueEventType9(1, state.x, state.y);
        }
        if (state.buttons[1] & 0x80) {
            if (!down[1]) {
                down[1] = 1;
                InputQueueEventType8(2, state.x, state.y, 0, 0, 0);
            }
        } else if (down[1]) {
            down[1] = 0;
            InputQueueEventType9(2, state.x, state.y);
        }
    }
    if (state.pov[0] & 2) {
        active[1] = 1;
        if (state.buttons[8] & 0x80) {
            if (!down[2]) {
                down[2] = 1;
                InputQueueEventType8(1, state.z, state.rz, 0, 0, 0);
            }
        } else if (down[2]) {
            down[2] = 0;
            InputQueueEventType9(1, state.z, state.rz);
        }
        if (state.buttons[9] & 0x80) {
            if (!down[3]) {
                down[3] = 1;
                InputQueueEventType8(2, state.z, state.rz, 0, 0, 0);
            }
        } else if (down[3]) {
            down[3] = 0;
            InputQueueEventType9(2, state.z, state.rz);
        }
    }
}

extern "C" {
extern NetworkCvar g_cvar_vr_InitTracker, g_cvar_vr_WeaponTracker;
extern NetworkCvar g_cvar_vr_tracker_dll_name, g_cvar_vr_tracker_server_name;
extern NetworkCvar g_cvar_vr_tracker_head_port_name, g_cvar_vr_tracker_weapon_port_name;
extern float g_afTracker_viewangles[3], g_inputViewAngles[3];
}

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
CWin32TrackerDriver *g_weaponTracker, *g_headTracker;

CWin32TrackerDriver::CWin32TrackerDriver(int tracker) {
    enabled = 0;
    index = tracker;
    module = 0;
    handle = 0;
    network = 0;
    init = 0;
    release = 0;
    setMode = 0;
    setTimeout = 0;
    reset = 0;
    setZero = 0;
    read = 0;
    connect = 0;
    disconnect = 0;
    g_cvar_vr_InitTracker.ConsoleVariableRegister();
    g_cvar_vr_WeaponTracker.ConsoleVariableRegister();
    g_cvar_vr_tracker_dll_name.ConsoleVariableRegister();
    g_cvar_vr_tracker_server_name.ConsoleVariableRegister();
    g_cvar_vr_tracker_head_port_name.ConsoleVariableRegister();
    g_cvar_vr_tracker_weapon_port_name.ConsoleVariableRegister();
    if (tracker)
        g_weaponTracker = this;
    else
        g_headTracker = this;
}

CWin32TrackerDriver::~CWin32TrackerDriver() {
    enabled = 0;
    ReleaseTracker();
    // Unlike Shutdown, the destructor also attempts to free a null module.
    if (!FreeLibrary(module))
        g_pEngineHost->PrintFormatted(5, "CWin32TrackerDriver::~CWin32TrackerDriver(), FreeLibrary() - Error");
    module = 0;
    g_cvar_vr_InitTracker.ConsoleVariableUnlinkFromLists();
    g_cvar_vr_WeaponTracker.ConsoleVariableUnlinkFromLists();
    g_cvar_vr_tracker_dll_name.ConsoleVariableUnlinkFromLists();
    g_cvar_vr_tracker_server_name.ConsoleVariableUnlinkFromLists();
    g_cvar_vr_tracker_head_port_name.ConsoleVariableUnlinkFromLists();
    g_cvar_vr_tracker_weapon_port_name.ConsoleVariableUnlinkFromLists();
}

void CWin32TrackerDriver::LoadTrackerDriverDll() {
    if (!g_cvar_vr_tracker_dll_name.stringValue)
        return;
    module = LoadLibraryA(g_cvar_vr_tracker_dll_name.stringValue);
    if (!module) {
        g_pEngineHost->PrintFormatted(5, "CWin32TrackerDriver::mfLoadDLL() - Error");
        return;
    }
    init = (TrackerInitFn)GetProcAddress(module, "TrackerInit");
    release = (TrackerReleaseFn)GetProcAddress(module, "TrackerRelease");
    setMode = (TrackerModeFn)GetProcAddress(module, "TrackerSetMode");
    setTimeout = GetProcAddress(module, "TrackerSetTimeout");
    reset = GetProcAddress(module, "TrackerReset");
    setZero = GetProcAddress(module, "TrackerSetZero");
    read = (TrackerReadFn)GetProcAddress(module, "TrackerRead");
    connect = GetProcAddress(module, "TrackerNetConnect");
    disconnect = GetProcAddress(module, "TrackerNetDisconnect");
    network = connect && disconnect;
    if (!init || !release || !setMode || !reset || !setZero || !setTimeout || !read) {
        g_pEngineHost->PrintFormatted(5, "CWin32TrackerDriver::mfLoadDLL() - GetProcAddress(), Error");
        if (!FreeLibrary(module))
            g_pEngineHost->PrintFormatted(5, "CWin32TrackerDriver::mfLoadDLL() - FreeLibrary, Error");
        module = 0;
    }
}

int CWin32TrackerDriver::Initialize() {
    enabled = 0;
    if (!g_cvar_vr_InitTracker.numericValue)
        return 1;
    g_pEngineHost->PrintFormatted(4, "Init Tracker driver...\n");
    if (!module) {
        LoadTrackerDriverDll();
        if (!module)
            return 0;
    }
    char* port = index ? g_cvar_vr_tracker_weapon_port_name.stringValue
                       : g_cvar_vr_tracker_head_port_name.stringValue;
    if (init(&handle, port))
        return 0;
    if (!handle)
        return 0;
    if (setMode(handle, 1, 1) && setMode(handle, 1, 1))
        return 0;
    enabled = 1;
    return CWin32TrackerBase::Initialize();
}

void CWin32TrackerDriver::Shutdown() {
    ReleaseTracker();
    if (module && !FreeLibrary(module))
        g_pEngineHost->PrintFormatted(5, "CWin32TrackerDriver::~CWin32TrackerDriver(), FreeLibrary() - Error");
    module = 0;
    enabled = 0;
    CWin32TrackerBase::Shutdown();
}

void CWin32TrackerDriver::Slot10() {
    if (!enabled || !module || !handle)
        return;
    if (read(handle, orientation) && read(handle, orientation))
        return;
    if (index) {
        g_inputViewAngles[0] = (float)-orientation[1];
        g_inputViewAngles[1] = (float)orientation[0];
        g_inputViewAngles[2] = (float)-orientation[2];
    } else {
        g_afTracker_viewangles[0] = (float)-orientation[1];
        g_afTracker_viewangles[1] = (float)orientation[0];
        g_afTracker_viewangles[2] = (float)-orientation[2];
    }
}

struct JoyInfoEx {
    unsigned size, flags, x, y, z, r, u, v, buttons, buttonNumber, pov, reserved[2];
};
struct JoyCapsA {
    unsigned short manufacturer, product;
    char name[32];
    unsigned xMin, xMax, yMin, yMax, zMin, zMax, buttons, periodMin, periodMax;
    unsigned rMin, rMax, uMin, uMax, vMin, vMax, caps, maxAxes, axes, maxButtons;
    char registryKey[32], oemVxd[260];
};
typedef char CheckJoyInfoEx[sizeof(JoyInfoEx) == 52 ? 1 : -1];
typedef char CheckJoyCapsA[sizeof(JoyCapsA) == 404 ? 1 : -1];

extern "C" {
__declspec(dllimport) unsigned __stdcall joyGetNumDevs();
__declspec(dllimport) unsigned __stdcall joyGetPosEx(unsigned, JoyInfoEx*);
__declspec(dllimport) unsigned __stdcall joyGetDevCapsA(unsigned, JoyCapsA*, unsigned);
int __cdecl abs(int);
double __cdecl fabs(double);
double __cdecl pow(double, double);
extern NetworkCvar g_cvar_in_InitJoystick, g_cvar_joy_Name, g_cvar_joy_Pitch, g_cvar_joy_Advanced;
extern NetworkCvar g_cvar_joy_advaxisx, g_cvar_joy_advaxisy, g_cvar_joy_advaxisz;
extern NetworkCvar g_cvar_joy_advaxisr, g_cvar_joy_advaxisu, g_cvar_joy_advaxisv;
extern NetworkCvar g_cvar_joy_ForwardThreshold, g_cvar_joy_SideThreshold;
extern NetworkCvar g_cvar_joy_PitchThreshold, g_cvar_joy_YawThreshold;
extern NetworkCvar g_cvar_joy_ForwardSensitivity, g_cvar_joy_SideSensitivity;
extern NetworkCvar g_cvar_joy_PitchSensitivity, g_cvar_joy_YawSensitivity;
extern NetworkCvar g_cvar_joy_wwhack1, g_cvar_joy_wwhack2;
extern NetworkCvar g_cvar_cl_movespeedkey, g_cvar_cl_anglespeedkey;
extern NetworkCvar g_cvar_cl_yawspeed, g_cvar_cl_pitchspeed, g_cvar_cl_forwardspeed, g_cvar_cl_sidespeed;
extern float g_inputFrameTime, g_inputBasePitch;
extern InputButton g_joystickLook;
}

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

unsigned g_joystickAxisFlags[6] = {1, 2, 4, 8, 16, 32};
unsigned* g_joystickAxes[6];
int g_joystickRelative[6], g_joystickMapping[6];
JoyInfoEx g_joystickPosition;
CWin32JoystickDevice* g_joystick;
void InitializeJoystickAxisMapping();

CWin32JoystickDevice::CWin32JoystickDevice() {
    initialized = 0;
    g_cvar_in_InitJoystick.ConsoleVariableRegister();
    g_cvar_joy_Name.ConsoleVariableRegister();
    g_cvar_joy_Pitch.ConsoleVariableRegister();
    g_cvar_joy_Advanced.ConsoleVariableRegister();
    g_cvar_joy_advaxisx.ConsoleVariableRegister();
    g_cvar_joy_advaxisy.ConsoleVariableRegister();
    g_cvar_joy_advaxisz.ConsoleVariableRegister();
    g_cvar_joy_advaxisr.ConsoleVariableRegister();
    g_cvar_joy_advaxisu.ConsoleVariableRegister();
    g_cvar_joy_advaxisv.ConsoleVariableRegister();
    g_cvar_joy_ForwardThreshold.ConsoleVariableRegister();
    g_cvar_joy_SideThreshold.ConsoleVariableRegister();
    g_cvar_joy_PitchThreshold.ConsoleVariableRegister();
    g_cvar_joy_ForwardSensitivity.ConsoleVariableRegister();
    g_cvar_joy_SideSensitivity.ConsoleVariableRegister();
    g_cvar_joy_PitchSensitivity.ConsoleVariableRegister();
    g_cvar_joy_YawSensitivity.ConsoleVariableRegister();
    g_cvar_joy_wwhack1.ConsoleVariableRegister();
    g_cvar_joy_wwhack2.ConsoleVariableRegister();
    g_commandBuffer.CommandRegister("joy_advancedupdate", InitializeJoystickAxisMapping);
    g_joystick = this;
}

CWin32JoystickDevice::~CWin32JoystickDevice() {
    initialized = 0;
    g_cvar_joy_Name.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_Pitch.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_Advanced.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_advaxisx.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_advaxisy.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_advaxisz.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_advaxisr.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_advaxisu.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_advaxisv.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_ForwardThreshold.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_SideThreshold.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_PitchThreshold.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_ForwardSensitivity.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_SideSensitivity.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_PitchSensitivity.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_YawSensitivity.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_wwhack1.ConsoleVariableUnlinkFromLists();
    g_cvar_joy_wwhack2.ConsoleVariableUnlinkFromLists();
}

int CWin32JoystickDevice::Initialize() {
    if (!g_cvar_in_InitJoystick.numericValue)
        return 1;
    if (CommandLineFindArgument("-nojoy"))
        return 1;
    g_pEngineHost->PrintFormatted(4, "Init joystick driver...\n");
    int count = joyGetNumDevs();
    if (!count) {
        g_pEngineHost->PrintFormatted(4, "\nJoystick not found -- driver not present\n\n");
        return 0;
    }
    unsigned result;
    for (deviceId = 0; deviceId < count; ++deviceId) {
        memset(&g_joystickPosition, 0, sizeof(g_joystickPosition));
        g_joystickPosition.size = sizeof(g_joystickPosition);
        g_joystickPosition.flags = 0x400;
        result = joyGetPosEx(deviceId, &g_joystickPosition);
        if (!result)
            break;
    }
    if (result) {
        g_pEngineHost->PrintFormatted(4, "\nJoystick not found -- no valid joysticks (%x)\n\n", result);
        return 0;
    }
    JoyCapsA caps;
    memset(&caps, 0, sizeof(caps));
    result = joyGetDevCapsA(deviceId, &caps, sizeof(caps));
    if (result) {
        g_pEngineHost->PrintFormatted(4, "\nJoystick not found -- invalid joystick capabilities (%x)\n\n", result);
        return 0;
    }
    numButtons = caps.buttons;
    hasPov = (caps.caps & 16) != 0;
    lastPov = 0;
    lastButtons = 0;
    axesMapped = 0;
    g_pEngineHost->PrintFormatted(4, "  Joystick detected\n");
    initialized = 1;
    return CWin32JoystickBase::Initialize();
}

void CWin32JoystickDevice::Shutdown() {
    CWin32JoystickBase::Shutdown();
}

unsigned* GetJoystickAxisStoragePointer(int axis) {
    switch (axis) {
    case 0: return &g_joystickPosition.x;
    case 1: return &g_joystickPosition.y;
    case 2: return &g_joystickPosition.z;
    case 3: return &g_joystickPosition.r;
    case 4: return &g_joystickPosition.u;
    case 5: return &g_joystickPosition.v;
    }
    // The out-of-range path leaves the argument in EAX.
    return (unsigned*)axis;
}

enum JoystickMapping { Unmapped, Forward, Look, Side, Turn };

static inline void MapJoystickAxis(int axis, int value) {
    g_joystickMapping[axis] = value & 15;
    g_joystickRelative[axis] = value & 16;
}

void InitializeJoystickAxisMapping() {
    int i;
    for (i = 0; i < 6; ++i) {
        g_joystickMapping[i] = Unmapped;
        g_joystickRelative[i] = 0;
        g_joystickAxes[i] = GetJoystickAxisStoragePointer(i);
    }
    if (!g_cvar_joy_Advanced.integerValue) {
        g_joystickMapping[0] = Turn;
        g_joystickMapping[1] = Forward;
    } else {
        if (_stricmp(g_cvar_joy_Name.stringValue, "joystick"))
            g_pEngineHost->PrintFormatted(5, "\n%s configured\n\n", g_cvar_joy_Name.stringValue);
        MapJoystickAxis(0, g_cvar_joy_advaxisx.integerValue);
        MapJoystickAxis(1, g_cvar_joy_advaxisy.integerValue);
        MapJoystickAxis(2, g_cvar_joy_advaxisz.integerValue);
        MapJoystickAxis(3, g_cvar_joy_advaxisr.integerValue);
        MapJoystickAxis(4, g_cvar_joy_advaxisu.integerValue);
        MapJoystickAxis(5, g_cvar_joy_advaxisv.integerValue);
    }
    g_joystick->flags = 0x4c0;
    for (i = 0; i < 6; ++i)
        if (g_joystickMapping[i])
            g_joystick->flags |= g_joystickAxisFlags[i];
}

void CWin32JoystickDevice::Slot10() {
    if (!initialized)
        return;
    unsigned buttons = g_joystickPosition.buttons;
    int i;
    for (i = 0; i < numButtons && i < 16; ++i) {
        if ((buttons & (1 << i)) && !(lastButtons & (1 << i)))
            InputQueueEventType4(0x410 + i, 0, 0, 0, 0, 0);
        if (!(buttons & (1 << i)) && (lastButtons & (1 << i)))
            InputQueueEventType5(0x410 + i, 0, 0);
    }
    lastButtons = buttons;
    if (hasPov) {
        buttons = 0;
        if (g_joystickPosition.pov != 0xffff) {
            if (g_joystickPosition.pov == 0) buttons = 1;
            else if (g_joystickPosition.pov == 9000) buttons = 2;
            else if (g_joystickPosition.pov == 18000) buttons = 4;
            else if (g_joystickPosition.pov == 27000) buttons = 8;
        }
        for (i = 0; i < 4; ++i) {
            if ((buttons & (1 << i)) && !(lastPov & (1 << i)))
                InputQueueEventType4(0x40b + i, 0, 0, 0, 0, 0);
            if (!(buttons & (1 << i)) && (lastPov & (1 << i)))
                InputQueueEventType5(0x40b + i, 0, 0);
        }
        lastPov = buttons;
    }
}

int CWin32JoystickDevice::PollWin32JoystickPosition() {
    memset(&g_joystickPosition, 0, sizeof(g_joystickPosition));
    g_joystickPosition.size = sizeof(g_joystickPosition);
    g_joystickPosition.flags = flags;
    if (!joyGetPosEx(deviceId, &g_joystickPosition)) {
        if (g_cvar_joy_wwhack1.integerValue)
            g_joystickPosition.u += 100;
        return 1;
    }
    return 0;
}

void CWin32JoystickDevice::Slot0c(CUserCmd* cmd) {
    if (!axesMapped) {
        InitializeJoystickAxisMapping();
        axesMapped = 1;
    }
    if (!initialized || !g_cvar_in_InitJoystick.integerValue || !PollWin32JoystickPosition())
        return;
    float speed, angularSpeed;
    if (g_inputButtons.speed.flags & 1) {
        speed = g_cvar_cl_movespeedkey.numericValue;
        angularSpeed = g_cvar_cl_anglespeedkey.numericValue;
    } else {
        speed = 1;
        angularSpeed = 1;
    }
    float angleScale = g_inputFrameTime * angularSpeed;
    float side = cmd->right;
    float forward = cmd->forward;
    int i;
    for (i = 0; i < 6; ++i) {
        float value = *g_joystickAxes[i] - 32768.0;
        if (g_cvar_joy_wwhack2.integerValue && g_joystickMapping[i] == Turn) {
            float adjusted = 300.0 * pow(abs((int)value) * 0.00125, 1.3);
            if (adjusted > 14000.0)
                adjusted = 14000;
            value = value > 0.0 ? adjusted : -adjusted;
        }
        value /= 32768.0;
        switch (g_joystickMapping[i]) {
        case Forward:
            if (!g_cvar_joy_Advanced.integerValue && (g_joystickLook.flags & 1)) {
                if (fabs(value) > g_cvar_joy_PitchThreshold.numericValue) {
                    if (g_cvar_joy_Pitch.numericValue < 0.0)
                        g_inputViewAngles[0] -= (float)(value * g_cvar_joy_PitchSensitivity.numericValue) *
                            g_cvar_cl_pitchspeed.numericValue * angleScale;
                    else
                        g_inputViewAngles[0] += (float)(value * g_cvar_joy_PitchSensitivity.numericValue) *
                            g_cvar_cl_pitchspeed.numericValue * angleScale;
                }
            } else if (fabs(value) > g_cvar_joy_ForwardThreshold.numericValue)
                forward += (float)(value * g_cvar_joy_ForwardSensitivity.numericValue) *
                    g_cvar_cl_forwardspeed.numericValue * speed;
            break;
        case Side:
            if (fabs(value) > g_cvar_joy_SideThreshold.numericValue)
                side += (float)(value * g_cvar_joy_SideSensitivity.numericValue) *
                    g_cvar_cl_sidespeed.numericValue * speed;
            break;
        case Turn:
            if (!(g_inputButtons.strafe.flags & 1) && !(g_joystickLook.flags & 1)) {
                if (fabs(value) > g_cvar_joy_YawThreshold.numericValue) {
                    // Keep the scaled axis grouped in both arms: VC6 shares
                    // the x87 multiply across the absolute/relative branch.
                    double sensitivity = g_cvar_joy_YawSensitivity.numericValue;
                    if (!g_joystickRelative[i])
                        g_inputViewAngles[1] += g_cvar_cl_yawspeed.numericValue *
                            ((float)(value * sensitivity)) * angleScale;
                    else
                        g_inputViewAngles[1] += speed * ((float)(value * sensitivity)) * 180.0;
                }
            } else if (fabs(value) > g_cvar_joy_SideThreshold.numericValue)
                side -= (float)(value * g_cvar_joy_SideSensitivity.numericValue) *
                    g_cvar_cl_sidespeed.numericValue * speed;
            break;
        case Look:
            if ((g_joystickLook.flags & 1) && fabs(value) > g_cvar_joy_PitchThreshold.numericValue) {
                double sensitivity = g_cvar_joy_PitchSensitivity.numericValue;
                if (!g_joystickRelative[i])
                    g_inputViewAngles[0] += g_cvar_cl_pitchspeed.numericValue *
                        ((float)(value * sensitivity)) * angleScale;
                else
                    g_inputViewAngles[0] += speed * ((float)(value * sensitivity)) * 180.0;
            }
            break;
        }
    }
    if (g_inputViewAngles[0] - g_inputBasePitch > 90)
        g_inputViewAngles[0] = g_inputBasePitch + 90;
    else if (g_inputBasePitch - g_inputViewAngles[0] > 90)
        g_inputViewAngles[0] = g_inputBasePitch - 90;
    for (i = 0; i < 3; ++i)
        cmd->angles[i] = (short)(g_inputViewAngles[i] * (65536.0f / 360.0f));
    if (forward > 127) forward = 127;
    else if (forward < -128) forward = -128;
    cmd->forward = (char)forward;
    if (side > 127) side = 127;
    else if (side < -128) side = -128;
    cmd->right = (char)side;
}
