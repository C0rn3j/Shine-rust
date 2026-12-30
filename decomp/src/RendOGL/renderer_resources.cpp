#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_effector.h"

extern "C" {
extern int g_nSaved_texture_registry_count;
extern int g_nSpecial_non_gl_mode;
extern uint g_adwFreeResZeroBlock[0x1c0];
extern int g_nFreeRes_205427a8;
extern int g_nFreeRes_2054288c;
extern int* g_pFreeRes_20542888;
void __cdecl FreeProcedurePixelsIfNonNull(void*);
void __cdecl DestroyModelRegistry();
void __cdecl DestroyGlobalProcedureRegistry();
void __cdecl ClearVertexProgramRegistry();
void __cdecl ClearPixelShaderRegistry();
void __cdecl ClearEffectorRegistry();
void __cdecl DeleteReservedTextureHandles();
void __cdecl ClearProcedureRegistryTexturePointers();
void __cdecl ClearResourceFileCache();
void* __cdecl memset(void*, int, size_t);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(memset, strcpy)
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

struct OGLRendererCR : OGLRenderer {
    void ReleaseTextureRegistryResourcesM();
    void CleanupRendererObjects_20044f90();
};

// 0x2007c460: OGLRenderer::ClearRendererResources
void OGLRenderer::ClearRendererResources(uint flags) {
    try {
        sentinel_430c = -1;
        sentinel_4314 = -1;
        g_nSaved_texture_registry_count = g_nTexture_registry_count;
        g_nFreeRes_205427a8 = 0;
        memset(g_adwFreeResZeroBlock, 0, sizeof(g_adwFreeResZeroBlock));
        if (flags & 1) {
            DestroyModelRegistry();
            DestroyGlobalProcedureRegistry();
            ClearVertexProgramRegistry();
            ClearPixelShaderRegistry();
            ClearEffectorRegistry();
            DeleteReservedTextureHandles();
            g_nFreeRes_2054288c = 0;
        } else {
            ClearProcedureRegistryTexturePointers();
        }
        ((OGLRendererCR*)this)->ReleaseTextureRegistryResourcesM();
        if (flags & 2) ReloadRegisteredTexturesAndEffectors();
        if (flags & 1) ((OGLRendererCR*)this)->CleanupRendererObjects_20044f90();
        *g_pFreeRes_20542888 = 0;
        ClearResourceFileCache();
    } OGL_CATCH("CRender3DOpenGL::mfFreeResources")
}
