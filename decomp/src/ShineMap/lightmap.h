#ifndef SHINEMAP_LIGHTMAP_H
#define SHINEMAP_LIGHTMAP_H

#include "bsp.h"

struct MapDrawVertex {
    float position[3], uv[2], lightmap[2], normal[3];
    union { unsigned char color[4]; unsigned int packedColor; };
};

struct BakeMesh {
    int width, height;
    MapDrawVertex* vertices;
};

struct MapPatch {
    int field00[2];
    BakeMesh mesh;
    int field14[2];
};

typedef char _check_BakeMesh_size[sizeof(BakeMesh) == 12 ? 1 : -1];
typedef char _check_MapPatch_size[sizeof(MapPatch) == 28 ? 1 : -1];

struct MapEffector {
    unsigned char field00[32];
    unsigned int flags;
    int field24;
#ifdef SHINEMAP_V51
    char name[64];
#else
    char name[36];
#endif
};

struct MapSurfaceSettings {
    unsigned char field00[0x2138];
    int sampleSize;
};

struct MapDrawSurface {
    int effector;
    MapSurfaceSettings* settings;
    MapBrush* brush;
    BspSplitFace::Side* side;
    MapDrawSurface* next;
    int fogIndex;
    int page, x, y, width, height;
    int vertexCount;
    MapDrawVertex* vertices;
    int indexCount;
    int* indices;
    float vectors[3][3];
    float normal[3];
    int uvNormalized;
    int patch, patchWidth, patchHeight;
    int isMesh, field80, field84;
};

typedef char _check_MapDrawVertex_size[sizeof(MapDrawVertex) == 44 ? 1 : -1];
typedef char _check_MapDrawSurface_size[sizeof(MapDrawSurface) == 136 ? 1 : -1];

#endif
