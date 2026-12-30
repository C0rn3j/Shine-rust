#include "ogl_flare.h"
#include "ogl_smd.h"

OGLLightFlareElement::~OGLLightFlareElement() {}
void OGLClientEffect::Slot04() {}
int OGLClientEffect::Slot08(uint, uint) { return 0; }
int OGLClientEffect::Slot0c(uint) { return 0; }
void OGLClientEffect::AccumulateLightMask(uint) {}
void OGLClientEffect::QueueSurface(OGLBspSurfaceLightmap*) {}
void OGLClientEffect::QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint) {}
void* OGLClientEffect::EmitInstance(int, int, int) { return 0; }

OGLClientEffect* OGLClientEffect::CloneRenderElementBase() {
    OGLClientEffect* copy = new OGLClientEffect;
    *copy = *this;
    return copy;
}

void OGLClientEffect::CopyRenderElementPlane(OGLPlane* plane) {
    plane->normal[0] = plane->normal[1] = 0;
    plane->normal[2] = 1;
    plane->distance = 0;
    *(uint*)&plane->axial_type = 0;
}

void OGLClientEffect::ComputeCenter(float* center) {
    center[0] = center[1] = center[2] = 0;
}

int OGLClientEffect::TransformElementMatrixRows(float*, float*, float*, float*, int) { return 0; }
int OGLClientEffect::UpdateStages(OGLEffector*, OGLSceneRenderEntry*, float) { return 1; }
void OGLClientEffect::DrawWithLayer(void*, OGLEffectorLayer*) {}
void OGLClientEffect::CompileDisplayList() {}
int OGLClientEffect::ParseParameters(OGLEffector*, char*) { return 1; }

// SMD's copy of the reset thunk only writes the shared vtable pointer.
extern "C" void* g_sOGLModelBaseVtable;
void __fastcall ResetSmdRenderElementBaseVtable(OGLRenderElementBase* self) {
    *(void***)self = &g_sOGLModelBaseVtable;
}
