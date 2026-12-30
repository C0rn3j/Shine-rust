#include "world_collision.h"
#include "guard.h"

extern "C" {
extern char*** g_modelTable;
extern int g_nTraceCheckCount;
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
double __cdecl fabs(double);

extern ShineCollisionPlane* g_pSelectedBrushClipPlane;
extern int g_nPointTestCollisionObjectCount, g_nPointTestBrushCount, g_nPointTraceCount;
extern int g_nTraceCollisionObjectTests, g_nTraceBrushTests;
extern float g_flTestBrushBestDepth;
extern ShineCollisionPlane* g_pTestBrushBestPlane;
}

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
int CheckBspPlaneSphereHalfspace(const float*, float, const ShineCollisionPlane*);

struct CCObject {
    unsigned char fields00[0x94];
    unsigned char modelIndex;
};

struct LeafCollisionObject {
    typedef void (LeafCollisionObject::*Sweep)(ServerMoveClipWorkspace*, const float*, const float*,
                                               ServerTraceResult*, int);
    typedef int (LeafCollisionObject::*Overlap)(ServerMoveClipWorkspace*, const float*, ShineCollisionPlane**,
                                                float*);
    struct Methods {
        void (*otherMethods[16])();
        Sweep sweep;
        Overlap overlap;
    }* methods;
    int fields04[5];
    int checkCount;
    unsigned contents;
};

static __forceinline float Dot(const float* a, const float* b) {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

static inline void Copy(const float* a, float* out) {
    out[0] = a[0];
    out[1] = a[1];
    out[2] = a[2];
}

static inline int SamePoint(const float* a, const float* b) {
    return a[0] == b[0] && a[1] == b[1] && a[2] == b[2];
}

static inline void Interpolate(const float* a, const float* b, float t, float* out) {
    out[0] = a[0] + t * (b[0] - a[0]);
    out[1] = a[1] + t * (b[1] - a[1]);
    out[2] = a[2] + t * (b[2] - a[2]);
}

#define DIST_EPSILON 0.0125

unsigned CWorldCollision::GetWorldSoundEnvironmentAtPosition(const float* pos, int node) {
    if (!bsp->nodeLength)
        return 0;
    int index = WorldFindPointLeafFromNode(pos, node);
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    if (leaf->cluster == -1)
        return 0;
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
        for (int j = 0; j < brush->sideCount; ++j, ++side)
            if (Dot(pos, side->plane->normal) > side->plane->distance)
                break;
        if (j == brush->sideCount && brush->soundEnvironment)
            return brush->soundEnvironment;
    }
    return 0;
}

unsigned CWorldCollision::GetWorldLeafSoundEnvironment(const float* pos, int index) {
    if (index < 0 || index >= bsp->leafLength)
        return 0;
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    if (leaf->cluster == -1)
        return 0;
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
        for (int j = 0; j < brush->sideCount; ++j, ++side)
            if (Dot(pos, side->plane->normal) > side->plane->distance)
                break;
        if (j == brush->sideCount && brush->soundEnvironment)
            return brush->soundEnvironment;
    }
    return 0;
}

// The linker folded this stub with IdealObjectCacheBase::Find.
int CWorldCollision::GetObjectSoundEnvironmentStub(const float*, int, const float*, const float*) {
    return 0;
}

unsigned CWorldCollision::WorldLeafBrushPointContents(const float* pos, int index) {
    if (index < 0 || index >= bsp->leafLength)
        return 1;
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    if (leaf->cluster == -1)
        return leaf->contents;
    unsigned contents = 0;
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
        for (int j = 0; j < brush->sideCount; ++j, ++side)
            if (Dot(side->plane->normal, pos) > side->plane->distance)
                break;
        if (j == brush->sideCount)
            contents |= brush->contents;
    }
    return contents;
}

