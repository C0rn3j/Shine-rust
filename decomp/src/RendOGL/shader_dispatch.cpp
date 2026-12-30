#include "ogl_shader_eval.h"
#include "ogl_texture.h"
#include "ogl_cvars.h"

extern "C" {
extern OGLEffector* g_pCurrent_batch_effector;
extern OGLEffectorLayer *g_pCurrent_batch_layers, g_aTemp_effector_layers[32];
extern void* g_pBatch_vertex_buffer;
extern int g_batch_uv_field_offset, g_batch_vertex_stride, g_render_batch_vertex_count;
extern float *g_batch_separate_uv_array, *g_batch_separate_lightmap_uv_array;
typedef void (__cdecl *Deform)(OGLVertexWaveDeform*);
Deform g_pfnDeform_bulge, g_pfnDeform_wave, g_pfnDeform_squeeze, g_pfnDeform_from_center;
typedef void (__cdecl *GenerateUV)(int);
typedef void (__cdecl *ModifyUV)(void*, int);
GenerateUV DAT_204ff3f8, DAT_204ff3fc, DAT_204ff400;
ModifyUV DAT_204ff404, DAT_204ff40c, DAT_204ff410, DAT_204ff414, DAT_204ff418, DAT_204ff41c;
void (__cdecl *DAT_204ff408)(float, int);
void (__cdecl *DAT_204ff43c)();

void __cdecl ApplyEffectorVertexDeformations() {
    OGLEffector* effect = g_pCurrent_batch_effector;
    for (int i = 0; i < effect->vertex_deformations.count; ++i) {
        OGLVertexWaveDeform* deform = &effect->vertex_deformations[i];
        switch (deform->kind) {
        case 1: g_pfnDeform_bulge(deform); break;
        case 2: g_pfnDeform_wave(deform); break;
        case 4: g_pfnDeform_from_center(deform); break;
        case 3: g_pfnDeform_squeeze(deform); break;
        default:
            g_pEngine_import->methods->fatal(g_pEngine_import, "Unknown deform type %d in Effector '%s'\n",
                                            deform->kind, effect->name);
        }
    }
}

static inline void CopyUV(int unit, float*& source) {
    float* dest = (float*)((uchar*)g_pBatch_vertex_buffer + g_batch_uv_field_offset) + unit * 2;
    if (g_render_batch_vertex_count <= 0) return;
    float* input = source;
    for (int i = 0, count = g_render_batch_vertex_count; i < count; ++i) {
        dest[0] = input[0];
        dest[1] = input[1];
        dest = (float*)((uchar*)dest + g_batch_vertex_stride);
        input += 2;
    }
}

void __stdcall GenerateAndModifyLayerTexcoords(OGLEffectorLayer* layer) {
    OGLEffector* effect = g_pCurrent_batch_effector;
    for (int i = 0; i < layer->texture_layers.count; ++i) {
        OGLTextureLayer* map = layer->texture_layers[i];
        if (!map->current_texture || map->texgen[1] > 7) continue;
        switch (map->texgen[1]) {
        case 0:
        case 6: break;
        case 2: CopyUV(i, g_batch_separate_uv_array); break;
        case 1: CopyUV(i, g_batch_separate_lightmap_uv_array); break;
        case 3: DAT_204ff3f8(i); break;
        case 4: DAT_204ff3fc(i); break;
        case 5: DAT_204ff400(i); break;
        default:
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "ERROR: invalid eGenTC '%d' specified for Effector\n", map->texgen[1]);
        }
        for (int j = 0; j < map->modifiers.count; ++j) {
            int* mod = (int*)map->modifiers[j];
            switch (*mod) {
            case 0: break;
            case 2: DAT_204ff404(mod + 1, i); break;
            case 3: DAT_204ff410(mod + 1, i); break;
            case 4: DAT_204ff414(mod + 1, i); break;
            case 5: DAT_204ff40c(mod + 1, i); break;
            case 6: DAT_204ff418(mod + 1, i); break;
            case 1: DAT_204ff41c(mod + 1, i); break;
            case 7: DAT_204ff408(*(float*)(mod + 1), i); break;
            default:
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "ERROR: unknown TexEval '%d' in Effector '%s'\n", *mod, effect->name);
            }
        }
    }
}

void __cdecl DispatchConditionalDefaultEffectorCallback() {
    if (g_pCurrent_batch_layers == g_aTemp_effector_layers && !g_cvar_r_FogNoTess.integer_value)
        DAT_204ff43c();
}
}
