#include "ogl_fan.h"

struct OGLQueuedFan3D : OGLQueuedFanHeader {
    uchar vertices[384];
    short indices[22];
    OGLQueuedFan3D() : OGLQueuedFanHeader(&g_sRenderElementBaseVtable, 7) {}
    static OGLQueuedFan3D queue[2048];
};

OGLQueuedFan3D OGLQueuedFan3D::queue[2048];
