#ifndef SHINE_DECOMP_OGL_DDS_H
#define SHINE_DECOMP_OGL_DDS_H

#include "ogl_types.h"

struct OGLDdsHeader {
    uint size, flags;
    uint height, width, pitch;
    uint depth, mip_count, reserved[11];
    uint pixel_format_size, pixel_flags, four_cc, bits;
    uint red_mask, green_mask, blue_mask, alpha_mask;
    uint caps[4], reserved2;
};
typedef char CheckDdsHeader[sizeof(OGLDdsHeader) == 124 ? 1 : -1];

struct OGLDdsImageInfo {
    uchar prefix[0x2e];
    short height, width, unknown_32, channels;
    uchar rest[0x4dc - 0x36];
};
struct OGLDdsReader {
    unsigned short* error;
    OGLDdsImageInfo* info;
    uchar rest[0x330 - 8];
};
struct OGLDdsDecodedImage {
    uchar* pixels;
    uint unknown[4];
    int pitch;
};
typedef char CheckDdsReader[sizeof(OGLDdsReader) == 0x330 ? 1 : -1];
typedef char CheckDdsInfo[sizeof(OGLDdsImageInfo) == 0x4dc ? 1 : -1];

extern "C" {
extern uchar* g_ddsCursor;
extern OGLDdsReader* g_ddsReader;
extern OGLDdsDecodedImage g_ddsDecoded;
extern int g_ddsAlpha;
void __cdecl ReadFromSharedImageMemoryCursor(uint size, void* dest);
uchar* __cdecl DecodeDdsFromSharedMemory(int* width, int* height, int* channels, int* levels, int* pitch);
int __cdecl DecodeDdsMipLevels(OGLDdsReader* reader);
uint __cdecl ComputeDxtSurfaceDataSize(OGLDdsHeader* header, uint format);
}

#endif
