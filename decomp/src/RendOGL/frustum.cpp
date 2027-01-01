#include "ogl_view.h"
#include "ogl_cvars.h"
#include "ogl_lightmap.h"

extern "C" {
void __cdecl RotateVectorAroundAxis(float*, float*, float*, float);
int __cdecl ClassifyBoundsAgainstPlane(float*, float*, OGLPlane*);
}

static inline uchar SignBits(OGLPlane* plane) {
    uchar bits = 0;
    for (int i = 0; i < 3; ++i)
        if (plane->normal[i] < 0) bits |= 1 << i;
    return bits;
}

void OGLRenderer::BuildViewFrustumSidePlanes() {
    float half_x = (float)((int)(180 - g_OGLRenderFrameInput.fov_x) / 2);
    float half_y = (float)((int)(180 - g_OGLRenderFrameInput.fov_y) / 2);
    OGLPlane* planes = g_OGLViewState.frustum_planes;
    RotateVectorAroundAxis(planes[0].normal, g_OGLViewState.up, g_OGLViewState.aForward, half_x);
    RotateVectorAroundAxis(planes[1].normal, g_OGLViewState.up, g_OGLViewState.aForward, -half_x);
    RotateVectorAroundAxis(planes[2].normal, g_OGLViewState.right, g_OGLViewState.aForward, half_y);
    RotateVectorAroundAxis(planes[3].normal, g_OGLViewState.right, g_OGLViewState.aForward, -half_y);
    for (int i = 0; i < 4; ++i) {
        OGLPlane* plane = &planes[i];
        plane->axial_type = 5;
        plane->distance = g_OGLViewState.aOrigin[0] * plane->normal[0] +
                          g_OGLViewState.aOrigin[1] * plane->normal[1] +
                          g_OGLViewState.aOrigin[2] * plane->normal[2];
        planes[i].sign_bits = SignBits(plane);
    }
}

extern "C" int __cdecl IsBoundsOutsideViewFrustum(float* mins, float* maxs) {
    if (g_cvar_r_NoCull.integer_value) return 0;
    for (int i = 0; i < 4; ++i)
        if (ClassifyBoundsAgainstPlane(mins, maxs, &g_OGLViewState.frustum_planes[i]) == 2) return 1;
    return 0;
}

extern "C" int __cdecl ClassifySphereAgainstViewFrustum(float* center, float radius) {
    if (g_cvar_r_NoCull.integer_value) return 1;
    int clipped = 0;
    for (int i = 0; i < 4; ++i) {
        OGLPlane* plane = &g_OGLViewState.frustum_planes[i];
        float distance = center[0] * plane->normal[0] + center[1] * plane->normal[1] +
                         center[2] * plane->normal[2] - plane->distance;
        if (distance < -radius) return 2;
        if (distance <= radius) clipped = 1;
    }
    return clipped ? 1 : 0;
}

extern "C" int __cdecl ClassifyTransformedBoundsAgainstFrustum(float* bounds) {
    if (g_cvar_r_NoCull.integer_value) return 1;
    float corners[8][3], distances[8];
    for (int i = 0; i < 8; ++i) {
        float x = (i & 1) ? bounds[0] : bounds[3];
        float y = (i & 2) ? bounds[1] : bounds[4];
        float z = (i & 4) ? bounds[2] : bounds[5];
        corners[i][0] = x * g_OGLObjectTransformState.aBasis[0] +
                        y * g_OGLObjectTransformState.aBasis[3] +
                        z * g_OGLObjectTransformState.aBasis[6] + g_OGLObjectTransformState.aOrigin[0];
        corners[i][1] = x * g_OGLObjectTransformState.aBasis[1] +
                        y * g_OGLObjectTransformState.aBasis[4] +
                        z * g_OGLObjectTransformState.aBasis[7] + g_OGLObjectTransformState.aOrigin[1];
        corners[i][2] = x * g_OGLObjectTransformState.aBasis[2] +
                        y * g_OGLObjectTransformState.aBasis[5] +
                        z * g_OGLObjectTransformState.aBasis[8] + g_OGLObjectTransformState.aOrigin[2];
    }
    // Both flags persist across planes, including the early inside/outside test.
    int inside = 0, outside = 0, clipped = 0;
    for (int p = 0; p < 4; ++p) {
        OGLPlane* plane = &g_OGLViewState.frustum_planes[p];
        for (i = 0; i < 8; ++i) {
            double term = plane->normal[0] * corners[i][0];
            distances[i] = term + plane->normal[1] * corners[i][1] +
                           plane->normal[2] * corners[i][2];
            if (distances[i] > plane->distance) {
                inside = 1;
                if (outside) break;
            } else outside = 1;
        }
        if (!inside) return 2;
        clipped |= outside;
    }
    return clipped ? 1 : 0;
}
