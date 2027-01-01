#include "slv_surface.h"

struct BakeEffectorManager {
    MapSurfaceSettings* ResolveBakeEffector(char* name, int lightmapIndex, int kind, unsigned options);
};

extern "C" {
extern void* memcpy(void*, const void*, unsigned);
extern void AbortCompiler(const char*, ...);
extern int IsTriangleDegenerate(MapDrawVertex*, int, int, int);
extern void TriangulateFaceAroundCenter(SlvDiskSurface*);
extern void SubdivideTessellationPolygon(int, MapDrawVertex*, int);
extern void EmitAlternateFaceGeometry(SlvDiskSurface*);
extern int g_nSlvIndexes, g_nTessTriangles;
extern int g_aSlvIndexes[];
extern MapDrawVertex g_aSlvVertexes[];
extern BakeEffectorManager g_effectorManager;
extern MapEffector g_aEffectors[];
extern int g_nStripFaces, g_nFanFaces, g_nFogSubdivision;

// v50 0x0042a360, v51 0x0042b980
void TriangulateSlvFace(SlvDiskSurface* face) {
    int indices[1024], count;
    int required = (face->vertexCount - 2) * 3;
    if (required > 1024) AbortCompiler("MAX_INDICES exceeded for surface");
    for (int start = 0; start < face->vertexCount; start++) {
        int n = face->vertexCount;
        count = 0;
        for (int i = 0; i < n - 2 - i; ) {
            int a = (n - 1 - i + start) % n;
            int b = (i + start) % n;
            int c = (n - 2 - i + start) % n;
            if (IsTriangleDegenerate(&g_aSlvVertexes[face->firstVertex], a, b, c)) break;
            indices[count] = a;
            indices[count+1] = b;
            indices[count+2] = c;
            count += 3;
            if (i + 1 != n - 1 - i) {
                a = (n - 2 - i + start) % n;
                b = (i + start) % n;
                c = (i + 1 + start) % n;
                if (IsTriangleDegenerate(&g_aSlvVertexes[face->firstVertex], a, b, c)) break;
                indices[count] = a;
                indices[count+1] = b;
                indices[count+2] = c;
                count += 3;
                i++;
            }
        }
        if (count == required) break;
    }
    if (count < required) {
        g_nFanFaces++;
        TriangulateFaceAroundCenter(face);
    } else {
        g_nStripFaces++;
        if (g_nSlvIndexes + count > 0x80000) AbortCompiler("MAX_MAP_DRAW_INDEXES");
        face->indexCount = count;
        face->firstIndex = g_nSlvIndexes;
        memcpy(&g_aSlvIndexes[g_nSlvIndexes], indices, count * sizeof(int));
        g_nSlvIndexes += count;
    }
    MapSurfaceSettings* settings = g_effectorManager.ResolveBakeEffector(
        g_aEffectors[face->effector].name, -1, 1, g_aEffectors[face->effector].flags);
    if (settings) {
        int size = settings->subdivision;
        if (face->fogIndex >= 0 && (size <= 0 || (g_nFogSubdivision > 0 && size > g_nFogSubdivision)))
            size = g_nFogSubdivision;
        if (size) {
            MapDrawVertex vertices[256];
            g_nTessTriangles = 0;
            memcpy(vertices, &g_aSlvVertexes[face->firstVertex], face->vertexCount * sizeof(MapDrawVertex));
            SubdivideTessellationPolygon(face->vertexCount, vertices, size);
            EmitAlternateFaceGeometry(face);
        }
    }
}
}
