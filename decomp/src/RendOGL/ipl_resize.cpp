#include "ogl_texture.h"

// Only the pixel pointer at +0x44 is accessed through these borrowed headers.
struct IplImage {
    int header[17];
    void* imageData;
};

extern "C" {
IplImage* __stdcall iplCreateImageHeader(int, int, int, char*, char*, int, int, int, int, int,
                                         void*, void*, void*, void*);
void __stdcall iplResize(IplImage*, IplImage*, int, int, int, int, int);
void __stdcall iplDeallocateHeader(IplImage*);
}

extern "C" void __cdecl ResizeFourChannelImageWithIPL(void* dst, int width, int height,
                                                      void* src, int src_width, int src_height) {
    IplImage* from = iplCreateImageHeader(4, 0, 8, "RGB", "BGR", 0, 0, 4, src_width, src_height,
                                          0, 0, 0, 0);
    IplImage* to = iplCreateImageHeader(4, 0, 8, "RGB", "BGR", 0, 0, 4, width, height,
                                        0, 0, 0, 0);
    from->imageData = src;
    to->imageData = dst;
    iplResize(from, to, width, src_width, height, src_height, 1);
    iplDeallocateHeader(from);
    iplDeallocateHeader(to);
}
