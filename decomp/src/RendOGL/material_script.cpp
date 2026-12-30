#include "ogl_build_entry.h"
#include "ogl_script.h"
#include "ogl_shader_eval.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, uint);
float __cdecl ParseScriptFloat(const char*);
OGLSkyLightning DAT_2049dc0c;
OGLLightmapBuildEntry* DAT_2049ec24;
OGLScriptKeyword DAT_200a0ce0[] = {
    {1, "Type"}, {2, "Friction"}, {3, "FootSound"}, {4, "RFootSound"},
    {5, "HitSound"}, {6, "ExplodeSound"}, {7, "AmbientSound"}, {0, 0}
};
OGLScriptKeyword DAT_200a0d20[] = {
    {1, "Map"}, {2, "Distance"}, {3, "Delay"}, {5, "SndVolume"}, {4, "SndDelay"}, {0, 0}
};
}

#define REQUIRE_MATERIAL_VALUE(label) \
    if (!arg || !*arg) { \
        g_pEngine_import->methods->log(g_pEngine_import, 3, \
            "missing " label " argument for material '%s' in Materials Effector '%s'\n", \
            material_name, effect->name); \
        break; \
    }

int OGLEffectorManager::EffectorCompileMaterial(OGLEffector* effect, char* material_name, char* text) {
    char *name, *value;
    try {
        OGLEngineMaterial* mat = g_pfnEngine_find_or_create_material(material_name, 0);
        if (!mat) return 0;
        effect->flags |= 0x100;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0ce0, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                REQUIRE_MATERIAL_VALUE("Type")
                if (!_stricmp(arg, "Stone")) mat->type = 1;
                else if (!_stricmp(arg, "Glass")) mat->type = 2;
                else if (!_stricmp(arg, "Wood")) mat->type = 3;
                else if (!_stricmp(arg, "Water")) mat->type = 4;
                else if (!_stricmp(arg, "HotLava")) mat->type = 5;
                else if (!_stricmp(arg, "Metal")) mat->type = 6;
                else if (!_stricmp(arg, "Poison")) mat->type = 7;
                else if (!_stricmp(arg, "Soft")) mat->type = 8;
                else if (!_stricmp(arg, "Sand")) mat->type = 9;
                else if (!_stricmp(arg, "Mud")) mat->type = 10;
                else {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Unknown material type '%s' for material '%s' in Materials Effector '%s'\n",
                        arg, material_name, effect->name);
                    mat->type = 0;
                }
                break;
            case 2:
                REQUIRE_MATERIAL_VALUE("Friction")
                {
                    float friction = ParseScriptFloat(arg);
                    mat->friction = friction;
                }
                break;
            case 3:
                REQUIRE_MATERIAL_VALUE("FootSound")
                mat->foot_sound = g_pfnEngine_register_and_load_sound(arg, 0);
                break;
            case 4:
                REQUIRE_MATERIAL_VALUE("RFootSound")
                mat->right_foot_sound = g_pfnEngine_register_and_load_sound(arg, 0);
                break;
            case 5:
                REQUIRE_MATERIAL_VALUE("HitSound")
                mat->hit_sound = g_pfnEngine_register_and_load_sound(arg, 0);
                break;
            case 6:
                REQUIRE_MATERIAL_VALUE("ExplodeSound")
                mat->explode_sound = g_pfnEngine_register_and_load_sound(arg, 0);
                break;
            case 7:
                REQUIRE_MATERIAL_VALUE("AmbientSound")
                mat->ambient_sound = g_pfnEngine_register_and_load_sound(arg, 0);
                break;
            default:
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Unknown Material Effector command '%s' in '%s'\n", value, effect->name);
                return 0;
            }
        }
        if (!mat || !mat->type) return 0;
        if (!mat->friction) mat->friction = 1;
        return 1;
    } OGL_CATCH("CEffector::mfCompileMaterial")
}
#undef REQUIRE_MATERIAL_VALUE

#define LIGHTNING_RANGE(id, label, field) \
    case id: \
        if (!arg || !*arg) \
            g_pEngine_import->methods->log(g_pEngine_import, 3, \
                "missing " label " parms in Lightning stage (Effector: '%s')\n", effect->name); \
        else if (sscanf(arg, "%f %f", &DAT_2049dc0c.field[0], &DAT_2049dc0c.field[1]) == 1) \
            DAT_2049dc0c.field[1] = DAT_2049dc0c.field[0]; \
        break;

void OGLEffectorManager::ParseSkyLightningSettings(OGLEffector* effect, char* text) {
    char *name, *value;
    try {
        DAT_2049dc0c.delay[0] = 2;
        DAT_2049dc0c.delay[1] = 10;
        DAT_2049dc0c.volume[0] = .5f;
        DAT_2049dc0c.volume[1] = 1;
        DAT_2049dc0c.distance[0] = 8192;
        DAT_2049dc0c.distance[1] = 16384;
        DAT_2049dc0c.next_time = 0;
        DAT_2049dc0c.sound_delay[0] = .2f;
        DAT_2049dc0c.sound_delay[1] = 4;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0d20, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "missing Map name in Lightning stage (Effector: '%s')\n", effect->name);
                } else {
                    effect->flags |= 0x100000;
                    strncpy(DAT_2049dc0c.map, arg, 63);
                }
                break;
            LIGHTNING_RANGE(2, "Distance", distance)
            LIGHTNING_RANGE(3, "Delay", delay)
            LIGHTNING_RANGE(5, "SndVolume", volume)
            LIGHTNING_RANGE(4, "SndDelay", sound_delay)
            }
        }
        if (DAT_2049ec24) DAT_2049ec24[effect->index].lightning = DAT_2049dc0c;
    } OGL_CATCH("CEffector::mfCompileLightning")
}
#undef LIGHTNING_RANGE
