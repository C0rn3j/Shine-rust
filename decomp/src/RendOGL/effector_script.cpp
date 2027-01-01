#include "ogl_build_entry.h"
#include "ogl_flare.h"
#include "ogl_proc.h"
#include "ogl_script.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*) throw();
__declspec(dllimport) char* __cdecl strtok(char*, const char*) throw();
int __cdecl ParseScriptInteger(const char*);
int DAT_2049debc;
OGLTArray<int>* DAT_2012ec88;
OGLScriptKeyword DAT_200a1198[] = {
    {1, "Params"}, {3, "Flare"}, {2, "Layer"}, {4, "SunFlares"}, {5, "CurFlare"},
    {11, "ShineMap"}, {6, "ClientEffect"}, {7, "Orient"}, {9, "TexProcedure"},
    {8, "LightStyle"}, {10, "DeclareMaterial"}, {12, "DeclareLightMaterial"}, {13, "HW"},
    {0, 0}
};
}

OGLLightFlareElement::OGLLightFlareElement() {
    kind = 12;
    active = 1;
    color_scale = 1;
    emit_type = 1;
    light_style_index = 0;
    flare_effector = 0;
    rgb_style_mode = 0;
}

static inline OGLSystemFlare* FindSystemFlare(char* name) {
    for (int i = 0; i < OGLSystemFlare::list.count; ++i)
        if (!_stricmp(OGLSystemFlare::list[i]->name, name)) return OGLSystemFlare::list[i];
    return 0;
}

#define SCRIPT_WARNING(message) g_pEngine_import->methods->log(g_pEngine_import, 3, message)
#define EFFECT_WARNING(message) g_pEngine_import->methods->log(g_pEngine_import, 3, message, effect->name)

OGLEffector* OGLEffectorManager::EffectorCompileScript(OGLEffector* effect, char* text) {
    try {
        int layers = 0;
        char *name, *value;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a1198, &name, &value)) > 0) {
            switch (token) {
            case 1:
                EffectorCompileParams(effect, value);
                break;
            case 3: {
                OGLClientEffect* flare = new OGLLightFlareElement;
                if (flare->ParseParameters(effect, value)) effect->client_effect = flare;
                else delete flare;
                break;
            }
            case 4:
                ParseAndRegisterSystemFlare(effect, name, value);
                break;
            case 11:
                ParseEffectorSurfaceAndLightSettings(effect, value);
                break;
            case 5:
                if (!value || !*value) {
                    EFFECT_WARNING("missing CurFlare name in Effector '%s' (skipping)!\n");
                    break;
                }
                g_pActive_sun_flare = FindSystemFlare(value);
                if (!g_pActive_sun_flare) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Can't find Global Flare '%s' in Effector '%s' (skipping)!\n", value, effect->name);
                } else {
                    effect->render_flags |= 0x200;
                    if (DAT_2049ec24) DAT_2049ec24[effect->index].flare = g_pActive_sun_flare;
                }
                break;
            case 13: {
                OGLHardwarePass* pass = ParseHardwareEffectorSection(effect, value);
                if (pass) effect->hardware_passes.Append(pass);
                break;
            }
            case 10:
                if (!name || !*name)
                    SCRIPT_WARNING("missing Material name in 'Materials' Effector (skipping)!\n");
                else EffectorCompileMaterial(effect, name, value);
                break;
            case 6:
                if (effect->client_effect)
                    EFFECT_WARNING("ClientEffect already defined in Effector '%s' (skipping)!\n");
                else CreateClientEffectRenderElement(effect, value, name);
                break;
            case 7:
                if (!name || !*name) {
                    SCRIPT_WARNING("missing Orients number in Orient Effector (skipping)!\n");
                } else {
                    EffectorCompileOrient(effect, ParseScriptInteger(name), value);
                    effect->flags |= 0x80;
                }
                break;
            case 9: {
                if (!name || !*name) {
                    SCRIPT_WARNING("missing TexProcedure name in Procedures Effector (skipping)!\n");
                    break;
                }
                char* type = strtok(name, "::");
                if (!type) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "unknown procedure class (%s) in Procedure Effector (skipping)!\n", name);
                    break;
                }
                char* instance = strtok(0, "::");
                if (!instance) {
                    // The original omits the argument for the %s conversion.
                    SCRIPT_WARNING("unknown procedure name for class (%s) in Procedure Effector (skipping)!\n");
                    break;
                }
                effect->flags |= 0x20001000;
                if (DAT_2012ec88)
                    DAT_2012ec88[effect->index].Append(OGLProcedureRegistry::procedures.count);
                OGLTextureProcedure* proc = FindOrCreateTextureProcedureByTypeName(type, instance);
                proc->ParseSettings(value);
                break;
            }
            case 8:
                if (!name || !*name)
                    SCRIPT_WARNING("missing LightStyle number in LightStyles Effector (skipping)!\n");
                else EffectorCompileLightStyle(effect, ParseScriptInteger(name), value);
                break;
            case 12:
                if (!name || !*name)
                    EFFECT_WARNING("missing DeclareLightMaterial name in Effector '%s' (skipping)!\n");
                else EffectorCompileDeclaredLightMaterial(effect, name, value);
                break;
            case 2:
                if (EffectorCompileLayer(effect, layers, value, 0)) {
                    if (layers > 0) {
                        if (!(effect->layers[layers].state_flags & 255) && !(effect->flags & 1))
                            EFFECT_WARNING("Effector '%s' has opaque maps defined after layer 0!!!\n");
                        if ((effect->layers[layers].state_flags & 0x100) && !(effect->flags & 1))
                            EFFECT_WARNING("Effector '%s' has depthmask enabled after layer 0!!!\n");
                    }
                    ++layers;
                } else {
                    effect->layers.count = effect->layers.capacity = layers;
                    effect->layers.Realloc();
                }
                break;
            }
        }
        if (DAT_2049debc) {
            DAT_2049debc = 0;
            effect->flags |= 0x40000;
        }
        if (layers || (effect->flags & 0x240000)) effect->flags |= 0x2000000;
        FinalizeEffectorRenderLayers(effect);
        return effect;
    } OGL_CATCH("CEffector::mfCompile")
}
#undef SCRIPT_WARNING
#undef EFFECT_WARNING
