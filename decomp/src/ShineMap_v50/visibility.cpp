#include "../ShineMap/visibility.h"

struct VisWinding {
#ifndef SHINEMAP_V51
    int field00;
#endif
    int count;
    float points[1][3]; // variable-length tail
};

struct VisPortal {
#ifdef SHINEMAP_V51
    int number, hint, removed;
#endif
    float normal[3], distance;
    int destination;
    float center[3], radius;
    VisWinding* winding;
    int status;
    unsigned char *facing, *reachable, *visible;
    int candidateCount;
#ifdef SHINEMAP_V51
    int field48;
#endif
};

struct VisCluster {
    int count;
#ifdef SHINEMAP_V51
    int mergedParent;
#endif
    int flags;
    VisPortal* portals[128];
};

extern "C" {
extern double sqrt(double);
#pragma intrinsic(sqrt)
extern float g_vecOrigin[3];
extern VisPortal* g_pDirectedPortals;
extern VisCluster* g_pVisibilityClusters;
extern int g_nPortalCount, g_nVisibilityClusters;
extern int CountSetBits(const unsigned char*, int);
extern void PrintCompilerMessage(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern void* memcpy(void*, const void*, unsigned);
#pragma intrinsic(memcpy)
extern int g_nClusterRowBytes, g_nClusterRowWords;
extern unsigned char *g_pUncompressedPvs, *g_pVisibilityCursor, *g_pVisibilityStart, *g_pVisibilityEnd;

void FloodPortalCandidates(VisPortal* source, int clusterIndex) {
    VisCluster* cluster = &g_pVisibilityClusters[clusterIndex];
    for (int i = 0; i < cluster->count; i++) {
        VisPortal* p = cluster->portals[i];
#ifdef SHINEMAP_V51
        if (p->removed) continue;
#endif
        int index = p - g_pDirectedPortals;
        if (!(source->facing[index >> 3] & (1 << (index & 7)))) continue;
        if (source->reachable[index >> 3] & (1 << (index & 7))) continue;
        source->reachable[index >> 3] |= 1 << (index & 7);
        FloodPortalCandidates(source, p->destination);
    }
}

void ComputePortalPlane(VisWinding* w, float* plane) {
    float a[3], b[3];
    a[0] = w->points[2][0] - w->points[1][0];
    a[1] = w->points[2][1] - w->points[1][1];
    a[2] = w->points[2][2] - w->points[1][2];
    b[0] = w->points[0][0] - w->points[1][0];
    b[1] = w->points[0][1] - w->points[1][1];
    b[2] = w->points[0][2] - w->points[1][2];
    plane[0] = b[1]*a[2] - b[2]*a[1];
    plane[1] = b[2]*a[0] - b[0]*a[2];
    plane[2] = b[0]*a[1] - b[1]*a[0];
    float length = sqrt(plane[0]*plane[0] + plane[1]*plane[1] + plane[2]*plane[2]);
    if (length == 0.0) {
        plane[0] = plane[1] = plane[2] = 0;
    } else {
        float scale = 1.0 / length;
        plane[0] *= scale;
        plane[1] *= scale;
        plane[2] *= scale;
    }
    plane[3] = w->points[0][0]*plane[0] + w->points[0][1]*plane[1] + w->points[0][2]*plane[2];
}

#ifdef SHINEMAP_V51
int CountClusterVisibilityBits(const unsigned char* portalBits, unsigned char* clusterBits) {
    for (int i = 0; i < g_nPortalCount * 2; i++) {
        if (portalBits[i >> 3] & (1 << (i & 7))) {
            int dest = g_pDirectedPortals[i].destination;
            clusterBits[dest >> 3] |= 1 << (dest & 7);
        }
    }
    for (i = 0; i < g_nVisibilityClusters; i++) {
        int parent = i;
        VisCluster* cluster = &g_pVisibilityClusters[parent];
        while (cluster->mergedParent >= 0) {
            parent = cluster->mergedParent;
            cluster = &g_pVisibilityClusters[parent];
        }
        if (clusterBits[parent >> 3] & (1 << (parent & 7)))
            clusterBits[i >> 3] |= 1 << (i & 7);
    }
    return CountSetBits(clusterBits, g_nVisibilityClusters);
}

// Despite the inventory name, a nonzero result rejects the merge.
int CanMergeVisLeaves(VisWinding* a, VisWinding* b, float* planeA, float* planeB) {
    if (!a || !b) return 0;
    for (int i = 0; i < a->count; i++) {
        float* p = a->points[i];
        if (p[0]*planeB[0] + p[1]*planeB[1] + p[2]*planeB[2] - planeB[3] > 0.2) return 1;
    }
    for (i = 0; i < b->count; i++) {
        float* p = b->points[i];
        if (p[0]*planeA[0] + p[1]*planeA[1] + p[2]*planeA[2] - planeA[3] > 0.2) return 1;
    }
    return 0;
}
#else
int ComparePortalCandidateCounts(VisPortal** left, VisPortal** right) {
    if ((*left)->candidateCount == (*right)->candidateCount) return 0;
    return (*left)->candidateCount < (*right)->candidateCount ? -1 : 1;
}
#endif

void ComputePortalBoundingSphere(VisPortal* portal) {
    VisWinding* w = portal->winding;
    float center[3];
    center[0] = g_vecOrigin[0];
    center[1] = g_vecOrigin[1];
    center[2] = g_vecOrigin[2];
    for (int i = 0; i < w->count; i++) {
        center[0] += w->points[i][0];
        center[1] += w->points[i][1];
        center[2] += w->points[i][2];
    }
    for (i = 0; i < 3; i++) center[i] /= w->count;
    float radius = 0;
    for (i = 0; i < w->count; i++) {
        float x = w->points[i][0] - center[0];
        float y = w->points[i][1] - center[1];
        float z = w->points[i][2] - center[2];
        float distance = sqrt(x*x + y*y + z*z);
        if (distance > radius) radius = distance;
    }
    portal->center[0] = center[0];
    portal->center[1] = center[1];
    portal->center[2] = center[2];
    portal->radius = radius;
}

void BuildClusterHearability() {
    unsigned char row[32000], compressed[32000];
    PrintCompilerMessage("Building PHA...\n");
    int total = 0;
    for (int i = 0; i < g_nVisibilityClusters; i++) {
        unsigned char* original = g_pUncompressedPvs + i * g_nClusterRowBytes;
        memcpy(row, original, g_nClusterRowBytes);
        // Only the original PVS selects rows to union, even as row grows.
        for (int j = 0; j < g_nClusterRowBytes; j++) {
            int bits = original[j];
            if (!bits) continue;
            for (int k = 0; k < 8; k++) {
                if (!(bits & (1 << k))) continue;
                int cluster = j * 8 + k;
                if (cluster >= g_nVisibilityClusters) AbortCompiler("Bad bit in PVS");
                unsigned* src = (unsigned*)(g_pUncompressedPvs + cluster * g_nClusterRowBytes);
                for (int word = 0; word < g_nClusterRowWords; word++)
                    ((unsigned*)row)[word] |= src[word];
            }
        }
        for (j = 0; j < g_nVisibilityClusters; j++)
            if (row[j >> 3] & (1 << (j & 7))) total++;
        int size = CompressVisibilityRow(row, compressed);
        unsigned char* dst = g_pVisibilityCursor;
        g_pVisibilityCursor += size;
        if (g_pVisibilityCursor > g_pVisibilityEnd) AbortCompiler("Vismap expansion overflow");
        g_pVisibilityHeader->offsets[i][1] = dst - g_pVisibilityStart;
        memcpy(dst, compressed, size);
    }
    PrintCompilerMessage("Average leafs hearable: %i\n", total / g_nVisibilityClusters);
}

}
