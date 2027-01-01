#include "../ShineMap/lightmap.h"

extern "C" {
extern void AbortCompiler(const char*, ...);
extern int g_nMapDrawSurfaces, g_nSlvSurfaces;
extern MapDrawSurface g_aMapDrawSurfaces[];
extern MapWinding* AllocateWinding(int);
extern void FreeWinding(MapWinding*);
extern void SplitWindingByPlane(MapWinding*, float*, float, float, MapWinding**, MapWinding**);
extern void AddWindingToVisibleWinding(MapWinding*, MapWinding**, float*);

// v50 0x004296b0, v51 0x0042a6d0
MapDrawSurface* AllocateMapDrawSurface() {
    if (g_nMapDrawSurfaces > 0x20000) AbortCompiler("MAX_MAP_DRAW_SURFS");
    return &g_aMapDrawSurfaces[g_nMapDrawSurfaces++];
}

// v50 0x00429a00, v51 0x0042aa20
void ClipSideWindingIntoTreeRecursive(MapWinding* w, BspSplitFace::Side* side, BspBuildNode* node) {
    if (!w) return;
    if (node->nPlaneIndex != -1) {
        if (node->nPlaneIndex == side->nPlaneIndex) {
            ClipSideWindingIntoTreeRecursive(w, side, node->pFront);
            return;
        }
        if ((node->nPlaneIndex ^ 1) == side->nPlaneIndex) {
            ClipSideWindingIntoTreeRecursive(w, side, node->pBack);
            return;
        }
        MapPlane* plane = &g_aMapPlanes[node->nPlaneIndex];
        MapWinding *front, *back;
        SplitWindingByPlane(w, plane->aNormal, plane->flDistance, 0.1f, &front, &back);
        FreeWinding(w);
        ClipSideWindingIntoTreeRecursive(front, side, node->pFront);
        ClipSideWindingIntoTreeRecursive(back, side, node->pBack);
        return;
    }
    if (!node->nOpaque)
        AddWindingToVisibleWinding(w, &side->pVisibleWinding, g_aMapPlanes[side->nPlaneIndex].aNormal);
    FreeWinding(w);
}

extern void PrintVerboseMessage(const char*, ...);
extern MapWinding* CopyWinding(MapWinding*);
extern MapWinding* ReverseWinding(MapWinding*);
extern MapDrawSurface* CreateDrawSurfaceForSide(MapBrush*, BspSplitFace::Side*, MapWinding*);

// v50 0x00429ae0, v51 0x0042ab00
void ClipBrushSidesIntoTree(MapObject* object, BspBuildTree* tree) {
    PrintVerboseMessage("----- ClipSidesIntoTree -----\n");
    for (MapBrush* brush = object->pBrushes; brush; brush = brush->pNext) {
        for (int i = 0; i < brush->nSideCount; i++) {
            BspSplitFace::Side* side = &brush->pSides[i];
            if (!side->pWinding || side->nTextureInfo < 0) continue;
            MapWinding* w = CopyWinding(side->pWinding);
            side->pVisibleWinding = 0;
            ClipSideWindingIntoTreeRecursive(w, side, tree->pRoot);
            w = side->pVisibleWinding;
            if (!w || (side->dwSurfaceFlags & 0x80)) continue;
            CreateDrawSurfaceForSide(brush, side, w);
            if (side->dwContents & 0x80) {
                w = ReverseWinding(w);
                BspSplitFace::Side* reverse = (BspSplitFace::Side*)AllocateCompilerMemory(sizeof(*side));
                *reverse = *side;
                reverse->nPlaneIndex ^= 1;
                reverse->pVisibleWinding = w;
                CreateDrawSurfaceForSide(brush, reverse, w);
            }
        }
    }
}

// v50 0x00429bd0, v51 0x0042abf0
MapWinding* ExtractDrawSurfaceWinding(MapDrawSurface* surface) {
    MapWinding* w = AllocateWinding(surface->vertexCount);
    w->numpoints = surface->vertexCount;
    for (int i = 0; i < surface->vertexCount; i++) {
        w->p[i][0] = surface->vertices[i].position[0];
        w->p[i][1] = surface->vertices[i].position[1];
        w->p[i][2] = surface->vertices[i].position[2];
    }
    return w;
}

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
