#include "ogl_image.h"

struct OGLPngReadState;
struct PngInfo;
typedef OGLPngReadState* Png;
typedef PngInfo* Info;

extern "C" {
int __cdecl _setjmp(int*);
void* __cdecl AllocateProcedurePixelsIfNonzero(uint);
void __cdecl FreeProcedurePixelsIfNonNull(void*);
void __cdecl PngMemoryReadCallback(Png, uchar*, uint);
int png_check_sig(uchar*, int);
Png png_create_read_struct(const char*, void*, void*, void*);
Info png_create_info_struct(Png);
void png_set_read_fn(Png, void*, void (__cdecl *)(Png, uchar*, uint));
void png_read_info(Png, Info);
uint png_get_IHDR(Png, Info, uint*, uint*, int*, int*, int*, int*, int*);
void png_set_strip_16(Png);
void png_set_expand(Png);
uint png_get_valid(Png, Info, uint);
void png_set_gray_to_rgb(Png);
uint png_get_gAMA(Png, Info, double*);
void png_set_gamma(Png, double, double);
void png_set_filler(Png, uint, int);
void png_set_packing(Png);
void png_read_update_info(Png, Info);
uint png_get_rowbytes(Png, Info);
void png_read_image(Png, uchar**);
void png_read_end(Png, Info);
void png_destroy_read_struct(Png*, Info*, Info*);
}

// 0x2008a8d0: ConstructPngImageFromMemory
OGLPngImage::OGLPngImage(uchar* data, int length) {
    uchar** rows = 0;
    uint w, h, i;
    int depth, color, interlace;
    double gamma;
    OGLImagePixel* pixels;
    Info info, end_info;
    if (!png_check_sig(data, length)) {
        SetImageLoaderStatus(3, "Not a PNG file");
        return;
    }
    format = 5;
    png_data = data;
    png_remaining = length;
    Png png = png_create_read_struct("0.99", 0, 0, 0);
    if (!png) goto error;
    info = png_create_info_struct(png);
    if (!info) goto destroy;
    // The original checks this allocation but never passes it to libpng again.
    end_info = png_create_info_struct(png);
    if (!end_info) goto destroy;
    if (_setjmp((int*)png)) goto destroy;
    png_set_read_fn(png, this, PngMemoryReadCallback);
    png_read_info(png, info);
    png_get_IHDR(png, info, &w, &h, &depth, &color, &interlace, 0, 0);
    if (depth == 16) png_set_strip_16(png);
    if (color == 3) png_set_expand(png);
    if (png_get_valid(png, info, 0x10)) png_set_expand(png);
    if (color == 0 || color == 4) png_set_gray_to_rgb(png);
    if (png_get_gAMA(png, info, &gamma)) png_set_gamma(png, 2.2, gamma);
    if (!(color & 4)) png_set_filler(png, 0, 1);
    if (depth < 8) png_set_packing(png);
    png_read_update_info(png, info);
    AllocateImagePixelBuffers(w, h);
    pixels = rgba_pixels;
    if (!pixels) goto destroy;
    rows = (uchar**)AllocateProcedurePixelsIfNonzero(h * sizeof(uchar*));
    if (_setjmp((int*)png)) {
        FreeProcedurePixelsIfNonNull(rows);
        goto destroy;
    }
    if (png_get_rowbytes(png, info) != w * 4) goto destroy;
    for (i = 0; i < h; ++i) rows[i] = (uchar*)(pixels + i * w);
    png_read_image(png, rows);
    png_read_end(png, info);
    png_destroy_read_struct(&png, &info, 0);
    FreeProcedurePixelsIfNonNull(rows);
    return;

destroy:
    png_destroy_read_struct(&png, 0, 0);
error:
    SetImageLoaderStatus(2, "Not enough memory");
    png_data = 0;
    png_remaining = 0;
}
