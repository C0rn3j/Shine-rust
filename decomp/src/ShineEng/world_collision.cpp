#include "world_collision.h"
#include "entity_client.h"
#include "guard.h"

extern "C" {
extern char*** g_modelTable;
extern int (__cdecl* g_pfnModel_load_callback)(char*);
extern ShineConsoleVariable g_cvar_map_noareas;
extern int g_nTraceCheckCount;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
void* __cdecl memset(void*, int, unsigned);
}

struct BspMaterial {
    int fields00[2];
    unsigned flags;
};

struct BspFace {
    int field00, type;
    int fields08[4];
    ShineCollisionPlane plane;
};

struct BspSurfaceRef {
    int checkCount, field04;
    BspMaterial* material;
    BspFace* face;
};

static inline void ClearConnections(EngineSlvBspCollisionFields::Connections& connections) {
    memset(connections.data, 0, connections.count * sizeof(int));
}

static inline int ClusterInMask(int cluster, const unsigned char* mask) {
    if (cluster == -1)
        return 0;
    return (mask[cluster >> 3] & (1 << (cluster & 7))) != 0;
}

int CWorldCollision::WorldBspSubtreeIntersectsLeafMask(int node, const unsigned char* mask) {
    if (node >= 0) {
        if (WorldBspSubtreeIntersectsLeafMask(bsp->nodes[node].childIndices[0], mask))
            return 1;
        return WorldBspSubtreeIntersectsLeafMask(bsp->nodes[node].childIndices[1], mask);
    }
    return ClusterInMask(bsp->leaves[-1 - node].cluster, mask);
}

// Both entry points recurse into their own copy of this traversal.
int CWorldCollision::WorldBspSubtreeIntersectsLeafMaskDuplicate(int node, const unsigned char* mask) {
    if (node >= 0) {
        if (WorldBspSubtreeIntersectsLeafMaskDuplicate(bsp->nodes[node].childIndices[0], mask))
            return 1;
        return WorldBspSubtreeIntersectsLeafMaskDuplicate(bsp->nodes[node].childIndices[1], mask);
    }
    return ClusterInMask(bsp->leaves[-1 - node].cluster, mask);
}

void CWorldCollision::WorldInitializeInlineModels(int keepAreaConnections) {
    SHINE_GUARD("CWorld::mfSetWorld") {
        WorldInitializeBoxHull(bsp);
        if (!keepAreaConnections)
            WorldResetAreaConnections(bsp);
        for (int i = 0; i < bsp->submodelLength; ++i) {
            EngineInlineSubmodel* src = &bsp->submodels[i];
            char name[12];
            sprintf(name, "*%i", i);
            int index = g_pfnModel_load_callback(name);
            EngineInlineModel* model = (EngineInlineModel*)(*g_modelTable)[index];
            model->firstFace = src->firstFace;
            model->faceCount = src->faceCount;
            model->firstNode = src->firstNode;
            int nodes = bsp->nodeLength;
            if (model->firstNode >= nodes)
                g_pEngineHost->ErrorFormatted("Inline model %i has bad firstnode", i);
            model->maxs[0] = src->maxs[0];
            model->maxs[1] = src->maxs[1];
            model->maxs[2] = src->maxs[2];
            model->mins[0] = src->mins[0];
            model->mins[1] = src->mins[1];
            model->mins[2] = src->mins[2];
            if (!i) {
                bsp->maxs[0] = src->maxs[0];
                bsp->maxs[1] = src->maxs[1];
                bsp->maxs[2] = src->maxs[2];
                bsp->mins[0] = src->mins[0];
                bsp->mins[1] = src->mins[1];
                bsp->mins[2] = src->mins[2];
            }
            model->radius = src->radius;
        }
    } SHINE_UNGUARD
}

static inline float MapNoAreas() {
    return g_cvar_map_noareas.numericValue;
}

int CWorldCollision::WorldBuildAreaConnectivityMask(unsigned char* mask, int area) {
    int bytes = (bsp->areaCount + 7) >> 3;
    // VC6 schedules the floating-point comparison differently without the parentheses.
    if (!(MapNoAreas()) && area != -1) {
        memset(mask, 0, bytes);
        int flood = bsp->areas[area].floodNum;
        for (int i = 0; i < bsp->areaCount; ++i)
            if (flood == bsp->areas[i].floodNum)
                mask[i >> 3] |= 1 << (i & 7);
        return bytes;
    }
    memset(mask, 255, bytes);
    return bytes;
}

void CWorldCollision::WorldFloodConnectedArea(int area, int flood) {
    ShineBspArea* a = &bsp->areas[area];
    if (a->floodValid == floodValid) {
        if (a->floodNum != flood)
            g_pEngineHost->ErrorFormatted("CWorld::mfFloodArea_r: reflooded");
        return;
    }
    a->floodNum = flood;
    a->floodValid = floodValid;
    int* row = &bsp->connections.data[area * bsp->areaCount];
    for (int i = 0; i < bsp->areaCount; ++i)
        if (row[i] > 0)
            WorldFloodConnectedArea(i, flood);
}

