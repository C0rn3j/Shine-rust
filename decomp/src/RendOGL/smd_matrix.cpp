#include "ogl_types.h"

extern "C" {
void __cdecl MultiplyMatrix4x4(float*, float*, float*);
void* __cdecl memset(void*, int, uint);
double __cdecl sin(double);
double __cdecl cos(double);
#pragma intrinsic(sin, cos, memset)

void __cdecl MultiplyMatrix4x4TranslationSmd(float* matrix, const float* translation) {
    float m[16];
    memset(m, 0, sizeof(m));
    m[0] = m[5] = m[10] = m[15] = 1;
    m[12] = translation[0];
    m[13] = translation[1];
    m[14] = translation[2];
    MultiplyMatrix4x4(matrix, m, matrix);
}

void __cdecl MultiplyMatrix4x4RotateX_Smd(float* matrix, float angle) {
    float m[16];
    angle *= 3.14159265f;
    angle /= 180.f;
    memset(m, 0, sizeof(m));
    float c = (float)cos(angle), s = (float)sin(angle);
    m[0] = m[15] = 1;
    m[5] = c;
    m[6] = s;
    m[9] = -s;
    m[10] = c;
    MultiplyMatrix4x4(matrix, m, matrix);
}

void __cdecl MultiplyMatrix4x4RotateY_Smd(float* matrix, float angle) {
    float m[16];
    angle *= 3.14159265f;
    angle /= 180.f;
    memset(m, 0, sizeof(m));
    float c = (float)cos(angle), s = (float)sin(angle);
    m[5] = m[15] = 1;
    m[0] = c;
    m[2] = -s;
    m[8] = s;
    m[10] = c;
    MultiplyMatrix4x4(matrix, m, matrix);
}

void __cdecl MultiplyMatrix4x4RotateZ_Smd(float* matrix, float angle) {
    float m[16];
    angle *= 3.14159265f;
    angle /= 180.f;
    memset(m, 0, sizeof(m));
    float c = (float)cos(angle), s = (float)sin(angle);
    m[10] = m[15] = 1;
    m[0] = c;
    m[1] = s;
    m[4] = -s;
    m[5] = c;
    MultiplyMatrix4x4(matrix, m, matrix);
}

void __cdecl ExpandAffine12ToMatrix4x4(const float* in, float* out) {
    out[0] = in[3];
    out[1] = in[4];
    out[2] = in[5];
    out[3] = 0;
    out[4] = in[6];
    out[5] = in[7];
    out[6] = in[8];
    out[7] = 0;
    out[8] = in[9];
    out[9] = in[10];
    out[10] = in[11];
    out[11] = 0;
    out[12] = in[0];
    out[13] = in[1];
    out[14] = in[2];
    out[15] = 1;
}

void __cdecl TransformPointMatrix4x4Smd(const float* m, const float* point, float* out) {
    float x = point[0], y = point[1], z = point[2];
    out[0] = z * m[8] + y * m[4] + x * m[0] + m[12];
    out[1] = z * m[9] + y * m[5] + x * m[1] + m[13];
    out[2] = z * m[10] + y * m[6] + x * m[2] + m[14];
}

void __cdecl TransformPointAffine12Smd(const float* m, const float* point, float* out) {
    float x = point[0], y = point[1], z = point[2];
    out[0] = z * m[9] + y * m[6] + x * m[3] + m[0];
    out[1] = z * m[10] + y * m[7] + x * m[4] + m[1];
    out[2] = z * m[11] + y * m[8] + x * m[5] + m[2];
}

void __cdecl MultiplyAffine12Transforms(const float* a, const float* b, float* out) {
    for (int i = 0; i < 3; ++i) {
        float x = a[3 + i], y = a[6 + i], z = a[9 + i];
        out[3 + i] = x * b[3] + z * b[5] + y * b[4];
        out[6 + i] = x * b[6] + z * b[8] + y * b[7];
        out[9 + i] = x * b[9] + z * b[11] + y * b[10];
    }
    float tx = b[0], ty = b[1], tz = b[2];
    out[0] = tz * a[9] + tx * a[3] + ty * a[6] + a[0];
    out[1] = tz * a[10] + ty * a[7] + tx * a[4] + a[1];
    out[2] = tz * a[11] + ty * a[8] + tx * a[5] + a[2];
}
}
