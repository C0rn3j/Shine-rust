#include "../ShineMap/bsp.h"

extern "C" {

extern double __cdecl fabs(double);
extern double __cdecl floor(double);
extern int __cdecl sprintf(char*, const char*, ...);
extern char* __cdecl strcpy(char*, const char*);
extern char* __cdecl strncpy(char*, const char*, unsigned int);
extern int __cdecl strcmp(const char*, const char*);
extern unsigned int __cdecl strlen(const char*);
extern void* __cdecl memset(void*, int, unsigned int);
extern char* __cdecl _strlwr(char*);
#pragma intrinsic(fabs, strcpy, strcmp, strlen, memset)

struct BrushTexDef {
    float shift[2];
    float rotate;
    float scale[2];
#ifdef SHINEMAP_V51
    char name[64];
#else
    char name[32];
#endif
    int flags;
    int value;
};

struct SlvTexInfo {
    float vecs[2][4];
    unsigned int flags;
    int value;
#ifdef SHINEMAP_V51
    char texture[64];
#else
    char texture[36];
#endif
};

struct MapSide {
    int nPlaneIndex;
    int nTextureInfo;
    MapWinding* pWinding;
    MapWinding* pVisibleWinding;
    int nField10;
    unsigned int dwContents;
    unsigned int dwSurfaceFlags;
    int nField1c;
    int nVisible;
    int nField24;
    int nSkipEmission;
#ifndef SHINEMAP_V51
    int nField2c;
#endif
    BrushTexDef td;
};

struct MapBrushLocal {
    MapBrushLocal* pNext;
    int nObjectIndex;
    int nBrushIndex;
    unsigned int dwContents;
    int nSolid;
    int nDetail;
    int nOutputIndex;
    int aPortalAreas[2];
    MapBrushLocal* pOriginalBrush;
    float aMins[3];
    float aMaxs[3];
    short nSideCount;
    short nField42;
    MapSide* pSides;
};

struct PatchVertex {
    float xyz[3];
    float st[2];
    float pad[6];
};
typedef char _check_PatchVertex[sizeof(PatchVertex) == 0x2c ? 1 : -1];

struct MapPatchLocal {
    MapPatchLocal* next;
    int texinfo;
    int width;
    int height;
    PatchVertex* vertices; // stride 0x2c
    int field14;
    int uvNormalized;
};

struct TexCacheEntry {
#ifdef SHINEMAP_V51
    unsigned char pad00[0x40];
    int flags;
    int value;
    int contents;
    unsigned char pad4c[0x9c - 0x4c];
#else
    unsigned char pad00[0x88];
    int flags;
    int value;
    int contents;
    unsigned char pad94[0x9c - 0x94];
#endif
};

#ifdef SHINEMAP_V51
typedef char _check_BrushTexDef[sizeof(BrushTexDef) == 92 ? 1 : -1];
typedef char _check_SlvTexInfo[sizeof(SlvTexInfo) == 104 ? 1 : -1];
typedef char _check_MapSide[sizeof(MapSide) == 136 ? 1 : -1];
#else
typedef char _check_BrushTexDef[sizeof(BrushTexDef) == 60 ? 1 : -1];
typedef char _check_SlvTexInfo[sizeof(SlvTexInfo) == 76 ? 1 : -1];
typedef char _check_MapSide[sizeof(MapSide) == 108 ? 1 : -1];
#endif
typedef char _check_TexCacheEntry[sizeof(TexCacheEntry) == 0x9c ? 1 : -1];

extern SlvTexInfo g_aTexInfo[];
extern TexCacheEntry g_aTexCache[];
extern MapBrushLocal* g_pScratchBrush;
extern MapObject g_aMapObjects[];
extern int g_nMapObjects;
extern int g_nTotalSides;
extern int g_nTotalBrushes;
extern int g_nMapPatches;
extern int g_nAreaportals;
extern int g_bNoDetail;
extern char g_szToken[];
extern MapPlane* g_apPlaneHash[1024];

extern void PrintCompilerWarning(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern int CompareStringsIgnoreCase(const char*, const char*);
extern int ReadScriptToken(int);
extern void UnreadScriptToken();
extern int HasTokenOnLine();
extern void ParseFloatVector(int, float*);
extern double ConvertStringToDouble(const char*);
extern int ConvertStringToInteger(const char*);
extern int CacheStxTextureMetadata(char*);
extern MapPatchLocal* AllocatePatchGrid(int, int);
extern int FindOrCreateSlvTextureInfo(float*, BrushTexDef*, float*);
extern void ApplyEffectorToTextureInfo(int, unsigned int*);
extern int FindPlaneFromPoints(float*, float*, float*);
extern int CreatePlanePair(float*, float);
extern int BuildBrushWindings(MapBrushLocal*);
extern void ParseMapBrush(MapObject*);
extern MapKeyValue* ParseObjectKeyValue();
extern char* GetObjectString(MapObject*, const char*);
extern void GetObjectVector(MapObject*, const char*, float*);
extern void SetObjectKeyValue(MapObject*, const char*, const char*);
#ifdef SHINEMAP_V51
extern MapObject* g_pCurrentObject;
extern void TranslateInlineModelToOrigin(MapObject*);
extern void SetTerrainTextures();
#endif

static inline void SnapAxialNormalInline(float* normal) {
    for (int i = 0; i < 3; i++) {
        if (fabs(normal[i] - 1.0f) < 0.00001) {
            normal[0] = normal[1] = normal[2] = 0.0f;
            normal[i] = 1.0f;
            return;
        }
        if (fabs(normal[i] - -1.0f) < 0.00001) {
            normal[0] = normal[1] = normal[2] = 0.0f;
            normal[i] = -1.0f;
            return;
        }
    }
}

static inline void SnapPlane(float* normal, float* dist) {
    SnapAxialNormalInline(normal);
    if (fabs(*dist - (float)floor(*dist + 0.5)) < 0.01)
        *dist = (float)floor(*dist + 0.5);
}

static inline int PlaneEqual(MapPlane* p, float* normal, float dist) {
    if (fabs(p->aNormal[0] - normal[0]) < 0.00001 &&
        fabs(p->aNormal[1] - normal[1]) < 0.00001 &&
        fabs(p->aNormal[2] - normal[2]) < 0.00001 &&
        fabs(p->flDistance - dist) < 0.01)
        return 1;
    return 0;
}

static inline int FindOrCreatePlaneInline(float* normal, float dist) {
    SnapPlane(normal, &dist);
    int hash = ((int)fabs(dist) / 8) & 1023;
    for (int i = -1; i <= 1; i++) {
        for (MapPlane* p = g_apPlaneHash[(hash + i) & 1023]; p; p = (MapPlane*)p->pHashNext) {
            if (PlaneEqual(p, normal, dist))
                return p - g_aMapPlanes;
        }
    }
    return CreatePlanePair(normal, dist);
}

static inline void MoveBrushesAndPatchesToWorld(MapObject* obj) {
    MapBrushLocal* b;
    MapBrushLocal* next;
    for (b = (MapBrushLocal*)obj->pBrushes; b; b = next) {
        next = b->pNext;
        b->pNext = (MapBrushLocal*)g_aMapObjects[0].pBrushes;
        g_aMapObjects[0].pBrushes = (MapBrush*)b;
    }
    obj->pBrushes = 0;

    MapPatchLocal* p = (MapPatchLocal*)obj->pPatches;
    if (p) {
        while (p->next)
            p = p->next;
        p->next = (MapPatchLocal*)g_aMapObjects[0].pPatches;
        g_aMapObjects[0].pPatches = obj->pPatches;
        obj->pPatches = 0;
    }
}

// @va v50=0x0042f6a0 v51=0x00431130
void ParseMapPatch(MapObject* object) {
    BrushTexDef td;
    float basis[2][3];
    int width, height, flags;
    MapPatchLocal* patch;

    if (g_nMapPatches == 0x400) {
#ifdef SHINEMAP_V51
        AbortCompiler("gNumMapPatches == MAX_MAP_PATCHS");
#else
        AbortCompiler("nummappatchs == MAX_MAP_PATCHS");
#endif
    }
    memset(&td, 0, sizeof(td));

    if (!ReadScriptToken(1)) return;
    if (!ReadScriptToken(1)) return;

#ifdef SHINEMAP_V51
    if (strlen(g_szToken) >= 0x40) {
        PrintCompilerWarning("Too long name for texture '%s' (cutted)\n", g_szToken);
        strncpy(td.name, g_szToken, 0x3f);
    } else {
        strcpy(td.name, g_szToken);
    }
#else
    strcpy(td.name, g_szToken);
#endif
    td.scale[1] = 1.0f;
    td.scale[0] = 1.0f;

    int tex = CacheStxTextureMetadata(td.name);
    memset(basis, 0, sizeof(basis));
    basis[0][0] = 1.0f;
    if (tex >= 0) {
        td.value = g_aTexCache[tex].value;
        td.flags = g_aTexCache[tex].flags;
    }

    if (!ReadScriptToken(1)) return;
    if (strcmp(g_szToken, "(") != 0) return;

    ReadScriptToken(0);
    width = ConvertStringToInteger(g_szToken);
    ReadScriptToken(0);
    height = ConvertStringToInteger(g_szToken);
    ReadScriptToken(0);
    flags = ConvertStringToInteger(g_szToken);
    if (flags)
        td.flags = flags;
    ReadScriptToken(1);
    td.value = (int)ConvertStringToDouble(g_szToken);
    ReadScriptToken(1);
    ReadScriptToken(1);
    ReadScriptToken(1);

    patch = AllocatePatchGrid(width, height);
    int ti = FindOrCreateSlvTextureInfo(basis[0], &td, g_vecOrigin);
    patch->texinfo = ti;
    ApplyEffectorToTextureInfo(ti, 0);
    patch->uvNormalized = 1;

    for (int i = 0; i < patch->width; i++) {
        ReadScriptToken(1);
        for (int j = 0; j < patch->height; j++) {
            ReadScriptToken(1);
            ReadScriptToken(1);
#ifdef SHINEMAP_V51
            patch->vertices[patch->width * j + i].xyz[0] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[patch->width * j + i].xyz[1] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[patch->width * j + i].xyz[2] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[patch->width * j + i].st[0] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[patch->width * j + i].st[1] = (float)ConvertStringToDouble(g_szToken);
#else
            patch->vertices[j * (patch->width + 0) + i].xyz[0] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[j * (patch->width + 0) + i].xyz[1] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[j * (patch->width + 0) + i].xyz[2] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[j * (patch->width + 0) + i].st[0] = (float)ConvertStringToDouble(g_szToken);
            ReadScriptToken(1);
            patch->vertices[j * (patch->width + 0) + i].st[1] = (float)ConvertStringToDouble(g_szToken);
#endif
            ReadScriptToken(1);
        }
        ReadScriptToken(1);
    }

    ReadScriptToken(1);
    ReadScriptToken(1);
    ReadScriptToken(1);

    g_nMapPatches++;
    patch->next = (MapPatchLocal*)object->pPatches;
    object->pPatches = patch;
}

// @va v50=0x0042f9b0 v51=0x00431480
void ParseBrushSides() {
    BrushTexDef td;
    float planepts[3][3];

    g_pScratchBrush->nSideCount = 0;
    g_pScratchBrush->nDetail = 0;

    while (ReadScriptToken(1)) {
        if (strcmp(g_szToken, "}") == 0)
            return;
        UnreadScriptToken();

        if (g_pScratchBrush->nSideCount == 300)
            AbortCompiler("MAX_BUILD_SIDES");

        MapSide* s = &g_pScratchBrush->pSides[g_pScratchBrush->nSideCount];
        memset(s, 0, sizeof(*s));
        g_pScratchBrush->nSideCount++;

        ParseFloatVector(3, planepts[0]);
        ParseFloatVector(3, planepts[1]);
        ParseFloatVector(3, planepts[2]);

        ReadScriptToken(0);
#ifdef SHINEMAP_V51
        if (strlen(g_szToken) >= 0x40) {
            PrintCompilerWarning("Too long name for texture '%s' (cutted)\n", g_szToken);
            strncpy(td.name, g_szToken, 0x3f);
        } else {
            strcpy(td.name, g_szToken);
        }
        _strlwr(td.name);
#else
        strcpy(td.name, g_szToken);
#endif

        if (g_nTotalSides == 0x10000)
            AbortCompiler("MAX_MAP_BRUSHSIDES");

        ReadScriptToken(0);
        td.shift[0] = (float)ConvertStringToDouble(g_szToken);
        ReadScriptToken(0);
        td.shift[1] = (float)ConvertStringToDouble(g_szToken);
        ReadScriptToken(0);
        td.rotate = (float)ConvertStringToDouble(g_szToken);
        ReadScriptToken(0);
        td.scale[0] = (float)ConvertStringToDouble(g_szToken);
        ReadScriptToken(0);
        td.scale[1] = (float)ConvertStringToDouble(g_szToken);

        int tex = CacheStxTextureMetadata(td.name);
        if (tex >= 0) {
            td.value = g_aTexCache[tex].value;
            s->dwContents = g_aTexCache[tex].contents;
            td.flags = g_aTexCache[tex].flags;
            s->dwSurfaceFlags = td.flags;
        } else {
            td.flags = 0;
            td.value = 0;
            s->dwSurfaceFlags = 0;
            s->dwContents = 0;
        }

        if (HasTokenOnLine()) {
            ReadScriptToken(0);
            s->dwContents = ConvertStringToInteger(g_szToken);
            ReadScriptToken(0);
            td.flags = ConvertStringToInteger(g_szToken);
            s->dwSurfaceFlags = td.flags;
            ReadScriptToken(0);
            td.value = ConvertStringToInteger(g_szToken);
        }

#ifndef SHINEMAP_V51
        if (s->dwSurfaceFlags & 0x10)
            s->dwContents |= 0x8000000;
        if (s->dwContents & 0x30000)
            s->dwContents |= 0x8000000;
#endif
        if (g_bNoDetail)
            s->dwContents &= ~0x8000000;
        if (!(s->dwContents & 0x303ff))
            s->dwContents |= 1;

        int plane = FindPlaneFromPoints(planepts[0], planepts[1], planepts[2]);
        if (plane == -1) {
            PrintCompilerWarning("Object %i, Brush %i: plane with no normal\n",
                                 g_nMapObjects - 1, g_nTotalBrushes);
            continue;
        }

#ifndef SHINEMAP_V51
        CompareStringsIgnoreCase(td.name, "PC");
#endif
        s->nPlaneIndex = plane;
        s->nTextureInfo = FindOrCreateSlvTextureInfo(g_aMapPlanes[plane].aNormal, &td, g_vecOrigin);
        if (s->dwContents & 0x80) {
            s->dwContents |= 0x18000000;
            g_aTexInfo[s->nTextureInfo].flags |= 0x200000;
        }
        ApplyEffectorToTextureInfo(s->nTextureInfo, &s->dwContents);
#ifdef SHINEMAP_V51
        s->dwSurfaceFlags |= g_aTexInfo[s->nTextureInfo].flags;
#endif
        s->td = td;
        g_nTotalSides++;
    }
}

// @va v50=0x00430050 v51=0x00431ea0
int ParseMapObject() {
    char str[128];

    if (!ReadScriptToken(1))
        return 0;
    if (strcmp(g_szToken, "{") != 0)
        AbortCompiler("ParseObject: { not found");

    if (g_nMapObjects == 0x800) {
#ifdef SHINEMAP_V51
        AbortCompiler("gNumObjects == MAX_MAP_OBJECTS");
#else
        AbortCompiler("bsp_num_objects == MAX_MAP_OBJECTS");
#endif
    }

    MapObject* object = &g_aMapObjects[g_nMapObjects++];
#ifdef SHINEMAP_V51
    g_pCurrentObject = object;
#endif
    memset(object, 0, sizeof(*object));

    while (1) {
        if (!ReadScriptToken(1))
            AbortCompiler("ParseObject: EOF without closing brace");
        if (strcmp(g_szToken, "}") == 0)
            break;
        if (strcmp(g_szToken, "{") == 0) {
            ReadScriptToken(1);
            if (CompareStringsIgnoreCase(g_szToken, "patchDef2") == 0) {
                ParseMapPatch(object);
            } else {
                UnreadScriptToken();
                ParseMapBrush(object);
            }
        } else {
            MapKeyValue* kv = ParseObjectKeyValue();
            kv->pNext = object->pProperties;
            object->pProperties = kv;
        }
    }

    GetObjectVector(object, "origin", object->aOrigin);
    if (object->aOrigin[0] != 0.0f || object->aOrigin[1] != 0.0f || object->aOrigin[2] != 0.0f) {
#ifdef SHINEMAP_V51
        TranslateInlineModelToOrigin(object);
#else
        for (MapBrushLocal* b = (MapBrushLocal*)object->pBrushes; b; b = b->pNext) {
            for (int i = 0; i < b->nSideCount; i++) {
                MapSide* s = &b->pSides[i];
                MapPlane* p = &g_aMapPlanes[s->nPlaneIndex];
                float dist = p->flDistance - (p->aNormal[2] * object->aOrigin[2] +
                                              p->aNormal[1] * object->aOrigin[1] +
                                              p->aNormal[0] * object->aOrigin[0]);
                s->nPlaneIndex = FindOrCreatePlaneInline(p->aNormal, dist);
                s->nTextureInfo = FindOrCreateSlvTextureInfo(g_aMapPlanes[s->nPlaneIndex].aNormal,
                                                             &s->td, object->aOrigin);
            }
            BuildBrushWindings(b);
        }
#endif
    }

#ifdef SHINEMAP_V51
    if (strcmp("group_info", GetObjectString(object, "classname")) == 0) {
        g_nMapObjects--;
        return 1;
    }
#endif
    if (CompareStringsIgnoreCase("func_group", GetObjectString(object, "classname")) == 0) {
#ifdef SHINEMAP_V51
        if (strcmp("1", GetObjectString(object, "terrain")) == 0)
            SetTerrainTextures();
#endif
        MoveBrushesAndPatchesToWorld(object);
#ifdef SHINEMAP_V51
        g_nMapObjects--;
#endif
        return 1;
    }
    if (CompareStringsIgnoreCase("func_areaportal", GetObjectString(object, "classname")) == 0) {
        if (!object->pBrushes)
            return 1;
        if (object->pBrushes->pNext) {
            AbortCompiler("Object %i: func_areaportal can only be a single brush", g_nMapObjects - 1);
        }
        object->pBrushes->dwContents = 0x8000;
        g_nAreaportals++;
        sprintf(str, "%i", g_nAreaportals);
        SetObjectKeyValue(object, "style", str);
        MoveBrushesAndPatchesToWorld(object);
        return 1;
    }
    return 1;
}

}
