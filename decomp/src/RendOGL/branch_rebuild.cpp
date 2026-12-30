#include "ogl_branch.h"

extern "C" double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

static inline void ExpandBranchBounds(float* low, float* high, const float* p) {
    for (int axis = 0; axis < 3; ++axis) {
        float value = p[axis];
        if (value < low[axis]) low[axis] = value;
        if (value > high[axis]) high[axis] = value;
    }
}

void OGLProceduralBranch::RebuildProceduralBranchGeometry() {
    if (!needs_rebuild) return;
    needs_rebuild = 0;
    delete detail_mesh;
    detail_mesh = new OGLProceduralBranchDetailMesh(leaves, 7, leaf_size);
    delete circular_mesh;
    circular_mesh = new OGLStripMesh(bark, 6);
    for (int i = 0; i < iterations; ++i) {
        delete random_tree;
        random_tree = new OGLProceduralRandomTreeNode;
        needs_rebuild = 1;
    }
    OGLMeshBranch root(this, circular_mesh, detail_mesh, random_tree);
    detail_mesh->positions.Shrink();
    detail_mesh->colors.Shrink();
    circular_mesh->positions.Shrink();
    circular_mesh->normals.Shrink();
    circular_mesh->indices.Shrink();
    circular_mesh->texcoords.Shrink();
    CompileDisplayList();
    float *low = mins, *high = maxs;
    low[0] = low[1] = low[2] = 99999;
    high[0] = high[1] = high[2] = -99999;
    for (i = 0; i < circular_mesh->positions.count; ++i)
        ExpandBranchBounds(low, high, &circular_mesh->positions[i].flX);
    for (i = 0; i < detail_mesh->positions.count; ++i)
        ExpandBranchBounds(low, high, &detail_mesh->positions[i].flX);
    center[0] = (float)((low[0] + high[0]) * 0.5);
    center[1] = (float)((low[1] + high[1]) * 0.5);
    center[2] = (float)((low[2] + high[2]) * 0.5);
    float x = low[0] - center[0], y = low[1] - center[1], z = low[2] - center[2];
    radius = (float)sqrt(x*x + y*y + z*z);
}
