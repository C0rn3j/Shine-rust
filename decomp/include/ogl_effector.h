#ifndef SHINE_DECOMP_OGL_EFFECTOR_H
#define SHINE_DECOMP_OGL_EFFECTOR_H

#include "ogl_array.h"

struct OGLEffector;
struct OGLTextureInfo;
struct OGLSkyLightning {
    char map[64];
    OGLEffector* effect;
    float distance[2], delay[2], sound_delay[2], volume[2];
    float next_time, unknown_68;
};
struct OGLLightmapBuildEntry;
typedef char CheckSkyLightning[sizeof(OGLSkyLightning) == 108 ? 1 : -1];
struct OGLSpriteOrientBasis {
    float offset[3], normal[3], right[3], up[3];
    uint flags;
};
typedef char CheckOrientBasis[sizeof(OGLSpriteOrientBasis) == 52 ? 1 : -1];
struct OGLSystemFlareEntry {
    float scale, location, color[4];
    OGLTextureInfo* texture;
    float world_position[3], half_size;
    OGLSystemFlareEntry() {}
};
typedef char CheckFlareEntry[sizeof(OGLSystemFlareEntry) == 44 ? 1 : -1];
struct OGLSystemFlare {
    static OGLTArray<OGLSystemFlare*> list;
    char name[32];
    int count;
    OGLSystemFlareEntry* entries;
    OGLSystemFlare() : count(0), entries(0) {}
    ~OGLSystemFlare() {
        if (entries) delete[] entries;
        count = 0;
    }
};
typedef char CheckSystemFlare[sizeof(OGLSystemFlare) == 40 ? 1 : -1];

struct OGLEffectorManager {
    struct OGLWordHashMap* script_hash[2];
    int initialized;
    char* names[2][256];
    char* scripts[2][256];
    int file_count[2];

    OGLEffectorManager();
    int LoadNumberedTextureSequence(OGLEffector*, struct OGLEffectorLayer*, char*);
    int ParseEffectorTextureSequence(OGLEffector*, struct OGLEffectorLayer*, char*);
    int LoadWildcardTextureSequence(OGLEffector*, struct OGLTextureLayer*, OGLTextureInfo**, char*);
    OGLEffector* EffectorFindOrCreate(char*, int, int, uint);
    OGLEffector* CloneEffectorPreservingRegistryIndex(OGLEffector*);
    OGLEffector* EffectorAllocate(int media_type, int slot);
    void ParseEffectorWaveform(struct OGLEffectorWaveform*, char*);
    void ParseEffectorVertexDeform(OGLEffector*, char*, char*);
    int EffectorCompileLightStyle(OGLEffector*, int, char*);
    void ParseEffectorSideMaterial(OGLEffector*, char*, struct OGLLightMaterialColors*, char*);
    int EffectorCompileDeclaredLightMaterial(OGLEffector*, char*, char*);
    int EffectorCompileMaterial(OGLEffector*, char*, char*);
    int EffectorCompileParams(OGLEffector*, char*);
    int EffectorCompileLayer(OGLEffector*, int, char*, struct OGLEffectorLayer*);
    void CreateClientEffectRenderElement(OGLEffector*, char*, char*);
    int ParseHardwareEffectorLayer(OGLEffector*, char*, struct OGLHardwarePass*);
    struct OGLHardwarePass* ParseHardwareEffectorSection(OGLEffector*, char*);
    void ParseSkyLightningSettings(OGLEffector*, char*);
    void EffectorCompileOrient(OGLEffector*, int, char*);
    void ParseEffectorSurfaceAndLightSettings(OGLEffector*, char*);
    int ParseSystemFlareEntry(OGLEffector*, OGLSystemFlareEntry*, char*);
    int ParseAndRegisterSystemFlare(OGLEffector*, char*, char*);
    int EffectorCompileTexCoordTurbulence(struct OGLTexCoordWave*, OGLEffector*, char*);
    int EffectorCompileTexCoordScale(struct OGLTexCoordPair*, OGLEffector*, char*);
    int EffectorCompileTexCoordScroll(OGLTexCoordPair*, OGLEffector*, char*, int);
    int EffectorCompileTexCoordStretch(OGLTexCoordWave*, OGLEffector*, char*);
    int EffectorCompileTexCoordTransform(struct OGLTexCoordTransform*, OGLEffector*, char*);
    int EffectorCompileTexCoordRotate(OGLTexCoordPair*, OGLEffector*, char*);
    void ParseEffectorTextureCoordinateModifiers(OGLEffector*, struct OGLEffectorLayer*, char*,
                                                struct OGLTextureLayer*);
    void FinalizeEffectorRenderLayers(OGLEffector*);
    char** ParseEffectorScriptNameList(char*);
    void EffectorIndexScriptDeclarations(char*, int);
    int EffectorScanAndReadScriptFiles(char*, int);
    void EffectorsLoadScriptDirectory(int);
    void EffectorsInitialize();
    void EffectorsInitializeDefaultsAndSystemScripts();
    char* EffectorFindScriptText(char*);
    OGLEffector* EffectorLoadAndCompileByName(char*, OGLEffector*);
    OGLEffector* EffectorCompileScript(OGLEffector*, char*);
};
typedef char CheckManagerSize[sizeof(OGLEffectorManager) == 0x1014 ? 1 : -1];

extern OGLTArray<OGLEffector*> g_effectorRegistry;
extern "C" {
extern OGLEffectorManager g_Effector_manager;
extern int g_nEffector_script_bank;
extern OGLSkyLightning DAT_2049dc0c;
extern OGLLightmapBuildEntry* DAT_2049ec24;
extern OGLSpriteOrientBasis g_aEffector_orient_bases[64];
extern int g_nEffector_orient_count;
extern OGLEffector *g_pDefault_effector, *g_pMissing_effector, *g_pEffector_2049ec1c;
extern int g_nEffector_count, g_nCopy_effector_base;
extern uint g_render_key_queue_count;
extern OGLSystemFlare* g_pActive_sun_flare;
void __cdecl UnregisterAndDeleteEffector(OGLEffector*);
}

#endif
