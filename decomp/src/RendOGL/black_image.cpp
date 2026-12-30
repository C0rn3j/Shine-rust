#include "ogl_types.h"

struct OGLOpaqueBlackImage {
    uint pixels[128 * 128];

    OGLOpaqueBlackImage() {
        for (int i = 0; i < 128 * 128; ++i)
            pixels[i] = 0xff000000u;
    }
};

extern "C" {
OGLOpaqueBlackImage g_aDefault_opaque_black_image;
}
