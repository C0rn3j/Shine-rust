#include "server_trace.h"
#include "factories/entity.h"
#include "guard.h"

extern "C" {
extern CEntity** g_ppServer_entities;
extern char*** g_modelTable;
extern int g_nTotalTraceCount;
void* __cdecl memset(void*, int, unsigned);
}
extern Vector3 g_vectorOrigin;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

struct IdealRuleSettings {
    char field00[0x50];
    int tactical;
};
struct IdealServerRules {
    char field00[0x48];
    IdealRuleSettings* settings;
};
extern IdealServerRules* g_pServer_game_rules;

struct ServerTraceModel {
    typedef void (ServerTraceModel::*Link)(CEntity*);
    typedef int (ServerTraceModel::*Trace)(char**, ServerTraceResult*, ServerMoveClipWorkspace*, CEntity*);
    struct Methods {
        void (*slots00[3])();
        Link link;
        void (*slots10[9])();
        Trace trace;
    }* methods;
    char name[256];
    int index, needsLoad, loaded, type, firstNode;
};

static inline ServerTraceModel* Model(CEntity* obj) {
    return (ServerTraceModel*)(*g_modelTable)[obj->modelIndex];
}

static inline void InsertBefore(ShineIntrusiveLink* link, ShineIntrusiveLink* head) {
    link->next = head;
    link->prev = head->prev;
    link->prev->next = link;
    link->next->prev = link;
}

static inline void Copy(const float* a, float* out) {
    out[0] = a[0];
    out[1] = a[1];
    out[2] = a[2];
}

static inline void Interpolate(const float* a, const float* b, float t, float* out) {
    out[0] = a[0] + t * (b[0] - a[0]);
    out[1] = a[1] + t * (b[1] - a[1]);
    out[2] = a[2] + t * (b[2] - a[2]);
}

ServerAreaNode* CWorld::ServerWorldBuildAreaTreeNode(int depth, const float* low, const float* high) {
    // Only X and Y split the tree. Four splits give 31 nodes including leaves.
    ServerAreaNode* node = &nodes[nodeCount++];
    node->triggers.Reset();
    node->solids.Reset();
    if (depth == 4) {
        node->axis = -1;
        node->children[0] = node->children[1] = 0;
        return node;
    }
    Vector3 size;
    size[0] = high[0] - low[0];
    size[1] = high[1] - low[1];
    size[2] = high[2] - low[2];
    if (size[0] > size[1])
        node->axis = 0;
    else
        node->axis = 1;
    node->distance = 0.5 * (low[node->axis] + high[node->axis]);
    Vector3 mins1, maxs1, mins2, maxs2;
    Copy(low, mins1);
    Copy(low, mins2);
    Copy(high, maxs1);
    Copy(high, maxs2);
    mins2[node->axis] = node->distance;
    maxs1[node->axis] = mins2[node->axis];
    node->children[0] = ServerWorldBuildAreaTreeNode(depth + 1, mins2, maxs2);
    node->children[1] = ServerWorldBuildAreaTreeNode(depth + 1, mins1, maxs1);
    return node;
}

void CWorld::ServerWorldInitializeAreaTree() {
    memset(nodes, 0, sizeof(nodes));
    nodeCount = 0;
    ServerWorldBuildAreaTreeNode(0, g_worldCollision.bsp->mins, g_worldCollision.bsp->maxs);
}

CEntity* CWorld::CheckEntityStuckInWorld(CEntity* obj) {
    ServerTraceResult result;
    result = ServerTraceBoxWorldAndObjects(obj->origin, obj->mins, obj->maxs, obj->origin, obj, 0x103, 0);
    if (result.startSolid)
        return g_ppServer_entities[0];
    return 0;
}

