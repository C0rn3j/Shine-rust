#include "../ShineMap/effector.h"

extern "C" {
int __cdecl _stricmp(const char*, const char*);
char* __cdecl strchr(const char*, int);
char* __cdecl strncpy(char*, const char*, unsigned int);
int __cdecl isdigit(int);
long __cdecl strtol(const char*, char**, int);
int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
#pragma intrinsic(strcpy, strcat)

static EffectorKeyword g_kwWaveGen[] = {
    {1, "Type"}, {2, "Level"}, {3, "Amp"}, {4, "Phase"}, {5, "Freq"}, {6, "Clamp"}, {0, 0}
};
static EffectorKeyword g_kwDeform[] = {
    {1, "Div"}, {2, "DeformGen"}, {0, 0}
};
static EffectorKeyword g_kwMaterial[] = {
    {1, "Type"}, {2, "Friction"}, {3, "FootSound"}, {4, "RFootSound"},
    {5, "HitSound"}, {6, "ExplodeSound"}, {7, "AmbientSound"}, {0, 0}
};
static EffectorKeyword g_kwFlare[] = {
    {1, "Flare"}, {2, "RgbStyle"}, {3, "ColorScale"}, {4, "Offset"},
    {5, "EmitType"}, {6, "NoBreakable"},
#ifdef SHINEMAP_V51
    {7, "NoLStyle"},
#endif
    {0, 0}
};
static EffectorKeyword g_kwTurb[] = {
    {1, "Const"}, {2, "Scale"}, {3, "Start"}, {4, "Freq"}, {0, 0}
};
static EffectorKeyword g_kwScale[] = {
    {1, "UScale"}, {2, "VScale"}, {0, 0}
};
static EffectorKeyword g_kwScroll[] = {
    {1, "UScroll"}, {2, "VScroll"}, {0, 0}
};
static EffectorKeyword g_kwStretch[] = {
    {1, "Form"}, {2, "Const"}, {3, "Scale"}, {4, "Start"}, {5, "Freq"}, {0, 0}
};
static EffectorKeyword g_kwTransform[] = {
    {1, "VecsU"}, {2, "VecsV"}, {0, 0}
};
static EffectorKeyword g_kwRotate[] = {
    {1, "Angle"}, {2, "Time"}, {0, 0}
};
static EffectorKeyword g_kwTexMod[] = {
    {1, "Turbulence"}, {2, "Scale"}, {3, "Scroll"}, {4, "ConstScroll"},
    {5, "Stretch"}, {6, "Transform"}, {7, "Rotate"}, {0, 0}
};
static EffectorKeyword g_kwSequence[] = {
    {1, "Maps"}, {2, "Time"}, {3, "Random"}, {4, "Loop"}, {0, 0}
};
}

// @va sym=?ParseEffectorWaveGen@BakeEffectorManager@@QAEXPAUBakeWaveGen@@PAD@Z name=ParseEffectorWaveGen v50=0x00440770 v51=0x00449f10
void BakeEffectorManager::ParseEffectorWaveGen(BakeWaveGen* wave, char* cursor) {
    wave->clamp_mode = 0;
    char *name, *value;
    int token;
    while ((token = ReadEffectorDirective(&cursor, g_kwWaveGen, &name, &value)) > 0) {
        switch (token) {
        case 1:
            if (!_stricmp(value, "Sin")) wave->kind = 1;
            else if (!_stricmp(value, "Square")) wave->kind = 2;
            else if (!_stricmp(value, "Triangle")) wave->kind = 3;
            else if (!_stricmp(value, "SawTooth")) wave->kind = 4;
            else if (!_stricmp(value, "InverseSawTooth") || !_stricmp(value, "InvSawTooth"))
                wave->kind = 5;
            else if (!_stricmp(value, "Hill")) wave->kind = 6;
            else if (!_stricmp(value, "InverseHill") || !_stricmp(value, "InvHill"))
                wave->kind = 7;
            else wave->kind = 0;
            break;
        case 2: wave->base = ParseEffectorFloat(value); break;
        case 3: wave->amplitude = ParseEffectorFloat(value); break;
        case 4: wave->phase = ParseEffectorFloat(value); break;
        case 5: wave->frequency = ParseEffectorFloat(value); break;
        case 6: wave->clamp_mode = 1; break;
        }
    }
}

