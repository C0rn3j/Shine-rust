#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_cvars.h"
#include "ogl_shader_eval.h"

extern "C" {
extern void* g_pBatch_vertex_buffer;
extern int g_batch_vertex_stride;
extern int g_batch_uv_field_offset;
extern int g_render_batch_index_count;
extern uint* g_render_batch_indices;
}
void __stdcall EffectorDrawCb_20072ba0(int);
void __cdecl EmitTriangleIndicesAsStrips(int, const uint*, void (__stdcall *)(uint));

struct OGLPixelShaderRef {
    virtual void Slot0();
    virtual void Slot1();
    virtual void Slot2();
    virtual void SetActive(int);
};

struct OGLHardwarePassBatch {
    OGLTextureLayer** layers;    // +0x00
    int layer_count;             // +0x04
    uint pad_08[7];              // +0x08
    uint state_flags;            // +0x24
    uint pad_28[4];              // +0x28
    OGLPixelShaderRef* pixel_shader; // +0x38
};

static __forceinline void SelectTextureUnit(OGLRenderer* self, int unit) {
    if (glActiveTextureARB && self->active_texture_unit != unit) {
        self->active_texture_unit = unit;
        glActiveTextureARB(0x84c0 + unit);
        glClientActiveTextureARB(0x84c0 + unit);
    }
}

// 0x20073b10: EffectorDrawCb_20073b10
extern "C" void __cdecl EffectorDrawCb_20073b10(OGLHardwarePassBatch* batch) {
    OGLRenderer* self = g_pActive_renderer;
    self->OpenGLApplyPackedRenderState(batch->state_flags);
    if (self->feature_flags & 1) {
        SelectTextureUnit(self, 1);
        glEnable(0xde1);
    }
    for (int i = 0; i < batch->layer_count; ++i) {
        batch->layers[i]->BindTextureLayerAndApplyTexgen(0, i);
        glEnableClientState(0x8078);
        glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
                          (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset + i * 8);
    }
    if (batch->pixel_shader) {
        batch->pixel_shader->SetActive(1);
    }
    uint* indices = g_render_batch_indices;
    int count = g_render_batch_index_count;
    switch (g_cvar_gl_Primitives.integer_value) {
    case 0:
        if (!glLockArraysEXT) goto draw_strips_ae;
    case 2:
        glDrawElements(4, count, 0x1405, indices);
        break;
    case 1:
    draw_strips_ae:
        EmitTriangleIndicesAsStrips(count, indices,
                                    (void (__stdcall *)(uint))glArrayElement);
        break;
    case 3:
        EmitTriangleIndicesAsStrips(count, indices,
                                    (void (__stdcall *)(uint))EffectorDrawCb_20072ba0);
        break;
    }
    for (i = 0; i < batch->layer_count; ++i) {
        batch->layers[i]->DisableTextureLayerTexgen(-1);
    }
    if (batch->pixel_shader) {
        batch->pixel_shader->SetActive(0);
    }
    if (self->feature_flags & 1) {
        SelectTextureUnit(self, 1);
        glDisable(0xde1);
        glDisableClientState(0x8078);
        SelectTextureUnit(self, 0);
    }
}
