#include "ogl_animation.h"

extern OGLTArray<OGLModelBase*> g_modelRegistry;

extern "C" {
OGLModelBase* __cdecl FindOrCreateModelByName(char*);

uint __cdecl FindAndLoadModelByName(char* name, int required) {
    try {
        OGLModelBase* model = FindOrCreateModelByName(name);
        if (!model) return 0;
        return model->LoadModelAndRelatedLods(required) ? (uint)model : 0;
    } OGL_CATCH("CModel::mfForName")
}

void __cdecl DestroyAnimationResourceRegistry() {
    OGLTArray<OGLSmdAnimationResource*>& registry = OGLSmdAnimationResource::registry;
    for (int i = 0; i < registry.count; ++i) {
        if (registry[i]) {
            delete registry[i];
            registry[i] = 0;
        }
    }
    registry.Free();
}

void __cdecl DestroyModelRegistry() {
    try {
        if (g_modelRegistry.count) {
            for (int i = 0; i < g_modelRegistry.count; ++i)
                if (g_modelRegistry[i]) delete g_modelRegistry[i];
            g_modelRegistry.Free();
            DestroyAnimationResourceRegistry();
        }
    } OGL_CATCH("CModel::mfClearAll")
}
}
