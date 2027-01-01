#include "../ShineMap/lightmap.h"

extern "C" {
extern void AbortCompiler(const char*, ...);
extern int g_nMapDrawSurfaces;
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

extern int AddSurfacePointToLeaves(float*, MapDrawSurface*, BspBuildNode*);
extern int AddSurfaceWindingToLeaves(MapWinding*, BspSplitFace::Side*, MapDrawSurface*, BspBuildNode*);
#ifdef SHINEMAP_V51
extern int SplitWindingToLeaves(float*, MapDrawSurface*, BspBuildNode*);
extern int FilterPatchWindingIntoLeaves(MapWinding*, MapDrawSurface*, BspBuildNode*);
#endif

extern void EmitTriangleMeshSurface(MapDrawSurface*);
extern void EmitPatchSurface(MapDrawSurface*);
extern void EmitEffectSurface(MapDrawSurface*);
extern void EmitAreaPortalSurface(MapDrawSurface*);
extern void EmitFaceSurface(MapDrawSurface*);
extern void PrintCompilerWarning(const char*, ...);
extern int g_nStripFaces, g_nFanFaces, g_nSlvVertexes, g_nSlvIndexes;

#ifdef SHINEMAP_V51
extern BakeMesh* SubdivideBakeMesh(BakeMesh, float, float);
extern void FreeBakeMesh(BakeMesh*);
extern double fabs(double);
#pragma intrinsic(fabs)

static inline int IsZeroVector(float* v) {
    for (int i = 0; i < 3; i++)
        if (fabs(g_vecOrigin[i] - v[i]) > 0.001) return 0;
    return 1;
}

// v51 0x0042ae00
int FilterMeshIntoLeaves(MapDrawSurface* surface, BspBuildTree* tree) {
    float mins[3], maxs[3], point[3];
    mins[0] = surface->settings->mins[0];
    mins[1] = surface->settings->mins[1];
    mins[2] = surface->settings->mins[2];
    maxs[0] = surface->settings->maxs[0];
    maxs[1] = surface->settings->maxs[1];
    maxs[2] = surface->settings->maxs[2];
    if (IsZeroVector(mins) && IsZeroVector(maxs))
        return AddSurfacePointToLeaves(surface->vectors[0], surface, tree->pRoot);
    int refs = 0;
    for (float x = mins[0]; x <= maxs[0]; x += 16) {
        for (float y = mins[1]; y <= maxs[1]; y += 16) {
            for (float z = mins[2]; z <= maxs[2]; z += 16) {
                point[0] = surface->vectors[0][0] + x;
                point[1] = surface->vectors[0][1] + y;
                point[2] = surface->vectors[0][2] + z;
                refs += AddSurfacePointToLeaves(point, surface, tree->pRoot);
            }
        }
    }
    return refs;
}

#define PATCH_POINT(n, col, row) do { \
    w->p[n][0] = mesh->vertices[(row)*mesh->width + (col)].position[0]; \
    w->p[n][1] = mesh->vertices[(row)*mesh->width + (col)].position[1]; \
    w->p[n][2] = mesh->vertices[(row)*mesh->width + (col)].position[2]; \
} while (0)

// v51 0x0042b2b0
int FilterPatchIntoLeaves(MapDrawSurface* surface, BspBuildTree* tree) {
    BakeMesh patch = { surface->patchWidth, surface->patchHeight, surface->vertices };
    BakeMesh* mesh = SubdivideBakeMesh(patch, 8, 32);
    int refs = 0;
    for (int x = 0; x < mesh->width - 1; x++) {
        for (int y = 0; y < mesh->height - 1; y++) {
            MapWinding* w = AllocateWinding(3);
            PATCH_POINT(0, x, y);
            PATCH_POINT(1, x+1, y);
            PATCH_POINT(2, x, y+1);
            w->numpoints = 3;
            refs += FilterPatchWindingIntoLeaves(w, surface, tree->pRoot);
            w = AllocateWinding(3);
            PATCH_POINT(0, x+1, y);
            PATCH_POINT(1, x+1, y+1);
            PATCH_POINT(2, x, y+1);
            w->numpoints = 3;
            refs += FilterPatchWindingIntoLeaves(w, surface, tree->pRoot);
        }
    }
    for (int i = 0; i < mesh->width * mesh->height; i++)
        refs += SplitWindingToLeaves(mesh->vertices[i].position, surface, tree->pRoot);
    FreeBakeMesh(mesh);
    return refs;
}
#undef PATCH_POINT
#else
extern BakeMesh SubdivideBakeMesh(BakeMesh, float, float);
static inline int FilterPatchIntoLeaves(MapDrawSurface* surface, BspBuildTree* tree) {
    BakeMesh patch = { surface->patchWidth, surface->patchHeight, surface->vertices };
    BakeMesh mesh = SubdivideBakeMesh(patch, 8, 32);
    int refs = 0;
    for (int i = 0; i < mesh.width * mesh.height; i++)
        refs += AddSurfacePointToLeaves(mesh.vertices[i].position, surface, tree->pRoot);
    return refs;
}
#endif

