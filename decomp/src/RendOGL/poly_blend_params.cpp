#include "ogl_shader_eval.h"
#include "ogl_effector.h"
#include "ogl_script.h"
#include "ogl_runtime.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
float __cdecl ParseScriptFloat(const char*);
extern OGLScriptKeyword DAT_200a0568[];
}

struct OGLPolyBlendParams {
    void** vtable;
    int kind;
    uint flags;
    int is_surface;
    uint dlight_mask;
    int dlight_frame;
    float width;
    float height;
    int orient_count;
    OGLSpriteOrientBasis* orient_ptrs[16];
    int rgb_style;
    int alpha_style;
    int sprite_type;
    float rgb_decay_duration;
    float alpha_decay_duration;
    float rgb_decay_start;
    float rgb_decay_end;
    float alpha_decay_start;
    float alpha_decay_end;

    void ParseEffectorOrientIndices(OGLEffector*, int*, OGLSpriteOrientBasis**, char*);
    int ParseSpriteEffectorParameters(OGLEffector* effector, char* text);
};

// 0x20030d20: OGLPolyBlendRenderElement::ParseSpriteEffectorParameters
int OGLPolyBlendParams::ParseSpriteEffectorParameters(OGLEffector* effector, char* text) {
    char *name, *value;
    try {
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0568, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                flags |= 0x10000;
                break;
            case 2:
                if (!_stricmp(arg, "Beam"))
                    sprite_type = 1;
                else
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "unknown Type parameter '%s' in Effector '%s' (CREPolyBlend)\n",
                        arg, effector->name);
                break;
            case 3:
                width = height = ParseScriptFloat(arg);
                break;
            case 4:
                width = ParseScriptFloat(arg);
                break;
            case 5:
                height = ParseScriptFloat(arg);
                break;
            case 7:
                if (!_stricmp(arg, "Decay")) {
                    rgb_style = 1;
                    if (value && *value) {
                        sscanf(value, "%f %f %f", &rgb_decay_start, &rgb_decay_end,
                               &rgb_decay_duration);
                    } else {
                        g_pEngine_import->methods->log(g_pEngine_import, 3,
                            "missing RgbStyle Decay value in Effector '%s' (skipped) (CREPolyBlend)\n",
                            effector->name);
                        rgb_decay_start = 1.0f;
                        rgb_decay_end = 0.0f;
                        rgb_decay_duration = 1.0f;
                    }
                } else {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "unknown RgbStyle parameter '%s' in Effector '%s' (CREPolyBlend)\n",
                        arg, effector->name);
                }
            case 8:
                if (!_stricmp(arg, "Decay")) {
                    alpha_style = 1;
                    if (value && *value) {
                        sscanf(value, "%f %f %f", &alpha_decay_start, &alpha_decay_end,
                               &alpha_decay_duration);
                    } else {
                        g_pEngine_import->methods->log(g_pEngine_import, 3,
                            "missing RgbStyle Decay value in Effector '%s' (skipped) (CREPolyBlend)\n",
                            effector->name);
                        alpha_decay_start = 1.0f;
                        alpha_decay_end = 0.0f;
                        alpha_decay_duration = 1.0f;
                    }
                } else {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "unknown RgbStyle parameter '%s' in Effector '%s' (CREPolyBlend)\n",
                        arg, effector->name);
                }
            case 6:
                ParseEffectorOrientIndices(effector, &orient_count, orient_ptrs, value);
                if (orient_ptrs[0] == g_aEffector_orient_bases)
                    flags |= 0x20000;
            }
        }
        return 1;
    } OGL_CATCH("CREPolyBlend_Base::mfCompile")
}
