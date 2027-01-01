#ifndef SHINEMAP_BSP_H
#define SHINEMAP_BSP_H

#include "shinemap_types.h"

struct BspBuildPortal;
struct BspSurfaceRef {
    BspSurfaceRef* next;
    int index;
};
#ifdef SHINEMAP_V51
typedef MapBrush51 MapBrush;
#else
typedef MapBrush50 MapBrush;
#endif

struct BspSplitFace {
    BspSplitFace* pNext;
    int nPlaneIndex;
    int nPriority;
#ifdef SHINEMAP_V51
    int nHint;
    typedef MapBrushSide51 Side;
#else
    typedef MapBrushSide50 Side;
#endif
    int nChecked;
    MapWinding* pWinding;
};

struct MapKeyValue {
    MapKeyValue* pNext;
    char* pKey;
    char* pValue;
};

struct MapObject {
    float aOrigin[3];
    MapBrush* pBrushes;
    void* pPatches;
    MapKeyValue* pProperties;
    int nFirstDrawSurface;
};

struct BspBuildNode {
    int nPlaneIndex;
    BspBuildNode* pParent;
    float aMins[3];
    float aMaxs[3];
    MapBrush* pVolume;
    int nField24;
    union {
        struct { BspBuildNode* pFront; BspBuildNode* pBack; };
        BspBuildNode* children[2];
    };
#ifdef SHINEMAP_V51
    // v51 reorders the leaf fields (see 0x004332d0 and 0x00433650).
    int nHint;
    int nTinyPortalCount;
    float aFirstTinyPortalPoint[3];
    int nAreaportal;
    MapBrush* pBrushes;
    int nOpaque;
    BspSurfaceRef* pSurfaceList;
    int nFloodDepth;
    void* pOccupant;
    int nCluster;
    int nArea;
#else
    int nOpaque;
    int nAreaportal;
    int nCluster;
    int nArea;
    MapBrush* pBrushes;
    BspSurfaceRef* pSurfaceList;
    int nFloodDepth;
    void* pOccupant;
#endif
    BspBuildPortal* pPortals;
};

struct BspBuildPortal {
    MapPlane plane;
    BspBuildNode* pSplitNode;
    BspBuildNode* nodes[2];
    BspBuildPortal* next[2];
    MapWinding* pWinding;
#ifdef SHINEMAP_V51
    int nHint;
#endif
    unsigned char reserved[8];
};

// AllocateBspTree: v50 0x0042bc30 (112 bytes), v51 0x0042d1f0 (132 bytes).
struct BspBuildTree {
    BspBuildNode* pRoot;
    BspBuildNode outside;
    float aMins[3];
    float aMaxs[3];
};

extern "C" void* AllocateCompilerMemory(int size);
extern "C" {
extern MapPlane g_aMapPlanes[];
extern float g_vecOrigin[3];
MapWinding* CreateBasePlaneWinding(float* normal, float dist);
void ClipWindingInPlace(MapWinding** winding, float* normal, float dist, float epsilon);
MapWinding* BuildBaseNodePortalWinding(BspBuildNode* node);
}

static inline void ReverseNormal(float* out, float* normal) {
    out[0] = g_vecOrigin[0] - normal[0];
    out[1] = g_vecOrigin[1] - normal[1];
    out[2] = g_vecOrigin[2] - normal[2];
}

static inline BspBuildTree* NewBspTree() {
    BspBuildTree* tree = (BspBuildTree*)AllocateCompilerMemory(sizeof(BspBuildTree));
    float* mins = tree->aMins;
    mins[0] = mins[1] = mins[2] = 99999;
    tree->aMaxs[0] = tree->aMaxs[1] = tree->aMaxs[2] = -99999;
    return tree;
}

#ifdef SHINEMAP_V51
typedef char _check_BspBuildPortal_size[sizeof(BspBuildPortal) == 60 ? 1 : -1];
typedef char _check_BspBuildTree_size[sizeof(BspBuildTree) == 132 ? 1 : -1];
#else
typedef char _check_BspBuildPortal_size[sizeof(BspBuildPortal) == 56 ? 1 : -1];
typedef char _check_BspBuildTree_size[sizeof(BspBuildTree) == 112 ? 1 : -1];
#endif

#endif
