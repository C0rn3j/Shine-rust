#define SHINEMAP_NEED_NEW
#include "../ShineMap/effector.h"

typedef struct _iobuf FILE;

struct _finddata_t {
    unsigned attrib;
    long time_create;
    long time_access;
    long time_write;
    unsigned long size;
    char name[260];
};

extern "C" {
void* __cdecl ReallocateCompilerMemoryTracked(void* ptr, unsigned int size, const char* tag);
void __cdecl PrintCompilerWarning(const char* fmt, ...);
void __cdecl ResolveCompilerDataPath(const char* rel, const char* dir, char* out);
void __cdecl ConvertSlashesToBackslashes(const char* in, char* out);
int __cdecl CompareStringsIgnoreCase(const char* a, const char* b);
int __cdecl _stricmp(const char* a, const char* b);
char* __cdecl strncpy(char* dst, const char* src, unsigned int count);
int __cdecl sprintf(char* dst, const char* fmt, ...);
int __cdecl sscanf(const char* str, const char* fmt, ...);
FILE* __cdecl fopen(const char* path, const char* mode);
int __cdecl fclose(FILE* fp);
int __cdecl fseek(FILE* fp, long offset, int origin);
long __cdecl ftell(FILE* fp);
unsigned int __cdecl fread(void* buf, unsigned int size, unsigned int count, FILE* fp);
long __cdecl _findfirst(const char* filespec, _finddata_t* fileinfo);
int __cdecl _findnext(long handle, _finddata_t* fileinfo);
int __cdecl _findclose(long handle);
char* __cdecl strcpy(char* dst, const char* src);
char* __cdecl strcat(char* dst, const char* src);
unsigned int __cdecl strlen(const char* s);
void* __cdecl memcpy(void* dst, const void* src, unsigned int count);
double __cdecl cos(double x);
double __cdecl sin(double x);
#pragma intrinsic(strcpy, strcat, strlen, memcpy, cos, sin)

extern char g_szBasePath[];
extern char g_szEffectorsDir[];
extern char* g_pEffectorScriptErrorContext;
}

static EffectorKeyword g_kwScriptHeader[] = {
    {1, ".StartScript"},
    {2, ".EndScript"},
    {3, ".Effector"},
    {4, "Version"},
    {0, 0}
};

static EffectorKeyword g_kwEffectorBody[] = {
    {1, "Params"},
    {3, "Flare"},
    {4, "SunFlares"},
    {5, "CurFlare"},
    {2, "Layer"},
    {6, "ClientEffect"},
    {7, "Orient"},
    {11, "ShineMap"},
    {9, "TexProcedure"},
    {8, "LightStyle"},
    {10, "DeclareMaterial"},
    {0, 0}
};

static EffectorKeyword g_kwLightingSettings[] = {
#ifdef SHINEMAP_V51
    {2, "LMRes"},
    {1, "TransHole"},
    {17, "NoLightmap"},
    {20, "NoDraw"},
    {14, "NoSolid"},
    {18, "NoDamage"},
    {4, "NoImpact"},
    {19, "Hint"},
    {6, "Fog"},
    {3, "Sky"},
    {7, "AreaPortal"},
    {8, "Trans"},
    {5, "Structural"},
    {10, "Water"},
    {11, "Slime"},
    {12, "Lava"},
    {15, "PlayerClip"},
    {16, "MonsterClip"},
    {9, "Origin"},
    {21, "SurfLight"},
    {23, "SurfLStyle"},
    {22, "SurfColor"},
    {24, "SunParms"},
    {30, "MapTexture"},
    {13, "NoSkyLight"},
    {25, "LFType"},
    {29, "LFFunc"},
    {26, "LFScale"},
    {28, "LFPerPixel"},
    {27, "LFNormalizedColor"},
    {31, "Mins"},
    {32, "Maxs"},
#else
    {2, "LMRes"},
    {1, "TransHole"},
    {4, "NoLightmap"},
    {5, "SurfLight"},
    {7, "SurfLStyle"},
    {6, "SurfColor"},
    {8, "SunParms"},
    {14, "MapTexture"},
    {3, "NoSkyLight"},
    {9, "LFType"},
    {13, "LFFunc"},
    {10, "LFScale"},
    {12, "LFPerPixel"},
    {11, "LFNormalizedColor"},
#endif
    {0, 0}
};

