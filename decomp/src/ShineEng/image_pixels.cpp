#include "image_pixels.h"

extern "C" {
__declspec(dllimport) void* __cdecl malloc(unsigned);
__declspec(dllimport) void __cdecl free(void*);
__declspec(dllimport) int __cdecl _open(const char*, int, ...);
__declspec(dllimport) int __cdecl _write(int, const void*, unsigned);
__declspec(dllimport) int __cdecl _close(int);

int g_tgaSize;
unsigned char* g_tgaBuffer;
int g_tgaFile;
}

static inline void WriteTgaByte(int value) {
    g_tgaBuffer[g_tgaSize] = (unsigned char)value;
    ++g_tgaSize;
}

void __cdecl WriteTgaImageFile24(const unsigned char* pixels, int width,
                                int height, const char* filename) {
    // The dimensions go between the origin and the final two header bytes.
    unsigned char header[14] = {0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 24, 0x20};
    g_tgaBuffer = (unsigned char*)malloc(width * height * 3 + 500);
    g_tgaSize = 0;
    g_tgaFile = _open(filename, 0x8301, 0666); // binary, create, truncate, write-only

    for (int i = 0; i < 12; ++i)
        WriteTgaByte(header[i]);
    WriteTgaByte(width);
    WriteTgaByte(width >> 8);
    WriteTgaByte(height);
    WriteTgaByte(height >> 8);
    WriteTgaByte(header[12]);
    WriteTgaByte(header[13]);

    for (int y = 0; y < height; ++y) {
        for (int x = 0; x < width; ++x) {
            int red = *pixels++;
            int green = *pixels++;
            int blue = *pixels++;
            ++pixels;
            WriteTgaByte(blue);
            WriteTgaByte(green);
            WriteTgaByte(red);
        }
    }

    _write(g_tgaFile, g_tgaBuffer, g_tgaSize);
    _close(g_tgaFile);
    free(g_tgaBuffer);
}
