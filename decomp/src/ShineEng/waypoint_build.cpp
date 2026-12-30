#include "server_waypoints.h"
#include "server_trace.h"
#include "factories/entity.h"
#include "console_variables.h"
#include "guard.h"
#include "entity_client.h"

struct WaypointVar {
    NetworkCvar* variable;
    float value;
    int flags;
};

extern "C" {
extern int g_nServer_max_clients, g_nNum_server_entities;
extern CEntity** g_ppServer_entities;
extern WaypointVar g_waypointVars[];
extern CWaypointNode *g_pPrimaryWaypointCandidates, *g_pSecondaryWaypointCandidates;
extern CWaypointNode* g_apWaypointHeightBuckets[];
extern char g_bFoundGenerationMatch;
extern float g_flWaypointMaxCandidateZ, g_flWaypointBucketScale, g_flWaypointBucketBase;
extern int g_nWaypointParseDebugLine;
extern unsigned g_dwWaypointDebugDumpFlags;
extern char g_serverMapName[];
extern _iobuf* g_pWaypointGraphDumpFile;
extern NetworkCvar g_cvar_ai_trace_stats;
extern unsigned g_aFastSqrtMantissaTable[];
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl _strdate(char*);
__declspec(dllimport) char* __cdecl _strtime(char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
}

#define CopyPoint(dest, src) \
    {                        \
        dest[0] = src[0];    \
        dest[1] = src[1];    \
        dest[2] = src[2];    \
    }

bool TraceNavigationStepBetweenPoints(float*, float*, int, char, char);
void RecordStringAndValueOccurrence(char*, int);

static inline void AttachWaypoint(CEntity* mover, WaypointAttachment* child) {
    if (!child) return;
    mover->hasAttachedChildren = 1;
    child->link.InsertAfter(&mover->children);
    child->parent = mover;
}

int CReferenceMap::AddNavigationWaypointNode(float* pos, CEntity** triggers, CEntity* ground, int type,
                                             float* normal) {
    if (nodeCount >= 4096) return -1;
    int i = 0;
    if (nodeCount > 0) {
        do {
            CWaypointNode* old = nodes[i];
            if (ground == old->groundObject && fabs(pos[0] - old->origin[0]) <= 0.031 &&
                fabs(pos[1] - old->origin[1]) <= 0.031 && fabs(pos[2] - old->origin[2]) <= 0.031)
                return -2;
        } while (++i < nodeCount);
    }
    CWaypointNode* node = new CWaypointNode(pos);
    nodes[nodeCount] = node;
    nodes[nodeCount]->groundObject = ground;
    node->number = nodeCount;
    node->poiType = type;
    node->triggerCount = 0;
    if (triggers) {
        for (; node->triggerCount < 4; ++node->triggerCount) {
            node->triggers[node->triggerCount] = triggers[node->triggerCount];
            if (!triggers[node->triggerCount]) break;
        }
    }
    if (normal) CopyPoint(node->ladderDir, normal);
    if (ground) {
        int kind = ground->entityType;
        if (kind == 77 || kind == 78 || kind == 79 || kind == 80 || kind == 81 || kind == 82 || kind == 83 ||
            kind == 85) {
            if (node->attachment.link.next == &node->attachment.link)
                AttachWaypoint(ground, &node->attachment);
            Vector3 delta;
            delta[0] = node->origin[0] - ground->origin[0];
            delta[1] = node->origin[1] - ground->origin[1];
            delta[2] = node->origin[2] - ground->origin[2];
            CopyPoint(node->cargoOrigin, delta);
            node->cargoAngles[0] = -node->angles[0];
            node->cargoAngles[1] = -node->angles[1];
            node->cargoAngles[2] = -node->angles[2];
        } else {
            CopyPoint(node->cargoOrigin, node->origin);
        }
    } else {
        CopyPoint(node->cargoOrigin, node->origin);
    }
    ++nodeCount;
    return 0;
}

void CReferenceMap::LinkDenseEnvironmentWaypoints() {
    for (int i = 0; i < nodeCount; ++i) {
        CWaypointNode* node = nodes[i];
        CopyPoint(node->averagePoi, node->origin);
        int j;
        for (j = 0; j < node->envPointCount; ++j) {
            float averageY = node->averagePoi[1];
            node->averagePoi[0] = node->averagePoi[0] + node->envPoints[j][0];
            node->averagePoi[1] = averageY + node->envPoints[j][1];
            node->averagePoi[2] = node->averagePoi[2] + node->envPoints[j][2];
        }
        float factor = 1.0 / (node->envPointCount + 1.0);
        float* avg = node->averagePoi;
        avg[0] *= factor;
        avg[1] *= factor;
        avg[2] *= factor;
        if (g_sServerCollisionWorld.ServerWorldPointContents(node->averagePoi) & 0x38) {
            node->hasWater = 1;
            node->RefineDenseWaypointHeight();
        }
        Vector3 low = {-15.9f, -15.9f, -29.9f}, high = {15.9f, 15.9f, 29.9f};
        ServerTraceResult result;
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(node->averagePoi, low, high,
                                                                       node->averagePoi, 0, 0x2010103, 0);
        if (!result.startSolid) {
            char ladder = 0;
            if (node->poiType == 7) ladder = 1;
            for (j = 0; j < node->envPointCount; ++j)
                if (!TraceNavigationStepBetweenPoints(node->envPoints[j], node->averagePoi, 1, ladder,
                                                      ladder))
                    goto finish;
            CopyPoint(node->origin, node->averagePoi);
        }
    finish:
        node->number = i;
        CEntity* ground = node->groundObject;
        if (ground) {
            int kind = ground->entityType;
            if (kind == 77 || kind == 78 || kind == 79 || kind == 80 || kind == 81 || kind == 82 ||
                kind == 83 || kind == 85) {
                if (node->attachment.link.next == &node->attachment.link)
                    AttachWaypoint(ground, &node->attachment);
                node->cargoOrigin[0] = node->origin[0] - ground->origin[0];
                node->cargoOrigin[1] = node->origin[1] - ground->origin[1];
                node->cargoOrigin[2] = node->origin[2] - ground->origin[2];
                for (j = 0; j < node->envPointCount; ++j) {
                    node->envPoints[j][0] -= ground->origin[0];
                    node->envPoints[j][1] -= ground->origin[1];
                    node->envPoints[j][2] -= ground->origin[2];
                }
                node->cargoAngles[0] = -node->angles[0];
                node->cargoAngles[1] = -node->angles[1];
                node->cargoAngles[2] = -node->angles[2];
            }
        }
        node->ComputeWaypointEnvironmentBounds();
    }
}

void CReferenceMap::DumpWaypointGraphToFile(char* filename) {
    SHINE_GUARD("CReferenceMap::mfWriteMap") {
        if (!filename) {
            g_pEngineHost->ErrorFormatted("CReferenceMap: name of map file not found!");
            return;
        }
        int i;
        for (i = 0; i < nodeCount; ++i)
            nodes[i]->number = i;
        g_pWaypointGraphDumpFile = fopen(filename, "w");
        if (!g_pWaypointGraphDumpFile) {
            g_pEngineHost->PrintFormatted(5, "map file %s not saved!\n", filename);
            return;
        }
        char text[1024];
        fprintf(g_pWaypointGraphDumpFile, "{\n");
        fprintf(g_pWaypointGraphDumpFile, "\t\"classname\" \"worldspawn\"\n");
        fprintf(g_pWaypointGraphDumpFile, "// reference map for Shine level %s.\n", g_serverMapName);
        _strdate(text);
        fprintf(g_pWaypointGraphDumpFile, "// Is created %s  ", text);
        _strtime(text);
        fprintf(g_pWaypointGraphDumpFile, "%s.\n", text);
        fprintf(g_pWaypointGraphDumpFile, "// %i reference points created\n", nodeCount);
        fprintf(g_pWaypointGraphDumpFile, "// %i reference clusters created\n", clusterCount);
        if (g_dwWaypointDebugDumpFlags) {
            int jumps = 0;
            for (i = 0; i < nodeCount; ++i)
                if (nodes[i]->poiType == 6 && nodes[i]->coverOrDuel && !nodes[i]->hasWater) ++jumps;
            fprintf(g_pWaypointGraphDumpFile, "// NJumpPoi = %i\n", jumps);
            int sizes[16], adjacent[30];
            for (i = 0; i < 16; ++i)
                sizes[i] = 0;
            fprintf(g_pWaypointGraphDumpFile, "//_____Clusters by NOfPoint:_____\n//");
            for (i = 0; i < clusterCount; ++i)
                ++sizes[clusters[i]->pointCount];
            for (i = 0; i < 16; ++i)
                fprintf(g_pWaypointGraphDumpFile, "%5i", i);
            fprintf(g_pWaypointGraphDumpFile, "\n//");
            for (i = 0; i < 16; ++i)
                fprintf(g_pWaypointGraphDumpFile, "%5i", sizes[i]);
            fprintf(g_pWaypointGraphDumpFile, "\n//\n");
            for (i = 0; i < 30; ++i)
                adjacent[i] = 0;
            fprintf(g_pWaypointGraphDumpFile, "//_____Clusters by NOfNeiClusters:_____\n//");
            for (i = 0; i < clusterCount; ++i)
                ++adjacent[clusters[i]->neighborCount];
            for (i = 0; i < 30; ++i)
                fprintf(g_pWaypointGraphDumpFile, "%4i", i);
            fprintf(g_pWaypointGraphDumpFile, "\n//");
            for (i = 0; i < 30; ++i)
                fprintf(g_pWaypointGraphDumpFile, "%4i", adjacent[i]);
            fprintf(g_pWaypointGraphDumpFile, "\n//\n");
            fprintf(g_pWaypointGraphDumpFile, "//_____Isolated clusters by size:_____\n//");
            for (i = 0; i < 16; ++i)
                sizes[i] = 0;
            for (i = 0; i < clusterCount; ++i)
                if (!clusters[i]->neighborCount) ++sizes[clusters[i]->pointCount];
            for (i = 0; i < 16; ++i)
                fprintf(g_pWaypointGraphDumpFile, "%5i", i);
            fprintf(g_pWaypointGraphDumpFile, "\n//");
            for (i = 0; i < 16; ++i)
                fprintf(g_pWaypointGraphDumpFile, "%5i", sizes[i]);
            fprintf(g_pWaypointGraphDumpFile, "\n//\n");
        }
        initMaxClients = g_nServer_max_clients;
        fprintf(g_pWaypointGraphDumpFile, "\t\"initMaxClients\" \"%i\"\n", initMaxClients);
        for (WaypointVar* v = g_waypointVars; v->variable; ++v)
            fprintf(g_pWaypointGraphDumpFile, "\t\"%s\" \"%f\"\n", v->variable->name,
                    v->variable->numericValue);
        fprintf(g_pWaypointGraphDumpFile, "}\n", text);
        if (g_dwWaypointDebugDumpFlags) {
            fprintf(g_pWaypointGraphDumpFile, "// special entities for right positioning in the editor ",
                    text);
            CEntity* world = g_ppServer_entities[0];
            Vector3 bounds;
            for (i = 0; i < 3; ++i) {
                double lo = fabs(world->mins[i]), hi = fabs(world->maxs[i]);
                if (lo > hi)
                    bounds[i] = lo;
                else
                    bounds[i] = hi;
            }
            fprintf(g_pWaypointGraphDumpFile, "\n{\n\t\"classname\" \"worldminmaxmarker\"\n");
            fprintf(g_pWaypointGraphDumpFile, "\t\"origin\" \"%.2f %.2f %.2f\"\n", bounds[0], bounds[1],
                    bounds[2]);
            fprintf(g_pWaypointGraphDumpFile, "}\n");
            fprintf(g_pWaypointGraphDumpFile, "\n{\n\t\"classname\" \"worldminmaxmarker\"\n");
            fprintf(g_pWaypointGraphDumpFile, "\t\"origin\" \"%.2f %.2f %.2f\"\n", -bounds[0], -bounds[1],
                    -bounds[2]);
            fprintf(g_pWaypointGraphDumpFile, "}\n");
        }
        for (i = 0; i < nodeCount; ++i)
            nodes[i]->WriteWaypointNodeDebugToFile(g_pWaypointGraphDumpFile, 1);
        for (i = 0; i < clusterCount; ++i)
            clusters[i]->number = i;
        for (i = 0; i < clusterCount; ++i)
            clusters[i]->WriteWaypointClusterToFile(g_pWaypointGraphDumpFile);
        fflush(g_pWaypointGraphDumpFile);
        fclose(g_pWaypointGraphDumpFile);
    }
    SHINE_UNGUARD
}

void CReferenceMap::ParseWaypointReferenceMapEntities(char* buffer) {
    SHINE_GUARD("CReferenceMap::mfSpawnMapUnitsFromDictionary") {
        CSObjectParser* parser = new CSObjectParser;
        while (buffer) {
            parser->Reset();
            g_nWaypointParseDebugLine = 2569;
            buffer = parser->Parse(buffer);
            if (!parser->className[0]) continue;
            if (!_stricmp(parser->className, "refpoint")) {
                CWaypointNode* node = new CWaypointNode;
                if (node) {
                    g_nWaypointParseDebugLine = 2578;
                    node->ApplyWaypointNodeKeyValues(parser);
                    if (nodes[node->number]) g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", node->number);
                    if (node->number >= 4096)
                        g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", node->number);
                    else
                        nodes[node->number] = node;
                }
            } else if (!_stricmp(parser->className, "refpointcluster")) {
                CWaypointCluster* cluster = new CWaypointCluster;
                if (cluster) {
                    g_nWaypointParseDebugLine = 2593;
                    cluster->ApplyWaypointClusterKeyValues(parser);
                    if (clusters[cluster->number])
                        g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", cluster->number);
                    if (cluster->number >= 2048)
                        g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", cluster->number);
                    else
                        clusters[cluster->number] = cluster;
                }
            } else if (!_stricmp(parser->className, "worldspawn"))
                ApplyWorldspawnWaypointVars(parser);
        }
        delete parser;
        int i;
        bool gap = false;
        nodeCount = 0;
        for (i = 0; i < 4096; ++i) {
            if (nodes[i]) {
                ++nodeCount;
                if (gap) g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", i);
            } else
                gap = true;
        }
        gap = false;
        clusterCount = 0;
        for (i = 0; i < 2048; ++i) {
            if (clusters[i]) {
                ++clusterCount;
                if (gap) g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", i);
            } else
                gap = true;
        }
        for (i = 0; i < nodeCount; ++i)
            if (nodes[i]) {
                g_nWaypointParseDebugLine = 2640;
                nodes[i]->FixupWaypointNodeReferences(this);
            }
        for (i = 0; i < nodeCount; ++i)
            if (nodes[i]) {
                g_nWaypointParseDebugLine = 2646;
                nodes[i]->FinalizeWaypointClustersAndPoints();
            }
        for (i = 0; i < clusterCount; ++i)
            if (clusters[i]) {
                g_nWaypointParseDebugLine = 2652;
                clusters[i]->ResolveWaypointClusterNeighborRefs(this);
            }
    }
    catch (char* message) {
        throw message;
    }
    catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nWaypointParseDebugLine);
        throw;
    }
}