unsigned CWorldCollision::GetWorldPointContents(const float* pos, int node) {
    if (!bsp->nodeLength)
        return 1;
    int index = WorldFindPointLeafFromNode(pos, node);
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    if (leaf->cluster == -1)
        return leaf->contents;
    unsigned contents = 0;
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
        for (int j = 0; j < brush->sideCount; ++j, ++side)
            if (Dot(side->plane->normal, pos) > side->plane->distance)
                break;
        if (j == brush->sideCount)
            contents |= brush->contents;
    }
    return contents;
}

int CWorldCollision::TransformPointToEntityLocalSpace(const float* pos, int node, const float* origin,
                                                      const float* angles) {
    Vector3 local;
    local[0] = pos[0] - origin[0];
    local[1] = pos[1] - origin[1];
    local[2] = pos[2] - origin[2];
    Vector3 temp;
    if (node != boxHeadnode && (angles[0] || angles[1] || angles[2])) {
        Vector3 forward, right, up;
        AnglesToForwardRightUpVectors(angles, forward, right, up);
        Copy(local, temp);
        local[0] = (temp[0] * forward[0] + temp[1] * forward[1] + temp[2] * forward[2]);
        local[1] = -(temp[0] * right[0] + temp[1] * right[1] + temp[2] * right[2]);
        local[2] = (temp[0] * up[0] + temp[1] * up[1] + temp[2] * up[2]);
    }
    int leaf = WorldFindPointLeafFromNode(local, node);
    return bsp->leaves[leaf].contents;
}

// Keep the Y term in double precision for the two stationary box passes.
static __forceinline double BrushDist(ShineCollisionPlane* plane, Vector3* offsets) {
    double yTerm = offsets[plane->signBits][1] * plane->normal[1];
    return (double)plane->distance
           - (offsets[plane->signBits][0] * plane->normal[0] + yTerm
              + offsets[plane->signBits][2] * plane->normal[2]);
}

void CWorldCollision::TestBoxAgainstBspBrush(const float*, const float*, const float* pos,
                                             ServerTraceResult* result, ShineBspBrush* brush) {
    ShineCollisionPlane* plane;
    if (!brush->sideCount)
        return;
    ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
    for (int i = 0; i < brush->sideCount; ++i, ++side) {
        plane = side->plane;
        double distance = BrushDist(side->plane, moveClip.offsets);
        if (Dot(pos, plane->normal) - distance > 0.0)
            return;
    }
    result->allSolid = 1;
    result->startSolid = 1;
    result->fraction = 0;
    result->contents = brush->contents;
    float best = -1000000;
    int bestSide = 0;
    side = &bsp->brushSides[brush->firstSide];
    for (i = 0; i < brush->sideCount; ++i, ++side) {
        plane = side->plane;
        double distance = BrushDist(side->plane, moveClip.offsets);
        double depth = Dot(pos, plane->normal) - distance;
        if (depth <= 0.0 && depth > best) {
            best = depth;
            bestSide = i;
        }
    }
    if (best > -15 && (!g_pTestBrushBestPlane || best > g_flTestBrushBestDepth)) {
        g_pTestBrushBestPlane = bsp->brushSides[brush->firstSide + bestSide].plane;
        g_flTestBrushBestDepth = best;
    }
}

// Brush stamps are bytes, but the original comparisons use the full visit count.
void CWorldCollision::WorldTraceLeafBrushesAndCollisionObjects(int index) {
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        if (brush->checkCount == g_nTraceCheckCount)
            continue;
        brush->checkCount = g_nTraceCheckCount;
        if (!(brush->contents & contentsMask))
            continue;
        ++g_nTraceBrushTests;
        WorldClipBoxTraceToBrush(start, end, &trace, brush);
        if (!trace.fraction)
            return;
    }
    for (i = 0; i < leaf->auxiliaryCount; ++i) {
        LeafCollisionObject** objects = leaf->auxiliaryElements;
        LeafCollisionObject* obj = objects[i];
        if (obj->checkCount == g_nTraceCheckCount)
            continue;
        obj->checkCount = g_nTraceCheckCount;
        if (contentsMask & obj->contents) {
            ++g_nTraceCollisionObjectTests;
            (obj->*obj->methods->sweep)(&moveClip, start, end, &trace, isPointTrace);
        }
        if (!trace.fraction)
            return;
    }
}

