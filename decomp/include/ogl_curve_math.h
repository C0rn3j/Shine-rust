#ifndef SHINE_DECOMP_OGL_CURVE_MATH_H
#define SHINE_DECOMP_OGL_CURVE_MATH_H

extern "C" double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

static inline float CurveVecNormalize(float* v) {
    float length = (float)sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if (length != 0.0f) {
        float ilength = 1.0f / length;
        v[0] *= ilength;
        v[1] *= ilength;
        v[2] *= ilength;
    }
    return length;
}

#endif
