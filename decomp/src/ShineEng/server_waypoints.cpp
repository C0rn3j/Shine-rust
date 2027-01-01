#include "server_waypoints.h"
#include "server_trace.h"
#include "factories/entity.h"
#include "console_variables.h"
#include "static_arrays.h"
#include "path_host.h"
#include "guard.h"
#include "waypoint_types.h"
#include "waypoint_triggers.h"

struct WaypointVar {
    NetworkCvar* variable;
    float value;
    int flags;
};

extern "C" {
extern int g_nServer_max_clients, g_nNum_server_entities;
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_trace_stats;
extern char g_serverMapName[];
extern char g_referenceMapDirectory[];
int __cdecl FileLoadAllocatedNullTerminated(char*, void**);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
extern WaypointVar g_waypointVars[];
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void* __cdecl memset(void*, int, unsigned);
double __cdecl fabs(double);
__declspec(dllimport) int __cdecl strncmp(const char*, const char*, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) double __cdecl atof(const char*);
}
void RecordStringAndValueOccurrence(char*, int);

template<class T> inline void WaypointArray<T>::Clear() {
    if (data) {
        g_pMemoryAllocator->Free(data);
        data = 0;
    }
    count = capacity = 0;
}

CReferenceMap::CReferenceMap() {
    initMaxClients = g_nServer_max_clients;
    gridMinX = gridMinY = 0;
    gridHeads = 0;
    movingNodes = 0;
    gridWidth = gridHeight = 0;
    mapName[0] = 0;
    loadedBsp = 0;
    clusterCount = 0;
    scratch = 0;
    nodeCount = 0;
}

CReferenceMap::~CReferenceMap() {
    int i;
    for (i = 0; i < nodeCount; ++i)
        if (nodes[i]) delete nodes[i];
    for (i = 0; i < clusterCount; ++i)
        if (clusters[i]) {
            delete clusters[i];
            clusters[i] = 0;
        }
    nodeCount = 0;
    clusterCount = 0;
}

int CReferenceMap::CreateWorldEnvironmentWaypoints(CEntity* obj) {
    SHINE_GUARD("CReferenceMap::mfCreateRefPoints") {
        if (!obj) return -1;
        float dx = (obj->maxs[0] - obj->mins[0]) / 64;
        if (dx < 192) dx = 192;
        float dy = (obj->maxs[1] - obj->mins[1]) / 64;
        if (dy < 192) dy = 192;
        int i = 0;
        float* high = obj->maxs;
        for (float x = dx * 0.5 + obj->mins[0] + 20.0; x < dx * 0.5 + high[0]; x += dx) {
            int j = 0;
            for (float y = obj->mins[1] + dy * 0.5 + 20.0; y < obj->maxs[1] + dy * 0.5; ++j, y += dy) {
                int test = i + j ? 1 : 0;
                EvaluateAndPlaceWorldWaypoint(obj, x, y, dx, dy, test);
            }
            ++i;
            g_pEngineHost->PrintFormatted(5, "*");
        }
        g_pEngineHost->PrintFormatted(5, "\n");
        return 0;
    } SHINE_UNGUARD
}

bool ShouldRejectWaypointBoxPlacement(float* point, CEntity* obj, float* mins, float* maxs) {
    SHINE_GUARD("HardSolidTest") {
        if (g_sServerCollisionWorld.ServerWorldPointContents(point) & 1) return true;
        ServerTraceResult result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
            point, mins, maxs, point, 0, 0x2010103, 0);
        if (result.startSolid || result.allSolid) return true;
        Vector3 end;
        end[0] = point[0];
        end[1] = point[1];
        end[2] = obj->maxs[2] + maxs[2] * 2;
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
            point, mins, maxs, end, 0, 0x2010103, 0);
        if (result.fraction == 1) return true;
        end[0] = point[0];
        end[1] = point[1];
        end[2] = obj->mins[2] + mins[2] * 2;
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
            point, mins, maxs, end, 0, 0x2010103, 0);
        if (result.fraction == 1) return true;
        return false;
    } SHINE_UNGUARD
}

