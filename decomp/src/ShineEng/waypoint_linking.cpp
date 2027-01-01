#include "server_waypoints.h"
#include "server_trace.h"
#include "factories/server_objects.h"
#include "guard.h"
#include "static_arrays.h"
#include "waypoint_types.h"
#include "waypoint_triggers.h"
extern "C" {
extern int g_nNum_server_entities;
extern CEntity** g_ppServer_entities;
extern ShineIntrusiveLink g_itemList;
void __cdecl EngineFreeIfNonNull(void*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
void* __cdecl memcpy(void*, const void*, unsigned);
}

#define CopyPoint(dest, src) \
    do {                     \
        dest[0] = src[0];    \
        dest[1] = src[1];    \
        dest[2] = src[2];    \
    } while (0)

extern CReferenceMap g_sBotWaypointGraph;
bool TraceNavigationStepBetweenPoints(float*, float*, int, char, char);

// 100fd5a0
static inline bool InWaypointBox(float* delta) {
    for (int j = 0; j < 3; ++j)
        if (fabs(delta[j]) > 288)
            return false;
    return true;
}
static inline bool InWaypointRadius(float* a, float* b, float r) {
    float x = a[0] - b[0];
    if (fabs(x) > r)
        return false;
    float y = a[1] - b[1];
    if (fabs(y) > r)
        return false;
    float z = a[2] - b[2];
    if (fabs(z) > r || x * x + y * y + z * z > r * r)
        return false;
    return true;
}

void CReferenceMap::LinkSingleWaypointToNearbyEntities(int index) {
    if (index >= nodeCount)
        return;
    struct Candidate {
        float distance;
        CWaypointNode* node;
    } closest[60];
    int i, j, count = 0;
    if (!nodes[index])
        return;
    for (i = 0; i < nodes[index]->triggerCount; ++i) {
        if (i >= 4)
            break;
        CEntity* trigger = nodes[index]->triggers[i];
        if (trigger && trigger->className && !_stricmp(trigger->className, "trigger_hurt") &&
            nodes[index]->triggers[i]->touchDebounceTime >= 100)
            return;
    }
    for (i = 0; i < nodeCount; ++i) {
        if (i == index)
            continue;
        CWaypointNode* other = nodes[i];

        if (other->poiType == BotMovement::Ladder && nodes[index]->poiType == BotMovement::Ladder &&
            nodes[index]->ladderDir[0] * other->ladderDir[0] +
                    nodes[index]->ladderDir[1] * other->ladderDir[1] +
                    nodes[index]->ladderDir[2] * other->ladderDir[2] <
                0.75)
            continue;
        if (other->groundObject != nodes[index]->groundObject)
            continue;
        if (!InWaypointRadius(other->origin, nodes[index]->origin, 406.08f))
            continue;
        Vector3 delta;
        delta[0] = other->origin[0] - nodes[index]->origin[0];
        delta[1] = other->origin[1] - nodes[index]->origin[1];
        delta[2] = other->origin[2] - nodes[index]->origin[2];
        if (!InWaypointBox(delta))
            continue;
        float distance = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
        if (distance > 406.08f * 406.08f)
            continue;
        if (count < 60) {
            closest[count].node = other;
            closest[count].distance = distance;
            ++count;
        } else {
            int worst = 0;
            float farthest = closest[0].distance;
            for (j = 1; j < 60; ++j)
                if (farthest < closest[j].distance) {
                    farthest = closest[j].distance;
                    worst = j;
                }
            if (distance < farthest) {
                closest[worst].distance = distance;
                closest[worst].node = other;
            }
        }
    }
    // The array reference preserves VC6 base/index order for the neighbor store.
    CWaypointNode*(&source)[4096] = nodes;
    nodes[index]->maxLinkDistance = -1;
    nodes[index]->neighborCount = 0;
    if (!count)
        return;
    for (i = 0; i < 30; ++i) {
        int best = 0;
        float distance = closest[0].distance;
        for (j = 1; j < count; ++j)
            if (closest[j].distance < distance) {
                distance = closest[j].distance;
                best = j;
            }
        source[index]->neighbors[i] = closest[best].node;
        if (nodes[index]->maxLinkDistance < closest[best].distance)
            nodes[index]->maxLinkDistance = closest[best].distance;
        closest[best].node = closest[count - 1].node;
        closest[best].distance = closest[count - 1].distance;
        --count;
        nodes[index]->neighborCount = i + 1;
        if (count <= 0)
            break;
    }
}

// 100fdd90
void CReferenceMap::BuildWaypointNavigationLinks(int first) {
    int removed = 0;
    g_pEngineHost->PrintFormatted(5, "Ref_Map.mfPoiVisTest... ");
    int progress = 0;
    for (int i = first; i < nodeCount; ++i) {
        if (++progress > 49) {
            progress = 0;
            g_pEngineHost->PrintFormatted(5, "*");
        }
        CWaypointNode* node = nodes[i];
        char fromLadder = 0;
        if (node->poiType == BotMovement::Ladder)
            fromLadder = 1;
        Vector3 start, end;
        CopyPoint(start, node->origin);
        // The original leaves remove[j] uninitialized for preflagged links.
        char remove[30];
        int j, k;
        for (j = 0; j < node->neighborCount; ++j) {
            if (!node->linkFlags[j]) {
                CWaypointNode* other = node->neighbors[j];
                char toLadder = 0;
                if (other->poiType == BotMovement::Ladder)
                    toLadder = 1;
                remove[j] = 0;
                if (TraceNavigationStepBetweenPoints(node->origin, other->origin, 0, fromLadder, toLadder)) {
                    node->linkFlags[j] = 1;
                } else {
                    int m = node->linkData[j][0], n = node->linkData[j][1];
                    if (m || n) {
                        Vector3 a, b;
                        bool valid = false;
                        if (m == 255 && n < other->envPointCount) {
                            CopyPoint(a, start);
                            CopyPoint(b, other->envPoints[n]);
                            valid = true;
                        }
                        if (n == 255 && m < node->envPointCount) {
                            CopyPoint(a, node->envPoints[m]);
                            CopyPoint(b, other->origin);
                            valid = true;
                        }
                        if (valid && TraceNavigationStepBetweenPoints(a, b, 0, fromLadder, toLadder))
                            continue;
                    }
                    CopyPoint(end, other->origin);
                    for (k = 0; k < node->envPointCount; ++k) {
                        if (TraceNavigationStepBetweenPoints(node->envPoints[k], end, 0, fromLadder,
                                                             toLadder)) {
                            node->linkData[j][0] = k;
                            node->linkData[j][1] = 255;
                            goto nextLink;
                        }
                    }
                    for (k = 0; k < other->envPointCount; ++k) {
                        if (TraceNavigationStepBetweenPoints(start, other->envPoints[k], 0, fromLadder,
                                                             toLadder)) {
                            node->linkData[j][0] = 255;
                            node->linkData[j][1] = k;
                            goto nextLink;
                        }
                    }
                    remove[j] = 1;
                }
            }
        nextLink:;
        }
        k = 0;
        for (j = 0; j < node->neighborCount; ++j) {
            if (!remove[j]) {
                node->neighbors[k] = node->neighbors[j];
                node->linkData[k][0] = node->linkData[j][0];
                node->linkData[k][1] = node->linkData[j][1];
                node->reverseData[k][0] = node->reverseData[j][0];
                node->reverseData[k][1] = node->reverseData[j][1];
                node->linkFlags[k] = node->linkFlags[j];
                ++k;
            } else
                ++removed;
        }
        node->neighborCount = k;
    }
    g_pEngineHost->PrintFormatted(5, "\n");
    g_pEngineHost->PrintFormatted(4, "mfPoiVisTest: %i NeiPoi deleted\n", removed);
}

// 100fee20
void CReferenceMap::BuildWaypointClustersAndAdjacency(int first) {
    SHINE_GUARD("CReferenceMap::mfMakeClusters") {
        if (!nodeCount || first >= nodeCount)
            return;
        int i, j, k, m;
        do {
            while (first < nodeCount) {
                if (nodes[first]->cluster)
                    goto advance;
                if (!nodes[first]->neighborCount) {
                    bool skip = false;
                    for (i = 0; i < nodes[first]->triggerCount && i < 4; ++i) {
                        CEntity* trigger = nodes[first]->triggers[i];
                        if (trigger && trigger->className && !_stricmp(trigger->className, "trigger_hurt") &&
                            nodes[first]->triggers[i]->touchDebounceTime >= 100) {
                            skip = true;
                            break;
                        }
                    }
                    if (skip)
                        goto advance;
                }
                break;
            advance:
                ++first;
            }
            if (first < nodeCount) {
                if (clusterCount >= 2048)
                    break;
                CWaypointCluster* cluster = new CWaypointCluster;
                clusters[clusterCount] = cluster;
                cluster->TryAddWaypointClusterMember(nodes[first]);
                nodes[first]->cluster = cluster;
                cluster->ExpandWaypointClusterGreedy();
                ++clusterCount;
            }
            if (clusterCount >= 2048)
                break;
        } while (first < nodeCount);
        for (i = 0; i < clusterCount; ++i) {
            if (clusters[i]->neighborCount > 30)
                break;
            for (j = 0; j < clusters[i]->pointCount; ++j) {
                CWaypointCluster* current = clusters[i];
                CWaypointNode* node = current->points[j];
                if (current->neighborCount > 30)
                    break;
                for (k = 0; k < node->neighborCount; ++k) {
                    CWaypointCluster* other = node->neighbors[k]->cluster;
                    if (other == current)
                        continue;
                    int n = current->neighborCount;
                    for (m = 0; m < n; ++m)
                        if (current->neighbors[m] == other)
                            goto next;

                    // The original checks the limit after inserting the neighbor.
                    current->neighbors[current->neighborCount] = other;
                    ++current->neighborCount;
                    if (current->neighborCount > 30)
                        break;
                next:;
                }
            }
        }
    }
    SHINE_UNGUARD
}

// 101003f0
void CReferenceMap::ClearWaypointNodesClustersAndGrid() {
    SHINE_GUARD("CReferenceMap::mfReset") {
        int i;
        for (i = 0; i < nodeCount; ++i)
            if (nodes[i]) {
                delete nodes[i];
                nodes[i] = 0;
            }
        for (i = 0; i < clusterCount; ++i)
            if (clusters[i]) {
                delete clusters[i];
                clusters[i] = 0;
            }
        nodeCount = 0;
        clusterCount = 0;
        if (gridHeads)
            EngineFreeIfNonNull(gridHeads);
        gridHeads = 0;
        gridWidth = 0;
        gridHeight = 0;
        movingNodes = 0;
        gridMinX = gridMinY = 0;
    }
    SHINE_UNGUARD
}

// 10104740
void CReferenceMap::LinkSpecialEntitiesToWaypoints() {
    for (int i = 0; i < nodeCount; ++i) {
        CWaypointNode* node = nodes[i];
        if (!node || nodes[i]->triggerCount <= 0)
            continue;
        for (int j = 0; j < node->triggerCount; ++j) {
            if (j > 4)
                break;
            if (node->triggers[j]->entityType != ENT_JUMP_PAD)
                continue;
            CSJumpPadTriggerObject* trigger = (CSJumpPadTriggerObject*)node->triggers[j];
            node->neighborCount = 0;
            ScanNearbyNavigationTargets(node->origin, trigger->jumpVelocity, g_ppServer_entities[0]);
            if (sampleCount <= 0) {
                node->PropagateSpecialWaypointFlags();
                break;
            }
            for (int k = 0; k < sampleCount; ++k) {
                if (trajectory[k].candidateCount <= 0)
                    continue;
                for (int m = 0; m < trajectory[k].candidateCount; ++m) {
                    CWaypointNode* other = g_sBotWaypointGraph.trajectory[k].candidates[m];
                    if (other == node)
                        continue;
                    if (!other->triggerCount || other->triggers[0]->entityType != ENT_JUMP_PAD ||
                        trigger == other->triggers[0]) {
                        Vector3 d;
                        d[0] = node->origin[0] - other->origin[0];
                        d[1] = node->origin[1] - other->origin[1];
                        d[2] = node->origin[2] - other->origin[2];
                        d[2] *= 4;
                        if (d[0] <= 256 && d[0] >= -256 && d[1] <= 256 && d[1] >= -256 && d[2] <= 256 &&
                            d[2] >= -256 && d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= 65536)
                            continue;
                        for (int n = 0; n < other->neighborCount; ++n)
                            if (other->neighbors[n] == node)
                                goto nextCandidate;
                    }
                    if (node->neighborCount >= 30)
                        break;
                    if (g_sBotWaypointGraph.CheckWaypointLineOfSightToPoint(other->origin, 0, 0))
                        node->neighbors[node->neighborCount++] = trajectory[k].candidates[m];
                nextCandidate:;
                }
                if (node->neighborCount >= 30)
                    break;
            }
            node->PropagateSpecialWaypointFlags();
            break;
        }
    }
}

// 10104a20
void CReferenceMap::CreateItemPickupWaypoints() {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30};
    int count = 0;
    for (ShineIntrusiveLink* link = g_itemList.next; link != &g_itemList;) {
        CSBaseItemObject* item =
            (CSBaseItemObject*)((char*)link - (unsigned)&((CSBaseItemObject*)0)->itemLink);
        link = link->next;
        if (item->removedOrInvalid || item->entityType != 55)
            continue;
        // Keep the horizontal coordinates as exact copies; lower only Z.
        float x, y, z;
        Vector3 end;
        memcpy(&y, &item->origin[1], sizeof(float));
        memcpy(&x, &item->origin[0], sizeof(float));
        z = item->origin[2];
        memcpy(&end[0], &x, sizeof(float));
        memcpy(&end[1], &y, sizeof(float));
        end[2] = z;
        end[2] -= 80;
        ServerTraceResult result;
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(item->origin, low, high, end, item,
                                                                       0x2010103, 0);
        if (!result.startSolid && result.fraction == 1 &&
            !AddNavigationWaypointNode(item->origin, 0, 0, BotMovement::DefaultWaypoint, 0)) {
            CWaypointNode* node = nodes[nodeCount - 1];
            node->poiType = BotMovement::ItemPickup;
            node->envPointCount = 1;
            CopyPoint(node->envPoints[0], node->origin);
            node->envFlags[0] = 3;
            ++count;
        }
    }
    g_pEngineHost->PrintFormatted(5, "NItemPoints = %i...\n", count);
}