struct BakeEffectorArray {
    BakeEffector** data;
    int count;
    int capacity;

    BakeEffectorArray() {
        data = 0;
        count = 0;
        capacity = 0;
    }
    ~BakeEffectorArray() {
        if (data) {
            FreeCompilerMemory(data);
            data = 0;
        }
        capacity = 0;
        count = 0;
    }
    void Realloc() {
        data = (BakeEffector**)ReallocateCompilerMemoryTracked(data, capacity * sizeof(BakeEffector*), "TArray");
    }
};

// @va sym=_$E4 name=InitStaticEffectorManagerA v50=0x0043f9a0 v51=0x00449110..0x0044912d
// @va sym=_$E2 name=DestroyStaticEffectorManagerA v50=0x0043f9c0 v51=0x00449130..0x00449159
BakeEffectorArray g_BakeEffectors;

// @va sym=_$E7 name=InitStaticEffectorManagerB v50=0x0043f9f0 v51=0x00449160
BakeEffectorManager::BakeEffectorManager() {
    nInitialized = 0;
    nScriptCount = 0;
    pDefaultEffector = 0;
    nField20c = 0;
    pDefaultModel = 0;
    pField210 = 0;
}

BakeEffectorManager g_EffectorManager;

int g_nBakeEffectors;
int g_nBakeEffectorCapacity;
int g_nCopyEffectorBase;
BakeTexture* g_pWhiteBakeTexture;
int g_bEffectorSkyFlag;

// @va name=BakeEffectorManager::InitializeEffectorTable v50=0x0043fa20 v51=0x00449190
void BakeEffectorManager::InitializeEffectorTable() {
    nInitialized = 0;
    g_nBakeEffectors = 0;
    g_nBakeEffectorCapacity = 1024;
    g_BakeEffectors.capacity = 1024;
    g_BakeEffectors.Realloc();
    memset(g_BakeEffectors.data, 0, 1024 * sizeof(BakeEffector*));
    nScriptCount = 0;

    char dir[1024];
    ResolveCompilerDataPath(g_szBasePath, g_szEffectorsDir, dir);
    PrintCompilerDiagnostic(4, "Load all effector files...\n");
    PrintCompilerDiagnostic(4, "scanning in directory:");
    PrintCompilerDiagnostic(4, "%s\n", dir);
    int found = ScanEffectorDirectory(dir, 0);
    if (!found) {
        PrintCompilerDiagnostic(4, "Effectors coluldn't be found (assume defaults)\n\n");
        nScriptCount = 0;
    } else if (found == 128) {
        PrintCompilerDiagnostic(4, "MAX_EFFECTOR_FILES were hit (skipping)\n");
        nScriptCount = 128;
    } else {
        PrintCompilerDiagnostic(4, "  %d Effector files found.\n\n", found);
        nScriptCount = found;
    }
    BuildDefaultEffectors();
    nInitialized = 1;
}

// @va name=BakeEffectorManager::BuildDefaultEffectors v50=0x0043fb40 v51=0x004492b0
void BakeEffectorManager::BuildDefaultEffectors() {
    g_pWhiteBakeTexture = LoadBakeTexture("T00/white");
    PrintCompilerDiagnostic(4, "Construct Effector '<default>'...");
    BakeEffector* def = AllocateBakeEffector(0, -1);
    pDefaultEffector = def;
    strcpy(def->aName, "<default>");
    def->aLayers[0].aSlots[0].pTexture = g_pWhiteBakeTexture;
    def->aLayers[0].nActive = 1;
    FinalizeBakeEffector(def);
    PrintCompilerDiagnostic(4, "Ok.\n");

    PrintCompilerDiagnostic(4, "Compile Default Model Effector (\"Models/<Default>\")...");
    BakeEffector* ef = ResolveBakeEffector("Models/<Default>", -1, 4, 0);
    pDefaultModel = ef;
    if (!ef || (ef->dwFlags & 0x10000))
        PrintCompilerDiagnostic(4, "Fail.\n");
    else
        PrintCompilerDiagnostic(4, "Ok.\n");

    PrintCompilerDiagnostic(4, "Compile System Effector 'SunFlares'...");
    ef = ResolveBakeEffector("SunFlares", -1, 0, 0);
    if (!ef || (ef->dwFlags & 0x10000))
        PrintCompilerDiagnostic(4, "Fail.\n");
    else
        PrintCompilerDiagnostic(4, "Ok.\n");

    PrintCompilerDiagnostic(4, "Compile System Effector 'Materials'...");
    ef = ResolveBakeEffector("Materials", -1, 0, 0);
    if (!ef || (ef->dwFlags & 0x10000))
        PrintCompilerDiagnostic(4, "Fail.\n");
    else
        PrintCompilerDiagnostic(4, "Ok.\n");
}