void CWorld::ServerWorldCollectAreaObjectsRecursive(ServerAreaNode* node) {
    ShineIntrusiveLink* head;
    if (queryType == 1)
        head = &node->solids;
    else
        head = &node->triggers;
    ShineIntrusiveLink* p = head->next;
    while (p != head) {
        CEntity* obj = (CEntity*)((char*)p - (unsigned)&((CEntity*)0)->area);
        if (!obj->solidType) {
            p = p->next;
            continue;
        }
        if (obj->absMin[0] > queryMaxs[0] || obj->absMax[0] < queryMins[0] || obj->absMin[1] > queryMaxs[1]
            || obj->absMax[1] < queryMins[1] || obj->absMin[2] > queryMaxs[2]
            || obj->absMax[2] < queryMins[2])
            goto skip;
        if (queryCount == queryLimit)
            g_pEngineHost->ErrorFormatted("CServerWorld::mfAreaObjects: MAXCOUNT");
        queryList[queryCount] = obj;
        ++queryCount;
    skip:
        p = p->next;
    }
    if (node->axis == -1)
        return;
    if (queryMaxs[node->axis] > node->distance)
        ServerWorldCollectAreaObjectsRecursive(node->children[0]);
    if (queryMins[node->axis] < node->distance)
        ServerWorldCollectAreaObjectsRecursive(node->children[1]);
}

int CWorld::ServerWorldQueryAreaObjects(const float* low, const float* high, CEntity** list, int limit,
                                        int type) {
    queryMins = low;
    queryMaxs = high;
    queryList = list;
    queryCount = 0;
    queryLimit = limit;
    queryType = type;
    ServerWorldCollectAreaObjectsRecursive(nodes);
    return queryCount;
}

int CWorld::SetEntityAreaPortalState(CEntity* obj, int open) {
    if (obj->areaNumber2 != -1)
        g_worldCollision.WorldChangeAreaConnectionState(obj->areaNumber, obj->areaNumber2, open);
    return 0;
}

unsigned CWorld::ServerWorldPointContents(float* point) {
    SHINE_GUARD("CServerWorld::mfPointContents") {
        CEntity* list[1024];
        unsigned contents =
            g_worldCollision.GetWorldPointContents(point, g_worldCollision.bsp->submodels[0].firstNode);
        int count = ServerWorldQueryAreaObjects(point, point, list, 1024, 1);
        for (int i = 0; i < count; ++i) {
            int node = ServerObjectGetCollisionModel(list[i]);
            contents |= g_worldCollision.TransformPointToEntityLocalSpace(point, node, list[i]->origin,
                                                                          list[i]->angles);
        }
        return contents;
    }
    SHINE_UNGUARD
}

int CWorld::ServerObjectGetCollisionModel(CEntity* obj) {
    if (obj->solidType == 4 && obj->modelIndex) {
        ServerTraceModel* model = Model(obj);
        if (!model)
            g_pEngineHost->ErrorFormatted("Solid BSP without model");
        return model->firstNode;
    }
    return g_worldCollision.WorldSetBoxHullBounds(obj->mins, obj->maxs);
}

