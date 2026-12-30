#ifndef SHINE_DECOMP_OGL_EFFECTOR_H
#define SHINE_DECOMP_OGL_EFFECTOR_H

#include "ogl_array.h"

struct OGLEffector;
struct OGLTextureInfo;
struct OGLSystemFlare {
    static OGLTArray<OGLSystemFlare*> list;
    char name[32];
    int count;
    uchar* entries;
    ~OGLSystemFlare() {
        if (entries) delete[] entries;
        count = 0;
    }
};
typedef char CheckSystemFlare[sizeof(OGLSystemFlare) == 40 ? 1 : -1];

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
    OGLEffector* EffectorAllocate(int media_type, int slot);
    void ParseEffectorWaveform(struct OGLEffectorWaveform*, char*);
    void ParseEffectorVertexDeform(OGLEffector*, char*, char*);
    int EffectorCompileLightStyle(OGLEffector*, int, char*);
    void ParseEffectorSideMaterial(OGLEffector*, char*, struct OGLLightMaterialColors*, char*);
    int EffectorCompileDeclaredLightMaterial(OGLEffector*, char*, char*);
    int EffectorCompileTexCoordTurbulence(struct OGLTexCoordWave*, OGLEffector*, char*);
    int EffectorCompileTexCoordScale(struct OGLTexCoordPair*, OGLEffector*, char*);
    int EffectorCompileTexCoordScroll(OGLTexCoordPair*, OGLEffector*, char*, int);
    int EffectorCompileTexCoordStretch(OGLTexCoordWave*, OGLEffector*, char*);
    int EffectorCompileTexCoordTransform(struct OGLTexCoordTransform*, OGLEffector*, char*);
    int EffectorCompileTexCoordRotate(OGLTexCoordPair*, OGLEffector*, char*);
    void ParseEffectorTextureCoordinateModifiers(OGLEffector*, struct OGLEffectorLayer*, char*,
                                                struct OGLTextureLayer*);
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
