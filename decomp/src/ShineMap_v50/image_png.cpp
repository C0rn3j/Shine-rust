#include "../ShineMap/image.h"

struct PngReadState {
    uchar reserved[0x54];
    CImagePng* image;
};
struct PngInfo;
typedef PngReadState* Png;
typedef PngInfo* Info;

extern "C" {
int __cdecl _setjmp(int*);
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)

void png_error(Png, const char*);
int png_check_sig(uchar*, int);
Png png_create_read_struct(const char*, void*, void*, void*);
Info png_create_info_struct(Png);
void png_set_read_fn(Png, void*, void (__cdecl *)(Png, uchar*, uint));
void png_read_info(Png, Info);
uint png_get_IHDR(Png, Info, uint*, uint*, int*, int*, int*, int*, int*);
void png_set_strip_16(Png);
void png_set_expand(Png);
void png_set_gray_to_rgb(Png);
void png_set_filler(Png, uint, int);
void png_set_packing(Png);
void png_read_update_info(Png, Info);
uint png_get_rowbytes(Png, Info);
void png_read_image(Png, uchar**);
void png_read_end(Png, Info);
void png_destroy_read_struct(Png*, Info*, Info*);
}

// @va v50=0x0043f1c0 v51=0x004455c0..0x0044560e
extern "C" void __cdecl PngMemReadCallback(PngReadState* state, uchar* dst, uint count) {
    CImagePng* image = state->image;
    if (image->png_remaining < count) {
        png_error(state, "Read Error");
        return;
    }
    memcpy(dst, image->png_data, count);
    image->png_remaining -= count;
    image->png_data += count;
}

// @va name=CImagePng::CImagePng_DecodeBuffer v50=0x0043eee0 v51=0x004452c0
CImagePng::CImagePng(uchar* data, int length) {
    uchar** rows = 0;
    uint w, h, i;
    int depth, color, interlace;
    CImagePixel* pixels;
    Info info, end_info;
    if (!png_check_sig(data, length)) {
        CImageFile_SetError(3, "Not a PNG file");
        return;
    }
    format = 5;
    png_data = data;
    png_remaining = length;
    Png png = png_create_read_struct("0.99", 0, 0, 0);
    if (!png) goto error;
    info = png_create_info_struct(png);
    if (!info) goto destroy;
    end_info = png_create_info_struct(png);
    if (!end_info) goto destroy;
    if (_setjmp((int*)png)) goto destroy;
    png_set_read_fn(png, this, PngMemReadCallback);
    png_read_info(png, info);
    png_get_IHDR(png, info, &w, &h, &depth, &color, &interlace, 0, 0);
    png_set_strip_16(png);
    if (color & 1) png_set_expand(png);
    if (!(color & 2)) png_set_gray_to_rgb(png);
    if (!(color & 4)) png_set_filler(png, 0, 1);
    if (depth < 8) png_set_packing(png);
    png_read_update_info(png, info);
    AllocatePixels(w, h);
    pixels = rgba_pixels;
    if (!pixels) goto destroy;
    rows = new uchar*[h];
    if (_setjmp((int*)png)) {
        delete[] rows;
        goto destroy;
    }
    if (png_get_rowbytes(png, info) != w * 4) goto destroy;
    for (i = 0; i < h; ++i) rows[i] = (uchar*)(pixels + i * w);
    png_read_image(png, rows);
    png_read_end(png, info);
    png_destroy_read_struct(&png, &info, 0);
    delete[] rows;
    return;

destroy:
    png_destroy_read_struct(&png, 0, 0);
error:
    CImageFile_SetError(2, "Not enough memory");
    png_data = 0;
    png_remaining = 0;
}

// @va name=CImagePng_Destroy v50=0x0043f1b0 v51=0x004455b0..0x004455bb
// @va sym=??_GCImagePng@@UAEPAXI@Z name=CImagePng::CImagePng_Delete v50=0x0043f190 v51=0x00445590
CImagePng::~CImagePng() {}