void CWorldCollision::WorldTestLeafBrushesAndCollisionObjects(int index) {
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        if (brush->checkCount == g_nTraceCheckCount)
            continue;
        brush->checkCount = g_nTraceCheckCount;
        if (!(brush->contents & contentsMask))
            continue;
        ++g_nPointTestBrushCount;
        TestBoxAgainstBspBrush(mins, maxs, start, &trace, brush);
        if (!trace.fraction && !moveClip.isPlayerMove)
            return;
    }
    for (i = 0; i < leaf->auxiliaryCount; ++i) {
        LeafCollisionObject** objects = leaf->auxiliaryElements;
        LeafCollisionObject* obj = objects[i];
        if (obj->checkCount == g_nTraceCheckCount)
            continue;
        obj->checkCount = g_nTraceCheckCount;
        if (!(contentsMask & obj->contents))
            continue;
        ++g_nPointTestCollisionObjectCount;
        if ((obj->*obj->methods->overlap)(&moveClip, start, &g_pTestBrushBestPlane,
                                          &g_flTestBrushBestDepth)) {
            trace.allSolid = 1;
            trace.startSolid = 1;
            trace.fraction = 0;
            trace.contents = 1;
            return;
        }
    }
}

void CWorldCollision::TraceBspNodeRecursive(int node, float f1, float f2, const float* p1, const float* p2) {
    ShineBspNode* n;
    float d1, d2, offset;
    // Descend one-sided nodes iteratively. Negative child indices encode leaves.
    for (;;) {
        if (trace.fraction <= f1)
            return;
        if (node < 0) {
            WorldTraceLeafBrushesAndCollisionObjects(-1 - node);
            return;
        }
        n = &bsp->nodes[node];
        ShineCollisionPlane* plane = n->plane;
        int axis = plane->axisType;
        if (axis < 3) {
            offset = extents[axis];
            d1 = p1[axis] - plane->distance;
            d2 = p2[axis] - plane->distance;
        } else {
            d1 = Dot(p1, plane->normal) - plane->distance;
            d2 = Dot(p2, plane->normal) - plane->distance;
            if (isPointTrace)
                offset = 0;
            else
                offset = fabs(extents[0] * plane->normal[0]) + fabs(extents[1] * plane->normal[1])
                         + fabs(extents[2] * plane->normal[2]);
        }
        if (d1 >= offset && d2 >= offset) {
            if (trace.fraction <= f1)
                return;
            if (n->childIndices[0] < 0) {
                WorldTraceLeafBrushesAndCollisionObjects(-1 - n->childIndices[0]);
                return;
            }
            node = n->childIndices[0];
            continue;
        }
        if (d1 < -offset && d2 < -offset) {
            if (trace.fraction <= f1)
                return;
            if (n->childIndices[1] < 0) {
                WorldTraceLeafBrushesAndCollisionObjects(-1 - n->childIndices[1]);
                return;
            }
            node = n->childIndices[1];
            continue;
        }
        break;
    }
    int side;
    float nearFrac, farFrac;
    if (d1 < d2) {
        float inv = 1.0 / ((double)d1 - d2);
        side = 1;
        farFrac = (d1 + offset + DIST_EPSILON) * inv;
        nearFrac = (d1 - offset + DIST_EPSILON) * inv;
    } else if (d1 > d2) {
        float inv = 1.0 / ((double)d1 - d2);
        side = 0;
        farFrac = (d1 - offset - DIST_EPSILON) * inv;
        nearFrac = (d1 + offset + DIST_EPSILON) * inv;
    } else {
        side = 0;
        farFrac = 0;
        nearFrac = 1;
    }
    Vector3 mid;
    if (nearFrac < 0)
        nearFrac = 0;
    else if (nearFrac > 1)
        nearFrac = 1;
    if (trace.fraction > f1) {
        int first = n->childIndices[side];
        if (first < 0) {
            WorldTraceLeafBrushesAndCollisionObjects(-1 - first);
        } else {
            Interpolate(p1, p2, nearFrac, mid);
            float split = f1 + (f2 - f1) * nearFrac;
            TraceBspNodeRecursive(first, f1, split, p1, mid);
        }
    }
    if (farFrac < 0)
        farFrac = 0;
    else if (farFrac > 1)
        farFrac = 1;
    float split = f1 + (f2 - f1) * farFrac;
    if (trace.fraction <= split)
        return;
    int last = n->childIndices[side ^ 1];
    if (last < 0) {
        WorldTraceLeafBrushesAndCollisionObjects(-1 - last);
        return;
    }
    Interpolate(p1, p2, farFrac, mid);
    TraceBspNodeRecursive(last, split, f2, mid, p2);
}

