#include "ogl_renderer.h"
#include "ogl_cvars.h"

struct WinDevModeA {
    char dmDeviceName[32];
    unsigned short dmSpecVersion;
    unsigned short dmDriverVersion;
    unsigned short dmSize;
    unsigned short dmDriverExtra;
    uint dmFields;
    int dmPositionX;
    int dmPositionY;
    uint dmDisplayOrientation;
    uint dmDisplayFixedOutput;
    short dmColor;
    short dmDuplex;
    short dmYResolution;
    short dmTTOption;
    short dmCollate;
    char dmFormName[32];
    unsigned short dmLogPixels;
    uint dmBitsPerPel;
    uint dmPelsWidth;
    uint dmPelsHeight;
    uint dmDisplayFlags;
    uint dmDisplayFrequency;
    uint dmICMMethod;
    uint dmICMIntent;
    uint dmMediaType;
    uint dmDitherType;
    uint dmReserved1;
    uint dmReserved2;
};
typedef char CheckWinDevModeASize[sizeof(WinDevModeA) == 148 ? 1 : -1];

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
__declspec(dllimport) void* __stdcall GetDesktopWindow();
__declspec(dllimport) void* __stdcall GetDC(void*);
__declspec(dllimport) int __stdcall ReleaseDC(void*, void*);
__declspec(dllimport) int __stdcall GetDeviceCaps(void*, int);
__declspec(dllimport) int __stdcall MessageBoxA(void*, const char*, const char*, uint);
__declspec(dllimport) long __stdcall ChangeDisplaySettingsA(WinDevModeA*, uint);
__declspec(dllimport) int __stdcall EnumDisplaySettingsA(const char*, uint, WinDevModeA*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);

extern ShineConsoleVariable* (__cdecl *g_pfnCvar_find)(const char*);
extern void (__cdecl *g_pfnSet_cvar_string)(const char*, const char*);
extern WinDevModeA g_saved_display_mode;
}

static inline void LogCDSError(long result) {
    switch (result) {
    case 1:
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Restart required\n");
        break;
    case -5:
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Bad param\n");
        break;
    case -4:
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Bad flags\n");
        break;
    case -1:
        g_pEngine_import->methods->log(g_pEngine_import, 4, "DISP_CHANGE_FAILED\n");
        break;
    case -2:
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Bad mode\n");
        break;
    case -3:
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Not updated\n");
        break;
    default:
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Unknown error %d\n", result);
        break;
    }
}

struct OGLWindowModeRenderer : OGLRenderer {
    void DestroyWindowsRendererWindowAndContext();
    int CreateWindowsRendererWindowAndContext(uint width, uint height, int fullscreen);
    int SetWindowsDisplayModeAndCreateWindow(int fullscreen, uint width, uint height);
};