int CWorldCollision::WorldChangeAreaConnectionState(int area1, int area2, int open) {
    int count = bsp->areaCount;
    if (area1 < 0 || area2 < 0)
        return 0;
    if (area1 >= count || area2 >= count)
        g_pEngineHost->ErrorFormatted("CWorld::mfChangeAreaState: bad area number");
    // Multiple portals can connect the same pair of areas.
    if (open) {
        ++bsp->connections.data[area1 * count + area2];
        ++bsp->connections.data[area2 * count + area1];
    } else {
        --bsp->connections.data[area1 * count + area2];
        int& reverse = bsp->connections.data[area2 * count + area1];
        if (--reverse < 0) {
            g_pEngineHost->PrintFormatted(13, "ChangeAreaState: negative reference count");
            return 0;
        }
    }
    ++floodValid;
    int flood = 0;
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
    return 0;
}

int CWorldCollision::WorldResetAreaConnections(EngineSlvBspCollisionFields* world) {
    ++floodValid;
    ClearConnections(bsp->connections);
    int flood = 0;
    for (int i = 0; i < world->areaCount; ++i) {
        ShineBspArea* a = &world->areas[i];
        if (a->floodValid == floodValid)
            continue;
        a->floodNum = ++flood;
        a->floodValid = floodValid;
        int* row = &world->connections.data[i * world->areaCount];
        for (int j = 0; j < world->areaCount; ++j)
            if (row[j] > 0)
                WorldFloodConnectedArea(j, flood);
    }
    return 0;
}

int CWorldCollision::WorldAreAreasConnected(int area1, int area2) {
    if (MapNoAreas())
        return 1;
    if (area1 < 0 || area2 < 0)
        return 0;
    // This query uses a strict greater-than test, unlike the state change above.
    if (area1 > bsp->areaCount || area2 > bsp->areaCount)
        g_pEngineHost->ErrorFormatted("CWorld::mfCheckAreasConnect: area > mcpModel->mNumAreas");
    return bsp->areas[area1].floodNum == bsp->areas[area2].floodNum;
}

int CWorldCollision::WorldGetLeafCluster(int leaf) {
    if (leaf >= bsp->leafLength)
        g_pEngineHost->ErrorFormatted("CWorld::mfLeafCluster: bad number - %i", leaf);
    return bsp->leaves[leaf].cluster;
}

int CWorldCollision::WorldGetLeafArea(int leaf) {
    if (leaf >= bsp->leafLength)
        g_pEngineHost->ErrorFormatted("CWorld::mfLeafArea: bad number - %i", leaf);
    return bsp->leaves[leaf].area;
}

void CWorldCollision::WorldInitializeBoxHull(EngineSlvBspCollisionFields* world) {
    const int CONTENTS_BODY = 0x02000000;
    // The map arrays reserve space after their regular entries for this hull.
    boxHeadnode = world->nodeCount;
    boxPlanes = &world->planes[world->planeCount];
    boxBrush = &world->brushes[world->brushCount];
    boxBrush->sideCount = 6;
    boxBrush->firstSide = world->brushSideCount;
    boxBrush->contents = CONTENTS_BODY;
    boxLeaf = &world->leaves[world->leafCount];
    boxLeaf->contents = CONTENTS_BODY;
    boxLeaf->firstLeafBrush = world->leafBrushCount;
    boxLeaf->leafBrushCount = 1;
    world->leafBrushes[boxLeaf->firstLeafBrush] = world->brushCount;
    for (int i = 0; i < 6; ++i) {
        int side = i & 1;
        ShineBspBrushSide* brushSide = &world->brushSides[world->brushSideCount + i];
        brushSide->surface = &boxSurface;
        brushSide->plane = &world->planes[world->planeCount + i * 2 + side];
        ShineBspNode* node = &world->nodes[boxHeadnode + i];
        node->plane = &world->planes[world->planeCount + i * 2];
        node->childIndices[side] = -2 - world->leafCount;
        node->childIndices[side ^ 1] = i != 5 ? boxHeadnode + i + 1 : -1 - world->leafCount;
        ShineCollisionPlane* plane = &boxPlanes[i * 2];
        plane->axisType = i >> 1;
        plane->signBits = 0;
        plane->normal[0] = plane->normal[1] = plane->normal[2] = 0;
        plane->normal[i >> 1] = 1;
        PlaneComputeNormalSignBits(plane);
        ++plane;
        plane->axisType = 3 + (i >> 1);
        plane->signBits = 0;
        plane->normal[0] = plane->normal[1] = plane->normal[2] = 0;
        plane->normal[i >> 1] = -1;
        PlaneComputeNormalSignBits(plane);
    }
}

