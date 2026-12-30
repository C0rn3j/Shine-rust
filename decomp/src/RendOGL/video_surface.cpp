#include "ogl_texture.h"
#include "ogl_bind.h"
#include "ogl_cvars.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
uint g_dwVideo_surface_internal_format, g_dwVideo_surface_pixel_format;
uchar* g_pVideo_surface_pixels;
}

int OGLRenderer::CreateVideoSurfaceTexture(int width, int height, int depth,
                                          int* width_out, int* height_out) {
    uint handle;
    glGenTextures(1, &handle);
    if (depth == 8) return 0;
    int w = RoundUpPowerOfTwoPositive(width);
    int h = RoundUpPowerOfTwoPositive(height);
    if (w > g_nMax_texture_size) w = g_nMax_texture_size;
    if (h > g_nMax_texture_size) h = g_nMax_texture_size;
    if (g_cvar_gl_SquareTextures.integer_value && w != h) {
        if (w < h) w = h;
        else h = w;
    }
    OGLTextureInfo* texture = g_pLightmap_manager->FindOrCreateLightTextureImage(
        "$videoSurf", w, h, handle);
    g_pVideo_surface_pixels = new uchar[w * h * 4];
    memset(g_pVideo_surface_pixels, 0, w * h * 4);
    BindTexture2DImpl(this, handle);
    glTexParameterf(0xde1, 0x2801, 0x2601);
    glTexParameterf(0xde1, 0x2800, 0x2601);
    g_dwVideo_surface_pixel_format = g_texture_upload_pixel_format;
    if (g_cvar_r_TextureBits.integer_value == 16)
        g_dwVideo_surface_internal_format = 0x8050;
    else if (g_cvar_r_TextureBits.integer_value == 32)
        g_dwVideo_surface_internal_format = 0x8051;
    else
        g_dwVideo_surface_internal_format = 3;
    glTexImage2D(0xde1, 0, g_dwVideo_surface_internal_format, w, h, 0,
                 g_dwVideo_surface_pixel_format, 0x1401, g_pVideo_surface_pixels);
    *width_out = w;
    *height_out = h;
    return texture->registry_index;
}

void OGLRenderer::DeleteVideoSurfaceTexture(uint index) {
    uint handle = index;
    glDeleteTextures(1, &handle);
    delete[] g_pVideo_surface_pixels;
    delete g_ppTexture_registry_items[index];
    g_ppTexture_registry_items[index] = 0;
}

void OGLRenderer::UploadVideoSurfacePixels(int index, int depth, uchar* pixels) {
    OGLTextureInfo* texture = g_ppTexture_registry_items[index];
    if (!texture || !texture->state) return;
    int width = texture->source_width;
    int height = texture->source_height;
    int pitch = width * depth / 8;
    uchar* row = pixels + (height - 1) * pitch;
    uchar* dest = g_pVideo_surface_pixels;
    if (depth == 32) {
        // The 32-bit branch reuses the same row pointers on every iteration.
        for (int y = 0; y < height; ++y) {
            if (g_dwVideo_surface_pixel_format == 0x1908) {
                for (int x = 0; x < width; ++x) {
                    dest[x*4] = row[x*4+2];
                    dest[x*4+1] = row[x*4+1];
                    dest[x*4+2] = row[x*4];
                    dest[x*4+3] = row[x*4+3];
                }
            } else {
                for (int x = 0; x < width; ++x)
                    ((uint*)dest)[x] = ((uint*)row)[x];
            }
        }
    } else if (depth == 24) {
        for (int y = 0; y < height; ++y) {
            if (g_dwVideo_surface_pixel_format == 0x1908) {
                for (int x = 0; x < width; ++x) {
                    dest[x*4] = row[x*3+2];
                    dest[x*4+1] = row[x*3+1];
                    dest[x*4+2] = row[x*3];
                    dest[x*4+3] = 255;
                }
            } else {
                for (int x = 0; x < width; ++x) {
                    dest[x*4] = row[x*3];
                    dest[x*4+1] = row[x*3+1];
                    dest[x*4+2] = row[x*3+2];
                    dest[x*4+3] = 255;
                }
            }
            row -= pitch;
            dest += width * 4;
        }
    } else if (depth == 16) {
        for (int y = 0; y < height; ++y) {
            uint* out = (uint*)dest;
            unsigned short* in = (unsigned short*)row;
            for (int x = 0; x < width; ++x) {
                unsigned short value = *in++;
                if (g_dwVideo_surface_pixel_format == 0x1908)
                    *out++ = ((value & 31) << 19) | ((value & 0x3e0) << 6) | ((value >> 7) & 0xf8);
                else
                    *out++ = ((value & 31) << 3) | ((value & 0x3e0) << 6) | ((value >> 9) & 0x3e);
            }
            row -= pitch;
            dest += width * 4;
        }
    }
    BindTexture2DImpl(this, texture->texture_handle);
    glTexSubImage2D(0xde1, 0, 0, 0, width, height, g_dwVideo_surface_pixel_format,
                    0x1401, g_pVideo_surface_pixels);
}