// @va sym=?ParseEffectorDeformVertexes@BakeEffectorManager@@QAEXPAUBakeEffector@@PAD1@Z name=BakeEffectorManager::ParseEffectorDeformVertexes v50=0x00440960 v51=0x0044a100
void BakeEffectorManager::ParseEffectorDeformVertexes(BakeEffector* effect, char* deformType, char* cursor) {
    if (effect->nDeformCount == 4) {
        PrintCompilerDiagnostic(3, "MAX_DEFORMSTAGES hit (%d) in Effector '%s' (skipping)\n",
            4, effect->aName);
        return;
    }
    BakeDeformStage* stage = &effect->aDeforms[effect->nDeformCount];
    if (!_stricmp(deformType, "Bulge")) stage->kind = 2;
    else if (!_stricmp(deformType, "Wave")) stage->kind = 1;
    else if (!_stricmp(deformType, "Squeeze")) stage->kind = 3;
    else {
        PrintCompilerDiagnostic(3, "Unknown deform type %s in Effector '%s' (skipping)\n",
            deformType, effect->aName);
        return;
    }
    char *name, *value;
    int token;
    while ((token = ReadEffectorDirective(&cursor, g_kwDeform, &name, &value)) > 0) {
        switch (token) {
        case 1: {
            float div = ParseEffectorFloat(value);
            if (div != 0.0f) {
                stage->inv_div = 1.0f / div;
            } else {
                stage->inv_div = 100.0f;
                PrintCompilerDiagnostic(3,
                    "illegal div value of 0 in DeformVertexes command for Effector '%s'\n",
                    effect->aName);
            }
            break;
        }
        case 2:
            ParseEffectorWaveGen(&stage->wave, value);
            break;
        }
    }
    ++effect->nDeformCount;
}

// @va sym=?ParseEffectorMaterial@BakeEffectorManager@@QAEHPAUBakeEffector@@PAD1@Z name=ParseEffectorMaterial v50=0x00440ac0 v51=0x0044a260
int BakeEffectorManager::ParseEffectorMaterial(BakeEffector* effect, char* materialName, char* cursor) {
    CMaterial* mat = FindOrCreateMaterial(materialName, 0);
    if (!mat) return 0;
    char *name, *value;
    int token;
    while ((token = ReadEffectorDirective(&cursor, g_kwMaterial, &name, &value)) > 0) {
        char* arg = 0;
        if (name) arg = name;
        else if (value) arg = value;
        switch (token) {
        case 1:
            if (!arg || !*arg) {
                PrintCompilerDiagnostic(3,
                    "missing Type argument for material '%s' in Materials Effector '%s'\n",
                    materialName, effect->aName);
                break;
            }
            if (!_stricmp(arg, "Stone")) mat->nMaterialType = 1;
            else if (!_stricmp(arg, "Glass")) mat->nMaterialType = 2;
            else if (!_stricmp(arg, "Wood")) mat->nMaterialType = 3;
            else if (!_stricmp(arg, "Water")) mat->nMaterialType = 4;
            else if (!_stricmp(arg, "HotLava")) mat->nMaterialType = 5;
            else if (!_stricmp(arg, "Metal")) mat->nMaterialType = 6;
            else if (!_stricmp(arg, "Poison")) mat->nMaterialType = 7;
            else if (!_stricmp(arg, "Soft")) mat->nMaterialType = 8;
            break;
        case 2:
            if (!arg || !*arg) {
                PrintCompilerDiagnostic(3,
                    "missing Friction argument for material '%s' in Materials Effector '%s'\n",
                    materialName, effect->aName);
                break;
            }
            mat->flFriction = ParseEffectorFloat(arg);
            break;
        case 3:
        case 4:
        case 5:
        case 6:
        case 7:
            break;
        default:
            PrintCompilerDiagnostic(3,
                "Unknown Material Effector command '%s' in '%s'\n", value, effect->aName);
            return 0;
        }
    }
    if (!mat || !mat->nMaterialType) return 0;
    if (mat->flFriction != 0.0f) mat->flFriction = 1.0f;
    return 1;
}

