#include "../ShineMap/lightmap.h"

extern "C" {
extern int g_nSlvSurfaces;
extern void FreeWinding(MapWinding*);
extern void SplitWindingByPlane(MapWinding*, float*, float, float, MapWinding**, MapWinding**);

static inline void LinkSurface(BspBuildNode* node) {
    BspSurfaceRef* ref = (BspSurfaceRef*)AllocateCompilerMemory(sizeof(BspSurfaceRef));
    ref->index = g_nSlvSurfaces;
    ref->next = node->pSurfaceList;
    node->pSurfaceList = ref;
}

static inline int LinkUniqueSurface(BspBuildNode* node) {
    if (node->nOpaque) return 0;
    for (BspSurfaceRef* ref = node->pSurfaceList; ref; ref = ref->next)
        if (ref->index == g_nSlvSurfaces) return 0;
    LinkSurface(node);
    return 1;
}

// v50 0x00429e80, v51 0x0042b030
int AddSurfacePointToLeaves(float* point, MapDrawSurface* surface, BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        // VC6 keeps the first comparison in extended precision here.
        int count = 0;
        MapPlane* plane = &g_aMapPlanes[node->nPlaneIndex];
        float d = plane->aNormal[0]*point[0] + plane->aNormal[1]*point[1] +
                  plane->aNormal[2]*point[2] - plane->flDistance;
        if (d >= -0.1) count += AddSurfacePointToLeaves(point, surface, node->pFront);
        if (d <= 0.1) count += AddSurfacePointToLeaves(point, surface, node->pBack);
        return count;
    }
    return LinkUniqueSurface(node);
}

#ifdef SHINEMAP_V51
// v51 0x0042b100: despite the inventory name the input is a single point.
int SplitWindingToLeaves(float* point, MapDrawSurface* surface, BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        MapPlane* plane = &g_aMapPlanes[node->nPlaneIndex];
        float d = plane->aNormal[0]*point[0] + plane->aNormal[1]*point[1] +
                  plane->aNormal[2]*point[2] - plane->flDistance;
        // Initializing count after d makes VC6 reload the rounded float.
        int count = 0;
        if (d >= -0.1) count += SplitWindingToLeaves(point, surface, node->pFront);
        if (d <= 0.1) count += SplitWindingToLeaves(point, surface, node->pBack);
        return count;
    }
    return LinkUniqueSurface(node);
}

// v51 0x0042b1e0
int FilterPatchWindingIntoLeaves(MapWinding* w, MapDrawSurface* surface, BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        MapPlane* plane = &g_aMapPlanes[node->nPlaneIndex];
        MapWinding *front, *back;
        SplitWindingByPlane(w, plane->aNormal, plane->flDistance, 0.1f, &front, &back);
        int count = 0;
        if (front) count += FilterPatchWindingIntoLeaves(front, surface, node->pFront);
        if (back) count += FilterPatchWindingIntoLeaves(back, surface, node->pBack);
        FreeWinding(w);
        return count;
    }
    return LinkUniqueSurface(node);
}
#endif

// v50 0x0042a100, v51 0x0042b720
int AddSurfaceWindingToLeaves(MapWinding* w, BspSplitFace::Side* side,
                              MapDrawSurface* surface, BspBuildNode* node) {
    if (!w) return 0;
    if (node->nPlaneIndex != -1) {
        if (node->nPlaneIndex == side->nPlaneIndex)
            return AddSurfaceWindingToLeaves(w, side, surface, node->pFront);
        if ((node->nPlaneIndex ^ 1) == side->nPlaneIndex)
            return AddSurfaceWindingToLeaves(w, side, surface, node->pBack);
        MapPlane* plane = &g_aMapPlanes[node->nPlaneIndex];
        MapWinding *front, *back;
        SplitWindingByPlane(w, plane->aNormal, plane->flDistance, 0.1f, &front, &back);
        int count = AddSurfaceWindingToLeaves(front, side, surface, node->pFront);
        count += AddSurfaceWindingToLeaves(back, side, surface, node->pBack);
        FreeWinding(w);
        return count;
    }
    if (node->nOpaque) return 0;
    LinkSurface(node);
    FreeWinding(w);
    return 1;
}
}
