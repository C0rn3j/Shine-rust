#include "../ShineMap/bsp.h"

extern "C" {

extern void __cdecl FreeWinding(MapWinding* w);
extern void __cdecl FreeCompilerMemory(void* ptr);
extern void __cdecl AbortCompiler(const char* format, ...);
extern void __cdecl PrintVerboseMessage(const char* format, ...);
extern void __cdecl PrintCompilerWarning(const char* format, ...);
extern void* __cdecl AllocateCompilerMemory(int size);

extern int g_nWorkerThreads;
extern int g_nActivePortals;
extern int g_nFloodedLeaves;
extern int g_nBspAreas;
extern int g_nOutsideLeaves;
extern int g_nSolidLeaves;
extern int g_nInsideLeaves;

BspBuildTree* __cdecl AllocateBspTree() {
    BspBuildTree* tree = (BspBuildTree*)AllocateCompilerMemory(sizeof(BspBuildTree));
    tree->aMins[0] = tree->aMins[1] = tree->aMins[2] = 99999;
    tree->aMaxs[0] = tree->aMaxs[1] = tree->aMaxs[2] = -99999;
    return tree;
}

// v50 0x00430800, v51 0x004327a0
void __cdecl FreeBspPortal(BspBuildPortal* portal) {
    if (portal->pWinding) {
        FreeWinding(portal->pWinding);
    }
    if (g_nWorkerThreads == 1) {
        g_nActivePortals--;
    }
    FreeCompilerMemory(portal);
}

// v50 0x00430830, v51 0x004327d0
int __cdecl CanFloodThroughPortal(BspBuildPortal* portal) {
    if (!portal->pSplitNode) {
        return 0;
    }
    if (portal->nodes[0]->nPlaneIndex != -1 || portal->nodes[1]->nPlaneIndex != -1) {
        AbortCompiler("Portal_ObjectFlood: not a leaf");
    }
    if (portal->nodes[0]->nOpaque || portal->nodes[1]->nOpaque) {
        return 0;
    }
    return 1;
}

// v50 0x00430880, v51 0x00432820
void __cdecl RemovePortalFromNode(BspBuildPortal* portal, BspBuildNode* node) {
    BspBuildPortal** link = &node->pPortals;
    for (;;) {
        BspBuildPortal* current = *link;
        if (!current) {
            AbortCompiler("RemovePortalFromNode: portal not in leaf");
        }
        if (current == portal) {
            break;
        }
        if (current->nodes[0] == node) {
            link = &current->next[0];
        } else if (current->nodes[1] == node) {
            link = &current->next[1];
        } else {
            AbortCompiler("RemovePortalFromNode: portal not bounding leaf");
        }
    }
    if (portal->nodes[0] == node) {
        *link = portal->next[0];
        portal->nodes[0] = 0;
    } else if (portal->nodes[1] == node) {
        *link = portal->next[1];
        portal->nodes[1] = 0;
    }
}

// v50 0x004313b0, v51 0x004332d0
void __cdecl FloodConnectedLeaves(BspBuildNode* node, int depth) {
    if (node->nFloodDepth || node->nOpaque) {
        return;
    }
    g_nFloodedLeaves++;
    node->nFloodDepth = depth;
    int side;
    for (BspBuildPortal* portal = node->pPortals; portal; portal = portal->next[side]) {
        side = portal->nodes[1] == node;
        FloodConnectedLeaves(portal->nodes[!side], depth + 1);
    }
}

// v50 0x00431640, v51 0x00433560
void __cdecl FloodAreaNodeRecursive(BspBuildNode* node) {
    if (node->nAreaportal) {
        MapBrush* brush = node->pBrushes->pOriginalBrush;
        if (brush->aPortalAreas[0] == g_nBspAreas || brush->aPortalAreas[1] == g_nBspAreas)
            return;
        if (brush->aPortalAreas[1] != -1) {
            PrintCompilerWarning("WARNING: areaportal brush %i touches > 2 areas\n", brush->nBrushIndex);
            return;
        }
        if (node->nArea == -1)
            node->nArea = g_nBspAreas;
        if (brush->aPortalAreas[0] != -1)
            brush->aPortalAreas[1] = g_nBspAreas;
        else
            brush->aPortalAreas[0] = g_nBspAreas;
        return;
    }

    if (node->nArea != -1 || node->nCluster == -1)
        return;
    node->nArea = g_nBspAreas;
    int side;
    for (BspBuildPortal* portal = node->pPortals; portal; portal = portal->next[side]) {
        side = portal->nodes[1] == node;
        if (CanFloodThroughPortal(portal))
            FloodAreaNodeRecursive(portal->nodes[!side]);
    }
}

// v50 0x00431730, v51 0x00433650
void __cdecl FindAndFloodAreasRecursive(BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        FindAndFloodAreasRecursive(node->pFront);
        FindAndFloodAreasRecursive(node->pBack);
        return;
    }
    if (!node->nOpaque && !node->nAreaportal && node->nArea == -1) {
        FloodAreaNodeRecursive(node);
        g_nBspAreas++;
    }
}

// v50 0x00431780, v51 0x004336a0
void __cdecl FloodBspAreas(BspBuildTree* tree) {
    PrintVerboseMessage("----- FloodAreas -----\n");
    FindAndFloodAreasRecursive(tree->pRoot);
    PrintVerboseMessage("%5i areas\n", g_nBspAreas);
}

// v50 0x004317f0, v51 0x00433710
void __cdecl FillOutsideNodesRecursive(BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        FillOutsideNodesRecursive(node->pFront);
        FillOutsideNodesRecursive(node->pBack);
        return;
    }
    if (!node->nFloodDepth) {
        if (!node->nOpaque) {
            g_nOutsideLeaves++;
            node->nOpaque = 1;
        } else {
            g_nSolidLeaves++;
        }
    } else {
        g_nInsideLeaves++;
    }
}

void FillOutsideTree(BspBuildNode* headNode) {
    g_nOutsideLeaves = 0;
    g_nInsideLeaves = 0;
    g_nSolidLeaves = 0;
    PrintVerboseMessage("----- FillOutside -----\n");
    FillOutsideNodesRecursive(headNode);
    PrintVerboseMessage("%5i solid leafs\n", g_nSolidLeaves);
    PrintVerboseMessage("%5i leafs filled\n", g_nOutsideLeaves);
    PrintVerboseMessage("%5i inside leafs\n", g_nInsideLeaves);
}

}
