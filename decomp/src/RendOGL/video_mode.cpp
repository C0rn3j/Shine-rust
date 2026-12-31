#include "ogl_renderer.h"
#include "ogl_cvars.h"
#include "ogl_runtime.h"

extern "C" {
extern ShineConsoleVariable* (__cdecl *g_pfnCvar_find)(const char*);
extern void (__cdecl *g_pfnSet_cvar_string)(const char*, const char*);
}

struct OGLVideoModeRenderer : OGLRenderer {
    int SetWindowsDisplayModeAndCreateWindow(int fullscreen, int width, int height);
    int SetConfiguredVideoModeWithFallback();
};

int OGLVideoModeRenderer::SetConfiguredVideoModeWithFallback() {
    ShineConsoleVariable* vid_fullscreen = g_pfnCvar_find("vid_fullscreen");
    ShineConsoleVariable* vid_height = g_pfnCvar_find("vid_height");
    ShineConsoleVariable* vid_width = g_pfnCvar_find("vid_width");
    ShineConsoleVariable* vid_alphadepth = g_pfnCvar_find("vid_alphadepth");

    try {
        uint f = vid_fullscreen->flags;
        if ((f & 2) && !libraries_loaded) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfSetMode - CDS not allowed with this driver\n");
            const char* s = "1"; if (vid_fullscreen->integer_value) s = "0";
            g_pfnSet_cvar_string("vid_fullscreen", s);
        }
        vid_fullscreen->flags &= ~2;

        for (;;) {
            int h = vid_height->integer_value;
            int w = vid_width->integer_value;
            int fs = vid_fullscreen->integer_value;
            int err = SetWindowsDisplayModeAndCreateWindow(fs, w, h);
            if (err == 0) {
                g_pfnSet_cvar_string("vid_fullscreen", windows_display.unknown_00 ? "1" : "0");
                return 1;
            }
            if (vid_alphadepth->integer_value != 0) {
                g_pEngine_import->methods->log(g_pEngine_import, 4, "Assume AlphaBits = 0\n");
                g_pfnSet_cvar_string("vid_alphadepth", "0");
                continue;
            }
            if (err == 1) {
                g_pfnSet_cvar_string("vid_fullscreen", "0");
                vid_fullscreen->flags &= ~2;
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "CRender3DOpenGL::mfSetMode - fullscreen unavailable in this mode\n");
                int h2 = vid_height->integer_value; int w2 = vid_width->integer_value; int fs2 = vid_fullscreen->integer_value; if (SetWindowsDisplayModeAndCreateWindow(fs2, w2, h2) == 0) {
                    return 1;
                }
            } else if (err == 2) {
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "CRender3DOpenGL::mfSetMode - invalid mode\n");
            }
            if (SetWindowsDisplayModeAndCreateWindow(0, 640, 480) == 0) {
                g_pfnSet_cvar_string("vid_width", "640");
                g_pfnSet_cvar_string("vid_height", "480");
                return 1;
            }
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfSetMode - could not revert to safe mode\n");
            return 0;
        }
    } OGL_CATCH("CRender3DOpenGL::mfSetMode")
}