void CReferenceMap::RebuildWaypointReferenceMap() {
    SHINE_GUARD("CReferenceMap::mfBuildMap") {
        initMaxClients = g_nServer_max_clients;
        for (WaypointVar* v = g_waypointVars; v->variable; ++v) {
            double value = v->variable->numericValue;
            v->value = value;
        }
        struct SavedSolid {
            CEntity* entity;
            int solid;
        } saved[512];
        int count = 0, i;
        for (i = 1; i < g_nNum_server_entities; ++i) {
            CEntity* ent = g_ppServer_entities[i];
            if (!ent || ent->removedOrInvalid || !ent->solidType) continue;
            if (ent->movementType == 7 || ent->movementType == 12 ||
                (ent->movementType && (ent->solidType == 2 || ent->solidType == 3 || ent->solidType == 5 ||
                                       ent->solidType == 6))) {
                saved[count].entity = ent;
                saved[count].solid = ent->solidType;
                ent->solidType = 0;
                ++count;
            }
        }
        char time[128];
        _strtime(time);
        g_pEngineHost->PrintFormatted(5, "---Beginning of calculations:%s---\n", time);
        g_pEngineHost->PrintFormatted(5, "Ref_Map.mfReset... \n");
        ClearWaypointNodesClustersAndGrid();
        g_pEngineHost->PrintFormatted(5, "Ref_Map.mfCreateRefPoints... \n");
        CreateWorldEnvironmentWaypoints(g_ppServer_entities[0]);
        g_pEngineHost->PrintFormatted(5, "Ref_Map.mfCheckLadders... \n");
        CreateLadderWaypointsForAllBrushes();
        g_pEngineHost->PrintFormatted(5, "...%i Reference points created \n", nodeCount);
        g_pEngineHost->PrintFormatted(5, "Ref_Map.mfMakeNeis... ");
        BuildEnvironmentWaypointLinks(0);
        g_pEngineHost->PrintFormatted(5, "Ref_Map.mfMakeClusters... ");
        CreateItemPickupWaypoints();
        BuildWaypointClustersAndAdjacency(0);
        g_pEngineHost->PrintFormatted(5, "...%i clusters created \n", clusterCount);
        environmentNodeCount = nodeCount;
        for (i = 0; i < count; ++i) {
            CEntity* ent = saved[i].entity;
            if (ent->entityType == 81 && (ent->spawnFlags & 12)) continue;
            if (ent->playerState) continue;
            if (saved[i].solid == 4) {
                int first = nodeCount;
                ent->solidType = saved[i].solid;
                CreateObjectEnvironmentWaypoints(ent);
                BuildObjectEnvironmentWaypointLinks(first);
                BuildWaypointClustersAndAdjacency(first);
                ent->solidType = 0;
            }
        }
        for (i = 0; i < count; ++i)
            saved[i].entity->solidType = saved[i].solid;
        for (i = 0; i < nodeCount; ++i)
            nodes[i]->MarkBlockedWaypointEnvPoints();
        for (i = 0; i < clusterCount; ++i)
            clusters[i]->RecomputeWaypointClusterCenter();
        CreateTeleportAndJumpPadWaypoints();
        LinkSpecialEntitiesToWaypoints();
        LinkDenseEnvironmentWaypoints();
        int used = nodeCount * sizeof(CWaypointNode) + clusterCount * sizeof(CWaypointCluster);
        g_pEngineHost->PrintFormatted(5, "...%i memory used\n", used);
        ClearAllEntityWaypointLinks();
        RebuildWaypointSpatialGrid();
        _strtime(time);
        g_pEngineHost->PrintFormatted(5, "---Completion of calculations:%s---\n", time);
    }
    SHINE_UNGUARD
}

