#include "ogl_shader_eval.h"
#include "ogl_texture.h"
#include "ogl_surface_settings.h"

extern "C" {
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)
}

template <class T>
static __forceinline void ReallocSized(OGLTArray<T>& arr, int n) {
    arr.data = 0;
    arr.capacity = arr.count = n;
    arr.Realloc();
}

template <class T>
static __forceinline void CallInitSized(OGLTArray<T>& arr, int n) {
    arr.InitializeSized(n);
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
        *surface_settings = *source->surface_settings;
    }
    int i;
    if (source->hardware_passes.count) {
        ReallocSized(hardware_passes, source->hardware_passes.count);
        for (i = 0; i < source->hardware_passes.count; ++i) {
            hardware_passes.data[i] = new OGLHardwarePass;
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
        for (i = 0; i < source->layers.count; ++i) {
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
