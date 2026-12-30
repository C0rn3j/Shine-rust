#include "ogl_image.h"
#include "ogl_texture.h"

extern "C" {
extern char* g_szAlt_textures_resource_path;
extern char* g_apImage_extensions[];
extern OGLRenderer* g_pRenderer;
OGLImage* __cdecl LoadImageFromFilePath(const char*);
OGLTextureInfo* __cdecl CreateTextureFromImageObject(OGLImage*, char*, const char*, uint, int, int);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
#pragma intrinsic(strcpy, strcat)

// 0x200802f0: LoadTextureByTryingImageExtensions
OGLTextureInfo* __cdecl LoadTextureByTryingImageExtensions(char* name, uint flags, int param, int extra) {
    char base[128], path[128];
    g_pEngine_filesystem->ResolvePath(name, g_szAlt_textures_resource_path, base);
    for (int i = 0; g_apImage_extensions[i]; ++i) {
        strcpy(path, base);
        strcat(path, g_apImage_extensions[i]);
        OGLImage* img = LoadImageFromFilePath(path);
        if (!img) continue;
        if (g_nImage_load_failed_flag || img->format == 0) {
            delete img;
            continue;
        }
        if (!(g_pRenderer->feature_flags & 0x40) && !(flags & 0x400) &&
            (img->format == 9 || img->format == 10 || img->format == 11)) {
            delete img;
            continue;
        }
        OGLTextureInfo* tex = CreateTextureFromImageObject(img, name, "AllImages", flags, param, extra);
        delete img;
        if (tex) return tex;
    }
    return 0;
}
}
