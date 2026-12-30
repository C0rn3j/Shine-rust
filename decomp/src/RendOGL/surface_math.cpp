#include "ogl_view.h"
#include "ogl_renderer.h"

extern "C" {
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

void __cdecl TransformSkyLocalPointToWorld(float* point, float* out) {
    out[0] = point[0] * 0.0625f;
    out[1] = point[1] * 0.0625f;
    out[2] = point[2] * 0.0625f;
    out[0] += g_OGLViewState.aOrigin[0];
    out[1] += g_OGLViewState.aOrigin[1];
    out[2] += g_OGLViewState.aOrigin[2];
}

float __cdecl NormalizeVector3ReturnLength(float* v) {
    float length = (float)sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (!length) return 0;
    float reciprocal = 1.0f / length;
    v[0] *= reciprocal;
    v[1] *= reciprocal;
    v[2] *= reciprocal;
    return length;
}

void __cdecl TransformPointHomogeneous(float* out, float* in, float* m) {
    float w = in[0]*m[3] + in[1]*m[7] + in[2]*m[11] + m[15];
    out[0] = (in[0]*m[0] + in[1]*m[4] + in[2]*m[8] + m[12]) / w;
    out[1] = (in[0]*m[1] + in[1]*m[5] + in[2]*m[9] + m[13]) / w;
    out[2] = (in[0]*m[2] + in[1]*m[6] + in[2]*m[10] + m[14]) / w;
}

float __cdecl FastInverseSquareRoot(float value) {
    float half = value * 0.5f;
    OGLFloatBits estimate;
    estimate.bits = 0x5f3759df - (*(uint*)&value >> 1);
    return estimate.value * (1.5f - half * estimate.value * estimate.value);
}
}