// The engine uses the same mantissa lookup for both step traces.
union NavigationLength {
    float value;
    unsigned bits;
    float Root() {
        if (!bits) return 0;
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        return value;
    }
};

static inline float NormalizeWaypointDirection(float* dir) {
    NavigationLength square;
    square.value = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
    float length = square.Root();
    if (!length) return 0;
    float scale = 1.0f / length;
    dir[0] *= scale;
    dir[1] *= scale;
    dir[2] *= scale;
    return length;
}

bool TraceNavigationStepAgainstObjects(float* start, float* end) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, dir, from, to;
    dir[0] = end[0] - start[0];
    dir[1] = end[1] - start[1];
    dir[2] = end[2] - start[2];
    float distance = NormalizeWaypointDirection(dir);
    CopyPoint(from, start);
    CopyPoint(to, from);
    to[2] += 36;
    ServerTraceResult result;
    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(from, low, high, to, 0, 0x2010103, 0);
    float rise = result.endPosition[2];
    if (rise > from[2] + 1) rise -= 1;
    rise -= from[2];
    if (rise > 18) rise = 18;
    from[2] += rise;
    CopyPoint(to, end);
    to[2] += rise;
    result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(from, low, high, to, 0, 0x2010103, 0);
    if (result.startSolid) {
        from[2] -= rise;
        to[2] -= rise;
        result =
            g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(from, low, high, to, 0, 0x2010103, 0);
        if (result.startSolid) return false;
    }
    if (result.fraction != 1) return false;
    int count = (int)(distance / 32 + 1);
    float last = start[2];
    for (int i = 1; i <= count; ++i) {
        float step = i * distance / count;
        Vector3 a, b;
        a[0] = dir[0] * step;
        a[1] = dir[1] * step;
        a[2] = dir[2] * step;
        a[0] += start[0];
        a[1] += start[1];
        a[2] += start[2];
        CopyPoint(b, a);
        a[2] += 18;
        b[2] -= 256;
        result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(a, low, high, b, 0, 0x2010103, 0);
        if (result.startSolid) {
            a[2] -= 18;
            result =
                g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(a, low, high, b, 0, 0x2010103, 0);
            if (result.startSolid) return false;
        }
        if (start[2] - result.endPosition[2] > step + 18) return false;
        float height = result.endPosition[2];
        if (fabs(last - height) > 18) {
            float half = (i - 0.5) * distance / count;
            Vector3 c, d;
            c[0] = dir[0] * half;
            c[1] = dir[1] * half;
            c[2] = dir[2] * half;
            c[0] += start[0];
            c[1] += start[1];
            c[2] += start[2];
            CopyPoint(d, c);
            c[2] += 18;
            d[2] -= 256;
            result =
                g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(c, low, high, d, 0, 0x2010103, 0);
            if (result.startSolid) {
                c[2] -= 18;
                result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(c, low, high, d, 0,
                                                                                  0x2010103, 0);
                if (result.startSolid) return false;
            }
            if (fabs(last - result.endPosition[2]) > 18 || fabs(height - result.endPosition[2]) > 18)
                return false;
        }
        last = height;
    }
    return true;
}

