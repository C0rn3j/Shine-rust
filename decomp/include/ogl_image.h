#ifndef SHINE_DECOMP_OGL_IMAGE_H
#define SHINE_DECOMP_OGL_IMAGE_H

#include "ogl_runtime.h"

struct OGLImageColorLink {
    OGLImageColorLink* next;
};

struct OGLImagePixel {
    uint rgba;
    OGLImagePixel() : rgba(0xff000000u) {}
};

struct OGLImage {
    int width, height;
    uint bits_or_data_size;
    int unknown10, transparent_index;
    OGLImagePixel* rgba_pixels;
    uchar* indexed_pixels;
    OGLImageColorLink** color_hash;
    int format;
    uchar* palette_rgb;

    OGLImage();
    virtual ~OGLImage();
    void AllocateImagePixelBuffers(int w, int h);
    void FreeImageColorHashTable();
};

struct OGLTiffImage : OGLImage {
    OGLTiffImage(uchar* data, int length);
    ~OGLTiffImage();
};
struct OGLTargaImage : OGLImage {
    OGLTargaImage(uchar* data, int length);
    ~OGLTargaImage();
};
struct OGLJpegImage : OGLImage {
    OGLJpegImage(uchar* data, int length);
    ~OGLJpegImage();
};
struct OGLPcxImage : OGLImage {
    OGLPcxImage(uchar* data, int length);
    ~OGLPcxImage();
};
struct OGLBmpImage : OGLImage {
    OGLBmpImage(uchar* data, int length);
    ~OGLBmpImage();
    void DecodeBmpImageData(uchar* data, int length);
};
struct OGLDdsImage : OGLImage {
    OGLDdsImage(uchar* data, int length);
    ~OGLDdsImage();
};
struct OGLGifImage : OGLImage {
    OGLGifImage(uchar* data, int length);
    ~OGLGifImage();
};
struct OGLPngImage : OGLImage {
    uchar* png_data;
    uint png_remaining;
    OGLPngImage(uchar* data, int length);
    ~OGLPngImage();
};

typedef char CheckImageSize[sizeof(OGLImage) == 44 ? 1 : -1];
typedef char CheckPngSize[sizeof(OGLPngImage) == 52 ? 1 : -1];

extern "C" {
extern char g_szImage_current_path[128];
extern char g_szImage_load_error[256];
extern int g_nImage_load_failed_flag;
void __cdecl SetImageLoaderStatus(int status, const char* message);
}

// C++ linkage keeps VC6 /GX cleanup records for each decoder allocation.
OGLImage* __cdecl LoadImageFromMemoryByFormatProbe(uchar* data, int length);

#endif
