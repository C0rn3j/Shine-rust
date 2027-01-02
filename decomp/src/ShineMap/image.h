#ifndef SHINEMAP_IMAGE_H
#define SHINEMAP_IMAGE_H

typedef unsigned char uchar;
typedef unsigned short ushort;
typedef unsigned int uint;

#ifdef SHINEMAP_V51
extern "C" {
void* __cdecl AllocateCompilerMemory(unsigned int size);
void __cdecl FreeCompilerMemory(void* ptr);
void* __cdecl memset(void*, int, unsigned int);
#pragma intrinsic(memset)
}
inline void* __cdecl operator new(unsigned int size) {
    void* p = AllocateCompilerMemory(size);
    memset(p, 0, size);
    return p;
}
inline void __cdecl operator delete(void* p) {
    FreeCompilerMemory(p);
}
#endif

struct CImageColorLink {
    CImageColorLink* next;
};

struct CImagePixel {
    uint rgba;
};

struct CImageFile {
    int width;
    int height;
    uint bits_or_data_size;
    int unknown10;
    int transparent_index;
    CImagePixel* rgba_pixels;
    uchar* indexed_pixels;
    CImageColorLink** color_hash;
    int format;
    uchar* palette_rgb;

    CImageFile();
    virtual ~CImageFile();
    void AllocatePixels(int w, int h);
    void FreeColorHashTable();
};

struct CImageGif : CImageFile {
    CImageGif(uchar* data, int length);
    ~CImageGif();
};

struct CImageJpeg : CImageFile {
    CImageJpeg(uchar* data, int length);
    ~CImageJpeg();
};

struct CImagePcx : CImageFile {
    CImagePcx(uchar* data, int length);
    ~CImagePcx();
};

struct CImagePng : CImageFile {
    uchar* png_data;
    uint png_remaining;

    CImagePng(uchar* data, int length);
    ~CImagePng();
};

struct CImageTga : CImageFile {
    CImageTga(uchar* data, int length);
    ~CImageTga();
};

typedef char CheckCImageFileSize[sizeof(CImageFile) == 44 ? 1 : -1];
typedef char CheckCImagePngSize[sizeof(CImagePng) == 52 ? 1 : -1];

extern "C" {
extern char g_szImageError[256];
extern int g_nImageDecodeError;
void __cdecl CImageFile_SetError(int code, const char* message);
}

CImageFile* __cdecl DecodeImageBuffer(uchar* data, uint size);

#endif
