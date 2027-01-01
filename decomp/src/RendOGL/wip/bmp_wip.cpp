#include "ogl_image.h"

extern "C" void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)

static inline uint BmpLong(uint value) {
    return (((value & 0xff0000) | (value >> 16)) >> 8)
         | (((value & 0xff00) | (value << 16)) << 8);
}

// 0x200895f0: The header reads reverse bytes even on x86.
void OGLBmpImage::DecodeBmpImageData(uchar* data, int length) {
    AllocateImagePixelBuffers(BmpLong(*(uint*)(data + 18)), BmpLong(*(uint*)(data + 22)));
    format = 7;
    uchar* src = data + BmpLong(*(uint*)(data + 10));
    int row = (height - 1) * width;
    int wrapped = 0;
    if ((unsigned short)BmpLong(*(short*)(data + 28)) == 8 && BmpLong(*(uint*)(data + 46))) {
        uchar* pixels = indexed_pixels;
        uchar* dst = palette_rgb = new uchar[768];
        bits_or_data_size = 8;
        uchar* pal = data + 54;
        for (int i = 256; i; --i) {
            dst[2] = *pal++;
            dst[1] = *pal++;
            dst[0] = *pal++;
            ++pal;
            dst += 3;
        }
        if (BmpLong(*(uint*)(data + 30)) == 0) {
            while (src < data + length && row >= 0) {
                memcpy(pixels + row, src, width);
                src += width;
                row -= width;
            }
        } else if (BmpLong(*(uint*)(data + 30)) == 1) {
            int x = 0;
            while (src < data + length && row >= 0) {
                uchar count = *src++;
                uchar color = *src++;
                uchar run = count;
                uchar value = color;
                if (!count) {
                    if (!color) {
                        if (!wrapped) {
                            x = 0;
                            row -= width;
                        }
                        continue;
                    }
                    if (color == 1) break;
                    if (color == 2) {
                        x += *src++;
                        row -= *src++ * width;
                        continue;
                    }
                    if (color > 2) run = color;
                }
                for (int i = 0; i < run; ++i) {
                    if (!count) value = *src++;
                    pixels[row + x++] = value;
                    if (x >= width) {
                        x = 0;
                        row -= width;
                        wrapped = 1;
                    } else wrapped = 0;
                }
                if (!count && (color & 1)) ++src;
            }
        }
    } else if (!BmpLong(*(uint*)(data + 46)) && (unsigned short)BmpLong(*(short*)(data + 28)) == 24) {
        OGLImagePixel* pixels = rgba_pixels;
        bits_or_data_size = 24;
        while (src < data + length && row >= 0) {
            uchar* dst = (uchar*)(pixels + row);
            for (int i = width; i; --i) {
                dst[2] = *src++;
                dst[1] = *src++;
                dst[0] = *src++;
                dst += 4;
            }
            row -= width;
        }
    } else if (!BmpLong(*(uint*)(data + 46)) && (unsigned short)BmpLong(*(short*)(data + 28)) == 32) {
        OGLImagePixel* pixels = rgba_pixels;
        bits_or_data_size = 32;
        while (src < data + length && row >= 0) {
            uchar* dst = (uchar*)(pixels + row);
            for (int i = width; i; --i) {
                dst[2] = *src++;
                dst[1] = *src++;
                dst[0] = *src++;
                dst[3] = *src++;
                dst += 4;
            }
            row -= width;
        }
    } else SetImageLoaderStatus(3, "Unknown BMP image format");
}
