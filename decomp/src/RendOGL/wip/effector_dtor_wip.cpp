#include "ogl_shader_eval.h"
#include "ogl_texture.h"

extern "C" {
void __cdecl RendererFreeIfNonNull(void*);
void __fastcall FreeRendererDynamicArray(void*);
}

struct OGLClientEffectDtor {
    virtual ~OGLClientEffectDtor();
};

struct OGLEffectorLayerDtor {
    OGLTArray<OGLTextureLayer*> texture_layers;
    void* fixed_rgba;
    uchar pad_10[4];
    void* deform_or_anim;
    uchar pad_18[0x20];

    ~OGLEffectorLayerDtor() {
        if (deform_or_anim) {
            RendererFreeIfNonNull(deform_or_anim);
            deform_or_anim = 0;
        }
        if (fixed_rgba) {
            RendererFreeIfNonNull(fixed_rgba);
            fixed_rgba = 0;
        }
        for (int i = 0; i < texture_layers.count; ++i) {
            if (texture_layers[i]) delete texture_layers[i];
        }
        FreeRendererDynamicArray(&texture_layers);
    }
};
typedef char CheckEffectorLayerDtorSize[sizeof(OGLEffectorLayerDtor) == 0x38 ? 1 : -1];

struct OGLEffectorHardwareGroupDtor {
    ~OGLEffectorHardwareGroupDtor();
};

struct OGLEffectorDtor {
    virtual ~OGLEffectorDtor();
    uchar pad_04[0x70];
    OGLTArray<OGLEffectorLayerDtor> layers;          // +0x74
    OGLTArray<OGLVertexWaveDeform> deformations;     // +0x80
    uchar pad_8c[0x84];
    OGLClientEffectDtor* client_effect;              // +0x110
    uchar pad_114[0x0c];
    OGLTArray<OGLEffectorHardwareGroupDtor*> groups; // +0x120
    uchar pad_12c[0x10];
    void* surface_settings;                          // +0x13c
};

// 0x20036090: DestructEffector
OGLEffectorDtor::~OGLEffectorDtor() {
    if (client_effect) {
        delete client_effect;
        client_effect = 0;
    }
    for (int i = 0; i < layers.count; ++i) {
        OGLEffectorLayerDtor* l = &layers[i];
        if (l->deform_or_anim) {
            RendererFreeIfNonNull(l->deform_or_anim);
            l->deform_or_anim = 0;
        }
        if (l->fixed_rgba) {
            RendererFreeIfNonNull(l->fixed_rgba);
            l->fixed_rgba = 0;
        }
        for (int j = 0; j < l->texture_layers.count; ++j) {
            if (l->texture_layers[j]) delete l->texture_layers[j];
        }
        FreeRendererDynamicArray(&l->texture_layers);
    }
    layers.Free();
    deformations.Free();
    for (i = 0; i < groups.count; ++i) {
        if (groups[i]) delete groups[i];
    }
    groups.Free();
    if (surface_settings) {
        RendererFreeIfNonNull(surface_settings);
        surface_settings = 0;
    }
}
