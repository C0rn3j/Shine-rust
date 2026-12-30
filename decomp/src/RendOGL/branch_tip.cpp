#include "ogl_procedural_mesh.h"

extern "C" void __cdecl ScaleVector3Procedural(float*, float, float*);

// Each tip has one normal and four vertices in the local YZ plane.
void OGLProceduralBranchDetailMesh::AppendProceduralBranchTipGeometry(
    const OGLMatrix4x4& transform, float tree_scale) {
    OGLMeshUV uv[4] = {{1, 1}, {0, 1}, {0, 0}, {1, 0}};
    OGLVec3 corners[4] = {
        OGLVec3(0, (float)(-1.0 * leaf_size), 0),
        OGLVec3(0, leaf_size, 0),
        OGLVec3(0, leaf_size, 2 * leaf_size),
        OGLVec3(0, (float)(-1.0 * leaf_size), 2 * leaf_size)
    };
    ++quad_count;
    OGLVec3 normal;
    normal.SetThreeWordComponents(transform.v[0], transform.v[1], transform.v[2]);
    normals.Append(normal);
#define APPEND_CORNER(i) { \
    texcoords.Append(uv[i]); \
    colors.Append(0xffffffff); \
    OGLVec3 point; \
    point.CopyThreeWordsProcedural(transform.TransformPointMatrix4x4Procedural(corners[i])); \
    ScaleVector3Procedural(&point.flX, tree_scale, &point.flX); \
    positions.Append(point); \
}
    APPEND_CORNER(0)
    APPEND_CORNER(1)
    APPEND_CORNER(2)
    APPEND_CORNER(3)
#undef APPEND_CORNER
}
