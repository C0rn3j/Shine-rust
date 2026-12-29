#include "ogl_types.h"

extern "C" {

// External 162-entry normal lookup table at 0x2009c0dc in RendOGL.dll.
extern float g_aNormalTable[162][3];

// 0x20001a20: FindBestNormalTableIndex
int __cdecl FindBestNormalTableIndex(float* pfNormal) {
    if (pfNormal == 0)
        return 0;

    float bestDot = 0.0f;
    int bestIndex = 0;
    for (int i = 0; i < 162; i++) {
        float dot = pfNormal[1] * g_aNormalTable[i][1]
                  + pfNormal[0] * g_aNormalTable[i][0]
                  + pfNormal[2] * g_aNormalTable[i][2];
        if (dot > bestDot) {
            bestDot = dot;
            bestIndex = i;
        }
    }
    return bestIndex;
}

// 0x20001cf0: SubtractScaledAxisComponent
void __cdecl SubtractScaledAxisComponent(float* pOut_vec, float* pSrc_vec, float* pAxis) {
    float invLenSq = 1.0f / (pAxis[0] * pAxis[0] + pAxis[1] * pAxis[1] + pAxis[2] * pAxis[2]);
    float dot = (pSrc_vec[0] * pAxis[0] + pSrc_vec[1] * pAxis[1] + pSrc_vec[2] * pAxis[2]) * invLenSq;
    float scaled[3];
    scaled[0] = pAxis[0] * invLenSq;
    scaled[1] = pAxis[1] * invLenSq;
    scaled[2] = pAxis[2] * invLenSq;
    pOut_vec[0] = pSrc_vec[0] - scaled[0] * dot;
    pOut_vec[1] = pSrc_vec[1] - scaled[1] * dot;
    pOut_vec[2] = pSrc_vec[2] - scaled[2] * dot;
}

// Inline x87 fabs/sqrt matching MSVC 6.0 /Oi codegen without CRT headers.
extern double __cdecl fabs(double);
extern double __cdecl sqrt(double);
#pragma intrinsic(fabs, sqrt)

// 0x20001d80: BuildPerpendicularVectorCandidate
void __cdecl BuildPerpendicularVectorCandidate(float* out_vec, float* in_vec) {
    int minAxis = 0;
    float minAbs = 1.0f;
    for (int i = 0; i < 3; i++) {
        if (fabs(in_vec[i]) < minAbs) {
            minAxis = i;
            minAbs = (float)fabs(in_vec[i]);
        }
    }
    float basis[3];
    basis[2] = 0.0f;
    basis[1] = 0.0f;
    basis[0] = 0.0f;
    basis[minAxis] = 1.0f;

    SubtractScaledAxisComponent(out_vec, basis, in_vec);

    float len = (float)sqrt(out_vec[0] * out_vec[0] + out_vec[1] * out_vec[1] + out_vec[2] * out_vec[2]);
    if (len != 0.0f) {
        float invLen = 1.0f / len;
        out_vec[0] = invLen * out_vec[0];
        out_vec[1] = invLen * out_vec[1];
        out_vec[2] = invLen * out_vec[2];
    }
}

// 0x20001e50: MultiplyMatrix3x3
// Note: in Ghidra the parameter names are shifted (a, b, out).
void __cdecl MultiplyMatrix3x3(float* a, float* b, float* out) {
    out[0] = a[0] * b[0] + a[1] * b[3] + a[2] * b[6];
    out[1] = a[0] * b[1] + a[1] * b[4] + a[2] * b[7];
    out[2] = a[0] * b[2] + a[1] * b[5] + a[2] * b[8];

    out[3] = a[3] * b[0] + a[4] * b[3] + a[5] * b[6];
    out[4] = a[3] * b[1] + a[4] * b[4] + a[5] * b[7];
    out[5] = a[3] * b[2] + a[4] * b[5] + a[5] * b[8];

    out[6] = a[6] * b[0] + a[7] * b[3] + a[8] * b[6];
    out[7] = a[6] * b[1] + a[7] * b[4] + a[8] * b[7];
    out[8] = a[6] * b[2] + a[7] * b[5] + a[8] * b[8];
}

// 0x20001f40: ClassifyBoundsAgainstPlane (BoxOnPlaneSide)
uchar __cdecl ClassifyBoundsAgainstPlane(float* mins, float* maxs, OGLPlane* plane) {
    if (plane->axial_type < 3) {
        if (plane->distance <= mins[plane->axial_type])
            return 1;
        if (maxs[plane->axial_type] <= plane->distance)
            return 2;
        return 3;
    }

    float dist1, dist2;
    switch (plane->sign_bits) {
    case 0:
        dist1 = plane->normal[0] * maxs[0] + plane->normal[1] * maxs[1] + plane->normal[2] * maxs[2];
        dist2 = plane->normal[0] * mins[0] + plane->normal[1] * mins[1] + plane->normal[2] * mins[2];
        break;
    case 1:
        dist1 = plane->normal[0] * mins[0] + plane->normal[1] * maxs[1] + plane->normal[2] * maxs[2];
        dist2 = plane->normal[0] * maxs[0] + plane->normal[1] * mins[1] + plane->normal[2] * mins[2];
        break;
    case 2:
        dist1 = plane->normal[0] * maxs[0] + plane->normal[1] * mins[1] + plane->normal[2] * maxs[2];
        dist2 = plane->normal[0] * mins[0] + plane->normal[1] * maxs[1] + plane->normal[2] * mins[2];
        break;
    case 3:
        dist1 = plane->normal[0] * mins[0] + plane->normal[1] * mins[1] + plane->normal[2] * maxs[2];
        dist2 = plane->normal[0] * maxs[0] + plane->normal[1] * maxs[1] + plane->normal[2] * mins[2];
        break;
    case 4:
        dist1 = plane->normal[0] * maxs[0] + plane->normal[1] * maxs[1] + plane->normal[2] * mins[2];
        dist2 = plane->normal[0] * mins[0] + plane->normal[1] * mins[1] + plane->normal[2] * maxs[2];
        break;
    case 5:
        dist1 = plane->normal[0] * mins[0] + plane->normal[1] * maxs[1] + plane->normal[2] * mins[2];
        dist2 = plane->normal[0] * maxs[0] + plane->normal[1] * mins[1] + plane->normal[2] * maxs[2];
        break;
    case 6:
        dist1 = plane->normal[0] * maxs[0] + plane->normal[1] * mins[1] + plane->normal[2] * mins[2];
        dist2 = plane->normal[0] * mins[0] + plane->normal[1] * maxs[1] + plane->normal[2] * maxs[2];
        break;
    case 7:
        dist1 = plane->normal[0] * mins[0] + plane->normal[1] * mins[1] + plane->normal[2] * mins[2];
        dist2 = plane->normal[0] * maxs[0] + plane->normal[1] * maxs[1] + plane->normal[2] * maxs[2];
        break;
    default:
        dist1 = dist2 = 0.0f;
        break;
    }

    uchar sides = 0;
    if (dist1 >= plane->distance)
        sides = 1;
    if (dist2 < plane->distance)
        sides |= 2;
    return sides;
}

// 0x20002170: FindPositiveUnitNormalAxis
int __cdecl FindPositiveUnitNormalAxis(float* pfNormal) {
    if (pfNormal[0] == 1.0)
        return 0;
    if (pfNormal[1] == 1.0)
        return 1;
    if (pfNormal[2] == 1.0)
        return 2;
    return 3;
}

// 0x200021c0: SetPlaneNormalSignBits
void __cdecl SetPlaneNormalSignBits(OGLPlane* plane) {
    int bits = 0;
    for (int i = 0; i < 3; i++) {
        if (plane->normal[i] < 0.0f)
            bits |= 1 << i;
    }
    plane->sign_bits = (uchar)bits;
}

// 0x20002200: RoundUpPowerOfTwoPositive
int __cdecl RoundUpPowerOfTwoPositive(int nValue) {
    if (nValue <= 0)
        return 0;
    int bits = 0;
    int shift = 0;
    while (true) {
        if (nValue & 1)
            bits++;
        nValue >>= 1;
        if (nValue == 0)
            break;
        shift++;
    }
    if (bits > 1)
        shift++;
    return 1 << shift;
}

} // extern "C"
