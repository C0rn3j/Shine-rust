#include "ogl_renderer.h"
#include "ogl_calls.h"
#include "ogl_cvars.h"

extern "C" {
void __cdecl WriteRendererLogIfEnabled(void*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __stdcall SwapBuffers(void*);
}

void OGLRenderer::EndOpenGLFrameAndSwapBuffers() {
    try {
        if (!buffers_cleared && g_cvar_gl_Finish.integer_value) glFinish();
        if (!g_cvar_gl_Ignore_Errors.integer_value) {
            uint error = glGetError();
            if (error)
                g_pEngine_import->methods->fatal(g_pEngine_import, "Shine OpenGL Error: %s\n",
                                                 GetOpenGLErrorString(error));
        }
        WriteRendererLogIfEnabled(this, "***********************************\n");
        WriteRendererLogIfEnabled(this, "************ EndFrame *************\n");
        WriteRendererLogIfEnabled(this, "***********************************\n\n\n");
        if (_stricmp(g_cvar_gl_DrawBuffer.string_value, "GL_FRONT")) {
            if (windows_display.driver_kind) {
                if (!((int (__stdcall *)(void*))g_pfnActive_LogWglSwapBuffers)(device_context))
                    g_pEngine_import->methods->fatal(g_pEngine_import,
                        "CRender3DOpenGL::mfSwapBuffers - SwapBuffers failed");
            } else SwapBuffers(device_context);
        }
        if (opengl_log_file) fflush(opengl_log_file);
    } OGL_CATCH("CRender3DOpenGL::mfUnLock")
}
