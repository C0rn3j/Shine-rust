#include "shinemap_types.h"

extern "C" {
extern void* memcpy(void*, const void*, unsigned int);
extern void* memset(void*, int, unsigned int);
extern double sqrt(double);
#pragma intrinsic(memcpy, memset, sqrt)

extern void* AllocateCompilerMemory(int size);
extern void FreeCompilerMemory(void* ptr);
extern void AbortCompiler(const char* fmt, ...);
extern int g_nWorkerThreads;
extern int g_nAllocatedWindings, g_nWindingPoints, g_nActiveWindings, g_nPeakWindings;
extern float g_vecOrigin[3];

MapWinding* AllocateWinding(int points) {
    if (g_nWorkerThreads == 1) {
        g_nAllocatedWindings++;
        g_nWindingPoints += points;
        g_nActiveWindings++;
        if (g_nActiveWindings > g_nPeakWindings)
            g_nPeakWindings = g_nActiveWindings;
    }
    // The four points in the declaration are a variable-length tail.
    int size = sizeof(int) + points * sizeof(float[3]);
    MapWinding* w = (MapWinding*)AllocateCompilerMemory(size);
    memset(w, 0, size);
    return w;
}

void FreeWinding(MapWinding* w) {
    if (w->numpoints == (int)0xdeaddead)
        AbortCompiler(FREE_WINDING_ERROR);
    w->numpoints = 0xdeaddead;
    if (g_nWorkerThreads == 1)
        g_nActiveWindings--;
    FreeCompilerMemory(w);
}

#define Subtract(a,b,out) ((out)[0] = (a)[0] - (b)[0], \
                           (out)[1] = (a)[1] - (b)[1], \
                           (out)[2] = (a)[2] - (b)[2])

static inline void Cross(float* a, float* b, float* out) {
    out[0] = a[1]*b[2] - a[2]*b[1];
    out[1] = a[2]*b[0] - a[0]*b[2];
    out[2] = a[0]*b[1] - a[1]*b[0];
}

#define Dot(a,b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

int CheckWindingTiny(MapWinding* w) {
    int edges = 0;
    for (int i = 0; i < w->numpoints; i++) {
        int next = i == w->numpoints - 1 ? 0 : i + 1;
        float delta[3];
        Subtract(w->p[next], w->p[i], delta);
        float length = sqrt(Dot(delta, delta));
        if (length > 0.2 && ++edges == 3)
            return 0;
    }
    return 1;
}

int CheckWindingHuge(MapWinding* w) {
    for (int i = 0; i < w->numpoints; i++)
        for (int j = 0; j < 3; j++)
            if (w->p[i][j] < -32768 || w->p[i][j] > 32768)
                return 1;
    return 0;
}

void ComputeWindingPlane(MapWinding* w, float* normal, float* dist) {
    float a[3], b[3];
    Subtract(w->p[1], w->p[0], a);
    Subtract(w->p[2], w->p[0], b);
    Cross(b, a, normal);
    float length = sqrt(Dot(normal, normal));
    if (length == 0.0) {
        normal[0] = normal[1] = normal[2] = 0;
    } else {
        float scale = 1.0 / length;
        normal[0] *= scale;
        normal[1] *= scale;
        normal[2] *= scale;
    }
    *dist = Dot(w->p[0], normal);
}

float ComputeWindingArea(MapWinding* w) {
    float area = 0;
    for (int i = 2; i < w->numpoints; i++) {
        float a[3], b[3], cross[3];
        Subtract(w->p[i-1], w->p[0], a);
        Subtract(w->p[i], w->p[0], b);
        Cross(a, b, cross);
        float length = sqrt(Dot(cross, cross));
        area += length * 0.5;
    }
    return area;
}

void ComputeWindingBounds(MapWinding* w, float* mins, float* maxs) {
    mins[0] = mins[1] = mins[2] = 99999;
    maxs[0] = maxs[1] = maxs[2] = -99999;
    for (int i = 0; i < w->numpoints; i++) {
        for (int j = 0; j < 3; j++) {
            float value = w->p[i][j];
            if (value < mins[j]) mins[j] = value;
            if (value > maxs[j]) maxs[j] = value;
        }
    }
}

