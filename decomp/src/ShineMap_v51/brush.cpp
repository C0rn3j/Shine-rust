#include "shinemap_types.h"

extern "C" {

extern void* __cdecl memcpy(void* dst, const void* src, unsigned int size);
extern void* __cdecl memset(void* dst, int value, unsigned int size);
#pragma intrinsic(memcpy, memset)

extern void* __cdecl AllocateCompilerMemory(int size);
extern void __cdecl FreeCompilerMemory(void* ptr);
extern void __cdecl FreeWinding(MapWinding* w);
extern MapWinding* __cdecl CopyWinding(MapWinding* w);

extern int g_nWorkerThreads;
extern int g_nActiveBrushes;

// 0x00401000: AllocateMapBrush
MapBrush51* __cdecl AllocateMapBrush(int numsides) {
    MapBrush51* bb;

    bb = (MapBrush51*)AllocateCompilerMemory(sizeof(MapBrush51));
    bb->pSides = (MapBrushSide51*)AllocateCompilerMemory(numsides * sizeof(MapBrushSide51));
    if (g_nWorkerThreads == 1) {
        g_nActiveBrushes++;
    }
    return bb;
}

// 0x00401040: FreeMapBrush
void __cdecl FreeMapBrush(MapBrush51* brushes) {
    int i;

    for (i = 0; i < brushes->nSideCount; i++) {
        if (brushes->pSides[i].pWinding) {
            FreeWinding(brushes->pSides[i].pWinding);
        }
    }
    FreeCompilerMemory(brushes->pSides);
    FreeCompilerMemory(brushes);
    if (g_nWorkerThreads == 1) {
        g_nActiveBrushes--;
    }
}

// 0x004010a0: FreeMapBrushList
void __cdecl FreeMapBrushList(MapBrush51* brushes) {
    MapBrush51* next;

    for (; brushes; brushes = next) {
        next = brushes->pNext;
        FreeMapBrush(brushes);
    }
}

// 0x00401110: CopyMapBrush
MapBrush51* __cdecl CopyMapBrush(MapBrush51* brush) {
    MapBrush51* newbrush;
    int size;
    MapBrushSide51* sides;
    int i;

    size = brush->nSideCount * sizeof(MapBrushSide51);
    newbrush = AllocateMapBrush(brush->nSideCount);
    sides = newbrush->pSides;
    memcpy(newbrush, brush, sizeof(MapBrush51));
    memcpy(sides, brush->pSides, brush->nSideCount * sizeof(MapBrushSide51));
    newbrush->pSides = sides;
    for (i = 0; i < brush->nSideCount; i++) {
        if (brush->pSides[i].pWinding) {
            newbrush->pSides[i].pWinding = CopyWinding(brush->pSides[i].pWinding);
        }
    }
    return newbrush;
}

// 0x004011c0: AllocateProcTreeNode
void* __cdecl AllocateProcTreeNode(int size) {
    void* p;

    p = AllocateCompilerMemory(size);
    memset(p, 0, size);
    return p;
}

// 0x004011f0: DeleteCompilerObject
void __cdecl DeleteCompilerObject(void* ptr) {
    FreeCompilerMemory(ptr);
}

// 0x00401200: ClassifyBrushMostlySide
int __cdecl ClassifyBrushMostlySide(MapBrush51* brush, MapPlane* plane) {
    int i;
    int j;
    float d;
    float max;
    int side;
    MapWinding* w;

    max = 0.0f;
    side = 1;
    for (i = 0; i < brush->nSideCount; i++) {
        w = brush->pSides[i].pWinding;
        if (!w) {
            continue;
        }
        for (j = 0; j < w->numpoints; j++) {
            d = w->p[j][0] * plane->aNormal[0]
              + w->p[j][1] * plane->aNormal[1]
              + w->p[j][2] * plane->aNormal[2]
              - plane->flDistance;
            if (d > max) {
                max = d;
                side = 1;
            }
            if (-d > max) {
                max = -d;
                side = 2;
            }
        }
    }
    return side;
}

typedef MapBrush51 MapBrush;
typedef MapBrushSide51 MapBrushSide;
#include "../ShineMap/brush_geometry.inl"

}
