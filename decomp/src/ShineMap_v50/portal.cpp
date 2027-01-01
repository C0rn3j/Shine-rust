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
extern int g_nPeakPortals, g_nTinyPortals;
extern int g_nMapObjects;
extern MapObject g_aMapObjects[];
extern void GetObjectVector(MapObject* object, const char* key, float* out);
extern char* GetObjectString(MapObject* object, const char* key);
extern int CompareStringsIgnoreCase(const char*, const char*);
extern double fabs(double);
#pragma intrinsic(fabs)
extern void* memset(void*, int, unsigned);
extern int CheckWindingTiny(MapWinding* winding);
extern void SplitWindingByPlane(MapWinding* w, float* normal, float dist, float epsilon,
                                MapWinding** outFront, MapWinding** outBack);

BspBuildTree* __cdecl AllocateBspTree() {
    return NewBspTree();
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

static inline BspBuildPortal* NewPortal() {
    if (g_nWorkerThreads == 1) g_nActivePortals++;
    if (g_nActivePortals > g_nPeakPortals) g_nPeakPortals = g_nActivePortals;
    BspBuildPortal* portal = (BspBuildPortal*)AllocateCompilerMemory(sizeof(BspBuildPortal));
    // v51 clears the allocation in AllocateCompilerMemory (0x0046a220).
#ifndef SHINEMAP_V51
    memset(portal, 0, sizeof(BspBuildPortal));
#endif
    return portal;
}

static inline void LinkPortal(BspBuildPortal* portal, BspBuildNode* front, BspBuildNode* back) {
    if (portal->nodes[0] || portal->nodes[1])
        AbortCompiler("AddPortalToNode: allready included");
    portal->nodes[0] = front;
    portal->next[0] = front->pPortals;
    front->pPortals = portal;
    portal->nodes[1] = back;
    portal->next[1] = back->pPortals;
    back->pPortals = portal;
}

// v50 0x00430900, v51 0x004328a0
void BuildBoundaryPortals(BspBuildTree* tree) {
    BspBuildNode* root = tree->pRoot;
    float bounds[2][3];
    BspBuildPortal* portals[6];
    MapPlane planes[6];
    for (int i = 0; i < 3; i++) {
        bounds[0][i] = tree->aMins[i] - 8;
        bounds[1][i] = tree->aMaxs[i] + 8;
        if (bounds[1][i] <= bounds[0][i]) AbortCompiler("Backwards tree volume\n");
    }
    BspBuildNode* outside = &tree->outside;
    tree->outside.nPlaneIndex = -1;
    tree->outside.pBrushes = 0;
    tree->outside.pPortals = 0;
    tree->outside.nField24 = 0;
    for (i = 0; i < 3; i++) {
        for (int j = 0; j < 2; j++) {
            int n = j * 3 + i;
            BspBuildPortal* portal = NewPortal();
            portals[n] = portal;
            MapPlane* plane = &planes[n];
            memset(plane, 0, sizeof(MapPlane));
            if (j) {
                plane->aNormal[i] = -1;
                plane->flDistance = -bounds[j][i];
            } else {
                plane->aNormal[i] = 1;
                plane->flDistance = bounds[0][i];
            }
            portal->plane = *plane;
            portal->pWinding = CreateBasePlaneWinding(plane->aNormal, plane->flDistance);
            LinkPortal(portal, root, outside);
        }
    }
    for (i = 0; i < 6; i++)
        for (int j = 0; j < 6; j++)
            if (j != i)
                ClipWindingInPlace(&portals[i]->pWinding, planes[j].aNormal, planes[j].flDistance, 0.1f);
}

static inline void CopyNormal(float* out, float* normal) {
    out[0] = normal[0];
    out[1] = normal[1];
    out[2] = normal[2];
}

// v50 0x00430b80, v51 0x00432b10
void CreateNodeSplitPortal(BspBuildNode* node) {
    float normal[3], dist;
    MapWinding* w = BuildBaseNodePortalWinding(node);
    int side;
    for (BspBuildPortal* p = node->pPortals; p; p = p->next[side]) {
        if (!w) return;
        if (p->nodes[0] == node) {
            side = 0;
            CopyNormal(normal, p->plane.aNormal);
            dist = p->plane.flDistance;
        } else if (p->nodes[1] == node) {
            side = 1;
            ReverseNormal(normal, p->plane.aNormal);
            dist = -p->plane.flDistance;
        } else {
            AbortCompiler("CutNodePortals_r: mislinked portal");
        }
        ClipWindingInPlace(&w, normal, dist, 0.1f);
    }
    if (!w) return;
    if (CheckWindingTiny(w)) {
        g_nTinyPortals++;
        FreeWinding(w);
        return;
    }
    BspBuildPortal* portal = NewPortal();
    portal->plane = g_aMapPlanes[node->nPlaneIndex];
    portal->pSplitNode = node;
    portal->pWinding = w;
#ifdef SHINEMAP_V51
    portal->nHint = node->nHint;
#endif
    LinkPortal(portal, node->pFront, node->pBack);
}

#ifdef SHINEMAP_V51
#define RECORD_TINY_PORTAL(child, winding) do { \
    if (!(child)->nTinyPortalCount) { \
        (child)->aFirstTinyPortalPoint[0] = (winding)->p[0][0]; \
        (child)->aFirstTinyPortalPoint[1] = (winding)->p[0][1]; \
        (child)->aFirstTinyPortalPoint[2] = (winding)->p[0][2]; \
    } \
    (child)->nTinyPortalCount++; \
} while (0)
#endif

