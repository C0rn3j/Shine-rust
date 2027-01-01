#include "../ShineMap/slv_tree.h"
#include "../ShineMap/facet.h"
#include "../ShineMap/lighting_vectors.inl"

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
extern double ceil(double), floor(double);
extern float g_aGridSpacing[3], g_aGridOrigin[3];
extern int g_aGridDimensions[3], g_nSlvGridPoints;
extern void PrintVerboseMessage(const char*, ...);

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

struct BakeTraceResult {
    float transmission[3], hit[3], fraction;
    int blocked;
};

struct BakeTraceScratch {
    float start[3], end[3];
    int leafCount;
#ifdef SHINEMAP_V51
    int field1c;
#endif
    int leaves[131072];
    BakeTraceResult* result;
};
#ifdef SHINEMAP_V51
typedef char CheckTraceScratchSize[sizeof(BakeTraceScratch) == 0x80024 ? 1 : -1];
#else
typedef char CheckTraceScratchSize[sizeof(BakeTraceScratch) == 0x80020 ? 1 : -1];
#endif

int TraceLightingBspSegment(int ref, float* start, float* end, BakeTraceScratch* scratch) {
    if (ref & 0x80000000) {
        if (ref & 0x40000000) {
            scratch->result->hit[0] = start[0];
            scratch->result->hit[1] = start[1];
            scratch->result->hit[2] = start[2];
            scratch->result->blocked = 1;
            return 1;
        }
#ifdef SHINEMAP_V51
        // The original checks the map leaf limit, larger than the scratch array.
        if (scratch->leafCount == 256000) return 0;
#else
        if (scratch->leafCount == 131072) return 0;
#endif
        scratch->leaves[scratch->leafCount] = ref & 0x3fffffff;
        scratch->leafCount++;
        return 0;
    }
    BakeTraceNode* node = &g_pBakeTraceNodes[ref];
    float a, b;
    switch (node->type) {
    case 0: a = start[0] - node->distance; b = end[0] - node->distance; break;
    case 1: a = start[1] - node->distance; b = end[1] - node->distance; break;
    case 2: a = start[2] - node->distance; b = end[2] - node->distance; break;
    default:
        a = start[0]*node->normal[0] + start[1]*node->normal[1] + start[2]*node->normal[2] - node->distance;
        b = end[0]*node->normal[0] + end[1]*node->normal[1] + end[2]*node->normal[2] - node->distance;
    }
    if (a >= -0.1 && b >= -0.1) return TraceLightingBspSegment(node->children[0], start, end, scratch);
    if (a < 0.1 && b < 0.1) return TraceLightingBspSegment(node->children[1], start, end, scratch);
    int side = a < 0;
    float fraction = a / (a - b);
    float mid[3];
    mid[0] = start[0] + fraction*(end[0] - start[0]);
    mid[1] = start[1] + fraction*(end[1] - start[1]);
    mid[2] = start[2] + fraction*(end[2] - start[2]);
    int blocked = TraceLightingBspSegment(node->children[side], start, mid, scratch);
    if (blocked) return blocked;
    return TraceLightingBspSegment(node->children[!side], mid, end, scratch);
}

#ifndef SHINEMAP_V51
extern BakeMesh SubdivideBakeMesh(BakeMesh, float, float);
void BuildPatchFacets(SlvDiskSurface* surface, BakeEffector* material, BakeTraceSurface* out) {
    BakeMesh patch;
    patch.width = surface->patchWidth;
    patch.height = surface->patchHeight;
    patch.vertices = &g_aSlvVertexes[surface->firstVertex];
    BakeMesh mesh = SubdivideBakeMesh(patch, 8, 9999);
    out->isPatch = 1;
    out->facetCount = (mesh.width - 1) * (mesh.height - 1) * 2;
    out->facets = (BakeFacet*)AllocateCompilerMemory(out->facetCount * sizeof(BakeFacet));
    out->material = material;
    int count = 0;
    for (int x = 0; x < mesh.width - 1; x++) {
        for (int y = 0; y < mesh.height - 1; y++) {
            MapDrawVertex* a = &mesh.vertices[y*mesh.width + x];
            MapDrawVertex* b = &mesh.vertices[(y+1)*mesh.width + x];
            MapDrawVertex* c = &mesh.vertices[(y+1)*mesh.width + x+1];
            MapDrawVertex* d = &mesh.vertices[y*mesh.width + x+1];
            if (BuildQuadFacet(&out->facets[count], a, b, c, d, surface, material)) {
                count++;
            } else {
                BuildTriangleFacet(&out->facets[count], a, b, c, surface, material);
                count++;
                BuildTriangleFacet(&out->facets[count], a, c, d, surface, material);
                count++;
            }
        }
    }
    out->facetCount = count;
}
#else
void ProcTree_FacetHelper(float* mins, float* maxs, float* center, float* radius) {
    center[0] = mins[0] + maxs[0];
    center[1] = mins[1] + maxs[1];
    center[2] = mins[2] + maxs[2];
    center[0] *= 0.5f;
    center[1] *= 0.5f;
    center[2] *= 0.5f;
    float delta[3];
    delta[0] = maxs[0] - center[0];
    delta[1] = maxs[1] - center[1];
    delta[2] = maxs[2] - center[2];
    *radius = Length(delta);
}
#endif