// @va sym=?ParseEffectorFlare@BakeEffectorManager@@QAEHPAUBakeEffector@@PAD@Z name=ParseEffectorFlare v50=0x00440cf0 v51=0x0044a490
int BakeEffectorManager::ParseEffectorFlare(BakeEffector* effect, char* body) {
    effect->flFlareScale = 1.0f;
#ifndef SHINEMAP_V51
    *(int*)((char*)effect + 0x20f8) = 1;
#else
    *(int*)((char*)effect + 0x20fc) = 1;
#endif
    char *name, *value;
    int token;
    while ((token = ReadEffectorDirective(&body, g_kwFlare, &name, &value)) > 0) {
        char* arg = 0;
        if (name) arg = name;
        else if (value) arg = value;
        switch (token) {
        case 1:
            if (!arg || !*arg)
                PrintCompilerDiagnostic(3, "missing Flare argument for Light in Effector '%s'\n",
                    effect->aName);
            else {
                effect->pFlare = ResolveBakeEffector(arg, -1, 2, 0);
                if (effect->pFlare->dwFlags & 0x30000)
                    effect->pFlare = 0;
            }
            break;
        case 2:
            if (!arg || !*arg)
                PrintCompilerDiagnostic(3, "missing RgbStyle argument for Light in Effector '%s'\n",
                    effect->aName);
            else if (!_stricmp(arg, "Poly")) effect->nRgbStyle = 2;
            else if (!_stricmp(arg, "Identity")) effect->nRgbStyle = 0;
            else if (!_stricmp(arg, "LightStyle")) {
                effect->nRgbStyle = 3;
                if (!value || !*value) {
                    PrintCompilerDiagnostic(3,
                        "missing RgbStyle LightStyle value in Effector '%s'\n", effect->aName);
                    effect->nSurfLStyle = 0;
                } else {
                    effect->nSurfLStyle = ParseEffectorInteger(value);
                }
            } else if (!_stricmp(arg, "Fixed")) {
                effect->nRgbStyle = 1;
                if (!value || !*value) {
                    PrintCompilerDiagnostic(3,
                        "missing RgbStyle Fixed value in Effector '%s'\n", effect->aName);
                    effect->aFixedRgb[0] = 1.0f;
                    effect->aFixedRgb[1] = 1.0f;
                    effect->aFixedRgb[2] = 1.0f;
                    effect->aFixedRgb[3] = 1.0f;
                } else {
                    ParseEffectorColorOrRgba(value, effect->aFixedRgb);
                }
            } else if (!_stricmp(arg, "LightStyle")) {
                effect->nRgbStyle = 3;
                if (value && *value)
                    effect->nFieldFlare18 = ParseEffectorInteger(value);
            } else {
                effect->nRgbStyle = 0;
            }
            break;
        case 3:
            if (!arg || !*arg)
                PrintCompilerDiagnostic(3, "missing ColorScale argument for Light in Effector '%s'\n",
                    effect->aName);
            else
                effect->flFlareScale = ParseEffectorFloat(arg);
            break;
        case 4:
            if (!arg || !*arg)
                PrintCompilerDiagnostic(3, "missing Offset argument for Light in Effector '%s'\n",
                    effect->aName);
            else
                effect->flFlareOffset = ParseEffectorFloat(arg);
            break;
        case 5:
            if (!arg || !*arg)
                PrintCompilerDiagnostic(3, "missing EmitType argument for Light in Effector '%s'\n",
                    effect->aName);
            else if (!_stricmp(arg, "Poly")) effect->nFlareEmitType = 0;
            else if (!_stricmp(arg, "Point")) effect->nFlareEmitType = 1;
            break;
        case 6:
            effect->nFlareNoBreakable = 1;
            break;
#ifdef SHINEMAP_V51
        case 7:
            effect->nFlareNoLStyle = 1;
            break;
#endif
        }
    }
    if (effect->flFlareScale <= 0.0f) effect->flFlareScale = 1.0f;
    return effect->pFlare != 0;
}

