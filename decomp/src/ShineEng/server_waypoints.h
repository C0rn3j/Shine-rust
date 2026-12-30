#ifndef SHINE_ENGINE_SERVER_WAYPOINTS_H
#define SHINE_ENGINE_SERVER_WAYPOINTS_H

#include "shine_object.h"
#include "world_collision.h"
#include "registry.h"

struct CWaypointNode;
struct CSMovedGeomModelObject;
struct CReferenceMap;
struct CWaypointCluster;
struct CWaypointMgmFrame {
    Vector3 origin, angles;
    int state, targetCount;
    CWaypointNode* targets[4];
    int targetIds[4];
};
struct CWaypointMgmLink {
    CWaypointNode* target;
    short targetId, frameIndex;
};

struct CBotTrajectorySample {
    Vector3 position, projectedPosition, velocity;
    short candidateCount;
    CWaypointNode* candidates[10];
};

struct WaypointGridScratch {
    Vector3 position;
    int field0c, field10, field14, field18, field1c;
    unsigned char field20;
};

template<class T> struct WaypointArray {
    T* data;
    int count, capacity;
    void Clear();
};

struct CWaypointNode : CShineObject {
    int markedGeneration;
    float dropScore;
    unsigned char linkCount, frameCount, triggerCount;
    WaypointArray<CWaypointMgmLink> links;
    WaypointArray<CWaypointMgmFrame> frames;
    CWaypointNode* candidateNext;
    float landingScore;
    int navFlags;
    char field34[0x5a - 0x34];
    short groundEntityNumber;
    CEntity* triggers[4];
    float maxZOffset, minZOffset;
    Vector3 ladderDir;
    char *groundClass, *groundTarget;
    Vector3 cargoOrigin, cargoAngles;
    char fieldA0[0xd4 - 0xa0];
    CWaypointCluster* cluster;
    CEntity* groundObject;
    unsigned short number;
    unsigned char searchHops, searchDepth;
    int fieldE0, searchGeneration;
    Vector3 origin;
    float radius;
    int envPointCount;
    signed char poiType;
    unsigned char neighborCount, hasWater, hops;
    float waterLevel;
    CWaypointNode* predecessor;
    Vector3 center;
    unsigned char field114, coverOrDuel, field116[6];
    float maxLinkDistance;
    CWaypointNode* neighbors[30];
    int parentPoi;
    Vector3 averagePoi;
    Vector3 envPoints[256];
    unsigned char envFlags[256];
    float pathCost, nodeCost;
    int frontierIndex, contents;
    unsigned char linkData[30][2], reverseData[30][2], linkFlags[30];
    int backlinkCount;
    CWaypointNode* backlinks[8];
    CWaypointNode* gridNext;  // +0xf74

    int CollectWaypointsBfs(CWaypointNode**, int, int);
    void SampleWorldWaypointEnvironmentPoints(CReferenceMap*);
    void SampleObjectWaypointEnvironmentPoints(CReferenceMap*);
    int MergeDenseWaypointCluster(CReferenceMap*);
    int MergeGlobalWaypointClusters();
    void PruneWaypointEnvironmentPoints(CReferenceMap*);
    void PruneObjectWaypointsWithoutFloor();
    void PruneWorldWaypointsWithoutFloor();
    void RelaxAndRepositionObjectWaypoints(CReferenceMap*);
    void RelaxAndRepositionWorldWaypoints(CReferenceMap*);
    bool CheckPointNearWaypointNode(const float*, int);
    bool CheckPointInWaypointNode(const float*, unsigned char*);
    float ComputeWeightedDistanceToWaypoint(const float*, float);
    void PropagateSpecialWaypointFlags();
    void AddSpecialWaypointBacklink(CWaypointNode*);
    void PartitionClusterPointsByFlag4();
    void FinalizeWaypointClustersAndPoints();
    void UpdateWaypointSpecialTypeMask();
    float ComputeWaypointNodeCost();
    float ComputeWaypointDirectionAlignment(const float*);
    int FindMatchingMoverFrame(float*, float*, bool);
    void PruneIsolatedLadderEnvironmentPoints(CReferenceMap*);
    bool IsWaypointLinkAvailableAtTime(int, float);
    void RefineDenseWaypointHeight();
    void GetMoverWaypointZAtEndpoint(int, float*);
};

struct WaypointAttachment {
    int kind;
    ShineIntrusiveLink link;
    CEntity* parent;
};

struct CWaypointCluster : CShineObject {
    CWaypointCluster();
    virtual ~CWaypointCluster();
    virtual int ParseKeyValue(char*, char*);
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    int ParseWaypointClusterField(char*, char*, ShineTypedFieldDescriptor*);
    void ApplyWaypointClusterKeyValues(CSObjectParser*);
    void ResolveWaypointClusterNeighborRefs(CReferenceMap*);
    void WriteWaypointClusterToFile(_iobuf*);
    void RecomputeWaypointClusterCenter();
    void ExpandWaypointClusterGreedy();
    float EvaluateWaypointClusterRadius(CWaypointNode*);
    bool TryAddWaypointClusterMember(CWaypointNode*);
    void AveragePoints();
    void SetCargoOffset();

