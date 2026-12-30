#include "ogl_texture.h"
#include "ogl_pow2.h"
#include "ogl_cvars.h"
#include "ogl_calls.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
uint g_texture_upload_pixel_format;
int g_nMax_texture_size;
void* __cdecl memset(void*, int, uint);
void* __cdecl memcpy(void*, const void*, uint);
double __cdecl sqrt(double);
#pragma intrinsic(memset, memcpy, sqrt)

int g_anMipmap_filter_kernel[3][3] = {
    { 0, 1, 0 },
    { 1, 2, 1 },
    { 0, 1, 0 }
};

void __cdecl ApplyTextureColorLookupTables(int width, int height, uchar* rgba, int gamma_only) {
    if (gamma_only) {
        if (!(g_pRenderer->feature_flags & 0x10)) {
            uchar* gamma = g_pRenderer->GetRendererBuffer448c();
            for (int n = width * height; n; --n, rgba += 4) {
                rgba[0] = gamma[rgba[0]];
                rgba[1] = gamma[rgba[1]];
                rgba[2] = gamma[rgba[2]];
            }
        }
    } else if (g_pRenderer->feature_flags & 0x10) {
        uchar* light = g_pRenderer->GetRendererBuffer458c();
        for (int n = width * height; n; --n, rgba += 4) {
            rgba[0] = light[rgba[0]];
            rgba[1] = light[rgba[1]];
            rgba[2] = light[rgba[2]];
        }
    } else {
        uchar* gamma = g_pRenderer->GetRendererBuffer448c();
        uchar* light = g_pRenderer->GetRendererBuffer458c();
        for (int n = width * height; n; --n, rgba += 4) {
            rgba[0] = gamma[light[rgba[0]]];
            rgba[1] = gamma[light[rgba[1]]];
            rgba[2] = gamma[light[rgba[2]]];
        }
    }
}

#pragma warning(disable: 4035)
static __forceinline uchar* BoxFilterRow(uchar* out, uchar* row, int width, int stride) {
    __asm {
        push ebp
        mov edi, out
        mov esi, row
        mov ebx, stride
        mov ebp, width
        xor eax, eax
        xor ecx, ecx
        xor edx, edx
        jmp loop_start
        ALIGN 16
    loop_start:
        mov al, byte ptr [esi]
        mov dl, byte ptr [esi+4]
        mov cl, byte ptr [esi+ebx]
        add eax, edx
        add eax, ecx
        mov dl, byte ptr [esi+ebx+4]
        mov cl, byte ptr [esi+ebx+1]
        add eax, edx
        shr eax, 2
        mov dl, byte ptr [esi+5]
        mov byte ptr [edi], al
        mov al, byte ptr [esi+1]
        add eax, edx
        add eax, ecx
        mov dl, byte ptr [esi+ebx+5]
        mov cl, byte ptr [esi+ebx+2]
        add eax, edx
        shr eax, 2
        mov dl, byte ptr [esi+6]
        mov byte ptr [edi+1], al
        mov al, byte ptr [esi+2]
        add eax, edx
        add eax, ecx
        mov dl, byte ptr [esi+ebx+6]
        mov cl, byte ptr [esi+ebx+3]
        add eax, edx
        shr eax, 2
        mov dl, byte ptr [esi+7]
        mov byte ptr [edi+2], al
        mov al, byte ptr [esi+3]
        add eax, edx
        add eax, ecx
        mov dl, byte ptr [esi+ebx+7]
        add edi, 4
        add eax, edx
        add esi, 8
        shr eax, 2
        dec ebp
        mov byte ptr [edi-1], al
        jne loop_start
        pop ebp
        mov eax, edi
    }
}
#pragma warning(default: 4035)

static __forceinline void BoxFilterRgba(uchar* pixels, int width, int height, int stride) {
    uchar* out = pixels;
    uchar* row = pixels;
    for (int y = 0; y < height; ++y, row += stride * 2) {
        out = BoxFilterRow(out, row, width, stride);
    }
}

static __forceinline uint FilterPixel3x3(uint* pixels, int width, int height, int x, int y) {
    int r = 0, g = 0, b = 0, a = 0;
    for (int j = 0; j < 3; ++j) {
        int row = (height * 2 + y * 2 + j - 1) % (height * 2);
        for (int i = 0; i < 3; ++i) {
            int col = (width * 2 + x * 2 + i - 1) % (width * 2);
            uint value = pixels[row * (width * 2) + col];
            int shift = g_anMipmap_filter_kernel[j][i];
            r += (value & 255) << shift;
            g += ((value >> 8) & 255) << shift;
            b += ((value >> 16) & 255) << shift;
            a += (value >> 24) << shift;
        }
    }
    return ((((((a >> 4) << 8) + (b >> 4)) << 8) + (g >> 4)) << 8) + (r >> 4);
}

