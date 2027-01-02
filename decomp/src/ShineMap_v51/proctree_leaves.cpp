#include "../ShineMap/proctree.h"

// @va name=ProcTree_ResetState v51=0x00447460
ProcDetailMesh::ProcDetailMesh(BakeEffector* effect, int param, float size)
    : leaves(effect), leaf_size(size), param1c(param), quad_count(0), scale(1.0) {
    kind = 13;
    active = 1;
}

// @va name=ProcTree_FreeBranchMesh v51=0x00447a20
ProcDetailMesh::~ProcDetailMesh() {
}

void ProcDetailMesh::Slot04() {}
void ProcDetailMesh::Slot28(void*, void*) {}
void ProcDetailMesh::Slot2c() {}

// @va name=ProcTree_EmitBranchGeometry v51=0x004474f0
void ProcDetailMesh::AppendTipGeometry(const ProcMatrix4x4& transform, float tree_scale) {
    ProcUV uv[4] = {{1, 1}, {0, 1}, {0, 0}, {1, 0}};
    ProcVec3 corners[4] = {
        ProcVec3(0, (float)(-1.0 * leaf_size), 0),
        ProcVec3(0, leaf_size, 0),
        ProcVec3(0, leaf_size, 2 * leaf_size),
        ProcVec3(0, (float)(-1.0 * leaf_size), 2 * leaf_size)
    };
    ++quad_count;
    ProcVec3 normal;
    normal.Set(transform.v[0], transform.v[1], transform.v[2]);
    normals.Append(normal);
#define APPEND_CORNER(i) { \
    texcoords.Append(uv[i]); \
    colors.Append(0xffffffff); \
    ProcVec3 point; \
    point.Copy(transform.TransformPoint(corners[i])); \
    ScaleVector3Procedural(&point.flX, tree_scale, &point.flX); \
    positions.Append(point); \
}
    APPEND_CORNER(0)
    APPEND_CORNER(1)
    APPEND_CORNER(2)
    APPEND_CORNER(3)
#undef APPEND_CORNER
}

// @va name=ProcTree_GeomHelperA v51=0x00447950
extern "C" void __cdecl ScaleVector3Procedural(float* src, float scale, float* dst) {
    dst[0] = scale * src[0];
    dst[1] = scale * src[1];
    dst[2] = scale * src[2];
}

// @va name=ProcTree_GeomHelperB v51=0x00447980
ProcVec3& ProcVec3::Set(float x, float y, float z) {
    flX = x;
    flY = y;
    flZ = z;
    return *this;
}

// @va name=ProcTree_GeomHelperC v51=0x004479a0
ProcVec3& ProcVec3::Copy(const ProcVec3& src) {
    flX = src.flX;
    flY = src.flY;
    flZ = src.flZ;
    return *this;
}

// @va name=ProcTree_GeomHelperD v51=0x004479c0
ProcVec3 ProcMatrix4x4::TransformPoint(const ProcVec3& p) const {
    return ProcVec3(v[8] * p.flZ + v[4] * p.flY + p.flX * v[0] + v[12],
                    v[9] * p.flZ + v[1] * p.flX + v[5] * p.flY + v[13],
                    v[10] * p.flZ + v[2] * p.flX + v[6] * p.flY + v[14]);
}
