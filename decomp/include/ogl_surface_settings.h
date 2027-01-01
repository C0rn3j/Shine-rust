#ifndef SHINE_DECOMP_OGL_SURFACE_SETTINGS_H
#define SHINE_DECOMP_OGL_SURFACE_SETTINGS_H

#include "ogl_types.h"
#include "ogl_color.h"

struct OGLEffectorSurfaceSettings {
    int lightmap_resolution;
    uint surface_flags, contents;
    char map_texture[64];
    int no_sky_light;
    float surface_light;
    OGLColorRGBA surface_color;
    int surface_light_style;
    char sun_parameters[128];
    int lf_per_pixel, lf_normalized_color;
    float lf_scale;
    int lf_function, lf_type;
    float mins[3], maxs[3];
};
typedef char CheckSurfaceSettings[sizeof(OGLEffectorSurfaceSettings) == 0x114 ? 1 : -1];

#endif
