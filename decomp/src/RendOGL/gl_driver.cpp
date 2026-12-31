#include "ogl_renderer.h"
#include "ogl_cvars.h"

extern "C" {
__declspec(dllimport) int __stdcall FreeLibrary(void*);
__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) int __cdecl vfprintf(struct _iobuf*, const char*, char*);
__declspec(dllimport) char* __cdecl _strlwr(char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) void* __cdecl malloc(uint);
__declspec(dllimport) void* __stdcall GetDC(void*);
__declspec(dllimport) int __stdcall ReleaseDC(void*, void*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(strcpy, memset)
extern char* g_nRenderer_selection;
extern ShineConsoleVariable* (__cdecl *g_pfnCvar_find)(const char*);
extern void (__cdecl *g_pfnSet_cvar_string)(const char*, const char*);
extern uint g_texture_upload_pixel_format;
extern int g_nNvidia_var_fence_count;

#define OGL_GROUP(group) uchar g_bHasExt##group;
#define OGL_PROC(group, name, wrapper) void* g_pfnActive_##wrapper;
#include "ogl_driver.inc"
#undef OGL_PROC
#undef OGL_GROUP
}

void CopyPathBeforeExtensionLikeDot(const char* src, char* dst);
void AppendExtensionIfMissing(char* path, const char* suffix);

// 0x2004ca30: Win32 cdecl varargs start in the stack word after format.
extern "C" void __cdecl WriteRendererLogIfEnabled(void* renderer, const char* format, ...) {
    _iobuf* file = ((OGLRenderer*)renderer)->opengl_log_file;
    if (file)
        vfprintf(file, format, (char*)(&format + 1));
}

// 0x20059ca0
const char* OGLRenderer::GetOpenGLErrorString(uint error) {
    if (!error) return "no error";
    if (error == 0x501) return "invalid value";
    if (error == 0x500) return "invalid enum";
    if (error == 0x502) return "invalid operation";
    if (error == 0x503) return "stack overflow";
    if (error == 0x504) return "stack underflow";
    if (error == 0x505) return "out of memory";
    return 0;
}

// 0x20059fc0
int OGLRenderer::UnloadOpenGLLibrariesAndClearFunctions() {
    if (gl_library) {
        FreeLibrary(gl_library);
        gl_library = 0;
    }
    if (gdi_library) {
        FreeLibrary(gdi_library);
        gdi_library = 0;
    }
#define OGL_GROUP(group) g_bHasExt##group = 0;
#define OGL_PROC(group, name, wrapper) g_pfnActive_##wrapper = 0;
#include "ogl_driver.inc"
#undef OGL_PROC
#undef OGL_GROUP
    return 1;
}

// 0x2005ae60
char* OGLRenderer::GetRendererSelectionPtr() {
    return g_nRenderer_selection;
}

// 0x2005ae70
void OGLRenderer::CopyRendererSelectionString(const char* src) {
    strcpy(g_nRenderer_selection, src);
}

#define DRIVER_CATCH(frame) OGL_CATCH("CRender3DOpenGL::" frame)

// 0x2005ac90
int OGLRenderer::LoadOpenGLDriverLibraries() {
    try {
        char selection[128];
        int i = 0;
        strcpy(selection, g_nRenderer_selection);
        while (selection[i] != '.' && selection[i])
            ++i;
        if (!selection[i]) {
            i = 0;
            strcpy(selection, "OpenGL32");
        } else {
            ++i;
        }
        CopyPathBeforeExtensionLikeDot(selection + i, driver_path + i);
        g_pfnSet_cvar_string("gl_driver", selection + i);
        AppendExtensionIfMissing(selection + i, ".dll");
        strcpy(driver_path, selection + i);
        gl_library = LoadLibraryA(driver_path);
        if (!gl_library) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfLoadLibrary() : Couldn't load library <%s>\n", driver_path);
            return 0;
        }
        gdi_library = LoadLibraryA("GDI32.dll");
        if (!gdi_library)
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "mGLC.mhLibHandleGDI",
                "F:\\prejects\\shine2\\RENDERDLL\\RendGL_dll\\GLLibrary.cpp", 137);
        libraries_loaded = 1;
        return 1;
    } DRIVER_CATCH("mfLoadLibrary")
}

typedef const char* (__stdcall *GlGetString)(uint);
typedef void* (__stdcall *WglGetProcAddress)(const char*);

