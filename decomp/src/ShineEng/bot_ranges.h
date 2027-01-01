#ifndef SHINE_ENGINE_BOT_RANGES_H
#define SHINE_ENGINE_BOT_RANGES_H

extern "C" double __cdecl fabs(double);

// All four tests reject on individual axes first. The suffix gives the
// order of the squared terms, which affects x87 evaluation. Keep the final
// > rejection separate from the <= tests in waypoint_ranges.h.
static inline bool WithinRadiusZYX(const float* a, const float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z * z + y * y + x * x > radius * radius) return false;
    return true;
}

static inline bool WithinRadiusXYZ(const float* a, const float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (x * x + y * y + z * z > radius * radius) return false;
    return true;
}

static inline bool WithinRadiusXY(const float* a, const float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    if (x * x + y * y > radius * radius) return false;
    return true;
}

static inline bool WithinRadiusYX(const float* a, const float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    if (y * y + x * x > radius * radius) return false;
    return true;
}

#endif