ServerTraceResult CWorldCollision::TraceWorldAndObjectSweep(const float* from, const float* to,
                                                            const float* low, const float* high, int node,
                                                            unsigned mask) {
    ++g_nTraceCheckCount;
    PrepareSweptBoxTraceBounds(from, low, high, to);
    memset(&trace, 0, sizeof(trace));
    trace.fraction = 1;
    trace.surface = &boxSurface;
    if (!bsp->nodeCount)
        goto done;
    contentsMask = mask;
    if (SamePoint(to, from)) {
        ++g_nPointTraceCount;
        Vector3 lo, hi;
        int top, leaves[1024];
        lo[0] = start[0] + mins[0];
        lo[1] = start[1] + mins[1];
        lo[2] = start[2] + mins[2];
        hi[0] = start[0] + maxs[0];
        hi[1] = start[1] + maxs[1];
        hi[2] = start[2] + maxs[2];
        for (int i = 0; i < 3; ++i) {
            lo[i] -= 0.31;
            hi[i] += 0.31;
        }
        int count = WorldCollectBoxLeavesFromNode(lo, hi, leaves, 1024, node, &top);
        for (i = 0; i < count; ++i) {
            WorldTestLeafBrushesAndCollisionObjects(leaves[i]);
            if (trace.allSolid)
                break;
        }
        Copy(from, trace.endPosition);
        goto done;
    }
    TraceBspNodeRecursive(node, 0, 1, start, end);
    if (trace.fraction == 1)
        Copy(to, trace.endPosition);
    else
        for (int j = 0; j < 3; ++j)
            trace.endPosition[j] = from[j] + trace.fraction * (to[j] - from[j]);
done:
    return trace;
}

ServerTraceResult CWorldCollision::TraceTransformedBoxAgainstWorld(const float* from, const float* to,
                                                                   const float* low, const float* high,
                                                                   int node, unsigned mask,
                                                                   const float* origin, const float* angles,
                                                                   CCObject* obj) {
    Vector3 localStart, localEnd, forward, right, up;
    localStart[0] = from[0] - origin[0];
    localStart[1] = from[1] - origin[1];
    localStart[2] = from[2] - origin[2];
    localEnd[0] = to[0] - origin[0];
    localEnd[1] = to[1] - origin[1];
    localEnd[2] = to[2] - origin[2];
    int rotated;
    Vector3 temp;
    if ((node != g_worldCollision.boxHeadnode
         || (obj->modelIndex && ((EngineInlineModel*)(*g_modelTable)[obj->modelIndex])->type == 4))
        && (angles[0] || angles[1] || angles[2])) {
        rotated = 1;
        AnglesToForwardRightUpVectors(angles, forward, right, up);
        Copy(localStart, temp);
        localStart[0] = (temp[0] * forward[0] + temp[1] * forward[1] + temp[2] * forward[2]);
        localStart[1] = -(temp[0] * right[0] + temp[1] * right[1] + temp[2] * right[2]);
        localStart[2] = (temp[0] * up[0] + temp[1] * up[1] + temp[2] * up[2]);
        Copy(localEnd, temp);
        localEnd[0] = (temp[0] * forward[0] + temp[1] * forward[1] + temp[2] * forward[2]);
        localEnd[1] = -(temp[0] * right[0] + temp[1] * right[1] + temp[2] * right[2]);
        localEnd[2] = (temp[0] * up[0] + temp[1] * up[1] + temp[2] * up[2]);
    } else {
        rotated = 0;
    }
    ServerTraceResult result;
    result = g_worldCollision.TraceWorldAndObjectSweep(localStart, localEnd, low, high, node, mask);
    if (rotated && result.fraction != 1) {
        Vector3 inverse;
        inverse[0] = -angles[0];
        inverse[1] = -angles[1];
        inverse[2] = -angles[2];
        AnglesToForwardRightUpVectors(inverse, forward, right, up);
        Copy(result.plane.normal, temp);
        result.plane.normal[0] = (temp[0] * forward[0] + temp[1] * forward[1] + temp[2] * forward[2]);
        result.plane.normal[1] = -(temp[0] * right[0] + temp[1] * right[1] + temp[2] * right[2]);
        result.plane.normal[2] = (temp[0] * up[0] + temp[1] * up[1] + temp[2] * up[2]);
    }
    Interpolate(from, to, result.fraction, result.endPosition);
    return result;
}

