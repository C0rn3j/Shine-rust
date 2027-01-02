#include "ogl_bsp.h"
#include "ogl_effector.h"
#include "ogl_timer.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
void __cdecl AnglesToDirectionVectors(float*, float*, float*, float*);
extern int g_nRender_frame_counter;
extern float g_aVec3_zero[3];
}

void OGLRenderer::RenderWorldFrame(OGLRenderFrameInput* input) {
    try {
        if (!g_cvar_r_DrawWorld.integer_value) return;
        WriteRendererLogIfEnabled(this, "\n--Start Render frame %i\n", g_nRender_frame_counter);
        int start, end;
        if (opengl_log_file) {
            unsigned lo, hi;
            SHINE_READ_COUNTER(lo, hi)
            start = OGL_COUNTER_MS(lo, hi);
        } else start = 0;
        g_OGLRenderFrameInput = *input;
        BeginSceneAndResetRenderQueues();
        OGLViewState view;
        memset(&view, 0, sizeof(view));
        view.viewport_x = (short)g_OGLRenderFrameInput.viewport_x;
        view.viewport_height = (short)g_OGLRenderFrameInput.viewport_height;
        view.viewport_y = (short)(video_height - g_OGLRenderFrameInput.viewport_y -
                                  g_OGLRenderFrameInput.viewport_height);
        view.viewport_width = (short)g_OGLRenderFrameInput.viewport_width;
        view.aOrigin[0] = g_OGLRenderFrameInput.origin[0];
        view.aOrigin[1] = g_OGLRenderFrameInput.origin[1];
        view.aOrigin[2] = g_OGLRenderFrameInput.origin[2];
        view.visibility_origin[0] = g_OGLRenderFrameInput.origin[0];
        view.visibility_origin[1] = g_OGLRenderFrameInput.origin[1];
        view.visibility_origin[2] = g_OGLRenderFrameInput.origin[2];
        {
            float right[3];
            AnglesToDirectionVectors(g_OGLRenderFrameInput.angles, view.aForward, right, view.up);
            view.right[0] = g_aVec3_zero[0] - right[0];
            view.right[1] = g_aVec3_zero[1] - right[1];
            view.right[2] = g_aVec3_zero[2] - right[2];
        }
        RenderViewAndCollectVisibleScene(&view);
        RenderGlobalSunFlareElements(g_pActive_sun_flare);
        DrawViewEnvironmentalOverlay();
        SetOrthographic2DViewport(-1, -1);
        AccumulateOverdrawAndFinishScene();
        ResetAndFlushEffectorRenderQueue();
        input->result = g_nBsp_pvs_cluster_stamp;
        input->flags = g_OGLRenderFrameInput.flags;
        if (opengl_log_file) {
            unsigned lo, hi;
            SHINE_READ_COUNTER(lo, hi)
            end = OGL_COUNTER_MS(lo, hi);
        } else end = 0;
        WriteRendererLogIfEnabled(this, "TotalTime 'RenderWorld': %d ms\n", end - start);
        WriteRendererLogIfEnabled(this, "--End Render frame\n");
    } OGL_CATCH("CRender3DOpenGL::mfRenderFrame")
}
