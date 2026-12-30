#include "ogl_branch.h"

OGLMeshBranch::OGLMeshBranch(OGLProceduralBranch* settings, OGLStripMesh* mesh,
    OGLProceduralBranchDetailMesh* leaves, OGLProceduralRandomTreeNode* random_node)
    : first(0), second(0) {
    children[0] = 0;
    children[1] = 0;
    OGLMatrix4x4 identity;
    identity.v[0] = 1; identity.v[1] = 0; identity.v[2] = 0; identity.v[3] = 0;
    identity.v[4] = 0; identity.v[5] = 1; identity.v[6] = 0; identity.v[7] = 0;
    identity.v[8] = 0; identity.v[9] = 0; identity.v[10] = 1; identity.v[11] = 0;
    identity.v[12] = 0; identity.v[13] = 0; identity.v[14] = 0; identity.v[15] = 1;
    BuildProceduralBranchMeshRecursive(settings, mesh, leaves, random_node, identity, 0, 0, 1, 0);

    int segments = mesh->strip_width;
    float step = settings->step;
    for (int i = 0; i < segments + 1; ++i) {
        OGLMeshUV sample;
        sample.u = mesh->circle_samples[i].u;
        sample.v = mesh->circle_samples[i].v;
        OGLVec3 normal(sample.u, sample.v, 0.5f);
        OGLVec3 position((float)(sample.u * step * 1.5), (float)(sample.v * step * 1.5), -0.5f);
        OGLMeshUV uv;
        uv.u = (float)(i * (1.0 / segments));
        uv.v = (float)(-step - 0.5);
        mesh->AppendProceduralMeshIndex(first[i]);
        mesh->AppendProceduralMeshIndex(
            mesh->AppendProceduralMeshVertex(normal, uv, position, settings->tree_scale));
    }
}

OGLMatrix4x4 OGLProceduralQuaternion::QuaternionToMatrix4x4Procedural() const {
    OGLMatrix4x4 out;
    out.v[0] = (float)(1.0 + 2.0 * (-y*y - z*z));
    out.v[1] = (float)(2.0 * (x*y + z*w));
    out.v[2] = (float)(2.0 * (x*z - y*w));
    out.v[3] = 0;
    out.v[4] = (float)(2.0 * (x*y - z*w));
    out.v[5] = (float)(1.0 + 2.0 * (-x*x - z*z));
    out.v[6] = (float)(2.0 * (y*z + x*w));
    out.v[7] = 0;
    out.v[8] = (float)(2.0 * (x*z + y*w));
    out.v[9] = (float)(2.0 * (y*z - x*w));
    out.v[10] = (float)(1.0 + 2.0 * (-x*x - y*y));
    out.v[11] = 0;
    out.v[12] = out.v[13] = out.v[14] = 0;
    out.v[15] = 1;
    return out;
}
