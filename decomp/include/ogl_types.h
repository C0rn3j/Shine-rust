#ifndef SHINE_DECOMP_OGL_TYPES_H
#define SHINE_DECOMP_OGL_TYPES_H

typedef unsigned char uchar;
typedef unsigned int uint;

struct OGLPlane {
    float normal[3];
    float distance;
    uchar axial_type;
    uchar sign_bits;
    uchar normal_table_index;
    uchar _pad;
};

// VC6-compatible compile-time size check for OGLPlane (20 bytes).
typedef char OGLPlane_size_check[(sizeof(OGLPlane) == 20) ? 1 : -1];

struct OGLVec3 {
    float flX;
    float flY;
    float flZ;

    OGLVec3() {}
    OGLVec3(float x, float y, float z) : flX(x), flY(y), flZ(z) {}
    OGLVec3& SetThreeWordComponents(float x, float y, float z);
    OGLVec3& CopyThreeWordsProcedural(const OGLVec3&);
    float Vector3LengthProcedural() const;
    OGLVec3 SubtractVector3ToOutput(const OGLVec3&) const;
    OGLVec3 AddVector3ToOutput(const OGLVec3&) const;
};

typedef char OGLVec3_size_check[(sizeof(OGLVec3) == 12) ? 1 : -1];

struct OGLMatrix4x4 {
    float v[16];
    OGLMatrix4x4& SetMatrix4x4Words(float, float, float, float, float, float, float, float,
                                   float, float, float, float, float, float, float, float);
    OGLVec3 TransformPointMatrix4x4Procedural(const OGLVec3&) const;
};

struct OGLTransformDecomposition {
    float translation[3];
    float scale[3];
    float euler[3];
    float quaternion_wxyz[4];
    float basis[9];
};

typedef char OGLTransformDecomposition_size_check[(sizeof(OGLTransformDecomposition) == 88) ? 1 : -1];

#endif
