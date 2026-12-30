#ifndef SHINE_DECOMP_OGL_VIEW_H
#define SHINE_DECOMP_OGL_VIEW_H

#include "ogl_types.h"

struct OGLObjectTransformState {
    float aOrigin[3];
    float aBasis[9];
    float aLocal_view_origin[3];
    float aLocal_sun_dir[3];
    float aSun_color[3];
    uchar pad_54[0x0c];
    float aModelview_matrix[16];
};
typedef char OGLObjectTransformState_size_check[sizeof(OGLObjectTransformState) == 0xa0 ? 1 : -1];

struct OGLViewState {
    float aOrigin[3], aForward[3], right[3], up[3];
    OGLObjectTransformState world;
    float visibility_origin[3];
    uint flags;
    OGLPlane mirror_plane;
    short viewport_x, viewport_y, viewport_width, viewport_height;
    float cull_mins[3], cull_maxs[3], projection_matrix[16];
    OGLPlane frustum_planes[4];
};
typedef char OGLViewState_size_check[sizeof(OGLViewState) == 0x1a4 ? 1 : -1];

struct OGLDynamicLight {
    float world_position[3], color_rgb[3];
    float radius;
    uchar pad_1c[0x0c];
    float local_position[3];
    uint flags;
};
typedef char OGLDynamicLight_size_check[sizeof(OGLDynamicLight) == 0x38 ? 1 : -1];

extern "C" {
extern OGLViewState g_OGLViewState, g_OGLSavedViewState;
extern OGLObjectTransformState g_OGLObjectTransformState;
extern int g_nActive_dlight_count;
extern float g_aGlobal_sun_dir[3];
void __cdecl TransformPointToClipCoordinates(float*, float*, float*, float*, float*);
void __cdecl ProjectClipPointToViewport(float*, void*, float*, float*);
}

#endif
