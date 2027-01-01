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
    MapPatch* next;
    int field04;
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

struct MapDrawSurface;
#ifdef SHINEMAP_V51
struct SurfaceFilter {
    virtual void Slot0() = 0;
    virtual void Slot1() = 0;
    virtual void Slot2() = 0;
    virtual void Slot3() = 0;
    virtual void Slot4() = 0;
    virtual int Filter(MapDrawSurface*, BspBuildTree*) = 0;
};
#endif

// EmitAreaPortalSurface passes four floats to the routine labeled CRect::CRect.
struct Color4f {
    float r, g, b, a;
    Color4f() {}
    Color4f(float red, float green, float blue, float alpha);
    Color4f operator=(const Color4f& src);
};

struct FlareLight {
    unsigned char field00[0x94];
    float rgb[3];
};

struct MapSurfaceSettings {
#ifdef SHINEMAP_V51
    unsigned char field00[0x1fc4];
    int subdivision;
    unsigned char field1fc8[0x8c];
#else
    unsigned char field00[0x1fc0];
    int subdivision;
    unsigned char field1fc4[0x8c];
#endif
    int flare, flareStyle;
    float flarePower, flareColor[4], fieldAfterColor, flareOffset;
#ifdef SHINEMAP_V51
    unsigned char field2078[0xa8];
    SurfaceFilter* filter;
    unsigned char field2124[0x14];
#else
    unsigned char field2074[0xc4];
#endif
    int sampleSize;
#ifdef SHINEMAP_V51
    float mins[3], maxs[3];
    unsigned char field2154[0x50];
#else
    unsigned char field213c[0x28];
#endif
    FlareLight* flareLight;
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
    int isMesh, isEffect, field84;
};

typedef char _check_MapDrawVertex_size[sizeof(MapDrawVertex) == 44 ? 1 : -1];
typedef char _check_MapDrawSurface_size[sizeof(MapDrawSurface) == 136 ? 1 : -1];

#endif