void CWorldCollision::PrepareSweptBoxTraceBounds(const float* from, const float* low, const float* high,
                                                 const float* to) {
    for (int i = 0; i < 3; ++i) {
        float offset = (high[i] + low[i]) * 0.5f;
        mins[i] = low[i] - offset;
        maxs[i] = high[i] - offset;
        start[i] = from[i] + offset;
        end[i] = to[i] + offset;
    }
    // Only the input minima participate in the point-trace test.
    if (!low[0] && !low[1] && !low[2]) {
        isPointTrace = 1;
        extents[0] = extents[1] = extents[2] = 0;
    } else {
        extents[0] = maxs[0];
        extents[1] = maxs[1];
        isPointTrace = 0;
        extents[2] = maxs[2];
    }
    // Each sign bit selects the maximum on its axis.
    moveClip.offsets[0][0] = mins[0];
    moveClip.offsets[0][1] = mins[1];
    moveClip.offsets[0][2] = mins[2];
    moveClip.offsets[1][0] = maxs[0];
    moveClip.offsets[1][1] = mins[1];
    moveClip.offsets[1][2] = mins[2];
    moveClip.offsets[2][0] = mins[0];
    moveClip.offsets[2][1] = maxs[1];
    moveClip.offsets[2][2] = mins[2];
    moveClip.offsets[3][0] = maxs[0];
    moveClip.offsets[3][1] = maxs[1];
    moveClip.offsets[3][2] = mins[2];
    moveClip.offsets[4][0] = mins[0];
    moveClip.offsets[4][1] = mins[1];
    moveClip.offsets[4][2] = maxs[2];
    moveClip.offsets[5][0] = maxs[0];
    moveClip.offsets[5][1] = mins[1];
    moveClip.offsets[5][2] = maxs[2];
    moveClip.offsets[6][0] = mins[0];
    moveClip.offsets[6][1] = maxs[1];
    moveClip.offsets[6][2] = maxs[2];
    moveClip.offsets[7][0] = maxs[0];
    moveClip.offsets[7][1] = maxs[1];
    moveClip.offsets[7][2] = maxs[2];
    ComputeSweptBoxBounds(start, mins, maxs, end);
}

void CWorldCollision::ComputeSweptBoxBounds(const float* from, const float* low, const float* high,
                                            const float* to) {
    for (int i = 0; i < 3; ++i) {
        if (to[i] > from[i]) {
            moveClip.boxMins[i] = from[i] + low[i] - 1;
            moveClip.boxMaxs[i] = to[i] + high[i] + 1;
        } else {
            moveClip.boxMins[i] = to[i] + low[i] - 1;
            moveClip.boxMaxs[i] = from[i] + high[i] + 1;
        }
    }
}

