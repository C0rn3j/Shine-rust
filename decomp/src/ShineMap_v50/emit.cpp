#include "../ShineMap/lightmap.h"

// EmitAreaPortalSurface passes four floats to the routine labeled CRect::CRect.
struct Color4f {
    float r, g, b, a;
    Color4f(float red, float green, float blue, float alpha);
    Color4f operator=(const Color4f& src);
};

// v50 0x0042b050, v51 0x0042c2b0
Color4f::Color4f(float red, float green, float blue, float alpha)
    : r(red), g(green), b(blue), a(alpha) {}

// v50 0x0042b6f0, v51 0x0042c2d0
Color4f Color4f::operator=(const Color4f& src) {
    r = src.r;
    g = src.g;
    b = src.b;
    a = src.a;
    return *this;
}

struct SlvDiskSurface {
    int effector, fogIndex, kind;
    int firstVertex, vertexCount, firstIndex, indexCount;
    int altFirstVertex, altVertexCount, altFirstIndex, altIndexCount;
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

struct TessVertex {
    float position[3], uv[2], lightmap[2];
    unsigned int color;
    int index;
};

struct TessTriangle {
    TessVertex corners[3];
};

#ifdef SHINEMAP_V51
enum { MAX_SUBDIVIDED_TRIS = 4096 };
#else
enum { MAX_SUBDIVIDED_TRIS = 2048 };
#endif

extern int g_nTessTriangles, g_nTessVertices;
extern TessTriangle g_aTessTriangles[];
extern TessVertex g_aTessVertices[];
extern void AbortCompilerFormatted(const char*, ...);
extern double floor(double), ceil(double), fabs(double);
#pragma intrinsic(fabs)
extern void* memcpy(void*, const void*, unsigned);

// v50 0x0042b070, v51 0x0042c670
void ComputeTessellationBounds(int count, MapDrawVertex* vertices, float* mins, float* maxs) {
    mins[0] = mins[1] = mins[2] = 9999;
    maxs[0] = maxs[1] = maxs[2] = -9999;
    for (int i = 0; i < count; i++) {
        for (int j = 0; j < 3; j++) {
            if (mins[j] > vertices[i].position[j]) mins[j] = vertices[i].position[j];
            if (maxs[j] < vertices[i].position[j]) maxs[j] = vertices[i].position[j];
        }
    }
}

// Keep the indexed expressions visible to VC6 for address calculation.
#define COPY_TWO(dst, src) do { (dst)[0] = (src)[0]; (dst)[1] = (src)[1]; } while (0)
#define COPY_THREE(dst, src) do { COPY_TWO(dst, src); (dst)[2] = (src)[2]; } while (0)
#define APPEND_VERTEX(side, v) do { \
    COPY_THREE(outputs[side][counts[side]].position, (v).position); \
    COPY_TWO(outputs[side][counts[side]].uv, (v).uv); \
    COPY_TWO(outputs[side][counts[side]].lightmap, (v).lightmap); \
    outputs[side][counts[side]].packedColor = (v).packedColor; \
    counts[side]++; \
} while (0)

