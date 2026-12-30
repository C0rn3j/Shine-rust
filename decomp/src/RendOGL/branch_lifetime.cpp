#include "ogl_branch.h"

extern "C" {
extern int g_nSpecial_non_gl_mode;
__declspec(dllimport) int __cdecl rand();
}

OGLMeshBranch::~OGLMeshBranch() {
    delete children[0];
    delete children[1];
    delete[] first;
    delete[] second;
}

OGLProceduralBranch::OGLProceduralBranch()
    : detail_level(31), step(0.12f), iterations((int)(rand() * (10.0f / 32768))),
      leaf_size(1.0f), fullness(0), spread(1.0f), twist(30.0f), decay(0.07f),
      needs_rebuild(0), detail_mesh(0), circular_mesh(0),
      random_tree(new OGLProceduralRandomTreeNode), unknown_5c(0), unknown_60(0),
      unknown_68(0), unknown_6c(0) {
    kind = 13;
    active |= 5;
    RebuildProceduralBranchGeometry();
}

OGLProceduralBranch::~OGLProceduralBranch() {
    delete detail_mesh;
    delete circular_mesh;
    delete random_tree;
}

void OGLProceduralBranch::CompileDisplayList() {
    if (g_nSpecial_non_gl_mode) return;
    if (circular_mesh) circular_mesh->CompileDisplayList();
    if (detail_mesh) detail_mesh->CompileDisplayList();
}
