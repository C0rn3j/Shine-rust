#include "ogl_smm.h"

OGLSmmModel::OGLSmmModel() : OGLModelBase(3) {
    vertex_count = 0;
    mesh = 0;
    effector = 0;
    fog_volume_index = 0;
    next_lod = 0;
}

OGLSmmModel::~OGLSmmModel() {
    if (mesh) {
        // VC6 passes 3 to the virtual deleting destructor here.
        delete[] mesh;
        mesh = 0;
    }
    for (int i = 0; i < frames.count; ++i)
        delete frames[i].compressed_vertices;
}

OGLSmmMeshRenderElement::~OGLSmmMeshRenderElement() {}
