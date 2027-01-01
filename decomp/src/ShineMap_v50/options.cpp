class CIniFile {
public:
    const char* LookupIniString(const char* section, const char* key, const char* fallback);
};

extern "C" {
extern int CompareStringsIgnoreCase(const char*, const char*);
extern int strcmp(const char*, const char*);
extern char* strcpy(char*, const char*);
extern int ConvertStringToInteger(const char*);
extern double ConvertStringToDouble(const char*);
extern int g_nBspThreads, g_bGlView, g_bBspVerbose, g_bNoWeld, g_bSkipTJunctions;
extern int g_bNoWater, g_bNoFill, g_bNoMerge, g_bNoSubdiv, g_bNoDetail, g_bFullDetail;
extern int g_bOnlyObjects, g_bLeakTest, g_bSkipFog, g_bIgnoreLeak, g_bVerboseObjects;
extern float g_flMicroVolume;
extern char g_szTempOutputDir[];
#ifdef SHINEMAP_V51
extern int g_bTestExpand, g_bFakeMap, g_bShowTerrainSeams;
#else
extern int g_bDraw;
#endif

// Each stage returns the last argument it consumed, including option values.
int ParseBspOptions(int start, int argc, char** argv) {
    for (int i = start; i < argc; i++) {
        if (!strcmp(argv[i], "-threads")) {
            g_nBspThreads = ConvertStringToInteger(argv[i+1]);
            i++;
        } else if (!strcmp(argv[i], "-glview")) g_bGlView = 1;
        else if (!strcmp(argv[i], "-v")) g_bBspVerbose = 1;
#ifdef SHINEMAP_V51
        else if (!strcmp(argv[i], "-testexpand")) g_bTestExpand = 1;
#else
        else if (!strcmp(argv[i], "-draw")) g_bDraw = 1;
#endif
        else if (!strcmp(argv[i], "-noweld")) g_bNoWeld = 1;
        else if (!strcmp(argv[i], "-notjunc")) g_bSkipTJunctions = 1;
        else if (!strcmp(argv[i], "-nowater")) g_bNoWater = 1;
        else if (!strcmp(argv[i], "-nofill")) g_bNoFill = 1;
        else if (!strcmp(argv[i], "-nomerge")) g_bNoMerge = 1;
        else if (!strcmp(argv[i], "-nosubdiv")) g_bNoSubdiv = 1;
        else if (!strcmp(argv[i], "-nodetail")) g_bNoDetail = 1;
        else if (!strcmp(argv[i], "-fulldetail")) g_bFullDetail = 1;
        else if (!strcmp(argv[i], "-onlyobjs")) g_bOnlyObjects = 1;
        else if (!strcmp(argv[i], "-micro")) {
            g_flMicroVolume = (float)ConvertStringToDouble(argv[i+1]);
            i++;
        } else if (!strcmp(argv[i], "-leaktest")) g_bLeakTest = 1;
#ifdef SHINEMAP_V51
        else if (!strcmp(argv[i], "-fakemap")) g_bFakeMap = 1;
#endif
        else if (!strcmp(argv[i], "-nofog")) g_bSkipFog = 1;
#ifdef SHINEMAP_V51
        else if (!strcmp(argv[i], "-showseams")) g_bShowTerrainSeams = 1;
#endif
        else if (!strcmp(argv[i], "-ignoreleak")) g_bIgnoreLeak = 1;
        else if (!strcmp(argv[i], "-verboseobjects")) g_bVerboseObjects = 1;
        else if (!strcmp(argv[i], "-tmpout")) strcpy(g_szTempOutputDir, "/tmp");
        else break;
    }
    return i - 1;
}

extern int g_nLightThreads, g_bLightVerbose, g_bNoTrace, g_bExtraSamples, g_bExtraWide;
extern int g_bLightmapBorder, g_bNoSurfaceTrace, g_bDumpLighting;
extern float g_flAreaLightScale, g_flPointLightScale;
#ifdef SHINEMAP_V51
extern int CompareStringPrefixIgnoreCase(const char*, const char*, int);
extern int g_nStylesMin, g_bPatchShadows, g_bNoTraceTrees, g_bNoVertexLighting;
extern int g_bNoGridLighting, g_bNoFlareLights, g_bUseVolumeLighting, g_nSampleSize;
extern int g_bNoStitching, g_bNoFilter, g_bAccurateFilter, g_bNoBackfaceCulling;
extern int g_bTraceLight, g_nRadiosityBounces;
#define CompareLightOption CompareStringsIgnoreCase
#else
#define CompareLightOption strcmp
#endif

int ParseLightingOptions(int start, int argc, char** argv) {
    for (int i = start; i < argc; i++) {
        if (!CompareLightOption(argv[i], "-threads")) {
            g_nLightThreads = ConvertStringToInteger(argv[i+1]);
            i++;
        } else if (!CompareLightOption(argv[i], "-v")) g_bLightVerbose = 1;
        else if (!CompareLightOption(argv[i], "-area")) {
            g_flAreaLightScale *= (float)ConvertStringToDouble(argv[i+1]);
            i++;
        } else if (!CompareLightOption(argv[i], "-point")) {
            g_flPointLightScale *= (float)ConvertStringToDouble(argv[i+1]);
            i++;
#ifdef SHINEMAP_V51
        } else if (!CompareLightOption(argv[i], "-stylesmin")) {
            g_nStylesMin = ConvertStringToInteger(argv[i+1]);
            i++;
#endif
        } else if (!CompareLightOption(argv[i], "-notrace")) g_bNoTrace = 1;
        else if (!CompareLightOption(argv[i], "-extra")) g_bExtraSamples = 1;
        else if (!CompareLightOption(argv[i], "-extrawide")) {
            g_bExtraSamples = 1;
            g_bExtraWide = 1;
        }
#ifdef SHINEMAP_V51
        else if (!CompareLightOption(argv[i], "-patchshadows")) g_bPatchShadows = 1;
        else if (!CompareLightOption(argv[i], "-notracetrees")) g_bNoTraceTrees = 1;
        else if (!CompareLightOption(argv[i], "-novertexlighting")) g_bNoVertexLighting = 1;
        else if (!CompareLightOption(argv[i], "-nogridlighting")) g_bNoGridLighting = 1;
#endif
        else if (!CompareLightOption(argv[i], "-border")) g_bLightmapBorder = 1;
        else if (!CompareLightOption(argv[i], "-nosurf")) g_bNoSurfaceTrace = 1;
#ifdef SHINEMAP_V51
        else if (!CompareLightOption(argv[i], "-noflarelights")) g_bNoFlareLights = 1;
#endif
        else if (!CompareLightOption(argv[i], "-dump")) g_bDumpLighting = 1;
#ifdef SHINEMAP_V51
        else if (!CompareStringPrefixIgnoreCase(argv[i], "-vol", 4) ||
                 !CompareLightOption(argv[i], "-new")) g_bUseVolumeLighting = 1;
        else if (!CompareLightOption(argv[i], "-samplesize")) {
            g_nSampleSize = ConvertStringToInteger(argv[i+1]);
            if (g_nSampleSize < 1) g_nSampleSize = 1;
            i++;
        } else if (!CompareLightOption(argv[i], "-novertex")) g_bNoVertexLighting = 1;
        else if (!CompareLightOption(argv[i], "-nogrid")) g_bNoGridLighting = 1;
        else if (!CompareLightOption(argv[i], "-nostitching")) g_bNoStitching = 1;
        else if (!CompareLightOption(argv[i], "-nofilter")) g_bNoFilter = 1;
        else if (!CompareLightOption(argv[i], "-accuratefilter")) g_bAccurateFilter = 1;
        else if (!CompareLightOption(argv[i], "-nobackfaceculling")) g_bNoBackfaceCulling = 1;
        else if (!CompareLightOption(argv[i], "-tracelight")) g_bTraceLight = 1;
        else if (!CompareLightOption(argv[i], "-radiosity")) {
            g_nRadiosityBounces = ConvertStringToInteger(argv[i+1]);
            i++;
        }
#endif
        else break;
    }
    return i - 1;
}
#undef CompareLightOption

#ifdef SHINEMAP_V51
extern CIniFile* g_pCompilerIni;
#else
extern CIniFile g_compilerIni;
#define g_pCompilerIni (&g_compilerIni)
#endif

void ReadIniFloatSetting(const char* section, const char* key, float* value) {
    const char* text = g_pCompilerIni->LookupIniString(section, key, 0);
    if (text) *value = (float)ConvertStringToDouble(text);
    else *value = 0;
}

#ifdef SHINEMAP_V51
void LookupIniInteger(const char* section, const char* key, int* value) {
    const char* text = g_pCompilerIni->LookupIniString(section, key, 0);
    if (text) *value = ConvertStringToInteger(text);
    else *value = 0;
}
#endif

void ReadIniBoolSetting(const char* section, const char* key, int* value) {
    const char* text = g_pCompilerIni->LookupIniString(section, key, 0);
    if (text) {
        if (!CompareStringsIgnoreCase(text, "yes") || !CompareStringsIgnoreCase(text, "true") ||
            !CompareStringsIgnoreCase(text, "on")) text = "1";
        else if (!CompareStringsIgnoreCase(text, "no") || !CompareStringsIgnoreCase(text, "false") ||
                 !CompareStringsIgnoreCase(text, "off")) text = "0";
        *value = ConvertStringToInteger(text);
    } else *value = 0;
}
}