    int field04;
    Vector3 field08;
    int field14, field18, field1c;
    char* groundClass;
    int groundNumber;
    char* groundTarget;
    CEntity* groundObject;
    Vector3 cargoOrigin, cargoAngles, angles;
    WaypointAttachment attachment;
    char field64[10];
    short number;
    int field70;
    Vector3 origin;
    CWaypointNode* points[16];
    short pointCount, neighborCount;
    CWaypointCluster* neighbors[30];
};

// Embedded in CWorld at +0x424. The 0x511c and 0x7128 fields are used
// by the reference map builder and environment link pass respectively.
struct CReferenceMap {
    CReferenceMap();
    virtual ~CReferenceMap();
    int initMaxClients;
    EngineSlvBspCollisionFields* loadedBsp;
    char mapName[256];
    int sampleCount;
    Vector3 descentOrigin;
    CBotTrajectorySample trajectory[256];
    int environmentNodeCount;
    float mapLoadTime;
    int clusterCount;
    CWaypointCluster* clusters[2048];
    int postponedCount;
    WaypointGridScratch* scratch;
    CWaypointNode* nodes[4096];  // +0x7130
    int nodeCount;
    CWaypointNode** gridHeads;
    int gridWidth, gridHeight;
    float gridMinX, gridMinY;
    CWaypointNode* movingNodes;

    int CreateWorldEnvironmentWaypoints(CEntity*);
    int EvaluateAndPlaceWorldWaypoint(CEntity*, float, float, float, float, int);
    int AddNavigationWaypointNode(float*, CEntity**, CEntity*, int, float*);
    void LinkSingleWaypointToNearbyEntities(int);
    void BuildEnvironmentWaypointLinks(int);
    void BuildWaypointNavigationLinks(int);
    void AllocateWaypointGridScratchBuffer();
    void FreeWaypointGridScratchBuffer();
    CWaypointNode* FindNearestWaypointInGrid(const float*);
    int SymmetrizeWaypointGraphLinks();
    void RemoveUntraversableWaypointLinks(int);
    void LoadWaypointReferenceMap(char*);
    void ParseWaypointReferenceMapEntities(char*);
    int CreateObjectEnvironmentWaypoints(CEntity*);
    int EvaluateAndPlaceObjectWaypoint(CEntity*, float, float, float, float);
    void UpdateWaypointObjectObstructionLinks(int);
    void BuildObjectEnvironmentWaypointLinks(int);
    void CreateLadderWaypointsForAllBrushes();
    void CreateLadderWaypointsForBounds(float*, float*);
    void CreateTeleportAndJumpPadWaypoints();
    void LinkSpecialEntitiesToWaypoints();
    bool CheckWaypointLinkTraversable(CWaypointNode*, CWaypointNode*, int, int);
    bool CheckWaypointLineOfSightToPoint(float*, CEntity*, CWaypointNode*);
    bool IsWaypointGraphLoadedForCurrentMap();
    void ClearAllWaypointNodeLinks();
    void ClearWaypointNodesClustersAndGrid();
    void DumpWaypointGraphToFile(char*);
    void RebuildWaypointReferenceMap();
    void BuildMoverNavigationLinks(CSMovedGeomModelObject*);
    void ClearAllEntityWaypointLinks();
    void ApplyWorldspawnWaypointVars(CSObjectParser*);
    int SetWaypointVarFromString(char*, char*);
    int SetWaypointVarChecked(char*, char*, int);
    void RecalculateWaypointsOnVarChange();
    void RebuildSpecialWaypointNeighbors(CWaypointNode*);
    void RebuildWaypointSpatialGrid();
    int GetWaypointGridCellIndex(const float*);
    void WorldPosToWaypointGridCoords(const float*, float*);
};

bool ShouldRejectWaypointBoxPlacement(float*, CEntity*, float*, float*);
bool TraceNavigationStepAgainstObjects(float*, float*);

typedef char CheckWaypointTrajectory[sizeof(CBotTrajectorySample) == 80 ? 1 : -1];
typedef char CheckWaypointScratch[sizeof(WaypointGridScratch) == 36 ? 1 : -1];
typedef char CheckWaypointFrame[sizeof(CWaypointMgmFrame) == 64 ? 1 : -1];
typedef char CheckWaypointLink[sizeof(CWaypointMgmLink) == 8 ? 1 : -1];
typedef char CheckWaypointNode[sizeof(CWaypointNode) == 0xf78 ? 1 : -1];
typedef char CheckWaypointCluster[sizeof(CWaypointCluster) == 0x13c ? 1 : -1];
typedef char CheckReferenceMap[sizeof(CReferenceMap) == 0xb14c ? 1 : -1];

#endif