// v50 0x0042b100, v51 0x0042c700
void SplitTessellationPolygon(int count, MapDrawVertex* vertices, int* counts,
                              MapDrawVertex outputs[][64], float* normal, float distance) {
    float distances[64];
    int sides[64], totals[3];
    static float dot;
    totals[0] = totals[1] = totals[2] = 0;
    for (int i = 0; i < count; i++) {
        float* p = vertices[i].position;
        dot = p[0]*normal[0] + p[1]*normal[1] + p[2]*normal[2] - distance;
        distances[i] = dot;
        if (dot > 0.1) sides[i] = 0;
        else if (dot < -0.1) sides[i] = 1;
        else sides[i] = 2;
        totals[sides[i]]++;
    }
    distances[i] = distances[0];
    sides[i] = sides[0];
    counts[0] = counts[1] = 0;
    // Both unsplit cases use slot zero. VC6 merges these exits after register allocation.
    if (!totals[0]) {
        counts[0] = count;
        memcpy(outputs[0], vertices, count * sizeof(MapDrawVertex));
        return;
    }
    if (!totals[1]) {
        counts[0] = count;
        memcpy(outputs[0], vertices, count * sizeof(MapDrawVertex));
        return;
    }
    for (i = 0; i < count; i++) {
        if (sides[i] == 2) {
            APPEND_VERTEX(0, vertices[i]);
            APPEND_VERTEX(1, vertices[i]);
            continue;
        }
        if (sides[i] == 0) APPEND_VERTEX(0, vertices[i]);
        else if (sides[i] == 1) APPEND_VERTEX(1, vertices[i]);
        if (sides[i+1] == 2 || sides[i+1] == sides[i]) continue;
        dot = distances[i] / (distances[i] - distances[i+1]);
        MapDrawVertex* next = vertices + (i+1) % count;
        float mid[3], u, v, lightU, lightV;
        for (int j = 0; j < 3; j++) {
            if (normal[j] == 1) mid[j] = distance;
            else if (normal[j] == -1) mid[j] = -distance;
            else mid[j] = vertices[i].position[j] +
                dot * (next->position[j] - vertices[i].position[j]);
        }
        COPY_THREE(outputs[0][counts[0]].position, mid);
        outputs[0][counts[0]].uv[0] = u = vertices[i].uv[0] + dot * (next->uv[0] - vertices[i].uv[0]);
        outputs[0][counts[0]].uv[1] = v = vertices[i].uv[1] + dot * (next->uv[1] - vertices[i].uv[1]);
        outputs[0][counts[0]].lightmap[0] = lightU = vertices[i].lightmap[0] +
            dot * (next->lightmap[0] - vertices[i].lightmap[0]);
        outputs[0][counts[0]].lightmap[1] = lightV = vertices[i].lightmap[1] +
            dot * (next->lightmap[1] - vertices[i].lightmap[1]);
        outputs[0][counts[0]].packedColor = 0xffffffff;
        counts[0]++;
        COPY_THREE(outputs[1][counts[1]].position, mid);
        outputs[1][counts[1]].uv[0] = u;
        outputs[1][counts[1]].uv[1] = v;
        outputs[1][counts[1]].lightmap[0] = lightU;
        outputs[1][counts[1]].lightmap[1] = lightV;
        outputs[1][counts[1]].packedColor = 0xffffffff;
        counts[1]++;
    }
}
#undef APPEND_VERTEX

// v50 0x0042b730, v51 0x0042ccf0
void AppendTessellationTriangles(int count, MapDrawVertex* vertices) {
    if (count - 1 <= 1) return;
    for (int i = 1, remaining = count - 2; remaining; i++, remaining--) {
        if (g_nTessTriangles >= MAX_SUBDIVIDED_TRIS)
            AbortCompilerFormatted("CTess::mfPutPolygonInPool: mtNumEmittedTris > MAX_SUBDIVIDED_TRIS");
        int idx = g_nTessTriangles;
        COPY_THREE(g_aTessTriangles[idx].corners[0].position, vertices[0].position);
        COPY_THREE(g_aTessTriangles[idx].corners[1].position, vertices[i].position);
        COPY_THREE(g_aTessTriangles[idx].corners[2].position, vertices[i+1].position);
        COPY_TWO(g_aTessTriangles[idx].corners[0].uv, vertices[0].uv);
        COPY_TWO(g_aTessTriangles[idx].corners[1].uv, vertices[i].uv);
        COPY_TWO(g_aTessTriangles[idx].corners[2].uv, vertices[i+1].uv);
        COPY_TWO(g_aTessTriangles[idx].corners[0].lightmap, vertices[0].lightmap);
        COPY_TWO(g_aTessTriangles[idx].corners[1].lightmap, vertices[i].lightmap);
        COPY_TWO(g_aTessTriangles[idx].corners[2].lightmap, vertices[i+1].lightmap);
        g_nTessTriangles++;
    }
}