// v50 0x00430d20, v51 0x00432cb0
void SplitNodePortals(BspBuildNode* node) {
    MapPlane* plane = &g_aMapPlanes[node->nPlaneIndex];
    BspBuildNode* front = node->pFront;
    BspBuildNode* back = node->pBack;
    BspBuildPortal* next;
    int side;
    MapWinding *fw, *bw;
    for (BspBuildPortal* p = node->pPortals; p; p = next) {
        if (p->nodes[0] == node) side = 0;
        else if (p->nodes[1] == node) side = 1;
        else AbortCompiler("CutNodePortals_r: mislinked portal");

        next = p->next[side];
        BspBuildNode* other = p->nodes[!side];
        RemovePortalFromNode(p, p->nodes[0]);
        RemovePortalFromNode(p, p->nodes[1]);
        SplitWindingByPlane(p->pWinding, plane->aNormal, plane->flDistance, 0.001f, &fw, &bw);
        if (fw && CheckWindingTiny(fw)) {
#ifdef SHINEMAP_V51
            RECORD_TINY_PORTAL(front, fw);
            RECORD_TINY_PORTAL(other, fw);
#endif
            FreeWinding(fw);
            fw = 0;
            g_nTinyPortals++;
        }
        if (bw && CheckWindingTiny(bw)) {
#ifdef SHINEMAP_V51
            RECORD_TINY_PORTAL(back, bw);
            RECORD_TINY_PORTAL(other, bw);
#endif
            FreeWinding(bw);
            bw = 0;
            g_nTinyPortals++;
        }

        // A one-sided split keeps the original winding.
        if (!fw) {
            if (!bw) continue;
            FreeWinding(bw);
            if (!side) LinkPortal(p, back, other);
            else LinkPortal(p, other, back);
            continue;
        }
        if (!bw) {
            FreeWinding(fw);
            if (!side) LinkPortal(p, front, other);
            else LinkPortal(p, other, front);
            continue;
        }

        BspBuildPortal* split = NewPortal();
        *split = *p;
        split->pWinding = bw;
        FreeWinding(p->pWinding);
        p->pWinding = fw;
        if (!side) {
            LinkPortal(p, front, other);
            LinkPortal(split, back, other);
        } else {
            LinkPortal(p, other, front);
            LinkPortal(split, other, back);
        }
    }
    node->pPortals = 0;
}
#undef RECORD_TINY_PORTAL

static inline void AddPortalPoint(float* point, float* mins, float* maxs) {
    for (int i = 0; i < 3; i++) {
        float value = point[i];
        if (value < mins[i]) mins[i] = value;
        if (value > maxs[i]) maxs[i] = value;
    }
}

static inline void ClearNodeBounds(float* mins, float* maxs) {
    mins[0] = mins[1] = mins[2] = 99999;
    maxs[0] = maxs[1] = maxs[2] = -99999;
}