// 10104bb0
// Local equivalent of WaypointArray::Add. VC6 schedules the allocator call
// differently here when the old pointer is saved before computing the size.
template <class T> static inline void AppendWaypointRecord(WaypointArray<T>& array, T item) {
    int index = array.count++;
    if (array.count > array.capacity) {
        array.capacity = array.count + (array.count >> 2) + 32;
        unsigned size = array.capacity * sizeof(T);
        T* old = array.data;
        array.data = (T*)g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
    }
    array.data[index] = item;
}

void CReferenceMap::BuildMoverNavigationLinks(CSMovedGeomModelObject* mover) {
    if (!mover || mover->children.next == &mover->children)
        return;
    struct SavedSolid {
        CEntity* entity;
        int solid;
    } saved[512];
    // Temporarily disable collision for moving entities during link tests.
    int numSaved = 0, i;
    for (i = 1; i < g_nNum_server_entities; ++i) {
        CEntity* entity = g_ppServer_entities[i];
        if (!entity || entity->removedOrInvalid || !entity->solidType)
            continue;
        if (entity->movementType == 7 || entity->movementType == 12 || !entity->movementType)
            continue;
        if (entity->solidType == 2 || entity->solidType == 3 || entity->solidType == 5 ||
            entity->solidType == 6) {
            saved[numSaved].entity = entity;
            saved[numSaved].solid = entity->solidType;
            entity->solidType = 0;
            ++numSaved;
        }
    }
    bool exact = false;
    if (mover->entityType != 79 && (mover->moveState == 0 || mover->moveState == 1))
        exact = true;
    if (mover->entityType == 79 && mover->moveState == 10)
        exact = true;
    if (mover->entityType == 81)
        exact = false;
    for (ShineIntrusiveLink* link = mover->children.next; link != &mover->children;) {
        WaypointAttachment* attachment =
            (WaypointAttachment*)((char*)link - (unsigned)&((WaypointAttachment*)0)->link);
        link = link->next;
        if (attachment->kind != 1)
            continue;
        CWaypointNode* node =
            (CWaypointNode*)((char*)attachment - (unsigned)&((CWaypointNode*)0)->attachment);
        if (node->FindMatchingMoverFrame(mover->angles, mover->origin, exact) >= 0)
            continue;
        CWaypointNode* candidates[64];
        int found = 0;
        for (i = 0; i < nodeCount; ++i) {
            CWaypointNode* other = nodes[i];
            if (other == node || other->groundObject == node->groundObject)
                continue;
            Vector3 point;
            CopyPoint(point, other->origin);
            if (fabs(node->origin[2] - point[2]) > 192)
                continue;
            float x = point[0] - node->origin[0];
            if (fabs(x) > 268.8f)
                continue;
            float y = point[1] - node->origin[1];
            if (fabs(y) > 268.8f)
                continue;
            float z = point[2] - node->origin[2];
            if (fabs(z) > 268.8f || x * x + y * y + z * z > 268.8f * 268.8f)
                continue;
            if (other->triggerCount > 0 && other->triggers[0]->targetName && mover->target &&
                !_stricmp(other->triggers[0]->targetName, mover->target))
                continue;
            candidates[found++] = nodes[i];
            if (found >= 64)
                break;
        }
        int total = found;
        int count = 0;
        for (i = 0; i < total; ++i) {
            CWaypointNode* other = candidates[i];
            if (CheckWaypointLinkTraversable(node, other, 0, 0))
                candidates[count++] = other;
        }
        total = count;
        count = 0;
        for (i = 0; i < total; ++i) {
            CWaypointNode* other = candidates[i];
            if (CheckMoverWaypointLinkTraversable(node, other))
                candidates[count++] = other;
        }
        found = count;
        if (found > 4)
            found = 4;
        CWaypointMgmFrame frame;
        CopyPoint(frame.angles, mover->angles);
        CopyPoint(frame.origin, mover->origin);
        frame.state = mover->moveState;
        frame.targetCount = found;
        CWaypointMgmLink back;
        back.target = node;
        back.frameIndex = node->frameCount;
        for (i = 0; i < found; ++i) {
            CWaypointNode* other = candidates[i];
            frame.targets[i] = other;
            AppendWaypointRecord(other->links, back);
            ++other->linkCount;
        }
        AppendWaypointRecord(node->frames, frame);
        ++node->frameCount;
    }
    for (i = 0; i < numSaved; ++i)
        saved[i].entity->solidType = saved[i].solid;
}
