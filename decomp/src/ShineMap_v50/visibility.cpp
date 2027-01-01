#include "../ShineMap/visibility.h"

#ifdef SHINEMAP_V51
enum { MAX_FLOW_POINTS = 32 };
#else
enum { MAX_FLOW_POINTS = 12 };
#endif

struct VisWinding {
#ifndef SHINEMAP_V51
    int field00;
#endif
    int count;
    float points[MAX_FLOW_POINTS][3]; // fixed in flow frames, variable length on the heap
};

struct VisPlane {
    float normal[3], distance;
};

struct VisPassage {
    VisPassage* next;
    unsigned char canSee[1];
};

struct VisPortal {
#ifdef SHINEMAP_V51
    int number, hint, removed;
#endif
    VisPlane plane;
    int destination;
    float center[3], radius;
    VisWinding* winding;
    int status;
    unsigned char *facing, *reachable, *visible;
    int candidateCount;
#ifdef SHINEMAP_V51
    VisPassage* passages;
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
extern void PrintVerboseMessage(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern void* memcpy(void*, const void*, unsigned);
extern void* memset(void*, int, unsigned);
#pragma intrinsic(memcpy, memset)
extern int g_nPortalRowBytes, g_nPortalRowWords, g_nTotalVisible;
extern int g_nClusterRowBytes, g_nClusterRowWords;
extern unsigned char *g_pUncompressedPvs, *g_pVisibilityCursor, *g_pVisibilityStart, *g_pVisibilityEnd;
extern VisPortal* g_sortedPortals[];
extern int g_nVisThreads, g_nVisTestLevel, g_bFastVisibility, g_bDisablePortalSort, g_bVisVerbose;
extern char g_szVisInputDir[], g_szTempOutputDir[];
extern int ConvertStringToInteger(const char*);
extern char* strcpy(char*, const char*);
#ifdef SHINEMAP_V51
extern int g_bMergeVis, g_bNoPassage, g_bDeletePortalFile;
extern int CompareStringsIgnoreCase(const char*, const char*);
#define CompareVisOption CompareStringsIgnoreCase
#else
extern int strcmp(const char*, const char*);
#define CompareVisOption strcmp
#endif

// Return the last consumed argument so the stage dispatcher can resume.
int ParseVisibilityOptions(int start, int argc, char** argv) {
    for (int index = start; index < argc; index++) {
        if (!CompareVisOption(argv[index], "-threads")) {
            g_nVisThreads = ConvertStringToInteger(argv[index + 1]);
            index++;
        } else if (!CompareVisOption(argv[index], "-tmpin")) {
            strcpy(g_szVisInputDir, "/tmp");
        } else if (!CompareVisOption(argv[index], "-tmpout")) {
            strcpy(g_szTempOutputDir, "/tmp");
        } else if (!CompareVisOption(argv[index], "-fast")) {
#ifndef SHINEMAP_V51
            PrintCompilerMessage("fastvis = true\n");
#endif
            g_bFastVisibility = 1;
#ifdef SHINEMAP_V51
        } else if (!CompareVisOption(argv[index], "-merge")) {
            g_bMergeVis = 1;
        } else if (!CompareVisOption(argv[index], "-nopassage")) {
            g_bNoPassage = 1;
#endif
        } else if (!CompareVisOption(argv[index], "-level")) {
            g_nVisTestLevel = ConvertStringToInteger(argv[index + 1]);
#ifndef SHINEMAP_V51
            PrintCompilerMessage("testlevel = %i\n", g_nVisTestLevel);
#endif
            index++;
        } else if (!CompareVisOption(argv[index], "-v")) {
#ifndef SHINEMAP_V51
            PrintCompilerMessage("verbose = true\n");
#endif
            g_bVisVerbose = 1;
        } else if (!CompareVisOption(argv[index], "-nosort")) {
#ifndef SHINEMAP_V51
            PrintCompilerMessage("nosort = true\n");
#endif
            g_bDisablePortalSort = 1;
#ifdef SHINEMAP_V51
        } else if (!CompareVisOption(argv[index], "-delprt")) {
            g_bDeletePortalFile = 1;
#endif
        } else break;
    }
    return index - 1;
}
#undef CompareVisOption

struct VisFlowFrame {
    int mightSee[1024];
    VisFlowFrame* next;
    VisCluster* cluster;
    VisPortal* portal;
    VisWinding* source;
    VisWinding* pass;
    VisWinding scratch[3];
    int available[3];
    VisPlane plane;
#ifdef SHINEMAP_V51
    int depth;
    VisPlane separators[2][128];
    int separatorCount[2];
#endif
};
typedef char CheckVisFlowFrameSize[sizeof(VisFlowFrame) ==
#ifdef SHINEMAP_V51
    0x24c8
#else
    0x11f8
#endif
    ? 1 : -1];

struct VisFlowState {
    VisPortal* base;
    int chains;
    VisFlowFrame head;
};

extern void RecursePortalFlow(int, VisFlowState*, VisFlowFrame*);

static inline VisWinding* AllocStackWinding(VisFlowFrame* frame) {
    for (int i = 0; i < 3; i++) {
        if (frame->available[i]) {
            frame->available[i] = 0;
            return &frame->scratch[i];
        }
    }
    AbortCompiler("AllocStackWinding: failed");
    return 0;
}

static inline void FreeStackWinding(VisWinding* w, VisFlowFrame* frame) {
    int i = w - frame->scratch;
    if (i < 0 || i > 2) return;
    if (frame->available[i])
#ifdef SHINEMAP_V51
        AbortCompiler("FreeStackWinding: allready free");
#else
        AbortCompiler("FreeStackWinding: allready sfree");
#endif
    frame->available[i] = 1;
}

static __forceinline void AppendVisPoint(VisWinding* w, float* p) {
    w->points[w->count][0] = p[0];
    w->points[w->count][1] = p[1];
    w->points[w->count][2] = p[2];
    w->count++;
}

// The flow variant owns scratch slots; the passage variant borrows its output.
static __forceinline VisWinding* ClipVisPoints(int useStack, VisWinding* w, VisFlowFrame* frame,
                                              VisWinding* out, VisPlane* plane) {
    enum { FRONT, BACK, ON };
    float distances[128], mid[3];
    int sides[128], counts[3];
    counts[0] = counts[1] = counts[2] = 0;
    for (int i = 0; i < w->count; i++) {
        float* normal = plane->normal;
#ifdef SHINEMAP_V51
        float* p = w->points[i];
        float d = distances[i] = p[0]*normal[0] + p[1]*normal[1] + p[2]*normal[2] - plane->distance;
#else
        // Keep the first product grouped for VC6 RTM's x87 load order.
        float d = distances[i] = (w->points[i][0]*normal[0]) + w->points[i][1]*normal[1]
                               + w->points[i][2]*normal[2] - plane->distance;
#endif
        if (d > 0.1) sides[i] = FRONT;
        else if (d < -0.1) sides[i] = BACK;
        else sides[i] = ON;
        counts[sides[i]]++;
    }
    if (!counts[BACK]) return w;
    if (!counts[FRONT]) {
        if (useStack) FreeStackWinding(w, frame);
        return 0;
    }
    distances[i] = distances[0];
    sides[i] = sides[0];
    if (useStack) out = AllocStackWinding(frame);
    out->count = 0;
    for (int point = 0; point < w->count; point++) {
        if (out->count == MAX_FLOW_POINTS) {
            if (useStack) FreeStackWinding(out, frame);
            return w;
        }
        float* a = w->points[point];
        if (sides[point] == ON) {
            AppendVisPoint(out, a);
            continue;
        }
        if (sides[point] == FRONT) AppendVisPoint(out, a);
        if (sides[point+1] == ON || sides[point+1] == sides[point]) continue;
        if (out->count == MAX_FLOW_POINTS) {
            if (useStack) FreeStackWinding(out, frame);
            return w;
        }
        float* b = w->points[(point+1) % w->count];
        float fraction = distances[point] / (distances[point] - distances[point+1]);
        for (int j = 0; j < 3; j++) {
            if (plane->normal[j] == 1) mid[j] = plane->distance;
            else if (plane->normal[j] == -1) mid[j] = -plane->distance;
            else mid[j] = a[j] + fraction * (b[j] - a[j]);
        }
        AppendVisPoint(out, mid);
    }
    if (useStack) FreeStackWinding(w, frame);
    return out;
}

VisWinding* ClipPortalWinding(VisWinding* w, VisFlowFrame* frame, VisPlane* plane) {
    return ClipVisPoints(1, w, frame, 0, plane);
}

#ifdef SHINEMAP_V51
VisWinding* ClipVisWindingInPlace(VisWinding*, VisWinding*, VisPlane*);
#endif

static inline int CountFlowBits(const unsigned char* data, int bitCount) {
    int count = 0;
    for (int i = 0; i < bitCount; i++)
        if (data[i >> 3] & (1 << (i & 7))) count++;
    return count;
}

static inline void InitPortalFlow(VisFlowState& state, VisPortal* p) {
    memset(&state, 0, sizeof(state));
    state.base = p;
    state.head.portal = p;
    state.head.source = p->winding;
    state.head.plane = p->plane;
#ifdef SHINEMAP_V51
    state.head.depth = 0;
#endif
    for (int i = 0; i < g_nPortalRowWords; i++)
        state.head.mightSee[i] = ((int*)p->reachable)[i];
}

void ComputePortalFlow(int sortedIndex) {
    VisPortal* p = g_sortedPortals[sortedIndex];
#ifdef SHINEMAP_V51
    if (p->removed) {
        p->status = 2;
        return;
    }
#endif
    p->status = 1;
    int mightSee = CountFlowBits(p->reachable, g_nPortalCount * 2);
    VisFlowState state;
    InitPortalFlow(state, p);
    RecursePortalFlow(p->destination, &state, &state.head);
    p->status = 2;
    int canSee = CountFlowBits(p->visible, g_nPortalCount * 2);
    PrintVerboseMessage("portal:%4i  mightsee:%4i  cansee:%4i (%i chains)\n",
                        p - g_pDirectedPortals, mightSee, canSee, state.chains);
}

#ifdef SHINEMAP_V51
extern void RecursiveLeafFlow(VisPortal*, VisFlowState*, VisFlowFrame*);

void PassagePortalFlow(int sortedIndex) {
    VisPortal* p = g_sortedPortals[sortedIndex];
    VisFlowState state;
    if (!p->removed) {
        p->status = 1;
        InitPortalFlow(state, p);
        RecursiveLeafFlow(p, &state, &state.head);
    }
    p->status = 2;
}

void ReportPassageMemory() {
    int count = 0, bytes = 0;
    for (int i = 0; i < g_nPortalCount; i++) {
        VisPortal* p = g_sortedPortals[i];
        if (p->removed) continue;
        VisCluster* cluster = &g_pVisibilityClusters[p->destination];
        for (int j = 0; j < cluster->count; j++) {
            if (cluster->portals[j]->removed) continue;
            count++;
            bytes += g_nPortalRowBytes + (int)sizeof(VisPassage);
        }
    }
    PrintCompilerMessage("%7i Average number of passages per leaf\n", count / g_nPortalCount);
    PrintCompilerMessage("%7i KBytes required passage memory\n", bytes / 1024);
}
#endif

__forceinline void FloodPortalCandidates(VisPortal* source, int clusterIndex) {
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

extern void* AllocateCompilerMemory(int);
extern int g_nTotalMightSee;

#ifdef SHINEMAP_V51
extern int FindPortalSeparators(VisWinding*, VisWinding*, int, VisPlane*, int);

// The original calls the passage clipper out of line at 0x0043afbb.
#pragma inline_depth(0)
void CreatePassages(int sortedIndex) {
    VisPlane planes[256];
    VisWinding winding, clipped;
    VisPortal* source = g_sortedPortals[sortedIndex];
    if (source->removed) {
        source->status = 2;
        return;
    }
    VisCluster* cluster = &g_pVisibilityClusters[source->destination];
    VisPassage* last = 0;
    for (int i = 0; i < cluster->count; i++) {
        VisPortal* exitPortal = cluster->portals[i];
        if (exitPortal->removed) continue;
        VisPassage* passage = (VisPassage*)AllocateCompilerMemory(sizeof(VisPassage) + g_nPortalRowBytes);
        int count = FindPortalSeparators(source->winding, exitPortal->winding, 0, planes, 256);
        count += FindPortalSeparators(exitPortal->winding, source->winding, 1, planes + count, 256 - count);
        passage->next = 0;
        if (last) last->next = passage;
        else source->passages = passage;
        last = passage;
        for (int j = 0; j < g_nPortalCount * 2; j++) {
            if (g_pDirectedPortals[j].removed) continue;
            if (!(exitPortal->reachable[j >> 3] & (1 << (j & 7)))) continue;
            if (!(source->reachable[j >> 3] & (1 << (j & 7)))) continue;
            for (int k = 0; k < count; k++) {
                VisPlane* plane = &planes[k];
                float* c = g_pDirectedPortals[j].center;
                float d = (c[2]*plane->normal[2]) + c[0]*plane->normal[0] + c[1]*plane->normal[1];
                d -= plane->distance;
                if (d < 0.1 - g_pDirectedPortals[j].radius) break;
                for (int n = 0; n < g_pDirectedPortals[j].winding->count; n++) {
                    float* p = g_pDirectedPortals[j].winding->points[n];
                    d = (p[2]*plane->normal[2]) + p[0]*plane->normal[0] + p[1]*plane->normal[1] - plane->distance;
                    if (d > 0.1) break;
                }
                if (n >= g_pDirectedPortals[j].winding->count) break;
            }
            if (k < count) continue;
            memcpy(&winding, g_pDirectedPortals[j].winding, 4 + g_pDirectedPortals[j].winding->count * 12);
            for (k = 0; k < count; k++) {
                VisWinding* result = ClipVisWindingInPlace(&winding, &clipped, &planes[k]);
                if (result == &clipped) memcpy(&winding, &clipped, 4 + clipped.count * 12);
                if (!result) break;
            }
            if (k < count) continue;
            passage->canSee[j >> 3] |= 1 << (j & 7);
        }
    }
}

#pragma inline_depth()
VisWinding* ClipVisWindingInPlace(VisWinding* w, VisWinding* out, VisPlane* plane) {
    return ClipVisPoints(0, w, 0, out, plane);
}
#endif

// v50 0x004362d0, v51 0x0043a030 (BasePortalVis job in CompileVisibility).
void ComputeBasePortalVisibility(int index) {
    VisPortal* source = &g_pDirectedPortals[index];
#ifdef SHINEMAP_V51
    if (source->removed) return;
#endif
    source->facing = (unsigned char*)AllocateCompilerMemory(g_nPortalRowBytes);
#ifndef SHINEMAP_V51
    memset(source->facing, 0, g_nPortalRowBytes);
#endif
    source->reachable = (unsigned char*)AllocateCompilerMemory(g_nPortalRowBytes);
#ifndef SHINEMAP_V51
    memset(source->reachable, 0, g_nPortalRowBytes);
#endif
    source->visible = (unsigned char*)AllocateCompilerMemory(g_nPortalRowBytes);
#ifndef SHINEMAP_V51
    memset(source->visible, 0, g_nPortalRowBytes);
#endif
    VisPortal* other = g_pDirectedPortals;
    for (int i = 0; i < g_nPortalCount * 2; i++, other++) {
        if (i == index) continue;
#ifdef SHINEMAP_V51
        if (other->removed) continue;
#endif
        for (int j = 0; j < other->winding->count; j++) {
            float d = (other->winding->points[j][0]*source->plane.normal[0]
                    + other->winding->points[j][1]*source->plane.normal[1]
                    + other->winding->points[j][2]*source->plane.normal[2] - source->plane.distance);
            if (d > 0.1) break;
        }
        if (j == other->winding->count) continue;
        for (j = 0; j < source->winding->count; j++) {
            float d = (source->winding->points[j][0]*other->plane.normal[0]
                    + source->winding->points[j][1]*other->plane.normal[1]
                    + source->winding->points[j][2]*other->plane.normal[2] - other->plane.distance);
            if (d < -0.1) break;
        }
        if (j == source->winding->count) continue;
        source->facing[i >> 3] |= 1 << (i & 7);
    }
    FloodPortalCandidates(source, source->destination);
    int count = 0;
    for (i = 0; i < g_nPortalCount * 2; i++)
        if (source->reachable[i >> 3] & (1 << (i & 7))) count++;
    source->candidateCount = count;
    PrintVerboseMessage("portal %i: %i mightsee\n", index, count);
    g_nTotalMightSee += source->candidateCount;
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
// The caller also pushes both distances separately; this build reads the copies in the planes.
int CanMergeVisLeaves(VisWinding* a, VisWinding* b, VisPlane* planeA, VisPlane* planeB,
                      float distanceA, float distanceB) {
    if (!a || !b) return 0;
    for (int i = 0; i < a->count; i++) {
        float* p = a->points[i];
        if (p[0]*planeB->normal[0] + p[1]*planeB->normal[1] + p[2]*planeB->normal[2] - planeB->distance > 0.2) return 1;
    }
    for (int j = 0; j < b->count; j++) {
        float* p = b->points[j];
        if (p[0]*planeA->normal[0] + p[1]*planeA->normal[1] + p[2]*planeA->normal[2] - planeA->distance > 0.2) return 1;
    }
    return 0;
}
#endif

int ComparePortalCandidateCounts(VisPortal** left, VisPortal** right) {
    if ((*left)->candidateCount == (*right)->candidateCount) return 0;
    return (*left)->candidateCount < (*right)->candidateCount ? -1 : 1;
}

void BuildClusterVisibility(int index) {
    unsigned char portalBits[4096], row[32000], compressed[32000];
    int root = index;
#ifdef SHINEMAP_V51
    VisCluster* parent = &g_pVisibilityClusters[root];
    while (parent->mergedParent >= 0) {
        root = parent->mergedParent;
        parent = &g_pVisibilityClusters[root];
    }
#endif
    memset(portalBits, 0, g_nPortalRowBytes);
    VisCluster* cluster = &g_pVisibilityClusters[root];
    for (int i = 0; i < cluster->count; i++) {
        VisPortal* p = cluster->portals[i];
#ifdef SHINEMAP_V51
        if (p->removed) continue;
#endif
        if (p->status != 2) AbortCompiler("portal not done");
        for (int j = 0; j < g_nPortalRowWords; j++)
            ((unsigned*)portalBits)[j] |= ((unsigned*)p->visible)[j];
        int bit = p - g_pDirectedPortals;
        portalBits[bit >> 3] |= 1 << (bit & 7);
    }
    memset(row, 0, g_nClusterRowBytes);
#ifdef SHINEMAP_V51
    row[root >> 3] |= 1 << (root & 7);
    int count = CountClusterVisibilityBits(portalBits, row);
    g_nTotalVisible += count;
    PrintVerboseMessage("cluster: %4i : %4i visible\n", index, count);
#else
    for (i = 0; i < g_nPortalCount * 2; i++) {
        if (portalBits[i >> 3] & (1 << (i & 7))) {
            int dest = g_pDirectedPortals[i].destination;
            row[dest >> 3] |= 1 << (dest & 7);
        }
    }
    int count = CountSetBits(row, g_nVisibilityClusters);
    if (row[index >> 3] & (1 << (index & 7)))
        PrintCompilerMessage("WARNING: Leaf portals saw into leaf\n");
    row[index >> 3] |= 1 << (index & 7);
#endif
    memcpy(g_pUncompressedPvs + index * g_nClusterRowBytes, row, g_nClusterRowBytes);
#ifndef SHINEMAP_V51
    g_nTotalVisible += count + 1;
#endif
    int size = CompressVisibilityRow(row, compressed);
    unsigned char* dst = g_pVisibilityCursor;
    g_pVisibilityCursor += size;
    if (g_pVisibilityCursor > g_pVisibilityEnd) AbortCompiler("Vismap expansion overflow");
    g_pVisibilityHeader->offsets[index][0] = dst - g_pVisibilityStart;
    memcpy(dst, compressed, size);
}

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

#ifdef SHINEMAP_V51
extern VisCluster* g_pVisibilityFaces;

int TryMergeVisLeaves(int from, int to) {
    VisCluster* src;
    int a, i, b, j;
    VisPortal* combined[256];
    for (a = 0; a < 2; a++) {
        src = a ? &g_pVisibilityClusters[from] : &g_pVisibilityFaces[from];
        for (i = 0; i < src->count; i++) {
            VisPortal* p = src->portals[i];
            if (p->destination == to) continue;
            for (b = 0; b < 2; b++) {
                VisCluster* dst = b ? &g_pVisibilityClusters[to] : &g_pVisibilityFaces[to];
                for (j = 0; j < dst->count; j++) {
                    VisPortal* q = dst->portals[j];
                    if (q->destination == from) continue;
                    VisPlane first, second;
                    first = p->plane;
                    second = q->plane;
                    if (CanMergeVisLeaves(p->winding, q->winding, &first, &second,
                                          p->plane.distance, q->plane.distance)) return 0;
                }
            }
        }
    }
    for (a = 0; a < 2; a++) {
        VisCluster* dst;
        if (a) {
            src = &g_pVisibilityClusters[from];
            dst = &g_pVisibilityClusters[to];
        } else {
            src = &g_pVisibilityFaces[from];
            dst = &g_pVisibilityFaces[to];
        }
        int count = 0;
        for (i = 0; i < src->count; i++) {
            VisPortal* p = src->portals[i];
            if (p->destination == to) p->removed = 1;
            else combined[count++] = p;
        }
        for (j = 0; j < dst->count; j++) {
            VisPortal* q = dst->portals[j];
            if (q->destination == from) q->removed = 1;
            else combined[count++] = q;
        }
        memcpy(dst->portals, combined, count * sizeof(VisPortal*));
        dst->count = count;
        src->mergedParent = to;
    }
    return 1;
}

void MergeVisLeaves() {
    int total = 0, merged;
    do {
        merged = 0;
        for (int i = 0; i < g_nVisibilityClusters; i++) {
            VisCluster* cluster = &g_pVisibilityClusters[i];
            if (cluster->mergedParent >= 0) continue;
            for (int j = 0; j < cluster->count; j++) {
                VisPortal* p = cluster->portals[j];
                if (p->removed || p->hint) continue;
                if (!TryMergeVisLeaves(i, p->destination)) continue;
                for (int k = 0; k < g_nPortalCount * 2; k++) {
                    VisPortal* q = &g_pDirectedPortals[k];
                    if (q->removed) continue;
                    while (g_pVisibilityClusters[q->destination].mergedParent >= 0)
                        q->destination = g_pVisibilityClusters[q->destination].mergedParent;
                }
                merged++;
                break;
            }
        }
        total += merged;
    } while (merged);
    PrintCompilerMessage("%5d Leaves merged\n", total);
}

extern VisWinding* TryMergeVisPortals(VisWinding*, VisWinding*, float*);
extern int g_nWorkerThreads, g_nActiveVisWindings;
extern void FreeCompilerMemory(void*);

static inline void FreePortalWinding(VisWinding* w) {
    if (w->count == (int)0xdeaddead) AbortCompiler("FreeWinding: freed a freed winding");
    w->count = 0xdeaddead;
    if (g_nWorkerThreads == 1) g_nActiveVisWindings--;
    FreeCompilerMemory(w);
}

extern VisPortal* g_pVisibilityFacePortals;

// 0x0043b680: the inventory name covers the entire VIS cleanup pass.
void FreeVisWinding() {
    VisPassage* passages[256];
    for (int i = 0; i < g_nPortalCount * 2; i++) {
        VisPortal* p = &g_pDirectedPortals[i];
        if (p->facing) FreeCompilerMemory(p->facing);
        // Fast VIS can share the reachable and visible bitsets.
        if (p->reachable && p->reachable == p->visible) {
            FreeCompilerMemory(p->reachable);
        } else {
            if (p->reachable) FreeCompilerMemory(p->reachable);
            if (p->visible) FreeCompilerMemory(p->visible);
        }
        int count = 0;
        for (VisPassage* pass = p->passages; pass; pass = pass->next)
            passages[count++] = pass;
        for (int j = 0; j < count; j++) FreeCompilerMemory(passages[j]);
        if (p->winding) FreePortalWinding(p->winding);
    }
    FreeCompilerMemory(g_pDirectedPortals);
    FreeCompilerMemory(g_pVisibilityClusters);
    FreeCompilerMemory(g_pUncompressedPvs);
    FreeCompilerMemory(g_pVisibilityFaces);
    FreeCompilerMemory(g_pVisibilityFacePortals);
}

void MergeVisPortals() {
    int total, hints;
    total = hints = 0;
    for (int i = 0; i < g_nVisibilityClusters; i++) {
        VisCluster* cluster = &g_pVisibilityClusters[i];
        if (cluster->mergedParent >= 0) continue;
        for (int j = 0; j < cluster->count; j++) {
            VisPortal* p = cluster->portals[j];
            if (p->removed) continue;
            for (int k = j + 1; k < cluster->count; k++) {
                VisPortal* q = cluster->portals[k];
                if (q->removed || p->destination != q->destination) continue;
                VisWinding* merged = TryMergeVisPortals(p->winding, q->winding, p->plane.normal);
                if (!merged) continue;
                FreePortalWinding(p->winding);
                p->winding = merged;
                if (p->hint && q->hint) hints++;
                p->hint |= q->hint;
                ComputePortalBoundingSphere(p);
                q->removed = 1;
                total++;
                i--;
                break;
            }
            if (k < cluster->count) break;
        }
    }
    PrintCompilerMessage("%5d Portals merged\n", total);
    PrintCompilerMessage("%5d Hint portals merged\n", hints);
}
#endif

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