void __cdecl UploadRgbaTextureWithMipmaps(uint target, uint* pixels, int width, int height,
                                         int format, OGLTextureInfo* info) {
    glTexImage2D(target, 0, format, width, height, 0, g_texture_upload_pixel_format, 0x1401, pixels);
    for (int level = 1; width != 1 && height != 1; ++level) {
        int stride = width * 4;
        width >>= 1;
        height >>= 1;
        if (width < 1) width = 1;
        if (height < 1) height = 1;
        if (!g_cvar_r_SimpleMipmaps.integer_value && !(info->flags & 0x10)) {
            int size = width * height * 4;
            uchar* buffer = new uchar[size];
            memset(buffer, 0, size);
            uint* dest = (uint*)buffer;
            for (int y = 0; y < height; ++y) {
                for (int x = 0; x < width; ++x) {
                    *dest++ = FilterPixel3x3(pixels, width, height, x, y);
                }
            }
            glTexImage2D(target, level, format, width, height, 0, g_texture_upload_pixel_format,
                         0x1401, buffer);
            memcpy(pixels, buffer, size);
            delete[] buffer;
        } else {
            BoxFilterRgba((uchar*)pixels, width, height, stride);
            glTexImage2D(target, level, format, width, height, 0, g_texture_upload_pixel_format,
                         0x1401, pixels);
        }
    }
}

void __cdecl UpdateRgbaTextureWithMipmaps(uchar* pixels, int width, int height) {
    glTexSubImage2D(0xde1, 0, 0, 0, width, height, g_texture_upload_pixel_format, 0x1401, pixels);
    for (int level = 1; width != 1 && height != 1; ++level) {
        int stride = width * 4;
        width >>= 1;
        height >>= 1;
        if (width < 1) width = 1;
        if (height < 1) height = 1;
        BoxFilterRgba(pixels, width, height, stride);
        glTexSubImage2D(0xde1, level, 0, 0, width, height, g_texture_upload_pixel_format,
                        0x1401, pixels);
    }
}

void __cdecl DownsampleIndexedTextureInPlace(OGLTextureInfo* info, uchar* pixels,
                                             int width, int height) {
    height >>= 1;
    uchar* out = pixels;
    uchar* palette = info->mipmap_palette;
    uchar* lookup = info->palette_lookup;
    for (int y = 0; y < height; ++y, pixels += width) {
        for (int x = 0; x < width; x += 2, pixels += 2) {
            uchar* a = palette + pixels[0] * 4;
            uchar* b = palette + pixels[1] * 4;
            uchar* c = palette + pixels[width] * 4;
            uchar* d = palette + pixels[width + 1] * 4;
            int r = (uint)(a[0] + b[0] + c[0] + d[0]) >> 5;
            int g = (uint)(a[1] + b[1] + c[1] + d[1]) >> 5;
            int blue = (uint)(a[2] + b[2] + c[2] + d[2]) >> 5;
            *out++ = lookup[(blue * 32 + g) * 32 + r];
        }
    }
}

void __cdecl UploadIndexedTextureWithMipmaps(uint target, OGLTextureInfo* info, uchar* pixels,
                                            int update) {
    int width = info->width, height = info->height;
    if (update)
        glTexSubImage2D(target, 0, 0, 0, width, height, 0x1900, 0x1401, pixels);
    else
        glTexImage2D(target, 0, 0x80e5, width, height, 0, 0x1900, 0x1401, pixels);
    int level = 0;
    while (width > 1 || height > 1) {
        DownsampleIndexedTextureInPlace(info, pixels, width, height);
        width >>= 1;
        height >>= 1;
        if (width < 1) width = 1;
        if (height < 1) height = 1;
        ++level;
        if (update)
            glTexSubImage2D(target, level, 0, 0, width, height, 0x1900, 0x1401, pixels);
        else
            glTexImage2D(target, level, 0x80e5, width, height, 0, 0x1900, 0x1401, pixels);
    }
}