#define READ_MODIFIER(table, label) \
    char *name, *value; \
    int token; \
    while ((token = ReadEffectorDirective(&text, table, &name, &value)) > 0) { \
        char* arg = value ? value : name; \
        if (!arg || !*arg) { \
            PrintCompilerDiagnostic(3, \
                "missing TexMod " label " parm in Effector '%s'\n", effect->aName); \
            return 0; \
        } \
        switch (token) {
#define END_MODIFIER(label, id) \
        default: \
            PrintCompilerDiagnostic(3, \
                "unknown TexMod " label " parm '%s' in Effector '%s'\n", arg, effect->aName); \
            return 0; \
        } \
    } \
    mod->kind = id; \
    return 1;

// @va sym=?ParseTexModTurbulence@BakeEffectorManager@@QAEHPAUBakeTexMod@@PAUBakeEffector@@PAD@Z name=ParseTexModTurbulence v50=0x00441d40 v51=0x0044b4f0
int BakeEffectorManager::ParseTexModTurbulence(BakeTexMod* mod, BakeEffector* effect, char* text) {
    READ_MODIFIER(g_kwTurb, "Turbulence")
    case 1: mod->wave.base = ParseEffectorFloat(arg); break;
    case 2: mod->wave.amplitude = ParseEffectorFloat(arg); break;
    case 3: mod->wave.phase = ParseEffectorFloat(arg); break;
    case 4: mod->wave.frequency = ParseEffectorFloat(arg); break;
    END_MODIFIER("Turbulence", 2)
}

// @va sym=?ParseTexModScale@BakeEffectorManager@@QAEHPAUBakeTexMod@@PAUBakeEffector@@PAD@Z name=ParseTexModScale v50=0x00441e50 v51=0x0044b600
int BakeEffectorManager::ParseTexModScale(BakeTexMod* mod, BakeEffector* effect, char* text) {
    READ_MODIFIER(g_kwScale, "Scale")
    case 1: mod->uScale = ParseEffectorFloat(arg); break;
    case 2: mod->vScale = ParseEffectorFloat(arg); break;
    END_MODIFIER("Scale", 5)
}

// @va sym=?ParseTexModScroll@BakeEffectorManager@@QAEHPAUBakeTexMod@@PAUBakeEffector@@PADH@Z name=ParseTexModScroll v50=0x00441f20 v51=0x0044b6d0
int BakeEffectorManager::ParseTexModScroll(BakeTexMod* mod, BakeEffector* effect, char* text, int kind) {
    READ_MODIFIER(g_kwScroll, "Scroll")
    case 1: mod->uScroll = ParseEffectorFloat(arg); break;
    case 2: mod->vScroll = ParseEffectorFloat(arg); break;
    END_MODIFIER("Scroll", kind)
}

// @va sym=?ParseTexModStretch@BakeEffectorManager@@QAEHPAUBakeTexMod@@PAUBakeEffector@@PAD@Z name=ParseTexModStretch v50=0x00441ff0 v51=0x0044b7a0
int BakeEffectorManager::ParseTexModStretch(BakeTexMod* mod, BakeEffector* effect, char* text) {
    READ_MODIFIER(g_kwStretch, "Stretch")
    case 1: mod->wave.kind = ParseEffectorInteger(arg); break;
    case 2: mod->wave.base = ParseEffectorFloat(arg); break;
    case 3: mod->wave.amplitude = ParseEffectorFloat(arg); break;
    case 4: mod->wave.phase = ParseEffectorFloat(arg); break;
    case 5: mod->wave.frequency = ParseEffectorFloat(arg); break;
    END_MODIFIER("Stretch", 6)
}