// 0x2005b4c0
bool OGLRenderer::OpenGLHasExtensionSubstring(const char* name) {
    try {
        const char* extensions = ((GlGetString)g_pfnActive_LogGlGetString)(0x1f03);
        return strstr(extensions, name) != 0;
    } DRIVER_CATCH("mfFindExt")
}

// 0x2005b550
void OGLRenderer::OpenGLResolveFunctionPointer(void** slot, const char* name, const char* group,
                                              uchar* available, int reload) {
    try {
        if (!*slot)
            *slot = GetProcAddress(gl_library, name);
        if (!*slot)
            *slot = GetProcAddress(gdi_library, name);
        if (!*slot && *available && reload)
            *slot = ((WglGetProcAddress)g_pfnActive_LogWglGetProcAddress)(name);
        if (!*slot) {
            if (*available)
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "   Missing function '%s' for '%s' support\n", name, group);
            *available = 0;
        }
    } DRIVER_CATCH("mfFindProc")
}

// 0x2005b640. The group label includes a leading underscore for diagnostics;
// only the substring after it is looked up in GL_EXTENSIONS.
void OGLRenderer::OpenGLResolveCoreAndExtensionFunctions(int reload) {
    try {
#define OGL_GROUP(group) \
        if (reload) g_bHasExt##group = OpenGLHasExtensionSubstring(("_" #group) + 1);
#define OGL_PROC(group, name, wrapper) \
        OpenGLResolveFunctionPointer(&g_pfnActive_##wrapper, #name, "_" #group, \
                                     &g_bHasExt##group, reload);
#include "ogl_driver.inc"
#undef OGL_PROC
#undef OGL_GROUP
    } DRIVER_CATCH("mfFindProcs")
}

struct WinPixelFormat {
    unsigned short size, version;
    uint flags;
    uchar type, color, red, red_shift, green, green_shift, blue, blue_shift;
    uchar alpha, alpha_shift, accum, accum_red, accum_green, accum_blue, accum_alpha;
    uchar depth, stencil, aux_buffers, layer_type, reserved;
    uint layer_mask, visible_mask, damage_mask;
};

extern "C" __declspec(dllimport) int __stdcall DescribePixelFormat(void*, int, uint, WinPixelFormat*);
extern "C" __declspec(dllimport) int __stdcall ChoosePixelFormat(void*, const WinPixelFormat*);
extern "C" __declspec(dllimport) int __stdcall SetPixelFormat(void*, int, const WinPixelFormat*);
extern "C" char* __cdecl strcat(char*, const char*);
typedef int (__stdcall *WglDescribePixelFormat)(void*, int, uint, WinPixelFormat*);
typedef int (__stdcall *WglChoosePixelFormat)(void*, const WinPixelFormat*);
typedef int (__stdcall *WglSetPixelFormat)(void*, int, const WinPixelFormat*);
typedef void* (__stdcall *WglCreateContext)(void*);
typedef int (__stdcall *WglMakeCurrent)(void*, void*);
typedef int (__stdcall *WglDeleteContext)(void*);
typedef void (__stdcall *GlGetIntegerv)(uint, int*);
typedef void (__stdcall *GlLightModeli)(uint, int);

// 0x2005aea0: mfInitGLContext.
int OGLRenderer::InitializeWindowsOpenGLContext() {
    try {
        char driver[80];
        strcpy(driver, g_nRenderer_selection);
        _strlwr(driver);
        if (strstr(driver, "opengl32"))
            windows_display.driver_kind = 0;
        else if (strstr(driver, "3dfxogl") || strstr(driver, "3dfxvgl"))
            windows_display.driver_kind = 2;
        else
            windows_display.driver_kind = 1;

        if (device_context)
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfInitGLContext - non-NULL DC exist\n");

        device_context = GetDC(*(void**)context_tail);
        if (!device_context) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfInitGLContext - GetDC failed\n");
            return 0;
        }

        g_pEngine_import->methods->log(g_pEngine_import, 4, "\n");
        int count;
        if (windows_display.driver_kind)
            count = ((WglDescribePixelFormat)g_pfnActive_LogWglDescribePixelFormat)(device_context, 0, 0, 0);
        else
            count = DescribePixelFormat(device_context, 0, 0, 0);
        for (int i = 1; i < count; i++)
            LogWindowsPixelFormat(device_context, i);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "\n");

        ShineConsoleVariable* vid_color = g_pfnCvar_find("vid_colordepth");
        ShineConsoleVariable* vid_z = g_pfnCvar_find("vid_zdepth");
        ShineConsoleVariable* vid_alpha = g_pfnCvar_find("vid_alphadepth");
        ShineConsoleVariable* vid_stencil = g_pfnCvar_find("vid_stencildepth");

        WinPixelFormat pfd;
        memset(&pfd, 0, sizeof(pfd));
        pfd.type = 0;
        pfd.size = sizeof(pfd);
        pfd.version = 1;
        pfd.flags = 0x25;
        int c = vid_color->integer_value;
        pfd.color = c;
        int a = vid_alpha->integer_value;
        pfd.alpha = a;
        int z = vid_z->integer_value;
        pfd.depth = z;
        int s = vid_stencil->integer_value;
        pfd.stencil = s;
        pfd.layer_type = 0;

        if (g_cvar_gl_Stereo.integer_value) {
            g_pEngine_import->methods->log(g_pEngine_import, 4, "...attempting to use stereo\n");
            feature_flags |= 0x80;
            pfd.flags |= 0x2;
        } else {
            feature_flags &= ~0x80;
        }

        int fmt;
        if (windows_display.driver_kind) {
            fmt = ((WglChoosePixelFormat)g_pfnActive_LogWglChoosePixelFormat)(device_context, &pfd);
            if (!fmt) {
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "CRender3DOpenGL::mfInitGLContext - wglChoosePixelFormat failed\n");
                return 0;
            }
            if (!((WglSetPixelFormat)g_pfnActive_LogWglSetPixelFormat)(device_context, fmt, &pfd)) {
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "CRender3DOpenGL::mfInitGLContext - wglSetPixelFormat failed\n");
                return 0;
            }
            ((WglDescribePixelFormat)g_pfnActive_LogWglDescribePixelFormat)(device_context, fmt, sizeof(pfd), &pfd);
        } else {
            fmt = ChoosePixelFormat(device_context, &pfd);
            if (!fmt) {
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "CRender3DOpenGL::mfInitGLContext - ChoosePixelFormat failed\n");
                return 0;
            }
            if (!SetPixelFormat(device_context, fmt, &pfd)) {
                g_pEngine_import->methods->log(g_pEngine_import, 4,
                    "CRender3DOpenGL::mfInitGLContext - SetPixelFormat failed\n");
                return 0;
            }
            DescribePixelFormat(device_context, fmt, sizeof(pfd), &pfd);
            if (!(pfd.flags & 0x10)) {
                windows_display.allow_generic_renderer = 0;
                if (g_cvar_gl_AllowSoftware.integer_value)
                    windows_display.allow_generic_renderer = 1;
            } else {
                windows_display.allow_generic_renderer = 1;
            }
        }

        g_pEngine_import->methods->log(g_pEngine_import, 4, "Choose %d pixel format\n", fmt);
        if (!(pfd.flags & 0x2) && g_cvar_gl_Stereo.integer_value) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "...failed to select stereo pixel format\n");
            g_pfnSet_cvar_string("gl_stereo", "0");
            feature_flags &= ~0x80;
        }

        rendering_context = ((WglCreateContext)g_pfnActive_LogWglCreateContext)(device_context);
        if (!rendering_context) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfInitGLContext - wglCreateContext failed\n");
            return 0;
        }
        if (!((WglMakeCurrent)g_pfnActive_LogWglMakeCurrent)(device_context, rendering_context)) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "CRender3DOpenGL::mfInitGLContext - wglMakeCurrent failed\n");
            return 0;
        }

        char renderer_name[128];
        strcpy(renderer_name, ((GlGetString)g_pfnActive_LogGlGetString)(0x1f01));
        if (!_stricmp(renderer_name, "gdi generic") && !windows_display.allow_generic_renderer) {
            g_pEngine_import->methods->log(g_pEngine_import, 4,
                "No hardware acceleration enabled\n");
            if (rendering_context) {
                if (!((WglDeleteContext)g_pfnActive_LogWglDeleteContext)(rendering_context))
                    g_pEngine_import->methods->log(g_pEngine_import, 7,
                        "WARNING: wglDeleteContext failed\n");
                rendering_context = 0;
            }
            if (device_context)
                ReleaseDC(*(void**)context_tail, device_context);
            device_context = 0;
            return 0;
        }

        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "PIXELFORMAT: Color(%d bits) Alpha(%d bits) Z(%d bits) Stencil(%d bits)\n",
            pfd.color, pfd.alpha, pfd.depth, pfd.stencil);
        char buf[32];
        sprintf(buf, "%i", pfd.color);
        g_pfnSet_cvar_string("vid_colordepth", buf);
        sprintf(buf, "%i", pfd.depth);
        g_pfnSet_cvar_string("vid_zdepth", buf);
        sprintf(buf, "%i", pfd.stencil);
        g_pfnSet_cvar_string("vid_stencildepth", buf);
        sprintf(buf, "%i", pfd.alpha);
        g_pfnSet_cvar_string("vid_alphadepth", buf);
        stencil_bits = pfd.stencil;
        alpha_bits = pfd.alpha;
        return 1;
    } DRIVER_CATCH("mfInitGLContext")
}

