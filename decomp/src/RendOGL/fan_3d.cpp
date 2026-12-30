#include "ogl_fan.h"

OGLQueuedFan3D OGLQueuedFan3D::queue[2048];

// 0x200294b0: CloneRenderElementType7
OGLQueuedFan3D* __fastcall CloneRenderElementType7(OGLQueuedFan3D* src) {
    OGLQueuedFan3D* dst = new OGLQueuedFan3D();
    dst->kind = src->kind;
    dst->flags = src->flags;
    dst->is_surface = src->is_surface;
    dst->field_10 = src->field_10;
    dst->field_14 = src->field_14;
    dst->effector = src->effector;
    dst->vertex_count = src->vertex_count;
    dst->index_count = src->index_count;
    for (int i = 0; i < 16; ++i)
        dst->vertices[i] = src->vertices[i];
    for (uint j = 0; j < 42; ++j)
        dst->indices[j] = src->indices[j];
    return dst;
}
