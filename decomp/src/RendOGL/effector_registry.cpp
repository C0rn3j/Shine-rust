#include "ogl_array.h"

struct OGLEffector;
OGLTArray<OGLEffector*> g_effectorRegistry;

extern "C" {
OGLEffector* g_pDefault_effector;
OGLEffector* g_pMissing_effector;
OGLEffector* g_pEffector_2049ec1c;
}

struct OGLEffectorManager {
    uchar header[8];
    int initialized;
    uchar table[0x1000];
    int count;
    int capacity;

    OGLEffectorManager() {
        initialized = 0;
        count = capacity = 0;
        g_pMissing_effector = 0;
        g_pDefault_effector = 0;
        g_pEffector_2049ec1c = 0;
    }
};

extern "C" {
OGLEffectorManager g_Effector_manager;
}
