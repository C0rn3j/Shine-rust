#include "ogl_calls.h"
#include "ogl_material.h"
#include "ogl_renderer.h"

extern "C" OGLRenderer* g_pRenderer;

static inline void ClearMaterial(uint side, float* zero) {
    glMaterialf(side, 0x1601, 0);
    glMaterialfv(side, 0x1200, zero);
    glMaterialfv(side, 0x1201, zero);
    glMaterialfv(side, 0x1202, zero);
    glMaterialfv(side, 0x1600, zero);
}

#define SET_MATERIAL(side, colors) \
    glMaterialfv(side, 0x1200, &colors.ambient.r); \
    glMaterialfv(side, 0x1201, &colors.diffuse.r); \
    glMaterialfv(side, 0x1202, &colors.specular.r); \
    glMaterialfv(side, 0x1600, &colors.emission.r); \
    glMaterialf(side, 0x1601, colors.shininess)

void OGLRenderer::ConfigureOpenGLStateTable(void* state, int enable) {
    if (!enable) {
        float zero[4];
        zero[0] = zero[1] = zero[2] = zero[3] = 0;
        glDisable(0xb57);
        ClearMaterial(0x404, zero);
        ClearMaterial(0x405, zero);
        g_pRenderer->ApplyOpenGLDynamicLights(0);
        return;
    }
    OGLLightMaterial* material = (OGLLightMaterial*)state;
    switch (material->side_mode) {
    case 0:
        SET_MATERIAL(0x404, material->front);
        glLightModeli(0xb52, 0);
        break;
    case 1:
        SET_MATERIAL(0x405, material->back);
        glLightModeli(0xb52, 0);
        break;
    case 2:
        SET_MATERIAL(0x404, material->front);
        SET_MATERIAL(0x405, material->back);
        glLightModeli(0xb52, 1);
        break;
    }
    glEnable(0xb57);
    g_pRenderer->ApplyOpenGLDynamicLights(1);
}
#undef SET_MATERIAL
