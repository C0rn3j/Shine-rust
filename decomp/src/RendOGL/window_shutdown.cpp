#include "ogl_renderer.h"
#include "ogl_cvars.h"

extern "C" {
__declspec(dllimport) void* __stdcall GetDesktopWindow();
__declspec(dllimport) void* __stdcall GetDC(void*);
__declspec(dllimport) int __stdcall ReleaseDC(void*, void*);
__declspec(dllimport) int __stdcall SetDeviceGammaRamp(void*, void*);
__declspec(dllimport) char* __cdecl _strtime(char*);
__declspec(dllimport) char* __cdecl _strdate(char*);
__declspec(dllimport) int __cdecl fprintf(void*, const char*, ...);
__declspec(dllimport) int __cdecl fclose(void*);
extern int (__stdcall *g_pfnActive_LogWglSetDeviceGammaRamp3DFX)(void*, void*);
extern uint g_dwStencil_shadow_probe_flags;
extern int g_nStencil_shadow_probe_count;
extern int DAT_205428a4;
void __cdecl FreeNvidiaRenderBuffers();
}

struct OGLShutdownRenderer : OGLRenderer {
    void ShutdownWindowsOpenGLRenderer(int bReleaseDevice);
};

// 0x2007bf50: OGLRenderer::ShutdownWindowsOpenGLRenderer
void OGLShutdownRenderer::ShutdownWindowsOpenGLRenderer(int bReleaseDevice) {
    try {
        FreeNvidiaRenderBuffers();
        if (!windows_gl_initialized && *(void**)context_tail) {
            DestroyWindowsRendererWindowAndContext();
            UnloadOpenGLLibrariesAndClearFunctions();
            return;
        }
        if (!windows_gl_initialized)
            return;
        windows_gl_initialized = 0;
        g_dwStencil_shadow_probe_flags = 0;
        g_nStencil_shadow_probe_count = 0;
        if (bReleaseDevice) {
            ClearRendererResources(0);
            VisitRendererConfigurationWithLocalCallbacks();
        } else {
            ClearRendererResources(1);
        }
        if ((feature_flags & 0x10) && !g_cvar_r_NoHWgamma.integer_value) {
            void* hdc = GetDC(GetDesktopWindow());
            if (g_pfnActive_LogWglSetDeviceGammaRamp3DFX)
                g_pfnActive_LogWglSetDeviceGammaRamp3DFX(hdc, saved_device_ramp);
            else
                SetDeviceGammaRamp(hdc, saved_device_ramp);
            ReleaseDC(GetDesktopWindow(), hdc);
        }
        DestroyWindowsRendererWindowAndContext();
        UnloadOpenGLLibrariesAndClearFunctions();
        if (opengl_log_file) {
            char date[64], time[64];
            _strtime(time);
            _strdate(date);
            fprintf(opengl_log_file, "\n\n==========================================\n");
            fprintf(opengl_log_file, "OpenGL Log file close: %s (%s)\n", date, time);
            fprintf(opengl_log_file, "==========================================\n");
            fclose(opengl_log_file);
            opengl_log_file = 0;
        }
        DAT_205428a4 = bReleaseDevice;
    } OGL_CATCH("CRender3DOpenGL::mfClose")
}
