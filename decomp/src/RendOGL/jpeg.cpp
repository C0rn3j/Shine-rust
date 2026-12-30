#include "ogl_image.h"

// IJL 1.5 JPEG_CORE_PROPERTIES. Only the fields used by the loader are named.
struct OGLJpegProperties {
    uint use_ijg;
    uchar* dib;
    int dib_width, dib_height, dib_pad, dib_channels, dib_color;
    int dib_subsampling;
    char* filename;
    uchar* input;
    int input_length;
    int jpg_width, jpg_height, jpg_channels, jpg_color;
    uchar library_state[0x4e68 - 0x3c];
};
typedef char CheckJpegProperties[sizeof(OGLJpegProperties) == 0x4e68 ? 1 : -1];

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
int __stdcall ijlInit(OGLJpegProperties*);
int __stdcall ijlRead(OGLJpegProperties*, int);
int __stdcall ijlFree(OGLJpegProperties*);
}

OGLJpegImage::OGLJpegImage(uchar* data, int length) {
    OGLJpegProperties jpg;
    memset(&jpg, 0, sizeof(jpg));
    format = 3;
    if (ijlInit(&jpg)) {
        SetImageLoaderStatus(3, "Cannot initialize Intel JPEG library");
        return;
    }
    jpg.input = data;
    jpg.input_length = length;
    if (ijlRead(&jpg, 1)) {
        SetImageLoaderStatus(3, "Cannot read JPEG file header");
        return;
    }
    switch (jpg.jpg_channels) {
    case 1:
        jpg.jpg_color = 4;
        jpg.dib_color = 1;
        jpg.dib_channels = 3;
        bits_or_data_size = 24;
        break;
    case 3:
        jpg.jpg_color = 3;
        jpg.dib_color = 1;
        jpg.dib_channels = 3;
        bits_or_data_size = 24;
        break;
    case 4:
        jpg.jpg_color = 6;
        jpg.dib_channels = 4;
        jpg.dib_color = 5;
        bits_or_data_size = 32;
        break;
    default:
        jpg.dib_channels = jpg.jpg_channels;
        jpg.jpg_color = jpg.dib_color = 255;
    }
    jpg.dib_width = jpg.jpg_width;
    jpg.dib_height = jpg.jpg_height;
    int bytes = jpg.dib_width * jpg.dib_channels;
    jpg.dib_pad = ((bytes + 3) & ~3) - bytes;
    AllocateImagePixelBuffers(jpg.dib_width, jpg.dib_height);
    OGLImagePixel* dst = rgba_pixels;
    int total = (jpg.dib_width * jpg.dib_channels + jpg.dib_pad) * jpg.dib_height;
    uchar* decoded = new uchar[total];
    if (!decoded) {
        SetImageLoaderStatus(2, "Cannot allocate memory for image");
        ijlFree(&jpg);
        return;
    }
    jpg.dib = decoded;
    if (ijlRead(&jpg, 3)) {
        SetImageLoaderStatus(1, "Cannot read image data");
        ijlFree(&jpg);
        return;
    }
    if (ijlFree(&jpg)) {
        SetImageLoaderStatus(1, "Cannot free Intel(R) JPEG library");
        return;
    }
    // Both branches use the padding for a four-channel row.
    int w = jpg.dib_width;
    int h = jpg.dib_height;
    int pad = ((w * 4 + 3) & ~3) - w * 4;
    if (jpg.dib_color == 5) {
        int stride = w * 4 + pad;
        for (int y = 0; y < h; ++y) {
            uint* src = (uint*)(decoded + stride * y);
            for (int x = 0; x < w; ++x)
                (dst++)->rgba = *src++;
        }
    } else {
        int stride = w * 3 + pad;
        for (int y = 0; y < h; ++y) {
            uchar* src = decoded + stride * y;
            for (int x = 0; x < w; ++x) {
                ((uchar*)dst)[0] = src[0];
                ((uchar*)dst)[1] = src[1];
                ((uchar*)dst)[2] = src[2];
                ((uchar*)dst)[3] = 255;
                ++dst;
                src += 3;
            }
        }
    }
    delete[] decoded;
}