void CReferenceMap::BuildEnvironmentWaypointLinks(int first) {
    AllocateWaypointGridScratchBuffer();
    int i, pass;
    for (i = first; i < nodeCount; ++i)
        LinkSingleWaypointToNearbyEntities(i);
    int progress = 0;
    g_pEngineHost->PrintFormatted(5, "MakeEnvironmentPoints... \n");
    for (i = first; i < nodeCount; ++i) {
        nodes[i]->SampleWorldWaypointEnvironmentPoints(this);
        if (++progress > 49) {
            progress = 0;
            g_pEngineHost->PrintFormatted(5, "*");
        }
    }
    g_pEngineHost->PrintFormatted(5, "\n");
    int before = 0;
    for (i = first; i < nodeCount; ++i)
        before += nodes[i]->neighborCount;
    BuildWaypointNavigationLinks(first);
    int after = 0;
    for (i = 0; i < nodeCount; ++i)
        after += nodes[i]->neighborCount;
    g_pEngineHost->PrintFormatted(4, "mfPoiVisTest(). NNeiAll = %i\n NNeiAll2 = %i\n", before, after);
    g_pEngineHost->PrintFormatted(4, " %i Postponed Points finded\n", postponedCount);
    int removed = 0;
    for (pass = 0; pass < 2; ++pass)
        for (i = first; i < nodeCount; ++i)
            removed += nodes[i]->MergeDenseWaypointCluster(this);
    g_pEngineHost->PrintFormatted(4, "ShiftingOfEnvironmentPoints(): %i Environment Points deleted\n", removed);
    RemoveUntraversableWaypointLinks(first);
    SymmetrizeWaypointGraphLinks();
    before = after;
    after = 0;
    BuildWaypointNavigationLinks(first);
    for (i = 0; i < nodeCount; ++i)
        after += nodes[i]->neighborCount;
    g_pEngineHost->PrintFormatted(4, "mfPoiVisTest(). NNeiAll = %i\n NNeiAll2 = %i\n", before, after);
    removed = 0;
    for (pass = 0; pass < 2; ++pass)
        for (i = first; i < nodeCount; ++i)
            removed += nodes[i]->MergeDenseWaypointCluster(this);
    g_pEngineHost->PrintFormatted(4, " %i Environment Points deleted\n", removed);
    BuildWaypointNavigationLinks(first);
    removed = 0;
    for (pass = 0; pass < 2; ++pass)
        for (i = first; i < nodeCount; ++i) {
            removed += nodes[i]->MergeDenseWaypointCluster(this);
            nodes[i]->PruneWaypointEnvironmentPoints(this);
            nodes[i]->PruneWorldWaypointsWithoutFloor();
        }
    g_pEngineHost->PrintFormatted(4, " %i Environment Points deleted\n", removed);
    RemoveUntraversableWaypointLinks(first);
    after = 0;
    for (i = 0; i < nodeCount; ++i)
        after += nodes[i]->neighborCount;
    g_pEngineHost->PrintFormatted(4, "NNeiAll = %i\n NNeiAll3 = %i\n", before, after);
    for (i = first; i < nodeCount; ++i)
        nodes[i]->RelaxAndRepositionWorldWaypoints(this);
    int added = SymmetrizeWaypointGraphLinks();
    g_pEngineHost->PrintFormatted(4, " %i New link created\n", added);
    FreeWaypointGridScratchBuffer();
    g_pEngineHost->PrintFormatted(4, " %i Reference points are created\n", nodeCount);
    int points = 0;
    for (i = first; i < nodeCount; ++i)
        points += nodes[i]->envPointCount;
    g_pEngineHost->PrintFormatted(4, " %i Environment points in total are created\n", points);
}

