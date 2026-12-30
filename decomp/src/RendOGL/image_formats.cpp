#include "ogl_image.h"

extern "C" {
void* __cdecl memcpy(void*, const void*, uint);
int __cdecl memcmp(const void*, const void*, uint);
#pragma intrinsic(memcpy, memcmp)

struct TIFF;
TIFF* __cdecl TIFFOpen(const char*, const char*);
int __cdecl TIFFGetField(TIFF*, uint, ...);
void* __cdecl _TIFFmalloc(int);
void __cdecl _TIFFfree(void*);
void __cdecl TIFFClose(TIFF*);
__declspec(dllimport) int __cdecl TIFFReadRGBAImage(TIFF*, uint, uint, uint*, int);

struct OGLPngReadState {
    uchar reserved[0x54];
    OGLPngImage* image;
};
void __cdecl png_error(OGLPngReadState*, const char*);
}

// The TIFF decoder reopens the most recent image path.
OGLTiffImage::OGLTiffImage(uchar* data, int length) {
    TIFF* file = TIFFOpen(g_szImage_current_path, "rb");
    if (!file) {
        SetImageLoaderStatus(3, "Not a Tiff file");
        return;
    }
    format = 6;
    int w, h;
    TIFFGetField(file, 256, &w);
    TIFFGetField(file, 257, &h);
    AllocateImagePixelBuffers(w, h);
    OGLImagePixel* dst = rgba_pixels;
    uint* raster = (uint*)_TIFFmalloc(w * h * 4);
    if (!raster) {
        SetImageLoaderStatus(2, "No memory");
        return;
    }
    if (TIFFReadRGBAImage(file, w, h, raster, 0))
        memcpy(dst, raster, w * h * 4);
    _TIFFfree(raster);
    TIFFClose(file);
}

OGLBmpImage::OGLBmpImage(uchar* data, int length) {
    if (!memcmp(data, "BM", 2)) {
        uint size = *(uint*)(data + 14);
        uint reversed = (((size & 0xff0000) | (size >> 16)) >> 8)
                      | (((size & 0xff00) | (size << 16)) << 8);
        if (reversed == 40)
            DecodeBmpImageData(data, length);
    }
    SetImageLoaderStatus(3, "Not a Windows BMP file");
}

struct OGLDdsHeader {
    uint size, flags;
    int height, width, pitch;
    uint depth, mip_count, reserved[11];
    uint pixel_format_size, pixel_flags, four_cc, bits;
    uint red_mask, green_mask, blue_mask, alpha_mask;
    uint caps[4], reserved2;
};
typedef char CheckDdsHeader[sizeof(OGLDdsHeader) == 124 ? 1 : -1];

OGLDdsImage::OGLDdsImage(uchar* data, int length) {
    uint magic = *(uint*)data;
    data += 4;
    if (magic != 0x20534444) {
        SetImageLoaderStatus(3, "Not a DDS file");
        return;
    }
    OGLDdsHeader* header = (OGLDdsHeader*)data;
    data += sizeof(OGLDdsHeader);
    if (header->size != sizeof(OGLDdsHeader)) {
        SetImageLoaderStatus(3, "Unknown DDS file header");
        return;
    }
    int w = header->width;
    int h = header->height;
    int levels = header->mip_count;
    if (!levels) levels = 1;
    if (header->four_cc == 0x31545844) format = 9;
    else if (header->four_cc == 0x33545844) format = 10;
    else if (header->four_cc == 0x35545844) format = 11;
    else if (header->pixel_flags == 0x41 && header->bits == 32 && header->alpha_mask == 0xff000000)
        format = 13;
    else if (header->pixel_flags == 0x40 && header->bits == 24)
        format = 12;
    else {
        SetImageLoaderStatus(3, "Unknown DDS image format");
        return;
    }
    if (format != 9 && format != 10 && format != 11) {
        format = 13;
        AllocateImagePixelBuffers(w, h);
        int pitch = header->pitch;
        OGLImagePixel* dst = rgba_pixels;
        for (int y = 0; y < h; ++y) {
            uint* src = (uint*)(data + y * pitch);
            for (int x = 0; x < w; ++x)
                (dst++)->rgba = *src++;
        }
    } else {
        int size = length - 128;
        if (indexed_pixels) delete[] indexed_pixels;
        indexed_pixels = new uchar[size];
        memcpy(indexed_pixels, data, size);
        bits_or_data_size = size;
        transparent_index = levels;
        width = w;
        height = h;
    }
}

extern "C" void __cdecl PngMemoryReadCallback(OGLPngReadState* state, uchar* dst, uint count) {
    OGLPngImage* image = state->image;
    if (image->png_remaining < count) {
        png_error(state, "Read Error");
        return;
    }
    memcpy(dst, image->png_data, count);
    image->png_remaining -= count;
    image->png_data += count;
}
