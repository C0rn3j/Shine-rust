#include "ogl_renderer.h"

struct FindDataA {
    uint attrib;
    uint time_create;
    uint time_access;
    uint time_write;
    uint size;
    char name[260];
};

struct EffectorManagerStub {
    void EffectorsInitialize();
};

extern "C" {
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
#pragma intrinsic(strcpy, strcat)
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, uint);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) long __cdecl _findfirst(const char*, FindDataA*);
__declspec(dllimport) int __cdecl _findnext(long, FindDataA*);
__declspec(dllimport) int __cdecl _findclose(long);

extern int g_nFullscreenSuspended;
extern int g_nSpecial_non_gl_mode;
extern int g_nMax_texture_size;
extern char* g_nRenderer_selection;
extern EffectorManagerStub g_Effector_manager;
extern uchar ScaleByteNormal[32896];
extern uchar ScaleByteBrighten[32896];
}

void CopyPathBeforeExtensionLikeDot(const char* src, char* dst);

#define PYR(n) ((n)*((n+1))/2)
#define OVERBRIGHT 1.4f

static inline int MaxInt(int a, int b) { return a > b ? a : b; }
static inline float MinFloat(float a, float b) { return a < b ? a : b; }

struct OGLWindowOpenRenderer : OGLRenderer {
    int InitializeWindowsOpenGLRenderer(const char* title);
    int InitializeRendererWithDriverFallback(char* title);
};

int OGLWindowOpenRenderer::InitializeRendererWithDriverFallback(char* title) {
    try {
        g_nFullscreenSuspended = 0;
        if (g_nSpecial_non_gl_mode) {
            g_nMax_texture_size = 256;
            g_pEngine_import->methods->log(g_pEngine_import, 4, "\nInitializing Effectors...\n");
            g_Effector_manager.EffectorsInitialize();
            return 1;
        }

        g_pEngine_import->methods->log(g_pEngine_import, 4, "OpenGL driver is opening...\n");
        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "\nShine OpenGL driver version %4.2f (%s <%s>).\n", 3.0, "Nov 16 2001", "16:09:01");
        strcpy((char*)this + 0x4420, title);

        for (int A = 0; A < 256; A++) {
            for (int B = 0; B <= A; B++) {
                float F = (float)B / MaxInt(A, 1);
                ScaleByteNormal[PYR(A) + B] = (uchar)(255.f * F);
                ScaleByteBrighten[PYR(A) + B] = (uchar)(255.f * MinFloat(1.f, (OVERBRIGHT) * F - (OVERBRIGHT - 1.0f) * F * F * F * F * F * F));
            }
        }

        int use_default = 0;
        int auto_mode = 0;
        char sub[64];
        FindDataA fd;
        char stem[128];
        int i = 0;
        while (g_nRenderer_selection[i] != '.' && g_nRenderer_selection[i] != '\0')
            i++;
        if (g_nRenderer_selection[i] == '\0') {
            use_default = 1;
        } else {
            strcpy(sub, &g_nRenderer_selection[i + 1]);
            if (sub[0] == '\0') {
                use_default = 1;
            } else if (!_strnicmp(sub, "auto", 4) || !_stricmp(sub, "Default")) {
                use_default = 1;
                auto_mode = 1;
            }
        }

        overbright_bits = 0;
        for (;;) {
            if (use_default)
                strcpy(g_nRenderer_selection, "RendOGL.Opengl32");
            if (auto_mode)
                break;
            if (InitializeWindowsOpenGLRenderer(title))
                return 1;
            if (use_default) {
                strcpy(g_nRenderer_selection, "RendOGL.3dfxOGL");
                if (InitializeWindowsOpenGLRenderer(title))
                    return 1;
                strcpy(g_nRenderer_selection, "RendOGL.3dfxVGL");
                return InitializeWindowsOpenGLRenderer(title);
            }
            use_default = 1;
        }
        if (use_default && InitializeWindowsOpenGLRenderer(title))
            return 1;
        strcpy(g_nRenderer_selection, "RendOGL.3dfxOGL");
        if (InitializeWindowsOpenGLRenderer(title))
            return 1;
        strcpy(g_nRenderer_selection, "RendOGL.3dfxVGL");
        if (InitializeWindowsOpenGLRenderer(title))
            return 1;

        long handle = _findfirst("*.dll", &fd);
        if (handle != -1) {
            do {
                if (!(fd.attrib & 0x10) && fd.name[0] != '.') {
                    strcpy(g_nRenderer_selection, "RendOGL.");
                    CopyPathBeforeExtensionLikeDot(fd.name, stem);
                    strcat(g_nRenderer_selection, stem);
                    if (InitializeWindowsOpenGLRenderer(title)) {
                        _findclose(handle);
                        return 1;
                    }
                }
            } while (_findnext(handle, &fd) != -1);
            _findclose(handle);
        }
        return 0;
    } OGL_CATCH("CRender3DOpenGL::mfOpen")
}
