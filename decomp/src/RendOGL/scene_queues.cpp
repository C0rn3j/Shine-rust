#include "ogl_lightmap.h"
#include "ogl_effector.h"
#include "ogl_scene_counters.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
OGLModelCounters g_model_counters;
int DAT_203c06e0[10], DAT_203c0748[6], DAT_203c0760[4], DAT_20214668[12];
OGLClientPolygonCounters g_client_polygon_counters;
int g_nPoly_blend_occluding_count[6];
OGLParticleCounters g_particle_counters;
int DAT_204bd5e4, g_nScene_entity_count;
}

void OGLRenderer::ResetSceneRenderQueues() {
    g_render_key_queue_count = 0;
    memset(&batch_counters, 0, sizeof(batch_counters));
    memset(&g_model_counters, 0, sizeof(g_model_counters));
    memset(DAT_203c06e0, 0, sizeof(DAT_203c06e0));
    memset(DAT_203c0748, 0, sizeof(DAT_203c0748));
    memset(DAT_203c0760, 0, sizeof(DAT_203c0760));
    memset(&g_client_polygon_counters, 0, sizeof(g_client_polygon_counters));
    memset(g_nPoly_blend_occluding_count, 0, sizeof(g_nPoly_blend_occluding_count));
    memset(&g_particle_counters, 0, sizeof(g_particle_counters));
    memset(DAT_20214668, 0, sizeof(DAT_20214668));
    view_pass_index = 0;
    portal_view_count = 0;
    current_portal_view = 0;
    draw_special_entities = 0;
    DAT_204bd5e4 = 0;
    g_nScene_entity_count = g_OGLRenderFrameInput.scene_entity_count;
    buffers_cleared = 0;
}
