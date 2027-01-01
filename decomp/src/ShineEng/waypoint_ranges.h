#ifndef SHINE_ENGINE_WAYPOINT_RANGES_H
#define SHINE_ENGINE_WAYPOINT_RANGES_H

extern "C" double __cdecl fabs(double);

// Waypoint searches require a successful <= comparison on the final sum.
static inline bool WithinXY(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit) return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit) return false;
    return x * x + y * y <= limit * limit;
}

static inline bool Within3D(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit) return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit) return false;
    float z = a[2] - b[2];
    if (fabs(z) > limit) return false;
    return x * x + y * y + z * z <= limit * limit;
}

// Item and walk checks take a double radius and narrow its square to float.
static inline bool NearPoint(const float* a, const float* b, double radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    return z * z + y * y + x * x <= (float)(radius * radius);
}

#endif
