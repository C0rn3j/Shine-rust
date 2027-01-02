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
    WaypointArray() { data = 0; count = capacity = 0; }
    ~WaypointArray();
    void Clear();
    void Add(T);
};

struct WaypointAttachment {
    int kind;
    ShineIntrusiveLink link;
    CEntity* parent;
};

struct CNavPathState;

struct CWaypointNode : CShineObject {
    int markedGeneration;
    float dropScore;
    unsigned char linkCount, frameCount, triggerCount;
    WaypointArray<CWaypointMgmLink> links;
    WaypointArray<CWaypointMgmFrame> frames;
    CWaypointNode* candidateNext;
    float landingScore;
    signed char navFlags;
    short triggerNumber0;
    char *triggerClass0, *triggerTarget0, *triggerClass1;
    short triggerNumber1, triggerNumber2;
    char *triggerTarget1, *triggerClass2, *triggerTarget2, *triggerClass3, *triggerTarget3;
    short triggerNumber3;
    short groundEntityNumber;
    CEntity* triggers[4];
    float maxZOffset, minZOffset;
    Vector3 ladderDir;
    char *groundClass, *groundTarget;
    Vector3 cargoOrigin, cargoAngles;
    Vector3 angles;
    WaypointAttachment attachment;
    char fieldBC[0xd4 - 0xbc];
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
    unsigned char field114;
    signed char coverOrDuel;
    int field118;
    float maxLinkDistance;
    CWaypointNode* neighbors[30];
    CWaypointNode* parentPoi;
    Vector3 averagePoi;
    Vector3 envPoints[256];
    unsigned char envFlags[256];
    float pathCost, nodeCost;
    int frontierIndex, contents;
    unsigned char linkData[30][2], reverseData[30][2], linkFlags[30];
    int backlinkCount;
    CWaypointNode* backlinks[8];
    CWaypointNode* gridNext;  // +0xf74

    CWaypointNode();
    explicit CWaypointNode(const float*);
    virtual ~CWaypointNode();
    virtual int ParseKeyValue(char*, char*);
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    int ParseWaypointNodeField(char*, char*, ShineTypedFieldDescriptor*);
    void WriteWaypointNodeDebugToFile(_iobuf*, char);
    void FixupWaypointNodeReferences(CReferenceMap*);
    void MarkBlockedWaypointEnvPoints();
    void ComputeWaypointEnvironmentBounds();
    void ApplyWaypointNodeKeyValues(CSObjectParser*);
    bool CheckPointNearWaypointCluster(float*, float);
    bool CheckWorldWaypointClusterMergeable(float*, CReferenceMap*);
    bool CheckObjectWaypointClusterMergeable(float*);
    bool ReconstructWaypointPathDescriptors(CNavPathState*);
    unsigned CountActiveWaypointOutgoingLinks();
    int CollectReachableWaypointsBFS(CWaypointNode**, int, int);
    int SearchReachableWaypointGraph(int, CWaypointNode**, int);
    bool ReconstructReachableWaypointPath(CNavPathState*);
    int FindValidWorldWaypointOffset(float*);
    void SampleLadderWaypointEnvironmentPoints(CReferenceMap*);
    int CollectWaypointsBfs(CWaypointNode**, int, int);
    int SampleWorldWaypointEnvironmentPoints(CReferenceMap*);
    int SampleObjectWaypointEnvironmentPoints(CReferenceMap*);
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
    char field64[4];
    int searchGeneration;
    char field6c[2];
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
    CEntity* QueryAreaAttachedEntitiesChain(float*, float*, CEntity*);

    int CreateWorldEnvironmentWaypoints(CEntity*);
    int EvaluateAndPlaceWorldWaypoint(CEntity*, float, float, float, float, int);
    int AddNavigationWaypointNode(float*, CEntity**, CEntity*, int, float*);
    void LinkSingleWaypointToNearbyEntities(int);
    void BuildEnvironmentWaypointLinks(int);
    void BuildWaypointNavigationLinks(int);
    void LinkDenseEnvironmentWaypoints();
    void BuildWaypointClustersAndAdjacency(int);
    void CreateItemPickupWaypoints();
    void AllocateWaypointGridScratchBuffer();
    void FreeWaypointGridScratchBuffer();
    CWaypointNode* FindNearestWaypointInGrid(const float*);
    CWaypointNode* FindBestWaypointAlongDirection(float*, float*, CEntity*, int, int);
    CWaypointNode* SearchIdealWaypointGraph(float*, CWaypointNode*, CEntity*, unsigned char*, char);
    void ScanNearbyNavigationTargets(float*, float*, CEntity*);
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
    void PlaceLadderWaypointColumn(float*, float*, float*, float, float);
    bool CheckMoverWaypointLinkTraversable(CWaypointNode*, CWaypointNode*);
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
bool TraceNavigationStepAndSlope(float*, float*, float*);

// Group the layout checks to keep VC6's numbered temporaries stable in
// other units that include this header through server_trace.h.
typedef char CheckWaypointRecords[
    sizeof(CBotTrajectorySample) == 80 && sizeof(WaypointGridScratch) == 36 &&
    sizeof(CWaypointMgmFrame) == 64 && sizeof(CWaypointMgmLink) == 8 ? 1 : -1];
typedef char CheckWaypointGraph[
    sizeof(CWaypointNode) == 0xf78 && sizeof(CWaypointCluster) == 0x13c &&
    sizeof(CReferenceMap) == 0xb14c ? 1 : -1];

#endif
