#include "ogl_bsp.h"

static inline void ExpandViewBounds(float* point) {
    for (int i = 0; i < 3; ++i) {
        float value = point[i];
        if (value < g_OGLViewState.cull_mins[i]) g_OGLViewState.cull_mins[i] = value;
        if (value > g_OGLViewState.cull_maxs[i]) g_OGLViewState.cull_maxs[i] = value;
    }
}

#define TEST_PLANE(i) \
    if (planes & (1 << i)) { \
        int side = ClassifyBoundsAgainstPlane(node->mins, node->maxs, &g_OGLViewState.frustum_planes[i]); \
        if (side == 2) return; \
        if (side == 1) planes &= ~(1 << i); \
    }

void OGLRenderer::TraverseVisibleBspWithoutDynamicLights(OGLBspTraversalNode* node, uint planes) {
    for (;;) {
        if (node->visibility_stamp != g_nBsp_pvs_cluster_stamp) return;
        if (!g_cvar_r_NoCull.integer_value) {
            TEST_PLANE(0)
            TEST_PLANE(1)
            TEST_PLANE(2)
            TEST_PLANE(3)
        }
        if (node->contents != -1) break;
        TraverseVisibleBspWithoutDynamicLights(node->front, planes);
        node = node->back;
    }
    ExpandViewBounds(node->mins);
    ExpandViewBounds(node->maxs);
    int stamp = g_nView_vis_stamp;
    OGLBspSurfaceLightmap** surfaces = node->surfaces;
    for (int i = 0; i < node->surface_count; ++i) {
        OGLBspSurfaceLightmap* surface = surfaces[i];
        if (surface->visibility_stamp == stamp) continue;
        surface->visibility_stamp = stamp;
        if (!surface->element) DAT_204bd5e4 = 1;
        else surface->element->QueueSurface(surface);
    }
}

void OGLRenderer::TraverseVisibleBspAlternatePass(OGLBspTraversalNode* node, uint planes) {
    for (;;) {
        if (node->alternate_visibility_stamp != DAT_204bd5cc) return;
        if (!g_cvar_r_NoCull.integer_value) {
            TEST_PLANE(0)
            TEST_PLANE(1)
            TEST_PLANE(2)
            TEST_PLANE(3)
        }
        if (node->contents != -1) break;
        TraverseVisibleBspAlternatePass(node->front, planes);
        node = node->back;
    }
    ExpandViewBounds(node->mins);
    ExpandViewBounds(node->maxs);
    int stamp = g_nView_leaf_stamp;
    OGLBspSurfaceLightmap** surfaces = node->surfaces;
    for (int i = 0; i < node->surface_count; ++i) {
        OGLBspSurfaceLightmap* surface = surfaces[i];
        if (surface->alternate_stamp == stamp) continue;
        surface->alternate_stamp = stamp;
        if (surface->element) surface->element->QueueSurface(surface);
    }
}

void OGLRenderer::TraverseVisibleBspWithDynamicLights(OGLBspTraversalNode* node, uint planes, uint mask) {
    for (;;) {
        if (node->visibility_stamp != g_nBsp_pvs_cluster_stamp) return;
        if (!g_cvar_r_NoCull.integer_value) {
            TEST_PLANE(0)
            TEST_PLANE(1)
            TEST_PLANE(2)
            TEST_PLANE(3)
        }
        if (node->contents != -1) break;
        uint front = 0, back = 0;
        if (mask) {
            OGLPlane* plane = node->plane;
            OGLDynamicLight* light = g_OGLRenderFrameInput.lights;
            for (int i = 0; i < g_OGLRenderFrameInput.light_count; ++i, ++light) {
                uint bit = 1u << i;
                if (!(mask & bit)) continue;
                float d = light->world_position[0] * plane->normal[0] +
                          light->world_position[1] * plane->normal[1] +
                          light->world_position[2] * plane->normal[2] - plane->distance;
                if (d > -light->radius) front |= bit;
                if (d < light->radius) back |= bit;
            }
        }
        TraverseVisibleBspWithDynamicLights(node->front, planes, front);
        mask = back;
        node = node->back;
    }
    ExpandViewBounds(node->mins);
    ExpandViewBounds(node->maxs);
    SubmitBspLeafSurfacesWithLightMask(node, mask);
}
#undef TEST_PLANE