// 0x2005f020: extension probe and feature/hardware-effector gating.
// Preserves the copy-paste diagnostic at GL_NV_texture_rectangle.
int OGLRenderer::OpenGLDetectExtensionsAndHardwareEffectorModes() {
    g_texture_upload_pixel_format = 0x1908;
    g_nNvidia_var_fence_count = 0;
    if (!g_cvar_gl_UseExtensions.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "\n*** IGNORING OPENGL EXTENSIONS ***\n");
        return 0;
    }

    g_pEngine_import->methods->log(g_pEngine_import, 4, "\n...Check OpenGL extensions\n");
    OpenGLResolveCoreAndExtensionFunctions(1);

    if (!g_bHasExtGL_ARB_texture_compression) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_ARB_texture_compression not found\n");
    } else if (g_cvar_GL_ARB_texture_compression.integer_value && g_cvar_r_CompressTextures.integer_value) {
        ((GlGetIntegerv)g_pfnActive_LogGlGetIntegerv)(0x86a2, &compressed_texture_format_count);
        compressed_texture_formats = (uint*)malloc(compressed_texture_format_count * sizeof(uint));
        ((GlGetIntegerv)g_pfnActive_LogGlGetIntegerv)(0x86a3, (int*)compressed_texture_formats);
        feature_flags |= 0x40;
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_ARB_texture_compression\n");
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_ARB_texture_compression\n");
    }

    if (!g_bHasExtWGL_EXT_swap_control) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...WGL_EXT_swap_control not found\n");
    } else if (g_cvar_GL_EXT_swapcontrol.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using WGL_EXT_swap_control\n");
    } else {
        g_pfnActive_LogWglSwapIntervalEXT = 0;
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring WGL_EXT_swap_control\n");
    }

    if (!g_bHasExtWGL_3DFX_gamma_control) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...WGL_3DFX_gamma_control not found\n");
    } else if (g_cvar_GL_3DFX_gamma_control.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using WGL_3DFX_gamma_control\n");
    } else {
        g_pfnActive_LogWglGetDeviceGammaRamp3DFX = 0;
        g_pfnActive_LogWglSetDeviceGammaRamp3DFX = 0;
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring WGL_3DFX_gamma_control\n");
    }

    if (!g_bHasExtWGL_ARB_pbuffer) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...WGL_ARB_pbuffer not found\n");
    } else if (g_cvar_GL_ARB_pbuffer.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using WGL_ARB_pbuffer\n");
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring WGL_ARB_pbuffer\n");
    }

    if (!g_bHasExtWGL_ARB_pixel_format) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...WGL_ARB_pixel_format not found\n");
    } else if (g_cvar_GL_ARB_pixel_format.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using WGL_ARB_pixel_format\n");
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring WGL_ARB_pixel_format\n");
    }

    if (!g_bHasExtGL_SGIX_depth_texture) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_SGIX_depth_texture not found\n");
    } else if (g_cvar_GL_SGIX_depth_texture.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_SGIX_depth_texture\n");
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_SGIX_depth_texture\n");
    }

    if (!g_bHasExtGL_SGIX_shadow) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_SGIX_shadow not found\n");
    } else if (g_cvar_GL_SGIX_shadow.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_SGIX_shadow\n");
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_SGIX_shadow\n");
    }

    if (!g_bHasExtGL_ARB_multitexture) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_ARB_multitexture not support\n");
    } else if (g_cvar_r_UseMultitexture.integer_value && g_cvar_GL_ARB_multitexture.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_ARB_multitexture\n");
        feature_flags |= 1;
        ((GlGetIntegerv)g_pfnActive_LogGlGetIntegerv)(0x84e2, &gl_max_texture_units);
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_ARB_multitexture\n");
    }
    if (!(feature_flags & 1)) {
        g_pfnActive_LogGlActiveTextureARB = 0;
        g_pfnActive_LogGlClientActiveTextureARB = 0;
        g_pfnActive_LogGlMultiTexCoord2fARB = 0;
        g_pfnActive_LogGlMultiTexCoord2fvARB = 0;
        gl_max_texture_units = 0;
    }

    if (!g_bHasExtGL_NV_texgen_reflection) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_texgen_reflection not found\n");
    } else if (g_cvar_GL_NV_texgen_reflection.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_texgen_reflection\n");
        feature_flags |= 0x2000;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_texgen_reflection\n");
    }

    if (!g_bHasExtGL_NV_texgen_emboss) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_texgen_emboss not found\n");
    } else if (g_cvar_GL_NV_texgen_emboss.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_texgen_emboss\n");
        feature_flags |= 0x4000;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_texgen_emboss\n");
    }

    if (!g_bHasExtGL_EXT_separate_specular_color) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_separate_specular_color not found\n");
    } else if (g_cvar_GL_EXT_separate_specular_color.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_separate_specular_color\n");
        ((GlLightModeli)g_pfnActive_LogGlLightModeli)(0x81f8, 0x81fa);
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_separate_specular_color\n");
    }

    if (!g_bHasExtGL_NV_texture_env_combine4) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_texture_env_combine4 not found\n");
    } else if (g_cvar_GL_NV_texture_env_combine4.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_texture_env_combine4\n");
        if (feature_flags & 1)
            feature_flags |= 0x1000;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_texture_env_combine4\n");
    }

    if (!g_bHasExtGL_NV_vertex_array_range) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_vertex_array_range not found\n");
    } else if (g_cvar_GL_NV_vertex_array_range.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_vertex_array_range\n");
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_vertex_array_range\n");
        g_pfnActive_LogWglAllocateMemoryNV = 0;
        g_pfnActive_LogGlVertexArrayRangeNV = 0;
        g_pfnActive_LogWglFreeMemoryNV = 0;
    }

    if (!g_bHasExtGL_NV_fence) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_fence not found\n");
    } else if (g_cvar_GL_NV_fence.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_fence\n");
        if (g_pfnActive_LogGlVertexArrayRangeNV)
            g_nNvidia_var_fence_count = 16;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_fence\n");
    }

    if (!g_bHasExtGL_EXT_compiled_vertex_array) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_compiled_vertex_array not found.\n");
    } else if (g_cvar_GL_EXT_Compiled_Vertex_Array.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_compiled_vertex_array.\n");
    } else {
        g_pfnActive_LogGlLockArraysEXT = 0;
        g_pfnActive_LogGlUnlockArraysEXT = 0;
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_compiled_vertex_array.\n");
    }

    if (!g_bHasExtGL_EXT_texture_env_add) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_texture_env_add not found.\n");
    } else if (g_cvar_GL_EXT_texture_env_add.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_texture_env_add.\n");
        feature_flags |= 0x20;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_texture_env_add.\n");
    }

    if (!g_bHasExtGL_EXT_texture_filter_anisotropic) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_texture_filter_anisotropic not found.\n");
    } else if (g_cvar_GL_EXT_texture_filter_anisotropic.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_texture_filter_anisotropic.\n");
        feature_flags |= 0x100;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_texture_filter_anisotropic.\n");
    }

    if (!g_bHasExtGL_EXT_bgra) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_bgra not found.\n");
    } else if (g_cvar_GL_EXT_bgra.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_bgra.\n");
        g_texture_upload_pixel_format = 0x80e1;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_bgra.\n");
    }

    if (!g_bHasExtGL_EXT_secondary_color) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_secondary_color not found.\n");
    } else if (g_cvar_GL_EXT_secondary_color.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_secondary_color.\n");
        feature_flags |= 0x800;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_secondary_color.\n");
    }

    if (!g_bHasExtGL_EXT_paletted_texture) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_paletted_texture not found.\n");
    } else if (g_cvar_GL_EXT_paletted_texture.integer_value && g_cvar_r_PalettedTextures.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_paletted_texture.\n");
        feature_flags |= 0x8;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_paletted_texture.\n");
    }

    if (!g_bHasExtGL_NV_register_combiners) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_register_combiners not found.\n");
    } else if (g_cvar_GL_NV_register_combiners.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_register_combiners.\n");
        feature_flags |= 0x200000;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_register_combiners.\n");
    }

    if (!g_bHasExtGL_NV_vertex_program) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_vertex_program not found.\n");
    } else if (g_cvar_GL_NV_vertex_program.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_vertex_program.\n");
        feature_flags |= 0x100000;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_vertex_program.\n");
    }

    if (!g_bHasExtGL_NV_texture_shader) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_texture_shader not found.\n");
    } else if (g_cvar_GL_NV_texture_shader.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_texture_shader.\n");
        feature_flags |= 0x800000;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_texture_shader.\n");
    }

    if (!g_bHasExtGL_NV_texture_rectangle) {
        // Original copy-paste bug: logs GL_NV_vertex_program not found.
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_NV_vertex_program not found.\n");
    } else if (g_cvar_GL_NV_texture_rectangle.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_NV_texture_rectangle.\n");
        feature_flags |= 0x1000000;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_NV_texture_rectangle.\n");
    }

    if (!g_bHasExtGL_EXT_texture_cube_map) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...GL_EXT_texture_cube_map not found.\n");
    } else if (g_cvar_GL_EXT_texture_cube_map.integer_value) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...using GL_EXT_texture_cube_map.\n");
        feature_flags |= 0x400;
    } else {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "  ...ignoring GL_EXT_texture_cube_map.\n");
    }

    if (g_cvar_r_UseBumpmap.integer_value && (feature_flags & 1) &&
        (feature_flags & 0x200000) && (feature_flags & 0x400)) {
        feature_flags |= 0x2;
    } else {
        feature_flags &= ~0x6;
    }

    if ((feature_flags & 0x100000) && (feature_flags & 0x200000)) {
        if (!(feature_flags & 0x800000))
            feature_flags |= 0x10000;
        else
            feature_flags |= 0x20000;
    }

    g_pEngine_import->methods->log(g_pEngine_import, 4, "\n");
    return 1;
}