// @va sym=?ParseTexModTransform@BakeEffectorManager@@QAEHPAUBakeTexMod@@PAUBakeEffector@@PAD@Z name=ParseTexModTransform v50=0x00442120 v51=0x0044b8d0
int BakeEffectorManager::ParseTexModTransform(BakeTexMod* mod, BakeEffector* effect, char* text) {
    float row[3];
    READ_MODIFIER(g_kwTransform, "Transform")
    case 1:
        ParseEffectorVec3(arg, row);
        mod->vecU[0] = row[0];
        mod->vecU[1] = row[1];
        mod->vecU[2] = row[2];
        break;
    case 2:
        ParseEffectorVec3(arg, row);
        mod->vecV[0] = row[0];
        mod->vecV[1] = row[1];
        mod->vecV[2] = row[2];
        break;
    END_MODIFIER("Transform", 1)
}

// @va sym=?ParseTexModRotate@BakeEffectorManager@@QAEHPAUBakeTexMod@@PAUBakeEffector@@PAD@Z name=ParseTexModRotate v50=0x00442230 v51=0x0044b9e0
int BakeEffectorManager::ParseTexModRotate(BakeTexMod* mod, BakeEffector* effect, char* text) {
    READ_MODIFIER(g_kwRotate, "Rotate")
    case 1: mod->rotAngle = ParseEffectorFloat(arg); break;
    case 2: mod->wave.frequency = ParseEffectorFloat(arg); break;
    END_MODIFIER("Rotate", 7)
}
#undef READ_MODIFIER
#undef END_MODIFIER

#define ADD_MODIFIER(label, call) \
    if (arg && *arg) { \
        if (call) { ++i; ++mod; } \
    } else PrintCompilerDiagnostic(3, "missing TexMod " label " parms in Effector '%s'\n", effect->aName)

// @va sym=?ParseEffectorTexMod@BakeEffectorManager@@QAEXPAUBakeEffector@@PAUBakeLayer@@PAD@Z name=ParseEffectorTexMod v50=0x00442300 v51=0x0044bab0
#pragma inline_depth(0)
void BakeEffectorManager::ParseEffectorTexMod(BakeEffector* effect, BakeLayer* layer, char* text) {
    BakeTexMod* mod = layer->aTexMods;
    int i = 0;
    for (; i < 4; ++i, ++mod) {
        if (!mod->kind) break;
    }
    if (i == 4) {
        PrintCompilerDiagnostic(3, "too many TexMod stages in Effector '%s'\n", effect->aName);
        return;
    }
    char *name, *value;
    int token;
    while ((token = ReadEffectorDirective(&text, g_kwTexMod, &name, &value)) > 0) {
        char* arg = 0;
        if (value) arg = value;
        else if (name) arg = name;
        if (i == 4 && arg && *arg) {
            PrintCompilerDiagnostic(3, "too many TexMod stages in Effector '%s'\n", effect->aName);
            return;
        }
        switch (token) {
        case 1: ADD_MODIFIER("Turbulence", ParseTexModTurbulence(mod, effect, value)); break;
        case 2: ADD_MODIFIER("Scale", ParseTexModScale(mod, effect, value)); break;
        case 3: ADD_MODIFIER("Scroll", ParseTexModScroll(mod, effect, value, 3)); break;
        case 4: ADD_MODIFIER("ConstScroll", ParseTexModScroll(mod, effect, value, 4)); break;
        case 5: ADD_MODIFIER("Stretch", ParseTexModStretch(mod, effect, value)); break;
        case 6: ADD_MODIFIER("Transform", ParseTexModTransform(mod, effect, value)); break;
        case 7: ADD_MODIFIER("Rotate", ParseTexModRotate(mod, effect, value)); break;
        default:
            PrintCompilerDiagnostic(3, "unknown TexMod '%s' in Effector '%s'\n", arg, effect->aName);
        }
    }
}
#pragma inline_depth()
#undef ADD_MODIFIER

