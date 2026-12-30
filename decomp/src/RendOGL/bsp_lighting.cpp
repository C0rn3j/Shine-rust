#include "ogl_bsp_load.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
__declspec(dllimport) double __cdecl floor(double);
}

void OGLBspModel::LoadAndConvertBspStaticLightmaps() {
    const int pixels = 128 * 128;
    uchar block[pixels * 4];
    int size = g_pModel_resource->LoadResourceEntryByName("SLighting");
    if (!size || g_nLightmap_build_mode) {
        static_lightmap_rgba = 0;
        return;
    }
    uchar* src = (uchar*)g_pModel_resource->GetCachedResourceEntryBufferByName("SLighting");
    static_lightmap_rgb_size = size;
    static_lightmap_count = size / (pixels * 3);
    float brightest = 0;
    int bytes = static_lightmap_count * pixels * 4;
    static_lightmap_rgba = !bytes ? 0 : (uchar*)g_ppMemory_allocator->allocate(bytes, "malloc");
    if (!g_cvar_r_VertexLight.integer_value) {
        for (int i = 0; i < static_lightmap_count; ++i) {
            if (g_cvar_r_LightMap.integer_value == 2) {
                for (int j = 0; j < pixels; src += 3, ++j) {
                    float value = (float)(src[1] * 0.685 + src[2] * 0.063 + src[0] * 0.33);
                    if (value > 255) value = 1;
                    else value = (float)(1.0 / value);
                    if (value > brightest) brightest = value;
                    float hue = value * 5;
                    int sector = (int)floor(hue);
                    float fraction = hue - sector;
                    // Full saturation, half intensity. The float intermediate
                    // keeps the two inverse terms distinct in VC6's x87 code.
                    float falling = (float)((1.0 - (float)(fraction * 1.0)) * 0.5);
                    float rising = (float)((1.0 - (1.0 - fraction)) * 0.5);
                    float rgb[3];
                    switch (sector) {
                    case 0: rgb[0] = 0.5f; rgb[1] = rising; rgb[2] = 0; break;
                    case 1: rgb[0] = falling; rgb[1] = 0.5f; rgb[2] = 0; break;
                    case 2: rgb[0] = 0; rgb[1] = 0.5f; rgb[2] = rising; break;
                    case 3: rgb[0] = 0; rgb[1] = falling; rgb[2] = 0.5f; break;
                    case 4: rgb[0] = rising; rgb[1] = 0; rgb[2] = 0.5f; break;
                    case 5: rgb[0] = 0.5f; rgb[1] = 0; rgb[2] = falling; break;
                    }
                    block[j * 4] = (uchar)(rgb[0] * 255);
                    block[j * 4 + 1] = (uchar)(rgb[1] * 255);
                    block[j * 4 + 2] = (uchar)(rgb[2] * 255);
                    block[j * 4 + 3] = 255;
                }
            } else {
                int shift = g_cvar_r_MapOverbrightBits.integer_value - g_pRenderer->overbright_bits;
                for (int j = 0; j < pixels; src += 3, ++j) {
                    int r = src[0] << shift;
                    int g = src[1] << shift;
                    int b = src[2] << shift;
                    if ((r | g | b) > 255) {
                        int peak = r > g ? r : g;
                        peak = peak > b ? peak : b;
                        r = r * 255 / peak;
                        g = g * 255 / peak;
                        b = b * 255 / peak;
                    }
                    block[j * 4] = (uchar)r;
                    block[j * 4 + 1] = (uchar)g;
                    block[j * 4 + 2] = (uchar)b;
                    block[j * 4 + 3] = 255;
                }
            }
            if (g_nScript_color_bgr_swap) {
                for (int j = 0; j < pixels; ++j) {
                    int red = block[j * 4];
                    block[j * 4] = block[j * 4 + 2];
                    block[j * 4 + 2] = (uchar)red;
                }
            }
            memcpy(static_lightmap_rgba + i * sizeof(block), block, sizeof(block));
        }
    }
    if (g_cvar_r_LightMap.integer_value == 2)
        g_pEngine_import->methods->log(g_pEngine_import, 5,
            "Brightest lightmap value: %d\n", (int)brightest * 255);
    UploadBspStaticLightmaps();
}