void CReferenceMap::CreateLadderWaypointsForBounds(float* mins, float* maxs) {
    float dx = (maxs[0] - mins[0]) / 64;
    if (dx < 192) dx = 192;
    float dy = (maxs[1] - mins[1]) / 64;
    if (dy < 192) dy = 192;
    float dz = (maxs[2] - mins[2]) / 64;
    if (dz < 192) dz = 192;
    float x = mins[0] + dx * 0.5;
    if (x > (mins[0] + maxs[0]) * 0.5) x = (mins[0] + maxs[0]) * 0.5;
    float y = mins[1] + dy * 0.5;
    if (y > (mins[1] + maxs[1]) * 0.5) y = (mins[1] + maxs[1]) * 0.5;
    float z = mins[2] + dz * 0.5 - 48;
    float top = maxs[2];
    if (z > (top + mins[2]) * 0.5 - 48) z = (top + mins[2]) * 0.5 - 48;
    Vector3 start, normal, basis;
    float first, last, width;
    for (int side = 0; side < 4; ++side) {
        switch (side) {
        case 0:
            start[0] = mins[0] - 1 - 16;
            start[1] = y;
            basis[0] = 0;
            basis[1] = 1;
            basis[2] = 0;
            normal[0] = 1;
            normal[1] = 0;
            normal[2] = 0;
            first = 0;
            width = dy;
            last = maxs[1] - mins[1] + dy * 0.5;
            break;
        case 1:
            start[0] = x;
            start[1] = maxs[1] + 17;
            basis[0] = 1;
            basis[1] = 0;
            basis[2] = 0;
            normal[0] = 0;
            normal[1] = -1;
            normal[2] = 0;
            first = 0;
            width = dx;
            last = maxs[0] - mins[0] + dx * 0.5;
            break;
        case 2:
            start[0] = maxs[0] + 17;
            start[1] = y;
            basis[0] = 0;
            basis[1] = 1;
            basis[2] = 0;
            normal[0] = -1;
            normal[1] = 0;
            normal[2] = 0;
            first = 0;
            width = dy;
            last = maxs[1] - mins[1] + dy * 0.5;
            break;
        case 3:
            start[0] = x;
            start[1] = mins[1] - 1 - 16;
            basis[0] = 1;
            basis[1] = 0;
            basis[2] = 0;
            normal[0] = 0;
            normal[1] = 1;
            normal[2] = 0;
            first = 0;
            width = dx;
            last = maxs[0] - mins[0] + dx * 0.5;
            break;
        }
        if (fabs(last - first) < dx * 0.5 + 8) continue;
        for (float offset = first; offset < last; offset += width) {
            Vector3 point;
            point[0] = start[0] + offset * basis[0];
            point[1] = start[1] + offset * basis[1];
            for (float height = z; height < maxs[2] + dz * 0.5; height += dz) {
                Vector3 pos;
                pos[0] = point[0];
                pos[1] = point[1];
                pos[2] = height;
                PlaceLadderWaypointColumn(pos, normal, basis, width, dz);
            }
        }
    }
}

