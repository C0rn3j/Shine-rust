#include "ogl_fan.h"

struct OGLQueuedFan2D : OGLQueuedFanHeader {
    uchar vertices[320];
    short indices[22];
    OGLQueuedFan2D() : OGLQueuedFanHeader(&g_sRenderElementBaseVtable_2009004c, 8) {}
    static OGLQueuedFan2D queue[2048];
};

OGLQueuedFan2D OGLQueuedFan2D::queue[2048];
