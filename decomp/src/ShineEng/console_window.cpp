#include "commands.h"
#include "console_variables.h"

struct CommandEntry;
extern CommandEntry* g_commandPrefixMatch;

struct ConsoleRect {
    int left, top, right, bottom;
};

struct ConsoleWindowClass {
    unsigned size, style;
    long (__stdcall *windowProc)(void*, unsigned, unsigned, long);
    int classExtra, windowExtra;
    void *instance, *icon, *cursor, *background;
    const char *menuName, *className;
    void* smallIcon;
};

typedef char CheckConsoleWindowClass[sizeof(ConsoleWindowClass) == 48 ? 1 : -1];

extern "C" {
extern void* g_hInstance;
extern ShineEngineHost* g_pEngineHost;
extern int g_nIs_dedicated_server;
extern int g_quitRequested;
extern char g_szEmptyString[];
extern NetworkCvar* g_lastCvarMatch;
char* __cdecl FormatSharedBuffer(char*, ...);
char* __cdecl ConsoleVariableFindNextPrefixMatch(char*);

char* g_consoleWindowClass = "ShineWinLog";
char g_consoleInputPrefix[1024];
int g_consoleHorizontalOffset;
int g_consoleEnterPressed, g_consoleComplete;
void *g_consoleInputEdit, *g_consoleOutputEdit, *g_consoleLogWindow, *g_consoleKeyboardHook;
int g_consoleWindowActive;

unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
int __cdecl strcmp(const char*, const char*);
void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(strlen, strcpy, strcmp, memset)
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) void __stdcall InitCommonControls();
__declspec(dllimport) void* __stdcall GetStockObject(int);
__declspec(dllimport) unsigned __stdcall GetCurrentThreadId();
__declspec(dllimport) int __stdcall GetClientRect(void*, ConsoleRect*);
__declspec(dllimport) int __stdcall SetWindowPos(void*, void*, int, int, int, int, unsigned);
__declspec(dllimport) long __stdcall DefWindowProcA(void*, unsigned, unsigned, long);
__declspec(dllimport) long __stdcall CallNextHookEx(void*, int, unsigned, long);
__declspec(dllimport) int __stdcall IsCharAlphaNumericA(char);
__declspec(dllimport) void* __stdcall SetFocus(void*);
__declspec(dllimport) int __stdcall UpdateWindow(void*);
__declspec(dllimport) int __stdcall ShowWindow(void*, int);
__declspec(dllimport) long __stdcall SendMessageA(void*, unsigned, unsigned, long);
__declspec(dllimport) void* __stdcall SetWindowsHookExA(int, long (__stdcall *)(int, unsigned, long), void*, unsigned);
__declspec(dllimport) int __stdcall GetWindowTextA(void*, char*, int);
__declspec(dllimport) int __stdcall SetWindowTextA(void*, const char*);
__declspec(dllimport) int __stdcall SetCaretPos(int, int);
__declspec(dllimport) int __stdcall DestroyWindow(void*);
__declspec(dllimport) void* __stdcall LoadIconA(void*, const char*);
__declspec(dllimport) void* __stdcall LoadCursorA(void*, const char*);
__declspec(dllimport) unsigned short __stdcall RegisterClassExA(const ConsoleWindowClass*);
__declspec(dllimport) void* __stdcall CreateWindowExA(unsigned, const char*, const char*, unsigned,
    int, int, int, int, void*, void*, void*, void*);
}

enum {
    WH_KEYBOARD = 2, VK_RETURN = 13, DEFAULT_GUI_FONT = 17,
    SWP_NOZORDER = 4, SWP_NOACTIVATE = 0x10, SWP_NOCOPYBITS = 0x100,
    WM_CREATE = 1, WM_DESTROY = 2, WM_SIZE = 5, WM_CLOSE = 0x10,
    WM_SETREDRAW = 0xb, WM_SETTEXT = 0xc, WM_SETFONT = 0x30,
    EM_GETSEL = 0xb0, EM_SETSEL = 0xb1, EM_GETLINECOUNT = 0xba, EM_REPLACESEL = 0xc2
};