// 0x2007a720: CRender3DOpenGL::mfCreateWindow (Q2 VID_CreateWindow / Q3 GLW_SetMode + PrintCDSError)
int OGLWindowModeRenderer::SetWindowsDisplayModeAndCreateWindow(int fullscreen, uint width, uint height) {
    try {
        ShineConsoleVariable* vid_colordepth = g_pfnCvar_find("vid_colordepth");
        ShineConsoleVariable* vid_alphadepth = g_pfnCvar_find("vid_alphadepth");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Initializing OpenGL display...\n");
        if (fullscreen)
            g_pEngine_import->methods->log(g_pEngine_import, 4, "Setting - Width: %i, Height: %i, (%s)\n",
                width, height, "Full screen");
        else
            g_pEngine_import->methods->log(g_pEngine_import, 4, "Setting - Width: %i, Height: %i, (%s)\n",
                width, height, "Windowed");

        void* hdc = GetDC(GetDesktopWindow());
        *(int*)((uchar*)this + 0x43a8) = GetDeviceCaps(hdc, 12);
        *(int*)((uchar*)this + 0x43ac) = GetDeviceCaps(hdc, 8);
        *(int*)((uchar*)this + 0x43b0) = GetDeviceCaps(hdc, 10);
        ReleaseDC(GetDesktopWindow(), hdc);

        if (windows_display.driver_kind != 2 &&
            (*(int*)((uchar*)this + 0x43a8) < 15 || *(int*)((uchar*)this + 0x43a8) == 24)) {
            if (vid_colordepth->integer_value == 0 || (!fullscreen && vid_colordepth->integer_value >= 15)) {
                int r = MessageBoxA(0,
                    "It is highly unlikely that a correct\nwindowed display can be initialized with\nthe current desktop display depth.  Select\n'Ok' to try any way.  Press 'Cancel' if you have a 3Dfx Voodoo, Voodoo-2, or Voodoo Rush\n3D accelerator installed, or if you otherwise\nwish to quit.",
                    "Low Desktop Color Depth", 0x31);
                if (r != 1)
                    return 2;
            }
        }

        if (fullscreen) {
            g_pEngine_import->methods->log(g_pEngine_import, 4, "...attempting to use full screen\n");
            memset(&g_saved_display_mode, 0, sizeof(g_saved_display_mode));
            g_saved_display_mode.dmSize = sizeof(g_saved_display_mode);
            g_saved_display_mode.dmPelsWidth = width;
            g_saved_display_mode.dmPelsHeight = height;
            g_saved_display_mode.dmFields = 0x180000;
            if (g_cvar_r_displayRefresh.integer_value != 0) {
                g_saved_display_mode.dmDisplayFrequency = g_cvar_r_displayRefresh.integer_value;
                g_saved_display_mode.dmFields = 0x580000;
            }
            if (*(void**)((uchar*)this + 0x4488))
                DestroyWindowsRendererWindowAndContext();

            if (vid_colordepth->integer_value != 0) {
                g_saved_display_mode.dmFields |= 0x40000;
                g_saved_display_mode.dmBitsPerPel = vid_colordepth->integer_value;
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "...attempting to use colorsbits: %d\n", vid_colordepth->integer_value);
            } else {
                g_saved_display_mode.dmFields = 0x1c0000;
                g_saved_display_mode.dmBitsPerPel = *(int*)((uchar*)this + 0x43a8);
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "...attempting to use desktop display depth of %d\n", *(int*)((uchar*)this + 0x43a8));
            }
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "...attempting to use alphabits: %d\n", vid_alphadepth->integer_value);
            g_pEngine_import->methods->log(g_pEngine_import, 4, "...calling CDS\n");
            long res = ChangeDisplaySettingsA(&g_saved_display_mode, 4);
            if (res == 0) {
                windows_display.unknown_00 = 1;
                g_pEngine_import->methods->log(g_pEngine_import, 4, "...ok\n");
                return CreateWindowsRendererWindowAndContext(width, height, fullscreen) ? 0 : 2;
            }

            g_pEngine_import->methods->log(g_pEngine_import, 4, "...failed\n");
            LogCDSError(res);
            g_pEngine_import->methods->log(g_pEngine_import, 4, "...Trying next higher resolution\n");
            WinDevModeA dm;
            uint mode = 0;
            for (;;) {
                if (!EnumDisplaySettingsA(0, mode, &dm))
                    mode = 0xffffffff;
                else {
                    mode++;
                    if (dm.dmPelsWidth < width || dm.dmPelsHeight < height || dm.dmBitsPerPel < 15)
                        continue;
                }
                if (mode == 0xffffffff) {
                    g_pEngine_import->methods->log(g_pEngine_import, 4, "failed: ");
                    LogCDSError(res);
                    return 1;
                }
                if (*(void**)((uchar*)this + 0x4488))
                    DestroyWindowsRendererWindowAndContext();
                res = ChangeDisplaySettingsA(&dm, 4);
                if (res != 0)
                    continue;
                windows_display.unknown_00 = 1;
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "...ok (%d x %d x %d)\n", dm.dmPelsWidth, dm.dmPelsHeight, dm.dmBitsPerPel);
                if (CreateWindowsRendererWindowAndContext(dm.dmPelsWidth, dm.dmPelsHeight, fullscreen))
                    break;
            }

            g_saved_display_mode = dm;
            char buf[32];
            sprintf(buf, "%d", dm.dmPelsHeight);
            g_pfnSet_cvar_string("vid_height", buf);
            sprintf(buf, "%d", dm.dmPelsWidth);
            g_pfnSet_cvar_string("vid_width", buf);
            sprintf(buf, "%d", dm.dmBitsPerPel);
            g_pfnSet_cvar_string("vid_colordepth", buf);
            return 0;
        } else {
            g_pEngine_import->methods->log(g_pEngine_import, 4, "...setting windowed mode\n");
            ChangeDisplaySettingsA(0, 0);
            return CreateWindowsRendererWindowAndContext(width, height, 0) ? 0 : 2;
        }
    } OGL_CATCH("CRender3DOpenGL::mfCreateWindow")
}
