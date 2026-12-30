#ifndef SHINE_DECOMP_OGL_TARGA_H
#define SHINE_DECOMP_OGL_TARGA_H

#include "ogl_image.h"

struct OGLTargaHeaderDecoded {
    uchar id_length, color_map_type, image_type;
    uchar color_map_origin[2], color_map_length[2], color_map_depth;
    uchar x_origin[2], y_origin[2], width[2], height[2];
    uchar pixel_depth, attribute_bits, right_to_left, top_origin, interleave_mode;
};

struct OGLOpaqueBlackImage {
    uint pixels[128 * 128];
    OGLOpaqueBlackImage() {
        for (int i = 0; i < 128 * 128; ++i)
            pixels[i] = 0xff000000u;
    }
};

extern "C" {
extern OGLOpaqueBlackImage g_aDefault_opaque_black_image;
void __cdecl ReadTargaHeader(uchar** cursor, OGLTargaHeaderDecoded* header);
void __cdecl ReadTargaPaletteColor(uchar** cursor, uint* color, int bits);
void __cdecl ReadTargaPixel(uchar** cursor, uint* pixel, int bits);
uchar __cdecl ReadByteAdvanceCursor(uchar** cursor);
}

#endif
