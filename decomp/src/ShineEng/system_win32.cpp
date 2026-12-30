#include "system_win32.h"
#include "input_events.h"
#include "console_variables.h"
#include "sound_dispatch.h"
#include "guard.h"
#include "cycle_timer.h"

struct WinPoint { int x, y; };
struct WinRect { int left, top, right, bottom; };
struct WinMessage {
    void* window;
    unsigned message, wParam, lParam, time;
    WinPoint point;
};

// Only the fullscreen flag and activation callback are used by the window code.
struct WinDisplay {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void Slot10();
    virtual void Slot14();
    virtual void Slot18();
    virtual void Slot1c();
    virtual void Slot20();
    virtual void Slot24();
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Activate(int active);
    int fields04[6], fullscreen;
};

extern "C" {
extern void* ghWnd;
extern WinDisplay* g_pIRender3D;
extern NetworkCvar g_cvar_in_initmouse, g_cvar_m_filter, g_cvar_vid_FullScreen;
extern int g_nIs_dedicated_server, g_nGame_paused, g_nApp_active, g_nApp_minimized;
extern int g_nExitRequested;
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) __declspec(noreturn) void __cdecl exit(int);
__declspec(dllimport) int __cdecl _mkdir(const char*);
__declspec(dllimport) int* __cdecl _errno();
__declspec(dllimport) char* __cdecl strerror(int);
__declspec(dllimport) char* __cdecl _getcwd(char*, int);
__declspec(dllimport) int __stdcall MessageBoxA(void*, const char*, const char*, unsigned);
__declspec(dllimport) unsigned __stdcall RegisterWindowMessageA(const char*);
__declspec(dllimport) int __stdcall SystemParametersInfoA(unsigned, unsigned, void*, unsigned);
__declspec(dllimport) int __stdcall GetSystemMetrics(int);
__declspec(dllimport) int __stdcall GetWindowRect(void*, WinRect*);
__declspec(dllimport) int __stdcall GetCursorPos(WinPoint*);
__declspec(dllimport) int __stdcall SetCursorPos(int, int);
__declspec(dllimport) void* __stdcall SetCapture(void*);
__declspec(dllimport) int __stdcall ClipCursor(const WinRect*);
__declspec(dllimport) int __stdcall ShowCursor(int);
__declspec(dllimport) int __stdcall ReleaseCapture();
__declspec(dllimport) unsigned __stdcall MsgWaitForMultipleObjects(unsigned, void**, int, unsigned, unsigned);
__declspec(dllimport) void* __stdcall CreateEventA(void*, int, int, const char*);
__declspec(dllimport) int __stdcall PeekMessageA(WinMessage*, void*, unsigned, unsigned, unsigned);
__declspec(dllimport) int __stdcall TranslateMessage(const WinMessage*);
__declspec(dllimport) long __stdcall DispatchMessageA(const WinMessage*);
__declspec(dllimport) int __stdcall ShowWindow(void*, int);
__declspec(dllimport) short __stdcall GetAsyncKeyState(int);
__declspec(dllimport) void* __stdcall SetCursor(void*);
__declspec(dllimport) long __stdcall DefWindowProcA(void*, unsigned, unsigned, unsigned);
}

extern int g_eKey_dest;
extern char g_workingDirectory[256];
extern unsigned g_dwMsgMouseWheelRoll;
extern int g_altDown, g_soundActive;
extern void* g_messageEvent;
int __cdecl MciHandlePlaybackNotification(void*, unsigned, unsigned, long);
void AviPlayerDispatchAudioComplete();
void SetInputSystemActiveAndSoundSuppression(int active, unsigned minimized);

void ShowFatalErrorAndExit(const char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    strcat(text, "\n\nSee 'ShineLog.txt' for more info");
    MessageBoxA(0, text, "Shine Error", 0x10);
    exit(1);
}

void CreateSingleDirectoryChecked(const char* path) {
    if (_mkdir(path) == -1 && *_errno() != 17)
        g_pEngineHost->ErrorFormatted("mkdir %s: %s", path, strerror(*_errno()));
}

