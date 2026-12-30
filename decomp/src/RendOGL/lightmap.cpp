#include "ogl_texture.h"
#include "ogl_tagged_new.h"
#include "ogl_calls.h"
#include "ogl_pbuffer.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl strncmp(const char*, const char*, uint);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
extern char DAT_2021469c[];
extern uchar g_bHasExtWGL_ARB_pbuffer, g_bHasExtWGL_ARB_pixel_format;
extern int g_nRender_frame_counter;
OGLTextureInfo* g_aLightmap_texture_records[512];
int g_nLightmap_texture_count, DAT_204b8e8c;
static OGLWindowsPbuffer* g_pLightmap_pbuffer;
uint g_dwLightmap_base_gl_tex_id;
}

OGLTextureInfo* CLightOGL::FindOrCreateLightTextureImage(char* name, int width, int height,
                                                        uint handle) {
    for (int i = 0; i < g_nTexture_registry_count; ++i) {
        if (g_ppTexture_registry_items[i] &&
            !_stricmp(name, g_ppTexture_registry_items[i]->normalized_name)) {
            if (g_ppTexture_registry_items[i]->state) return g_ppTexture_registry_items[i];
            break;
        }
    }
    int index;
    for (index = 0; index < g_nTexture_registry_count; ++index)
        if (!g_ppTexture_registry_items[index] || !g_ppTexture_registry_items[index]->state) break;
    if (index == 4096)
        g_pEngine_import->methods->fatal(g_pEngine_import, "CLight::mfBuildTexImage: too many textures");
    if (!g_ppTexture_registry_items[index])
        g_ppTexture_registry_items[index] = new ("new STexPic") OGLTextureInfo;
    OGLTextureInfo* texture = g_ppTexture_registry_items[index];
    memset(texture, 0, sizeof(*texture));
    strcpy(texture->short_name, name);
    strcpy(texture->normalized_name, name);
    strcpy(texture->path_part, DAT_2021469c);
    texture->registry_index = index;
    if (!strncmp("$lightmap", texture->short_name, 9)) texture->flags = 0x1000;
    texture->state = 1;
    texture->texture_handle = handle;
    texture->height = texture->source_height = height;
    texture->width = texture->source_width = width;
    texture->payload_format = 3;
    if (index == g_nTexture_registry_count) ++g_nTexture_registry_count;
    return texture;
}

void CLightOGL::UploadBlock(uchar* pixels) {
    char name[32];
    uint handle = g_nLightmap_texture_count + g_dwLightmap_base_gl_tex_id;
    BindGlobalTexture2DCached(handle);
    glTexParameterf(0xde1, 0x2801, 0x2601);
    glTexParameterf(0xde1, 0x2800, 0x2601);
    glTexParameteri(0xde1, 0x2802, 0x2900);
    glTexParameteri(0xde1, 0x2803, 0x2900);
    glTexImage2D(0xde1, 0, 0x8051, 128, 128, 0, 0x1908, 0x1401, pixels);
    sprintf(name, "$lightmap%d", g_nLightmap_texture_count);
    OGLTextureInfo* texture = FindOrCreateLightTextureImage(name, 128, 128, handle);
    g_aLightmap_texture_records[g_nLightmap_texture_count] = texture;
    texture->cache_index = g_nLightmap_texture_count;
    if (++g_nLightmap_texture_count == 512)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CLightOGL::mfUploadBlock() - MAX_LIGHTSURFS exceeded\n");
}

void CLightOGL::InitializePbuffer(int unused) {
    if (!g_pLightmap_pbuffer && g_bHasExtWGL_ARB_pbuffer && g_bHasExtWGL_ARB_pixel_format) {
        g_pLightmap_pbuffer = new OGLWindowsPbuffer(128, 128, 1);
        if (!g_pLightmap_pbuffer->CreateWindowsPbufferResources(0)) {
            delete g_pLightmap_pbuffer;
            g_pLightmap_pbuffer = 0;
        }
    }
    if (g_pLightmap_pbuffer) g_pLightmap_pbuffer->RecreateLostWindowsPbuffer();
    g_nRender_frame_counter = 1;
    SetSecondTextureUnitEnabled(1);
    SelectGlobalTextureUnitCached(1);
    if (!g_dwLightmap_base_gl_tex_id) g_dwLightmap_base_gl_tex_id = 0x1100;
    g_nLightmap_texture_count = 0;
    DAT_204b8e8c = 4;
}