void CWorldCollision::WorldCollectViewLeafClusters(const float* pos) {
    int leaves[64];
    Vector3 low, high;
    for (int i = 0; i < 3; ++i) {
        low[i] = pos[i] - 8;
        high[i] = pos[i] + 8;
    }
    int count = WorldCollectBoxLeaves(low, high, leaves, 64, 0);
    if (count < 1)
        g_pEngineHost->ErrorFormatted("CWorld::mfFatPVS: count < 1");
    // Start with the first cluster and merge each remaining cluster once.
    int words = (bsp->clusterCount + 31) >> 5;
    for (i = 0; i < count; ++i)
        leaves[i] = WorldGetLeafCluster(leaves[i]);
    unsigned* first = (bsp->*bsp->vtable->clusterPvs)(leaves[0]);
    memcpy(fatPvs, first, words * 4);
    for (i = 1; i < count; ++i) {
        int cluster = leaves[i];
        for (int j = 0; j < i; ++j)
            if (leaves[j] == cluster)
                break;
        if (j != i)
            continue;
        unsigned* visible = (bsp->*bsp->vtable->clusterPvs)(cluster);
        unsigned* dest = (unsigned*)fatPvs;
        for (j = 0; j < words; ++j)
            dest[j] |= visible[j];
    }
}

void CWorldCollision::ClipSphereTraceToBrush(float radius, const float* from, const float* to,
                                             ServerTraceResult* result, ShineBspBrush* brush) {
    if (!brush->sideCount)
        return;
    float enter = -1, leave = 1;
    g_pSelectedBrushClipPlane = 0;
    ShineBspBrushSide* lead = 0;
    int exits = 0, outside = 0;
    ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
    for (int i = 0; i < brush->sideCount; ++i, ++side) {
        ShineCollisionPlane* plane = side->plane;
        float dist;
        if (!isPointTrace)
            dist = radius + plane->distance;
        else
            dist = plane->distance;
        float d1 =
            (from[0] * plane->normal[0] + from[1] * plane->normal[1] + from[2] * plane->normal[2]) - dist;
        float d2 = Dot(to, plane->normal) - dist;
        if (d2 > 0)
            exits = 1;
        if (d1 > 0) {
            outside = 1;
            if (d2 >= d1)
                return;
        }
        if (d1 <= 0 && d2 <= 0) {
            continue;
        }
        if (d1 > d2) {
            float f = (d1 - DIST_EPSILON) / (d1 - d2);
            if (f > enter) {
                enter = f;
                g_pSelectedBrushClipPlane = plane;
                lead = side;
            }
        } else {
            float f = (d1 + DIST_EPSILON) / (d1 - d2);
            if (f < leave)
                leave = f;
        }
    }
    if (!outside) {
        result->startSolid = 1;
        if (!exits)
            result->allSolid = 1;
        return;
    }
    if (enter < leave && enter > -1 && enter < result->fraction) {
        if (enter < 0)
            enter = 0.001023f;
        result->fraction = enter;
        result->plane = *g_pSelectedBrushClipPlane;
        result->surface = lead->surface;
        result->contents = brush->contents;
    }
}

void CWorldCollision::TraceSphereAgainstLeafBrushes(int index) {
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    if (!(contentsMask & leaf->contents))
        return;
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        if (brush->checkCount == g_nTraceCheckCount)
            continue;
        brush->checkCount = g_nTraceCheckCount;
        if (!(contentsMask & brush->contents))
            continue;
        ++g_nTraceBrushTests;
        ClipSphereTraceToBrush(sphereRadius, start, end, &trace, brush);
        if (!trace.fraction)
            return;
    }
}

