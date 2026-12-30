#include "ogl_surface_elements.h"

extern "C" {
extern int g_nSpecial_non_gl_mode;
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

void OGLBspModel::AllocateBspFaceVertexAuxiliaryArrays() {
    for (int i = 0; i < surface_count; ++i) {
        OGLBspSurfaceLightmap* surface = &surfaces[i];
        OGLFaceRenderElement* face = (OGLFaceRenderElement*)surface->element;
        if (!face || face->kind != 1) continue;
        OGLEffector* effect = surface->effector;
        if (!effect || !effect->vertex_deformations.count || !(effect->flags & 0x8000)) continue;
        face->auxiliary = new uchar[face->vertex_count * 4];
        memset(face->auxiliary, 0, face->vertex_count * 4);
    }
}

void OGLBspModel::PrepareBspSurfaceMaterials() {
    try {
        ResolveBspSurfaceMaterials();
        if (!g_nSpecial_non_gl_mode) AllocateBspFaceVertexAuxiliaryArrays();
    } OGL_CATCH("CModelBsp::mfPostLoad")
}