void AverageWindingPoints(MapWinding* w, float* center) {
    center[0] = g_vecOrigin[0];
    center[1] = g_vecOrigin[1];
    center[2] = g_vecOrigin[2];
    for (int i = 0; i < w->numpoints; i++) {
        center[0] += w->p[i][0];
        center[1] += w->p[i][1];
        center[2] += w->p[i][2];
    }
    float scale = 1.0 / w->numpoints;
    center[0] *= scale;
    center[1] *= scale;
    center[2] *= scale;
}

extern double fabs(double);
#pragma intrinsic(fabs)
#define Add(a,b,out) ((out)[0] = (a)[0] + (b)[0], \
                      (out)[1] = (a)[1] + (b)[1], \
                      (out)[2] = (a)[2] + (b)[2])
#define Scale(a,s,out) ((out)[0] = (a)[0] * (s), \
                        (out)[1] = (a)[1] * (s), \
                        (out)[2] = (a)[2] * (s))

MapWinding* CreateBasePlaneWinding(float* normal, float dist) {
    float origin[3], right[3], up[3];
    float largest = -32768;
    int axis = -1;
    for (int i = 0; i < 3; i++) {
        float magnitude = fabs(normal[i]);
        if (magnitude > largest) {
            largest = magnitude;
            axis = i;
        }
    }
    if (axis == -1) AbortCompiler("BaseWindingForPlane: no axis found");
    up[0] = g_vecOrigin[0];
    up[1] = g_vecOrigin[1];
    up[2] = g_vecOrigin[2];
    switch (axis) {
    case 0:
    case 1: up[2] = 1; break;
    case 2: up[0] = 1; break;
    }
    float d = -Dot(up, normal);
    up[0] += d * normal[0];
    up[1] += d * normal[1];
    up[2] += d * normal[2];
    float length = sqrt(Dot(up, up));
    if (length == 0.0) {
        up[0] = up[1] = up[2] = 0;
    } else {
        double scale = 1.0 / length;
        Scale(up, scale, up);
    }
    Scale(normal, dist, origin);
    Cross(up, normal, right);
    Scale(up, 32768, up);
    Scale(right, 32768, right);
    MapWinding* w = AllocateWinding(4);
    Subtract(origin, right, w->p[0]);
    Add(w->p[0], up, w->p[0]);
    Add(origin, right, w->p[1]);
    Add(w->p[1], up, w->p[1]);
    Add(origin, right, w->p[2]);
    Subtract(w->p[2], up, w->p[2]);
    Subtract(origin, right, w->p[3]);
    Subtract(w->p[3], up, w->p[3]);
    w->numpoints = 4;
    return w;
}

MapWinding* CopyWinding(MapWinding* w) {
    MapWinding* copy = AllocateWinding(w->numpoints);
    memcpy(copy, w, sizeof(int) + w->numpoints * sizeof(float[3]));
    return copy;
}

MapWinding* ReverseWinding(MapWinding* w) {
    MapWinding* copy = AllocateWinding(w->numpoints);
    for (int i = 0; i < w->numpoints; i++) {
        copy->p[i][0] = w->p[w->numpoints-1-i][0];
        copy->p[i][1] = w->p[w->numpoints-1-i][1];
        copy->p[i][2] = w->p[w->numpoints-1-i][2];
    }
    copy->numpoints = w->numpoints;
    return copy;
}

enum { FRONT, BACK, ON };

static __forceinline void AppendPoint(MapWinding* w, float* point) {
    w->p[w->numpoints][0] = point[0];
    w->p[w->numpoints][1] = point[1];
    w->p[w->numpoints][2] = point[2];
    w->numpoints++;
}

static inline void ClassifyPoints(MapWinding* w, float* normal, float dist, float epsilon,
                                  float* distances, int* sides, int* counts, float& dot, int split) {
    counts[0] = counts[1] = counts[2] = 0;
    for (int i = 0; i < w->numpoints; i++) {
        // The two routines load the Y product in opposite x87 operand orders.
        if (split) {
            dot = Dot(w->p[i], normal) - dist;
        } else {
            dot = Dot(normal, w->p[i]);
            dot -= dist;
        }
        distances[i] = dot;
        if (dot > epsilon) sides[i] = FRONT;
        else if (dot < -epsilon) sides[i] = BACK;
        else sides[i] = ON;
        counts[sides[i]]++;
    }
    sides[i] = sides[0];
    distances[i] = distances[0];
}

