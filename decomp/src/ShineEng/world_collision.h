#ifndef SHINE_ENGINE_WORLD_COLLISION_H
#define SHINE_ENGINE_WORLD_COLLISION_H

typedef float Vector3[3];

struct ShineCollisionPlane {
    Vector3 normal;
    float distance;
    unsigned char axisType, signBits, directionIndex;
};

int ClassifyBoxAgainstPlane(const float*, const float*, const ShineCollisionPlane*);
void PlaneComputeNormalSignBits(ShineCollisionPlane*);

struct ShineCollisionSurface {
    int field00;
    float texU[4], texV[4];
    unsigned flags;
    int field28;
    void* material;
};

struct ServerTraceResult {
    int allSolid, startSolid;
    float fraction, endPosition[3];
    ShineCollisionPlane plane;
    ShineCollisionSurface* surface;
    unsigned contents;
    int collisionPart;
    void* hitObject;
};

struct CEntity;
struct CCObject;
struct LeafCollisionObject;

struct ServerMoveClipWorkspace {
    Vector3 boxMins, boxMaxs;
    float *mins, *maxs;
    Vector3 offsets[8], mins2, maxs2;
    float sphereRadius;
    float *start, *end;
    ServerTraceResult trace;
    CEntity* passEntity;
    unsigned contentsMask;
};

// The server's stack-local sphere clip ends at +0xe8. The global box
// workspace also tracks whether the current sweep is a player move.
struct ServerWorldMoveClip : ServerMoveClipWorkspace {
    int isPlayerMove;
};

struct EngineInlineModel {
    void* vtable;
    char name[256];
    int index, needsLoad, loaded, type, firstNode;
    float mins[3], maxs[3], radius;
    int firstFace, faceCount;
};
typedef char CheckInlineModel[sizeof(EngineInlineModel) == 0x13c ? 1 : -1];

struct EngineInlineSubmodel {
    Vector3 mins, maxs, origin;
    float radius;
    int firstNode, field2c, firstFace, faceCount;
};

// Internal nodes use kind -1. Their children can be nodes or leaves, and
// childIndices encodes leaf i as -1 - i.
struct ShineBspNode {
    int kind, visibilityStamp, alternateStamp;
    Vector3 mins, maxs;
    ShineBspNode* parent;
    ShineCollisionPlane* plane;
    ShineBspNode* children[2];
    int childIndices[2];
};

struct BspMaterial;
struct DecalFragment;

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

struct EngineCollisionLeafKeyFields {
    int contents, visibilityStamp, alternateStamp;
    Vector3 mins, maxs;
    ShineBspNode* parent;
    int cluster, area;
    BspSurfaceRef** surfaces;
    int surfaceCount;
    short firstLeafBrush, leafBrushCount;
    int auxiliaryCount;
    LeafCollisionObject** auxiliaryElements;
};

struct ShineBspBrush {
    int contents, firstSide;
    unsigned char sideCount, checkCount;
    int soundEnvironment;
};

struct ShineBspBrushSide {
    ShineCollisionPlane* plane;
    ShineCollisionSurface* surface;
};

struct ShineBspArea {
    int floodNum, floodValid;
};

// The counts before the arrays exclude the extra slots used by the box hull.
struct EngineSlvBspCollisionFields {
    typedef unsigned* (EngineSlvBspCollisionFields::*ClusterPvs)(int);
    struct Methods {
        void (*otherMethods[28])();
        ClusterPvs clusterPvs;
    } *vtable;
    char name[256];
    int index, needsLoad, loaded, type, firstNode;
    Vector3 mins, maxs;
    float radius;
    int submodelCount;
    EngineInlineSubmodel* submodels;
    int submodelLength, submodelCapacity;
    int planeCount;
    ShineCollisionPlane* planes;
    int planeLength, planeCapacity, clusterCount;
    int leafCount;
    EngineCollisionLeafKeyFields* leaves;
    int leafLength, leafCapacity;
    int nodeCount;
    ShineBspNode* nodes;
    int nodeLength, nodeCapacity;
    unsigned char fields178[0x1a8 - 0x178];
    int leafBrushCount;
    int* leafBrushes;
    int leafBrushLength, leafBrushCapacity;
    int brushCount;
    ShineBspBrush* brushes;
    int brushLength, brushCapacity;
    int brushSideCount;
    ShineBspBrushSide* brushSides;
    int brushSideLength, brushSideCapacity;
    unsigned char fields1d8[0x200 - 0x1d8];
    int areaCount;
    ShineBspArea* areas;
    int areaLength, areaCapacity;
    struct Connections {
        int* data;
        int count, capacity;
    } connections;
    void* visData;
    void* clusterOffsets;
    unsigned char fields224[12];
    char* entityText;
};

struct CWorldCollision {
    const float* sphereCenter;
    float sphereQueryRadius;
    const float *boxMins, *boxMaxs;
    int leafCount, leafLimit, field18, field1c;
    int* leafList;
    int topNode, floodValid, pointLeafQueries;
    EngineCollisionLeafKeyFields* boxLeaf;
    ShineBspBrush* boxBrush;
    ShineCollisionPlane* boxPlanes;
    ShineCollisionSurface boxSurface;
    int isPointTrace, contentsMask;
    Vector3 start, maxs, mins, end, extents;
    int headnode;
    EngineSlvBspCollisionFields* bsp;
    int boxHeadnode;
    ServerTraceResult trace;
    ServerWorldMoveClip moveClip;
    unsigned char fatPvs[0x7ee4 - 0x1e4];
    float sphereRadius;

