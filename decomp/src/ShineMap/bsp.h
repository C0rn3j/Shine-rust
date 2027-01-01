#ifndef SHINEMAP_BSP_H
#define SHINEMAP_BSP_H

#include "shinemap_types.h"

struct BspBuildPortal;
#ifdef SHINEMAP_V51
typedef MapBrush51 MapBrush;
#else
typedef MapBrush50 MapBrush;
#endif

struct MapObject {
    float aOrigin[3];
    MapBrush* pBrushes;
    void* pPatches;
    void* pProperties;
    int nFirstDrawSurface;
};

struct BspBuildNode {
    int nPlaneIndex;
    BspBuildNode* pParent;
    float aMins[3];
    float aMaxs[3];
    MapBrush* pVolume;
    int nField24;
    BspBuildNode* pFront;
    BspBuildNode* pBack;
#ifdef SHINEMAP_V51
    // v51 reorders the leaf fields (see 0x004332d0 and 0x00433650).
    int nHint;
    int nTinyPortalCount;
    float aFirstTinyPortalPoint[3];
    int nAreaportal;
    MapBrush* pBrushes;
    int nOpaque;
    void* pSurfaceList;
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
    void* pSurfaceList;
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
    unsigned char aField30[8];
};

// AllocateBspTree: v50 0x0042bc30 (112 bytes), v51 0x0042d1f0 (132 bytes).
struct BspBuildTree {
    BspBuildNode* pRoot;
    BspBuildNode outside;
    float aMins[3];
    float aMaxs[3];
};

#ifdef SHINEMAP_V51
typedef char _check_BspBuildTree_size[sizeof(BspBuildTree) == 132 ? 1 : -1];
#else
typedef char _check_BspBuildTree_size[sizeof(BspBuildTree) == 112 ? 1 : -1];
#endif

#endif
