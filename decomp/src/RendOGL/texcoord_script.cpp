#include "ogl_effector.h"
#include "ogl_script.h"
#include "ogl_shader_eval.h"
#include "ogl_texture.h"

struct OGLTexCoordModifier { int kind; };
struct OGLTexCoordPair : OGLTexCoordModifier { float first, second; };
struct OGLTexCoordWave : OGLTexCoordModifier { OGLEffectorWaveform wave; };
struct OGLTexCoordTransform : OGLTexCoordModifier {
    struct Row { float xyz[3]; };
    Row u, v;
};

extern "C" {
float __cdecl ParseScriptFloat(const char*);
int __cdecl ParseScriptInteger(const char*);
void __cdecl ParseThreeFloats(const char*, float*);
OGLScriptKeyword DAT_200a0e50[] = {
    {1, "Const"}, {2, "Scale"}, {3, "Start"}, {4, "Freq"}, {0, 0}
};
OGLScriptKeyword DAT_200a0e78[] = {{1, "UScale"}, {2, "VScale"}, {0, 0}};
OGLScriptKeyword DAT_200a0e90[] = {{1, "UScroll"}, {2, "VScroll"}, {0, 0}};
OGLScriptKeyword DAT_200a0ea8[] = {
    {1, "Form"}, {2, "Const"}, {3, "Scale"}, {4, "Start"}, {5, "Freq"}, {0, 0}
};
OGLScriptKeyword DAT_200a0ed8[] = {{1, "VecsU"}, {2, "VecsV"}, {0, 0}};
OGLScriptKeyword DAT_200a0ef0[] = {{1, "Angle"}, {2, "Time"}, {0, 0}};
OGLScriptKeyword DAT_200a0f08[] = {
    {1, "Turbulence"}, {2, "Scale"}, {3, "Scroll"}, {4, "ConstScroll"},
    {5, "Stretch"}, {6, "Transform"}, {7, "Rotate"}, {0, 0}
};
}

// Each parser owns its exception frame. Unlike the material parser, these
// prefer the delimited value to the token name when both are present.
#define READ_MODIFIER(table, label) \
    char *name, *value; \
    int token; \
    while ((token = ParseScriptNamedToken(&text, table, &name, &value)) > 0) { \
        char* arg = value ? value : name; \
        if (!arg || !*arg) { \
            g_pEngine_import->methods->log(g_pEngine_import, 3, \
                "missing TexMod " label " parm in Effector '%s'\n", effect->name); \
            return 0; \
        } \
        switch (token) {
#define END_MODIFIER(label, id) \
        default: \
            g_pEngine_import->methods->log(g_pEngine_import, 3, \
                "unknown TexMod " label " parm '%s' in Effector '%s'\n", arg, effect->name); \
            return 0; \
        } \
    } \
    mod->kind = id; \
    return 1;

int OGLEffectorManager::EffectorCompileTexCoordTurbulence(OGLTexCoordWave* mod,
                                                          OGLEffector* effect, char* text) {
    try {
        READ_MODIFIER(DAT_200a0e50, "Turbulence")
        case 1: mod->wave.base = ParseScriptFloat(arg); break;
        case 2: mod->wave.amplitude = ParseScriptFloat(arg); break;
        case 3: mod->wave.phase = ParseScriptFloat(arg); break;
        case 4: mod->wave.frequency = ParseScriptFloat(arg); break;
        END_MODIFIER("Turbulence", 2)
    } OGL_CATCH("CEffector::mfCompileTCTurbulence")
}

int OGLEffectorManager::EffectorCompileTexCoordScale(OGLTexCoordPair* mod,
                                                     OGLEffector* effect, char* text) {
    try {
        READ_MODIFIER(DAT_200a0e78, "Scale")
        case 1: mod->first = ParseScriptFloat(arg); break;
        case 2: mod->second = ParseScriptFloat(arg); break;
        END_MODIFIER("Scale", 5)
    } OGL_CATCH("CEffector::mfCompileTCScale")
}

int OGLEffectorManager::EffectorCompileTexCoordScroll(OGLTexCoordPair* mod,
                                                      OGLEffector* effect, char* text, int kind) {
    try {
        READ_MODIFIER(DAT_200a0e90, "Scroll")
        case 1: mod->first = ParseScriptFloat(arg); break;
        case 2: mod->second = ParseScriptFloat(arg); break;
        END_MODIFIER("Scroll", kind)
    } OGL_CATCH("CEffector::mfCompileTCScroll")
}