// 0x1012dfb0
void WindowSetPositionWithHorizontalOffset(void* window, int x, int y, int width, int height) {
    SetWindowPos(window, 0, x + g_consoleHorizontalOffset, y, width, height,
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS);
}

// 0x1012dfe0
extern "C" long __stdcall HandleDedicatedConsoleWindowMessage(void* window, unsigned message,
        unsigned wParam, long lParam) {
    ConsoleRect rect;
    // Keep the small-message dispatch separate: a single switch makes VC6 emit a jump table.
    if (message <= WM_SIZE) {
        if (message != WM_SIZE) {
            switch (message) {
            case WM_CREATE:
                break;
            case WM_DESTROY:
                return 0;
            default:
                goto unhandled;
            }
        } else {
            GetClientRect(g_consoleLogWindow, &rect);
            WindowSetPositionWithHorizontalOffset(g_consoleOutputEdit, 0, 0,
                rect.right - rect.left, rect.bottom - (g_nIs_dedicated_server ? 40 : 0) - rect.top);
            if (g_consoleInputEdit)
                WindowSetPositionWithHorizontalOffset(g_consoleInputEdit, 0,
                    rect.bottom - rect.top - 20, rect.right - rect.left, 20);
        }
    } else if (message != WM_CLOSE) {
    unhandled:
        return DefWindowProcA(window, message, wParam, lParam);
    } else if (g_nIs_dedicated_server) {
        g_quitRequested = 1;
    }
    return 0;
}

// 0x1012e0d0
extern "C" long __stdcall ConsoleKeyboardHook(int code, unsigned key, long flags) {
    g_consoleComplete = IsCharAlphaNumericA((char)key) != 0;
    if (key == VK_RETURN)
        g_consoleEnterPressed = 1;
    return CallNextHookEx(g_consoleKeyboardHook, code, key, flags);
}

// 0x1012e120
void CreateShineLogWindow() throw() {
    void* instance = g_hInstance;
    InitCommonControls();
    ConsoleWindowClass wc;
    memset(&wc, 0, sizeof(wc));
    wc.size = sizeof(wc);
    wc.style = 3;
    wc.windowProc = HandleDedicatedConsoleWindowMessage;
    wc.instance = instance;
    wc.icon = LoadIconA(instance, (const char*)101);
    wc.cursor = LoadCursorA(0, (const char*)32512);
    wc.background = GetStockObject(1);
    wc.className = g_consoleWindowClass;
    wc.smallIcon = LoadIconA(instance, (const char*)101);
    if (!RegisterClassExA(&wc))
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "RegisterClassEx(&wc)", "F:\\prejects\\shine2\\ShineDll\\System\\Win32\\Printf.cpp", 135);

    g_consoleLogWindow = CreateWindowExA(0, g_consoleWindowClass,
        g_nIs_dedicated_server ? "HT Dedicated Server" : "HT Log", 0xe0000,
        g_nIs_dedicated_server ? 400 : 650, 10, 360, 512, 0, 0, instance, 0);
    if (!g_consoleLogWindow)
        return;
    ConsoleRect rect;
    GetClientRect(g_consoleLogWindow, &rect);
    g_consoleOutputEdit = CreateWindowExA(0x200, "edit", 0, 0x50200844, 0, 0,
        rect.right - rect.left, rect.bottom - (g_nIs_dedicated_server ? 40 : 0) - rect.top,
        g_consoleLogWindow, 0, instance, 0);
    if (!g_consoleOutputEdit)
        return;
    if (g_nIs_dedicated_server) {
        g_consoleInputEdit = CreateWindowExA(0x200, "edit", 0, 0x50000000, 0,
            rect.bottom - rect.top - 30, rect.right - rect.left, 20, g_consoleLogWindow, 0, instance, 0);
        g_consoleKeyboardHook = SetWindowsHookExA(WH_KEYBOARD, ConsoleKeyboardHook, instance, GetCurrentThreadId());
    }
    SendMessageA(g_consoleOutputEdit, WM_SETFONT, (unsigned)GetStockObject(DEFAULT_GUI_FONT), 0);
    SendMessageA(g_consoleOutputEdit, WM_SETTEXT, 0, (long)">");
    if (g_consoleInputEdit)
        SendMessageA(g_consoleInputEdit, WM_SETFONT, (unsigned)GetStockObject(DEFAULT_GUI_FONT), 0);
    ShowWindow(g_consoleLogWindow, 5);
    UpdateWindow(g_consoleLogWindow);
    if (g_consoleInputEdit)
        SetFocus(g_consoleInputEdit);
    g_consoleWindowActive = 1;
}

