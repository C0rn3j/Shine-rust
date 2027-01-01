#include "ogl_renderer.h"
#include "ogl_cvars.h"
#include "ogl_shader_eval.h"
#include "ogl_fast_math.h"

extern "C" {
extern float g_aWave_sin_table[1024];
extern float g_aWave_square_table[1024];
extern float g_aWave_triangle_table[1024];
extern float g_flRender_frame_delta;
extern float* g_pBatch_vertex_buffer;
extern float* g_pBatch_vertex_buffer_base;
extern int g_batch_vertex_stride;
extern int g_render_batch_vertex_count;
extern OGLEffector* g_pCurrent_batch_effector;

// 0x200432f0: RB_CalcDeformVertexes (Q3 tr_shade_calc.c)
void __cdecl DeformVerticesAlongNormalsWave(OGLVertexWaveDeform* deform) {
    float scale;
    int i;
    float* xyz;
    float* normal;
    float amplitude;

    if (deform->wave.frequency == 0.0f) {
        // All three cases use the sine table at zero frequency. VC6 merges the assignments.
        switch (deform->wave.kind) {
        case OGL_WAVE_SIN:
            amplitude = g_cvar_r_WaveScale.numeric_value * deform->wave.amplitude;
            break;
        case OGL_WAVE_SQUARE:
            amplitude = g_cvar_r_WaveScale.numeric_value * deform->wave.amplitude;
            break;
        case OGL_WAVE_TRIANGLE:
            amplitude = g_cvar_r_WaveScale.numeric_value * deform->wave.amplitude;
            break;
        default:
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "ERROR: fWaveDeform_C called with invalid function '%d' in Effector '%s'\n",
                deform->wave.kind, g_pCurrent_batch_effector->name);
            break;
        }
        int idx = (int)(deform->wave.phase * 1024.0);
        scale = (g_aWave_sin_table[idx & 0x3ff] + deform->wave.base) * amplitude;
        xyz = g_pBatch_vertex_buffer;
        normal = g_pBatch_vertex_buffer_base;
        if (!(g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES)) {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                xyz[0] += scale * normal[0];
                xyz[1] += scale * normal[1];
                xyz[2] += scale * normal[2];
            }
        } else {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                if (*(int*)&normal[3] == 0) {
                    xyz[0] += scale * normal[0];
                    xyz[1] += scale * normal[1];
                    xyz[2] += scale * normal[2];
                }
            }
        }
        return;
    }

    xyz = g_pBatch_vertex_buffer;
    normal = g_pBatch_vertex_buffer_base;
    switch (deform->wave.kind) {
    case OGL_WAVE_SIN:
        if (!(g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES)) {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                float off = (xyz[0] + xyz[2] + xyz[1]) * deform->spatial_scale;
                int idx = QRound((float)((off + g_flRender_frame_delta * deform->wave.frequency +
                                          deform->wave.phase) * 1024.0));
                scale = deform->wave.base + deform->wave.amplitude *
                        (g_cvar_r_WaveScale.numeric_value * g_aWave_sin_table[idx & 0x3ff]);
                xyz[0] += scale * normal[0];
                xyz[1] += scale * normal[1];
                xyz[2] += scale * normal[2];
            }
        } else {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                if (*(int*)&normal[3] == 0) {
                    float off = (xyz[0] + xyz[2] + xyz[1]) * deform->spatial_scale;
                    int idx = QRound((float)((off + g_flRender_frame_delta * deform->wave.frequency +
                                              deform->wave.phase) * 1024.0));
                    scale = g_aWave_sin_table[idx & 0x3ff] * deform->wave.amplitude *
                            g_cvar_r_WaveScale.numeric_value + deform->wave.base;
                    xyz[0] += scale * normal[0];
                    xyz[1] += scale * normal[1];
                    xyz[2] += scale * normal[2];
                }
            }
        }
        break;
    case OGL_WAVE_SQUARE:
        // Square waves truncate the time index and ignore the spatial offset.
        if (!(g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES)) {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                int idx = (int)((g_flRender_frame_delta * deform->wave.frequency + deform->wave.phase) * 1024.0);
                scale = deform->wave.base + deform->wave.amplitude *
                        (g_cvar_r_WaveScale.numeric_value * g_aWave_square_table[idx & 0x3ff]);
                xyz[0] += scale * normal[0];
                xyz[1] += scale * normal[1];
                xyz[2] += scale * normal[2];
            }
        } else {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                if (*(int*)&normal[3] == 0) {
                    int idx = (int)((g_flRender_frame_delta * deform->wave.frequency + deform->wave.phase) * 1024.0);
                    scale = g_aWave_square_table[idx & 0x3ff] * deform->wave.amplitude *
                            g_cvar_r_WaveScale.numeric_value + deform->wave.base;
                    xyz[0] += scale * normal[0];
                    xyz[1] += scale * normal[1];
                    xyz[2] += scale * normal[2];
                }
            }
        }
        break;
    case OGL_WAVE_TRIANGLE:
        if (!(g_pCurrent_batch_effector->flags & EF_NO_DEFORM_EDGES)) {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                float off = (xyz[0] + xyz[2] + xyz[1]) * deform->spatial_scale;
                int idx = QRound((float)((off + g_flRender_frame_delta * deform->wave.frequency +
                                          deform->wave.phase) * 1024.0));
                scale = deform->wave.base + deform->wave.amplitude *
                        (g_cvar_r_WaveScale.numeric_value * g_aWave_triangle_table[idx & 0x3ff]);
                xyz[0] += scale * normal[0];
                xyz[1] += scale * normal[1];
                xyz[2] += scale * normal[2];
            }
        } else {
            for (i = 0; i < g_render_batch_vertex_count;
                 i++, xyz = (float*)((uchar*)xyz + g_batch_vertex_stride), normal += 4) {
                if (*(int*)&normal[3] == 0) {
                    float off = (xyz[0] + xyz[2] + xyz[1]) * deform->spatial_scale;
                    int idx = QRound((float)((off + g_flRender_frame_delta * deform->wave.frequency +
                                              deform->wave.phase) * 1024.0));
                    scale = g_aWave_triangle_table[idx & 0x3ff] * deform->wave.amplitude *
                            g_cvar_r_WaveScale.numeric_value + deform->wave.base;
                    xyz[0] += scale * normal[0];
                    xyz[1] += scale * normal[1];
                    xyz[2] += scale * normal[2];
                }
            }
        }
        break;
    default:
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "ERROR: fWaveDeform_C called with invalid function '%d' in Effector '%s'\n",
            deform->wave.kind, g_pCurrent_batch_effector->name);
        break;
    }
}
}