// v50 0x004310d0, v51 0x00433100. Only v50 inlines the root visit.
#ifndef SHINEMAP_V51
__forceinline
#endif
void PortalizeSubtree(BspBuildNode* node) {
    float* mins = node->aMins;
    float* maxs = node->aMaxs;
    ClearNodeBounds(mins, maxs);
    int side;
    for (BspBuildPortal* p = node->pPortals; p; p = p->next[side]) {
        side = p->nodes[1] == node;
        for (int i = 0; i < p->pWinding->numpoints; i++)
            AddPortalPoint(p->pWinding->p[i], mins, maxs);
    }
    if (node->aMins[0] >= node->aMaxs[0]) {
        PrintCompilerWarning("WARNING: node without a volume\n");
#ifdef SHINEMAP_V51
        PrintCompilerWarning("WARNING: node has %d tiny portals\n", node->nTinyPortalCount);
        PrintCompilerWarning("WARNING: node reference point (%1.2f %1.2f %1.2f)\n\n",
                             node->aFirstTinyPortalPoint[0], node->aFirstTinyPortalPoint[1],
                             node->aFirstTinyPortalPoint[2]);
#endif
    }
    for (int i = 0; i < 3; i++) {
        if (node->aMins[i] < -32768 || node->aMaxs[i] > 32768) {
            PrintCompilerWarning("WARNING: node with unbounded volume\n");
            break;
        }
    }
    if (node->nPlaneIndex == -1) return;
    CreateNodeSplitPortal(node);
    SplitNodePortals(node);
    PortalizeSubtree(node->pFront);
    PortalizeSubtree(node->pBack);
}

// v50 0x00431230, v51 0x00433290
#ifdef SHINEMAP_V51
void MakeTreePortals(BspBuildTree* tree) {
#else
void BuildTreePortals(BspBuildTree* tree) {
#endif
    PrintVerboseMessage("----- MakeTreePortals -----\n");
    BuildBoundaryPortals(tree);
    PortalizeSubtree(tree->pRoot);
#ifdef SHINEMAP_V51
    PrintVerboseMessage(" %6d tiny portals\n", g_nTinyPortals);
#endif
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

static inline int SamePoint(float* a, float* b) {
    for (int i = 0; i < 3; i++)
        if (fabs(a[i] - b[i]) > 0.001) return 0;
    return 1;
}

static inline int PlaceObject(BspBuildNode* node, float* point, MapObject* object) {
    while (node->nPlaneIndex != -1) {
        MapPlane* plane = &g_aMapPlanes[node->nPlaneIndex];
        float distance = (point[0] * plane->aNormal[0] + point[1] * plane->aNormal[1]
                          + point[2] * plane->aNormal[2]) - plane->flDistance;
        if (distance >= 0) node = node->pFront;
        else node = node->pBack;
    }
    if (node->nOpaque) return 0;
    node->pOccupant = object;
    FloodConnectedLeaves(node, 1);
    return 1;
}

// v50 0x00431410, v51 0x00433330
int FloodFromObjects(BspBuildTree* tree) {
    BspBuildNode* root = tree->pRoot;
    PrintVerboseMessage("----- FloodObjects -----\n");
    int inside = 0;
    tree->outside.nFloodDepth = 0;
    g_nFloodedLeaves = 0;
    int reported = 0;
    float origin[3];
    for (int i = 1; i < g_nMapObjects; i++) {
        MapObject* object = &g_aMapObjects[i];
        GetObjectVector(object, "origin", origin);
        if (SamePoint(origin, g_vecOrigin)) continue;
        char* classname = GetObjectString(object, "classname");
        if (!CompareStringsIgnoreCase(classname, "planet")) continue;
        origin[2] += 1;
        if (PlaceObject(root, origin, object)) inside = 1;
        if (tree->outside.nFloodDepth && !reported) {
            reported = 1;
            PrintCompilerWarning("object at (%i %i %i) is reached from outside\n",
                                 (int)origin[0], (int)origin[1], (int)origin[2]);
        }
    }
    PrintVerboseMessage("%5i flooded leafs\n", g_nFloodedLeaves);
    if (!inside) {
        PrintCompilerWarning("no objects in open -- no filling\n");
        return 0;
    }
    if (tree->outside.nFloodDepth) {
        PrintCompilerWarning("object(s) reached from outside -- no filling\n");
        return 0;
    }
    return 1;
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
