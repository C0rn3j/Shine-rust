#include "bsp.h"

extern "C" {
extern MapPlane g_aMapPlanes[];
extern int g_nBspLeaves;
extern int g_nSplitHint;
extern int ClassifyWindingAgainstPlane(MapWinding* w, float* normal, float dist);
extern void SplitWindingByPlane(MapWinding* w, float* normal, float dist, float epsilon,
                                MapWinding** front, MapWinding** back);
extern void FreeWinding(MapWinding* w);

extern void FreeCompilerMemory(void*);
extern void* memset(void*, int, unsigned int);
extern int SelectBspSplitPlane(BspBuildNode* node, BspSplitFace* faces);

static inline BspBuildNode* NewChild() {
    BspBuildNode* node = (BspBuildNode*)AllocateCompilerMemory(sizeof(BspBuildNode));
    memset(node, 0, sizeof(BspBuildNode));
    return node;
}

static inline void FreeSplitFace(BspSplitFace* face) {
    if (face->pWinding) FreeWinding(face->pWinding);
    FreeCompilerMemory(face);
}

static inline void AddFragment(BspSplitFace*& list, BspSplitFace* face, MapWinding*& w) {
    BspSplitFace* part = (BspSplitFace*)AllocateCompilerMemory(sizeof(BspSplitFace));
    part->pWinding = w;
    part->pNext = list;
    part->nPlaneIndex = face->nPlaneIndex;
#ifdef SHINEMAP_V51
    part->nPriority = face->nPriority;
    part->nHint = face->nHint;
#endif
    list = part;
}

static inline void CopyBounds(BspBuildNode* node, float* mins, float* maxs) {
    node->aMins[0] = mins[0];
    node->aMins[1] = mins[1];
    node->aMins[2] = mins[2];
    node->aMaxs[0] = maxs[0];
    node->aMaxs[1] = maxs[1];
    node->aMaxs[2] = maxs[2];
}

#ifdef SHINEMAP_V51
#define SPLIT_EPSILON 0.2f
#else
#define SPLIT_EPSILON 0.1f
#endif

void PartitionBspFaces(BspBuildNode* node, BspSplitFace* faces) {
    int count = 0;
    BspSplitFace* face;
    for (face = faces; face; face = face->pNext) count++;
    int index = SelectBspSplitPlane(node, faces);
    if (index == -1) {
        node->nPlaneIndex = -1;
        g_nBspLeaves++;
        return;
    }
    node->nPlaneIndex = index;
#ifdef SHINEMAP_V51
    node->nHint = g_nSplitHint;
#endif
    MapPlane* plane = &g_aMapPlanes[index];
    BspSplitFace* lists[2];
    lists[0] = 0;
    lists[1] = 0;
    BspSplitFace* next;
    for (face = faces; face; face = next) {
        next = face->pNext;
        if (face->nPlaneIndex == node->nPlaneIndex) {
            FreeSplitFace(face);
            continue;
        }
        int side = ClassifyWindingAgainstPlane(face->pWinding, plane->aNormal, plane->flDistance);
        if (side == -2) {
            MapWinding *front, *back;
            SplitWindingByPlane(face->pWinding, plane->aNormal, plane->flDistance,
                                SPLIT_EPSILON, &front, &back);
            if (front) AddFragment(lists[0], face, front);
            if (back) AddFragment(lists[1], face, back);
            FreeSplitFace(face);
        } else if (side == 0) {
            face->pNext = lists[0];
            lists[0] = face;
        } else if (side == 1) {
            face->pNext = lists[1];
            lists[1] = face;
        }
    }
    for (int i = 0; i < 2; i++) {
        BspBuildNode* child = node->children[i] = NewChild();
        child->pParent = node;
        CopyBounds(child, node->aMins, node->aMaxs);
    }
    for (i = 0; i < 3; i++)
        if (plane->aNormal[i] == 1) break;
    if (i != 3) {
        node->pFront->aMins[i] = plane->flDistance;
        node->pBack->aMaxs[i] = plane->flDistance;
    }
    for (i = 0; i < 2; i++) PartitionBspFaces(node->children[i], lists[i]);
}
}