static inline int FilterModel(MapDrawSurface* surface, BspBuildTree* tree) {
    int refs = 0;
    for (int j = 0; j < surface->vertexCount; j++)
        refs += AddSurfacePointToLeaves(surface->vertices[j].position, surface, tree->pRoot);
    return refs;
}

// v50 0x0042acd0, v51 0x0042c310
void FilterDrawSurfacesIntoTree(MapObject* object, BspBuildTree* tree) {
    int total, patches, patchRefs, faces, faceRefs, models, modelRefs, effects, effectRefs;
    PrintVerboseMessage("----- FilterDrawsurfsIntoTree -----\n");
    total = patches = models = faces = effects = 0;
    patchRefs = modelRefs = faceRefs = effectRefs = 0;
    for (int i = object->nFirstDrawSurface; i < g_nMapDrawSurfaces; i++) {
        MapDrawSurface* surface = &g_aMapDrawSurfaces[i];
        if (!surface->vertexCount && !surface->isEffect) continue;
        if (surface->settings->flare && (surface->patch || surface->isMesh))
            PrintCompilerWarning("WARNING: surface at (%i %i %i) has Flare but isn't Polygon\n",
                                 (int)surface->vectors[0][0], (int)surface->vectors[0][1],
                                 (int)surface->vectors[0][2]);
        int refs;
        if (surface->isMesh) {
            models++;
            refs = FilterModel(surface, tree);
            EmitTriangleMeshSurface(surface);
            modelRefs += refs;
        } else if (surface->patch) {
            patches++;
            refs = FilterPatchIntoLeaves(surface, tree);
            EmitPatchSurface(surface);
            patchRefs += refs;
        } else if (surface->isEffect) {
            effects++;
#ifdef SHINEMAP_V51
            if (surface->settings->filter)
                refs = surface->settings->filter->Filter(surface, tree);
            else
                refs = FilterMeshIntoLeaves(surface, tree);
#else
            refs = AddSurfacePointToLeaves(surface->vectors[0], surface, tree->pRoot);
#endif
            EmitEffectSurface(surface);
            effectRefs += refs;
        } else {
            faces++;
            MapWinding* w = ExtractDrawSurfaceWinding(surface);
            refs = AddSurfaceWindingToLeaves(w, surface->side, surface, tree->pRoot);
            faceRefs += refs;
            if (surface->settings->flare) EmitAreaPortalSurface(surface);
            EmitFaceSurface(surface);
        }
        if (refs > 0) total++;
    }
    PrintVerboseMessage("%5i total emitted drawsurfs\n", total);
    PrintVerboseMessage("%5i emitted patch drawsurfs\n", patches);
    PrintVerboseMessage("%5i patch references\n", patchRefs);
    PrintVerboseMessage("%5i emitted face drawsurfs\n", faces);
    PrintVerboseMessage("%5i face references\n", faceRefs);
    PrintVerboseMessage("%5i emitted model drawsurfs\n", models);
    PrintVerboseMessage("%5i models references\n", modelRefs);
    PrintVerboseMessage("%5i emitted effects drawsurfs\n", effects);
    PrintVerboseMessage("%5i effects references\n", effectRefs);
    PrintVerboseMessage("%5i strip faces\n", g_nStripFaces);
    PrintVerboseMessage("%5i fan faces\n", g_nFanFaces);
    PrintVerboseMessage("%7i total vertexes\n", g_nSlvVertexes);
    PrintVerboseMessage("%7i total indexes\n", g_nSlvIndexes);
}

}