void CreateDirectoryTreeForPath(char* path) {
    // The DLL skips the drive prefix for the _mkdir calls as well as the scan.
    if (path[1] == ':')
        path += 2;
    for (char* p = path + 1; *p; ++p) {
        char ch = *p;
        if (ch == '/' || ch == '\\') {
            *p = 0;
            CreateSingleDirectoryChecked(path);
            *p = ch;
        }
    }
}

void ShowFatalErrorDialogAndExit(const char* fmt, ...) {
    char text[2048];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    strcat(text, "\n\nSee 'ShineLog.txt' for more info");
    MessageBoxA(0, text, "General Protection Fault", 0x10);
    exit(1);
}

unsigned CWin32SystemDriver::GetTimeMs() {
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    return SHINE_COUNTER_SECONDS(lo, hi) * 1000.0;
}

CWin32SystemDriver::CWin32SystemDriver() {
    if (!_getcwd(g_workingDirectory, sizeof(g_workingDirectory)))
        g_pEngineHost->ErrorFormatted("_getcwd error");
}

int ShineEngineHost::Slot1c(int, int, int) { return 0; }
int CSystemInterface::Slot4c(int, int) { return 0; }
CWin32SystemDriver::~CWin32SystemDriver() {}
void CWin32SystemDriver::StartupConfig() { CSystemInterface::StartupConfig(); }
void CWin32SystemDriver::HandleHelpCommandLineArg(int argc, char** argv, int* index) {
    CSystemInterface::HandleHelpCommandLineArg(argc, argv, index);
}
void CWin32SystemDriver::LogMessage() { CSystemInterface::LogMessage(); }
void CWin32SystemDriver::ShowFatalMessage(const char* message) {
    MessageBoxA(0, message, "Fatal Error", 0x30);
}
void CWin32SystemDriver::SystemMessageCandidate(const char* message) {
    MessageBoxA(0, message, "Warning", 0x30);
}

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

CWin32MouseInputDevice::CWin32MouseInputDevice() {
    initialized = 0;
    g_cvar_in_initmouse.ConsoleVariableRegister();
    g_cvar_m_filter.ConsoleVariableRegister();
    replacement[0] = 0;
    replacement[1] = 0;
    replacement[2] = 1;
    captured = 0;
    deltaX = deltaY = 0;
    rawX = rawY = 0;
    pendingX = pendingY = 0;
}

CWin32MouseInputDevice::~CWin32MouseInputDevice() {}

int CWin32MouseInputDevice::Initialize() {
    if (g_cvar_in_initmouse.numericValue) {
        g_dwMsgMouseWheelRoll = RegisterWindowMessageA("MSWHEEL_ROLLMSG");
        haveOriginal = SystemParametersInfoA(3, 0, original, 0);
        initialized = 1;
        paramCount = 3;
    }
    return CSystemServiceBase::Initialize();
}

void CWin32MouseInputDevice::Shutdown() {
    ReleaseWin32MouseCaptureAndClip();
}

void CWin32MouseInputDevice::CaptureAndConfineWin32Cursor() {
    if (g_nIs_dedicated_server || !initialized)
        return;
    if (!g_cvar_in_initmouse.numericValue) {
        captured = 0;
        return;
    }
    if (captured)
        return;
    captured = 1;
    if (haveOriginal)
        restoreParams = SystemParametersInfoA(4, 0, replacement, 0);
    // Keep the bottom edge reference for the clamp; VC6 reloads both edges
    // from the rectangle when it computes the midpoint.
    int& bottom = clip.bottom;
    int width = GetSystemMetrics(0);
    int height = GetSystemMetrics(1);
    GetWindowRect(ghWnd, &clip);
    if (clip.left < 0) clip.left = 0;
    if (clip.top < 0) clip.top = 0;
    if (clip.right >= width - 1) clip.right = width - 1;
    if (bottom >= height - 1) bottom = height - 1;
    centerX = (clip.left + clip.right) >> 1;
    centerY = (clip.bottom + clip.top) >> 1;
    SetCursorPos(centerX, centerY);
    lastX = centerX;
    lastY = centerY;
    SetCapture(ghWnd);
    ClipCursor(&clip);
    while (ShowCursor(0) >= 0) {}
}

