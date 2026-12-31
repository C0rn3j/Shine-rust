#include "ogl_renderer.h"
#include "ogl_cvars.h"

struct OSVersionInfoA {
    uint dwOSVersionInfoSize;
    uint dwMajorVersion;
    uint dwMinorVersion;
    uint dwBuildNumber;
    uint dwPlatformId;
    char szCSDVersion[128];
};

struct EffectorManagerStub {
    void EffectorsInitialize();
};

extern "C" {
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
__declspec(dllimport) char* __cdecl strtok(char*, const char*);
__declspec(dllimport) char* __cdecl _strlwr(char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) int __stdcall GetVersionExA(OSVersionInfoA*);

extern ShineConsoleVariable* (__cdecl *g_pfnCvar_find)(const char*);
extern void (__cdecl *g_pfnSet_cvar_string)(const char*, const char*);
extern void** g_hInstance_ptr;
extern void** g_pWindow_proc_ptr;
extern char* g_nRenderer_selection;
extern int DAT_205428a4;
extern int g_nMax_texture_size;
extern EffectorManagerStub g_Effector_manager;

#define OGL_GROUP(group) extern uchar g_bHasExt##group;
#define OGL_PROC(group, name, wrapper) extern void* g_pfnActive_##wrapper;
#include "ogl_driver.inc"
#undef OGL_PROC
#undef OGL_GROUP
}

typedef const char* (__stdcall *GlGetString)(uint);
typedef void (__stdcall *GlGetIntegerv)(uint, int*);

struct OGLOpenDrvRenderer : OGLRenderer {
    int SetConfiguredVideoModeWithFallback();
    void ReloadTextureRegistryAfterContextReset();
    int LoadRendererFontsAndGlyphMetrics();
    int InitializeWindowsOpenGLRenderer(const char* title);
};

