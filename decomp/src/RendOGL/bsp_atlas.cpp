#include "ogl_lightmap.h"

extern "C" {
int g_anLightmap_atlas_skyline[128];

int __cdecl AllocateLightmapAtlasRectangle(int width, int height, int* x, int* y) {
    int best = 128;
    for (int i = 0; i <= 128 - width; ++i) {
        int top = 0;
        for (int j = 0; j < width; ++j) {
            if (g_anLightmap_atlas_skyline[i+j] >= best) break;
            if (g_anLightmap_atlas_skyline[i+j] > top)
                top = g_anLightmap_atlas_skyline[i+j];
        }
        if (j == width) {
            *x = i;
            *y = best = top;
        }
    }
    if (best + height > 128) return 0;
    for (i = 0; i < width; ++i)
        g_anLightmap_atlas_skyline[*x+i] = best + height;
    return 1;
}
}

void OGLBspModel::UploadBspStaticLightmaps() {
    try {
        if (!static_lightmap_rgba) return;
        int block_size = 128 * 128 * 4;
        g_pEngine_import->methods->log(g_pEngine_import, 5,
            "\n  Upload static lightmaps (%i lightmaps)...\n", static_lightmap_count);
        g_pLightmap_manager->InitializePbuffer((int)this);
        for (int i = 0; i < static_lightmap_count; ++i)
            g_pLightmap_manager->UploadBlock(static_lightmap_rgba + i * block_size);
        g_pLightmap_manager->DisableSecondTextureUnit();
    } OGL_CATCH("CModelBsp::mfBuildLightmaps")
}
