#include "ogl_runtime.h"
#include "ogl_surface_elements.h"

typedef char CheckPatchPlaneSize[sizeof(OGLTerrainCollisionPlane) == 24 ? 1 : -1];

extern "C" {
extern OGLTerrainCollisionPlane g_aPatch_planes[2048];
extern int DAT_2044c778;
int __cdecl FindBestNormalTableIndex(float*);
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

// 0x200345f0: FindOrAddPatchPlaneFromTriangle
int __stdcall FindOrAddPatchPlaneFromTriangle(float* v0, float* v1, float* v2) {
    float d1[3], d2[3], normal[3];
    d1[0] = v1[0] - v0[0];
    d1[1] = v1[1] - v0[1];
    d1[2] = v1[2] - v0[2];
    d2[0] = v2[0] - v0[0];
    d2[1] = v2[1] - v0[1];
    d2[2] = v2[2] - v0[2];
    normal[0] = d2[1] * d1[2] - d2[2] * d1[1];
    normal[1] = d2[2] * d1[0] - d2[0] * d1[2];
    normal[2] = d2[0] * d1[1] - d2[1] * d1[0];
    float len = (float)sqrt(normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]);
    if (len != 0.0f) {
        len = 1.0f / len;
        normal[0] = len * normal[0];
        normal[1] = len * normal[1];
        normal[2] = len * normal[2];
        float dist = normal[0] * v0[0] + normal[1] * v0[1] + normal[2] * v0[2];
        int i;
        for (i = 0; i < DAT_2044c778; ++i) {
            const OGLTerrainCollisionPlane* p = &g_aPatch_planes[i];
            if (normal[2] * p->normal[2] + normal[0] * p->normal[0] + normal[1] * p->normal[1] < 0.0f)
                continue;
            // Binding one projection by reference preserves VC6's x87 operand order for v0 and v2.
            const float& dot0 = (p->normal[0] * v0[0] + p->normal[2] * v0[2]) + p->normal[1] * v0[1];
            float d = dot0 - p->distance;
            if (d < -0.1 || d > 0.1)
                continue;
            d = (p->normal[1] * v1[1] + p->normal[2] * v1[2]) + p->normal[0] * v1[0] - p->distance;
            if (d < -0.1 || d > 0.1)
                continue;
            d = (p->normal[2] * v2[2] + p->normal[0] * v2[0]) + p->normal[1] * v2[1] - p->distance;
            if (d < -0.1 || d > 0.1)
                continue;
            return i;
        }
        if (i == 2048) {
            g_pEngine_import->methods->fatal(g_pEngine_import, "MAX_PATCH_PLANES");
        }
        g_aPatch_planes[DAT_2044c778].normal[0] = normal[0];
        g_aPatch_planes[DAT_2044c778].normal[1] = normal[1];
        g_aPatch_planes[DAT_2044c778].normal[2] = normal[2];
        g_aPatch_planes[DAT_2044c778].distance = dist;
        uint mask = 0;
        for (int j = 0; j < 3; ++j) {
            if (normal[j] < 0.0f) mask |= 1 << j;
        }
        g_aPatch_planes[DAT_2044c778].sign_mask = mask;
        g_aPatch_planes[DAT_2044c778].normal_table_index = FindBestNormalTableIndex(g_aPatch_planes[DAT_2044c778].normal);
        DAT_2044c778++;
        return DAT_2044c778 - 1;
    }
    return -1;
}
}
