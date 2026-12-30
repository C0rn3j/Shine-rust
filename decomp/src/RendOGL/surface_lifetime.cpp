#include "ogl_surface_elements.h"

// Both clones copy the buffer pointers, including the collision mesh on curves.
OGLClientEffect* OGLFaceRenderElement::CloneRenderElementBase() {
    OGLFaceRenderElement* copy = new OGLFaceRenderElement;
    *copy = *this;
    return copy;
}

OGLFaceRenderElement::~OGLFaceRenderElement() {
    if (vertices) delete[] vertices;
    if (indices) delete[] indices;
    if (auxiliary) delete[] auxiliary;
}

inline OGLPatchCollisionMesh::~OGLPatchCollisionMesh() {
    if (planes) {
        delete[] planes;
        planes = 0;
    }
    if (facets) {
        delete[] facets;
        facets = 0;
    }
}

OGLCurveRenderElement::~OGLCurveRenderElement() {
    if (vertices) {
        delete[] vertices;
        vertices = 0;
    }
    if (collision_mesh) {
        delete collision_mesh;
        collision_mesh = 0;
    }
    if (lod_errors[0]) {
        delete[] lod_errors[0];
        lod_errors[0] = 0;
    }
    if (lod_errors[1]) {
        delete[] lod_errors[1];
        lod_errors[1] = 0;
    }
}

OGLClientEffect* OGLCurveRenderElement::CloneRenderElementBase() {
    OGLCurveRenderElement* copy = new OGLCurveRenderElement;
    *copy = *this;
    return copy;
}
