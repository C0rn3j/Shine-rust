#include "ogl_shader_eval.h"
#include "ogl_texture.h"

extern "C" {
void __cdecl RendererFreeIfNonNull(void*);
void __fastcall FreeRendererDynamicArray(void*);
}

// 0x20036090: DestructEffector
OGLEffector::~OGLEffector() {
    if (client_effect) {
        delete client_effect;
        client_effect = 0;
    }
    for (int i = 0; i < layers.count; ++i) {
        OGLEffectorLayer* layer = &layers[i];
        if (layer->alpha_gen_wave) {
            RendererFreeIfNonNull(layer->alpha_gen_wave);
            layer->alpha_gen_wave = 0;
        }
        if (layer->rgb_gen_wave) {
            RendererFreeIfNonNull(layer->rgb_gen_wave);
            layer->rgb_gen_wave = 0;
        }
        for (int j = 0; j < layer->texture_layers.Count(); ++j) {
            delete layer->texture_layers.data[j];
        }
        FreeRendererDynamicArray(&layer->texture_layers);
    }
    layers.Free();
    vertex_deformations.Free();
    for (i = 0; i < hardware_passes.Count(); ++i) {
        delete hardware_passes[i];
    }
    hardware_passes.Free();
    if (surface_settings) {
        RendererFreeIfNonNull(surface_settings);
        surface_settings = 0;
    }
}