static __forceinline void IntersectEdge(float* a, float* b, float* normal, float dist,
                                 float fraction, float* mid) {
    for (int j = 0; j < 3; j++) {
        if (normal[j] == 1) mid[j] = dist;
        else if (normal[j] == -1) mid[j] = -dist;
        else mid[j] = a[j] + fraction * (b[j] - a[j]);
    }
}

void SplitWindingByPlane(MapWinding* w, float* normal, float dist, float epsilon,
                         MapWinding** outFront, MapWinding** outBack) {
    float distances[132];
    int sides[132], counts[3];
    static float dot;
    float mid[3];
    ClassifyPoints(w, normal, dist, epsilon, distances, sides, counts, dot, 1);
    *outFront = *outBack = 0;
    if (!counts[FRONT]) {
        MapWinding* copy = AllocateWinding(w->numpoints);
        memcpy(copy, w, sizeof(int) + w->numpoints * sizeof(float[3]));
        *outBack = copy;
        return;
    }
    if (!counts[BACK]) {
        MapWinding* copy = AllocateWinding(w->numpoints);
        memcpy(copy, w, sizeof(int) + w->numpoints * sizeof(float[3]));
        *outFront = copy;
        return;
    }
    int capacity = w->numpoints + 4;
    MapWinding* front = *outFront = AllocateWinding(capacity);
    MapWinding* back = *outBack = AllocateWinding(capacity);
    for (int i = 0; i < w->numpoints; i++) {
        float* a = w->p[i];
        if (sides[i] == ON) {
            AppendPoint(front, a);
            AppendPoint(back, a);
            continue;
        }
        if (sides[i] == FRONT) AppendPoint(front, a);
        if (sides[i] == BACK) AppendPoint(back, a);
        if (sides[i+1] == ON || sides[i+1] == sides[i]) continue;
        float* b = w->p[(i+1) % w->numpoints];
        dot = distances[i] / (distances[i] - distances[i+1]);
        IntersectEdge(a, b, normal, dist, dot, mid);
        AppendPoint(front, mid);
        AppendPoint(back, mid);
    }
    if (front->numpoints > capacity || back->numpoints > capacity)
        AbortCompiler("ClipWinding: points exceeded estimate");
    if (front->numpoints > 128 || back->numpoints > 128)
        AbortCompiler("ClipWinding: MAX_POINTS_ON_WINDING");
}

void ClipWindingInPlace(MapWinding** winding, float* normal, float dist, float epsilon) {
    float distances[132];
    int sides[132], counts[3];
    static float dot;
    float mid[3];
    MapWinding* w = *winding;
    ClassifyPoints(w, normal, dist, epsilon, distances, sides, counts, dot, 0);
    if (!counts[FRONT]) {
        FreeWinding(w);
        *winding = 0;
        return;
    }
    if (!counts[BACK]) return;
    int capacity = w->numpoints + 4;
    MapWinding* front = AllocateWinding(capacity);
    for (int i = 0; i < w->numpoints; i++) {
        float* a = w->p[i];
        if (sides[i] == ON) {
            AppendPoint(front, a);
            continue;
        }
        if (sides[i] == FRONT) AppendPoint(front, a);
        if (sides[i+1] == ON || sides[i+1] == sides[i]) continue;
        float* b = w->p[(i+1) % w->numpoints];
        dot = distances[i] / (distances[i] - distances[i+1]);
        IntersectEdge(a, b, normal, dist, dot, mid);
        AppendPoint(front, mid);
    }
    if (front->numpoints > capacity)
        AbortCompiler("ClipWinding: points exceeded estimate");
    if (front->numpoints > 128)
        AbortCompiler("ClipWinding: MAX_POINTS_ON_WINDING");
    FreeWinding(w);
    *winding = front;
}

int ClassifyWindingAgainstPlane(MapWinding* w, float* normal, float dist) {
    int front = 0, back = 0;
    for (int i = 0; i < w->numpoints; i++) {
        float d = Dot(w->p[i], normal) - dist;
        if (d < -0.1) {
            if (front) return -2;
            back = 1;
        } else if (d > 0.1) {
            if (back) return -2;
            front = 1;
        }
    }
    if (back) return 1;
    if (front) return 0;
    return 2;
}
}