// @va name=FinalizeBakeEffector v50=0x0043fca0 v51=0x00449410
void BakeEffectorManager::FinalizeBakeEffector(BakeEffector* material) {
    unsigned int flags = material->dwFlags;
    if (flags & 0x40000)
        material->nSort = 2;
    if ((flags & 0x800000) && material->nSort == 0)
        material->nSort = 4;
    if (flags & 0x200000)
        material->nSort = 12;

    if (material->aLayers[0].aSlots[0].pTexture) {
        for (int i = 0; i < 8; ++i) {
            if (!material->aLayers[i].nActive) break;
            if (!material->aLayers[i].aSlots[0].nTexGen)
                material->aLayers[i].aSlots[0].nTexGen = 1;
        }
    }

    if (material->nDeformCount) {
        material->dwFlags |= 0x4000;
    } else {
        for (int i = 0; i < 8; ++i) {
            BakeLayer* l = &material->aLayers[i];
            if (!l->nActive) break;
            if (l->nRgbGen == 6 || l->nRgbGen == 12 || l->nRgbGen == 11 ||
                l->nAlphaGen == 5 || l->nAlphaGen == 12 ||
                l->aSlots[0].nField08 > 2 || l->aSlots[0].aTexMods[0].kind != 0) {
                material->dwFlags |= 0x4000;
            }
        }
    }

    unsigned int finalFlags = material->dwFlags;
    unsigned int surf = material->dwSurfaceFlags;
    if (finalFlags & 0x40000)
        surf |= 4;
    if (finalFlags & 0x200000)
        surf |= 0x400;
    material->dwSurfaceFlags = surf;

    int layerIdx, slotIdx;
    for (layerIdx = 0; layerIdx < 8; ++layerIdx) {
        if (!material->aLayers[layerIdx].nActive) continue;
        for (slotIdx = 0; slotIdx < 3; ++slotIdx) {
            if (material->aLayers[layerIdx].aSlots[slotIdx].pTexture &&
                !material->aLayers[layerIdx].aSlots[slotIdx].nIsLightmap)
                goto found_slot;
        }
    }
found_slot:
    if (layerIdx == 8 || slotIdx == 3 ||
        !material->aLayers[layerIdx].aSlots[slotIdx].pTexture ||
        layerIdx < 0 || slotIdx < 0) {
        material->nMapSlot = -1;
        material->nMapLayer = -1;
        if ((finalFlags & 0x240000) && !material->pMapTexture)
            material->pMapTexture = g_pWhiteBakeTexture;
    } else {
        material->nMapSlot = slotIdx;
        material->nMapLayer = layerIdx;
        if (!material->pMapTexture)
            material->pMapTexture = material->aLayers[layerIdx].aSlots[slotIdx].pTexture;
    }
}

// @va name=BakeEffectorManager::ScanEffectorDirectory v50=0x0043fe60 v51=0x004495d0
int BakeEffectorManager::ScanEffectorDirectory(char* directory, int count) {
    char pattern[128];
    char fullPath[128];
    char subDir[128];
    _finddata_t fd;

    if (count == 128)
        return 128;

    strcpy(pattern, directory);
    strcat(pattern, "*.*");
    ConvertSlashesToBackslashes(pattern, pattern);

    long handle = _findfirst(pattern, &fd);
    if (handle == -1)
        return count;

    do {
        if (fd.name[0] != '.') {
            if (fd.attrib & 0x10) {
                sprintf(subDir, "%s%s/", directory, fd.name);
                count = ScanEffectorDirectory(subDir, count);
            } else {
                strcpy(fullPath, directory);
                strcat(fullPath, fd.name);
                int len = (int)strlen(fullPath) - 4;
                if (len > 0 && !CompareStringsIgnoreCase(fullPath + len, ".ses")) {
                    FILE* fp = fopen(fullPath, "rb");
                    if (fp) {
                        fseek(fp, 0, 2);
                        int sz = ftell(fp);
                        if (!sz) {
                            fclose(fp);
                        } else {
                            char* buf = (char*)AllocateCompilerMemory(sz + 1);
                            if (!buf) {
                                fclose(fp);
                                AbortCompilerFormatted("Can't allocate %d bytes for effector file '%s'\n", sz + 1, fullPath);
                            }
                            aScripts[count] = buf;
                            buf[sz] = 0;
                            fseek(fp, 0, 0);
                            fread(buf, 1, sz, fp);
                            fclose(fp);
                            ++count;
                            if (count == 128)
                                return 128;
                        }
                    }
                }
            }
        }
    } while (_findnext(handle, &fd) != -1);

    _findclose(handle);
    return count;
}

