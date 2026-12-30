#include "ogl_smm.h"

// Each output record reserves eight floats. Only XYZ are written here.
void OGLSmmMeshRenderElement::BlendCompressedMeshVertexPositions(
        int count, OGLSmmVertex* first, OGLSmmVertex* second, OGLSmmVertex* unused,
        float* output, float* offset, float* scale0, float* scale1) {
    for (int i = 0; i < count; ++i) {
        output[i*8]     = first[i].position[0] * scale0[0] + second[i].position[0] * scale1[0] + offset[0];
        output[i*8 + 1] = first[i].position[1] * scale0[1] + second[i].position[1] * scale1[1] + offset[1];
        output[i*8 + 2] = first[i].position[2] * scale0[2] + second[i].position[2] * scale1[2] + offset[2];
    }
}
