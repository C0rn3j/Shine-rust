#include "ogl_shader_eval.h"
#include "ogl_script.h"
#include "ogl_effector.h"

struct OGLEffectorSurfaceSettings {
    int lightmap_resolution;
    uint surface_flags, contents;
    char map_texture[64];
    int no_sky_light;
    float surface_light, surface_color[4];
    int surface_light_style;
    char sun_parameters[128];
    int lf_per_pixel, lf_normalized_color;
    float lf_scale;
    int lf_function, lf_type;
    float mins[3], maxs[3];
};
typedef char CheckSurfaceSettings[sizeof(OGLEffectorSurfaceSettings) == 0x114 ? 1 : -1];

extern "C" {
extern int g_nLightmap_build_mode;
OGLSpriteOrientBasis g_aEffector_orient_bases[64];
int g_nEffector_orient_count;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) char* __cdecl strtok(char*, const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, uint);
double __cdecl sqrt(double);
#pragma intrinsic(sqrt, memset, strcpy)
int __cdecl ParseScriptInteger(const char*);
float __cdecl ParseScriptFloat(const char*);
void __cdecl ParseThreeFloats(const char*, float*);
void __cdecl ParseNamedOrNumericColor(const char*, float*);
OGLScriptKeyword DAT_200a1070[] = {{1, "X"}, {2, "Y"}, {3, "Origin"}, {0, 0}};
OGLScriptKeyword DAT_200a1090[] = {
    {2, "LMRes"}, {1, "TransHole"}, {31, "Mins"}, {32, "Maxs"},
    {17, "NoLightmap"}, {20, "NoDraw"}, {14, "NoSolid"}, {18, "NoDamage"},
    {4, "NoImpact"}, {19, "Hint"}, {6, "Fog"}, {3, "Sky"}, {7, "AreaPortal"},
    {8, "Trans"}, {5, "Structural"}, {10, "Water"}, {11, "Slime"}, {12, "Lava"},
    {15, "PlayerClip"}, {16, "MonsterClip"}, {9, "Origin"}, {21, "SurfLight"},
    {23, "SurfLStyle"}, {22, "SurfColor"}, {24, "SunParms"}, {30, "MapTexture"},
    {13, "NoSkyLight"}, {25, "LFType"}, {29, "LFFunc"}, {26, "LFScale"},
    {28, "LFPerPixel"}, {27, "LFNormalizedColor"}, {0, 0}
};

void __cdecl ParseEffectorBlendFactors(char* text, OGLEffector* effect, uint* src, uint* dst) {
    char source[32], dest[32];
    char* word = strtok(text, " ");
    if (!word) {
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "invalid Blend name '%s' in Effector '%s'\n", text, effect->name);
        return;
    }
    strcpy(source, word);
    word = strtok(0, " ");
    if (!word) {
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "invalid Blend name '%s' in Effector '%s'\n", text, effect->name);
        return;
    }
    strcpy(dest, word);
    uint s, d;
    if (!_stricmp(source, "ONE")) s = 2;
    else if (!_stricmp(source, "ZERO")) s = 1;
    else if (!_stricmp(source, "DST_COLOR")) s = 3;
    else if (!_stricmp(source, "ONE_MINUS_DST_COLOR")) s = 4;
    else if (!_stricmp(source, "SRC_ALPHA")) s = 5;
    else if (!_stricmp(source, "ONE_MINUS_SRC_ALPHA")) s = 6;
    else if (!_stricmp(source, "DST_ALPHA")) s = 7;
    else if (!_stricmp(source, "ONE_MINUS_DST_ALPHA")) s = 8;
    else if (!_stricmp(source, "SRC_ALPHA_SATURATE")) s = 9;
    else {
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "unknown SRC BlendMode '%s' in Effector '%s', substituting ONE\n", source, effect->name);
        s = 2;
    }
    if (!_stricmp(dest, "ONE")) d = 0x20;
    else if (!_stricmp(dest, "ZERO")) d = 0x10;
    else if (!_stricmp(dest, "SRC_ALPHA")) d = 0x50;
    else if (!_stricmp(dest, "ONE_MINUS_SRC_ALPHA")) d = 0x60;
    else if (!_stricmp(dest, "DST_ALPHA")) d = 0x70;
    else if (!_stricmp(dest, "ONE_MINUS_DST_ALPHA")) d = 0x80;
    else if (!_stricmp(dest, "SRC_COLOR")) d = 0x30;
    else if (!_stricmp(dest, "ONE_MINUS_SRC_COLOR")) d = 0x40;
    else {
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "unknown DST BlendMode '%s' in Effector '%s', substituting ONE\n", dest, effect->name);
        d = 0x20;
    }
    *src = s;
    *dst = d;
}
}

