#ifndef SHINE_DECOMP_OGL_SURFACE_ELEMENTS_H
#define SHINE_DECOMP_OGL_SURFACE_ELEMENTS_H

#include "ogl_lightmap.h"

struct OGLFaceRenderElement : OGLClientEffect {
    struct Vertex {
        float position[3];
        uchar tail[20];
    };
    OGLPlane plane;
    OGLBspSurfaceLightmap* surface;
    int vertex_count, index_count;
    Vertex* vertices;
    uchar* auxiliary;
    uint* indices;
    int patch_width, unknown_48;

    OGLFaceRenderElement() {
        kind = 1;
        active = 1;
        patch_width = 0;
        is_surface = 1;
        auxiliary = 0;
        vertices = 0;
        indices = 0;
    }
    virtual ~OGLFaceRenderElement();
    virtual void Slot04();
    virtual void AccumulateLightMask(uint);
    virtual void QueueSurface(OGLBspSurfaceLightmap*);
    virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
    virtual OGLClientEffect* CloneRenderElementBase();
    virtual void CopyRenderElementPlane(OGLPlane*);
    virtual void ComputeCenter(float*);
    virtual int TransformElementMatrixRows(float*, float*, float*, float*, int);
    void AccumulatePlaneIntersectingLightMask(uint);
};
typedef char CheckFaceSize[sizeof(OGLFaceRenderElement) == 76 ? 1 : -1];

struct OGLTerrainTraceWork;
struct OGLTraceResult;

// Both terrain and patch callers pass their own ECX to the same stateless routine.
struct OGLTraceClipper {
    int ClipTraceIntervalAgainstPlane(float* plane, float* start, float* end,
                                      float* enter_fraction, float* exit_fraction, int* enter_updated);
};

struct OGLTerrainCollisionPlane {
    float normal[3], distance;
    uint sign_mask, normal_table_index;
};
struct OGLPatchCollisionFacet {
    int surface_plane_index, border_count;
    int border_planes[26], border_inward[26], border_flags[26];
};
struct OGLPatchCollisionMesh {
    float mins[3], maxs[3];
    int plane_count;
    OGLTerrainCollisionPlane* planes;
    int facet_count;
    OGLPatchCollisionFacet* facets;
    ~OGLPatchCollisionMesh();
};
typedef char CheckPatchCollisionSize[sizeof(OGLPatchCollisionMesh) == 40 ? 1 : -1];

struct OGLCurveVertex {
    float components[10];
};

struct OGLCurveRenderElement : OGLClientEffect {
    uint unknown_18, unknown_1c;
    float mins[3], maxs[3], center[3], radius, center_copy[3], radius_copy;
    OGLCurveVertex* vertices;
    int grid_size[2];
    float* lod_errors[2];
    // Curve lighting uses +0x6c, separate from the common +0x10 mask.
    uint curve_light_mask;
    OGLPatchCollisionMesh* collision_mesh;

    OGLCurveRenderElement() {
        kind = 2;
        active = 3;
        is_surface = 1;
        lod_errors[0] = 0;
        lod_errors[1] = 0;
        vertices = 0;
        collision_mesh = 0;
    }
    virtual ~OGLCurveRenderElement();
    virtual void Slot04();
    virtual void AccumulateLightMask(uint);
    virtual void QueueSurface(OGLBspSurfaceLightmap*);
    virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
    virtual OGLClientEffect* CloneRenderElementBase();
    virtual void TracePatchCollisionWrapper(OGLTerrainTraceWork*, float*, float*, OGLTraceResult*, int);
    virtual int TestBoxAgainstPatchWrapper(OGLTerrainTraceWork*, float*, OGLPlane**, float*);
    int TestCurveBoundsVisibility();
    void AccumulateCurveIntersectingLightMask(uint);
};
typedef char CheckCurveSize[sizeof(OGLCurveRenderElement) == 116 ? 1 : -1];

struct OGLWorldModelRenderElement : OGLClientEffect {
    float mins[3], maxs[3], center[3], radius;
    int vertex_count, index_count;
    uchar* vertices;
    uint* indices;
    float* normals;
    uchar* auxiliary;

    OGLWorldModelRenderElement() {
        kind = 10;
        active = 1;
        vertices = 0;
        indices = 0;
        auxiliary = 0;
        normals = 0;
    }
    virtual ~OGLWorldModelRenderElement();
    virtual void Slot04();
    virtual void QueueSurface(OGLBspSurfaceLightmap*);
    virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
    virtual OGLClientEffect* CloneRenderElementBase();
};
typedef char CheckWorldElementSize[sizeof(OGLWorldModelRenderElement) == 88 ? 1 : -1];

struct OGLSkyZoneRenderElement : OGLClientEffect {
    float origin[3];
    uchar unknown_24[40];
    uchar* pixels;
    struct Surface {
        uchar prefix[0x40];
        float origin[3];
    };
    virtual ~OGLSkyZoneRenderElement();
    virtual void* EmitInstance(int, int, int);
    virtual int ParseParameters(OGLEffector*, char*);
};
typedef char CheckSkyElementSize[sizeof(OGLSkyZoneRenderElement) == 80 ? 1 : -1];

#endif
