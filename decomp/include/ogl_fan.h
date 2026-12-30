#ifndef SHINE_DECOMP_OGL_FAN_H
#define SHINE_DECOMP_OGL_FAN_H

#include "ogl_types.h"

extern "C" {
extern void* g_sOGLModelBaseVtable;
extern void* g_sRenderElementBaseVtable;
extern void* g_sRenderElementBaseVtable_2009004c;
}

struct OGLEffector;
struct OGLQueuedFanHeader {
    void** vtable;
    int kind;
    int flags;
    int is_surface;
    uint field_10, field_14;
    OGLEffector* effector;
    short vertex_count, index_count;

    OGLQueuedFanHeader(void** table, int type) {
        is_surface = 0;
        vtable = table;
        kind = type;
        vertex_count = 0;
        effector = 0;
        flags = 1;
    }

    ~OGLQueuedFanHeader() { vtable = &g_sOGLModelBaseVtable; }
};

struct OGLFanInputVertex3D {
    float x, y, z;
    uint rgba;
    float u, v;
};

struct OGLFanStoredVertex3D {
    float x, y, z, u, v;
    uint rgba;
};

struct OGLQueuedFan3D : OGLQueuedFanHeader {
    OGLFanStoredVertex3D vertices[16];
    uchar indices[44];
    OGLQueuedFan3D() : OGLQueuedFanHeader(&g_sRenderElementBaseVtable, 7) {}
    int CountAndTestBoundsOutsideFrustum(float*, float*);
    static OGLQueuedFan3D queue[2048];
};
typedef char CheckFan3DSize[sizeof(OGLQueuedFan3D) == 460 ? 1 : -1];

struct OGLFanInputVertex2D {
    float x, y;
    uint rgba;
    float u, v;
};

struct OGLFanStoredVertex2D {
    float x, y, u, v;
    uint rgba;
};

struct OGLQueuedFan2D : OGLQueuedFanHeader {
    OGLFanStoredVertex2D vertices[16];
    uchar indices[44];
    OGLQueuedFan2D() : OGLQueuedFanHeader(&g_sRenderElementBaseVtable_2009004c, 8) {}
    static OGLQueuedFan2D queue[2048];
};
typedef char CheckFan2DSize[sizeof(OGLQueuedFan2D) == 396 ? 1 : -1];

#endif
