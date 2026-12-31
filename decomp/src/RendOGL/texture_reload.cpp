#include "ogl_bind.h"
#include "ogl_lightmap.h"

extern "C" {
extern int g_nSaved_texture_registry_count; // 0x20542890
extern int DAT_204b8e8c;                    // 0x204b8e8c
extern char DAT_2021469c[];                 // 0x2021469c
extern int DAT_20552e74;                    // 0x20552e74
void* __cdecl memset(void*, int, size_t);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(memset, strcpy)
}

void OGLRenderer::ReloadTextureRegistryAfterContextReset() {
    try {
        char names[4096][64];
        int formats[4096];
        uint flags[4096];
        uint ids[4096];
        int count = g_nSaved_texture_registry_count;
        if (!count) return;
        memset(names, 0, sizeof(names));
        for (int i = 0; i < count; ++i) {
            OGLTextureInfo* tex = g_ppTexture_registry_items[i];
            if (tex) {
                strcpy(names[i], tex->normalized_name);
                flags[i] = tex->flags & ~0x20u;
                ids[i] = tex->texture_handle;
                formats[i] = tex->variant_key;
            }
        }
        g_nTexture_registry_count = 0;
        for (i = 0; i < count; ++i) {
            if (names[i][0]) {
                if (flags[i] & 0x2000) {
                    LoadIndexedTextureFromArchive(names[i], flags[i], formats[i], ids[i], i);
                } else if (!(flags[i] & 0x1000)) {
                    LoadTextureFromArchiveOrImage(names[i], flags[i], formats[i], ids[i], i, 0);
                } else {
                    OGLTextureInfo* tex = g_ppTexture_registry_items[i];
                    strcpy(tex->short_name, names[i]);
                    strcpy(tex->normalized_name, names[i]);
                    strcpy(tex->path_part, DAT_2021469c);
                    tex->flags = 0x1000;
                    tex->texture_handle = ids[i];
                    tex->state = 1;
                    tex->registry_index = i;
                }
            }
        }
        int saved_lm = g_nLightmap_texture_count;
        g_pLightmap_manager->InitializePbuffer((int)g_pBsp_world);
        int block_size = DAT_204b8e8c * 0x4000;
        for (i = 0; i < count && g_pBsp_world && g_nLightmap_texture_count < g_pBsp_world->static_lightmap_count; ++i) {
            if (names[i][0] && (flags[i] & 0x1000)) {
                BindTexture2DImpl(this, g_nLightmap_texture_count + 0x1100);
                glTexParameterf(0xde1, 0x2801, 0x2601);
                glTexParameterf(0xde1, 0x2800, 0x2601);
                glTexParameteri(0xde1, 0x2802, 0x2900);
                glTexParameteri(0xde1, 0x2803, 0x2900);
                glTexImage2D(0xde1, 0, 0x8051, 128, 128, 0, 0x1908, 0x1401,
                    g_pBsp_world->static_lightmap_rgba + g_nLightmap_texture_count * block_size);
                ++g_nLightmap_texture_count;
            }
        }
        g_pLightmap_manager->DisableSecondTextureUnit();
        g_nLightmap_texture_count = saved_lm;
        g_nSaved_texture_registry_count = 0;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngine_import->methods->unwind(g_pEngine_import, "%s at line %i",
            "CRender3DOpenGL::mfRestoreTextures", DAT_20552e74);
        throw;
    }
}
