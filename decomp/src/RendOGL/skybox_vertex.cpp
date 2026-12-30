#include "ogl_view.h"

extern "C" {
extern int g_aSkybox_axis_table[6][3];
}

// 0x200700d0: BuildSkyboxFaceVertex
extern "C" void __stdcall BuildSkyboxFaceVertex(float face_s, float face_t, int face_index, float* vertex_out) {
    float b[3], v[3];
    b[0] = face_s * 16384.0f;
    b[1] = face_t * 16384.0f;
    b[2] = 16384.0f;
    int* row = g_aSkybox_axis_table[face_index];
    for (int j = 0; j < 3; ++j) {
        int axis = row[j];
        if (axis < 0)
            v[j] = -b[-axis - 1];
        else
            v[j] = b[axis - 1];
    }
    float s = (float)((face_s + 1.0f) * 0.5);
    face_t = (float)((face_t + 1.0f) * 0.5);
    if (s < 0.0125f) s = 0.0125f;
    else if (s > 0.9875f) s = 0.9875f;
    if (face_t < 0.0125) face_t = 0.0125f;
    else if (face_t > 0.9875f) face_t = 0.9875f;
    if (v[2] < 0.0f)
        v[2] = -4096.0f;
    else
        v[2] = 12288.0f;
    vertex_out[0] = v[0] * 0.0625f;
    vertex_out[1] = v[1] * 0.0625f;
    vertex_out[2] = v[2] * 0.0625f;
    vertex_out[0] += g_OGLViewState.aOrigin[0];
    vertex_out[1] += g_OGLViewState.aOrigin[1];
    vertex_out[2] += g_OGLViewState.aOrigin[2];
    vertex_out[3] = s;
    vertex_out[4] = 1.0f - face_t;
}
