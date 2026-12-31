#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_cvars.h"
#include "ogl_shader_eval.h"

struct OGLVarFenceSlot {
    uint fence;
    void* buffer;
};

extern "C" {
extern OGLEffectorLayer* g_pCurrent_batch_layers;
extern OGLEffectorLayer g_aTemp_effector_layers[32];
extern int g_nCurrent_batch_layer_count;
extern int g_render_batch_index_count;
extern int g_render_batch_vertex_count;
extern OGLEffector* g_pCurrent_batch_effector;
extern int g_nBatch_var_flag_90;
extern int g_nBatch_reset_20542594;
extern int g_nBatch_reset_204ff554;
extern OGLBspFogVolume* g_pCurrent_batch_fog_volume;
extern int g_nBatch_reset_205427d4;
extern int g_nBatch_flag_204ff4b8;
extern int g_nVar_fence_count;
extern int g_nCurrent_var_fence_slot;
extern int g_nTotal_var_fences_issued;
extern OGLVarFenceSlot g_aVar_fences[17];
extern void* g_pBatch_vertex_buffer;
extern void* g_pBatch_vertex_write_ptr;
extern uint g_batch_vertex_format_flags;
extern int g_batch_vertex_stride;
extern int g_batch_color_field_offset;
extern int g_batch_uv_field_offset;
extern int g_nDefault_batch_vertex_stride;
extern int g_nDefault_batch_color_offset;
extern int g_nDefault_batch_uv_offset;
extern OGLRenderer* g_pRenderer;
void __cdecl RendererFreeIfNonNull(void*);
}

// 0x2006f980: BeginEffectorRenderBuffers
extern "C" void __cdecl BeginEffectorRenderBuffers(OGLEffector* effector) {
    if (g_pCurrent_batch_layers == g_aTemp_effector_layers) {
        for (int i = 0; i < g_nCurrent_batch_layer_count; ++i) {
            OGLEffectorLayer* layer = &g_pCurrent_batch_layers[i];
            if (layer->is_temp_copy) {
                if (layer->alpha_gen_wave) {
                    RendererFreeIfNonNull(layer->alpha_gen_wave);
                    layer->alpha_gen_wave = 0;
                }
                if (layer->rgb_gen_wave) {
                    RendererFreeIfNonNull(layer->rgb_gen_wave);
                    layer->rgb_gen_wave = 0;
                }
                for (int j = 0; j < layer->texture_layers.count; ++j) {
                    OGLTextureLayer* tex = layer->texture_layers.data[j];
                    if (tex) {
                        tex->~OGLTextureLayer();
                        RendererFreeIfNonNull(tex);
                    }
                }
                if (layer->texture_layers.data) {
                    g_ppMemory_allocator->free_allocation(layer->texture_layers.data);
                    layer->texture_layers.data = 0;
                }
                layer->texture_layers.capacity = 0;
                layer->texture_layers.count = 0;
            }
        }
    }
    g_render_batch_index_count = 0;
    g_render_batch_vertex_count = 0;
    g_pCurrent_batch_effector = effector;
    g_nBatch_var_flag_90 = 0;
    g_nBatch_reset_20542594 = 0;
    g_pCurrent_batch_layers = effector->layers.data;
    g_nBatch_reset_204ff554 = 0;
    g_pCurrent_batch_fog_volume = 0;
    g_nCurrent_batch_layer_count = effector->layers.count;
    g_nBatch_reset_205427d4 = 0;
    g_nBatch_flag_204ff4b8 = 1;
    if (g_nVar_fence_count) {
        if (effector->render_flags & 1) {
            if (!g_nCurrent_var_fence_slot) {
                glEnableClientState(0x851d);
            }
            ++g_pRenderer->batch_counters.fences;
            int slot = g_nTotal_var_fences_issued % 16 + 1;
            if (g_nTotal_var_fences_issued >= g_nVar_fence_count) {
                if (!((uchar (__stdcall *)(uint))g_pfnActive_LogGlTestFenceNV)(g_aVar_fences[slot].fence)) {
                    ++g_pRenderer->batch_counters.unfinished_fences;
                    ((void (__stdcall *)(uint))g_pfnActive_LogGlFinishFenceNV)(g_aVar_fences[slot].fence);
                }
            }
            g_pBatch_vertex_buffer = g_aVar_fences[slot].buffer;
            g_nCurrent_var_fence_slot = slot;
            ++g_nTotal_var_fences_issued;
        } else if (g_nCurrent_var_fence_slot) {
            glDisableClientState(0x851d);
            g_nCurrent_var_fence_slot = 0;
            g_pBatch_vertex_buffer = g_aVar_fences[0].buffer;
        }
    }
    uint vf = effector->vertex_format_flags;
    if ((int)vf < 0x20 && g_cvar_r_ShowNormals.integer_value) {
        vf += 0x20;
    }
    g_batch_vertex_format_flags = vf;
    g_batch_vertex_stride = g_nDefault_batch_vertex_stride;
    g_batch_color_field_offset = g_nDefault_batch_color_offset;
    g_batch_uv_field_offset = g_nDefault_batch_uv_offset;
    g_pBatch_vertex_write_ptr = g_pBatch_vertex_buffer;
}