void CReferenceMap::AllocateWaypointGridScratchBuffer() {
    if (!scratch) {
        scratch = (WaypointGridScratch*)AllocateAviObject(36400 * sizeof(*scratch));
        for (int i = 0; i < 36400; ++i) {
            scratch[i].field1c = 0;
            scratch[i].field18 = 0;
            scratch[i].field14 = 0;
            scratch[i].field0c = 0;
            scratch[i].field20 = 0;
            scratch[i].field10 = 0;
        }
    }
}

void CReferenceMap::FreeWaypointGridScratchBuffer() {
    if (scratch) EngineFreeIfNonNull(scratch);
    scratch = 0;
}

CWaypointNode* CReferenceMap::FindNearestWaypointInGrid(const float* point) {
    CWaypointNode* best = 0;
    Vector3 cell;
    WorldPosToWaypointGridCoords(point, cell);
    int x0 = (int)(cell[0] - 1);
    if (x0 < 0) x0 = 0;
    int x1 = (int)(cell[0] + 1);
    if (x1 >= gridWidth) x1 = gridWidth - 1;
    int y0 = (int)(cell[1] - 1);
    if (y0 < 0) y0 = 0;
    int y1 = (int)(cell[1] + 1);
    if (y1 >= gridHeight) y1 = gridHeight - 1;
    for (int i = x0; i <= x1; ++i) {
        for (int j = y0; j <= y1; ++j) {
            cell[0] = (float)i;
            cell[1] = (float)j;
            int x = (int)cell[0];
            if (x >= gridWidth) x = gridWidth - 1;
            if (x < 0) x = 0;
            int y = (int)cell[1];
            if (y >= gridHeight) y = gridHeight - 1;
            if (y < 0) y = 0;
            for (CWaypointNode* n = gridHeads[y * gridWidth + x]; n; n = n->gridNext)
                if (n->CheckPointNearWaypointNode(point, 0)) return n;
        }
    }
    for (CWaypointNode* n = movingNodes; n; n = n->gridNext)
        if (n->CheckPointNearWaypointNode(point, 0)) return n;
    // The fallback retains the last node below the fixed distance limit.
    for (int k = 0; k < nodeCount; ++k)
        if (nodes[k]->ComputeWeightedDistanceToWaypoint(point, 100000000.0f) < 100000000.0f)
            best = nodes[k];
    return best;
}

int CReferenceMap::SymmetrizeWaypointGraphLinks() {
    int added = 0;
    for (int i = 0; i < nodeCount; ++i) {
        for (int j = 0; j < nodes[i]->neighborCount; ++j) {
            CWaypointNode* other = nodes[i]->neighbors[j];
            int k;
            for (k = 0; k < other->neighborCount; ++k)
                if (other->neighbors[k] == nodes[i]) goto linked;
            if (other->neighborCount < 30) {
                other->neighbors[other->neighborCount] = nodes[i];
                ++other->neighborCount;
                ++added;
            }
        linked:;
        }
    }
    return added;
}

void CReferenceMap::RemoveUntraversableWaypointLinks(int first) {
    int removed = 0;
    for (int i = first; i < nodeCount; ++i) {
        CWaypointNode* node = nodes[i];
        // The original snapshots the neighbor IDs before testing the links.
        int numbers[30];
        unsigned char discard[30];
        int j;
        for (j = 0; j < node->neighborCount; ++j)
            numbers[j] = node->neighbors[j]->number;
        for (j = 0; j < node->neighborCount; ++j) discard[j] = 1;
        for (j = 0; j < node->neighborCount; ++j)
            if (CheckWaypointLinkTraversable(node, node->neighbors[j], 1, j))
                discard[j] = 0;
        int kept = 0;
        for (j = 0; j < node->neighborCount; ++j) {
            if (!discard[j]) {
                node->neighbors[kept] = node->neighbors[j];
                node->linkData[kept][0] = node->linkData[j][0];
                node->linkData[kept][1] = node->linkData[j][1];
                node->reverseData[kept][0] = node->reverseData[j][0];
                node->reverseData[kept][1] = node->reverseData[j][1];
                node->linkFlags[kept] = node->linkFlags[j];
                ++kept;
            } else ++removed;
        }
        node->neighborCount = kept;
    }
    g_pEngineHost->PrintFormatted(4, "mfEnvPoiDistTest: %d NeiPoi deleted\n", removed);
}

