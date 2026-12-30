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
    uchar pad_360[0x8c];
    float aLocal_shadow_light_dir[3];
};

typedef char OGLSceneRenderEntry_size_check[(sizeof(OGLSceneRenderEntry) == 0x3f8) ? 1 : -1];

struct OGLObjectTransformState {
    float aOrigin[3];
    float aBasis[9];
    float aLocal_view_origin[3];
    float aLocal_sun_dir[3];
    float aSun_color[3];
    uchar pad_54[0x0c];
    float aModelview_matrix[16];
};

typedef char OGLObjectTransformState_size_check[(sizeof(OGLObjectTransformState) == 0xa0) ? 1 : -1];

struct OGLViewState {
    float aOrigin[3];
    float aForward[3];
};

typedef char OGLViewState_size_check[(sizeof(OGLViewState) == 0x18) ? 1 : -1];

enum OGLWaveformKind {
    OGL_WAVE_INVALID = 0,
    OGL_WAVE_SIN = 1,
    OGL_WAVE_SQUARE = 2,
    OGL_WAVE_TRIANGLE = 3,
    OGL_WAVE_SAWTOOTH = 4,
    OGL_WAVE_INVERSE_SAWTOOTH = 5,
    OGL_WAVE_HILL = 6,
    OGL_WAVE_INVERSE_HILL = 7
};

struct OGLEffectorWaveform {
    int kind;
    float base;
    float amplitude;
    float phase;
    float frequency;
    int clamp_mode;
};

typedef char OGLEffectorWaveform_size_check[(sizeof(OGLEffectorWaveform) == 0x18) ? 1 : -1];

struct OGLVertexWaveDeform {
    int kind;
    OGLEffectorWaveform wave;
    float spatial_scale;
};

typedef char OGLVertexWaveDeform_size_check[(sizeof(OGLVertexWaveDeform) == 0x20) ? 1 : -1];

#define EF_NO_DEFORM_EDGES 0x8000u

struct OGLEffector {
    int pad_00[2];
    uint flags;
    uchar pad_0c[0x18];
    char name[64];
};

typedef char OGLEffector_size_check[(sizeof(OGLEffector) == 0x64) ? 1 : -1];

struct OGLEngineImport {
    virtual void v0();
    virtual void v1();
    virtual void v2();
    virtual void v3();
    virtual void v4();
    virtual void v5();
    virtual void v6();
    virtual void v7();
    virtual void v8();
    virtual void v9();
    virtual void v10();
    virtual void v11();
    virtual void v12();
    virtual void v13();
    virtual void v14();
    virtual void v15();
    virtual void __cdecl Printf(const char* fmt, ...);
};

#define RFI_DISABLE_SUN_SPECULAR 0x1000u

struct OGLDynamicLight {
    uchar pad_00[0x18];
    float flRadiusSq;
    uchar pad_1c[0x0c];
    float local_position[3];
    uchar flags;
    uchar pad_35[3];
};

typedef char OGLDynamicLight_size_check[(sizeof(OGLDynamicLight) == 0x38) ? 1 : -1];

struct OGLBspFogVolume {
    uchar pad_00[0x1c];
    uint packed_color;
    float density_factor;
    float color_rgb[3];
    int pad_30;
    int nFog_axis;
    int pad_38;
    OGLEffectorWaveform fog_gen_wave;
    float aPlane_normal[3];
    float flPlane_distance;
};

typedef char OGLBspFogVolume_size_check[(sizeof(OGLBspFogVolume) == 0x64) ? 1 : -1];

struct OGLRendererLightScale {
    uchar pad_00[0x4390];
    float flColor_scale;
};

#endif