// @va sym=?ParseEffectorSequence@BakeEffectorManager@@QAEHPAUBakeEffector@@PAUBakeLayer@@PAD@Z name=ParseEffectorSequence v50=0x00442540 v51=0x0044bcf0
int BakeEffectorManager::ParseEffectorSequence(BakeEffector* effect, BakeLayer* layer, char* text) {
    char maps[256];
    char *name, *value;
    int token;
    int loop = 0;
    while ((token = ReadEffectorDirective(&text, g_kwSequence, &name, &value)) > 0) {
        char* arg = 0;
        if (name) arg = name;
        else if (value) arg = value;
        switch (token) {
        case 1:
            if (!arg || !*arg) {
                PrintCompilerDiagnostic(3,
                    "missing Maps Sequence argument for layer %d in Effector '%s'\n",
                    layer - effect->aLayers, effect->aName);
                return 0;
            }
            strcpy(maps, arg);
            break;
        case 2:
            if (!arg || !*arg) {
                PrintCompilerDiagnostic(3,
                    "missing Time Sequence argument for layer %d in Effector '%s'\n",
                    layer - effect->aLayers, effect->aName);
                return 0;
            }
            ParseEffectorFloat(arg);
            break;
        case 4:
            loop = 1;
            break;
        case 3:
            if (!arg || !*arg) {
                PrintCompilerDiagnostic(3,
                    "missing Random Sequence argument for layer %d in Effector '%s'\n",
                    layer - effect->aLayers, effect->aName);
                return 0;
            }
            ParseEffectorInteger(arg);
            break;
        }
    }
    if (!maps[0]) return 0;
    if (strchr(maps, '#'))
        LoadEffectorSequenceTexture(effect, layer, maps);
    else
        layer->pTexture = LoadBakeTexture(maps);
    return layer->pTexture != 0;
}

// @va sym=?LoadEffectorSequenceTexture@BakeEffectorManager@@QAEHPAUBakeEffector@@PAUBakeLayer@@PAD@Z name=LoadEffectorSequenceTexture v50=0x00443720 v51=0x0044d650
int BakeEffectorManager::LoadEffectorSequenceTexture(BakeEffector* effect, BakeLayer* layer, char* pattern) {
    if (!strchr(pattern, '#')) return 0;
    int width = 0;
    int i = 0;
    int first = -1;
    int pos = -1;
    for (; pattern[i]; ++i) {
        if (pattern[i] == '#') {
            ++width;
            if (first == -1) first = i;
        } else if (first >= 0 && pos < 0) pos = i;
    }
    if (!width) return 0;
    char number[64], format[64], prefix[64], suffix[64], path[64];
    strncpy(prefix, pattern, first);
    prefix[first] = 0;
    for (i = 0; isdigit(pattern[pos]); ++i, ++pos) number[i] = pattern[pos];
    number[i] = 0;
    int start = strtol(number, 0, 10);
    ++pos;
    for (i = 0; isdigit(pattern[pos]); ++i, ++pos) number[i] = pattern[pos];
    number[i] = 0;
    int end = strtol(number, 0, 10);
    strcpy(suffix, pattern + pos);
    char precision[4];
    precision[0] = (char)('0' + width);
    precision[1] = 0;
    strcpy(format, "%s%.");
    strcat(format, precision);
    strcat(format, "d%s");
    for (i = 0; i < end - start + 1; ++i) {
        sprintf(path, format, prefix, start + i, suffix);
        layer->pTexture = LoadBakeTexture(path);
        break;
    }
    return 0;
}