uchar* __cdecl ExtractTextureChannelOrRgbAverage(uchar* input, OGLTextureInfo* texture, uint flags) {
    uchar* result = AllocateTextureBytes(texture->width * texture->height);
    uchar* pixels = input;
    uchar* out = result;
    int count = texture->width * texture->height;
    if (flags & 0x10000000) {
        for (; count; --count, pixels += 4) *out++ = pixels[1];
    } else if (flags & 0x20000000) {
        for (; count; --count, pixels += 4) *out++ = pixels[0];
    } else if (flags & 0x40000000) {
        for (; count; --count, pixels += 4) *out++ = pixels[2];
    } else if (flags & 0x08000000) {
        for (; count; --count, pixels += 4) *out++ = pixels[3];
    } else {
        for (; count; --count, pixels += 4)
            *out++ = (uchar)((pixels[0] + pixels[1] + pixels[2]) / 3);
    }
    return result;
}

int __cdecl RoundTextureDimensionToPowerOfTwo(int dimension) {
    if (g_cvar_gl_Round_Down.integer_value) {
        int shift = 0, value = 1;
        if (dimension <= 0) return 0;
        while (dimension > value) {
            value <<= 1;
            ++shift;
        }
        if (value != dimension) --shift;
        return 1 << shift;
    }
    return RoundUpPowerOfTwoImpl(dimension);
}

uchar* __cdecl GenerateOpaqueRgbaTexturePixels(const uchar* src, int dst_w, int dst_h,
                                               int src_w, int src_h, float scale) {
    uchar* dst = AllocateTextureBytes(dst_w * dst_h * 4);
    for (int y = 0; y < dst_h; ++y) {
        for (int x = 0; x < dst_w; ++x) {
            float c = src[y * src_w + x] / 255.0f;
            float dx = (c - src[y * src_w + (x + 1) % src_w] / 255.0f) * scale;
            float dy = (c - src[((y + 1) % src_h) * src_w + x] / 255.0f) * scale;
            float inv = 1.0f / (float)sqrt(dx * dx + dy * dy + 1.0f);
            float nx = -(dx * inv);
            float ny = dy * inv;
            float nz = inv;
            dst[(y * dst_w + x) * 4 + 2] = (uchar)(ny * 127.0f + 128.0f);
            dst[(y * dst_w + x) * 4 + 1] = (uchar)(nx * 127.0f + 128.0f);
            dst[(y * dst_w + x) * 4 + 0] = (uchar)(nz * 127.0f + 128.0f);
            dst[(y * dst_w + x) * 4 + 3] = 255;
        }
    }
    return dst;
}

uchar* __cdecl DownsampleRgbaTextureAndFreeSource(uchar*, int, int, int, int);

// 0x2006c470: UploadGeneratedRgbaTextureWithMipmaps
void __cdecl UploadGeneratedRgbaTextureWithMipmaps(uchar* src, int w, int h, int src_w, int src_h,
                                                   float scale, int flags, int update) {
    uchar* pixels = GenerateOpaqueRgbaTexturePixels(src, w, h, src_w, src_h, scale);
    int level = 0;
    if (!update)
        glTexImage2D(0xde1, 0, 0x8058, w, h, 0, g_texture_upload_pixel_format, 0x1401, pixels);
    else
        glTexSubImage2D(0xde1, 0, 0, 0, w, h, g_texture_upload_pixel_format, 0x1401, pixels);
    if (flags & 2) {
        glTexParameterf(0xde1, 0x2801, 9729.0f);
        glTexParameterf(0xde1, 0x2800, 9729.0f);
        if (pixels) g_ppMemory_allocator->free_allocation(pixels);
        return;
    }
    glTexParameterf(0xde1, 0x2801, (float)g_pActive_renderer->filter_enums[0]);
    glTexParameterf(0xde1, 0x2800, (float)g_pActive_renderer->filter_enums[1]);
    while (w > 1 || h > 1) {
        ++level;
        int nw = w >> 1;
        int nh = h >> 1;
        if (!nw) nw = 1;
        if (!nh) nh = 1;
        pixels = DownsampleRgbaTextureAndFreeSource(pixels, w, h, nw, nh);
        if (!update)
            glTexImage2D(0xde1, level, 0x8058, nw, nh, 0, g_texture_upload_pixel_format, 0x1401, pixels);
        else
            glTexSubImage2D(0xde1, level, 0, 0, nw, nh, g_texture_upload_pixel_format, 0x1401, pixels);
        w = nw;
        h = nh;
    }
    if (pixels) g_ppMemory_allocator->free_allocation(pixels);
}
}
