#include "ogl_bsp.h"
#include "ogl_timer.h"
#include "ogl_render_key.h"

void OGLRenderer::OccludeBspWorld() {
    float* mins = g_OGLViewState.cull_mins;
    float* maxs = g_OGLViewState.cull_maxs;
    mins[0] = mins[1] = mins[2] = 99999;
    maxs[0] = maxs[1] = maxs[2] = -99999;
    if (g_OGLRenderFrameInput.flags & 2) return;
    int start, end;
    if (opengl_log_file) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        start = OGL_COUNTER_MS(lo, hi);
    } else start = 0;
    int first = g_render_key_queue_count;
    UpdateBspPotentialVisibility();
    if (g_OGLRenderFrameInput.light_count > 32) g_OGLRenderFrameInput.light_count = 32;
    if (g_cvar_r_DetailTextures.integer_value && (feature_flags & 0x1000)) {
        g_OGLRenderFrameInput.lights[g_OGLRenderFrameInput.light_count].world_position[0] =
            g_OGLRenderFrameInput.origin[0];
        g_OGLRenderFrameInput.lights[g_OGLRenderFrameInput.light_count].world_position[1] =
            g_OGLRenderFrameInput.origin[1];
        g_OGLRenderFrameInput.lights[g_OGLRenderFrameInput.light_count].world_position[2] =
            g_OGLRenderFrameInput.origin[2];
        g_OGLRenderFrameInput.lights[g_OGLRenderFrameInput.light_count].radius =
            g_cvar_r_DetailDistance.numeric_value;
        g_OGLRenderFrameInput.lights[g_OGLRenderFrameInput.light_count].flags = 1;
        ++g_OGLRenderFrameInput.light_count;
    }
    if (g_OGLViewState.flags & 4)
        TraverseVisibleBspAlternatePass(g_pBsp_world->nodes.data, 15);
    else if (!g_OGLRenderFrameInput.light_count)
        TraverseVisibleBspWithoutDynamicLights(g_pBsp_world->nodes.data, 15);
    else
        // VC6 emits SHL by CL: 32 lights produce mask 0, 33 produce mask 1.
        TraverseVisibleBspWithDynamicLights(g_pBsp_world->nodes.data, 15,
                                            (1u << g_OGLRenderFrameInput.light_count) - 1);
    if (opengl_log_file) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        end = OGL_COUNTER_MS(lo, hi);
    } else end = 0;
    WriteRendererLogIfEnabled(this, " Time 'OccludeBspWorld': %d ms (%d RendItems)\n",
                              end - start, g_render_key_queue_count - first);
}
