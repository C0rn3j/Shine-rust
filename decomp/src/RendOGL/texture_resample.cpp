#include "ogl_texture.h"
#include "ogl_cvars.h"

static __forceinline void ResampleRow(uint* dst, int width, uint* src, int src_width) {
    uint alpha = 0, red = 0, green = 0, blue = 0;
    int accumulated = 0;
    for (int x = 0; x < src_width; ++x) {
        uint pixel = *src++;
        uint a = pixel >> 24, r = (pixel >> 16) & 255, g = (pixel >> 8) & 255, b = pixel & 255;
        int remaining = width;
        while (accumulated + remaining >= src_width) {
            int weight = src_width - accumulated;
            int out_a = (alpha + weight*a) / src_width;
            int out_r = (red + weight*r) / src_width;
            int out_g = (green + weight*g) / src_width;
            int out_b = (blue + weight*b) / src_width;
            if (out_a < 0 || out_a > 255 || out_r < 0 || out_r > 255 ||
                out_g < 0 || out_g > 255 || out_b < 0 || out_b > 255)
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "_txResampleX:  ARGB: out of range (%d %d %d %d)\n", out_a, out_r, out_g, out_b);
            *dst++ = (((((uint)out_a << 8) | out_r) << 8 | out_g) << 8) | out_b;
            remaining -= weight;
            accumulated = 0;
            alpha = red = green = blue = 0;
        }
        if (remaining) {
            alpha += remaining*a;
            red += remaining*r;
            green += remaining*g;
            blue += remaining*b;
            accumulated += remaining;
        }
    }
    if (accumulated)
        g_pEngine_import->methods->fatal(g_pEngine_import, "_txResampleX:  Row resampling: accf != 0!\n");
}

void __cdecl ResampleTextureRgba(uint* dst, int width, int height, uint* src, int src_width, int src_height) {
    if (!g_cvar_r_TexResampleType.integer_value) {
        if (*g_pCpu_info == 1) {
            ResizeFourChannelImageWithIPL(dst, width, height, src, src_width, src_height);
            return;
        }
        uint step = (src_width << 16) / width;
        for (int y = 0; y < height; ++y) {
            uint* row = src + (y * src_height / height) * src_width;
            uint frac = step >> 1;
            // VC6 emits all four stores even on a partial final group.
            for (int x = 0; x < width; x += 4) {
                dst[x] = row[frac >> 16]; frac += step;
                dst[x+1] = row[frac >> 16]; frac += step;
                dst[x+2] = row[frac >> 16]; frac += step;
                dst[x+3] = row[frac >> 16]; frac += step;
            }
            dst += width;
        }
        return;
    }

    uint* alpha = new uint[g_nMax_texture_size];
    uint* red = new uint[g_nMax_texture_size];
    uint* green = new uint[g_nMax_texture_size];
    uint* blue = new uint[g_nMax_texture_size];
    uint* row = new uint[g_nMax_texture_size];
    for (int x = 0; x < width; ++x)
        alpha[x] = red[x] = green[x] = blue[x] = 0;
    int accumulated = 0;
    for (int y = 0; y < src_height; ++y) {
        ResampleRow(row, width, src, src_width);
        src += src_width;
        int remaining = height;
        while (accumulated + remaining >= src_height) {
            int weight = src_height - accumulated;
            for (x = 0; x < width; ++x) {
                uint pixel = row[x];
                alpha[x] += (pixel >> 24) * weight;
                red[x] += ((pixel >> 16) & 255) * weight;
                green[x] += ((pixel >> 8) & 255) * weight;
                blue[x] += (pixel & 255) * weight;
                int a = alpha[x] / src_height, r = red[x] / src_height;
                int g = green[x] / src_height, b = blue[x] / src_height;
                if (a < 0 || a > 255 || r < 0 || r > 255 ||
                    g < 0 || g > 255 || b < 0 || b > 255)
                    g_pEngine_import->methods->fatal(g_pEngine_import,
                        "txImgResample:  ARGB out of range (%d %d %d %d)\n", a, r, g, b);
                dst[x] = (((((uint)a << 8) | r) << 8 | g) << 8) | b;
                alpha[x] = 0;
                red[x] = 0;
                green[x] = 0;
                blue[x] = 0;
            }
            dst += width;
            accumulated = 0;
            remaining -= weight;
        }
        if (remaining) {
            for (x = 0; x < width; ++x) {
                uint pixel = row[x];
                alpha[x] += (pixel >> 24) * remaining;
                red[x] += ((pixel >> 16) & 255) * remaining;
                green[x] += ((pixel >> 8) & 255) * remaining;
                blue[x] += (pixel & 255) * remaining;
            }
            accumulated += remaining;
        }
    }
    if (accumulated)
        g_pEngine_import->methods->fatal(g_pEngine_import, "txImgResample:  Img resampling: accf != 0!\n");
    delete[] alpha;
    delete[] red;
    delete[] green;
    delete[] blue;
    delete[] row;
}
