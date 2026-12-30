#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_effector.h"

extern "C" {
extern int g_nSaved_texture_registry_count;
extern int g_nSpecial_non_gl_mode;
void __cdecl FreeProcedurePixelsIfNonNull(void*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
}

void OGLRenderer::ReloadRegisteredTexturesAndEffectors() {
    try {
        char names[4096][64];
        uint ids[4096];
        uint flags[4096];
        int formats[4096];
        int count = g_nSaved_texture_registry_count;
        if (!count) return;
        for (int i = 0; i < count; ++i) {
            OGLTextureInfo* tex = g_ppTexture_registry_items[i];
            if (!tex) {
                flags[i] = 0;
                ids[i] = 0;
                formats[i] = 0;
                names[i][0] = 0;
            } else {
                strcpy(names[i], tex->normalized_name);
                flags[i] = tex->flags;
                ids[i] = tex->texture_handle;
                formats[i] = tex->variant_key;
            }
        }
        g_nTexture_registry_count = 0;
        for (i = 0; i < count; ++i) {
            if (flags[i] & 0x4000) {
                if (!(flags[i] & 0x2000))
                    LoadTextureFromArchiveOrImage(names[i], flags[i], formats[i], ids[i], i, 0);
                else
                    LoadIndexedTextureFromArchive(names[i], flags[i], formats[i], ids[i], i);
            }
        }
        g_Effector_manager.EffectorsInitializeDefaultsAndSystemScripts();
    } OGL_CATCH("CRender3DOpenGL::mfBuildDefault")
}

extern "C" void __cdecl ReleaseTextureRegistryResources() {
    try {
        g_ppMemory_allocator->Slot10();
        for (int i = 0; i < g_nTexture_registry_count; ++i) {
            OGLTextureInfo* tex = g_ppTexture_registry_items[i];
            if (!tex) continue;
            if (!tex->state) {
                tex->normalized_name[0] = 0;
                continue;
            }
            if (!g_nSpecial_non_gl_mode)
                glDeleteTextures(1, &tex->texture_handle);
            if (g_ppTexture_registry_items[i]->palette_rgba) {
                FreeProcedurePixelsIfNonNull(g_ppTexture_registry_items[i]->palette_rgba);
                g_ppTexture_registry_items[i]->palette_rgba = 0;
            }
            if (g_ppTexture_registry_items[i]->indexed_pixels) {
                FreeProcedurePixelsIfNonNull(g_ppTexture_registry_items[i]->indexed_pixels);
                g_ppTexture_registry_items[i]->indexed_pixels = 0;
            }
            if (g_ppTexture_registry_items[i]->palette_lookup) {
                FreeProcedurePixelsIfNonNull(g_ppTexture_registry_items[i]->palette_lookup);
                g_ppTexture_registry_items[i]->palette_lookup = 0;
            }
            if (g_ppTexture_registry_items[i]->mipmap_palette) {
                FreeProcedurePixelsIfNonNull(g_ppTexture_registry_items[i]->mipmap_palette);
                g_ppTexture_registry_items[i]->mipmap_palette = 0;
            }
            if (g_ppTexture_registry_items[i]->alpha_bytes) {
                FreeProcedurePixelsIfNonNull(g_ppTexture_registry_items[i]->alpha_bytes);
                g_ppTexture_registry_items[i]->alpha_bytes = 0;
            }
            g_ppTexture_registry_items[i]->state = 0;
        }
        g_nTexture_registry_count = 0;
    } OGL_CATCH("CRender3DOpenGL::mfFreeTextures")
}
