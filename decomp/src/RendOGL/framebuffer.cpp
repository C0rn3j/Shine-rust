#include "ogl_renderer.h"
#include "ogl_calls.h"

extern "C" void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)

void OGLRenderer::ReadFramebufferRgbaFlipped(uchar* pixels) {
    try {
        glReadPixels(0, 0, video_width, video_height, 0x1908, 0x1401, pixels);
        int count = video_width * video_height;
        uchar* flipped = new uchar[count * 4];
        int src = 0, dst = video_height - 1;
        for (int i = 0; i < video_height; ++i) {
            memcpy(flipped + dst * video_width * 4, pixels + src * video_width * 4, video_width * 4);
            ++src;
            --dst;
        }
        memcpy(pixels, flipped, count * 4);
        delete[] flipped;
        if (feature_flags & 0x10) {
            uchar *in = pixels, *out = pixels;
            for (int y = 0; y < video_height; ++y) {
                for (int x = 0; x < video_width; ++x) {
                    int r = gamma_table[in[0]], g = gamma_table[in[1]], b = gamma_table[in[2]];
                    out[0] = (uchar)r;
                    out[1] = (uchar)g;
                    out[2] = (uchar)b;
                    out += 4;
                    in += 4;
                }
            }
        }
    } OGL_CATCH("CRender3DOpenGL::mfReadPixels")
}
