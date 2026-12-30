#include "ogl_patch.h"
#include "ogl_surface_elements.h"

extern "C" {
extern OGLTerrainCollisionPlane g_aPatch_planes[];
extern float g_aVec3_zero[3];
}

struct CCurvWorld {
    void* vtable;
    int active_windings;
    OGLWinding* CreateBaseWindingForPlane(float* normal, float dist);
    void ClipWindingAgainstPlane(OGLWinding** winding, float* normal, float dist, float epsilon);
    void ComputeWindingBounds(OGLWinding* w, float* mins, float* maxs);
    int ValidatePatchFacetWinding(OGLPatchCollisionFacet* facet);
    void FreeWinding(OGLWinding* w) {
        if (w->point_count == -0x21522153) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "mfFreeWinding: freed a freed winding\n");
            return;
        }
        w->point_count = -0x21522153;
        active_windings--;
        if (w) g_ppMemory_allocator->free_allocation(w);
    }
};

// 0x20034460: CCurvWorld::ValidatePatchFacetWinding
int CCurvWorld::ValidatePatchFacetWinding(OGLPatchCollisionFacet* facet) {
    if (facet->surface_plane_index == -1)
        return 0;
    OGLTerrainCollisionPlane plane = g_aPatch_planes[facet->surface_plane_index];
    OGLWinding* w = CreateBaseWindingForPlane(plane.normal, plane.distance);
    for (int i = 0; i < facet->border_count; ++i) {
        if (!w)
            return 0;
        if (facet->border_planes[i] == -1)
            return 0;
        int inward = facet->border_inward[i];
        plane = g_aPatch_planes[facet->border_planes[i]];
        if (!inward) {
            plane.normal[0] = g_aVec3_zero[0] - plane.normal[0];
            plane.normal[1] = g_aVec3_zero[1] - plane.normal[1];
            plane.normal[2] = g_aVec3_zero[2] - plane.normal[2];
            plane.distance = -plane.distance;
        }
        ClipWindingAgainstPlane(&w, plane.normal, plane.distance, 0.1f);
    }
    if (!w)
        return 0;
    float mins[3], maxs[3];
    ComputeWindingBounds(w, mins, maxs);
    FreeWinding(w);
    for (int j = 0; j < 3; ++j) {
        if (maxs[j] - mins[j] > 4096.0f)
            return 0;
    }
    return 1;
}
