#ifndef SHINE_DECOMP_OGL_LIGHTMAP_H
#define SHINE_DECOMP_OGL_LIGHTMAP_H

#include "ogl_texture.h"

struct OGLSurfaceStyle {
    int index;
    float rgb[3];
    uchar samples[36];
};
struct OGLBspSurfaceLightmap {
    uchar unknown[8];
    OGLEffector* effector;
    struct Element { void* vtable; int type; } *element;
    int fog;
    uint flags;
    OGLTextureInfo* texture;
    int lightmap_index, style_count;
    OGLSurfaceStyle* styles;
    void *plane, *client;
    OGLBspSurfaceLightmap* queued_next;
};
struct OGLBspLightmapWorld {
    uchar before_surfaces[0x188];
    int surface_count;
    OGLBspSurfaceLightmap* surfaces;
};
struct OGLRenderFrameInput {
    uchar viewport_and_view[0x70];
    int frame_count;
    float frame_delta, scene_time;
    uint flags;
    uchar* area_mask;
    float (*lightstyle_colors)[4];
    uchar scene[0x34];
    int result;
};
typedef char CheckLightmapStyle[sizeof(OGLSurfaceStyle) == 52 ? 1 : -1];
typedef char CheckLightmapSurface[sizeof(OGLBspSurfaceLightmap) == 52 ? 1 : -1];
typedef char CheckRenderFrame[sizeof(OGLRenderFrameInput) == 192 ? 1 : -1];

extern "C" {
extern OGLRenderFrameInput g_OGLRenderFrameInput;
extern int g_nLightmap_build_mode;
extern OGLBspSurfaceLightmap* g_aDirty_lightmap_surface_heads[512];
extern OGLTextureInfo* g_aLightmap_texture_records[512];
extern int g_nLightmap_texture_count;
}

#endif
