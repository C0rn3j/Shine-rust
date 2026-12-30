#include "ogl_surface_elements.h"
#include "ogl_render_key.h"

extern "C" {
extern int DAT_203c0760[4];
}

OGLClientEffect* OGLWorldModelRenderElement::CloneRenderElementBase() {
    OGLWorldModelRenderElement* copy = new OGLWorldModelRenderElement;
    *copy = *this;
    return copy;
}

OGLWorldModelRenderElement::~OGLWorldModelRenderElement() {
    if (vertices) delete[] vertices;
    if (indices) delete[] indices;
    if (auxiliary) delete[] auxiliary;
    if (normals) delete[] normals;
}

void OGLWorldModelRenderElement::QueueSurfaceWithLights(OGLBspSurfaceLightmap* surface, uint) {
    QueueSurface(surface);
}

void OGLWorldModelRenderElement::QueueSurface(OGLBspSurfaceLightmap* surface) {
    ++DAT_203c0760[0];
    int result = ClassifySphereAgainstViewFrustum(center, radius);
    if (result == 2) return;
    if (result == 1 && ClassifyTransformedBoundsAgainstFrustum(mins) == 2) return;
    int fog = surface->fog;
    OGLEffector* effect = surface->effector;
    uint index = g_render_key_queue_count++ & 0xffff;
    g_aRender_key_queue[index].key = effect->render_sort_key | (fog << 1);
    g_aRender_key_queue[index].element = (uint)this;
}

OGLSkyZoneRenderElement::~OGLSkyZoneRenderElement() {
    if (pixels) delete[] pixels;
}

int OGLSkyZoneRenderElement::ParseParameters(OGLEffector*, char*) {
    return 1;
}
