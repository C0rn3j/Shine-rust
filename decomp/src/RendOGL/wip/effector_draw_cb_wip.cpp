#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_cvars.h"
#include "ogl_shader_eval.h"

struct OGLAnimBlendSpan {
    uchar pad_00[0x0c];
    int value;
};
typedef char CheckAnimBlendSpanSize[sizeof(OGLAnimBlendSpan) == 16 ? 1 : -1];

struct OGLAnimBlendTex {
    uchar pad_00[0xc4];
    OGLAnimBlendSpan* head;
};

struct OGLAnimBlendLayer {
    OGLAnimBlendTex* texture;
    int BindTextureLayerAndApplyTexgen(int unit, int flags);
    void DisableTextureLayerTexgen(int flags);
};

struct OGLAnimBlendBatch {
    OGLAnimBlendLayer** layers;
    uchar pad_04[0x20];
    uint state_flags;
    uchar pad_28[0x0c];
    int skip_zero_alpha;
};

extern "C" {
extern void* g_pBatch_vertex_buffer;
extern void* g_pBatch_vertex_buffer_base;
extern int g_batch_vertex_stride;
extern int g_batch_color_field_offset;
extern int g_batch_uv_field_offset;
extern int g_render_batch_index_count;
extern uint* g_render_batch_indices;
extern int g_bStage_vertex_alpha_zero;
extern int DAT_205427a4;
extern OGLAnimBlendTex* g_apAnim_poly_blend_texture_buckets[];
void __stdcall EffectorDrawCb_20072ba0(uint index);
void __cdecl EmitTriangleIndicesAsStrips(int count, const uint* indices, void (__stdcall *emit_index)(uint));
}

static __forceinline void DrawBatchPrimitivesReturn(int count, const uint* indices) {
    switch (g_cvar_gl_Primitives.integer_value) {
    case 0:
        if (!g_pfnActive_LogGlLockArraysEXT) goto strips;
    case 2:
        glDrawElements(4, count, 0x1405, indices);
        break;
    case 1:
    strips:
        EmitTriangleIndicesAsStrips(count, indices,
            (void (__stdcall *)(uint))g_pfnActive_LogGlArrayElement);
        break;
    case 3:
        EmitTriangleIndicesAsStrips(count, indices,
            (void (__stdcall *)(uint))EffectorDrawCb_20072ba0);
        break;
    }
}

extern "C" void __cdecl EffectorDrawCb_20072930(OGLAnimBlendBatch* batch) {
    int bucket = DAT_205427a4;
    if (batch->skip_zero_alpha && g_bStage_vertex_alpha_zero)
        return;

    glColorPointer(4, 0x1401, g_batch_vertex_stride,
        (uchar*)g_pBatch_vertex_buffer + g_batch_color_field_offset);
    glTexCoordPointer(2, 0x1406, g_batch_vertex_stride,
        (uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset);

    if (batch->state_flags & 0x800000) {
        for (int i = 0; i < 32; i++) {
            OGLAnimBlendTex* tex = g_apAnim_poly_blend_texture_buckets[bucket * 32 + i];
            if (!tex) return;
            if (!tex->head) continue;
            batch->layers[0]->texture = tex;
            if (!batch->layers[0]->BindTextureLayerAndApplyTexgen(0, -1))
                continue;
            g_pActive_renderer->OpenGLApplyPackedRenderState(batch->state_flags);
            OGLAnimBlendSpan* span = tex->head;
            for (;;) {
                uint* indices = g_render_batch_indices + span[1].value;
                int count = 0;
                int verts = 0;
                int base_idx = span - (OGLAnimBlendSpan*)g_pBatch_vertex_buffer_base;
                OGLAnimBlendSpan* cur;
                do {
                    cur = span + verts;
                    verts += cur[0].value;
                    count += cur[2].value;
                } while (cur[3].value && base_idx + verts == cur[3].value);
                switch (g_cvar_gl_Primitives.integer_value) {
                case 0:
                    if (g_pfnActive_LogGlLockArraysEXT) {
                        glDrawElements(4, count, 0x1405, indices);
                        break;
                    }
                    EmitTriangleIndicesAsStrips(count, indices,
                        (void (__stdcall *)(uint))g_pfnActive_LogGlArrayElement);
                    break;
                case 1:
                    EmitTriangleIndicesAsStrips(count, indices,
                        (void (__stdcall *)(uint))g_pfnActive_LogGlArrayElement);
                    break;
                case 2:
                    glDrawElements(4, count, 0x1405, indices);
                    break;
                case 3:
                    EmitTriangleIndicesAsStrips(count, indices,
                        (void (__stdcall *)(uint))EffectorDrawCb_20072ba0);
                    break;
                }
                if (!cur[3].value)
                    break;
                span = (OGLAnimBlendSpan*)g_pBatch_vertex_buffer_base + cur[3].value;
            }
        }
        return;
    }

    if (!batch->layers[0]->BindTextureLayerAndApplyTexgen(0, -1))
        return;
    g_pActive_renderer->OpenGLApplyPackedRenderState(batch->state_flags);
    DrawBatchPrimitivesReturn(g_render_batch_index_count, g_render_batch_indices);
    batch->layers[0]->DisableTextureLayerTexgen(-1);
}
