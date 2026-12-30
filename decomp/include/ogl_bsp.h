#ifndef SHINE_DECOMP_OGL_BSP_H
#define SHINE_DECOMP_OGL_BSP_H

#include "ogl_lightmap.h"
#include "ogl_view.h"
#include "ogl_cvars.h"

struct OGLBspTraversalNode {
    int contents, visibility_stamp, alternate_visibility_stamp;
    float mins[3], maxs[3];
    OGLBspTraversalNode* parent;
    union { OGLPlane* plane; int cluster; };
    union {
        struct { OGLBspTraversalNode *front, *back; };
        struct {
            OGLBspTraversalNode* children[2];
            int child_indices[2];
        };
        struct {
            int area;
            OGLBspSurfaceLightmap** surfaces;
            int surface_count;
            short first_brush, brush_count;
        };
    };
};
struct OGLBspLeaf : OGLBspTraversalNode {
    int element_count;
    OGLClientEffect** elements;
};
struct OGLBspNode : OGLBspTraversalNode {};
typedef char CheckLeafStride[sizeof(OGLBspLeaf) == 68 ? 1 : -1];
typedef char CheckNodeStride[sizeof(OGLBspNode) == 60 ? 1 : -1];

extern "C" {
extern int g_nView_vis_stamp, g_nView_leaf_stamp;
extern int g_nBsp_pvs_cluster_stamp, DAT_204bd5cc, DAT_204bd5e4;
int __cdecl ClassifyBoundsAgainstPlane(float*, float*, OGLPlane*);
}

#endif