    CWorldCollision() : headnode(0) {}
    void RegisterMapNoAreasVariable();
    int WorldBspSubtreeIntersectsLeafMask(int, const unsigned char*);
    int WorldBspSubtreeIntersectsLeafMaskDuplicate(int, const unsigned char*);
    void WorldInitializeInlineModels(int);
    int WorldBuildAreaConnectivityMask(unsigned char*, int);
    void WorldFloodConnectedArea(int, int);
    int WorldChangeAreaConnectionState(int, int, int);
    int WorldResetAreaConnections(EngineSlvBspCollisionFields*);
    int WorldAreAreasConnected(int, int);
    int WorldGetLeafCluster(int);
    int WorldGetLeafArea(int);
    void WorldInitializeBoxHull(EngineSlvBspCollisionFields*);
    int WorldSetBoxHullBounds(const float*, const float*);
    int WorldFindPointLeafFromNode(const float*, int);
    int WorldFindPointLeaf(const float*);
    void WorldCollectBoxLeavesRecursive(int);
    int WorldCollectBoxLeavesFromNode(const float*, const float*, int*, int, int, int*);
    int WorldCollectBoxLeaves(const float*, const float*, int*, int, int*);
    void CollectBspNodesInBoxRecursive(ShineBspNode*, const float*, const float*,
                                      BspFace**, int, int*, const float*, BspMaterial**);
    void BuildClippedBrushWinding(int, Vector3 (*)[256], int, const Vector3*, const float*,
                                  int, Vector3*, int, DecalFragment*, int*, int*, const float*, const float*);
    int ProjectClippedDecalOntoWorld(int, const Vector3*, const float*, int, Vector3*, int, DecalFragment*);
    unsigned GetWorldSoundEnvironmentAtPosition(const float*, int);
    unsigned GetWorldLeafSoundEnvironment(const float*, int);
    int GetObjectSoundEnvironmentStub(const float*, int, const float*, const float*);
    unsigned WorldLeafBrushPointContents(const float*, int);
    unsigned GetWorldPointContents(const float*, int);
    int TransformPointToEntityLocalSpace(const float*, int, const float*, const float*);
    void WorldClipBoxTraceToBrush(const float*, const float*, ServerTraceResult*, ShineBspBrush*);
    void TestBoxAgainstBspBrush(const float*, const float*, const float*, ServerTraceResult*, ShineBspBrush*);
    void WorldTraceLeafBrushesAndCollisionObjects(int);
    void WorldTestLeafBrushesAndCollisionObjects(int);
    void TraceBspNodeRecursive(int, float, float, const float*, const float*);
    ServerTraceResult TraceWorldAndObjectSweep(const float*, const float*, const float*, const float*, int, unsigned);
    ServerTraceResult TraceTransformedBoxAgainstWorld(const float*, const float*, const float*, const float*,
                                                    int, unsigned, const float*, const float*, CCObject*);
    void PrepareSweptBoxTraceBounds(const float*, const float*, const float*, const float*);
    void ComputeSweptBoxBounds(const float*, const float*, const float*, const float*);
    void WorldCollectViewLeafClusters(const float*);
    void ClipSphereTraceToBrush(float, const float*, const float*, ServerTraceResult*, ShineBspBrush*);
    void TraceSphereAgainstLeafBrushes(int);
    void TraceSphereBspNodeRecursive(int, float, float, const float*, const float*);
    ServerTraceResult TraceSphereAgainstWorld(const float*, const float*, float, int, unsigned);
    void FindFirstSplitBspNodeForSphere(int);
    int WorldCollectSphereLeavesFromNode(const float*, float, int*, int, int, int*);
    void TestSphereAgainstBspBrush(float, const float*, ServerTraceResult*, ShineBspBrush*);
    void TestSphereAgainstLeafBrushes(int);
    void ExpandTraceBoundsByExtents(const float*, float, const float*, float*, float*);
    bool ExtractBrushSideBoundsForContent(float*, float*, ShineBspBrush*);
    void RebuildWorldAreaPortalConnections();
};

extern CWorldCollision g_worldCollision;

typedef char CheckWorldCollision[sizeof(CWorldCollision) == 0x7ee8 ? 1 : -1];
typedef char CheckWorldBsp[sizeof(EngineSlvBspCollisionFields) == 0x234 ? 1 : -1];
typedef char CheckWorldNode[sizeof(ShineBspNode) == 60 ? 1 : -1];
typedef char CheckWorldLeaf[sizeof(EngineCollisionLeafKeyFields) == 68 ? 1 : -1];
typedef char CheckWorldPlane[sizeof(ShineCollisionPlane) == 20 ? 1 : -1];
typedef char CheckWorldSubmodel[sizeof(EngineInlineSubmodel) == 56 ? 1 : -1];
typedef char CheckWorldBrush[sizeof(ShineBspBrush) == 16 ? 1 : -1];
typedef char CheckWorldSurface[sizeof(ShineCollisionSurface) == 48 ? 1 : -1];
typedef char CheckTraceResult[sizeof(ServerTraceResult) == 0x3c ? 1 : -1];
typedef char CheckMoveClip[sizeof(ServerMoveClipWorkspace) == 0xe8 ? 1 : -1];
typedef char CheckWorldMoveClip[sizeof(ServerWorldMoveClip) == 0xec ? 1 : -1];

#endif
