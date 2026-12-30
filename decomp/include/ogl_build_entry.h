#ifndef SHINE_DECOMP_OGL_BUILD_ENTRY_H
#define SHINE_DECOMP_OGL_BUILD_ENTRY_H

#include "ogl_effector.h"
#include "ogl_texture.h"

struct OGLStride120Entry {
    OGLEffectorLayer layer;
    OGLTextureLayer texture;
    uint unknown_58;
    OGLMapName map_name;
    uint tail[4];
    OGLStride120Entry();
    ~OGLStride120Entry();
};

struct OGLLightmapBuildEntry {
    uint header[3];
    OGLStride120Entry entries[16];
    OGLSystemFlare* flare;
    uchar pad_790[0x468];
    OGLSkyLightning lightning;
    uint tail;
    OGLLightmapBuildEntry();
    ~OGLLightmapBuildEntry();
};
typedef char CheckStride120[sizeof(OGLStride120Entry) == 120 ? 1 : -1];
typedef char CheckBuildEntry[sizeof(OGLLightmapBuildEntry) == 0xc68 ? 1 : -1];

#endif