void CWorldCollision::TraceSphereBspNodeRecursive(int node, float f1, float f2, const float* p1,
                                                  const float* p2) {
    if (trace.fraction <= f1)
        return;
    if (node < 0) {
        TraceSphereAgainstLeafBrushes(-1 - node);
        return;
    }
    ShineBspNode* n = &bsp->nodes[node];
    ShineCollisionPlane* plane = n->plane;
    float d1, d2, offset;
    int axis = plane->axisType;
    if (axis < 3) {
        offset = sphereRadius;
        d1 = p1[axis] - plane->distance;
        d2 = p2[axis] - plane->distance;
    } else {
        d1 = Dot(p1, plane->normal) - plane->distance;
        d2 = Dot(p2, plane->normal) - plane->distance;
        if (isPointTrace)
            offset = 0;
        else
            offset = sphereRadius;
    }
    if (d1 >= offset && d2 >= offset) {
        TraceSphereBspNodeRecursive(n->childIndices[0], f1, f2, p1, p2);
        return;
    }
    if (d1 < -offset && d2 < -offset) {
        TraceSphereBspNodeRecursive(n->childIndices[1], f1, f2, p1, p2);
        return;
    }
    int side;
    float nearFrac, farFrac;
    if (d1 < d2) {
        float inv = 1.0 / ((double)d1 - d2);
        side = 1;
        farFrac = (d1 + offset + DIST_EPSILON) * inv;
        nearFrac = (d1 - offset + DIST_EPSILON) * inv;
    } else if (d1 > d2) {
        float inv = 1.0 / ((double)d1 - d2);
        side = 0;
        farFrac = (d1 - offset - DIST_EPSILON) * inv;
        nearFrac = (d1 + offset + DIST_EPSILON) * inv;
    } else {
        side = 0;
        farFrac = 0;
        nearFrac = 1;
    }
    Vector3 mid;
    if (nearFrac < 0)
        nearFrac = 0;
    else if (nearFrac > 1)
        nearFrac = 1;
    Interpolate(p1, p2, nearFrac, mid);
    float split = f1 + (f2 - f1) * nearFrac;
    TraceSphereBspNodeRecursive(n->childIndices[side], f1, split, p1, mid);
    if (farFrac < 0)
        farFrac = 0;
    else if (farFrac > 1)
        farFrac = 1;
    Interpolate(p1, p2, farFrac, mid);
    split = f1 + (f2 - f1) * farFrac;
    TraceSphereBspNodeRecursive(n->childIndices[side ^ 1], split, f2, mid, p2);
}

ServerTraceResult CWorldCollision::TraceSphereAgainstWorld(const float* from, const float* to, float radius,
                                                           int node, unsigned mask) {
    ++g_nTraceCheckCount;
    memset(&trace, 0, sizeof(trace));
    trace.fraction = 1;
    trace.surface = &boxSurface;
    if (!bsp->nodeCount)
        goto done;
    contentsMask = mask;
    Copy(from, start);
    end[0] = to[0];
    end[1] = to[1];
    end[2] = to[2];
    sphereRadius = radius;
    if (SamePoint(to, from)) {
        ++g_nPointTraceCount;
        int top, leaves[1024];
        int count = WorldCollectSphereLeavesFromNode(from, radius + 1, leaves, 1024, node, &top);
        for (int i = 0; i < count; ++i) {
            TestSphereAgainstLeafBrushes(leaves[i]);
            if (trace.allSolid)
                break;
        }
        Copy(from, trace.endPosition);
        goto done;
    }
    if (!radius) {
        isPointTrace = 1;
        extents[0] = extents[1] = extents[2] = 0;
    } else {
        isPointTrace = 0;
    }
    TraceSphereBspNodeRecursive(node, 0, 1, from, to);
    if (trace.fraction == 1)
        Copy(to, trace.endPosition);
    else
        for (int j = 0; j < 3; ++j)
            trace.endPosition[j] = from[j] + trace.fraction * (to[j] - from[j]);
done:
    return trace;
}

void CWorldCollision::FindFirstSplitBspNodeForSphere(int node) {
    while (node >= 0) {
        int side = CheckBspPlaneSphereHalfspace(sphereCenter, sphereQueryRadius, bsp->nodes[node].plane);
        if (side == 1) {
            node = bsp->nodes[node].childIndices[0];
        } else if (side == 2) {
            node = bsp->nodes[node].childIndices[1];
        } else {
            if (topNode == -1)
                topNode = node;
            FindFirstSplitBspNodeForSphere(bsp->nodes[node].childIndices[0]);
            node = bsp->nodes[node].childIndices[1];
        }
    }
    if (leafCount < leafLimit) {
        leafList[leafCount] = -1 - node;
        ++leafCount;
    }
}