int OGLEffectorManager::EffectorCompileTexCoordStretch(OGLTexCoordWave* mod,
                                                       OGLEffector* effect, char* text) {
    try {
        READ_MODIFIER(DAT_200a0ea8, "Stretch")
        case 1: mod->wave.kind = ParseScriptInteger(arg); break;
        case 2: mod->wave.base = ParseScriptFloat(arg); break;
        case 3: mod->wave.amplitude = ParseScriptFloat(arg); break;
        case 4: mod->wave.phase = ParseScriptFloat(arg); break;
        case 5: mod->wave.frequency = ParseScriptFloat(arg); break;
        END_MODIFIER("Stretch", 6)
    } OGL_CATCH("CEffector::mfCompileTCStretch")
}

int OGLEffectorManager::EffectorCompileTexCoordTransform(OGLTexCoordTransform* mod,
                                                         OGLEffector* effect, char* text) {
    try {
        OGLTexCoordTransform::Row row;
        READ_MODIFIER(DAT_200a0ed8, "Transform")
        case 1:
            ParseThreeFloats(arg, row.xyz);
            mod->u.xyz[0] = row.xyz[0];
            mod->u.xyz[1] = row.xyz[1];
            mod->u.xyz[2] = row.xyz[2];
            break;
        case 2:
            ParseThreeFloats(arg, row.xyz);
            mod->v.xyz[0] = row.xyz[0];
            mod->v.xyz[1] = row.xyz[1];
            mod->v.xyz[2] = row.xyz[2];
            break;
        END_MODIFIER("Transform", 1)
    } OGL_CATCH("CEffector::mfCompileTCTransform")
}

int OGLEffectorManager::EffectorCompileTexCoordRotate(OGLTexCoordPair* mod,
                                                      OGLEffector* effect, char* text) {
    try {
        READ_MODIFIER(DAT_200a0ef0, "Rotate")
        case 1: mod->first = ParseScriptFloat(arg); break;
        case 2: mod->second = ParseScriptFloat(arg); break;
        END_MODIFIER("Rotate", 7)
    } OGL_CATCH("CEffector::mfCompileTCRotate")
}
#undef READ_MODIFIER
#undef END_MODIFIER

#define ADD_MODIFIER(type, label, compile) \
    if (arg && *arg) { \
        type* mod = new type; \
        if (compile) map->modifiers.Append(mod); \
        else delete mod; \
    } else g_pEngine_import->methods->log(g_pEngine_import, 3, \
        "missing TexMod " label " parms in Effector '%s'\n", effect->name)

void OGLEffectorManager::ParseEffectorTextureCoordinateModifiers(OGLEffector* effect,
    OGLEffectorLayer* layer, char* text, OGLTextureLayer* map) {
    try {
        char *name, *value;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200a0f08, &name, &value)) > 0) {
            char* arg = 0;
            if (value) arg = value;
            else if (name) arg = name;
            switch (token) {
            case 1:
                ADD_MODIFIER(OGLTexCoordWave, "Turbulence", EffectorCompileTexCoordTurbulence(mod, effect, value));
                break;
            case 2:
                ADD_MODIFIER(OGLTexCoordPair, "Scale", EffectorCompileTexCoordScale(mod, effect, value));
                break;
            case 3:
                ADD_MODIFIER(OGLTexCoordPair, "Scroll", EffectorCompileTexCoordScroll(mod, effect, value, 3));
                break;
            case 4:
                ADD_MODIFIER(OGLTexCoordPair, "ConstScroll", EffectorCompileTexCoordScroll(mod, effect, value, 4));
                break;
            case 5:
                ADD_MODIFIER(OGLTexCoordWave, "Stretch", EffectorCompileTexCoordStretch(mod, effect, value));
                break;
            case 6:
                ADD_MODIFIER(OGLTexCoordTransform, "Transform", EffectorCompileTexCoordTransform(mod, effect, value));
                break;
            case 7:
                ADD_MODIFIER(OGLTexCoordPair, "Rotate", EffectorCompileTexCoordRotate(mod, effect, value));
                break;
            default:
                g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "unknown TexMod '%s' in Effector '%s'\n", arg, effect->name);
            }
        }
        map->modifiers.Shrink();
    } OGL_CATCH("CEffector::mfCompileTexModificate")
}
#undef ADD_MODIFIER
