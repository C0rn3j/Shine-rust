#include "ogl_calls.h"
#include "ogl_color.h"
#include "ogl_cvars.h"
#include "ogl_effector.h"
#include "ogl_lightmap.h"
#include "ogl_view.h"

extern OGLColorRGBA g_defaultClearColor;
extern "C" float g_aEngine_to_gl_matrix[16];

static inline float Dot(float* a, float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}

void OGLRenderer::BeginViewDepthAndClear(int full_range) {
    if (!full_range) {
        depth_near = 0;
        depth_far = 0.5f;
    } else if (!portal_view_count) {
        depth_near = 0;
        depth_far = 1;
    } else if (!current_portal_view) {
        depth_near = 0;
        depth_far = 0.5f;
    } else {
        float step = 0.5f / portal_view_count;
        depth_near = 0.5f + (current_portal_view - 1) * step;
        depth_far = depth_near + step;
    }
    if (!(g_OGLViewState.flags & 4)) glDepthRange(depth_near, depth_far);
    else glDepthRange(depth_far - 0.001, depth_far);
    OpenGLApplyPackedRenderState(0x100);
    if (!buffers_cleared) {
        buffers_cleared = 1;
        if (g_cvar_gl_Finish.integer_value) glFinish();
        ApplyRendererFogState();
        uint mask = 0x100;
        if (!(g_OGLRenderFrameInput.flags & 2)) {
            if (g_cvar_r_MeasureOverdraw.integer_value || g_cvar_r_Shadows.integer_value)
                mask |= 0x400;
            if (g_cvar_r_SkyFlat.integer_value || !g_pEffector_2049ec1c) {
                glClearColor(g_defaultClearColor.r, g_defaultClearColor.g,
                             g_defaultClearColor.b, g_defaultClearColor.a);
                mask |= 0x4000;
            }
        }
        if (mask) glClear(mask);
        glColor4f(1, 1, 1, 1);
    }
    if (g_OGLViewState.flags & 1) {
        double equation[4];
        float* normal = g_OGLViewState.mirror_plane.normal;
        equation[0] = Dot(g_OGLViewState.aForward, normal);
        equation[1] = Dot(g_OGLViewState.right, normal);
        equation[2] = Dot(g_OGLViewState.up, normal);
        equation[3] = Dot(g_OGLViewState.aOrigin, normal) - g_OGLViewState.mirror_plane.distance;
        glLoadMatrixf(g_aEngine_to_gl_matrix);
        glClipPlane(0x3000, equation);
        glEnable(0x3000);
    } else glDisable(0x3000);
    glLoadMatrixf(g_OGLViewState.world.aModelview_matrix);
}