// @va name=AllocateBakeEffector v50=0x004400e0 v51=0x00449850
BakeEffector* BakeEffectorManager::AllocateBakeEffector(int kind, int argSlot) {
    int slot;
    if (kind == 6) {
        for (slot = g_nCopyEffectorBase; slot < 1024; ++slot) {
            if (!g_BakeEffectors.data[slot]) goto do_alloc;
        }
        PrintCompilerDiagnostic(3, "MAX_COPY_EFFECTORS hit\n");
        return 0;
    } else {
        slot = g_nBakeEffectors;
        if (slot >= g_nBakeEffectorCapacity) {
            PrintCompilerDiagnostic(3, "MAX_EFFECTORS hit\n");
            return 0;
        }
        if (argSlot < 0) {
            ++g_nBakeEffectors;
        } else {
            slot = argSlot;
        }
    }
do_alloc:
    BakeEffector* ef = (BakeEffector*)AllocateCompilerMemory(sizeof(BakeEffector));
    if (!ef)
        AbortCompilerFormatted("CEffector::mfAlloc: Can't allocate effector %d\n", slot);
    g_BakeEffectors.data[slot] = ef;
    ef->nIndex = slot;
    for (int i = 0; i < 8; ++i)
        ef->aLayers[i].nActive = 0;
    ef->nLmRes = 0;
#ifdef SHINEMAP_V51
    ef->flField209c = 1.0f;
    ef->flLfScale = 1.0f;
    ef->nKind = kind;
    ef->flField2130 = 0.05f;
    ef->flField2134 = 24.0f;
#else
    ef->nKind = kind;
    ef->flField2130 = 0.05f;
    ef->flField2134 = 24.0f;
    ef->flLfScale = 1.0f;
#endif
    return ef;
}