void CWin32MouseInputDevice::ReleaseWin32MouseCaptureAndClip() {
    if (!initialized || !captured)
        return;
    if (restoreParams)
        SystemParametersInfoA(4, 0, original, 0);
    captured = 0;
    ClipCursor(0);
    ReleaseCapture();
    while (ShowCursor(1) < 0) {}
}

// PollWin32MouseDeltaAndCenterCursor
void CWin32MouseInputDevice::Slot10() {
    WinPoint point;
    GetCursorPos(&point);
    int x = point.x - lastX + pendingX;
    int y = point.y - lastY + pendingY;
    pendingX = pendingY = 0;
    if (g_cvar_m_filter.integerValue) {
        deltaX = (int)((rawX + x) * 0.5);
        deltaY = (int)((rawY + y) * 0.5);
    } else {
        deltaX = x;
        deltaY = y;
    }
    rawX = x;
    rawY = y;
    if (x || y) {
        SetCursorPos(centerX, centerY);
        lastX = centerX;
        lastY = centerY;
    }
    InputQueueEventType3(deltaX, deltaY);
}

// CenterWin32CursorIfActive
void CWin32MouseInputDevice::Slot14() {
    if (g_nIs_dedicated_server)
        return;
    if (g_nApp_active && (g_cvar_vid_FullScreen.integerValue || (initialized && g_eKey_dest != 1))) {
        WinPoint point;
        GetCursorPos(&point);
        pendingX = point.x - lastX;
        pendingY = point.y - lastY;
        SetCursorPos(centerX, centerY);
    }
}

// UpdateWin32MouseCaptureState
void CWin32MouseInputDevice::Slot0c() {
    if (g_nIs_dedicated_server)
        return;
    if (g_nApp_active && (g_cvar_vid_FullScreen.integerValue || (initialized && g_eKey_dest != 1))) {
        Slot10();
        CaptureAndConfineWin32Cursor();
    } else
        ReleaseWin32MouseCaptureAndClip();
}

void WaitForWin32MessageOrEvent(unsigned timeout) {
    MsgWaitForMultipleObjects(1, &g_messageEvent, 0, timeout, 0xff);
}

void CWin32SystemDriver::PumpFrame() {
    SHINE_GUARD("CWin32SystemDriver::mfLoop") {
        g_messageEvent = CreateEventA(0, 0, 0, 0);
        if (!g_messageEvent)
            g_pEngineHost->ErrorFormatted("Couldn't create event");
        unsigned startLo, startHi;
        SHINE_READ_COUNTER(startLo, startHi)
        double previous = SHINE_COUNTER_SECONDS(startLo, startHi);
        while (!g_nExitRequested) {
            // Message dispatch has a separate unwind state within the guard.
            try {
                WinMessage msg;
                while (PeekMessageA(&msg, 0, 0, 0, 1)) {
                    if (msg.message == 0x12) // WM_QUIT still goes through dispatch.
                        g_nExitRequested = 1;
                    TranslateMessage(&msg);
                    DispatchMessageA(&msg);
                }
            } catch (...) {
                throw;
            }
            if (!g_nIs_dedicated_server) {
                if ((g_nGame_paused && !g_nApp_active) || g_nApp_minimized)
                    WaitForWin32MessageOrEvent(50);
                else if (!g_nApp_active)
                    WaitForWin32MessageOrEvent(20);
            }
            if (!g_nApp_active && g_cvar_vid_FullScreen.integerValue)
                continue;
            unsigned lo, hi;
            SHINE_READ_COUNTER(lo, hi)
            double now = SHINE_COUNTER_SECONDS(lo, hi);
            Slot28(now - previous);
            previous = now;
        }
    } SHINE_UNGUARD
}

