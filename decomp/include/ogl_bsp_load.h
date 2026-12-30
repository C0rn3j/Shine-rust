#ifndef SHINE_DECOMP_OGL_BSP_LOAD_H
#define SHINE_DECOMP_OGL_BSP_LOAD_H

#include "ogl_bsp.h"
#include "ogl_resfile.h"

extern "C" {
extern int g_nBsp_texture_info_version;
extern int g_nSpecial_non_gl_mode;
extern int g_nScript_color_bgr_swap;
extern int g_anLightmap_atlas_skyline[128];
int __cdecl AllocateLightmapAtlasRectangle(int, int, int*, int*);
extern int (__cdecl *g_pfnLittle_long)(int);
extern float (__cdecl *g_pfnLittle_float)(float);
extern short (__cdecl *g_pfnLittle_short)(short);
void* __cdecl memset(void*, int, uint);
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memset, memcpy)
int __cdecl FindBestNormalTableIndex(float*);
}

struct DiskBrush { int first_side, side_count, contents; };
struct DiskSide { int plane, texture; };

template <class T>
inline void AllocateBspArray(OGLTArray<T>& array, int size) {
    array.count = array.capacity = size;
    array.Realloc();
    memset(array.data, 0, array.count * sizeof(T));
}

#endif
