#include "ogl_flare.h"
#include "ogl_effector.h"
#include "ogl_script.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
extern int g_nScript_color_bgr_swap;
int __cdecl ParseScriptInteger(const char*);
float __cdecl ParseScriptFloat(const char*);
void __cdecl ParseNamedOrNumericColor(const char*, float*);
OGLScriptKeyword DAT_2009fce0[] = {
    {1, "Flare"}, {2, "RgbStyle"}, {3, "ColorScale"}, {5, "EmitType"},
    {4, "Offset"}, {6, "NoBreakable"}, {7, "NoLStyle"}, {0, 0}
};
}

#define FLARE_WARNING(message) g_pEngine_import->methods->log(g_pEngine_import, 3, message, effect->name)
#define REQUIRE_LIGHT_ARG(label) \
    if (!arg || !*arg) { \
        FLARE_WARNING("missing " label " argument for Light Stage in Effector '%s'\n"); \
        break; \
    }

int OGLLightFlareElement::ParseParameters(OGLEffector* effect, char* text) {
    try {
        char *name, *value;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_2009fce0, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (!arg || !*arg) {
                    FLARE_WARNING("missing Flare argument for Flare Stage in Effector '%s'\n");
                } else {
                    flare_effector = g_Effector_manager.EffectorFindOrCreate(arg, -1, 2, 0);
                    if (flare_effector->flags & 0x30000) flare_effector = 0;
                }
                break;
            case 3: {
                REQUIRE_LIGHT_ARG("ColorScale")
                float scale = ParseScriptFloat(arg);
                color_scale = scale;
                break;
            }
            case 6:
                effect->flags |= 0x20;
                break;
            case 4: {
                REQUIRE_LIGHT_ARG("Offset")
                float distance = ParseScriptFloat(arg);
                offset = distance;
                break;
            }
            case 5:
                REQUIRE_LIGHT_ARG("EmitType")
                if (!_stricmp(arg, "Poly")) emit_type = 0;
                else if (!_stricmp(arg, "Point")) emit_type = 1;
                break;
            case 2:
                REQUIRE_LIGHT_ARG("RgbStyle")
                if (!_stricmp(arg, "Poly")) rgb_style_mode = 2;
                else if (!_stricmp(arg, "Identity")) rgb_style_mode = 0;
                else if (!_stricmp(arg, "LightStyle")) {
                    rgb_style_mode = 3;
                    if (!value || !*value) {
                        FLARE_WARNING("missing RgbStyle LightStyle value in Effector '%s' (use 0)\n");
                        light_style_index = 0;
                    } else light_style_index = ParseScriptInteger(value);
                } else if (!_stricmp(arg, "Fixed")) {
                    rgb_style_mode = 1;
                    if (!value || !*value) {
                        FLARE_WARNING("missing RgbStyle Fixed value in Effector '%s' (use 1.0)\n");
                        fixed_color[0] = .988235f;
                        fixed_color[1] = .988235f;
                        fixed_color[2] = .988235f;
                        fixed_color[3] = 1;
                    } else {
                        float* rgb = fixed_color;
                        ParseNamedOrNumericColor(value, rgb);
                        if (g_nScript_color_bgr_swap) {
                            float red = rgb[0];
                            fixed_color[0] = rgb[2];
                            rgb[2] = red;
                        }
                    }
                } else if (!_stricmp(arg, "LightStyle")) {
                    // This second comparison is present in the original.
                    rgb_style_mode = 3;
                    if (value && *value) light_style_index = ParseScriptInteger(value);
                } else rgb_style_mode = 0;
                break;
            }
        }
        if (color_scale <= 0) color_scale = 1;
        return flare_effector != 0;
    } OGL_CATCH("CREFlareProp::mfCompile")
}
#undef REQUIRE_LIGHT_ARG
#undef FLARE_WARNING