// @va name=BakeEffectorManager::ResolveBakeEffector v50=0x004401e0 v51=0x00449950
BakeEffector* BakeEffectorManager::ResolveBakeEffector(char* name, int lightmapIndex, int kind, unsigned int options) {
    char errCtx[64];
    char copyName[128];
    int firstLm = 0;
    if (lightmapIndex > 128)
        lightmapIndex = -1;

    BakeEffector* templateEf = 0;
    int freeSlot = -1;
    strcpy(copyName, name);
    for (int i = 0; i < g_nBakeEffectors; ++i) {
        BakeEffector* ef = g_BakeEffectors.data[i];
        if (!ef) {
            freeSlot = i;
        } else if (ef->nKind == kind && !CompareStringsIgnoreCase(copyName, ef->aName)) {
            int lm = ef->nLightmapIndex;
            if (lightmapIndex == lm || lm == -3)
                return ef;
            if (!firstLm && lm) {
                firstLm = lm;
                templateEf = ef;
            }
        }
    }
    if (freeSlot < 0 || templateEf)
        freeSlot = -1;

    BakeEffector* ef = AllocateBakeEffector(kind, freeSlot);
    if (!ef)
        return pDefaultEffector;

    int idx = ef->nIndex;
    if (templateEf) {
        *ef = *templateEf;
        ef->nIndex = idx;
        if (ef->pLightmap) {
            ef->nLightmapIndex = lightmapIndex;
            if (lightmapIndex == -2) {
                ef->pLightmap = g_pWhiteBakeTexture;
            } else if (lightmapIndex == -1) {
                PrintCompilerDiagnostic(3, "$Lightmap specified in '%s', no lightmap found in Level file (probably need to re-BSP)\n", ef->aName);
                ef->pLightmap = g_pWhiteBakeTexture;
            } else {
                ef->pLightmap = 0;
            }
        }
        for (int l = 0; l < 8; ++l) {
            if (!ef->aLayers[l].nActive) break;
            for (int s = 0; s < 3; ++s) {
                if (ef->aLayers[l].aSlots[s].nIsLightmap) {
                    ef->aLayers[l].aSlots[s].pTexture = ef->pLightmap;
                    return ef;
                }
            }
        }
        return ef;
    }

    strncpy(ef->aName, copyName, 63);
    ef->nLightmapIndex = lightmapIndex;
    ef->dwSurfaceFlags = options;
    g_pEffectorScriptErrorContext = 0;
    char* body = FindEffectorScript(copyName);
    BakeEffector* parsed;
    if (!body) {
        parsed = 0;
    } else {
        char* prevCtx = g_pEffectorScriptErrorContext;
        sprintf(errCtx, "Effector '%s' script error!\n", copyName);
        g_pEffectorScriptErrorContext = errCtx;
        parsed = ParseEffectorBody(ef, copyName, body);
        g_pEffectorScriptErrorContext = prevCtx;
        delete[] body;
    }

    if (parsed != ef) {
        BakeEffector* def = pDefaultEffector;
        if (parsed == def) {
            if (kind == 4)
                def = pDefaultModel;
            *ef = *def;
            ef->dwFlags |= 0x30000;
            ef->nIndex = idx;
            return ef;
        }
        ef->dwFlags |= 0x10000;
        if (!(options & 0x10))
            ef->dwFlags |= 0x20;
        ef->aLayers[0].nActive = 1;
        if (kind == 3 && ef->nLightmapIndex == -1) {
            ef->aLayers[0].nRgbGen = 6;
            ef->dwFlags |= 0x8000000;
        }
        if (options && (options & 0x10)) {
            ef->aLayers[0].nRgbGen = 10;
            ef->aLayers[0].aFixedRgba[2] = 255;
            ef->aLayers[0].aFixedRgba[1] = 255;
            ef->aLayers[0].aFixedRgba[0] = 255;
            ef->aLayers[0].aFixedRgba[3] = 127;
        }
        ef->aLayers[0].aSlots[0].pTexture = LoadBakeTexture(name);
        FinalizeBakeEffector(ef);
    }
    return ef;
}

// @va name=BakeEffectorManager::FindEffectorScript v50=0x00440570 v51=0x00449ce0
char* BakeEffectorManager::FindEffectorScript(char* name) {
    if (!nScriptCount) {
        PrintCompilerDiagnostic(3, "No Effectors text loaded!\n");
        return 0;
    }
    for (int i = 0; i < nScriptCount; ++i) {
        unsigned int len = strlen(aScripts[i]) + 1;
        char* backup = new char[len];
        memcpy(backup, aScripts[i], len);

        int started = 0;
        char* cursor = aScripts[i];
        char *tokName, *tokVal;
        int token;
        while ((token = ReadEffectorDirective(&cursor, g_kwScriptHeader, &tokName, &tokVal)) >= 0) {
            if (!started && token != 1) continue;
            switch (token) {
            case 1:
                started = 1;
                break;
            case 2:
                goto next_file;
            case 4: {
                float ver = ParseEffectorFloat(tokVal);
                if (ver != 1.0) {
                    PrintCompilerDiagnostic(3, "Effector Script version (%f) must be %f\n", (double)ver, 1.0);
                    goto next_file;
                }
                break;
            }
            case 3:
                if (!CompareStringsIgnoreCase(name, tokName)) {
                    if (!tokVal) goto next_file;
                    unsigned int valLen = strlen(tokVal) + 1;
                    char* copy = new char[valLen];
                    memcpy(copy, tokVal, valLen);
                    memcpy(aScripts[i], backup, len);
                    delete[] backup;
                    return copy;
                }
                break;
            }
        }
    next_file:
        memcpy(aScripts[i], backup, len);
        delete[] backup;
    }
    return 0;
}