void DispatchWin32VirtualKeyEvent(CSystemInterface* sys, unsigned key, int shift, int alt,
                                  int ctrl, int down) {
    if (!sys)
        return;
#define SEND_KEY(code) \
    if (down) sys->keyboard->InputQueueKeyDownEvent(code, shift, alt, ctrl); \
    else sys->keyboard->InputQueueKeyUpEvent(code)

    if (key >= 'A' && key <= 'Z') {
        SEND_KEY(key + 32);
    } else if (key >= '0' && key <= '9') {
        SEND_KEY(key);
    } else if (key >= 0x70 && key <= 0x7b) {
        key = key - 0x70 + 1013;
        SEND_KEY(key);
    } else if (key >= 0x60 && key <= 0x69) {
        SEND_KEY(key - 0x60 + '0');
    } else {
        switch (key) {
        case 0xba: SEND_KEY(';'); break;
        case 0xbb: SEND_KEY('='); break;
        case 0xbc: SEND_KEY(','); break;
        case 0xbd: SEND_KEY('-'); break;
        case 0xbe: SEND_KEY('.'); break;
        case 0xbf: SEND_KEY('/'); break;
        case 0xc0: SEND_KEY('`'); break;
        case 0xdb: SEND_KEY('['); break;
        case 0xdc: SEND_KEY('\\'); break;
        case 0xdd: SEND_KEY(']'); break;
        case 0xde: SEND_KEY('\''); break;
        // Keep this second '-' case separate: VC6 shares it with 0xbd.
        case 0x5f: SEND_KEY('-'); break;
        case 0x6a: SEND_KEY('*'); break;
        case 0x6b: SEND_KEY('+'); break;
        case 0x6d: SEND_KEY('-'); break;
        case 0x6e: SEND_KEY('.'); break;
        case 0x6f: SEND_KEY('/'); break;
        case 0x13: SEND_KEY(1030); break;
        case 0x23: SEND_KEY(1007); break;
        case 0x24: SEND_KEY(1006); break;
        case 0x1b: SEND_KEY(27); break;
        case 0x20: SEND_KEY(' '); break;
        case 0x2d: SEND_KEY(1008); break;
        case 0x09: SEND_KEY('\t'); break;
        case 0x0d: SEND_KEY('\n'); break;
        case 0x08: SEND_KEY('\b'); break;
        case 0x2e: SEND_KEY(1009); break;
        case 0x26: SEND_KEY(1000); break;
        case 0x28: SEND_KEY(1001); break;
        case 0x25: SEND_KEY(1002); break;
        case 0x27: SEND_KEY(1003); break;
        case 0x21: SEND_KEY(1004); break;
        case 0x22: SEND_KEY(1005); break;
        case 0x12:
            g_altDown = down;
            SEND_KEY(1011);
            break;
        case 0x11:
            ctrl = 0;
            SEND_KEY(1010);
            break;
        case 0x10:
            shift = 0;
            SEND_KEY(1012);
            break;
        }
    }
#undef SEND_KEY
}

