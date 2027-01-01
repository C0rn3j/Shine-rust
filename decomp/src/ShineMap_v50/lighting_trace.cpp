#include "../ShineMap/slv_tree.h"

struct BakeTraceNode {
    int type;
    float normal[3], distance;
    int children[2], plane;
};
typedef char CheckTraceNodeSize[sizeof(BakeTraceNode) == 32 ? 1 : -1];

extern "C" {
extern BakeTraceNode *g_pBakeTraceNodes, *g_pNextTraceNode;
extern int ClassifyPlaneNormal(float*);
extern void* AllocateCompilerMemory(int);
extern void BuildLightingFacets();
extern double sqrt(double);
extern double ceil(double), floor(double);
extern float g_aGridSpacing[3], g_aGridOrigin[3];
extern int g_aGridDimensions[3], g_nSlvGridPoints;
extern void PrintVerboseMessage(const char*, ...);
#pragma intrinsic(sqrt)

void CrossLightingVectors(float* a, float* b, float* out) {
    out[0] = a[1]*b[2] - a[2]*b[1];
    out[1] = a[2]*b[0] - a[0]*b[2];
    out[2] = a[0]*b[1] - a[1]*b[0];
}

float NormalizeLightingVector(float* v, float* out) {
    double length = sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length == 0.0) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    double scale = 1.0 / length;
    out[0] = v[0]*scale;
    out[1] = v[1]*scale;
    out[2] = v[2]*scale;
    return length;
}

void BuildLightingTraceNode(int index) {
    BakeTraceNode* node = g_pNextTraceNode++;
    SlvNode* src = &g_aSlvNodes[index];
    node->plane = src->plane;
    SlvPlane* plane = &g_aSlvPlanes[src->plane];
    node->type = ClassifyPlaneNormal(plane->normal);
    node->normal[0] = plane->normal[0];
    node->normal[1] = plane->normal[1];
    node->normal[2] = plane->normal[2];
    node->distance = plane->distance;
    for (int i = 0; i < 2; i++) {
        if (src->children[i] < 0) {
            int leaf = -1 - src->children[i];
            if (g_aSlvLeaves[leaf].cluster == -1) node->children[i] = leaf | 0xc0000000;
            else node->children[i] = leaf | 0x80000000;
        } else {
            node->children[i] = g_pNextTraceNode - g_pBakeTraceNodes;
            BuildLightingTraceNode(src->children[i]);
        }
    }
}

void BuildLightingTraceData() {
#ifdef SHINEMAP_V51
    const int capacity = 512000;
#else
    const int capacity = 524288;
#endif
    void* memory = AllocateCompilerMemory((capacity + 1) * sizeof(BakeTraceNode));
    g_pBakeTraceNodes = (BakeTraceNode*)(((unsigned)memory + 31) & ~31);
    g_pNextTraceNode = g_pBakeTraceNodes;
    BuildLightingTraceNode(0);
    BuildLightingFacets();
}

int TestLightingPointInNode(float* point, int ref) {
    while (!(ref & 0x80000000)) {
        BakeTraceNode* node = &g_pBakeTraceNodes[ref];
        float d;
        switch (node->type) {
        case 0: d = point[0]; break;
        case 1: d = point[1]; break;
        case 2: d = point[2]; break;
        default: d = point[0]*node->normal[0] + point[1]*node->normal[1] + point[2]*node->normal[2];
        }
        d -= node->distance;
        if (d == 0) return TestLightingPointInNode(point, node->children[0]) |
                           TestLightingPointInNode(point, node->children[1]);
        if (d > 0) ref = node->children[0];
        else ref = node->children[1];
    }
    return (ref >> 30) & 1;
}

int IsLightingPointSolid(float* point) {
    return TestLightingPointInNode(point, 0);
}

static inline void Project(float* start, double d, float* dir, float* out) {
    out[0] = start[0] + d*dir[0];
    out[1] = start[1] + d*dir[1];
    out[2] = start[2] + d*dir[2];
}

static inline float Length(float* dir) {
    return sqrt(dir[0]*dir[0] + dir[1]*dir[1] + dir[2]*dir[2]);
}

int RejectLightingSurfaceSphere(float* start, float* end, float* center, float radius) {
    float dir[3], delta[3];
    dir[0] = end[0] - start[0];
    dir[1] = end[1] - start[1];
    dir[2] = end[2] - start[2];
    float length = NormalizeLightingVector(dir, dir);
    delta[0] = center[0] - start[0];
    delta[1] = center[1] - start[1];
    delta[2] = center[2] - start[2];
    float d = delta[0]*dir[0] + delta[1]*dir[1] + delta[2]*dir[2];
    // Both binaries multiply the segment length by the sphere radius here.
    if (length * radius < d) return 1;
    if (d < -radius) return 1;
    Project(start, d, dir, delta);
    dir[0] = delta[0] - center[0];
    dir[1] = delta[1] - center[1];
    dir[2] = delta[2] - center[2];
    if (Length(dir) > radius) return 1;
    return 0;
}

void ComputeLightGridBounds() {
    float maxs[3];
    for (int i = 0; i < 3; i++) {
        g_aGridOrigin[i] = ceil(g_aSlvModels[0].mins[i] / g_aGridSpacing[i]) * g_aGridSpacing[i];
        maxs[i] = floor(g_aSlvModels[0].maxs[i] / g_aGridSpacing[i]) * g_aGridSpacing[i];
        g_aGridDimensions[i] = (maxs[i] - g_aGridOrigin[i]) / g_aGridSpacing[i] + 1;
    }
    g_nSlvGridPoints = g_aGridDimensions[0] * g_aGridDimensions[1] * g_aGridDimensions[2];
#ifndef SHINEMAP_V51
    PrintVerboseMessage("%5i grid points\n", g_nSlvGridPoints);
#endif
}
}