// 0x2007a0f0: mfPrintFormat. The last flag has no separating space in the DLL.
void OGLRenderer::LogWindowsPixelFormat(void* dc, int format) {
    try {
        char flags[1024] = "";
        WinPixelFormat pfd;
        if (windows_display.driver_kind)
            ((WglDescribePixelFormat)g_pfnActive_LogWglDescribePixelFormat)(dc, format, sizeof(pfd), &pfd);
        else
            DescribePixelFormat(dc, format, sizeof(pfd), &pfd);

        if (pfd.flags & 0x0004) strcat(flags, " PFD_DRAW_TO_WINDOW");
        if (pfd.flags & 0x0008) strcat(flags, " PFD_DRAW_TO_BITMAP");
        if (pfd.flags & 0x0010) strcat(flags, " PFD_SUPPORT_GDI");
        if (pfd.flags & 0x0020) strcat(flags, " PFD_SUPPORT_OPENGL");
        if (pfd.flags & 0x1000) strcat(flags, " PFD_GENERIC_ACCELERATED");
        if (pfd.flags & 0x0040) strcat(flags, " PFD_GENERIC_FORMAT");
        if (pfd.flags & 0x0080) strcat(flags, " PFD_NEED_PALETTE");
        if (pfd.flags & 0x0100) strcat(flags, " PFD_NEED_SYSTEM_PALETTE");
        if (pfd.flags & 0x0001) strcat(flags, " PFD_DOUBLEBUFFER");
        if (pfd.flags & 0x0002) strcat(flags, " PFD_STEREO");
        if (pfd.flags & 0x0800) strcat(flags, "PFD_SWAP_LAYER_BUFFERS");

        g_pEngine_import->methods->log(g_pEngine_import, 4, "Pixel format: %i...\n", format);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "   Flags: %s\n", flags);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "   Pixel Type: %i\n", pfd.type);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "   Bits: Color=%i R=%i G=%i B=%i A=%i\n",
                                      pfd.color, pfd.red, pfd.green, pfd.blue, pfd.alpha);
        g_pEngine_import->methods->log(g_pEngine_import, 4, "   Bits: Accum=%i Depth=%i Stencil=%i\n",
                                      pfd.accum, pfd.depth, pfd.stencil);
    } DRIVER_CATCH("mfPrintFormat")
}
