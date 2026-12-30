#include "ogl_types.h"

struct OGLDriverImports {
    void* reserved[15];
    void (__cdecl *log)(void*, int, const char*, ...);
    void (__cdecl *fatal)(void*, const char*, ...);
    void (__cdecl *unwind)(void*, const char*, ...);
};

struct OGLDriverEngine {
    OGLDriverImports* methods;
};

struct OGLRenderer {
    uchar before_log[0x4354];
    struct _iobuf* opengl_log_file;
    uchar before_modules[0x60];
    char driver_path[80];
    void* gl_library;
    void* gdi_library;
    uchar context[0x68];
    int libraries_loaded;

    int UnloadOpenGLLibrariesAndClearFunctions();
    int LoadOpenGLDriverLibraries();
    void CopyRendererSelectionString(const char* src);
    bool OpenGLHasExtensionSubstring(const char* name);
    void OpenGLResolveFunctionPointer(void** slot, const char* name, const char* group,
                                      uchar* available, int reload);
    void OpenGLResolveCoreAndExtensionFunctions(int reload);
};

extern "C" {
__declspec(dllimport) int __stdcall FreeLibrary(void*);
__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) void* __stdcall GetProcAddress(void*, const char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) int __cdecl vfprintf(struct _iobuf*, const char*, char*);
char* __cdecl strcpy(char*, const char*);
extern char* g_nRenderer_selection;
extern OGLDriverEngine* g_pEngine_import;
extern void (__cdecl *g_pfnSet_cvar_string)(const char*, const char*);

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
extern "C" const char* __stdcall GetOpenGLErrorString(uint error) {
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
extern "C" char* GetRendererSelectionPtr() {
    return g_nRenderer_selection;
}

// 0x2005ae70
void OGLRenderer::CopyRendererSelectionString(const char* src) {
    strcpy(g_nRenderer_selection, src);
}

// VC6 emits two catch handlers after each protected routine. The first
// throws a char* by value; the second logs the frame and rethrows.
#define DRIVER_CATCH(frame) \
    catch (char* message) { throw message; } \
    catch (...) { \
        g_pEngine_import->methods->unwind(g_pEngine_import, "%s", "CRender3DOpenGL::" frame); \
        throw; \
    }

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