static inline void RecordWaypointTrace(int line) {
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence(
            "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Support_"
            "classes\\ReferenceMap.cpp",
            line);
}

bool TraceNavigationStepAndSlope(float* start, float* end, float* normal) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, dir;
    dir[0] = end[0] - start[0];
    dir[1] = end[1] - start[1];
    dir[2] = end[2] - start[2];
    float distance = NormalizeWaypointDirection(dir);
    Vector3 from, to;
    from[0] = start[0] - normal[0] * 2;
    from[1] = start[1] - normal[1] * 2;
    from[2] = start[2] - normal[2] * 2;
    to[0] = end[0] - normal[0] * 2;
    to[1] = end[1] - normal[1] * 2;
    to[2] = end[2] - normal[2] * 2;
    RecordWaypointTrace(3731);
    ServerTraceResult result;
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(from, low, high, to, 0, 0x2010103, 0);
    if (result.startSolid) return false;
    if (result.fraction != 1) return false;
    int count = (int)(distance / 32 + 1);
    for (int i = 1; i <= count; ++i) {
        float step = i * distance / count;
        Vector3 point, probe;
        point[0] = dir[0] * step;
        point[1] = dir[1] * step;
        point[2] = dir[2] * step;
        point[0] += start[0];
        point[1] += start[1];
        point[2] += start[2];
        probe[0] = point[0] + normal[0] * 64;
        probe[1] = point[1] + normal[1] * 64;
        probe[2] = point[2] + normal[2] * 64;
        point[0] -= normal[0] * 2;
        point[1] -= normal[1] * 2;
        point[2] -= normal[2] * 2;
        RecordWaypointTrace(3747);
        result =
            g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(point, low, high, probe, 0, 0x2010103, 0);
        if (result.startSolid || !(result.contents & 0x20000000)) return false;
    }
    return true;
}

