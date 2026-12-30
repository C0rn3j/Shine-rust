#ifndef SHINE_ENGINE_IMAGE_PIXELS_H
#define SHINE_ENGINE_IMAGE_PIXELS_H

// Input rows start at the top. Each pixel supplies R, G, B and one ignored byte.
extern "C" void __cdecl WriteTgaImageFile24(const unsigned char* pixels, int width,
                                          int height, const char* filename);

#endif
