#ifndef SHINE_DECOMP_OGL_SHADER_EVAL_H
#define SHINE_DECOMP_OGL_SHADER_EVAL_H

#include "ogl_types.h"

union OGLPackedColor {
    uint u32;
    uchar b[4];
};

typedef char OGLPackedColor_size_check[(sizeof(OGLPackedColor) == 4) ? 1 : -1];

struct OGLSceneRenderEntry {
    uchar pad_00[0x24];
    OGLPackedColor rgba;
    uchar pad_28[0x144];
    float aRender_axis[9];
    uchar pad_190[0x1cc];
    float flStart_time;
};

typedef char OGLSceneRenderEntry_size_check[(sizeof(OGLSceneRenderEntry) == 0x360) ? 1 : -1];

struct OGLObjectTransformState {
    float aOrigin[3];
    float aBasis[9];
    float aLocal_view_origin[3];
    uchar pad_3c[0x24];
    float aModelview_matrix[16];
};

typedef char OGLObjectTransformState_size_check[(sizeof(OGLObjectTransformState) == 0xa0) ? 1 : -1];

struct OGLViewState {
    float aOrigin[3];
    float aForward[3];
};

typedef char OGLViewState_size_check[(sizeof(OGLViewState) == 0x18) ? 1 : -1];

struct OGLEffectorWaveform {
    int kind;
    float base;
    float amplitude;
    float phase;
    float frequency;
};

typedef char OGLEffectorWaveform_size_check[(sizeof(OGLEffectorWaveform) == 0x14) ? 1 : -1];

struct OGLVertexWaveDeform {
    int kind;
    OGLEffectorWaveform wave;
    float pad_18;
    float spatial_scale;
};

typedef char OGLVertexWaveDeform_size_check[(sizeof(OGLVertexWaveDeform) == 0x20) ? 1 : -1];

#define EF_NO_DEFORM_EDGES 0x8000u

struct OGLEffector {
    int pad_00[2];
    uint flags;
};

typedef char OGLEffector_size_check[(sizeof(OGLEffector) == 0x0c) ? 1 : -1];

#define OGL_WAVE_INVALID 0

struct OGLBspFogVolume {
    uchar pad_00[0x1c];
    uint packed_color;
    float density_factor;
    float color_rgb[3];
    int pad_30;
    int nFog_axis;
    int pad_38;
    OGLEffectorWaveform fog_gen_wave;
    int pad_50;
    float aPlane_normal[3];
    float flPlane_distance;
};

typedef char OGLBspFogVolume_size_check[(sizeof(OGLBspFogVolume) == 0x64) ? 1 : -1];

struct OGLRendererLightScale {
    uchar pad_00[0x4390];
    float flColor_scale;
};

#endif