CEntity* CReferenceMap::QueryAreaAttachedEntitiesChain(float* mins, float* maxs, CEntity* parent) {
    CEntity* list[1024];
    CEntity* last = 0;
    int count = g_sServerCollisionWorld.ServerWorldQueryAreaObjects(mins, maxs, list, 1024, 2);
    for (int i = 0; i < count; ++i) {
        CEntity* ent = list[i];
        if (!ent || ent->removedOrInvalid || ent->entityType == 55) continue;
        if (parent) {
            if (ent->attachment.next == &ent->attachment) continue;
            if (ent->ServerObjectFindAttachmentParent() != parent) continue;
        } else if (ent->attachment.next != &ent->attachment)
            continue;
        if (!last) {
            last = ent;
            last->chain = 0;
        } else {
            last->chain = ent;
            last = ent;
            last->chain = 0;
        }
    }
    // The original returns the tail of the chain.
    return last;
}

static inline void GetEndpoint(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[index][2];
    } else
        CopyPoint(out, node->envPoints[index]);
}

static inline void GetXY(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];

    } else {
        out[0] = node->envPoints[index][0];
        out[1] = node->envPoints[index][1];
    }
}

static inline bool WithinXY(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit) return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit) return false;
    return x * x + y * y <= limit * limit;
}

