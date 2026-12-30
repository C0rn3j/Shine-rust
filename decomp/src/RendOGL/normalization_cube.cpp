#include "ogl_texture.h"
#include "ogl_calls.h"

extern "C" double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

extern "C" void __cdecl GenerateNormalizationCubeMap(int size) {
    uchar* pixels = AllocateTextureBytes(size * size * 3);
    glTexParameteri(0x8513, 0x2802, 0x812f);
    glTexParameteri(0x8513, 0x2803, 0x812f);
    glTexParameteri(0x8513, 0x2800, 0x2601);
    glTexParameteri(0x8513, 0x2801, 0x2601);
    for (int face = 0; face < 6; ++face) {
        float n[3];
        for (int row = 0; row < size; ++row) {
            for (int col = 0; col < size; ++col) {
                float t = (float)(2 * ((row + 0.5) / (float)size) - 1);
                float s = (float)(2 * ((col + 0.5) / (float)size) - 1);
                switch (face) {
                case 0: n[0] = 1;  n[1] = -t; n[2] = -s; break;
                case 1: n[0] = -1; n[1] = -t; n[2] = s;  break;
                case 2: n[0] = s;  n[1] = 1;  n[2] = t;  break;
                case 3: n[0] = s;  n[1] = -1; n[2] = -t; break;
                case 4: n[0] = s;  n[1] = -t; n[2] = 1;  break;
                case 5: n[0] = -s; n[1] = -t; n[2] = -1; break;
                }
                float inv = (float)(1.0 / sqrt(n[0]*n[0] + n[1]*n[1] + n[2]*n[2]));
                n[0] *= inv;
                n[1] *= inv;
                n[2] *= inv;
                uchar* dest = pixels + (row * size + col) * 3;
                dest[0] = (uchar)(n[0] * 127.0f + 128.0f);
                dest[1] = (uchar)(n[1] * 127.0f + 128.0f);
                dest[2] = (uchar)(n[2] * 127.0f + 128.0f);
            }
        }
        glTexImage2D(0x8515 + face, 0, 0x8051, size, size, 0, 0x1907, 0x1401, pixels);
    }
    if (pixels) g_ppMemory_allocator->free_allocation(pixels);
}
