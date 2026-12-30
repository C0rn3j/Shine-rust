#include "ogl_effector.h"
#include "ogl_shader_eval.h"
#include "ogl_script.h"
#include "ogl_material.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
extern void (__cdecl *g_pfnSet_lightstyle)(int, const char*);
float __cdecl ParseScriptFloat(const char*);
void __cdecl ParseNamedOrNumericColor(const char*, float*);
OGLLightMaterial* __cdecl FindOrAddLightMaterial(char*);

// The deform and light-style lists run into the side-material list. Only
// the last of these three lists has a zero terminator in the DLL.
OGLScriptKeyword DAT_200a0c70[] = {
    {1, "Div"}, {2, "DeformGen"},
    {1, "ValueString"},
    {1, "Ambient"}, {3, "Specular"}, {2, "Diffuse"}, {4, "Emission"}, {5, "Shininess"}, {0, 0}
};
OGLScriptKeyword DAT_200a0cb8[] = {
    {1, "Front"}, {2, "Back"}, {3, "Both"}, {4, "Side"}, {0, 0}
};
}

void OGLEffectorManager::ParseEffectorVertexDeform(OGLEffector* effect, char* type, char* text) {
    int kind;
    if (!_stricmp(type, "Bulge")) kind = 2;
    else if (!_stricmp(type, "Wave")) kind = 1;
    else if (!_stricmp(type, "Squeeze")) kind = 3;
    else if (!_stricmp(type, "FromCenter")) kind = 4;
    else {
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "Unknown deform type %s in Effector '%s' (skipping)\n", type, effect->name);
        return;
    }

    OGLTArray<OGLVertexWaveDeform>& items = effect->vertex_deformations;
    int index = items.count;
    int old_count = items.count;
    items.count = items.capacity = index + 1;
    items.data = (OGLVertexWaveDeform*)ReallocateMemory(items.data, items.count * sizeof(*items.data), "TArray");
    memset(items.data + old_count, 0, (items.count - old_count) * sizeof(*items.data));
    OGLVertexWaveDeform& deform = items[index];
    deform.kind = kind;
    int token;
    char *name, *value;
    while ((token = ParseScriptNamedToken(&text, DAT_200a0c70, &name, &value)) > 0) {
        switch (token) {
        case 1: {
            float div = ParseScriptFloat(value);
            if (div) deform.spatial_scale = 1.0f / div;
            else {
                deform.spatial_scale = 100;
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "illegal div value (0) in DeformVertexes command for Effector '%s'\n", effect->name);
            }
            break;
        }
        case 2: ParseEffectorWaveform(&deform.wave, value); break;
        }
    }
}

int OGLEffectorManager::EffectorCompileLightStyle(OGLEffector* effect, int style, char* text) {
    char *name, *value;
    int token;
    try {
        effect->flags |= 0x800;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0c70 + 2, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (arg && *arg) g_pfnSet_lightstyle(style, arg);
                else g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "missing ValueString argument for LightStyle %i in Effector '%s'\n", style, effect->name);
                break;
            }
        }
        return 1;
    } OGL_CATCH("CEffector::mfCompileLightStyle")
}

#define MISSING(field) g_pEngine_import->methods->log(g_pEngine_import, 3, \
    "missing " field " for LightMaterial '%s' in LightMaterials Effector '%s'\n", material, effect->name)

void OGLEffectorManager::ParseEffectorSideMaterial(OGLEffector* effect, char* material,
                                                  OGLLightMaterialColors* side, char* text) {
    char *name, *value;
    int token;
    try {
        while ((token = ParseScriptNamedToken(&text, DAT_200a0c70 + 3, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (value && *value) ParseNamedOrNumericColor(arg, &side->ambient.r);
                else MISSING("Ambient argument");
                break;
            case 2:
                if (value && *value) ParseNamedOrNumericColor(arg, &side->diffuse.r);
                else MISSING("Diffuse argument");
                break;
            case 3:
                if (value && *value) ParseNamedOrNumericColor(arg, &side->specular.r);
                else MISSING("Specular argument");
                break;
            case 4:
                if (value && *value) ParseNamedOrNumericColor(arg, &side->emission.r);
                else MISSING("Emission argument");
                break;
            case 5:
                if (value && *value) side->shininess = ParseScriptFloat(arg);
                else MISSING("Shininess argument");
                break;
            default:
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Unknown SideMaterial Effector command '%s' in '%s'\n", value, effect->name);
            }
        }
    } OGL_CATCH("CEffector::mfCompileSideMaterial")
}

int OGLEffectorManager::EffectorCompileDeclaredLightMaterial(OGLEffector* effect, char* material,
                                                             char* text) {
    char *name, *value;
    int token;
    try {
        OGLLightMaterial* light = FindOrAddLightMaterial(material);
        if (light) {
            effect->light_material = light;
            light->side_mode = 2;
            while ((token = ParseScriptNamedToken(&text, DAT_200a0cb8, &name, &value)) > 0) {
                char* arg = 0;
                if (name) arg = name;
                else if (value) arg = value;
                switch (token) {
                case 1:
                    if (value && *value) ParseEffectorSideMaterial(effect, material, &light->front, value);
                    else MISSING("Front properties");
                    break;
                case 2:
                    if (value && *value) ParseEffectorSideMaterial(effect, material, &light->back, value);
                    else MISSING("Back properties");
                    break;
                case 3:
                    if (value && *value) {
                        ParseEffectorSideMaterial(effect, material, &light->back, value);
                        light->front = light->back;
                    } else MISSING("Both properties");
                    break;
                case 4:
                    if (arg && *arg) {
                        if (!_stricmp(arg, "Front")) light->side_mode = 0;
                        else if (!_stricmp(arg, "Back")) light->side_mode = 1;
                        else if (!_stricmp(arg, "Both")) light->side_mode = 2;
                    } else MISSING("Side argument");
                    break;
                default:
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Unknown LightMaterial Effector command '%s' in '%s'\n", value, effect->name);
                    return 0;
                }
            }
        }
        return 0;
    } OGL_CATCH("CEffector::mfCompileDeclareLightMaterial")
}
#undef MISSING
