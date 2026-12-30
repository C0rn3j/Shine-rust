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

struct BspSurfaceRef;
struct BspFace;
struct BspMaterial;

struct EngineCollisionLeafKeyFields {
    int contents, visibilityStamp, alternateStamp;
    Vector3 mins, maxs;
    ShineBspNode* parent;
    int cluster, area;
    BspSurfaceRef** surfaces;
    int surfaceCount;
    short firstLeafBrush, leafBrushCount;
    int auxiliaryCount;
    void* auxiliaryElements;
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
    void* vtable;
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
    float* sphereCenter;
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
    unsigned char traceAndMoveClip[0x1e4 - 0xbc];
    unsigned char fatPvs[0x7ee4 - 0x1e4];
    float sphereRadius;

    CWorldCollision() : headnode(0) {}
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

#endif
