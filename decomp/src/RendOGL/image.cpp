#include "ogl_image.h"

extern "C" {
struct _iobuf;
typedef _iobuf FILE;
__declspec(dllimport) FILE* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(FILE*);
__declspec(dllimport) int __cdecl fseek(FILE*, long, int);
__declspec(dllimport) long __cdecl ftell(FILE*);
__declspec(dllimport) uint __cdecl fread(void*, uint, uint, FILE*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)

char g_szImage_current_path[128];
char g_szImage_load_error[256];
int g_nImage_load_failed_flag;
OGLImage* __cdecl LoadImageFromFileStream(FILE* file);
}

OGLImage::OGLImage() {
    rgba_pixels = 0;
    indexed_pixels = 0;
    palette_rgb = 0;
    g_nImage_load_failed_flag = 0;
    g_szImage_load_error[0] = 0;
    color_hash = 0;
    unknown10 = -1;
    format = 0;
    transparent_index = -1;
}

OGLImage::~OGLImage() {
    if (rgba_pixels) delete[] rgba_pixels;
    if (indexed_pixels) delete[] indexed_pixels;
    if (palette_rgb) delete[] palette_rgb;
    FreeImageColorHashTable();
}

void OGLImage::AllocateImagePixelBuffers(int w, int h) {
    width = w;
    height = h;
    if (rgba_pixels) delete[] rgba_pixels;
    rgba_pixels = new OGLImagePixel[w * h];
    if (indexed_pixels) delete[] indexed_pixels;
    indexed_pixels = new uchar[w * h];
}

void OGLImage::FreeImageColorHashTable() {
    if (color_hash) {
        for (int i = 0; i < 32768; ++i) {
            while (color_hash[i]) {
                OGLImageColorLink* next = color_hash[i]->next;
                delete color_hash[i];
                color_hash[i] = next;
            }
        }
        delete[] color_hash;
        color_hash = 0;
    }
}

// 0x20086680 clears the first character even after copying a message.
void __cdecl SetImageLoaderStatus(int status, const char* message) {
    g_nImage_load_failed_flag = status;
    if (message) strcpy(g_szImage_load_error, message);
    g_szImage_load_error[0] = 0;
}

extern "C" OGLImage* __cdecl LoadImageFromFilePath(const char* path) {
    FILE* file = fopen(path, "rb");
    if (!file) return 0;
    strcpy(g_szImage_current_path, path);
    OGLImage* image = LoadImageFromFileStream(file);
    fclose(file);
    return image;
}

OGLImage* __cdecl LoadImageFromFileStream(FILE* file) {
    fseek(file, 0, 2);
    int length = ftell(file);
    fseek(file, 0, 0);
    uchar* data = new uchar[length + 1];
    fread(data, 1, length + 1, file);
    OGLImage* image = LoadImageFromMemoryByFormatProbe(data, length);
    delete[] data;
    return image;
}

// Only status 3 (unrecognized format) permits trying another decoder
// after a non-null allocation. The base constructor resets the status.
OGLImage* __cdecl LoadImageFromMemoryByFormatProbe(uchar* data, int length) {
    g_nImage_load_failed_flag = 0;
    OGLImage* image = new OGLPngImage(data, length);
    if (!image || g_nImage_load_failed_flag == 3) {
        delete image;
        image = new OGLGifImage(data, length);
    }
    if (!image || g_nImage_load_failed_flag == 3) {
        delete image;
        image = new OGLDdsImage(data, length);
    }
    if (!image || g_nImage_load_failed_flag == 3) {
        delete image;
        image = new OGLBmpImage(data, length);
    }
    if (!image || g_nImage_load_failed_flag == 3) {
        delete image;
        image = new OGLPcxImage(data, length);
    }
    if (!image || g_nImage_load_failed_flag == 3) {
        delete image;
        image = new OGLJpegImage(data, length);
    }
    if (!image || g_nImage_load_failed_flag == 3) {
        delete image;
        image = new OGLTargaImage(data, length);
    }
    if (!image || g_nImage_load_failed_flag == 3) {
        delete image;
        image = new OGLTiffImage(data, length);
    }
    if (image && g_nImage_load_failed_flag) {
        delete image;
        return 0;
    }
    return image;
}

OGLTiffImage::~OGLTiffImage() {}
OGLTargaImage::~OGLTargaImage() {}
OGLJpegImage::~OGLJpegImage() {}
OGLPcxImage::~OGLPcxImage() {}
OGLBmpImage::~OGLBmpImage() {}
OGLDdsImage::~OGLDdsImage() {}
OGLGifImage::~OGLGifImage() {}
OGLPngImage::~OGLPngImage() {}
