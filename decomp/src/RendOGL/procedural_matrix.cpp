#include "ogl_types.h"

OGLMatrix4x4& OGLMatrix4x4::SetMatrix4x4Words(
    float a, float b, float c, float d, float e, float f, float g, float h,
    float i, float j, float k, float l, float m, float n, float o, float p) {
    v[0] = a;
    v[1] = b;
    v[2] = c;
    v[3] = d;
    v[4] = e;
    v[5] = f;
    v[6] = g;
    v[7] = h;
    v[8] = i;
    v[9] = j;
    v[10] = k;
    v[11] = l;
    v[12] = m;
    v[13] = n;
    v[14] = o;
    v[15] = p;
    return *this;
}

extern "C" OGLMatrix4x4* __cdecl MultiplyMatrix4x4Procedural(
    OGLMatrix4x4* result, const OGLMatrix4x4* a, const OGLMatrix4x4* b) {
    OGLMatrix4x4 product;
    for (int i = 0; i < 4; ++i) {
        for (int j = 0; j < 4; ++j) {
            float sum = 0;
            for (int k = 0; k < 4; ++k)
                sum += a->v[i * 4 + k] * b->v[k * 4 + j];
            product.v[i * 4 + j] = sum;
        }
    }
    *result = product;
    return result;
}

OGLVec3 OGLMatrix4x4::TransformPointMatrix4x4Procedural(const OGLVec3& p) const {
    return OGLVec3(v[8] * p.flZ + v[4] * p.flY + p.flX * v[0] + v[12],
                   v[9] * p.flZ + v[1] * p.flX + v[5] * p.flY + v[13],
                   v[10] * p.flZ + v[2] * p.flX + v[6] * p.flY + v[14]);
}
