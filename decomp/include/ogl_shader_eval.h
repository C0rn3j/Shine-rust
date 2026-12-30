#ifndef SHINE_DECOMP_OGL_SHADER_EVAL_H
#define SHINE_DECOMP_OGL_SHADER_EVAL_H

#include "ogl_scene_entry.h"
#include "ogl_view.h"
#include "ogl_array.h"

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

struct OGLEffectorLayer;
struct OGLEffector;
struct OGLBspSurfaceLightmap;
struct OGLClientEffect {
    virtual ~OGLClientEffect() {}
    virtual void Slot04();
    virtual int Slot08(uint, uint);
    virtual int Slot0c(uint);
    virtual void AccumulateLightMask(uint);
    virtual void QueueSurface(OGLBspSurfaceLightmap*);
    virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
    virtual void* EmitInstance(int, int, int);
    virtual OGLClientEffect* CloneRenderElementBase();
    virtual void CopyRenderElementPlane(OGLPlane*);
    virtual void ComputeCenter(float*);
    virtual int TransformElementMatrixRows(float*, float*, float*, float*, int);
    virtual int UpdateStages(OGLEffector*, OGLSceneRenderEntry*, float);
    virtual void DrawWithLayer(void*, OGLEffectorLayer*);
    virtual void CompileDisplayList();
    virtual int ParseParameters(OGLEffector*, char*);
    int kind, active, is_surface;
    uint light_mask;
    int light_frame;
    OGLClientEffect() {
        kind = 0;
        active = 0;
        is_surface = 0;
    }
};
typedef char CheckClientEffect[sizeof(OGLClientEffect) == 24 ? 1 : -1];

struct OGLEffectorFog {
    float color[4];
    int axis;
    float density;
    OGLEffectorWaveform wave;
};
typedef char CheckEffectorFog[sizeof(OGLEffectorFog) == 48 ? 1 : -1];

struct OGLEffector {
    virtual int SunFlaresUpdateStageFrames(OGLSceneRenderEntry*, float);
    uint render_sort_key;
    uint flags;
    uint render_flags;
    int cull_mode, vertex_format_flags, sort_order, index, media_type;
    char name[64];
    uchar pad_64[0xc];
    void* draw_routine;
    OGLTArray<OGLEffectorLayer> layers;
    OGLTArray<OGLVertexWaveDeform> vertex_deformations;
    uchar pad_8c[0x54];
    OGLEffectorFog fog;
    OGLClientEffect* client_effect;
    void *sound_environment, *material;
    struct OGLLightMaterial* light_material;
    OGLTArray<struct OGLHardwarePass*> hardware_passes;
    struct OGLEffectorSurfaceSettings* surface_settings;
    ~OGLEffector();
    OGLEffector* CopyEffectorDeep(OGLEffector*);
};

typedef char OGLEffector_size_check[(sizeof(OGLEffector) == 0x130) ? 1 : -1];

#define RFI_DISABLE_SUN_SPECULAR 0x1000u

struct OGLBspFogVolume {
    int source_brush_index;
    float bounds_min[3], bounds_max[3];
    uint packed_color;
    float density_factor;
    OGLEffectorFog settings;
    float aPlane_normal[3];
    float flPlane_distance;
};

typedef char OGLBspFogVolume_size_check[(sizeof(OGLBspFogVolume) == 0x64) ? 1 : -1];

struct OGLRendererLightScale {
    uchar pad_00[0x4390];
    float flColor_scale;
};

#endif