// @va name=BakeEffectorManager::ParseEffectorBody v50=0x00443590 v51=0x0044cea0
BakeEffector* BakeEffectorManager::ParseEffectorBody(BakeEffector* material, char* name, char* body) {
    int layers = 0;
    char *tokName, *tokVal;
    int token;
    while ((token = ReadEffectorDirective(&body, g_kwEffectorBody, &tokName, &tokVal)) > 0) {
        switch (token) {
        case 1:
            ParseEffectorParams(material, tokVal);
            break;
        case 3:
            ParseEffectorFlare(material, tokVal);
            break;
        case 10:
            if (!tokName || !*tokName)
                PrintCompilerDiagnostic(3, "missing Material name in 'Materials' Effector (skipping)!\n");
            else
                ParseEffectorMaterial(material, tokName, tokVal);
            break;
        case 6:
            material->bHasClientEffect = 1;
#ifdef SHINEMAP_V51
            ParseClientEffect(material, tokVal, tokName);
#endif
            break;
        case 11:
            ParseEffectorLightingSettings(material, tokVal);
            break;
        case 2:
            if (ParseEffectorLayer(material, &material->aLayers[layers], tokVal)) {
                material->aLayers[layers].nActive = 1;
                ++layers;
            }
            break;
        }
    }
    if (g_bEffectorSkyFlag) {
        g_bEffectorSkyFlag = 0;
        material->dwFlags |= 0x40000;
    }
    if (layers || (material->dwFlags & 0x240000)) {
        material->dwFlags |= 0x2000000;
        if (layers && (material->dwFlags & 0x200000))
            PrintCompilerDiagnostic(3, "Effector '%s' is marked as fogonly in addition to having regular layers %d\n", material->aName, layers);
        FinalizeBakeEffector(material);
    }
    return material;
}

