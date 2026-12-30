#ifndef SHINE_ENGINE_SYSTEM_WIN32_H
#define SHINE_ENGINE_SYSTEM_WIN32_H

#include "eng_types.h"
#include "input_events.h"

#ifndef SHINE_WIN_RECT_DEFINED
#define SHINE_WIN_RECT_DEFINED
struct WinRect { int left, top, right, bottom; };
#endif
struct CWin32MouseInputDevice : CSystemServiceBase {
    CWin32MouseInputDevice();
    virtual ~CWin32MouseInputDevice();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot0c();
    virtual void Slot10();
    virtual void Slot14();
    virtual int GetStatus();
    virtual void Slot20() {}
    void CaptureAndConfineWin32Cursor();
    void ReleaseWin32MouseCaptureAndClip();

    int haveOriginal, restoreParams, paramCount;
    int original[3], replacement[3];
    WinRect clip;
    int lastX, lastY, centerX, centerY;
    int deltaX, deltaY, rawX, rawY, pendingX, pendingY;
    int captured;
};
typedef char CheckMouseDevice[sizeof(CWin32MouseInputDevice) == 104 ? 1 : -1];

struct UIPathHost;
extern UIPathHost* g_pRealShineApp;
// The app pointer supplies the shutdown receiver and initialized flag at +0x18.
struct LogAppView {
    void* vtable;
    int field04;
    void *inputDevice, *joystick, *headTracker, *weaponTracker;
    int initialized;
    void ShutdownFilesystemAndMemory();
    void ShutdownServerClients(int reason);
    void ClearGameMemory(int fullClear);
};

struct CInputObject;
struct CSystemServiceBase;
struct CSystemInterface : ShineEngineHost {
    CSystemInterface();
    virtual ~CSystemInterface();
    virtual void LogMessage();
    virtual unsigned GetTimeMs();
    virtual int Slot4c(int, int);
    virtual void HandleHelpCommandLineArg(int argc, char** argv, int* index);
    virtual void SystemMessageCandidate(const char* message);
    void DispatchCommandLineArguments(int argc, char** argv);

    CInputObject* keyboard;
    CSystemServiceBase* mouse;
    void *joystick, *headTracker, *weaponTracker;
    int initialized;
};
typedef char CheckSystemInterface[sizeof(CSystemInterface) == 0x1c ? 1 : -1];

struct CWin32SystemDriver : CSystemInterface {
    CWin32SystemDriver();
    virtual ~CWin32SystemDriver();
    virtual void PumpFrame();
    virtual void StartupConfig();
    virtual void LogMessage();
    virtual unsigned GetTimeMs();
    virtual void HandleHelpCommandLineArg(int argc, char** argv, int* index);
    virtual void SystemMessageCandidate(const char* message);
    virtual void ShowFatalMessage(const char* message);
};

void ShowFatalErrorAndExit(const char* fmt, ...);
void ShowFatalErrorDialogAndExit(const char* fmt, ...);
void CreateDirectoryTreeForPath(char* path);
long __stdcall Win32WindowProc(void* window, unsigned message, unsigned wParam, unsigned lParam);

#endif
