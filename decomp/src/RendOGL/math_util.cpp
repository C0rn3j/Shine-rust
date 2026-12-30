#include "ogl_types.h"

extern "C" {

// External 162-entry normal lookup table at 0x2009c0dc in RendOGL.dll.
extern float g_aNormalTable[162][3];

// External matrix decomposition helper at 0x20001130 in RendOGL.dll.
extern void __cdecl DecomposeMatrixTransform(float* matrix, OGLTransformDecomposition* result, const char* order);

// Inline x87 intrinsics matching MSVC 6.0 /Oi codegen without CRT headers.
extern double __cdecl fabs(double);
extern double __cdecl sqrt(double);
extern double __cdecl sin(double);
extern double __cdecl cos(double);
#pragma intrinsic(fabs, sqrt, sin, cos)

// 0x20001970: ExtractMatrixTransformComponents
int __cdecl ExtractMatrixTransformComponents(
    float* pMatrix,
    float* pOut_scale,
    float* pOut_rot,
    float* pOut_trans,
    float* pOut_shear
) {
    OGLTransformDecomposition decomp;
    if (pMatrix != 0) {
        DecomposeMatrixTransform(pMatrix, &decomp, "xyz");
        if (pOut_scale != 0) {
            pOut_scale[0] = decomp.translation[0];
            pOut_scale[1] = decomp.translation[1];
            pOut_scale[2] = decomp.translation[2];
        }
        if (pOut_rot != 0) {
            pOut_rot[0] = decomp.scale[0];
            pOut_rot[1] = decomp.scale[1];
            pOut_rot[2] = decomp.scale[2];
        }
        if (pOut_trans != 0) {
            pOut_trans[0] = decomp.quaternion_wxyz[0];
            pOut_trans[1] = decomp.quaternion_wxyz[1];
            pOut_trans[2] = decomp.quaternion_wxyz[2];
            pOut_trans[3] = decomp.quaternion_wxyz[3];
        }
        if (pOut_shear != 0) {
            pOut_shear[0] = decomp.euler[0];
            pOut_shear[1] = decomp.euler[1];
            pOut_shear[2] = decomp.euler[2];
        }
        return 1;
    }
    return 0;
}

// 0x20001a20: FindBestNormalTableIndex
int __cdecl FindBestNormalTableIndex(float* pfNormal) {
    if (pfNormal == 0)
        return 0;

    float bestDot = 0.0f;
    int bestIndex = 0;
    for (int i = 0; i < 162; i++) {
        float dot = (float)(pfNormal[0] * g_aNormalTable[i][0]
                  + pfNormal[1] * g_aNormalTable[i][1]
                  + pfNormal[2] * g_aNormalTable[i][2]);
        if (dot > bestDot) {
            bestDot = dot;
            bestIndex = i;
        }
    }
    return bestIndex;
}

// Forward declarations for RotateVectorAroundAxis.
void __cdecl SubtractScaledAxisComponent(float* pOut_vec, float* pSrc_vec, float* pAxis);
void __cdecl MultiplyMatrix3x3(float* a, float* b, float* out);
void* __cdecl memcpy(void*, const void*, uint);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memcpy, memset)

