#include "ogl_calls.h"
#include "ogl_renderer.h"

#define wglMakeCurrent ((int (__stdcall *)(void*, void*))g_pfnActive_LogWglMakeCurrent)
#define wglDeleteContext ((int (__stdcall *)(void*))g_pfnActive_LogWglDeleteContext)

extern "C" {
__declspec(dllimport) int __stdcall ReleaseDC(void*, void*);
__declspec(dllimport) int __stdcall DestroyWindow(void*);
__declspec(dllimport) int __stdcall UnregisterClassA(const char*, void*);
__declspec(dllimport) long __stdcall ChangeDisplaySettingsA(void*, unsigned long);
extern const char* g_szWindow_class_name;
}

// 0x20079f90: OGLRenderer::DestroyWindowsRendererWindowAndContext
void OGLRenderer::DestroyWindowsRendererWindowAndContext() {
    try {
        if (!wglMakeCurrent(0, 0))
            g_pEngine_import->methods->log(g_pEngine_import, 7, "WARNING: DestroyWindow - wglMakeCurrent failed\n");
        if (rendering_context) {
            if (!wglDeleteContext(rendering_context))
                g_pEngine_import->methods->log(g_pEngine_import, 7, "WARNING: DestroyWindow - wglDeleteContext failed\n");
            rendering_context = 0;
        }
        if (device_context) {
            if (!ReleaseDC(*(void**)context_tail, device_context))
                g_pEngine_import->methods->log(g_pEngine_import, 7, "WARNING: DestroyWindow - ReleaseDC failed\n");
            device_context = 0;
        }
        if (*(void**)context_tail) {
            DestroyWindow(*(void**)context_tail);
            *(void**)context_tail = 0;
        }
        UnregisterClassA(g_szWindow_class_name, *(void**)((uchar*)this + 0x4470));
        if (windows_display.unknown_00) {
            ChangeDisplaySettingsA(0, 0);
            windows_display.unknown_00 = 0;
        }
    } OGL_CATCH("CRender3DOpenGL::mfDestroyWindow")
}
