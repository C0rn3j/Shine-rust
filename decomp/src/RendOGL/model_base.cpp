#include "ogl_model.h"
#include "ogl_renderer.h"

OGLModelBase::~OGLModelBase() {}

OGLInlineBrushModel::OGLInlineBrushModel() : OGLModelBase(6) {
    bounds_min[0] = bounds_min[1] = bounds_min[2] = 0;
    bounds_max[0] = bounds_max[1] = bounds_max[2] = 0;
}

OGLInlineBrushModel::~OGLInlineBrushModel() {}

extern "C" {
extern OGLRenderer* g_pRenderer;

int __cdecl LoadModelAndGetRegistryIndex(char* name) {
    OGLModelBase* model = (OGLModelBase*)g_pRenderer->LoadModelByNameWithInvertedFlag(name, 1);
    return model ? model->registry_index : 0;
}
}