bool CReferenceMap::CheckWaypointLinkTraversable(CWaypointNode* from, CWaypointNode* to, int cache,
                                                 int index) {
    if (!from || !to) return false;
    float low = -18, high = 18;
    if (from->poiType == 7) high = 32;
    if (to->poiType == 7) low = -32;
    Vector3 a, b;
    int i, j;
    if ((char)cache) {
        if ((i = from->reverseData[index][0]) < from->envPointCount &&
            (j = from->reverseData[index][1]) < to->envPointCount) {
            GetEndpoint(from, i, a);
            GetEndpoint(to, j, b);
            if (WithinXY(a, b, 35.2f) && a[2] - b[2] > low && a[2] - b[2] < high) return true;
        }
    }
    for (i = 0; i < from->envPointCount; ++i) {
        GetEndpoint(from, i, a);
        for (j = 0; j < to->envPointCount; ++j) {
            GetXY(to, j, b);
            if (!WithinXY(a, b, 35.2f)) continue;
            to->GetMoverWaypointZAtEndpoint(j, b);
            if (a[2] - b[2] > low && a[2] - b[2] < high) {
                if ((char)cache) {
                    from->reverseData[index][0] = i;
                    from->reverseData[index][1] = j;
                }
                return true;
            }
        }
    }
    return false;
}

