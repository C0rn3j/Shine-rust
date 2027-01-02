#include "../ShineMap/lightmap.h"

extern "C" {

extern double __cdecl fabs(double);
extern double __cdecl sqrt(double);
extern double __cdecl atan2(double, double);
extern double __cdecl sin(double);
extern double __cdecl cos(double);
extern char* __cdecl strcpy(char*, const char*);
extern void* __cdecl memset(void*, int, unsigned int);
#pragma intrinsic(fabs, sqrt, atan2, sin, cos, strcpy, memset)

extern int g_nMapObjects;
extern MapObject g_aMapObjects[];
extern int g_nMapModels;
extern int g_nMapEffects;
extern int g_nTriangleSurfaces;
extern int g_nTriangleVertexes;
extern int g_nTriangleIndexes;
extern float g_vecOrigin[3];

extern void PrintVerboseMessage(const char*, ...);
extern void PrintCompilerWarning(const char*, ...);
extern int CompareStringsIgnoreCase(const char*, const char*);
extern char* GetObjectString(MapObject*, const char*);
extern float GetObjectNumber(MapObject*, const char*);
extern void GetObjectVector(MapObject*, const char*, float*);
extern MapDrawSurface* AllocateMapDrawSurface();
extern float NormalizeRgbByPeak(float*, float*);

#ifdef SHINEMAP_V51
extern int RegisterDefaultSlvTextureInfo(const char*);
#else
struct TexDef50 {
    float shift[2];
    float rotate;
    float scale[2];
    char name[32];
    int flags;
    int value;
};
struct TexCacheEntry50 {
    unsigned char pad[0x88];
    int flags;
    int value;
    int contents;
};
extern TexCacheEntry50 g_aTexCache[];
extern int CacheStxTextureMetadata(char*);
extern int FindOrCreateSlvTextureInfo(float*, TexDef50*, float*);
#endif

struct MapEffectorTexture {
    unsigned char pad[0x94];
    float aHeaderRgb[3];
};

struct MapEffectorData {
    unsigned char pad00[0x2050];
#ifdef SHINEMAP_V51
    unsigned char pad2050[4];
#endif
    void* pFlare;
    int nRgbStyle;
    float flFlareScale;
    float aFixedRgb[3];
#ifdef SHINEMAP_V51
    unsigned char pad206c[0x211c - 0x206c];
    int bHasClientEffect;
    unsigned char pad2120[0x2158 - 0x2120];
#else
    unsigned char pad2068[0x20f8 - 0x2068];
    int bHasClientEffect;
    unsigned char pad20fc[0x2118 - 0x20fc];
#endif
    float aSurfColor[3];
#ifdef SHINEMAP_V51
    unsigned char pad2164[0x21a4 - 0x2164];
#else
    unsigned char pad2124[0x2164 - 0x2124];
#endif
    MapEffectorTexture* pMapTexture;
};

struct MapEffectorMgr {
    MapEffectorData* ResolveBakeEffector(char* name, int lightmapIndex, int kind, unsigned int options);
};

extern MapEffectorMgr g_EffectorManager;

struct MapSmdModel {
    virtual ~MapSmdModel() {}
    virtual void Slot1() = 0;
#ifdef SHINEMAP_V51
    virtual void Emit(float* origin, float* angles, char* action, int frame) = 0;
#else
    virtual void Emit(float* origin, float* angles) = 0;
#endif
    unsigned char pad04[0x108 - 4];
    int nLoaded;
};

#ifdef SHINEMAP_V51
extern MapSmdModel* LoadSmdModelForMap(const char* name, float scale);
#else
extern MapSmdModel* LoadSmdModelForMap(const char* name);
#endif

// @va v50=0x0042c5c0 v51=0x0042dc10
void ComputePlaneBasisVectors(float* normal, float* outRight, float* outUp) {
    if (fabs(normal[0]) < 1e-6) normal[0] = 0.0f;
    if (fabs(normal[1]) < 1e-6) normal[1] = 0.0f;
    if (fabs(normal[2]) < 1e-6) normal[2] = 0.0f;

    float len = (float)sqrt(normal[0] * normal[0] + normal[1] * normal[1]);
    double pitch = -atan2(normal[2], len);
    double yaw = atan2(normal[1], normal[0]);

    float sy = (float)sin(yaw);
    float cy = (float)cos(yaw);
    outRight[0] = -sy;
    outRight[1] = cy;
    outRight[2] = 0.0f;

    float sp = (float)sin(pitch);
    float cp = (float)cos(pitch);
    outUp[0] = -(sp * cy);
    outUp[1] = -(sp * sy);
    outUp[2] = -cp;
}

// @va v50=0x0042c7e0 v51=0x00450ec0
void AddWorldModels() {
    float origin[3];
    float angles[3];
#ifdef SHINEMAP_V51
    char actionBuf[256];
    PrintVerboseMessage("----- Add Map models -----\n");
#else
    PrintVerboseMessage("----- AddWorldModels -----\n");
#endif
    for (int i = 1; i < g_nMapObjects; i++) {
        MapObject* e = &g_aMapObjects[i];
        char* classname = GetObjectString(e, "classname");
        if (CompareStringsIgnoreCase(classname, "map_model") != 0)
            continue;

        char* actPtr = 0;
        angles[1] = GetObjectNumber(e, "angle");
        angles[2] = 0.0f;
        angles[0] = 0.0f;
        if (angles[1] == 0.0f) {
            GetObjectVector(e, "angles", angles);
        }
        GetObjectVector(e, "origin", origin);

        char* model = GetObjectString(e, "model");
        if (!model || !model[0]) {
            PrintCompilerWarning("WARNING: map_model at (%i %i %i) without a model key\n",
                                 (int)origin[0], (int)origin[1], (int)origin[2]);
            continue;
        }

#ifdef SHINEMAP_V51
        float scale = GetObjectNumber(e, "scale");
        if (scale <= 0.0f)
            scale = 1.0f;
        MapSmdModel* smd = LoadSmdModelForMap(model, scale);
#else
        MapSmdModel* smd = LoadSmdModelForMap(model);
#endif
        if (!smd || !smd->nLoaded) {
            PrintCompilerWarning("WARNING: Can't load map_model at (%i %i %i)\n",
                                 (int)origin[0], (int)origin[1], (int)origin[2]);
            continue;
        }

#ifdef SHINEMAP_V51
        char* action = GetObjectString(e, "action");
        if (action && action[0]) {
            strcpy(actionBuf, action);
            actPtr = actionBuf;
        }
        int frame = (int)GetObjectNumber(e, "frame");
        g_nMapModels++;
        smd->Emit(origin, angles, actPtr, frame);
#else
        g_nMapModels++;
        smd->Emit(origin, angles);
#endif
        delete smd;
    }

#ifdef SHINEMAP_V51
    PrintVerboseMessage("%5i map models\n", g_nMapModels);
#else
    PrintVerboseMessage("%5i triangle models\n", g_nMapModels);
#endif
    PrintVerboseMessage("%5i triangle surfaces\n", g_nTriangleSurfaces);
    PrintVerboseMessage("%5i triangle vertexes\n", g_nTriangleVertexes);
    PrintVerboseMessage("%5i triangle indexes\n", g_nTriangleIndexes);
}

// @va v50=0x0042c990 v51=0x0042ddf0
void AddWorldEffects() {
    float origin[3];
    float angles[3];
#ifndef SHINEMAP_V51
    float basis[2][3];
    TexDef50 td;
    PrintVerboseMessage("----- AddWorldEffects -----\n");
#else
    PrintVerboseMessage("----- Add Map effects -----\n");
#endif
    for (int i = 1; i < g_nMapObjects; i++) {
        MapObject* e = &g_aMapObjects[i];
        char* classname = GetObjectString(e, "classname");
        if (CompareStringsIgnoreCase(classname, "map_effect") != 0)
            continue;

        angles[1] = GetObjectNumber(e, "angle");
        angles[2] = 0.0f;
        angles[0] = 0.0f;
        if (angles[1] == 0.0f) {
            GetObjectVector(e, "angles", angles);
        }
        GetObjectVector(e, "origin", origin);

        char* clefname = GetObjectString(e, "clefname");
        if (!clefname || !clefname[0]) {
            PrintCompilerWarning("WARNING: map_effect at (%i %i %i) without a 'clefname' key\n",
                                 (int)origin[0], (int)origin[1], (int)origin[2]);
            continue;
        }

        MapEffectorData* eff = g_EffectorManager.ResolveBakeEffector(clefname, -1, 1, 0);
        if (!eff->bHasClientEffect) {
            PrintCompilerWarning("WARNING: Effector '%s' for map_effect at (%i %i %i) hasn't ClientEffect stage\n",
                                 clefname, (int)origin[0], (int)origin[1], (int)origin[2]);
            continue;
        }

        MapDrawSurface* ds = AllocateMapDrawSurface();
        ds->isEffect = 1;
        ds->vectors[0][0] = origin[0];
        ds->vectors[0][1] = origin[1];
        ds->vectors[0][2] = origin[2];
        ds->normal[0] = angles[0];
        ds->normal[1] = angles[1];
        ds->normal[2] = angles[2];
        ds->fogIndex = -1;
        ds->page = -1;
#ifdef SHINEMAP_V51
        ds->effector = RegisterDefaultSlvTextureInfo(clefname);
#else
        memset(&td, 0, sizeof(td));
        strcpy(td.name, clefname);
        td.scale[0] = 1.0f;
        td.scale[1] = 1.0f;
        int tex = CacheStxTextureMetadata(td.name);
        memset(basis, 0, sizeof(basis));
        basis[0][0] = 1.0f;
        if (tex >= 0) {
            td.flags = g_aTexCache[tex].flags;
            td.value = g_aTexCache[tex].value;
        }
        ds->effector = FindOrCreateSlvTextureInfo(basis[0], &td, g_vecOrigin);
#endif
        ds->settings = (MapSurfaceSettings*)eff;

        float* rgb = ds->vectors[1];
        if (eff->aSurfColor[0] == 0.0f && eff->aSurfColor[1] == 0.0f && eff->aSurfColor[2] == 0.0f) {
            MapEffectorTexture* tex = eff->pMapTexture;
            if (!tex) {
                rgb[0] = rgb[1] = rgb[2] = 1.0f;
            } else {
                rgb[0] = tex->aHeaderRgb[0];
                rgb[1] = tex->aHeaderRgb[1];
                rgb[2] = tex->aHeaderRgb[2];
            }
            if (eff->pFlare) {
                switch (eff->nRgbStyle) {
                case 1:
                    rgb[0] = eff->aFixedRgb[0];
                    rgb[1] = eff->aFixedRgb[1];
                    rgb[2] = eff->aFixedRgb[2];
                    break;
                case 2:
                    break;
                default:
                    rgb[0] = rgb[1] = rgb[2] = 1.0f;
                    break;
                }
            }
            NormalizeRgbByPeak(rgb, rgb);
        } else {
            rgb[0] = eff->aSurfColor[0];
            rgb[1] = eff->aSurfColor[1];
            rgb[2] = eff->aSurfColor[2];
        }
        g_nMapEffects++;
    }
    PrintVerboseMessage("%5i map effects\n", g_nMapEffects);
}

}