// 0x1012e370
void DestroyConsoleOutputWindow() {
    g_consoleWindowActive = 0;
    if (g_consoleLogWindow) {
        DestroyWindow(g_consoleLogWindow);
        g_consoleLogWindow = 0;
    }
}

// 0x1012e3a0: expand each LF to CRLF, including an LF already preceded by CR.
void AppendTextToConsoleEditControl(char* text, char* output) {
    int length = strlen(text);
    for (int i = 0; i < length; ++i) {
        char c = text[i];
        if (c == '\n') {
            *output++ = '\r';
            *output++ = c;
        } else {
            *output++ = c;
        }
    }
    *output = 0;
}

// 0x1012e3e0
void HandleConsoleInputKeyAndAutocomplete() {
    char text[1024];
    if (!g_consoleInputEdit)
        return;
    GetWindowTextA(g_consoleInputEdit, text, sizeof(text));
    if (g_consoleEnterPressed) {
        SetWindowTextA(g_consoleInputEdit, g_szEmptyString);
        g_commandBuffer.CommandBufferAppendText(FormatSharedBuffer("%s\n", text));
        g_consoleEnterPressed = 0;
        return;
    }
    if (!strcmp(text, g_consoleInputPrefix))
        return;
    strcpy(g_consoleInputPrefix, text);
    int start, end;
    SendMessageA(g_consoleInputEdit, EM_GETSEL, (unsigned)&start, (long)&end);
    SendMessageA(g_consoleInputEdit, EM_SETSEL, -1, 0);
    if (!g_consoleComplete)
        return;
    // A changed prefix restarts both searches. Commands take precedence.
    g_commandPrefixMatch = 0;
    g_lastCvarMatch = 0;
    char* match = CommandFindNextPrefixMatch(g_consoleInputPrefix);
    if (!match)
        match = ConsoleVariableFindNextPrefixMatch(g_consoleInputPrefix);
    if (!match) {
        SendMessageA(g_consoleInputEdit, EM_SETSEL, -1, 0);
        return;
    }
    SetFocus(g_consoleInputEdit);
    SetWindowTextA(g_consoleInputEdit, match);
    SendMessageA(g_consoleInputEdit, EM_SETSEL, start, strlen(match));
    SetCaretPos(start, 0);
}

// 0x1012e590: variadic slot +0x38 in all three system vtables.
int ShineEngineHost::AppendConsoleEdit(const char* format, ...) {
    int result = 0;
    if (!g_consoleWindowActive)
        return -1;
    if (g_consoleLogWindow) {
        char text[2048], output[2048];
        result = vsprintf(text, format, (char*)(&format + 1));
        AppendTextToConsoleEditControl(text, output);
        if (SendMessageA(g_consoleOutputEdit, EM_GETLINECOUNT, 0, 0) > 600) {
            // The threshold counts lines, but the edit selection removes 500 characters.
            char empty[8];
            empty[0] = 0;
            SendMessageA(g_consoleOutputEdit, WM_SETREDRAW, 0, 0);
            int start, end;
            SendMessageA(g_consoleOutputEdit, EM_GETSEL, (unsigned)&start, (long)&end);
            SendMessageA(g_consoleOutputEdit, EM_SETSEL, 0, 500);
            SendMessageA(g_consoleOutputEdit, EM_REPLACESEL, 0, (long)empty);
            SendMessageA(g_consoleOutputEdit, EM_SETSEL, start, end);
            SendMessageA(g_consoleOutputEdit, WM_SETREDRAW, 1, 0);
        }
        SendMessageA(g_consoleOutputEdit, EM_REPLACESEL, 0, (long)output);
    }
    return result;
}
