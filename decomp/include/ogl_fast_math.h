#ifndef SHINE_DECOMP_OGL_FAST_MATH_H
#define SHINE_DECOMP_OGL_FAST_MATH_H

#include "ogl_types.h"

extern "C" uint g_sqrtMantissa[65536];

static __forceinline int QRound(float x) {
    double d = (double)(x + 4503601774854144.0f);
    return *(int*)&d;
}

static __forceinline float FastSqrtRaw(float x) {
    uint u = *(uint*)&x;
    uint r = (((u + 0xc0800000u) >> 1) + 0x3f800000u) & 0x7f800000u;
    r |= g_sqrtMantissa[(u >> 8) & 0xffffu];
    return *(float*)&r;
}

static __forceinline float FastSqrt(float x) {
    if (*(uint*)&x == 0) return 0.0f;
    return FastSqrtRaw(x);
}

#endif
