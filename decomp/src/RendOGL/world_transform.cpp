#include "ogl_view.h"
#include "ogl_lightmap.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
void __cdecl MultiplyMatrix4x4(float*, float*, float*);
OGLObjectTransformState g_OGLObjectTransformState;
int g_nActive_dlight_count;
float g_aEngine_to_gl_matrix[16] = {
    0, 0, -1, 0, -1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1
};
}

void OGLRenderer::ResetWorldTransformAndViewState() {
    float matrix[16];
    memset(&g_OGLObjectTransformState, 0, sizeof(g_OGLObjectTransformState));
    float origin[3];
    origin[0] = g_OGLViewState.aOrigin[0];
    origin[1] = g_OGLViewState.aOrigin[1];
    origin[2] = g_OGLViewState.aOrigin[2];
    g_OGLObjectTransformState.aLocal_view_origin[0] = g_OGLViewState.aOrigin[0];
    g_OGLObjectTransformState.aLocal_view_origin[1] = g_OGLViewState.aOrigin[1];
    g_OGLObjectTransformState.aLocal_view_origin[2] = g_OGLViewState.aOrigin[2];
    g_OGLObjectTransformState.aLocal_sun_dir[0] = g_aGlobal_sun_dir[0];
    g_OGLObjectTransformState.aLocal_sun_dir[1] = g_aGlobal_sun_dir[1];
    g_OGLObjectTransformState.aLocal_sun_dir[2] = g_aGlobal_sun_dir[2];
    matrix[0] = g_OGLViewState.aForward[0];
    matrix[4] = g_OGLViewState.aForward[1];
    matrix[8] = g_OGLViewState.aForward[2];
    matrix[12] = -(origin[0]*matrix[0] + origin[1]*matrix[4] + origin[2]*matrix[8]);
    matrix[1] = g_OGLViewState.right[0];
    matrix[5] = g_OGLViewState.right[1];
    matrix[9] = g_OGLViewState.right[2];
    matrix[13] = -(origin[0]*matrix[1] + origin[1]*matrix[5] + origin[2]*matrix[9]);
    matrix[2] = g_OGLViewState.up[0];
    matrix[6] = g_OGLViewState.up[1];
    matrix[10] = g_OGLViewState.up[2];
    matrix[14] = -(origin[0]*matrix[2] + origin[1]*matrix[6] + origin[2]*matrix[10]);
    matrix[3] = 0;
    matrix[7] = 0;
    matrix[11] = 0;
    matrix[15] = 1;
    g_OGLObjectTransformState.aBasis[0] = 1;
    g_OGLObjectTransformState.aBasis[4] = 1;
    g_OGLObjectTransformState.aBasis[8] = 1;
    MultiplyMatrix4x4(g_aEngine_to_gl_matrix, matrix, g_OGLObjectTransformState.aModelview_matrix);
    g_OGLViewState.world = g_OGLObjectTransformState;
}

extern "C" void __cdecl CopyDynamicLightsToWorldSpace() {
    int i;
    for (i = 0; i < g_OGLRenderFrameInput.light_count; ++i) {
        g_OGLRenderFrameInput.lights[i].local_position[0] = g_OGLRenderFrameInput.lights[i].world_position[0];
        g_OGLRenderFrameInput.lights[i].local_position[1] = g_OGLRenderFrameInput.lights[i].world_position[1];
        g_OGLRenderFrameInput.lights[i].local_position[2] = g_OGLRenderFrameInput.lights[i].world_position[2];
    }
    g_nActive_dlight_count = i;
}