void CReferenceMap::LoadWaypointReferenceMap(char* name) {
    SHINE_GUARD("CReferenceMap::mfLoadMap") {
        initMaxClients = g_nServer_max_clients;
        strncpy(mapName, g_serverMapName, 256);
        loadedBsp = g_worldCollision.bsp;
        g_pEngineHost->PrintFormatted(5, "Loading reference map for level %s\n", g_serverMapName);
        char filename[256], path[256];
        if (!name) {
            strcpy(filename, g_serverMapName);
            strcat(filename, "_rmp.map");
        } else {
            strcpy(filename, name);
            if (!strstr(filename, ".map")) strcat(filename, ".map");
        }
        g_pRealShineApp->BuildPath(filename, g_referenceMapDirectory, path);
        char* buffer = 0;
        int bytes = FileLoadAllocatedNullTerminated(path, (void**)&buffer);
        if (!buffer) {
            g_pEngineHost->PrintFormatted(5, "reference map not loaded - objects_buffer == NULL\n");
            return;
        }
        // The zero-length path returns before the normal buffer release.
        if (!bytes) {
            g_pEngineHost->PrintFormatted(5, "reference map not loaded - n_loadet_bytes == 0\n");
            return;
        }
        ParseWaypointReferenceMapEntities(buffer);
        if (buffer) g_pMemoryAllocator->Free(buffer);
        ClearAllEntityWaypointLinks();
        RebuildWaypointSpatialGrid();
    } SHINE_UNGUARD
}

int CReferenceMap::CreateObjectEnvironmentWaypoints(CEntity* obj) {
    if (!obj) return -1;
    float dx = (obj->maxs[0] - obj->mins[0]) / 64;
    if (dx < 192) dx = 192;
    float dy = (obj->maxs[1] - obj->mins[1]) / 64;
    if (dy < 192) dy = 192;
    float* mins = obj->mins;
    float* maxs = obj->maxs;
    float* origin = obj->origin;
    float startX = origin[0] + mins[0] + dx * 0.5 + 20.0;
    float endX = origin[0] + maxs[0] + dx * 0.5;
    float startY = origin[1] + mins[1] + dy * 0.5 + 20.0;
    float endY = origin[1] + maxs[1] + dy * 0.5;
    for (float x = startX; x < endX; x += dx)
        for (float y = startY; y < endY; y += dy)
            EvaluateAndPlaceObjectWaypoint(obj, x, y, dx, dy);
    return 0;
}

void CReferenceMap::UpdateWaypointObjectObstructionLinks(int first) {
    int removed = 0;
    for (int i = first; i < nodeCount; ++i) {
        CWaypointNode* node = nodes[i];
        Vector3 start, end;
        start[0] = node->origin[0];
        start[1] = node->origin[1];
        start[2] = node->origin[2];
        unsigned char discard[30];
        int j;
        for (j = 0; j < node->neighborCount; ++j) {
            discard[j] = 0;
            CWaypointNode* other = node->neighbors[j];
            if (TraceNavigationStepAgainstObjects(node->origin, other->origin)) goto reachable;
            end[0] = other->origin[0];
            end[1] = other->origin[1];
            end[2] = other->origin[2];
            int k;
            for (k = 0; k < node->envPointCount; ++k)
                if (TraceNavigationStepAgainstObjects(node->envPoints[k], end)) goto reachable;
            for (k = 0; k < other->envPointCount; ++k)
                if (TraceNavigationStepAgainstObjects(start, other->envPoints[k])) goto reachable;
            discard[j] = 1;
        reachable:;
        }
        int kept = 0;
        for (j = 0; j < node->neighborCount; ++j) {
            if (!discard[j]) {
                node->neighbors[kept] = node->neighbors[j];
                node->linkData[kept][0] = node->linkData[j][0];
                node->linkData[kept][1] = node->linkData[j][1];
                node->reverseData[kept][0] = node->reverseData[j][0];
                node->reverseData[kept][1] = node->reverseData[j][1];
                node->linkFlags[kept] = node->linkFlags[j];
                ++kept;
            } else ++removed;
        }
        node->neighborCount = kept;
    }
    g_pEngineHost->PrintFormatted(4, "mfPoiObjVisTest: %i NeiPoi deleted\n", removed);
}

