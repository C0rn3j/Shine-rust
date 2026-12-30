#include "ogl_build_entry.h"
#include "ogl_shader_eval.h"
#include "ogl_cvars.h"
#include "ogl_proc.h"

extern "C" {
extern int g_nLightmap_build_mode;
extern int g_nMax_normal_effectors;
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

void OGLEffectorManager::EffectorsInitialize() {
    if (!initialized) {
        if (g_nLightmap_build_mode && !DAT_2012ec88) {
            DAT_2012ec88 = new OGLTArray<int>[2048];
        }
        if (g_nLightmap_build_mode && !DAT_2049ec24) {
            DAT_2049ec24 = new OGLLightmapBuildEntry[2048];
            memset(DAT_2049ec24, 0, sizeof(OGLLightmapBuildEntry) * 2048);
        }
        g_nEffector_count = 0;
        g_nMax_normal_effectors = 0x5ff;
        g_nCopy_effector_base = 0x600;
        g_effectorRegistry.capacity = 2048;
        g_effectorRegistry.Realloc();
        memset(g_effectorRegistry.data, 0, 2048 * sizeof(OGLEffector*));
        EffectorsLoadScriptDirectory(0);
        if (g_cvar_r_UseHWEffectors.integer_value) {
            EffectorsLoadScriptDirectory(1);
        }
        g_nEffector_script_bank = 0;
        EffectorsInitializeDefaultsAndSystemScripts();
        initialized = 1;
    }
    for (int i = 0; i < g_nEffector_count; ++i) {
        OGLEffector* eff = g_effectorRegistry[i];
        if (eff && eff->client_effect) {
            eff->client_effect->CompileDisplayList();
        }
    }
}
