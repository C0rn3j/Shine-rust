#ifndef SHINE_DECOMP_OGL_EFFECTOR_H
#define SHINE_DECOMP_OGL_EFFECTOR_H

#include "ogl_array.h"

struct OGLEffector;
struct OGLTextureInfo;
struct OGLSystemFlare {
    static OGLTArray<OGLSystemFlare*> list;
};

struct OGLEffectorManager {
    void *script_hash_sw, *script_hash_hw;
    int initialized;
    char* names[2][256];
    char* scripts[2][256];
    int count, capacity;

    OGLEffectorManager();
    int LoadWildcardTextureSequence(int, uint, OGLTextureInfo**, char*);
    OGLEffector* EffectorFindOrCreate(char*, int, int, uint);
    OGLEffector* CloneEffectorPreservingRegistryIndex(OGLEffector*);
    void FinalizeEffectorRenderLayers(OGLEffector*);
    int ParseEffectorScriptNameList(char*);
};
typedef char CheckManagerSize[sizeof(OGLEffectorManager) == 0x1014 ? 1 : -1];

extern OGLTArray<OGLEffector*> g_effectorRegistry;
extern "C" {
extern OGLEffectorManager g_Effector_manager;
extern OGLEffector *g_pDefault_effector, *g_pMissing_effector, *g_pEffector_2049ec1c;
extern int g_nEffector_count, g_nCopy_effector_base;
extern uint g_render_key_queue_count;
extern OGLSystemFlare* g_pActive_sun_flare;
void __cdecl UnregisterAndDeleteEffector(OGLEffector*);
}

#endif