void CReferenceMap::BuildObjectEnvironmentWaypointLinks(int first) {
    AllocateWaypointGridScratchBuffer();
    int i, pass;
    for (i = first; i < nodeCount; ++i)
        LinkSingleWaypointToNearbyEntities(i);
    for (i = first; i < nodeCount; ++i)
        nodes[i]->SampleObjectWaypointEnvironmentPoints(this);
    UpdateWaypointObjectObstructionLinks(first);
    int removed = 0;
    for (pass = 0; pass < 2; ++pass)
        for (i = first; i < nodeCount; ++i)
            removed += nodes[i]->MergeGlobalWaypointClusters();
    g_pEngineHost->PrintFormatted(4, "ShiftingOfObjEnvironmentPoints(): %i Environment Points deleted\n", removed);
    RemoveUntraversableWaypointLinks(first);
    SymmetrizeWaypointGraphLinks();
    UpdateWaypointObjectObstructionLinks(first);
    removed = 0;
    for (pass = 0; pass < 2; ++pass)
        for (i = first; i < nodeCount; ++i)
            removed += nodes[i]->MergeGlobalWaypointClusters();
    g_pEngineHost->PrintFormatted(4, " %i Environment Points deleted\n", removed);
    UpdateWaypointObjectObstructionLinks(first);
    removed = 0;
    for (pass = 0; pass < 2; ++pass)
        for (i = first; i < nodeCount; ++i) {
            removed += nodes[i]->MergeGlobalWaypointClusters();
            nodes[i]->PruneWaypointEnvironmentPoints(this);
            nodes[i]->PruneObjectWaypointsWithoutFloor();
        }
    g_pEngineHost->PrintFormatted(4, " %i Environment Points deleted\n", removed);
    RemoveUntraversableWaypointLinks(first);
    for (i = first; i < nodeCount; ++i)
        nodes[i]->RelaxAndRepositionObjectWaypoints(this);
    int added = SymmetrizeWaypointGraphLinks();
    g_pEngineHost->PrintFormatted(4, " %i New link created\n", added);
    FreeWaypointGridScratchBuffer();
    g_pEngineHost->PrintFormatted(4, " %i Reference points are created\n", nodeCount);
}

void CReferenceMap::CreateLadderWaypointsForAllBrushes() {
    int count = g_worldCollision.bsp->brushCount;
    for (int i = 0; i < count; ++i) {
        if (g_worldCollision.bsp->brushes[i].contents & 0x20000000) {
            Vector3 mins, maxs;
            g_worldCollision.ExtractBrushSideBoundsForContent(mins, maxs, &g_worldCollision.bsp->brushes[i]);
            CreateLadderWaypointsForBounds(mins, maxs);
            g_pEngineHost->PrintFormatted(5, "*");
        }
    }
    g_pEngineHost->PrintFormatted(5, "\n");
}

