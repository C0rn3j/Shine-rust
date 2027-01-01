#ifndef SHINEMAP_SLV_SURFACE_H
#define SHINEMAP_SLV_SURFACE_H

#include "lightmap.h"

struct SlvDiskSurface {
    int effector, fogIndex, kind;
    int firstVertex, vertexCount, firstIndex, indexCount;
    int altFirstVertex, altVertexCount, altFirstIndex, altIndexCount;
    int page, x, y, width, height;
    float vectors[3][3], normal[3];
    int field70[2];
    int uvNormalized, planeIndex;
    union { int patchWidth; int faceData; };
    int patchHeight;
};

typedef char _check_SlvDiskSurface_size[sizeof(SlvDiskSurface) == 136 ? 1 : -1];

#endif
