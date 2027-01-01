#include "shinemap_types.h"

extern "C" {
extern double sqrt(double);
extern double fabs(double);
extern double floor(double);
#pragma intrinsic(sqrt, fabs)

extern void AbortCompiler(const char* fmt, ...);
extern float g_vecOrigin[3];
extern MapPlane g_aMapPlanes[];
extern int g_nMapPlanes;
extern MapPlane* g_apPlaneHash[1024];

int ClassifyPlaneNormal(float* normal) {
    if (normal[0] == 1.0 || normal[0] == -1.0) return 0;
    if (normal[1] == 1.0 || normal[1] == -1.0) return 1;
    if (normal[2] == 1.0 || normal[2] == -1.0) return 2;

    float x = fabs(normal[0]);
    float y = fabs(normal[1]);
    float z = fabs(normal[2]);
    if (x >= y && x >= z) return 3;
    if (y >= x && y >= z) return 4;
    return 5;
}

static inline void AddPlaneToHash(MapPlane* plane) {
    int hash = ((int)fabs(plane->flDistance) / 8) & 1023;
    plane->pHashNext = g_apPlaneHash[hash];
    g_apPlaneHash[hash] = plane;
}

static inline float VectorLength(float* v) {
    return sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
}

int CreatePlanePair(float* normal, float dist) {
    if (VectorLength(normal) < 0.5)
        AbortCompiler("FloatPlane: bad normal");
    if (g_nMapPlanes + 2 > 65536)
        AbortCompiler("MAX_MAP_PLANES");

    MapPlane* p = &g_aMapPlanes[g_nMapPlanes];
    p->aNormal[0] = normal[0];
    p->aNormal[1] = normal[1];
    p->aNormal[2] = normal[2];
    p->flDistance = dist;
    p->nPlaneType = p[1].nPlaneType = ClassifyPlaneNormal(p->aNormal);
    p[1].aNormal[0] = g_vecOrigin[0] - normal[0];
    p[1].aNormal[1] = g_vecOrigin[1] - normal[1];
    p[1].aNormal[2] = g_vecOrigin[2] - normal[2];
    p[1].flDistance = -dist;
    g_nMapPlanes += 2;

    // Axial pairs always store the positive direction first.
    if (p->nPlaneType < 3 &&
        (p->aNormal[0] < 0 || p->aNormal[1] < 0 || p->aNormal[2] < 0)) {
        MapPlane temp = p[0];
        p[0] = p[1];
        p[1] = temp;
        AddPlaneToHash(p);
        AddPlaneToHash(p + 1);
        return g_nMapPlanes - 1;
    }
    AddPlaneToHash(p);
    AddPlaneToHash(p + 1);
    return g_nMapPlanes - 2;
}

void SnapAxialNormal(float* normal) {
    for (int i = 0; i < 3; i++) {
        if (fabs(normal[i] - 1) < 0.00001) {
            normal[0] = normal[1] = normal[2] = 0;
            normal[i] = 1;
            return;
        }
        if (fabs(normal[i] - -1) < 0.00001) {
            normal[0] = normal[1] = normal[2] = 0;
            normal[i] = -1;
            return;
        }
    }
}

static inline void SnapPlane(float* normal, float* dist) {
    SnapAxialNormal(normal);
    if (fabs(*dist - (float)floor(*dist + 0.5)) < 0.01)
        *dist = floor(*dist + 0.5);
}

static inline int PlaneEqual(MapPlane* p, float* normal, float dist) {
    if (fabs(p->aNormal[0] - normal[0]) < 0.00001 &&
        fabs(p->aNormal[1] - normal[1]) < 0.00001 &&
        fabs(p->aNormal[2] - normal[2]) < 0.00001 &&
        fabs(p->flDistance - dist) < 0.01)
        return 1;
    return 0;
}

int FindOrCreateMapPlane(float* normal, float dist) {
    SnapPlane(normal, &dist);
    int hash = ((int)fabs(dist) / 8) & 1023;
    for (int i = -1; i <= 1; i++) {
        for (MapPlane* p = g_apPlaneHash[(hash + i) & 1023]; p; p = (MapPlane*)p->pHashNext) {
            if (PlaneEqual(p, normal, dist))
                return p - g_aMapPlanes;
        }
    }
    return CreatePlanePair(normal, dist);
}

static inline void NormalizePlaneNormal(float* v) {
    float length = sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length == 0.0) {
        v[0] = v[1] = v[2] = 0;
    } else {
        double scale = 1.0 / length;
        v[0] = scale * v[0];
        v[1] = scale * v[1];
        v[2] = scale * v[2];
    }
}

int FindPlaneFromPoints(float* p0, float* p1, float* p2) {
    float a[3], b[3], normal[3];
    a[0] = p0[0] - p1[0];
    a[1] = p0[1] - p1[1];
    a[2] = p0[2] - p1[2];
    b[0] = p2[0] - p1[0];
    b[1] = p2[1] - p1[1];
    b[2] = p2[2] - p1[2];
    normal[0] = a[1]*b[2] - a[2]*b[1];
    normal[1] = a[2]*b[0] - a[0]*b[2];
    normal[2] = a[0]*b[1] - a[1]*b[0];
    NormalizePlaneNormal(normal);
    float dist = p0[0]*normal[0] + p0[1]*normal[1] + p0[2]*normal[2];
    return FindOrCreateMapPlane(normal, dist);
}
}
