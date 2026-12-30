#include "ogl_lightmap.h"
#include "ogl_calls.h"
#include "ogl_cvars.h"

extern "C" {
float g_aflDefault_sun_dir[3] = {0.441835f, 0.56807f, 0.694313f};
float g_aGlobal_sun_dir[3];
void *g_pCurrent_ogl_model, *g_pCurrent_draw_entity;
OGLSceneRenderEntry* g_pCurrent_render_entity;
int g_nCurrent_scene_entity_index, g_nSmd_bone_render_entry_count;
extern int g_nRender_frame_counter;
}

void OGLRenderer::BeginSceneAndResetRenderQueues() {
    try {
        view_pass_index = 0;
        g_aGlobal_sun_dir[0] = g_aflDefault_sun_dir[0];
        g_aGlobal_sun_dir[1] = g_aflDefault_sun_dir[1];
        g_aGlobal_sun_dir[2] = g_aflDefault_sun_dir[2];
        g_pCurrent_ogl_model = g_pBsp_world;
        g_pCurrent_render_entity = g_OGLRenderFrameInput.scene_entities[0];
        g_pCurrent_draw_entity = 0;
        g_nCurrent_scene_entity_index = -1;
        g_nSmd_bone_render_entry_count = 0;
        ResetSceneRenderQueues();
        ++g_nRender_frame_counter;
    } OGL_CATCH("CRender3DOpenGL::mfStartRenderFrame")
}

void OGLRenderer::AccumulateOverdrawAndFinishScene() {
    try {
        if (g_cvar_r_MeasureOverdraw.integer_value) {
            int size = video_width * video_height;
            uchar* stencil = !size ? 0 : (uchar*)g_ppMemory_allocator->allocate(size, "Renderer");
            glReadPixels(0, 0, video_width, video_height, 0x1901, 0x1401, stencil);
            int sum = 0;
            int count = video_width * video_height;
            for (int i = 0; i < count; ++i) sum += stencil[i];
            if (stencil) g_ppMemory_allocator->free_allocation(stencil);
            batch_counters.overdraw += sum;
        }
        DrawFrameViewportBorderRegions();
    } OGL_CATCH("CRender3DOpenGL::mfEndRenderFrame")
}