int CWorldCollision::WorldSetBoxHullBounds(const float* low, const float* high) {
    boxPlanes[0].distance = high[0];
    boxPlanes[1].distance = -high[0];
    boxPlanes[2].distance = low[0];
    boxPlanes[3].distance = -low[0];
    boxPlanes[4].distance = high[1];
    boxPlanes[5].distance = -high[1];
    boxPlanes[6].distance = low[1];
    boxPlanes[7].distance = -low[1];
    boxPlanes[8].distance = high[2];
    boxPlanes[9].distance = -high[2];
    boxPlanes[10].distance = low[2];
    boxPlanes[11].distance = -low[2];
    return boxHeadnode;
}

int CWorldCollision::WorldFindPointLeafFromNode(const float* point, int node) {
    while (node >= 0) {
        ShineBspNode* current = &bsp->nodes[node];
        ShineCollisionPlane* plane = current->plane;
        float distance;
        if (plane->axisType < 3)
            distance = point[plane->axisType];
        else
            distance = plane->normal[0] * point[0] + plane->normal[1] * point[1] +
                       plane->normal[2] * point[2];
        distance -= plane->distance;
        if (distance < 0)
            node = current->childIndices[1];
        else
            node = current->childIndices[0];
    }
    ++pointLeafQueries;
    return -1 - node;
}

int CWorldCollision::WorldFindPointLeaf(const float* point) {
    if (!bsp->planeCount)
        return 0;
    return WorldFindPointLeafFromNode(point, 0);
}

void CWorldCollision::WorldCollectBoxLeavesRecursive(int node) {
    while (node >= 0) {
        int side = ClassifyBoxAgainstPlane(boxMins, boxMaxs, bsp->nodes[node].plane);
        if (side == 1) {
            node = bsp->nodes[node].childIndices[0];
        } else if (side == 2) {
            node = bsp->nodes[node].childIndices[1];
        } else {
            if (topNode == -1)
                topNode = node;
            WorldCollectBoxLeavesRecursive(bsp->nodes[node].childIndices[0]);
            node = bsp->nodes[node].childIndices[1];
        }
    }
    if (leafCount < leafLimit) {
        leafList[leafCount] = -1 - node;
        ++leafCount;
    }
}

int CWorldCollision::WorldCollectBoxLeavesFromNode(const float* low, const float* high,
                                                  int* list, int limit, int node, int* top) {
    leafLimit = limit;
    leafList = list;
    leafCount = 0;
    boxMins = low;
    boxMaxs = high;
    topNode = -1;
    WorldCollectBoxLeavesRecursive(node);
    if (top)
        *top = topNode;
    return leafCount;
}

int CWorldCollision::WorldCollectBoxLeaves(const float* low, const float* high,
                                          int* list, int limit, int* top) {
    return WorldCollectBoxLeavesFromNode(low, high, list, limit, headnode, top);
}

void CWorldCollision::CollectBspNodesInBoxRecursive(ShineBspNode* node,
        const float* low, const float* high, BspFace** faces, int limit, int* count,
        const float* direction, BspMaterial** materials) {
    while (node->kind == -1) {
        int side = ClassifyBoxAgainstPlane(low, high, node->plane);
        if (side == 1) {
            node = node->children[0];
            continue;
        }
        if (side != 2)
            CollectBspNodesInBoxRecursive(node->children[0], low, high, faces, limit,
                                         count, direction, materials);
        node = node->children[1];
    }
    // A surface may be referenced by several leaves. The same stamp excludes
    // rejected faces and prevents appending an accepted face twice.
    EngineCollisionLeafKeyFields* leaf = (EngineCollisionLeafKeyFields*)node;
    BspSurfaceRef** refs = leaf->surfaces;
    for (int i = 0; i < leaf->surfaceCount; ++i) {
        BspSurfaceRef* ref = refs[i];
        if (!ref->material)
            continue;
        if (*count >= limit)
            return;
        if (ref->material->flags & 0x80200000)
            continue;
        BspFace* face = ref->face;
        if (!face)
            continue;
        if (face->type == 1) {
            int side = ClassifyBoxAgainstPlane(low, high, &face->plane);
            if (side != 1 && side != 2) {
                if (direction[0] * face->plane.normal[0] + direction[1] * face->plane.normal[1] +
                    direction[2] * face->plane.normal[2] > -0.5)
                    ref->checkCount = g_nTraceCheckCount;
            } else {
                ref->checkCount = g_nTraceCheckCount;
            }
        } else if (ref->face->type != 2) {
            ref->checkCount = g_nTraceCheckCount;
        }
        if (ref->checkCount == g_nTraceCheckCount)
            continue;
        ref->checkCount = g_nTraceCheckCount;
        int index = *count;
        faces[index] = face;
        materials[index] = ref->material;
        *count = index + 1;
    }
}