// 0x20001a80: RotateVectorAroundAxis
// Note: in Ghidra parameter names are shifted: pSrc_vec is the axis, pAxis is the input vector.
void __cdecl RotateVectorAroundAxis(float* pOut_vec, float* pAxis, float* pVec, float flAngle) {
    float axis[3];
    axis[0] = pAxis[0];
    axis[1] = pAxis[1];
    axis[2] = pAxis[2];

    float u[3];
    {
        int minAxis = 0;
        float minAbs = 1.0f;
        for (int i = 0; i < 3; i++) {
            if (fabs(pAxis[i]) < minAbs) {
                minAxis = i;
                minAbs = (float)fabs(pAxis[i]);
            }
        }

        float basis[3];
        basis[2] = 0.0f;
        basis[1] = 0.0f;
        basis[0] = 0.0f;
        basis[minAxis] = 1.0f;
        SubtractScaledAxisComponent(u, basis, pAxis);
        float len = (float)sqrt(u[0] * u[0] + u[1] * u[1] + u[2] * u[2]);
        if (len != 0.0f) {
            float invLen = 1.0f / len;
            u[0] = invLen * u[0];
            u[1] = invLen * u[1];
            u[2] = invLen * u[2];
        }
    }

    float cross[3];
    cross[0] = u[1] * axis[2] - u[2] * axis[1];
    cross[1] = u[2] * axis[0] - u[0] * axis[2];
    cross[2] = u[0] * axis[1] - u[1] * axis[0];

    float m[9];
    m[0] = u[0];
    m[3] = u[1];
    m[6] = u[2];
    m[1] = cross[0];
    m[4] = cross[1];
    m[7] = cross[2];
    m[2] = axis[0];
    m[5] = axis[1];
    m[8] = axis[2];

    float mt[9];
    memcpy(mt, m, sizeof(m));
    mt[1] = m[3];
    mt[2] = m[6];
    mt[3] = m[1];
    mt[5] = m[7];
    mt[6] = m[2];
    mt[7] = m[5];

    float rot[9];
    memset(rot, 0, sizeof(rot));
    double rad = flAngle * 3.141592653589793;
    rad /= 180.0;
    rot[8] = 1.0f;
    float c = (float)cos(rad);
    rot[0] = c;
    float s = (float)sin(rad);
    rot[1] = s;
    rot[4] = c;
    rot[3] = -s;

    float tmp[9];
    float mat[9];
    MultiplyMatrix3x3(m, rot, tmp);
    MultiplyMatrix3x3(tmp, mt, mat);

    for (int j = 0; j < 3; j++) {
        pOut_vec[j] = mat[j * 3 + 0] * pVec[0]
                    + mat[j * 3 + 1] * pVec[1]
                    + mat[j * 3 + 2] * pVec[2];
    }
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
int __cdecl ClassifyBoundsAgainstPlane(float* mins, float* maxs, OGLPlane* plane) {
    int sides;
    if (plane->axial_type < 3) {
        if (plane->distance <= mins[plane->axial_type])
            return 1;
        return plane->distance >= maxs[plane->axial_type] ? 2 : 3;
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

    sides = 0;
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

static const float g_aIdentity4x4[16] = {
    1.0f, 0.0f, 0.0f, 0.0f,
    0.0f, 1.0f, 0.0f, 0.0f,
    0.0f, 0.0f, 1.0f, 0.0f,
    0.0f, 0.0f, 0.0f, 1.0f
};

// 0x20002230: InvertMatrix4x4
// Note: in Ghidra parameter names are swapped: first arg is input, second is output.
void __cdecl InvertMatrix4x4(float* in_matrix, float* out_matrix) {
    if (in_matrix[3] == 0.0 && in_matrix[7] == 0.0 && in_matrix[11] == 0.0 && in_matrix[15] == 1.0) {
        float c0 = in_matrix[5] * in_matrix[10] - in_matrix[9] * in_matrix[6];
        float c1 = in_matrix[9] * in_matrix[2] - in_matrix[1] * in_matrix[10];
        float c2 = in_matrix[1] * in_matrix[6] - in_matrix[2] * in_matrix[5];
        float det = c0 * in_matrix[0] + c1 * in_matrix[4] + c2 * in_matrix[8];
        if (det == 0.0f) {
            for (int i = 0; i < 16; i++)
                out_matrix[i] = g_aIdentity4x4[i];
            return;
        }
        float invDet = 1.0f / det;
        float tmp[16];
        tmp[0] = invDet * c0;
        tmp[1] = invDet * c1;
        tmp[2] = invDet * c2;
        tmp[3] = 0.0f;
        float s0 = invDet * in_matrix[0];
        float s1 = invDet * in_matrix[4];
        float s2 = invDet * in_matrix[8];
        float s3 = invDet * in_matrix[12];
        tmp[4] = s2 * in_matrix[6] - s1 * in_matrix[10];
        tmp[5] = s0 * in_matrix[10] - s2 * in_matrix[2];
        tmp[6] = s1 * in_matrix[2] - s0 * in_matrix[6];
        tmp[7] = 0.0f;
        tmp[8] = s1 * in_matrix[9] - s2 * in_matrix[5];
        float f = s0 * in_matrix[9] - s2 * in_matrix[1];
        tmp[9] = -f;
        tmp[10] = s0 * in_matrix[5] - s1 * in_matrix[1];
        tmp[11] = 0.0f;
        float t0 = s1 * in_matrix[13] - s3 * in_matrix[5];
        float t1 = s2 * in_matrix[13] - s3 * in_matrix[9];
        float t2 = s3 * in_matrix[1] - s0 * in_matrix[13];
        tmp[12] = -(tmp[8] * in_matrix[14] + (t1 * in_matrix[6] - t0 * in_matrix[10]));
        tmp[13] = t2 * in_matrix[10] + f * in_matrix[14] + t1 * in_matrix[2];
        tmp[14] = -(t2 * in_matrix[6] + tmp[10] * in_matrix[14] + t0 * in_matrix[2]);
        tmp[15] = 1.0f;
        for (int i = 0; i < 16; i++)
            out_matrix[i] = tmp[i];
        return;
    }

    // General 2x2 block inversion (Strassen/Schur complement).
    float invA = 1.0f / (in_matrix[5] * in_matrix[0] - in_matrix[4] * in_matrix[1]);
    float a00 = invA * in_matrix[5];
    float a01 = -(invA * in_matrix[4]);
    float a10 = -(invA * in_matrix[1]);
    float a11 = invA * in_matrix[0];

    float p00 = a00 * in_matrix[2] + a10 * in_matrix[6];
    float p01 = a01 * in_matrix[2] + a11 * in_matrix[6];
    float p10 = a00 * in_matrix[3] + a10 * in_matrix[7];
    float p11 = a01 * in_matrix[3] + a11 * in_matrix[7];

    float q00 = a00 * in_matrix[8] + a01 * in_matrix[9];
    float q01 = a01 * in_matrix[13] + a00 * in_matrix[12];
    float q10 = a10 * in_matrix[8] + a11 * in_matrix[9];
    float q11 = a11 * in_matrix[13] + a10 * in_matrix[12];

    float r00 = (q00 * in_matrix[2] + q10 * in_matrix[6]) - in_matrix[10];
    float r01 = (q01 * in_matrix[2] + q11 * in_matrix[6]) - in_matrix[14];
    float r10 = (q00 * in_matrix[3] + q10 * in_matrix[7]) - in_matrix[11];
    float r11 = (q01 * in_matrix[3] + q11 * in_matrix[7]) - in_matrix[15];

    float invR = 1.0f / (r11 * r00 - r10 * r01);
    float s00 = r11 * invR;
    float s01 = -(r01 * invR);
    float s10 = -(r10 * invR);
    float s11 = r00 * invR;

    out_matrix[8]  = s00 * q00 + s10 * q01;
    out_matrix[12] = s01 * q00 + s11 * q01;
    out_matrix[9]  = s00 * q10 + s10 * q11;
    out_matrix[13] = s01 * q10 + s11 * q11;

    float o2 = s00 * p00 + s01 * p10;
    float o6 = s00 * p01 + s01 * p11;
    float o3 = s10 * p00 + s11 * p10;
    float o7 = s10 * p01 + s11 * p11;
    out_matrix[2] = o2;
    out_matrix[6] = o6;
    out_matrix[3] = o3;
    out_matrix[7] = o7;

    out_matrix[0] = a00 - (o2 * q00 + o3 * q01);
    out_matrix[4] = a01 - (o6 * q00 + o7 * q01);
    out_matrix[1] = a10 - (o2 * q10 + o3 * q11);
    out_matrix[5] = a11 - (o6 * q10 + o7 * q11);

    out_matrix[10] = -s00;
    out_matrix[14] = -s01;
    out_matrix[11] = -s10;
    out_matrix[15] = -s11;
}

// 0x20002780: MultiplyMatrix4x4
void __cdecl MultiplyMatrix4x4(float* matrix_a, float* matrix_b, float* out_matrix) {
    for (int i = 0; i < 4; i++) {
        float a0 = matrix_a[i + 0];
        float a1 = matrix_a[i + 4];
        float a2 = matrix_a[i + 8];
        float a3 = matrix_a[i + 12];
        out_matrix[i + 0]  = a0 * matrix_b[0]  + a1 * matrix_b[1]  + a2 * matrix_b[2]  + a3 * matrix_b[3];
        out_matrix[i + 4]  = a0 * matrix_b[4]  + a1 * matrix_b[5]  + a2 * matrix_b[6]  + a3 * matrix_b[7];
        out_matrix[i + 8]  = a0 * matrix_b[8]  + a1 * matrix_b[9]  + a2 * matrix_b[10] + a3 * matrix_b[11];
        out_matrix[i + 12] = a0 * matrix_b[12] + a1 * matrix_b[13] + a2 * matrix_b[14] + a3 * matrix_b[15];
    }
}

// 0x20002850: AnglesToDirectionVectors
void __cdecl AnglesToDirectionVectors(float* pAngles, float* pOut_forward, float* pOut_right, float* pOut_up) {
    double degToRad = 0.017453292519943295;
    double angle = pAngles[1] * degToRad;
    double sy = sin(angle);
    double cy = cos(angle);
    angle = pAngles[0] * degToRad;
    double sp = sin(angle);
    double cp = cos(angle);
    angle = pAngles[2] * degToRad;
    double sr = sin(angle);
    double cr = cos(angle);

    if (pOut_forward != 0) {
        pOut_forward[0] = (float)(cp * cy);
        pOut_forward[1] = (float)(cp * sy);
        pOut_forward[2] = (float)(-sp);
    }
    if (pOut_right != 0) {
        pOut_right[0] = (float)(cr * sy - sr * sp * cy);
        pOut_right[1] = (float)((cr * cy + sr * sp * sy) * -1.0);
        pOut_right[2] = (float)(sr * cp * -1.0);
    }
    if (pOut_up != 0) {
        pOut_up[0] = (float)(sr * sy + cr * sp * cy);
        pOut_up[1] = (float)(cr * sp * sy - sr * cy);
        pOut_up[2] = (float)(cr * cp);
    }
}

} // extern "C"

// 0x20002830: OGLVec3::SetThreeWordComponents
OGLVec3& OGLVec3::SetThreeWordComponents(float x, float y, float z) {
    flX = x;
    flY = y;
    flZ = z;
    return *this;
}
