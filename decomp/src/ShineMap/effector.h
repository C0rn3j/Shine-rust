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
struct ProcTree;

struct BakeTextureSlot {
    BakeTexture* pTexture;
    int nTexGen;
    int nField08;
    BakeTexMod aTexMods[4];
    int nField12c;
    int nIsLightmap;
};

typedef char _check_BakeTextureSlot_size[sizeof(BakeTextureSlot) == 0x134 ? 1 : -1];

struct BakeLayer {
    union {
        int nActive;
        int nField00;
    };
    union {
        BakeTextureSlot aSlots[3];
        struct {
            BakeTexture* pTexture;
            int nField08;
            int nField0c;
            BakeTexMod aTexMods[4];
        };
    };
    unsigned char aPad3a0[0x3b8 - 0x3a0];
    int nRgbGen;
    unsigned char aPad3bc[0x3d4 - 0x3bc];
    int nAlphaGen;
    unsigned char aFixedRgba[4];
    unsigned char aPad3dc[0x3ec - 0x3dc];
};

typedef char _check_BakeLayer_size[sizeof(BakeLayer) == 1004 ? 1 : -1];

struct BakeEffector {
    char aName[64];
    int nIndex;
    int nKind;
    BakeTexture* pLightmap;
    int nLightmapIndex;
    unsigned int dwSurfaceFlags;
#ifdef SHINEMAP_V51
    unsigned int dwContentFlags;
#endif
    unsigned int dwFlags;
    int nSort;
    int nCullMode;
    BakeLayer aLayers[8];
    int nField1fc0;
    int nDeformCount;
    BakeDeformStage aDeforms[4];
    unsigned char aPadFlare[8];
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
    unsigned char aPad2084[0x209c - 0x2084];
    float flField209c;
    unsigned char aPad20a0[0x211c - 0x20a0];
    int bHasClientEffect;
    ProcTree* pProcTree;
    unsigned char aPad2124[0x2138 - 0x2124];
    int nLmRes;
    float aMins[3];
    float aMaxs[3];
#else
    unsigned char aPad207c[0x20f8 - 0x207c];
    int bHasClientEffect;
    unsigned char aPad20fc[0x2110 - 0x20fc];
    int nLmRes;
#endif
    float flSurfLight;
    float aSurfColor[4];
    int nSurfLStyle;
    int nNoSkyLight;
    float flField2130;
    float flField2134;
    float aSunColor[3];
    float aSunDirection[3];
    int nLfType;
    int nLfFunc;
    float flLfScale;
    int nLfNormalizedColor;
    int nLfPerPixel;
    BakeTexture* pMapTexture;
    int nMapLayer;
    int nMapSlot;
};

#ifdef SHINEMAP_V51
typedef char _check_BakeEffector_size[sizeof(BakeEffector) == 0x21b0 ? 1 : -1];
#else
typedef char _check_BakeEffector_size[sizeof(BakeEffector) == 0x2170 ? 1 : -1];
#endif

struct BakeEffectorManager {
    char* aScripts[128];
    int nScriptCount;
    int nInitialized;
    BakeEffector* pDefaultEffector;
    int nField20c;
    void* pField210;
    int nField214;
    BakeEffector* pDefaultModel;

    BakeEffectorManager();
    void InitializeEffectorTable();
    void BuildDefaultEffectors();
    void FinalizeBakeEffector(BakeEffector* material);
    int ScanEffectorDirectory(char* directory, int count);
    BakeEffector* AllocateBakeEffector(int kind, int slot);
    BakeEffector* ResolveBakeEffector(char* name, int lightmapIndex, int kind, unsigned int options);
    char* FindEffectorScript(char* name);
    BakeEffector* ParseEffectorBody(BakeEffector* material, char* name, char* body);
    void ParseEffectorParams(BakeEffector* effect, char* cursor);
    void ParseEffectorLightingSettings(BakeEffector* material, char* body);
    int ParseEffectorLayer(BakeEffector* effect, BakeLayer* layer, char* cursor);
    void ParseEffectorWaveGen(BakeWaveGen* wave, char* cursor);
    void ParseEffectorDeformVertexes(BakeEffector* effect, char* deformType, char* cursor);
    int ParseEffectorMaterial(BakeEffector* effect, char* name, char* cursor);
    int ParseEffectorFlare(BakeEffector* effect, char* body);
#ifdef SHINEMAP_V51
    void ParseClientEffect(BakeEffector* effect, char* body, char* typeName);
    void ParseTreeClientEffect(BakeEffector* effect, char* text);
#endif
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