// @va name=BakeEffectorManager::ParseEffectorLightingSettings v50=0x00443230 v51=0x0044c9e0
void BakeEffectorManager::ParseEffectorLightingSettings(BakeEffector* material, char* body) {
    char *tokVal, *tokName;
    int token;
    while ((token = ReadEffectorDirective(&body, g_kwLightingSettings, &tokName, &tokVal)) > 0) {
        char* text = 0;
        if (tokName) text = tokName;
        else if (tokVal) text = tokVal;
        switch (token) {
#ifdef SHINEMAP_V51
        case 25:
            if (!_stricmp(text, "Color"))
                material->nLfType = 1;
            else if (!_stricmp(text, "Alpha"))
                material->nLfType = 2;
            else if (!_stricmp(text, "AlphaColor") || !_stricmp(text, "ColorAlpha"))
                material->nLfType = 3;
            else
                PrintCompilerWarning("Unknown LFType '%s' in Effector '%s'\n", text, material->aName);
            break;
        case 29:
            if (!_stricmp(text, "Modulate"))
                material->nLfFunc = 0;
            else
                PrintCompilerWarning("Unknown LFFunc '%s' in Effector '%s'\n", text, material->aName);
            break;
        case 13:
            material->nNoSkyLight = 1;
            break;
        case 1:
            material->dwSurfaceFlags |= 0x80;
            break;
        case 3:
            material->dwSurfaceFlags |= 4;
            break;
        case 4:
            material->dwSurfaceFlags |= 0x200;
            break;
        case 5:
            material->dwContentFlags |= 0x800;
            break;
        case 6:
            material->dwContentFlags |= 0x80000080;
            break;
        case 7:
            material->dwContentFlags |= 0x80008000;
            break;
        case 8:
            material->dwContentFlags |= 0x10000000;
            break;
        case 9:
            material->dwContentFlags |= 0x81000000;
            break;
        case 10:
            material->dwContentFlags |= 0x80000020;
            break;
        case 11:
            material->dwContentFlags |= 0x80000010;
            break;
        case 12:
            material->dwContentFlags |= 0x80000008;
            break;
        case 14:
            material->dwContentFlags |= 0x80000000;
            break;
        case 15:
            material->dwContentFlags |= 0x80010000;
            material->dwSurfaceFlags |= 0x10000;
            break;
        case 16:
            material->dwContentFlags |= 0x80020000;
            break;
        case 17:
            material->dwSurfaceFlags |= 0x800000;
            break;
        case 18:
            material->dwSurfaceFlags |= 0x1000000;
            break;
        case 19:
            material->dwSurfaceFlags |= 0x100;
            break;
        case 20:
            material->dwSurfaceFlags |= 0x200000;
            break;
        case 30:
            material->pMapTexture = LoadBakeTexture(text);
            break;
        case 27:
            material->nLfNormalizedColor = 1;
            break;
        case 28:
            material->nLfPerPixel = 1;
            break;
        case 26:
            material->flLfScale = ParseEffectorFloat(text);
            break;
        case 2:
            material->nLmRes = ParseEffectorInteger(text);
            break;
        case 21:
            material->flSurfLight = ParseEffectorFloat(text);
            break;
        case 22:
            ParseEffectorColorOrRgba(text, material->aSurfColor);
            break;
        case 23:
            material->nSurfLStyle = ParseEffectorInteger(text);
            if (material->nSurfLStyle >= 128 || material->nSurfLStyle < 0)
                material->nSurfLStyle = 0;
            break;
        case 24: {
            float r = 0.0f, g = 0.0f, b = 0.0f, intensity = 0.0f, yaw = 0.0f, pitch = 0.0f;
            sscanf(text, "%f %f %f %f %f %f", &r, &g, &b, &intensity, &yaw, &pitch);
            float maxC = r;
            if (g > maxC) maxC = g;
            if (b > maxC) maxC = b;
            if (maxC != 0.0f) {
                float inv = 1.0f / maxC;
                r *= inv;
                g *= inv;
                b *= inv;
            }
            material->aSunColor[0] = r * intensity;
            material->aSunColor[1] = g * intensity;
            material->aSunColor[2] = b * intensity;
            double yawRad = yaw * (1.0f / 180.0f) * 3.141592653589793;
            double pitchRad = pitch * (1.0f / 180.0f) * 3.141592653589793;
            float pitchF = (float)pitchRad;
            double cp = cos(pitchRad);
            material->aSunDirection[0] = (float)(cos(yawRad) * cp);
            material->aSunDirection[1] = (float)(sin(yawRad) * cp);
            material->aSunDirection[2] = (float)sin((double)pitchF);
            break;
        }
        case 31:
            ParseEffectorVec3(text, material->aMins);
            break;
        case 32:
            ParseEffectorVec3(text, material->aMaxs);
            break;
#else
        case 9:
            if (!_stricmp(text, "Color"))
                material->nLfType = 1;
            else if (!_stricmp(text, "Alpha"))
                material->nLfType = 2;
            else if (!_stricmp(text, "AlphaColor") || !_stricmp(text, "ColorAlpha"))
                material->nLfType = 3;
            else
                PrintCompilerWarning("Unknown LFType '%s' in Effector '%s'\n", text, material->aName);
            break;
        case 13:
            if (!_stricmp(text, "Modulate"))
                material->nLfFunc = 0;
            else
                PrintCompilerWarning("Unknown LFFunc '%s' in Effector '%s'\n", text, material->aName);
            break;
        case 3:
            material->nNoSkyLight = 1;
            break;
        case 12:
            material->nLfPerPixel = 1;
            break;
        case 11:
            material->nLfNormalizedColor = 1;
            break;
        case 10:
            material->flLfScale = ParseEffectorFloat(text);
            break;
        case 1:
            material->dwSurfaceFlags |= 0x80;
            break;
        case 4:
            material->dwSurfaceFlags |= 0x800000;
            break;
        case 2:
            material->nLmRes = ParseEffectorInteger(text);
            break;
        case 5:
            material->flSurfLight = ParseEffectorFloat(text);
            break;
        case 6:
            ParseEffectorColorOrRgba(text, material->aSurfColor);
            break;
        case 7:
            material->nSurfLStyle = ParseEffectorInteger(text);
            break;
        case 8: {
            float r = 0.0f, g = 0.0f, b = 0.0f, intensity = 0.0f, yaw = 0.0f, pitch = 0.0f;
            sscanf(text, "%f %f %f %f %f %f", &r, &g, &b, &intensity, &yaw, &pitch);
            float maxC = r;
            if (g > maxC) maxC = g;
            if (b > maxC) maxC = b;
            if (maxC != 0.0f) {
                float inv = 1.0f / maxC;
                r *= inv;
                g *= inv;
                b *= inv;
            }
            material->aSunColor[0] = r * intensity;
            material->aSunColor[1] = g * intensity;
            material->aSunColor[2] = b * intensity;
            double yawRad = yaw * (1.0f / 180.0f) * 3.141592653589793;
            double pitchRad = pitch * (1.0f / 180.0f) * 3.141592653589793;
            float pitchF = (float)pitchRad;
            double cp = cos(pitchRad);
            material->aSunDirection[0] = (float)(cos(yawRad) * cp);
            material->aSunDirection[1] = (float)(sin(yawRad) * cp);
            material->aSunDirection[2] = (float)sin((double)pitchF);
            break;
        }
        case 14:
            material->pMapTexture = LoadBakeTexture(text);
            break;
#endif
        }
    }
}