long __stdcall Win32WindowProc(void* window, unsigned message, unsigned wParam, unsigned lParam) {
    int shift = 0, ctrl = 0;
    long result = 1;
    if (message == g_dwMsgMouseWheelRoll) {
        message = 0x20a;
        wParam <<= 16;
    }
    switch (message) {
    case 1: break; // WM_CREATE
    case 2:        // WM_DESTROY
    case 5:        // WM_SIZE
        break;
    case 8: // WM_KILLFOCUS
        if (g_pIRender3D && g_pIRender3D->fullscreen)
            ShowWindow(ghWnd, 7);
        break;
    case 6: // WM_ACTIVATE
        SetInputSystemActiveAndSoundSuppression((unsigned short)wParam != 0, wParam >> 16);
        break;
    case 0x12: // WM_QUIT
        if (g_pRealShineApp)
            ((LogAppView*)g_pRealShineApp)->ShutdownFilesystemAndMemory();
        else
            exit(0);
        break;
    case 0x101: // WM_KEYUP
        if (GetAsyncKeyState(17)) ctrl = 1;
        if (GetAsyncKeyState(16)) shift = 1;
        DispatchWin32VirtualKeyEvent((CSystemInterface*)g_pEngineHost, wParam, shift, 0, ctrl, 0);
        break;
    case 0x100: // WM_KEYDOWN
        if (GetAsyncKeyState(17)) ctrl = 1;
        if (GetAsyncKeyState(16)) shift = 1;
        DispatchWin32VirtualKeyEvent((CSystemInterface*)g_pEngineHost, wParam, shift, 0, ctrl, 1);
        break;
    case 0x20: // WM_SETCURSOR
        SetCursor(0);
        break;
    case 0x104: // WM_SYSKEYDOWN
        if (GetAsyncKeyState(17)) ctrl = 1;
        if (GetAsyncKeyState(16)) shift = 1;
        DispatchWin32VirtualKeyEvent((CSystemInterface*)g_pEngineHost, wParam, shift, 1, ctrl, 1);
        break;
    case 0x202: // WM_LBUTTONUP
        ((CSystemInterface*)g_pEngineHost)->mouse->InputQueueEventType5(0, lParam & 0xffff, lParam >> 16);
        break;
    case 0x201: // WM_LBUTTONDOWN
        ((CSystemInterface*)g_pEngineHost)->mouse->InputQueueEventType4(
            0, lParam & 0xffff, lParam >> 16, wParam & 4, GetAsyncKeyState(18), wParam & 8);
        break;
    case 0x105: // WM_SYSKEYUP
        if (GetAsyncKeyState(17)) ctrl = 1;
        if (GetAsyncKeyState(16)) shift = 1;
        DispatchWin32VirtualKeyEvent((CSystemInterface*)g_pEngineHost, wParam, shift, 1, ctrl, 0);
        break;
    case 0x204: // WM_RBUTTONDOWN
        ((CSystemInterface*)g_pEngineHost)->mouse->InputQueueEventType4(
            2, lParam & 0xffff, lParam >> 16, wParam & 4, GetAsyncKeyState(18), wParam & 8);
        break;
    case 0x208: // WM_MBUTTONUP
        ((CSystemInterface*)g_pEngineHost)->mouse->InputQueueEventType5(1, lParam & 0xffff, lParam >> 16);
        break;
    case 0x207: // WM_MBUTTONDOWN
        ((CSystemInterface*)g_pEngineHost)->mouse->InputQueueEventType4(
            1, lParam & 0xffff, lParam >> 16, wParam & 4, GetAsyncKeyState(18), wParam & 8);
        break;
    case 0x205: // WM_RBUTTONUP
        ((CSystemInterface*)g_pEngineHost)->mouse->InputQueueEventType5(2, lParam & 0xffff, lParam >> 16);
        break;
    case 0x20a: // WM_MOUSEWHEEL
        if ((short)(wParam >> 16) > 0) {
            ((CSystemInterface*)g_pEngineHost)->keyboard->InputQueueKeyDownEvent(0x409, 0, 0, 0);
            ((CSystemInterface*)g_pEngineHost)->keyboard->InputQueueKeyUpEvent(0x409);
        } else {
            ((CSystemInterface*)g_pEngineHost)->keyboard->InputQueueKeyDownEvent(0x40a, 0, 0, 0);
            ((CSystemInterface*)g_pEngineHost)->keyboard->InputQueueKeyUpEvent(0x40a);
        }
        break;
    case 0x3bd: // MM_WOM_DONE
        AviPlayerDispatchAudioComplete();
        break;
    case 0x3b9: // MM_MCINOTIFY
        result = MciHandlePlaybackNotification(window, message, wParam, lParam);
        break;
    default:
        result = DefWindowProcA(window, message, wParam, lParam);
        break;
    }
    return result;
}

void SetInputSystemActiveAndSoundSuppression(int active, unsigned minimized) {
    g_nApp_minimized = minimized;
    g_nApp_active = active;
    if (!active) {
        if (g_soundActive) {
            g_sound.SoundSetBackendSuppressed(1);
            g_soundActive = 0;
        }
    } else if (!g_soundActive) {
        g_sound.SoundSetBackendSuppressed(0);
        g_soundActive = 1;
    }
    if (g_pIRender3D)
        g_pIRender3D->Activate(active);
}

int CWin32MouseInputDevice::GetStatus() { return 1; }
