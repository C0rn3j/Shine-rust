#include "lightmap.h"

extern "C" {
extern void* memset(void*, int, unsigned);
extern void PrintVerboseMessage(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern int CompareStringsIgnoreCase(const char*, const char*);
extern int g_aLightmapSkyline[128];
extern int g_nLightmapPages, g_nLightmapTexels;
extern int g_nMapDrawSurfaces, g_nUniqueEffectors;
extern MapDrawSurface g_aMapDrawSurfaces[];
extern MapDrawSurface* g_aEffectorHeads[1024];
extern MapEffector g_aEffectors[];
extern void ComputeSurfaceLightmapProjection(MapDrawSurface*);
extern int g_aPatchColumns[], g_aPatchRows[];
#ifdef SHINEMAP_V51
extern int g_nSampleSize;
extern BakeMesh* SubdivideBakeMesh(BakeMesh, float, float);
extern void SmoothPatchMeshCorners(BakeMesh);
extern BakeMesh* CreateMeshFromPatch(BakeMesh*);
extern BakeMesh* SubdivideMeshQuads(BakeMesh*, float, int, int*, int*);
extern void FreeBakeMesh(BakeMesh*);
#else
extern BakeMesh SubdivideBakeMesh(BakeMesh, float, float);
#endif

// v50 0x00431910, v51 0x00433830
int PackLightmapRectangle(int width, int height, int* outX, int* outY) {
    int best = 128;
#ifdef SHINEMAP_V51
    for (int i = 0; i <= 128 - width; i++) {
#else
    int last = 128 - width;
    for (int i = 0; i <= last; i++) {
#endif
        int top = 0;
        for (int j = 0; j < width; j++) {
            if (g_aLightmapSkyline[i+j] >= best) break;
            if (g_aLightmapSkyline[i+j] > top) top = g_aLightmapSkyline[i+j];
        }
        if (j == width) {
            *outX = i;
            *outY = best = top;
        }
    }
    if (best + height > 128) return 0;
    for (i = 0; i < width; i++)
        g_aLightmapSkyline[*outX+i] = best + height;
    return 1;
}

#if !defined(SHINEMAP_V51) || defined(SHINEMAP_PATCH_WIP)
// v50 0x004319c0, v51 0x004338d0 (WIP)
void AllocatePatchLightmap(MapDrawSurface* surface) {
    BakeMesh patch;
    patch.width = surface->patchWidth;
    patch.height = surface->patchHeight;
    patch.vertices = surface->vertices;
#ifdef SHINEMAP_V51
    int columns[128], rows[128];
    BakeMesh* mesh = SubdivideBakeMesh(patch, 8, 999);
    SmoothPatchMeshCorners(*mesh);
    mesh = CreateMeshFromPatch(mesh);
    int size = surface->settings->sampleSize;
    if (!size) size = g_nSampleSize;
    mesh = SubdivideMeshQuads(mesh, size, 128, columns, rows);
    int width = mesh->width, height = mesh->height;
    FreeBakeMesh(mesh);
#else
    BakeMesh mesh = SubdivideBakeMesh(patch, 8, 20);
    int width = mesh.width, height = mesh.height;
#endif
    int x, y;
    g_nLightmapTexels += width * height;
    if (!PackLightmapRectangle(width, height, &x, &y)) {
        memset(g_aLightmapSkyline, 0, sizeof(g_aLightmapSkyline));
        g_nLightmapPages++;
        if (!PackLightmapRectangle(width, height, &x, &y)) {
#ifdef SHINEMAP_V51
            AbortCompiler("Object %i, brush %i: Lightmap allocation failed",
                          surface->brush->nObjectIndex, surface->brush->nBrushIndex);
#else
            AbortCompiler("Lightmap allocation failed");
#endif
        }
    }
    surface->page = g_nLightmapPages - 1;
    surface->x = x;
    surface->y = y;
    surface->width = width;
    surface->height = height;
    for (int i = 0; i < surface->patchWidth; i++) {
#ifdef SHINEMAP_V51
        for (int s = 0; s < width; s++) if (g_aPatchColumns[s] >= i) break;
        if (s >= width) s = width - 1;
        float u = x + s;
#else
        for (int s = 0; s < width; s++) if (g_aPatchColumns[s] == i) break;
#endif
        for (int j = 0; j < surface->patchHeight; j++) {
#ifdef SHINEMAP_V51
            for (int t = 0; t < height; t++) if (g_aPatchRows[t] >= j) break;
            if (t >= height) t = height - 1;
            float v = y + t;
            patch.vertices[surface->patchWidth * j + i].lightmap[0] = (u + 0.5) / 128;
            patch.vertices[surface->patchWidth * j + i].lightmap[1] = (v + 0.5) / 128;
#else
            for (int t = 0; t < height; t++) if (g_aPatchRows[t] == j) break;
            surface->vertices[j * surface->patchWidth + i].lightmap[0] = (x + s + 0.5) / 128;
            surface->vertices[j * surface->patchWidth + i].lightmap[1] = (y + t + 0.5) / 128;
#endif
        }
    }
}
#endif

// v50 0x004320d0, v51 0x00434030
void AllocateDrawSurfaceLightmaps(MapObject* object) {
    PrintVerboseMessage("----- AllocateLightmaps -----\n");
    g_nUniqueEffectors = 0;
    for (int i = object->nFirstDrawSurface; i < g_nMapDrawSurfaces; i++) {
        MapDrawSurface* surface = &g_aMapDrawSurfaces[i];
        if (!surface->vertexCount || surface->isMesh) continue;
        if (!surface->patch) {
            MapPlane* plane = &g_aMapPlanes[surface->side->nPlaneIndex];
            surface->normal[0] = plane->aNormal[0];
            surface->normal[1] = plane->aNormal[1];
            surface->normal[2] = plane->aNormal[2];
        }
        for (int j = 0; j < g_nUniqueEffectors; j++) {
            MapEffector* current = &g_aEffectors[surface->effector];
            MapEffector* head = &g_aEffectors[g_aEffectorHeads[j]->effector];
            if (!CompareStringsIgnoreCase(current->name, head->name)) {
                surface->next = g_aEffectorHeads[j];
                g_aEffectorHeads[j] = surface;
                break;
            }
        }
        if (j == g_nUniqueEffectors) {
            if (g_nUniqueEffectors >= 1024) AbortCompiler("MAX_MAP_EFFECTORS");
            g_aEffectorHeads[j] = surface;
            g_nUniqueEffectors++;
        }
    }
    PrintVerboseMessage("%5i unique effectors\n", g_nUniqueEffectors);
    for (i = 0; i < g_nUniqueEffectors; i++) {
        for (MapDrawSurface* s = g_aEffectorHeads[i]; s; s = s->next) {
            if (g_aEffectors[s->effector].flags & 0x200000) s->page = -1;
#ifdef SHINEMAP_V51
            else if (g_aEffectors[s->effector].flags & 0x4000000) s->page = -3;
#endif
            else ComputeSurfaceLightmapProjection(s);
        }
    }
    PrintVerboseMessage("%7i exact lightmap texels\n", g_nLightmapTexels);
    PrintVerboseMessage("%7i block lightmap texels\n", g_nLightmapPages * 128 * 128);
}
}