void CReferenceMap::CreateTeleportAndJumpPadWaypoints() {
    for (int i = 0; i < nodeCount; ++i) {
        CWaypointNode* node = nodes[i];
        if (!node || node->triggerCount <= 0) continue;
        int j;
        for (j = 0; j < node->triggerCount; ++j) {
            // AddNavigationWaypointNode caps the count at four. Preserve the original > 4 check.
            if (j > 4) goto nextNode;
            if (node->triggers[j]->entityType == ENT_TELEPORT) {
                CEntity* trigger = node->triggers[j];
                node->neighborCount = 0;
                Vector3 point;
                point[0] = trigger->targetObject->origin[0];
                point[1] = trigger->targetObject->origin[1];
                point[2] = trigger->targetObject->origin[2] + 30;
                CWaypointNode* other = FindNearestWaypointInGrid(point);
                if (other && point[2] - 256 < other->origin[2]) {
                    float radius = other->radius;
                    float dx = other->origin[0] - point[0];
                    if (fabs(dx) <= radius) {
                        float dy = other->origin[1] - point[1];
                        if (fabs(dy) <= radius && dx * dx + dy * dy <= radius * radius &&
                            point[2] + 64 > other->origin[2]) {
                            nodes[i]->neighborCount = 1;
                            nodes[i]->neighbors[0] = other;
                            goto nextNode;
                        }
                    }
                }
                if (!AddNavigationWaypointNode(point, 0, 0, BotMovement::TeleportDestination, 0))
                    RebuildSpecialWaypointNeighbors(nodes[nodeCount - 1]);
                break;
            }
        }
    nextNode:;
    }
}

void CWaypointNode::GetMoverWaypointZAtEndpoint(int index, float* out) {
    if (groundObject)
        out[2] = origin[2] - cargoOrigin[2] + envPoints[index][2];
    else out[2] = envPoints[index][2];
}

bool CReferenceMap::CheckWaypointLineOfSightToPoint(float* point, CEntity* ignore, CWaypointNode* target) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30};
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Support_classes\\ReferenceMap.cpp",5034);
    ServerTraceResult result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(descentOrigin, low, high, point, ignore, 0x10103, 0);
    if (result.startSolid) return false;
    if (result.fraction == 1) return true;
    if (target && target->CheckPointNearWaypointNode(result.endPosition, 0)) return true;
    return false;
}

bool CReferenceMap::IsWaypointGraphLoadedForCurrentMap() {
    if (nodeCount <= 0) return false;
    if (strncmp(mapName, g_serverMapName, 256)) return false;
    if (loadedBsp == g_worldCollision.bsp) return true;
    return false;
}

void CReferenceMap::ClearAllWaypointNodeLinks() {
    for (int i = 0; i < nodeCount; ++i) {
        if (nodes[i]) {
            nodes[i]->frames.Clear();
            nodes[i]->links.Clear();
            nodes[i]->frameCount = 0;
            nodes[i]->linkCount = 0;
        }
    }
}

void CReferenceMap::ClearAllEntityWaypointLinks() {
    for (int i = 1; i < g_nNum_server_entities; ++i) {
        CEntity* obj = g_ppServer_entities[i];
        if (obj && !obj->removedOrInvalid && obj->currentWaypoint)
            obj->currentWaypoint = 0;
    }
}

void CReferenceMap::ApplyWorldspawnWaypointVars(CSObjectParser* parser) {
    if (parser)
        for (int i = 0; i < parser->count; ++i)
            SetWaypointVarFromString(parser->pairs[i].key, parser->pairs[i].value);
}

int CReferenceMap::SetWaypointVarFromString(char* name, char* value) {
    return SetWaypointVarChecked(name, value, 0);
}

int CReferenceMap::SetWaypointVarChecked(char* name, char* value, int) {
    if (!name || !value) return -1;
    WaypointVar* var = g_waypointVars;
    if (!_stricmp(name, "classname")) return 0;
    if (!_stricmp(name, "initMaxClients")) {
        initMaxClients = atoi(value);
        return 0;
    }
    for (; var->variable; ++var) {
        if (!_stricmp(var->variable->name, name)) {
            var->value = (float)atof(value);
            return 0;
        }
    }
    return -1;
}

