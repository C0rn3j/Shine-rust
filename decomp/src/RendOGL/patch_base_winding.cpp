#include "ogl_curv_world.h"

extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

static inline void* PatchAllocZero(uint size) {
    void* p = !size ? 0 : g_ppMemory_allocator->allocate(size, "malloc");
    memset(p, 0, size);
    return p;
}

inline OGLWinding* CCurvWorld::AllocWinding(int points) {
    winding_allocs++;
    winding_points += points + 4;
    active_windings++;
    if (active_windings > peak_windings)
        peak_windings = active_windings;
    return (OGLWinding*)PatchAllocZero(points * 12 + 0x34);
}

extern "C" {
extern float g_aVec3_zero[3];
double __cdecl sqrt(double);
double __cdecl fabs(double);
#pragma intrinsic(sqrt, fabs)
}

static inline bool Greater(float a, float b) { return a > b; }

// 0x20035850: BaseWindingForPlane (Q3 cm_polylib.c)
OGLWinding* CCurvWorld::CreateBaseWindingForPlane(float* normal, float dist) {
    float max = -32768.0f;
    int x = -1;
    for (int i = 0; i < 3; i++) {
        // VC6 shares the two fabs expressions, duplicating ST(0) for the comparison.
        const double magnitude = (float)fabs(normal[i]);
        if (Greater(magnitude, max)) {
            max = (float)fabs(normal[i]);
            x = i;
        }
    }
    if (x == -1)
        g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfBaseWindingForPlane: no axis found");

    float vup[3];
    vup[0] = g_aVec3_zero[0];
    vup[1] = g_aVec3_zero[1];
    vup[2] = g_aVec3_zero[2];
    switch (x) {
    case 0:
    case 1:
        vup[2] = 1.0f;
        break;
    case 2:
        vup[0] = 1.0f;
        break;
    }

    float v = -(vup[0] * normal[0] + vup[1] * normal[1] + vup[2] * normal[2]);
    vup[0] += v * normal[0];
    vup[1] += v * normal[1];
    vup[2] += v * normal[2];
    float len = (float)sqrt(vup[0] * vup[0] + vup[1] * vup[1] + vup[2] * vup[2]);
    if (len == 0.0f) {
        vup[0] = vup[1] = vup[2] = 0.0f;
    } else {
        float inv = 1.0 / len;
        vup[0] *= inv;
        vup[1] *= inv;
        vup[2] *= inv;
    }

    float org[3];
    org[0] = normal[0] * dist;
    org[1] = normal[1] * dist;
    org[2] = normal[2] * dist;

    float vright[3];
    vright[0] = vup[1] * normal[2] - vup[2] * normal[1];
    vright[1] = vup[2] * normal[0] - vup[0] * normal[2];
    vright[2] = vup[0] * normal[1] - vup[1] * normal[0];

    vup[0] *= 32768.0f;
    vup[1] *= 32768.0f;
    vup[2] *= 32768.0f;
    vright[0] *= 32768.0f;
    vright[1] *= 32768.0f;
    vright[2] *= 32768.0f;

    OGLWinding* w = AllocWinding(4);
    w->point_count = 4;
    w->points[0][0] = org[0] - vright[0];
    w->points[0][1] = org[1] - vright[1];
    w->points[0][2] = org[2] - vright[2];
    w->points[0][0] += vup[0];
    w->points[0][1] += vup[1];
    w->points[0][2] += vup[2];
    w->points[1][0] = org[0] + vright[0];
    w->points[1][1] = org[1] + vright[1];
    w->points[1][2] = org[2] + vright[2];
    w->points[1][0] += vup[0];
    w->points[1][1] += vup[1];
    w->points[1][2] += vup[2];
    w->points[2][0] = org[0] + vright[0];
    w->points[2][1] = org[1] + vright[1];
    w->points[2][2] = org[2] + vright[2];
    w->points[2][0] -= vup[0];
    w->points[2][1] -= vup[1];
    w->points[2][2] -= vup[2];
    w->points[3][0] = org[0] - vright[0];
    w->points[3][1] = org[1] - vright[1];
    w->points[3][2] = org[2] - vright[2];
    w->points[3][0] -= vup[0];
    w->points[3][1] -= vup[1];
    w->points[3][2] -= vup[2];
    return w;
}
