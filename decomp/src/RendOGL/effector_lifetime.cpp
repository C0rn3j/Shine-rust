#include "ogl_effector.h"
#include "ogl_shader_eval.h"

extern "C" void __cdecl UnregisterAndDeleteEffector(OGLEffector* effect) {
    g_effectorRegistry[effect->index] = 0;
    delete effect;
}

extern "C" void __cdecl ClearEffectorRegistry() {
    try {
        if (g_Effector_manager.initialized && g_nEffector_count) {
            for (int i = 0; i < g_nEffector_count; ++i) {
                if (g_effectorRegistry[i]) {
                    UnregisterAndDeleteEffector(g_effectorRegistry[i]);
                    g_effectorRegistry[i] = 0;
                }
            }
            g_nEffector_count = 0;
        }
        g_pActive_sun_flare = 0;
        for (int j = 0; j < OGLSystemFlare::list.count; ++j)
            delete OGLSystemFlare::list[j];
        OGLSystemFlare::list.Free();
        g_Effector_manager.initialized = 0;
    } OGL_CATCH("CEffector::mfClearAll")
}

OGLEffector* OGLEffectorManager::CloneEffectorPreservingRegistryIndex(OGLEffector* source) {
    OGLEffector* copy = EffectorAllocate(7, -1);
    if (!copy) return 0;
    int index = copy->index;
    copy->CopyEffectorDeep(source);
    copy->index = index;
    return copy;
}