int CWorldCollision::WorldCollectSphereLeavesFromNode(const float* center, float radius, int* list, int limit,
                                                      int node, int* top) {
    leafLimit = limit;
    leafList = list;
    leafCount = 0;
    sphereCenter = center;
    sphereQueryRadius = radius;
    topNode = -1;
    FindFirstSplitBspNodeForSphere(node);
    if (top)
        *top = topNode;
    return leafCount;
}

void CWorldCollision::TestSphereAgainstBspBrush(float radius, const float* pos, ServerTraceResult* result,
                                                ShineBspBrush* brush) {
    if (!brush->sideCount)
        return;
    ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
    for (int i = 0; i < brush->sideCount; ++i, ++side) {
        ShineCollisionPlane* plane = side->plane;
        if (plane->axisType < 3 && pos[plane->axisType] - plane->distance > radius)
            return;
        if (Dot(pos, plane->normal) - plane->distance > radius)
            return;
    }
    result->allSolid = 1;
    result->startSolid = 1;
    result->fraction = 0;
    result->contents = brush->contents;
}

void CWorldCollision::TestSphereAgainstLeafBrushes(int index) {
    EngineCollisionLeafKeyFields* leaf = &bsp->leaves[index];
    if (!(contentsMask & leaf->contents))
        return;
    for (int i = 0; i < leaf->leafBrushCount; ++i) {
        ShineBspBrush* brush = &bsp->brushes[bsp->leafBrushes[leaf->firstLeafBrush + i]];
        if (brush->checkCount == g_nTraceCheckCount)
            continue;
        brush->checkCount = g_nTraceCheckCount;
        if (!(contentsMask & brush->contents))
            continue;
        ++g_nPointTestBrushCount;
        TestSphereAgainstBspBrush(sphereRadius, start, &trace, brush);
        if (!trace.fraction)
            return;
    }
}

void CWorldCollision::ExpandTraceBoundsByExtents(const float* from, float radius, const float* to, float* low,
                                                 float* high) {
    for (int i = 0; i < 3; ++i) {
        if (to[i] > from[i]) {
            low[i] = from[i] - radius - 1;
            high[i] = to[i] + radius + 1;
        } else {
            low[i] = to[i] - radius - 1;
            high[i] = from[i] + radius + 1;
        }
    }
}

bool CWorldCollision::ExtractBrushSideBoundsForContent(float* low, float* high, ShineBspBrush* brush) {
    if (!low || !high || !brush || brush->sideCount < 6)
        return false;
    ShineBspBrushSide* side = &bsp->brushSides[brush->firstSide];
    int axial = 0;
    bool found[6] = {false, false, false, false, false, false};
    for (int i = 0; i < brush->sideCount; ++i, ++side) {
        ShineCollisionPlane* plane = side->plane;
        if (plane->axisType < 3) {
            ++axial;
            if (plane->normal[plane->axisType] == -1) {
                found[plane->axisType] = true;
                low[plane->axisType] = -plane->distance;
            } else {
                found[3 + plane->axisType] = true;
                high[plane->axisType] = plane->distance;
            }
        }
    }
    if (axial < 6)
        return false;
    for (i = 0; i < 6; ++i)
        if (!found[i])
            return false;
    return true;
}

void CWorldCollision::RebuildWorldAreaPortalConnections() {
    int count = bsp->areaCount;
    int flood = 0;
    ++floodValid;
    for (int i = 0; i < count; ++i) {
        ShineBspArea* a = &bsp->areas[i];
        if (a->floodValid == floodValid)
            continue;
        a->floodNum = ++flood;
        a->floodValid = floodValid;
        int* row = &bsp->connections.data[i * count];
        for (int j = 0; j < count; ++j)
            if (row[j] > 0)
                WorldFloodConnectedArea(j, flood);
    }
}
