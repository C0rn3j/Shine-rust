#include "../ShineMap/bsp.h"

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

extern "C" {
extern void* memset(void*, int, unsigned int);
extern void* AllocateCompilerMemory(int size);
extern void FreeCompilerMemory(void* ptr);
extern MapWinding* CopyWinding(MapWinding* winding);
extern void FreeMapBrushList(MapBrush* brushes);
extern void FreeMapBrush(MapBrush* brush);
extern void RemovePortalFromNode(BspBuildPortal* portal, BspBuildNode* node);
extern void FreeBspPortal(BspBuildPortal* portal);
extern int CanFloodThroughPortal(BspBuildPortal* portal);
extern void PrintVerboseMessage(const char* format, ...);
extern int g_nVisClusters, g_nVisPortals, g_nSolidFaces;

static inline BspSplitFace* CollectFaces(MapBrush* brush, int clipped) {
    BspSplitFace* list = 0;
    for (; brush; brush = brush->pNext) {
        if (brush->nDetail) continue;
        for (int i = 0; i < brush->nSideCount; i++) {
            BspSplitFace::Side* side = &brush->pSides[i];
            if (!(clipped ? side->pVisibleWinding : side->pWinding)) continue;
            BspSplitFace* face = (BspSplitFace*)AllocateCompilerMemory(sizeof(BspSplitFace));
            face->pWinding = CopyWinding(clipped ? side->pVisibleWinding : side->pWinding);
            face->pNext = list;
            face->nPlaneIndex = side->nPlaneIndex & ~1;
#ifdef SHINEMAP_V51
            if (side->dwSurfaceFlags & 0x20) {
                face->nPriority = 1000;
                face->nHint = 1;
            } else if (side->dwSurfaceFlags & 0x100) {
                face->nHint = 2;
            }
#else
            if (side->dwSurfaceFlags & 0x20) face->nPriority = 100000;
            else if (side->dwSurfaceFlags & 0x100) face->nPriority = 1000;
#endif
            list = face;
        }
    }
    return list;
}

#ifdef SHINEMAP_V51
BspSplitFace* CollectStructuralDrawFaces(MapBrush* brush) { return CollectFaces(brush, 0); }
BspSplitFace* CollectStructuralFaces(MapBrush* brush) { return CollectFaces(brush, 1); }
BspBuildNode* AllocInlineSurfaceNode() {
#else
BspSplitFace* CollectStructuralFaces(MapBrush* brush) { return CollectFaces(brush, 0); }
BspSplitFace* CollectClippedFaces(MapBrush* brush) {
    BspSplitFace* list = 0;
    for (; brush; brush = brush->pNext) {
        if (brush->nDetail) continue;
        for (int i = 0; i < brush->nSideCount; i++) {
            BspSplitFace::Side* side = &brush->pSides[i];
            if (!side->pVisibleWinding) continue;
            BspSplitFace* face = (BspSplitFace*)AllocateCompilerMemory(sizeof(BspSplitFace));
            face->pWinding = CopyWinding(side->pVisibleWinding);
            face->pNext = list;
            face->nPlaneIndex = side->nPlaneIndex & ~1;
            list = face;
        }
    }
    return list;
}
BspBuildNode* AllocateBspNode() {
#endif
    BspBuildNode* node = (BspBuildNode*)AllocateCompilerMemory(sizeof(BspBuildNode));
    memset(node, 0, sizeof(BspBuildNode));
    return node;
}

void NumberBspClustersRecursive(BspBuildNode* node) {
    while (node->nPlaneIndex != -1) {
        node->nCluster = -99;
        NumberBspClustersRecursive(node->pFront);
        node = node->pBack;
    }
    node->nArea = -1;
    if (node->nOpaque) {
        node->nCluster = -1;
        return;
    }
    node->nCluster = g_nVisClusters++;
    BspBuildPortal* portal = node->pPortals;
    while (portal) {
        if (portal->nodes[0] == node) {
            if (CanFloodThroughPortal(portal)) g_nVisPortals++;
#ifdef SHINEMAP_V51
            else g_nSolidFaces++;
#endif
            portal = portal->next[0];
        } else {
#ifdef SHINEMAP_V51
            if (!CanFloodThroughPortal(portal)) g_nSolidFaces++;
#endif
            portal = portal->next[1];
        }
    }
}

#ifdef SHINEMAP_V51
void MakeVisClusters(BspBuildTree* tree) {
    g_nVisPortals = 0;
    g_nVisClusters = 0;
    g_nSolidFaces = 0;
    PrintVerboseMessage("----- Make Clusters -----\n");
#else
void NumberBspClusters(BspBuildTree* tree) {
    g_nVisPortals = 0;
    g_nVisClusters = 0;
    PrintVerboseMessage("----- NumberClusters -----\n");
#endif
    NumberBspClustersRecursive(tree->pRoot);
    PrintVerboseMessage("%5i visclusters\n", g_nVisClusters);
    PrintVerboseMessage("%5i visportals\n", g_nVisPortals);
#ifdef SHINEMAP_V51
    PrintVerboseMessage("%5i solidfaces\n", g_nSolidFaces);
#endif
}

void FreeSubtreePortals(BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        FreeSubtreePortals(node->pFront);
        FreeSubtreePortals(node->pBack);
    }
    BspBuildPortal* next;
    for (BspBuildPortal* portal = node->pPortals; portal; portal = next) {
        int side = portal->nodes[1] == node;
        next = portal->next[side];
        RemovePortalFromNode(portal, portal->nodes[!side]);
        FreeBspPortal(portal);
    }
    node->pPortals = 0;
}

void FreeSubtreeNodes(BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        FreeSubtreeNodes(node->pFront);
        FreeSubtreeNodes(node->pBack);
    }
    FreeMapBrushList(node->pBrushes);
    if (node->pVolume) FreeMapBrush(node->pVolume);
    FreeCompilerMemory(node);
}

void FreeBspTree(BspBuildTree* tree) {
    FreeSubtreePortals(tree->pRoot);
    FreeSubtreeNodes(tree->pRoot);
    FreeCompilerMemory(tree);
}
}