void CReferenceMap::RecalculateWaypointsOnVarChange() {
    if (!nodeCount) return;
    int flags = 0;
    for (WaypointVar* var = g_waypointVars; var->variable; ++var) {
        if (fabs(var->variable->numericValue - var->value) > 0.001) {
            double value = var->variable->numericValue;
            flags |= var->flags;
            var->value = (float)value;
        }
    }
    if (flags) {
        g_pEngineHost->PrintFormatted(5, "  -vars changed-\npartial recalculation Reference Map\n");
        if (flags & 1) LinkSpecialEntitiesToWaypoints();
        if (flags & 2) {
            for (int i = 0; i < nodeCount; ++i)
                if (nodes[i] && nodes[i]->poiType == BotMovement::TeleportDestination) {
                    RebuildSpecialWaypointNeighbors(nodes[i]);
                    nodes[i]->PropagateSpecialWaypointFlags();
                }
        }
    }
}

void CReferenceMap::RebuildWaypointSpatialGrid() {
    float maxX = -1000000, maxY = -1000000;
    gridMinX = 1000000;
    gridMinY = 1000000;
    int i;
    for (i = 0; i < nodeCount; ++i) {
        if (!nodes[i] || nodes[i]->groundObject) continue;
        if (nodes[i]->origin[0] > maxX) maxX = nodes[i]->origin[0];
        if (nodes[i]->origin[0] < gridMinX) gridMinX = nodes[i]->origin[0];
        if (nodes[i]->origin[1] > maxY) maxY = nodes[i]->origin[1];
        if (nodes[i]->origin[1] < gridMinY) gridMinY = nodes[i]->origin[1];
    }
    gridMinX -= 96.0;
    gridMinY -= 96.0;
    maxX += 96.0;
    maxY += 96.0;
    gridWidth = (int)((maxX - gridMinX) / 296 + 1);
    gridHeight = (int)((maxY - gridMinY) / 296 + 1);
    int count = gridWidth * gridHeight;
    if (gridHeads) EngineFreeIfNonNull(gridHeads);
    gridHeads = (CWaypointNode**)AllocateAviObject(count * sizeof(*gridHeads));
    memset(gridHeads, 0, count * sizeof(*gridHeads));
    movingNodes = 0;
    for (i = 0; i < nodeCount; ++i) {
        if (!nodes[i]) continue;
        if (nodes[i]->groundObject) {
            nodes[i]->gridNext = movingNodes;
            movingNodes = nodes[i];
        } else {
            int k = GetWaypointGridCellIndex(nodes[i]->origin);
            nodes[i]->gridNext = gridHeads[k];
            gridHeads[k] = nodes[i];
        }
    }
}

int CReferenceMap::GetWaypointGridCellIndex(const float* point) {
    if (!gridHeads) return 0;
    int x = (int)((point[0] - gridMinX) / 296);
    if (x >= gridWidth) x = gridWidth - 1;
    else if (x < 0) x = 0;
    int y = (int)((point[1] - gridMinY) / 296);
    if (y >= gridHeight) y = gridHeight - 1;
    else if (y < 0) y = 0;
    return y * gridWidth + x;
}

void CReferenceMap::WorldPosToWaypointGridCoords(const float* point, float* cell) {
    if (!point || !cell) return;
    cell[2] = 0;
    int x = (int)((point[0] - gridMinX) / 296);
    if (x >= gridWidth) x = gridWidth - 1;
    else if (x < 0) x = 0;
    int y = (int)((point[1] - gridMinY) / 296);
    if (y >= gridHeight) y = gridHeight - 1;
    else if (y < 0) y = 0;
    cell[0] = (float)x;
    cell[1] = (float)y;
}
