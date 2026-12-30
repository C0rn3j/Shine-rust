#include "ogl_effector.h"

OGLTArray<OGLEffector*> g_effectorRegistry;

extern "C" {
OGLEffector* g_pDefault_effector;
OGLEffector* g_pMissing_effector;
OGLEffector* g_pEffector_2049ec1c;
int g_nEffector_count, g_nCopy_effector_base;
}

inline OGLEffectorManager::OGLEffectorManager() {
    initialized = 0;
    file_count[0] = file_count[1] = 0;
    g_pMissing_effector = 0;
    g_pDefault_effector = 0;
    g_pEffector_2049ec1c = 0;
}

extern "C" {
OGLEffectorManager g_Effector_manager;
}
