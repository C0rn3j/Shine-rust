#include "ogl_bsp_load.h"

extern "C" {
uchar g_abLightmap_atlas_rgba_scratch[128 * 128 * 4];
}

void OGLBspModel::LoadBspLightStyles() {
    struct DiskStyle { int index, destination[2], size[2], offset; };
    uint size = g_pModel_resource->LoadResourceEntryByName("SLStyles");
    if (!size) return;
    if (size % sizeof(DiskStyle))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadLightStyles: funny data size in resource <%s>", name);
    DiskStyle* src = (DiskStyle*)g_pModel_resource->GetCachedResourceEntryBufferByName("SLStyles");
    int count = size / sizeof(DiskStyle);
    size = g_pModel_resource->LoadResourceEntryByName("SLStyleData");
    if (!size) return;
    void* data = g_pModel_resource->GetCachedResourceEntryBufferByName("SLStyleData");
    AllocateBspArray(light_styles, count);
    AllocateBspArray(light_style_data, size);
    memcpy(light_style_data.data, data, size);
    for (int i = 0; i < count; ++i, ++src) {
        OGLSurfaceStyle* style = &light_styles[i];
        style->index = g_pfnLittle_long(src->index);
        style->samples = &light_style_data[g_pfnLittle_long(src->offset)];
        style->rgb[0] = style->rgb[1] = style->rgb[2] = 0;
        for (int j = 0; j < 2; ++j) {
            style->destination[j] = g_pfnLittle_long(src->destination[j]);
            style->size[j] = g_pfnLittle_long(src->size[j]);
        }
        if (g_nScript_color_bgr_swap) {
            uchar* pixel = style->samples;
            int pixels = style->size[0] * style->size[1];
            for (j = 0; j < pixels; ++j, pixel += 3) {
                uchar red = pixel[0];
                pixel[0] = pixel[2];
                pixel[2] = red;
            }
        }
    }

    memset(g_anLightmap_atlas_skyline, 0, sizeof(g_anLightmap_atlas_skyline));
    int first = 0;
    for (i = 0; i < count; ++i) {
        OGLSurfaceStyle* style = &light_styles[i];
        int width = style->size[0], height = style->size[1];
        int x, y;
        if (!AllocateLightmapAtlasRectangle(width, height, &x, &y)) {
            int page = g_nLightmap_texture_count;
            g_pLightmap_manager->UploadBlock(g_abLightmap_atlas_rgba_scratch);
            for (int j = first; j < i; ++j)
                light_styles[j].atlas = g_aLightmap_texture_records[page];
            first = i;
            memset(g_anLightmap_atlas_skyline, 0, sizeof(g_anLightmap_atlas_skyline));
            if (!AllocateLightmapAtlasRectangle(width, height, &x, &y))
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "Lightmap allocation failed (%d x %d) for style %d", width, height, style->index);
        }
        style->atlas_x = x;
        style->atlas_y = y;
        uchar* input = style->samples;
        uchar* row = g_abLightmap_atlas_rgba_scratch + (y * 128 + x) * 4;
        for (int j = 0; j < height; ++j, row += 512) {
            uchar* pixel = row;
            for (int k = 0; k < width; ++k, pixel += 4, input += 3) {
                pixel[0] = input[0];
                pixel[1] = input[1];
                pixel[2] = input[2];
                pixel[3] = 255;
            }
        }
    }
    if (i > first) {
        int page = g_nLightmap_texture_count;
        g_pLightmap_manager->UploadBlock(g_abLightmap_atlas_rgba_scratch);
        for (int j = first; j < i; ++j)
            light_styles[j].atlas = g_aLightmap_texture_records[page];
    }
}
