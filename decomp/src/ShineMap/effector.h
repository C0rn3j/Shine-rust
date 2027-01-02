#ifndef SHINEMAP_EFFECTOR_H
#define SHINEMAP_EFFECTOR_H

extern "C" {
void* __cdecl AllocateCompilerMemory(unsigned int size);
void* __cdecl ReallocateCompilerMemory(void* ptr, unsigned int size);
void __cdecl FreeCompilerMemory(void* ptr);
void __cdecl PrintCompilerDiagnostic(int level, const char* fmt, ...);
void __cdecl AbortCompilerFormatted(const char* fmt, ...);
void* __cdecl memset(void* dst, int val, unsigned int count);
char* __cdecl strcpy(char* dst, const char* src);
#pragma intrinsic(memset, strcpy)
}

#if defined(SHINEMAP_V51) && defined(SHINEMAP_NEED_NEW)
inline void* __cdecl operator new(unsigned int size) {
    void* p = AllocateCompilerMemory(size);
    memset(p, 0, size);
    return p;
}
inline void __cdecl operator delete(void* p) {
    FreeCompilerMemory(p);
}
#endif

struct EffectorKeyword {
    int id;
    const char* text;
};

struct OGLColorRGBA {
    float r, g, b, a;

    OGLColorRGBA() {}
    OGLColorRGBA(float red, float green, float blue, float alpha = 1.0f)
        : r(red), g(green), b(blue), a(alpha) {}

    OGLColorRGBA operator=(const OGLColorRGBA& rhs);
};

struct OGLNamedColor {
    char* name;
    OGLColorRGBA color;

    OGLNamedColor(char* label, const OGLColorRGBA& value) {
        name = label;
        color = value;
    }
};

typedef char _check_OGLColorRGBA_size[sizeof(OGLColorRGBA) == 16 ? 1 : -1];
typedef char _check_OGLNamedColor_size[sizeof(OGLNamedColor) == 20 ? 1 : -1];

struct CMaterial {
    int nIndex;
    char aName[64];
    int nMaterialType;
    int nField48;
    int nField4c;
    int nField50;
    int nField54;
    int nFlags;
    float flFriction;
    int nField60;

    CMaterial() {
        nMaterialType = 0;
        strcpy(aName, "<Unknown>");
        nFlags = 0;
        nField54 = 0;
        nField50 = 0;
        nField48 = 0;
        nField60 = 0;
        flFriction = 1.0f;
    }
};

typedef char _check_CMaterial_size[sizeof(CMaterial) == 100 ? 1 : -1];

struct BakeWaveGen {
    int kind;
    float base;
    float amplitude;
    float phase;
    float frequency;
    int clamp_mode;
};

struct BakeDeformStage {
    int kind;
    BakeWaveGen wave;
    float inv_div;
};

typedef char _check_BakeWaveGen_size[sizeof(BakeWaveGen) == 24 ? 1 : -1];
typedef char _check_BakeDeformStage_size[sizeof(BakeDeformStage) == 32 ? 1 : -1];

struct BakeTexMod {
    int kind;
    BakeWaveGen wave;
    float vecU[3];
    float vecV[3];
    float uScale;
    float vScale;
    float uScroll;
    float vScroll;
    float rotAngle;
};

typedef char _check_BakeTexMod_size[sizeof(BakeTexMod) == 72 ? 1 : -1];

struct BakeTexture;

struct BakeLayer {
    int nField00;
    BakeTexture* pTexture;
    int nField08;
    int nField0c;
    BakeTexMod aTexMods[4];
    unsigned char aPad130[0x3ec - 0x130];
};

typedef char _check_BakeLayer_size[sizeof(BakeLayer) == 1004 ? 1 : -1];

struct BakeEffector {
    char aName[64];
    int nField40;
    int nField44;
    int nField48;
    int nField4c;
    int nField50;
    unsigned int dwFlags;
#ifdef SHINEMAP_V51
    unsigned char aPad58[0x64 - 0x58];
#else
    unsigned char aPad58[0x60 - 0x58];
#endif
    BakeLayer aLayers[8];
    int nField1fc0;
    int nDeformCount;
    BakeDeformStage aDeforms[4];
#ifdef SHINEMAP_V51
    unsigned char aPadFlare[0x2054 - 0x204c];
#else
    unsigned char aPadFlare[0x2050 - 0x2048];
#endif
    BakeEffector* pFlare;
    int nRgbStyle;
    float flFlareScale;
    float aFixedRgb[4];
    int nFieldFlare18;
    float flFlareOffset;
    int nFlareEmitType;
    int nFlareNoBreakable;
#ifdef SHINEMAP_V51
    int nFlareNoLStyle;
    unsigned char aPadEnd[0x212c - 0x2084];
#else
    unsigned char aPadEnd[0x2128 - 0x207c];
#endif
    int nSurfLStyle;
};

struct BakeEffectorManager {
    BakeEffector* ResolveBakeEffector(char* name, int lightmapIndex, int kind, unsigned int options);
    void ParseEffectorWaveGen(BakeWaveGen* wave, char* cursor);
    void ParseEffectorDeformVertexes(BakeEffector* effect, char* deformType, char* cursor);
    int ParseEffectorMaterial(BakeEffector* effect, char* name, char* cursor);
    int ParseEffectorFlare(BakeEffector* effect, char* body);
    int ParseTexModTurbulence(BakeTexMod* mod, BakeEffector* effect, char* cursor);
    int ParseTexModScale(BakeTexMod* mod, BakeEffector* effect, char* cursor);
    int ParseTexModScroll(BakeTexMod* mod, BakeEffector* effect, char* cursor, int kind);
    int ParseTexModStretch(BakeTexMod* mod, BakeEffector* effect, char* cursor);
    int ParseTexModTransform(BakeTexMod* mod, BakeEffector* effect, char* cursor);
    int ParseTexModRotate(BakeTexMod* mod, BakeEffector* effect, char* cursor);
    void ParseEffectorTexMod(BakeEffector* effect, BakeLayer* layer, char* cursor);
    int ParseEffectorSequence(BakeEffector* effect, BakeLayer* layer, char* cursor);
    int LoadEffectorSequenceTexture(BakeEffector* effect, BakeLayer* layer, char* pattern);
};

extern "C" {
void __cdecl SkipEffectorComments(char** cursor);
int __cdecl ReadEffectorDirective(char** cursor, EffectorKeyword* keywords,
                                  char** quotedName, char** value);
float __cdecl ParseEffectorFloat(char* text);
int __cdecl ParseEffectorInteger(char* text);
void __cdecl ParseEffectorVec3(char* text, float* outVec);
void __cdecl ParseEffectorColorOrRgba(char* text, float* outColor);
CMaterial* __cdecl FindOrCreateMaterial(char* name, int readOnly);
BakeTexture* __cdecl LoadBakeTexture(char* name);
}

#endif
