#include "ogl_bsp.h"

void OGLRenderer::SubmitBspLeafSurfacesWithLightMask(OGLBspTraversalNode* leaf, uint mask) {
    int stamp = g_nView_vis_stamp;
    OGLBspSurfaceLightmap** surfaces = leaf->surfaces;
    for (int i = 0; i < leaf->surface_count; ++i) {
        OGLBspSurfaceLightmap* surface = surfaces[i];
        if (surface->visibility_stamp == stamp) {
            if (mask && surface->element && surface->element->is_surface &&
                (surface->element->light_mask & mask) == mask)
                surface->element->AccumulateLightMask(mask);
            continue;
        }
        surface->visibility_stamp = stamp;
        if (!surface->element) DAT_204bd5e4 = 1;
        else surface->element->QueueSurfaceWithLights(surface, mask);
    }
}
