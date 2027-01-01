#include "../ShineMap/lightmap.h"

struct SlvDiskSurface {
    int effector, fogIndex, kind;
    int firstVertex, vertexCount, firstIndex, indexCount;
    int alternateGeometry[4];
    int page, x, y, width, height;
    float vectors[3][3], normal[3];
    int field70[2];
    int uvNormalized, planeIndex;
    union { int patchWidth; int faceData; };
    int patchHeight;
};

typedef char _check_SlvDiskSurface_size[sizeof(SlvDiskSurface) == 136 ? 1 : -1];

extern "C" {
extern void AbortCompiler(const char*, ...);
extern void TriangulateSlvFace(SlvDiskSurface*);
extern int g_nSlvSurfaces, g_nSlvVertexes, g_nSlvIndexes;
extern SlvDiskSurface g_aSlvSurfaces[];
extern MapDrawVertex g_aSlvVertexes[];
extern int g_aSlvIndexes[];

static inline SlvDiskSurface* BeginSurface(MapDrawSurface* surface, int kind) {
    if (g_nSlvSurfaces == 0x20000) AbortCompiler("MAX_MAP_DRAW_SURFS");
    SlvDiskSurface* out = &g_aSlvSurfaces[g_nSlvSurfaces++];
    out->kind = kind;
    out->effector = surface->effector;
    return out;
}

static inline void CopyVectors(SlvDiskSurface* out, MapDrawSurface* surface) {
    out->vectors[0][0] = surface->vectors[0][0];
    out->vectors[0][1] = surface->vectors[0][1];
    out->vectors[0][2] = surface->vectors[0][2];
    out->vectors[1][0] = surface->vectors[1][0];
    out->vectors[1][1] = surface->vectors[1][1];
    out->vectors[1][2] = surface->vectors[1][2];
    out->vectors[2][0] = surface->vectors[2][0];
    out->vectors[2][1] = surface->vectors[2][1];
    out->vectors[2][2] = surface->vectors[2][2];
    out->normal[0] = surface->normal[0];
    out->normal[1] = surface->normal[1];
    out->normal[2] = surface->normal[2];
}

static inline void CopyLightmap(SlvDiskSurface* out, MapDrawSurface* surface) {
    out->fogIndex = surface->fogIndex;
    out->page = surface->page;
    out->x = surface->x;
    out->y = surface->y;
    out->width = surface->width;
    out->height = surface->height;
}

static inline void EmitVertices(MapDrawSurface* surface) {
    for (int i = 0; i < surface->vertexCount; i++) {
        if (g_nSlvVertexes == 0x80000) AbortCompiler("MAX_MAP_DRAW_VERTS");
        g_aSlvVertexes[g_nSlvVertexes] = surface->vertices[i];
        g_aSlvVertexes[g_nSlvVertexes].packedColor = 0xffffffff;
        g_nSlvVertexes++;
    }
}

static __forceinline void EmitIndexedSurface(MapDrawSurface* surface, int kind) {
    SlvDiskSurface* out = BeginSurface(surface, kind);
    out->firstVertex = g_nSlvVertexes;
    out->vertexCount = surface->vertexCount;
    out->firstIndex = g_nSlvIndexes;
    out->indexCount = surface->indexCount;
    out->patchWidth = surface->patchWidth;
    out->patchHeight = surface->patchHeight;
    CopyLightmap(out, surface);
    CopyVectors(out, surface);
    out->uvNormalized = surface->uvNormalized;
    EmitVertices(surface);
    for (int i = 0; i < surface->indexCount; i++) {
        // Both executables check the vertex count even for index writes.
        if (g_nSlvVertexes == 0x80000) AbortCompiler("MAX_MAP_DRAW_INDEXES");
        g_aSlvIndexes[g_nSlvIndexes++] = surface->indices[i];
    }
}

// v50 0x00429c30, v51 0x0042ac50
void EmitTriangleMeshSurface(MapDrawSurface* surface) {
    EmitIndexedSurface(surface, 3);
}

// v50 0x00429de0, v51 0x0042af90
void EmitEffectSurface(MapDrawSurface* surface) {
    SlvDiskSurface* out = BeginSurface(surface, 4);
    out->fogIndex = surface->fogIndex;
    out->page = surface->page;
    CopyVectors(out, surface);
}

// v50 0x00429f50, v51 0x0042b570
void EmitPatchSurface(MapDrawSurface* surface) {
    EmitIndexedSurface(surface, 2);
}

// v50 0x0042a1f0, v51 0x0042b810
void EmitFaceSurface(MapDrawSurface* surface) {
    SlvDiskSurface* out = BeginSurface(surface, 1);
    out->firstVertex = g_nSlvVertexes;
    out->vertexCount = surface->vertexCount;
    CopyLightmap(out, surface);
    out->faceData = surface->field84;
    CopyVectors(out, surface);
    out->planeIndex = surface->side->nPlaneIndex;
    out->uvNormalized = surface->uvNormalized;
    EmitVertices(surface);
    TriangulateSlvFace(out);
}

extern double sqrt(double);
#pragma intrinsic(sqrt)

// v50 0x0042a680, v51 0x0042bca0
int IsTriangleDegenerate(MapDrawVertex* vertices, int a, int b, int c) {
    float u[3], v[3], n[3];
    u[0] = vertices[b].position[0] - vertices[a].position[0];
    u[1] = vertices[b].position[1] - vertices[a].position[1];
    u[2] = vertices[b].position[2] - vertices[a].position[2];
    v[0] = vertices[c].position[0] - vertices[a].position[0];
    v[1] = vertices[c].position[1] - vertices[a].position[1];
    v[2] = vertices[c].position[2] - vertices[a].position[2];
    n[0] = u[1]*v[2] - u[2]*v[1];
    n[1] = u[2]*v[0] - u[0]*v[2];
    n[2] = u[0]*v[1] - u[1]*v[0];
    if ((float)sqrt(n[0]*n[0] + n[1]*n[1] + n[2]*n[2]) < 10.0f) return 1;
    return 0;
}

// v50 0x0042a750, v51 0x0042bd70
void TriangulateFaceAroundCenter(SlvDiskSurface* face) {
    if (g_nSlvVertexes == 0x80000) AbortCompiler("MAX_MAP_DRAW_VERTS");
    MapDrawVertex* center = &g_aSlvVertexes[g_nSlvVertexes++];
    MapDrawVertex* vertices = &g_aSlvVertexes[face->firstVertex];
    int r, g, b, a;
    r = g = b = a = 0;
    for (int i = 0; i < face->vertexCount; i++) {
        center->position[0] += vertices[i].position[0];
        center->position[1] += vertices[i].position[1];
        center->position[2] += vertices[i].position[2];
        center->uv[0] += vertices[i].uv[0];
        center->uv[1] += vertices[i].uv[1];
        center->lightmap[0] += vertices[i].lightmap[0];
        center->lightmap[1] += vertices[i].lightmap[1];
        r += vertices[i].color[0];
        g += vertices[i].color[1];
        b += vertices[i].color[2];
        a += vertices[i].color[3];
    }
    float scale = 1.0 / face->vertexCount;
    center->position[0] *= scale;
    center->position[1] *= scale;
    center->position[2] *= scale;
    center->uv[0] *= scale;
    center->uv[1] *= scale;
    center->lightmap[0] *= scale;
    center->lightmap[1] *= scale;
    center->color[0] = r / face->vertexCount;
    center->color[1] = g / face->vertexCount;
    center->color[2] = b / face->vertexCount;
    center->color[3] = a / face->vertexCount;
    center->normal[0] = vertices->normal[0];
    center->normal[1] = vertices->normal[1];
    center->normal[2] = vertices->normal[2];
    if (g_nSlvIndexes + face->vertexCount * 3 > 0x80000) AbortCompiler("MAX_MAP_DRAW_INDEXES");
    int count = face->vertexCount;
    face->firstIndex = g_nSlvIndexes;
    face->indexCount = count * 3;
    int cursor = g_nSlvIndexes;
    for (i = 0; i < face->vertexCount; i++) {
        g_aSlvIndexes[cursor++] = count;
        g_aSlvIndexes[cursor++] = i;
        g_aSlvIndexes[cursor++] = (i + 1) % count;
    }
    g_nSlvIndexes += face->indexCount;
    face->vertexCount++;
}
}