ServerTraceResult CWorld::ServerTraceBoxAgainstTransformedObject(const float* from, const float* to,
                                                                 const float* low, const float* high,
                                                                 int node, unsigned mask, const float* origin,
                                                                 const float* angles, CEntity* obj) {
    Vector3 localStart, localEnd, forward, right, up;
    localStart[0] = from[0] - origin[0];
    localStart[1] = from[1] - origin[1];
    localStart[2] = from[2] - origin[2];
    localEnd[0] = to[0] - origin[0];
    localEnd[1] = to[1] - origin[1];
    localEnd[2] = to[2] - origin[2];
    int rotated;
    Vector3 temp;
    if ((node != g_worldCollision.boxHeadnode || obj->solidType == 5)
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

// Only a tactical, non-player sweep asks the model to refine a box hit.
static __forceinline int CheckModelHit(ServerTraceModel* model, CEntity* obj, ServerMoveClipWorkspace* clip,
                                       ServerTraceResult& result) {
    if (model->type == 4) {
        if (g_pServer_game_rules->settings->tactical == 1 && !g_worldCollision.moveClip.isPlayerMove) {
            return (model->*model->methods->trace)(&obj->model, &result, clip, obj);
        } else {
            result.collisionPart = -2;
        }
    } else {
        result.collisionPart = -1;
    }
    return 1;
}

void CWorld::ServerClipBoxTraceToAreaObjects(ServerMoveClipWorkspace* clip) {
    CEntity* list[1024];
    int count = ServerWorldQueryAreaObjects(clip->boxMins, clip->boxMaxs, list, 1024, 1);
    for (int i = 0; i < count; ++i) {
        CEntity* obj = list[i];
        if (obj->removedOrInvalid)
            continue;
        if (!obj->solidType || obj == clip->passEntity)
            continue;
        if (clip->trace.allSolid)
            return;
        if (clip->passEntity && (obj->owner == clip->passEntity || clip->passEntity->owner == obj))
            continue;
        if (!(clip->contentsMask & 0x4000000) && (obj->serverFlags & 2))
            continue;
        int node = ServerObjectGetCollisionModel(obj);
        float* angles = obj->angles;
        if (obj->solidType != 4 && obj->solidType != 5)
            angles = g_vectorOrigin;
        ServerTraceResult result;
        if (obj->serverFlags & 4)
            result =
                ServerTraceBoxAgainstTransformedObject(clip->start, clip->end, clip->mins2, clip->maxs2, node,
                                                       clip->contentsMask, obj->origin, angles, obj);
        else
            result =
                ServerTraceBoxAgainstTransformedObject(clip->start, clip->end, clip->mins, clip->maxs, node,
                                                       clip->contentsMask, obj->origin, angles, obj);
        if (result.allSolid || result.startSolid || result.fraction < clip->trace.fraction) {
            ServerTraceModel* model = Model(obj);
            if (!CheckModelHit(model, obj, clip, result))
                continue;
            result.hitObject = obj;
            if (clip->trace.startSolid) {
                clip->trace = result;
                clip->trace.startSolid = 1;
            } else
                clip->trace = result;
        }
    }
}

ServerTraceResult CWorld::ServerTraceBoxWorldAndObjects(float* from, float* low, float* high, float* to,
                                                        CEntity* pass, unsigned mask, int node) {
    static const char functionName[] = "CServerWorld::mfTrace";
    try {
        if (!low)
            low = g_vectorOrigin;
        if (!high)
            high = g_vectorOrigin;
        ServerMoveClipWorkspace& clip = g_worldCollision.moveClip;
        memset(&clip, 0, sizeof(clip));
        g_worldCollision.moveClip.isPlayerMove = mask == 0x2010103;
        ++g_nTotalTraceCount;
        clip.trace = g_worldCollision.TraceWorldAndObjectSweep(from, to, low, high, node, mask);
        clip.trace.hitObject = g_ppServer_entities[0];
        if (!clip.trace.fraction)
            return clip.trace;
        clip.passEntity = pass;
        clip.contentsMask = mask;
        Copy(low, clip.mins2);
        Copy(high, clip.maxs2);
        g_worldCollision.ComputeSweptBoxBounds(from, clip.mins2, clip.maxs2, to);
        clip.start = from;
        clip.end = to;
        clip.mins = low;
        clip.maxs = high;
        ServerClipBoxTraceToAreaObjects(&clip);
        return clip.trace;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s", functionName);
        // Original CP1251 diagnostic.
        g_pEngineHost->ReportContext("\xc2\xfb \xf3\xe6\xe5 \xe7\xe0\xe5...");
        throw;
    }
}

static inline int ClampExtent(int n) {
    if (n < 1)
        n = 1;
    else if (n > 255)
        n = 255;
    return n;
}

static __forceinline int SplitAxis(ServerAreaNode* node) {
    return node->axis;
}

// Stop at the first split crossed by the object, or at a leaf.
static __forceinline ServerAreaNode* FindAreaNode(CEntity* obj, ServerAreaNode* node) {
    for (;;) {
        int axis = SplitAxis(node);
        if (axis == -1)
            return node;
        if (obj->absMin[axis] > node->distance)
            node = node->children[0];
        else if (obj->absMax[axis] < node->distance)
            node = node->children[1];
        else
            return node;
    }
}
void CWorld::ServerWorldLinkObject(CEntity* obj) {
    if (obj->area.prev)
        ServerWorldUnlinkObject(obj);
    if (obj == g_ppServer_entities[0] || obj->removedOrInvalid)
        return;

    // The packed bounds store horizontal extent, depth, then height biased by 32.
    if (obj->solidType == 2 && !(obj->serverFlags & 2)) {
        int x = ClampExtent((int)obj->maxs[0]);
        int down = ClampExtent((int)-obj->mins[2]);
        int up = ClampExtent((int)(obj->maxs[2] + 32));
        obj->packedBounds = (((up << 8) | down) << 8) | x;
    } else if (obj->solidType == 4)
        obj->packedBounds = 0xffffff;
    else
        obj->packedBounds = 0;

    if ((obj->solidType == 4 || obj->solidType == 5)
        && (obj->angles[0] || obj->angles[1] || obj->angles[2])) {
        for (int i = 0; i < 3; ++i) {
            obj->absMin[i] = obj->origin[i] - obj->radius;
            obj->absMax[i] = obj->origin[i] + obj->radius;
        }
    } else {
        obj->absMin[0] = obj->origin[0] + obj->mins[0];
        obj->absMin[1] = obj->origin[1] + obj->mins[1];
        obj->absMin[2] = obj->origin[2] + obj->mins[2];
        obj->absMax[0] = obj->origin[0] + obj->maxs[0];
        obj->absMax[1] = obj->origin[1] + obj->maxs[1];
        obj->absMax[2] = obj->origin[2] + obj->maxs[2];
    }
    obj->absMin[0] -= 1;
    obj->absMin[1] -= 1;
    obj->absMin[2] -= 1;
    obj->absMax[0] += 1;
    obj->absMax[1] += 1;
    obj->absMax[2] += 1;
    obj->clusterCount = 0;
    obj->areaNumber = obj->areaNumber2 = -1;
    int leaves[128], clusters[128], topNode;
    int count = g_worldCollision.WorldCollectBoxLeaves(obj->absMin, obj->absMax, leaves, 128, &topNode);
    int i;
    for (i = 0; i < count; ++i) {
        clusters[i] = g_worldCollision.WorldGetLeafCluster(leaves[i]);
        int area = g_worldCollision.WorldGetLeafArea(leaves[i]);
        if (area != -1) {
            if (obj->areaNumber != -1 && obj->areaNumber != area) {
                if (obj->areaNumber2 != -1 && obj->areaNumber2 != area && state == 1)
                    g_pEngineHost->ErrorFormatted("Object touching 3 areas at %f %f %f\n", obj->absMin[0],
                                                  obj->absMin[1], obj->absMin[2]);
                obj->areaNumber2 = area;
            } else
                obj->areaNumber = area;
        }
    }
    // A full leaf buffer or too many unique clusters requires a subtree test.
    if (count >= 128) {
        obj->clusterCount = -1;
        obj->headNode = topNode;
    } else {
        obj->clusterCount = 0;
        for (i = 0; i < count; ++i) {
            int cluster = clusters[i];
            if (cluster == -1)
                continue;
            int j;
            for (j = 0; j < i; ++j)
                if (cluster == clusters[j])
                    break;
            if (i == j) {
                if (obj->clusterCount == 16) {
                    obj->clusterCount = -1;
                    obj->headNode = topNode;
                    break;
                }
                obj->clusters[obj->clusterCount] = cluster;
                ++obj->clusterCount;
            }
        }
    }
    ++obj->linkCount;
    if (!obj->solidType)
        return;
    ServerAreaNode* node = FindAreaNode(obj, nodes);
    if (obj->solidType == 1)
        InsertBefore(&obj->area, &node->triggers);
    else
        InsertBefore(&obj->area, &node->solids);
    ServerTraceModel* model = Model(obj);
    if (model->type == 4)
        (model->*model->methods->link)(obj);
}

void CWorld::ServerWorldUnlinkObject(CEntity* obj) {
    if (!obj->area.prev)
        return;
    obj->area.Unlink();
    obj->area.prev = obj->area.next = 0;
}

void CWorld::InitializeSevenListSentinels() {
    lists[0].Reset();
    lists[1].Reset();
    lists[2].Reset();
    lists[3].Reset();
    lists[4].Reset();
    lists[5].Reset();
    lists[6].Reset();
}

ServerTraceResult CWorld::ServerTraceSphereWorldAndObjects(float* from, float radius, float* to,
                                                           CEntity* pass, unsigned mask) {
    ServerMoveClipWorkspace clip;
    memset(&clip, 0, sizeof(clip));
    clip.trace = g_worldCollision.TraceSphereAgainstWorld(from, to, radius, 0, mask);
    clip.trace.hitObject = g_ppServer_entities[0];
    if (!clip.trace.fraction)
        return clip.trace;
    clip.passEntity = pass;
    clip.contentsMask = mask;
    clip.sphereRadius = radius;
    clip.start = from;
    clip.end = to;
    g_worldCollision.ExpandTraceBoundsByExtents(from, radius, to, clip.boxMins, clip.boxMaxs);
    ServerClipSphereTraceToAreaObjects(&clip);
    return clip.trace;
}

void CWorld::ServerClipSphereTraceToAreaObjects(ServerMoveClipWorkspace* clip) {
    CEntity* list[1024];
    int count = ServerWorldQueryAreaObjects(clip->boxMins, clip->boxMaxs, list, 1024, 1);
    for (int i = 0; i < count; ++i) {
        CEntity* obj = list[i];
        if (!obj->solidType || obj == clip->passEntity)
            continue;
        if (clip->trace.allSolid)
            return;
        if (clip->passEntity && (obj->owner == clip->passEntity || clip->passEntity->owner == obj))
            continue;
        if (!(clip->contentsMask & 0x4000000) && (obj->serverFlags & 2))
            continue;
        int node = ServerObjectGetCollisionModel(obj);
        float* angles = obj->angles;
        if (obj->solidType != 4 && obj->solidType != 5)
            angles = g_vectorOrigin;
        ServerTraceResult result;
        // The original keeps both flag paths even though they pass the same radius.
        if (obj->serverFlags & 4)
            result =
                ServerTraceSphereAgainstTransformedObject(clip->start, clip->end, clip->sphereRadius, node,
                                                          clip->contentsMask, obj->origin, angles, obj);
        else
            result =
                ServerTraceSphereAgainstTransformedObject(clip->start, clip->end, clip->sphereRadius, node,
                                                          clip->contentsMask, obj->origin, angles, obj);
        if (result.allSolid || result.startSolid || result.fraction < clip->trace.fraction) {
            result.hitObject = obj;
            if (clip->trace.startSolid) {
                clip->trace = result;
                clip->trace.startSolid = 1;
            } else
                clip->trace = result;
        }
    }
}

ServerTraceResult CWorld::ServerTraceSphereAgainstTransformedObject(const float* from, const float* to,
                                                                    float radius, int node, unsigned mask,
                                                                    const float* origin, const float* angles,
                                                                    CEntity* obj) {
    Vector3 localStart, localEnd, forward, right, up;
    localStart[0] = from[0] - origin[0];
    localStart[1] = from[1] - origin[1];
    localStart[2] = from[2] - origin[2];
    localEnd[0] = to[0] - origin[0];
    localEnd[1] = to[1] - origin[1];
    localEnd[2] = to[2] - origin[2];
    int rotated;
    Vector3 temp;
    if ((node != g_worldCollision.boxHeadnode || obj->solidType == 5)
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
    result = g_worldCollision.TraceSphereAgainstWorld(localStart, localEnd, radius, node, mask);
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

CEntity* CWorld::ServerTraceSphereStartSolidWorldObject(CEntity* pass, float* point, float radius) {
    ServerTraceResult result;
    result = ServerTraceSphereWorldAndObjects(point, radius, point, pass, 0x103);
    if (result.startSolid)
        return g_ppServer_entities[0];
    return 0;
}

// The point query returns the contents word at +0x30.
unsigned CWorld::ServerTracePointObjectsReturnHit(float* point) {
    ServerTraceResult result = ServerTraceBoxAgainstObjectsOnly(point, 0, 0, point, 0, ~0u, 0);
    return result.contents;
}

ServerTraceResult CWorld::ServerTraceBoxAgainstObjectsOnly(float* from, float* low, float* high, float* to,
                                                           CEntity* pass, unsigned mask, int node) {
    if (!low)
        low = g_vectorOrigin;
    if (!high)
        high = g_vectorOrigin;
    ServerMoveClipWorkspace& clip = g_worldCollision.moveClip;
    memset(&clip, 0, sizeof(clip));
    g_worldCollision.moveClip.isPlayerMove = mask == 0x2010103;
    g_worldCollision.PrepareSweptBoxTraceBounds(from, low, high, to);
    memset(&clip.trace, 0, sizeof(clip.trace));
    clip.trace.fraction = 1;
    clip.trace.hitObject = g_ppServer_entities[0];
    clip.passEntity = pass;
    clip.contentsMask = mask;
    Copy(low, clip.mins2);
    Copy(high, clip.maxs2);
    g_worldCollision.ComputeSweptBoxBounds(from, clip.mins2, clip.maxs2, to);
    clip.start = from;
    clip.end = to;
    clip.mins = low;
    clip.maxs = high;
    ServerClipBoxTraceToAreaObjects(&clip);
    if (clip.trace.fraction == 1)
        Copy(to, clip.trace.endPosition);
    return clip.trace;
}