extern void ApplyFacetTransmission(BakeTraceScratch*, BakeEffector*, BakeFacet*, float*);

void IntersectLightingFacet(BakeTraceScratch* scratch, BakeEffector* material, BakeFacet* facet) {
    if (facet->edgeCount < 3) return;
    float a = scratch->start[0]*facet->normal[0] + scratch->start[1]*facet->normal[1]
            + scratch->start[2]*facet->normal[2] - facet->distance;
    if (a > -1 && a < 1) return;
    float b = scratch->end[0]*facet->normal[0] + scratch->end[1]*facet->normal[1]
            + scratch->end[2]*facet->normal[2] - facet->distance;
    if (b > -1 && b < 1) return;
    float fraction = (a - 0.1) / (a - b);
    if (fraction <= 0 || fraction >= scratch->result->fraction) return;
    float point[3];
    for (int i = 0; i < 3; i++)
        point[i] = scratch->start[i] + fraction*(scratch->end[i] - scratch->start[i]);
    for (i = 0; i < facet->edgeCount; i++) {
        float* edge = facet->edges[i];
        if (edge[3] + 0.1 < point[0]*edge[0] + point[1]*edge[1] + point[2]*edge[2]) break;
    }
    if (i != facet->edgeCount) return;
    if (material->lightFlowType) {
        ApplyFacetTransmission(scratch, material, facet, point);
    } else {
        scratch->result->transmission[0] = scratch->result->transmission[1] = scratch->result->transmission[2] = 0;
        scratch->result->fraction = fraction;
    }
}

extern void* memset(void*, int, unsigned);
extern int g_nWorkerThreads, g_nLightingTraces, g_nRejectedSpheres, g_nTestedSurfaces, g_nTestedFacets;
extern int g_bNoSurfaceTrace, g_nSlvSurfaces, g_aSlvLeafFaces[], g_nExcludedSurface;
extern BakeTraceSurface* g_aTraceSurfaces[];

void TraceLightingSegment(float* start, float* end, BakeTraceResult* result,
                          int testSurfacesAfterSolid, BakeTraceScratch* scratch) {
#ifdef SHINEMAP_V51
    int seen[16384];
#else
    int seen[4096];
#endif
    if (g_nWorkerThreads == 1) g_nLightingTraces++;
    result->transmission[0] = result->transmission[1] = result->transmission[2] = 1;
    scratch->start[0] = start[0];
    scratch->start[1] = start[1];
    scratch->start[2] = start[2];
    scratch->end[0] = end[0];
    scratch->end[1] = end[1];
    scratch->end[2] = end[2];
    scratch->result = result;
    scratch->leafCount = 0;
    result->fraction = 1;
    result->blocked = 0;
    if (TraceLightingBspSegment(0, start, end, scratch) && !testSurfacesAfterSolid) return;
    if (g_bNoSurfaceTrace) return;
    memset(seen, 0, ((g_nSlvSurfaces + 7) / 8) * sizeof(int));
    float fraction = result->fraction;
    for (int i = 0; i < scratch->leafCount; i++) {
        SlvLeaf* leaf = &g_aSlvLeaves[scratch->leaves[i]];
        for (unsigned j = 0; j < (unsigned)leaf->faceCount; j++) {
            int index = g_aSlvLeafFaces[leaf->firstFace + j];
            // Only the low eight bits of each 32-bit entry are used.
            int shift = index & 7;
            if ((1 << shift) & seen[index >> 3]) continue;
            seen[index >> 3] |= 1 << shift;
            BakeTraceSurface* surface = g_aTraceSurfaces[index];
            if (!surface || index == g_nExcludedSurface) continue;
            if (RejectLightingSurfaceSphere(scratch->start, scratch->end, surface->center, surface->radius)) {
                if (g_nWorkerThreads == 1) g_nRejectedSpheres++;
                continue;
            }
            if (g_nWorkerThreads == 1) {
                g_nTestedSurfaces++;
                g_nTestedFacets += surface->facetCount;
            }
            for (int k = 0; k < surface->facetCount; k++)
                IntersectLightingFacet(scratch, surface->material, &surface->facets[k]);
        }
        if (result->fraction < fraction) {
            result->blocked = 1;
            break;
        }
    }
    for (i = 0; i < 3; i++)
        result->hit[i] = start[i] + result->fraction*(end[i] - start[i]);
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
