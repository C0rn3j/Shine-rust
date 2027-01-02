#include "../ShineMap/image.h"

extern "C" {
struct _iobuf;
typedef _iobuf FILE;
FILE* __cdecl fopen(const char*, const char*);
int __cdecl fclose(FILE*);
int __cdecl fseek(FILE*, long, int);
long __cdecl ftell(FILE*);
uint __cdecl fread(void*, uint, uint, FILE*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)

char g_szImageError[256];
int g_nImageDecodeError;
}

// @va name=CImageFile_Initialize v50=0x0043e4c0 v51=0x00444880
CImageFile::CImageFile() {
    rgba_pixels = 0;
    indexed_pixels = 0;
    palette_rgb = 0;
    g_nImageDecodeError = 0;
    g_szImageError[0] = 0;
    color_hash = 0;
    unknown10 = -1;
    format = 0;
    transparent_index = -1;
}

// @va name=CImageFile_Destroy v50=0x0043e590 v51=0x00444950
// @va sym=??_GCImageFile@@UAEPAXI@Z name=CImageFile::CImageFile_Delete v50=0x0043e4f0 v51=0x004448b0..0x0044494c
CImageFile::~CImageFile() {
    if (rgba_pixels) delete[] rgba_pixels;
    if (indexed_pixels) delete[] indexed_pixels;
    if (palette_rgb) delete[] palette_rgb;
    FreeColorHashTable();
}

// @va name=CImageFile::CImageFile_AllocatePixels v50=0x0043e620 v51=0x004449e0
void CImageFile::AllocatePixels(int w, int h) {
    width = w;
    height = h;
    if (rgba_pixels) delete[] rgba_pixels;
    rgba_pixels = new CImagePixel[w * h];
    if (indexed_pixels) delete[] indexed_pixels;
    indexed_pixels = new uchar[w * h];
}

void CImageFile::FreeColorHashTable() {
    if (color_hash) {
        for (int i = 0; i < 32768; ++i) {
            while (color_hash[i]) {
                CImageColorLink* next = color_hash[i]->next;
                delete color_hash[i];
                color_hash[i] = next;
            }
        }
        delete[] color_hash;
        color_hash = 0;
    }
}

// @va v50=0x0043e680 v51=0x00444a70
extern "C" void __cdecl CImageFile_SetError(int code, const char* message) {
    g_nImageDecodeError = code;
    if (message) strcpy(g_szImageError, message);
    g_szImageError[0] = 0;
}

// @va v50=0x0043e6d0 v51=0x00444ac0
extern "C" CImageFile* __cdecl LoadImageFileFromDisk(const char* path) {
    FILE* file = fopen(path, "rb");
    if (!file) return 0;
    fseek(file, 0, 2);
    int length = ftell(file);
    fseek(file, 0, 0);
    uchar* data = new uchar[length + 1];
    fread(data, 1, length + 1, file);
    CImageFile* image = DecodeImageBuffer(data, length);
    delete[] data;
    fclose(file);
    return image;
}

// @va sym=?DecodeImageBuffer@@YAPAUCImageFile@@PAEI@Z name=DecodeImageBuffer v50=0x0043e740 v51=0x00444b50
CImageFile* __cdecl DecodeImageBuffer(uchar* data, uint size) {
    g_nImageDecodeError = 0;
    CImageFile* image = new CImagePng(data, size);
    if (!image || g_nImageDecodeError == 3) {
        delete image;
        image = new CImageGif(data, size);
    }
    if (!image || g_nImageDecodeError == 3) {
        delete image;
        image = new CImagePcx(data, size);
    }
    if (!image || g_nImageDecodeError == 3) {
        delete image;
        image = new CImageJpeg(data, size);
    }
    if (!image || g_nImageDecodeError == 3) {
        delete image;
        image = new CImageTga(data, size);
    }
    if (image && g_nImageDecodeError) {
        delete image;
        return 0;
    }
    return image;
}
