#include "ogl_dds.h"
#include "ogl_runtime.h"

extern "C" {
void* __cdecl calloc(uint, uint);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

OGLDdsReader* g_ddsReader;
OGLDdsDecodedImage g_ddsDecoded;
int g_ddsAlpha;

void __cdecl ReadDdsFromSharedMemory(OGLDdsReader* reader, uint size, void* dest) {
    ReadFromSharedImageMemoryCursor(size, dest);
}

uchar* __cdecl DecodeDdsFromSharedMemory(int* width, int* height, int* channels,
                                        int* levels, int* pitch) {
    g_ddsReader = new OGLDdsReader;
    g_ddsReader->info = new OGLDdsImageInfo;
    int count = DecodeDdsMipLevels(g_ddsReader);
    if (count > 0) {
        *width = g_ddsReader->info->width;
        *height = g_ddsReader->info->height;
        *channels = g_ddsReader->info->channels;
        *levels = count;
        *pitch = g_ddsReader->info->channels * g_ddsReader->info->width;
        delete g_ddsReader->info;
        delete g_ddsReader;
        return g_ddsDecoded.pixels;
    }
    delete g_ddsReader->info;
    delete g_ddsReader;
    return 0;
}

void __cdecl AllocateDdsDecodedImage(OGLDdsDecodedImage* out, int width, int height, uint bits) {
    out->pixels = (uchar*)calloc(1, (bits >> 3) * width * height);
    if (g_ddsAlpha)
        out->pitch = width * 4;
    else
        out->pitch = width * 3;
}

uint __cdecl ComputeDxtBlockDataSize(uint width, uint height, uint format) {
    OGLDdsHeader surface;
    memset(&surface, 0, sizeof(surface));
    surface.size = sizeof(surface);
    surface.width = width;
    surface.height = height;
    surface.flags = 6;
    return ComputeDxtSurfaceDataSize(&surface, format);
}

uint __cdecl ComputeDxtSurfaceDataSize(OGLDdsHeader* surface, uint format) {
    return ((format & 0xff00) ? 16 : 8) * ((surface->width + 3) >> 2) * ((surface->height + 3) >> 2);
}

uint __cdecl ComputeDecodedSurfaceRgbaSize(OGLDdsHeader* surface) {
    return surface->width * surface->height * 4;
}

void __cdecl BuildDxtColorPalette(unsigned short* endpoints, uint* palette) {
    uint rgb[2][3];
    for (int i = 0; i < 2; ++i) {
        uint c = endpoints[i];
        rgb[i][0] = ((c & ~0x7ff) | (c >> 5)) >> 8;
        rgb[i][1] = (((c >> 6) & 0x18) | (c & 0x7e0)) >> 3;
        rgb[i][2] = ((c & 31) << 3) | ((c >> 3) & 3);
        if (rgb[i][0] & 8) rgb[i][0] |= 7;
        if (rgb[i][1] & 4) rgb[i][1] |= 3;
        if (rgb[i][2] & 8) rgb[i][2] |= 7;
        palette[i] = (((0xffffff00 | rgb[i][0]) << 8 | rgb[i][1]) << 8) | rgb[i][2];
    }
    if (endpoints[0] > endpoints[1]) {
        palette[2] = palette[3] = 0xff000000;
        for (int k = 0; k < 3; ++k) {
            palette[2] |= ((2 * rgb[0][k] + rgb[1][k] + 1) / 3) << (16 - k * 8);
            palette[3] |= ((rgb[0][k] + 2 * rgb[1][k] + 1) / 3) << (16 - k * 8);
        }
    } else {
        palette[2] = 0xff000000;
        palette[3] = 0;
        for (int k = 0; k < 3; ++k)
            palette[2] |= ((rgb[0][k] + rgb[1][k]) / 2) << (16 - k * 8);
    }
}

void __cdecl BuildDxtInterpolatedAlphaPalette(uchar* endpoints, uint* palette) {
    for (int i = 0; i < 2; ++i)
        palette[i] = endpoints[i] ? ((uint)endpoints[i] << 24) | 0xffffff : 0;
    if (endpoints[0] > endpoints[1]) {
        for (int k = 0; k < 6; ++k) {
            palette[k + 2] = (((6 - k) * endpoints[0] + (k + 1) * endpoints[1] + 3) / 7) << 24;
            if (palette[k + 2]) palette[k + 2] |= 0xffffff;
        }
    } else {
        for (int k = 0; k < 4; ++k) {
            palette[k + 2] = (((4 - k) * endpoints[0] + (k + 1) * endpoints[1] + 2) / 5) << 24;
            if (palette[k + 2]) palette[k + 2] |= 0xffffff;
        }
        palette[6] = 0;
        palette[7] = 0xffffffff;
    }
}
}