bool CReferenceMap::CheckMoverWaypointLinkTraversable(CWaypointNode* from, CWaypointNode* to) {
    if (!from || !to) return false;
    char startLadder = 0;
    if (from->poiType == 7) startLadder = 1;
    char endLadder = 0;
    if (to->poiType == 7) endLadder = 1;
    if (TraceNavigationStepBetweenPoints(from->origin, to->origin, 0, startLadder, endLadder)) return true;
    Vector3 low = {-14, -14, -28}, high = {14, 14, 28}, point, origin;
    ServerTraceResult result;
    int i;
    if (to->groundObject) {
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(to->origin, low, high, to->origin, 0,
                                                                       0x103, 0);
        if (result.startSolid) goto reverse;
    }
    CopyPoint(origin, to->origin);
    for (i = 0; i < from->envPointCount; ++i) {
        GetEndpoint(from, i, point);
        if (from->groundObject) {
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(point, low, high, point, 0, 0x103, 0);
            if (result.startSolid) continue;
        }
        if (TraceNavigationStepBetweenPoints(point, origin, 0, startLadder, endLadder)) return true;
    }
reverse:
    if (from->groundObject) {
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(from->origin, low, high, from->origin,
                                                                       0, 0x103, 0);
        if (result.startSolid) return false;
    }
    CopyPoint(origin, from->origin);
    for (i = 0; i < to->envPointCount; ++i) {
        GetEndpoint(to, i, point);
        if (to->groundObject) {
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(point, low, high, point, 0, 0x103, 0);
            if (result.startSolid) continue;
        }
        if (TraceNavigationStepBetweenPoints(origin, point, 0, startLadder, endLadder)) return true;
    }
    return false;
}

void InsertSortedWaypointSearchCandidate(CWaypointNode* node, int primary, int secondary, float* origin,
                                         float padding) {
    CWaypointNode* prev;
    CWaypointNode* cur;
    // The generation lists retain their first entry. The height buckets below can replace it.
    if (node->searchGeneration == primary) {
        g_bFoundGenerationMatch = 1;
        node->candidateNext = 0;
        if (!g_pPrimaryWaypointCandidates) {
            g_pPrimaryWaypointCandidates = node;
            return;
        }
        prev = 0;
        for (cur = g_pPrimaryWaypointCandidates; cur; cur = cur->candidateNext) {
            if (cur->hops < node->hops) break;
            prev = cur;
        }
        if (cur && cur != node) node->candidateNext = cur;
        if (prev && prev != node) prev->candidateNext = node;
    } else if (node->searchGeneration == secondary) {
        g_bFoundGenerationMatch = 1;
        node->candidateNext = 0;
        if (!g_pSecondaryWaypointCandidates) {
            g_pSecondaryWaypointCandidates = node;
            return;
        }
        prev = 0;
        for (cur = g_pSecondaryWaypointCandidates; cur; cur = cur->candidateNext) {
            if (cur->hops < node->hops) break;
            prev = cur;
        }
        if (cur && cur != node) node->candidateNext = cur;
        if (prev && prev != node) prev->candidateNext = node;
    } else {
        if (node->origin[2] >= g_flWaypointMaxCandidateZ) return;
        float radius = padding + node->radius + 32;
        float dx = node->origin[0] - origin[0];
        if (fabs(dx) > radius) return;
        float dy = node->origin[1] - origin[1];
        if (fabs(dy) > radius || dx * dx + dy * dy > radius * radius) return;
        float z = node->origin[2];
        int index = (int)((z - g_flWaypointBucketBase) * g_flWaypointBucketScale);
        if (index < 0)
            index = 0;
        else if (index > 255)
            index = 255;
        node->candidateNext = 0;
        node->hops = index;
        if (!g_apWaypointHeightBuckets[index]) {
            g_apWaypointHeightBuckets[index] = node;
            return;
        }
        prev = 0;
        for (cur = g_apWaypointHeightBuckets[index]; cur; cur = cur->candidateNext) {
            if (cur->origin[2] <= z) break;
            prev = cur;
        }
        if (cur && cur != node) node->candidateNext = cur;
        if (prev) {
            if (prev != node) prev->candidateNext = node;
        } else
            g_apWaypointHeightBuckets[index] = node;
    }
}
