#include "ogl_types.h"

struct OGLPortalFrame {
    float origin[3], axes[3][3];
};

extern "C" void __stdcall TransformPointBetweenFrames(float* point, OGLPortalFrame* from,
                                                       OGLPortalFrame* to, float* out) {
    float offset[3];
    offset[0] = point[0] - from->origin[0];
    offset[1] = point[1] - from->origin[1];
    offset[2] = point[2] - from->origin[2];
    float x = 0, y = 0, z = 0;
    for (int i = 0; i < 3; ++i) {
        float distance = offset[0] * from->axes[i][0] + offset[1] * from->axes[i][1] +
                         offset[2] * from->axes[i][2];
        x += distance * to->axes[i][0];
        y += distance * to->axes[i][1];
        z += distance * to->axes[i][2];
    }
    out[0] = x + to->origin[0];
    out[1] = y + to->origin[1];
    out[2] = z + to->origin[2];
}

struct OGLPortalSurface {
    uchar prefix[0x28];
    uint key;
};
struct OGLPortalEntry {
    OGLPortalSurface* surface;
    int entity;
};
struct OGLPortalGroup {
    uint key;
    int count;
    OGLPortalSurface* surfaces[128];
    int entity;
    uchar tail[32];
};
typedef char CheckPortalGroup[sizeof(OGLPortalGroup) == 0x22c ? 1 : -1];

extern "C" void __stdcall GroupRenderSurfacesByKeyAndEntity(OGLPortalEntry* entry, int* count,
                                                             OGLPortalGroup* groups) {
    int i;
    for (i = 0; i < *count; ++i)
        if (entry->surface->key == groups[i].key && entry->entity == groups[i].entity) break;
    if (i == *count) {
        ++*count;
        OGLPortalGroup* dest = &groups[i];
        dest->key = entry->surface->key;
        dest->count = 0;
        dest->entity = entry->entity;
    }
    OGLPortalGroup* group = &groups[i];
    if (group->count == 128) return;
    group->surfaces[group->count] = entry->surface;
    ++group->count;
}
