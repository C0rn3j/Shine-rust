#include "ogl_calls.h"
#include "ogl_cvars.h"
#include "ogl_lightmap.h"
#include "ogl_view.h"

extern "C" double __cdecl tan(double);
#pragma intrinsic(tan)

void OGLRenderer::SetPerspectiveProjectionAndViewport() {
    // The corner scan survives optimization even though r_ZFar overrides its result.
    float far_z;
    if (!(g_OGLRenderFrameInput.flags & 2)) {
        far_z = 0;
        for (int i = 0; i < 8; ++i) {
            float corner[3], delta[3];
            corner[0] = (i & 1) ? g_OGLViewState.cull_mins[0] : g_OGLViewState.cull_maxs[0];
            corner[1] = (i & 2) ? g_OGLViewState.cull_mins[1] : g_OGLViewState.cull_maxs[1];
            corner[2] = (i & 4) ? g_OGLViewState.cull_mins[2] : g_OGLViewState.cull_maxs[2];
            delta[0] = corner[0] - g_OGLViewState.aOrigin[0];
            delta[1] = corner[1] - g_OGLViewState.aOrigin[1];
            delta[2] = corner[2] - g_OGLViewState.aOrigin[2];
            float d = delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2];
            if (d > far_z) far_z = d;
        }
    }
    far_z = g_cvar_r_ZFar.numeric_value;
    float near_z = g_cvar_r_ZNear.numeric_value;
    float ymax = (float)(near_z * tan(g_OGLRenderFrameInput.fov_y * 0.008726646259971648));
    float ymin = -ymax;
    float dy = ymax - ymin;
    float xmax = (float)(near_z * tan(g_OGLRenderFrameInput.fov_x * 0.008726646259971648));
    float xmin = -xmax;
    float dx = xmax - xmin, dz = far_z - near_z;
    float* m = g_OGLViewState.projection_matrix;
    m[0] = 2 * near_z / dx;
    m[8] = (xmax + xmin) / dx;
    m[1] = 0;
    m[2] = 0;
    m[3] = 0;
    m[4] = 0;
    m[5] = 2 * near_z / dy;
    m[6] = 0;
    m[7] = 0;
    m[9] = (ymax + ymin) / dy;
    m[10] = -(far_z + near_z) / dz;
    m[11] = -1;
    m[12] = 0;
    m[13] = 0;
    m[14] = -2 * far_z * near_z / dz;
    m[15] = 0;
    glMatrixMode(0x1701);
    glLoadMatrixf(m);
    glMatrixMode(0x1700);
    glViewport(g_OGLViewState.viewport_x, g_OGLViewState.viewport_y,
               g_OGLViewState.viewport_width, g_OGLViewState.viewport_height);
}
