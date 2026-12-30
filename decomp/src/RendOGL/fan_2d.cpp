#include "ogl_fan.h"

OGLQueuedFan2D OGLQueuedFan2D::queue[2048];

// 0x20029970: CloneRenderElementType8
OGLQueuedFan2D* __fastcall CloneRenderElementType8(OGLQueuedFan2D* src) {
    OGLQueuedFan2D* dst = new OGLQueuedFan2D();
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
