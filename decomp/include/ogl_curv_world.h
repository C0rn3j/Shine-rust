#ifndef SHINE_DECOMP_OGL_CURV_WORLD_H
#define SHINE_DECOMP_OGL_CURV_WORLD_H

#include "ogl_patch.h"
#include "ogl_surface_elements.h"

typedef int PatchGridPlanes[129][129][2];

struct CCurvWorld {
    int winding_points, active_windings, winding_allocs, peak_windings;
    int patch_blocks;
    int FindOrAddPatchPlaneFromTriangle(float*, float*, float*);
    int FindPatchGridEdgePlane(OGLPatchGrid*, PatchGridPlanes, int, int, int);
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

#endif