int OGLOpenDrvRenderer::InitializeWindowsOpenGLRenderer(const char* title) {
    try {
        ShineConsoleVariable* vid_fullscreen = g_pfnCvar_find("vid_fullscreen");
        ShineConsoleVariable* vid_width = g_pfnCvar_find("vid_width");
        ShineConsoleVariable* vid_height = g_pfnCvar_find("vid_height");
        ShineConsoleVariable* vid_colordepth = g_pfnCvar_find("vid_colordepth");

        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "\n  **** Opening OpenGL library '%s' ****\n", g_nRenderer_selection);
        if (!LoadOpenGLDriverLibraries()) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfOpen() - could not open OpenGL library\n");
            goto fail_unload;
        }

        g_bHasExtGL = 1;
        OpenGLResolveCoreAndExtensionFunctions(0);
        if (!g_bHasExtGL) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfLoadLibrary() : Library <%s> isn't OpenGL library\n", driver_path);
            UnloadOpenGLLibrariesAndClearFunctions();
            goto fail;
        }

        void* wndproc;
        void* hinst;
        wndproc = *g_pWindow_proc_ptr;
        hinst = *g_hInstance_ptr;
        OSVersionInfoA vinfo;
        vinfo.dwOSVersionInfoSize = sizeof(vinfo);
        if (!GetVersionExA(&vinfo)) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfSetOSInfo() - GetVersionEx failed!\n");
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfOpen() - mfSetOSInfo failed\n");
            UnloadOpenGLLibrariesAndClearFunctions();
            goto fail;
        }

        if (vinfo.dwPlatformId == 1 &&
            (vinfo.dwMajorVersion > 4 || (vinfo.dwMajorVersion == 4 && vinfo.dwMinorVersion > 0)))
            unknown_447c = 1;
        else
            unknown_447c = 0;

        *(void**)((uchar*)this + 0x4470) = hinst;
        *(void**)((uchar*)this + 0x4474) = wndproc;
        feature_flags = 0;

        if (!SetConfiguredVideoModeWithFallback()) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfOpen() - mfSetMode failed\n");
            UnloadOpenGLLibrariesAndClearFunctions();
            goto fail;
        }

        video_width = vid_width->integer_value;
        video_height = vid_height->integer_value;
        color_bits = vid_colordepth->integer_value;
        fullscreen = vid_fullscreen->integer_value;

        ((GlGetIntegerv)g_pfnActive_LogGlGetIntegerv)(0xd33, &unknown_4ca0);
        if (g_cvar_gl_MaxTextureSize.integer_value > 0) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "Force to Max Texture Size: %d\n", unknown_4ca0);
            g_nMax_texture_size = (g_cvar_gl_MaxTextureSize.integer_value <= unknown_4ca0)
                ? g_cvar_gl_MaxTextureSize.integer_value : unknown_4ca0;
        } else {
            g_nMax_texture_size = unknown_4ca0;
        }

        g_pEngine_import->methods->log(g_pEngine_import, 4, "\n");
        OpenGLDetectExtensionsAndHardwareEffectorModes();
        CaptureAndValidateDeviceGammaRamp();

        g_pEngine_import->methods->log(g_pEngine_import, 4, "****** OpenGL Driver Stats ******\n");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Driver: %s\n", driver_path);

        const char** gl_renderer;
        const char** gl_vendor;
        const char** gl_version;
        const char** gl_extensions;
        gl_renderer = (const char**)((uchar*)this + 0x4410);
        gl_vendor = (const char**)((uchar*)this + 0x4414);
        gl_version = (const char**)((uchar*)this + 0x4418);
        gl_extensions = (const char**)((uchar*)this + 0x441c);

        *gl_vendor = ((GlGetString)g_pfnActive_LogGlGetString)(0x1f00);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "GL_VENDOR: %s\n", *gl_vendor);
        *gl_renderer = ((GlGetString)g_pfnActive_LogGlGetString)(0x1f01);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "GL_RENDERER: %s\n", *gl_renderer);
        *gl_version = ((GlGetString)g_pfnActive_LogGlGetString)(0x1f02);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "GL_VERSION: %s\n", *gl_version);
        *gl_extensions = ((GlGetString)g_pfnActive_LogGlGetString)(0x1f03);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "GL_EXTENSIONS:\n");

        char ext_buf[4096];
        strcpy(ext_buf, *gl_extensions);
        char* tok;
        tok = strtok(ext_buf, " ");
        while (tok) {
            g_pEngine_import->methods->log(g_pEngine_import, 4, "  %s\n", tok);
            tok = strtok(0, " ");
        }
        g_pEngine_import->methods->log(g_pEngine_import, 4, "\n");

        g_pEngine_import->methods->log(g_pEngine_import, 4, "Mode: %d x %d (%s)\n",
            vid_width->integer_value, vid_height->integer_value,
            vid_fullscreen->integer_value ? "FullScreen" : "Windowed");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Gamma: %s\n",
            (feature_flags & 0x10) ? "Hardware" : "Software");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Max Texture size: %d\n", g_nMax_texture_size);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Max Active Textures ARB: %d\n", gl_max_texture_units);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Texture Filter: %s\n", g_cvar_gl_TextureFilter.string_value);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Texture Mipmap Filter: %s\n",
            g_cvar_r_SimpleMipmaps.integer_value ? "2x2" : "3x3");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Multitexture: %s\n",
            (feature_flags & 0x1) ? "enabled" : "disabled");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Compressed textures: %s\n",
            (feature_flags & 0x40) ? "enabled" : "disabled");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Compiled vertex arrays: %s\n",
            g_pfnActive_LogGlLockArraysEXT ? "enabled" : "disabled");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Stereo mode: %s\n",
            (feature_flags & 0x80) ? "enabled" : "disabled");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Anisotropic texture filtering: %s\n",
            (feature_flags & 0x100) ? "enabled" : "disabled");
        if (feature_flags & 0x6)
            g_pEngine_import->methods->log(g_pEngine_import, 4, "Bump mapping: enabled (%s)\n",
                (feature_flags & 0x2) ? "DOT3" : "EMBM");
        else
            g_pEngine_import->methods->log(g_pEngine_import, 4, "Bump mapping: disabled\n");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Detail microtextures: %s\n",
            (feature_flags & 0x1000) ? "enabled" : "disabled");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Paletted textures: %s\n",
            (feature_flags & 0x8) ? "enabled" : "disabled");
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Near Z plane: %d\n", g_cvar_r_ZNear.integer_value);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Far Z plane: %d\n\n", g_cvar_r_ZFar.integer_value);
        if (feature_flags & 0x10000)
            g_pEngine_import->methods->log(g_pEngine_import, 4, " Use Hardware Effectors for GeForce2 Chip\n");
        else if (feature_flags & 0x20000)
            g_pEngine_import->methods->log(g_pEngine_import, 4, " Use Hardware Effectors for GeForce3 Chip\n");
        else
            g_pEngine_import->methods->log(g_pEngine_import, 4, " Hardware Effectors not supported\n");

        char rend_lower[128];
        strcpy(rend_lower, *gl_renderer);
        _strlwr(rend_lower);
        uint chip;
        if (strstr(rend_lower, "voodoo") || strstr(rend_lower, "3dfx") || strstr(rend_lower, "glide")) {
            if (strstr(rend_lower, "rush"))
                chip = 4;
            else
                chip = 1;
        } else if (strstr(rend_lower, "permedia")) {
            chip = 0x100;
        } else if (strstr(rend_lower, "glint")) {
            chip = 0x200;
        } else if (strstr(rend_lower, "glzicd")) {
            chip = 0x1000;
        } else if (strstr(rend_lower, "gdi")) {
            chip = 0x1000000;
        } else if (strstr(rend_lower, "pcx2")) {
            chip = 0x20;
        } else {
            chip = 0x80000000;
        }

        *(uint*)((uchar*)this + 0x43b4) = chip;
        if (chip == 0x1000000)
            g_pfnSet_cvar_string("gl_finish", "1");

        if (*(uint*)((uchar*)this + 0x43b4) & 0xf00)
            *(int*)((uchar*)this + 0x4478) = 0;
        else
            *(int*)((uchar*)this + 0x4478) = 1;

        InitializeOpenGLRenderState();
        UpdateRendererGammaTables();
        ReloadTextureRegistryAfterContextReset();
        InitializeDefaultAndFogTextures();

        g_pEngine_import->methods->log(g_pEngine_import, 4, "\nRender subsystem init...\n");
        InitializeRenderBuffersAndLookupTables();
        g_pEngine_import->methods->log(g_pEngine_import, 4, "\nInitializing Effectors...\n");
        g_Effector_manager.EffectorsInitialize();

        if (!LoadRendererFontsAndGlyphMetrics()) {
            g_pEngine_import->methods->log(g_pEngine_import, 4, "...Error loading fonts!\n");
            goto fail;
        }

        windows_gl_initialized = 1;
        DAT_205428a4 = 0;
        vid_fullscreen->flags &= ~2;
        vid_width->flags &= ~2;
        vid_height->flags &= ~2;
        vid_colordepth->flags &= ~2;
        feature_flags |= 0x4000000;
        return 1;
fail_unload:
        UnloadOpenGLLibrariesAndClearFunctions();
fail:
        ShutdownWindowsOpenGLRenderer(DAT_205428a4);
        return 0;
    } OGL_CATCH("CRender3DOpenGL::mfOpenDrv")
}
