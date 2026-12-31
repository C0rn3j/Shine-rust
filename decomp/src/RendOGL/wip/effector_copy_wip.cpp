#include "ogl_shader_eval.h"
#include "ogl_texture.h"
#include "ogl_color.h"

extern "C" {
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)
}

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

struct OGLHardwarePassCopy {
    OGLTArray<OGLEffectorHardwarePassEntry> entries;
    void* hardware_program;
    __forceinline OGLHardwarePassCopy() : hardware_program(0) {}
};

template <class T>
static __forceinline void ReallocSized(OGLTArray<T>& arr, int n) {
    arr.data = 0;
    arr.count = arr.capacity = n;
    arr.Realloc();
}

template <class T>
static __forceinline void CallInitSized(OGLTArray<T>& arr, int n) {
    arr.InitializeSized(n);
}

static __forceinline void CopySurfaceColor(OGLColorRGBA& dst, const OGLColorRGBA& src) {
    dst = src;
}

#pragma inline_depth(1)
// 0x200362b0: OGLEffector::CopyEffectorDeep
OGLEffector* OGLEffector::CopyEffectorDeep(OGLEffector* source) {
    memcpy(this, source, sizeof(*this));
    if (source->client_effect) {
        client_effect = source->client_effect->CloneRenderElementBase();
    }
    if (source->surface_settings) {
        surface_settings = (OGLEffectorSurfaceSettings*)operator new(sizeof(OGLEffectorSurfaceSettings));
        OGLEffectorSurfaceSettings* dst = surface_settings;
        OGLEffectorSurfaceSettings* src = source->surface_settings;
        dst->lightmap_resolution = src->lightmap_resolution;
        dst->surface_flags = src->surface_flags;
        dst->contents = src->contents;
        for (uint i = 0; i < 64; ++i) dst->map_texture[i] = src->map_texture[i];
        dst->no_sky_light = src->no_sky_light;
        dst->surface_light = src->surface_light;
        CopySurfaceColor(dst->surface_color, src->surface_color);
        dst->surface_light_style = src->surface_light_style;
        for (i = 0; i < 128; ++i) dst->sun_parameters[i] = src->sun_parameters[i];
        dst->lf_per_pixel = src->lf_per_pixel;
        dst->lf_normalized_color = src->lf_normalized_color;
        dst->lf_scale = src->lf_scale;
        dst->lf_function = src->lf_function;
        dst->lf_type = src->lf_type;
        for (int j = 0; j < 3; ++j) dst->mins[j] = src->mins[j];
        for (j = 0; j < 3; ++j) dst->maxs[j] = src->maxs[j];
    }
    if (source->hardware_passes.count) {
        ReallocSized(hardware_passes, source->hardware_passes.count);
        for (int i = 0; i < source->hardware_passes.count; ++i) {
            hardware_passes.data[i] = (OGLHardwarePass*)new OGLHardwarePassCopy;
            OGLHardwarePass* src = source->hardware_passes.data[i];
            OGLHardwarePass* dst = hardware_passes.data[i];
            *dst = *src;
            if (src->entries.count) {
                CallInitSized(dst->entries, src->entries.count);
                for (int j = 0; j < src->entries.count; ++j) {
                    dst->entries.data[j] = src->entries.data[j];
                }
            }
        }
    }
    if (source->layers.count) {
        ReallocSized(layers, source->layers.count);
        for (int i = 0; i < source->layers.count; ++i) {
            OGLEffectorLayer& src = source->layers.data[i];
            OGLEffectorLayer& dst = layers.data[i];
            dst = src;
            if (src.alpha_gen_wave) {
                dst.alpha_gen_wave = new OGLEffectorWaveform;
                *dst.alpha_gen_wave = *src.alpha_gen_wave;
            }
            if (src.rgb_gen_wave) {
                dst.rgb_gen_wave = new OGLEffectorWaveform;
                *dst.rgb_gen_wave = *src.rgb_gen_wave;
            }
            CallInitSized(dst.texture_layers, 0);
            if (src.texture_layers.count) {
                dst.texture_layers.AppendNewTextureLayers(src.texture_layers.count);
                for (int j = 0; j < src.texture_layers.count; ++j) {
                    src.texture_layers.data[j]->CopyTextureLayerDeep(dst.texture_layers.data[j]);
                }
            }
        }
    }
    if (source->vertex_deformations.count) {
        ReallocSized(vertex_deformations, source->vertex_deformations.count);
        memcpy(vertex_deformations.data, source->vertex_deformations.data,
               vertex_deformations.count * sizeof(OGLVertexWaveDeform));
    }
    return this;
}