// v50 0x0042b850, v51 0x0042ce10
void SubdivideTessellationPolygon(int count, MapDrawVertex* vertices, int subdivision) {
    MapDrawVertex halves[2][64];
    float mins[3], maxs[3], normal[3], point[3];
    int counts[2];
    ComputeTessellationBounds(count, vertices, mins, maxs);
    float size = (float)subdivision;
    for (int axis = 0; axis < 3; axis++) {
        normal[0] = normal[1] = normal[2] = 0;
        point[0] = point[1] = point[2] = 0;
        int low = (int)floor((mins[axis] + 0.1f) / size) * size;
        int high = (int)ceil((maxs[axis] - 0.1f) / size) * size;
        int span = high - low;
        normal[axis] = -1;
        point[axis] = low + subdivision;
        float distance = point[0]*normal[0] + point[1]*normal[1] + point[2]*normal[2];
        if (span > subdivision) {
            SplitTessellationPolygon(count, vertices, counts, halves, normal, distance);
            SubdivideTessellationPolygon(counts[0], halves[0], subdivision);
            SubdivideTessellationPolygon(counts[1], halves[1], subdivision);
            return;
        }
    }
    AppendTessellationTriangles(count, vertices);
}

static inline int SamePosition(float* a, float* b) {
    for (int axis = 0; axis < 3; axis++)
        if (fabs(a[axis] - b[axis]) > 0.001) return 0;
    return 1;
}

// v50 0x0042b9d0, v51 0x0042cf90
void WeldTessellationVertices() {
    g_nTessVertices = 0;
    for (int i = 0; i < g_nTessTriangles; i++) {
        for (int j = 0; j < 3; j++) {
            for (int k = 0; k < g_nTessVertices; k++) {
                if (SamePosition(g_aTessVertices[k].position, g_aTessTriangles[i].corners[j].position)) {
                    g_aTessTriangles[i].corners[j].index = k;
                    goto nextCorner;
                }
            }
            g_aTessVertices[g_nTessVertices] = g_aTessTriangles[i].corners[j];
            g_aTessTriangles[i].corners[j].index = g_nTessVertices;
            g_aTessVertices[g_nTessVertices].index = g_nTessVertices;
            g_nTessVertices++;
        nextCorner:;
        }
    }
}

// v50 0x0042baf0, v51 0x0042d0b0
void EmitAlternateFaceGeometry(SlvDiskSurface* face) {
    WeldTessellationVertices();
    MapDrawVertex* vertices = &g_aSlvVertexes[g_nSlvVertexes];
    if (g_nSlvVertexes + g_nTessVertices > 0x80000) AbortCompiler("MAX_MAP_DRAW_VERTS");
    if (g_nSlvIndexes + g_nTessTriangles * 3 > 0x80000) AbortCompiler("MAX_MAP_DRAW_INDEXES");
    int* indices = &g_aSlvIndexes[g_nSlvIndexes];
    face->altVertexCount = g_nTessVertices;
    face->altIndexCount = g_nTessTriangles * 3;
    face->altFirstVertex = g_nSlvVertexes;
    face->altFirstIndex = g_nSlvIndexes;
    g_nSlvVertexes += face->altVertexCount;
    g_nSlvIndexes += face->altIndexCount;
    for (int i = 0; i < g_nTessVertices; i++, vertices++) {
        TessVertex* v = &g_aTessVertices[i];
        COPY_THREE(vertices->position, v->position);
        COPY_TWO(vertices->uv, v->uv);
        COPY_TWO(vertices->lightmap, v->lightmap);
        vertices->packedColor = v->color;
    }
    for (i = 0; i < g_nTessTriangles; i++)
        for (int j = 0; j < 3; j++)
            *indices++ = g_aTessTriangles[i].corners[j].index;
}
#undef COPY_TWO
#undef COPY_THREE
}
