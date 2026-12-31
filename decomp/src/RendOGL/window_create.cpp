#include "ogl_renderer.h"
#include "ogl_cvars.h"
#include "ogl_runtime.h"

struct WndClassA {
    uint style;
    void* lpfnWndProc;
    int cbClsExtra;
    int cbWndExtra;
    void* hInstance;
    void* hIcon;
    void* hCursor;
    void* hbrBackground;
    const char* lpszMenuName;
    const char* lpszClassName;
};

struct WinRect {
    int left;
    int top;
    int right;
    int bottom;
};

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
extern const char* g_szWindow_class_name;
extern void** g_pWindow_handle_out;
extern ShineConsoleVariable* (__cdecl *g_pfnCvar_find)(const char*);

__declspec(dllimport) void* __stdcall LoadIconA(void*, const char*);
__declspec(dllimport) void* __stdcall LoadCursorA(void*, const char*);
__declspec(dllimport) void* __stdcall GetStockObject(int);
__declspec(dllimport) unsigned short __stdcall RegisterClassA(const WndClassA*);
__declspec(dllimport) int __stdcall AdjustWindowRect(WinRect*, uint, int);
__declspec(dllimport) void* __stdcall CreateWindowExA(
    uint, const char*, const char*, uint, int, int, int, int, void*, void*, void*, void*);
__declspec(dllimport) int __stdcall ShowWindow(void*, int);
__declspec(dllimport) int __stdcall UpdateWindow(void*);
__declspec(dllimport) int __stdcall SetForegroundWindow(void*);
__declspec(dllimport) int __stdcall SetFocus(void*);
}

struct OGLWindowCreateRenderer : OGLRenderer {
    int InitializeWindowsOpenGLContext();
    int CreateWindowsRendererWindowAndContext(int client_width, int client_height, int fullscreen);
};

int OGLWindowCreateRenderer::CreateWindowsRendererWindowAndContext(
    int client_width, int client_height, int fullscreen
) {
    WndClassA wc;
    try {
        memset(&wc, 0, sizeof(wc));
        wc.style = 0x20;
        wc.lpfnWndProc = *(void**)((uchar*)this + 0x4474);
        wc.hInstance = *(void**)((uchar*)this + 0x4470);
        wc.hIcon = LoadIconA(wc.hInstance, g_szWindow_class_name);
        wc.hCursor = LoadCursorA(*(void**)((uchar*)this + 0x4470), (const char*)0x7f00);
        wc.hbrBackground = GetStockObject(2);
        wc.lpszMenuName = 0;
        wc.lpszClassName = g_szWindow_class_name;

        if (!RegisterClassA(&wc)) {
            g_pEngine_import->methods->fatal(
                g_pEngine_import, "Couldn't register window class (%s)\n", g_szWindow_class_name);
        }

        uint ex_style, style;
        if (fullscreen) {
            ex_style = 8;
            style = 0x94000000;
        } else {
            ex_style = 0;
            style = 0x10c80000;
        }

        WinRect r;
        r.left = 0;
        r.top = 0;
        r.right = client_width;
        r.bottom = client_height;
        AdjustWindowRect(&r, style, 0);
        int w = r.right - r.left;
        int h = r.bottom - r.top;

        int x, y;
        if (!fullscreen) {
            ShineConsoleVariable* vx = g_pfnCvar_find("vid_xpos");
            ShineConsoleVariable* vy = g_pfnCvar_find("vid_ypos");
            y = vy->integer_value;
            x = vx->integer_value;
        } else {
            y = 0;
            x = 0;
        }

        void* hwnd = CreateWindowExA(
            ex_style,
            g_szWindow_class_name,
            (const char*)((uchar*)this + 0x4420),
            style,
            x, y, w, h,
            0, 0,
            *(void**)((uchar*)this + 0x4470),
            0);
        *(void**)context_tail = hwnd;
        if (!hwnd) {
            g_pEngine_import->methods->fatal(g_pEngine_import, "Couldn't create window\n");
        }

        ShowWindow(*(void**)context_tail, 5);
        UpdateWindow(*(void**)context_tail);
        SetForegroundWindow(*(void**)context_tail);
        SetFocus(*(void**)context_tail);
        *g_pWindow_handle_out = *(void**)context_tail;
        *(int*)((uchar*)this + 4) = client_width;
        *(int*)((uchar*)this + 8) = client_height;

        if (!InitializeWindowsOpenGLContext()) {
            DestroyWindowsRendererWindowAndContext();
            g_pEngine_import->methods->log(g_pEngine_import, 4, "InitGL failed\n");
            return 0;
        }
        return 1;
    } OGL_CATCH("CRender3DOpenGL::mfSetOpenGLWindow")
}