static inline float NormalizeAxis(float* v) {
    float length = (float)sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length) {
        float scale = 1.0f / length;
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
    return length;
}

void OGLEffectorManager::EffectorCompileOrient(OGLEffector* effect, int index, char* text) {
    try {
        if (index >= 64) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "MAX_ORIENTS hit\n");
            return;
        }
        OGLSpriteOrientBasis& basis = g_aEffector_orient_bases[index];
        if (index >= g_nEffector_orient_count) g_nEffector_orient_count = index + 1;
        memset(&basis, 0, sizeof(basis));
        int token;
        char *name, *value;
        while ((token = ParseScriptNamedToken(&text, DAT_200a1070, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                ParseThreeFloats(arg, basis.right);
                if (!NormalizeAxis(basis.right)) basis.flags |= 1;
                break;
            case 2:
                ParseThreeFloats(arg, basis.up);
                NormalizeAxis(basis.up);
                break;
            case 3: ParseThreeFloats(arg, basis.offset); break;
            }
        }
        float upYRightZ = basis.up[1] * basis.right[2];
        basis.normal[0] = basis.up[2]*basis.right[1] - upYRightZ;
        basis.normal[1] = basis.up[0]*basis.right[2] - basis.right[0]*basis.up[2];
        basis.normal[2] = basis.right[0]*basis.up[1] - basis.up[0]*basis.right[1];
    } OGL_CATCH("CEffector::mfCompileOrient")
}

void OGLEffectorManager::ParseEffectorSurfaceAndLightSettings(OGLEffector* effect, char* text) {
    try {
        if (!g_nLightmap_build_mode) return;
        OGLEffectorSurfaceSettings* s = new OGLEffectorSurfaceSettings;
        effect->surface_settings = s;
        memset(s, 0, sizeof(*s));
        int token;
        char *name, *value;
        while ((token = ParseScriptNamedToken(&text, DAT_200a1090, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 25:
                if (!_stricmp(arg, "Color")) s->lf_type = 1;
                else if (!_stricmp(arg, "Alpha")) s->lf_type = 2;
                else if (!_stricmp(arg, "AlphaColor") || !_stricmp(arg, "ColorAlpha")) s->lf_type = 3;
                else g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Unknown LFType '%s' in Effector '%s'\n", arg, effect->name);
                break;
            case 29:
                if (!_stricmp(arg, "Modulate")) s->lf_function = 1;
                else g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Unknown LFFunc '%s' in Effector '%s'\n", arg, effect->name);
                break;
            case 13: s->no_sky_light = 1; break;
            case 31: ParseThreeFloats(arg, s->mins); break;
            case 32: ParseThreeFloats(arg, s->maxs); break;
            case 10: s->contents |= 0x80000020; break;
            case 11: s->contents |= 0x80000010; break;
            case 5: s->contents |= 0x800; break;
            case 12: s->contents |= 0x80000008; break;
            case 6: s->contents |= 0x80000080; break;
            case 15: s->contents |= 0x80010000; s->surface_flags |= 0x2000000; break;
            case 16: s->contents |= 0x80020000; break;
            case 9: s->contents |= 0x81000000; break;
            case 8: s->contents |= 0x10000000; break;
            case 7: s->contents |= 0x80008000; break;
            case 17: s->surface_flags |= 0x200000; break;
            case 4: s->surface_flags |= 0x200; break;
            case 14: s->contents |= 0x80000000; break;
            case 19: s->surface_flags |= 0x100; break;
            case 3: s->surface_flags |= 4; break;
            case 18: s->surface_flags |= 0x1000000; break;
            case 20: s->surface_flags |= 0x80; break;
            case 30: strcpy(s->map_texture, arg); break;
            case 27: s->lf_normalized_color = 1; break;
            case 28: s->lf_per_pixel = 1; break;
            case 26: s->lf_scale = ParseScriptFloat(arg); break;
            case 1: s->surface_flags |= 0x800000; break;
            case 2: s->lightmap_resolution = ParseScriptInteger(arg); break;
            case 21: s->surface_light = ParseScriptFloat(arg); break;
            case 22: ParseNamedOrNumericColor(arg, s->surface_color); break;
            case 23: s->surface_light_style = ParseScriptInteger(arg); break;
            case 24: strcpy(s->sun_parameters, arg); break;
            }
        }
    } OGL_CATCH("CEffector::mfCompileShineMap")
}
