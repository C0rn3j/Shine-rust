#include "../ShineMap/bsp.h"

extern "C" {

extern double __cdecl fabs(double);
extern double __cdecl floor(double);
extern int __cdecl sprintf(char*, const char*, ...);
extern char* __cdecl strcpy(char*, const char*);
extern char* __cdecl strncpy(char*, const char*, unsigned int);
extern int __cdecl strcmp(const char*, const char*);
extern void* __cdecl memset(void*, int, unsigned int);
extern char* __cdecl _strlwr(char*);
#pragma intrinsic(fabs, strcpy, strcmp, memset)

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

struct MapPatchLocal {
    MapPatchLocal* next;
    int field04;
    int width;
    int height;
    float* vertices; // stride 0x2c
    int texinfo;
    int uvNormalized;
};

struct MapEffectorInfo {
    unsigned char pad00[0x50];
    unsigned int dwSurfaceFlags;
#ifdef SHINEMAP_V51
    unsigned int dwContentFlags;
#endif
    unsigned int dwFlags;
#ifdef SHINEMAP_V51
    unsigned char pad5c[0x2054 - 0x5c];
#else
    unsigned char pad58[0x2050 - 0x58];
#endif
    void* pFlare;
#ifdef SHINEMAP_V51
    unsigned char pad2058[0x2154 - 0x2058];
#else
    unsigned char pad2054[0x2114 - 0x2054];
#endif
    float flSurfLight;
};

struct MapEffectorMgr {
    MapEffectorInfo* ResolveBakeEffector(char* name, int lightmapIndex, int kind, unsigned int options);
};

#ifdef SHINEMAP_V51
typedef char _check_BrushTexDef[sizeof(BrushTexDef) == 92 ? 1 : -1];
typedef char _check_SlvTexInfo[sizeof(SlvTexInfo) == 104 ? 1 : -1];
typedef char _check_MapSide[sizeof(MapSide) == 136 ? 1 : -1];
typedef char _check_MapEffectorInfo[sizeof(MapEffectorInfo) == 0x2158 ? 1 : -1];
#else
typedef char _check_BrushTexDef[sizeof(BrushTexDef) == 60 ? 1 : -1];
typedef char _check_SlvTexInfo[sizeof(SlvTexInfo) == 76 ? 1 : -1];
typedef char _check_MapSide[sizeof(MapSide) == 108 ? 1 : -1];
typedef char _check_MapEffectorInfo[sizeof(MapEffectorInfo) == 0x2118 ? 1 : -1];
#endif
typedef char _check_MapBrushLocal[sizeof(MapBrushLocal) == 72 ? 1 : -1];

extern SlvTexInfo g_aTexInfo[];
extern int g_nTexInfo;
extern MapEffectorMgr g_EffectorManager;
extern MapBrushLocal* g_pScratchBrush;
extern MapObject g_aMapObjects[];
extern int g_nMapObjects;
extern int g_nTotalSides;
extern int g_nBoxBevels;
extern int g_nEdgeBevels;
extern int g_nTotalBrushes;
extern int g_nDetailBrushes;
#ifdef SHINEMAP_V51
extern int g_nStructuralBrushes;
extern int g_nAreaPortals;
extern int g_bFakeMap;
extern int g_bExpandBrushes;
#endif
extern int g_nMapPatches;
extern int g_nCurveBrushes;
extern int g_nClipBrushes;
extern int g_nMapPlanes;
extern int g_nAreaportals;
extern int g_bNoDetail;
extern int g_bNoWater;
extern float g_aMapMins[3];
extern float g_aMapMaxs[3];
extern MapPlane* g_apPlaneHash[1024];

extern void PrintCompilerMessage(const char*, ...);
extern void PrintVerboseMessage(const char*, ...);
extern void PrintCompilerWarning(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern void ParseBrushSides();
extern int BuildBrushWindings(MapBrushLocal*);
extern void SetObjectKeyValue(MapObject*, const char*, const char*);
extern void ConvertCurvedBrushToPatches(MapBrushLocal*, MapObject*);
extern MapBrushLocal* CopyMapBrush(MapBrushLocal*);
extern MapBrushLocal* AllocateMapBrush(int);
extern void FreeMapBrush(MapBrushLocal*);
extern int ParseMapObject();
extern int CreatePlanePair(float*, float);
extern int FindOrCreateSlvTextureInfo(float*, BrushTexDef*, float*);
#ifndef SHINEMAP_V51
extern void SnapAxialNormal(float*);
extern void OpenMapScript(const char*);
#else
extern int OpenMapScript(const char*);
extern void AddBrushBevels(MapBrushLocal*);
extern void WriteDebugMapFile(const char*, MapBrushLocal*);
#endif

#ifdef SHINEMAP_V51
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
#endif

static inline void SnapPlane(float* normal, float* dist) {
#ifdef SHINEMAP_V51
    SnapAxialNormalInline(normal);
#else
    SnapAxialNormal(normal);
#endif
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

// @va v50=0x0042f1c0 v51=0x00430580
unsigned int ResolveBrushContentsFromSides(MapBrushLocal* b) {
#ifdef SHINEMAP_V51
    unsigned int contents;
    unsigned int allFlags;
    MapSide* s = b->pSides;
    contents = s->dwContents;
    allFlags = g_aTexInfo[s->nTextureInfo].flags;
    for (int i = 1; i < b->nSideCount; i++) {
        allFlags |= g_aTexInfo[b->pSides[i].nTextureInfo].flags;
        if (b->pSides[i].dwContents != contents) {
            PrintCompilerWarning("Object %i, Brush %i: different face contents\n",
                                 b->nObjectIndex, b->nBrushIndex);
            break;
        }
    }
    if (allFlags & 0x10)
        contents |= 0x8000000;
    if ((contents & 0x10000000) && !(contents & 0x800))
        contents |= 0x8000000;
    if ((contents & 0x8000000) && (contents & 0x800)) {
        PrintCompilerWarning("Object %i, Brush %i: mixed contents CONTENTS_DETAIL and CONTENTS_STRUCTURAL\n",
                             b->nObjectIndex, b->nBrushIndex);
        contents &= ~0x8000000;
    }
    if (contents & 0x30000)
        contents |= 0x8000000;
    if (contents & 0x8000000) {
        g_nDetailBrushes++;
        b->nDetail = 1;
    } else {
        b->nDetail = 0;
        g_nStructuralBrushes++;
    }
    if (contents & 0x10000000)
        b->nSolid = 0;
    else
        b->nSolid = 1;
    if (contents & 0x80)
        g_nAreaPortals++;
#else
    MapSide* s = b->pSides;
    unsigned int contents = s->dwContents;
    unsigned int allFlags = g_aTexInfo[s->nTextureInfo].flags;
    for (int i = 1; i < b->nSideCount; i++) {
        s = &b->pSides[i];
        allFlags |= g_aTexInfo[s->nTextureInfo].flags;
        if (s->dwContents != contents) {
            PrintCompilerWarning("Object %i, Brush %i: different face contents\n",
                                 b->nObjectIndex, b->nBrushIndex);
            break;
        }
    }
    if (allFlags & 0x10) {
        contents |= 0x18000000;
        if (contents & 1)
            contents = (contents & ~1) | 0x2;
    }
    if (contents & 0x8000000)
        b->nDetail = 1;
    else
        b->nDetail = 0;
    if (contents & 0x10000000)
        b->nSolid = 0;
    else
        b->nSolid = 1;
#endif
    b->dwContents = contents;
    return contents;
}

static inline void AddPointToBounds(float* v, float* mins, float* maxs) {
    for (int i = 0; i < 3; i++) {
        float val = v[i];
        if (val < mins[i]) mins[i] = val;
        if (val > maxs[i]) maxs[i] = val;
    }
}

// @va v50=0x0042f570 v51=0x00430fe0
void ApplyEffectorToTextureInfo(int texinfo, unsigned int* contents) {
    if (texinfo < 0)
        return;
    SlvTexInfo* ti = &g_aTexInfo[texinfo];
    MapEffectorInfo* eff = g_EffectorManager.ResolveBakeEffector(ti->texture, -1, 1, 0);
    if (!eff)
        return;

    ti->flags |= eff->dwSurfaceFlags;
    if (ti->flags & 1) {
        if (!ti->value)
            ti->value = 200;
        ti->flags |= 1;
    } else if (eff->pFlare) {
        if (!ti->value) {
            if (eff->flSurfLight == 0.0f) {
                ti->value = 200;
                ti->flags |= 1;
                goto after_light;
            } else if (eff->flSurfLight == 0.0f) {
                ti->value = 200;
                ti->flags |= 1;
                goto after_light;
            } else {
                ti->value = (int)eff->flSurfLight;
            }
        }
        ti->flags |= 1;
    } else {
        if (eff->flSurfLight == 0.0f) {
            ti->value = 0;
        } else if (eff->flSurfLight == 0.0f) {
            ti->value = 0;
        } else {
            ti->value = (int)eff->flSurfLight;
            ti->flags |= 1;
        }
    }
after_light:
    if (eff->dwFlags & 0x200000)
        ti->flags |= 0x200410;
    if (contents) {
#ifdef SHINEMAP_V51
        unsigned int c = *contents;
        unsigned int ec = eff->dwContentFlags;
        if (((c & 0x800) && (ec & 0x8000000)) || ((ec & 0x800) && (c & 0x8000000)))
            c &= ~0x8000000;
        if (ti->flags & 0x400)
            c |= 0x80;
        c |= ec;
        if (c & 0x80000000)
            c &= ~1;
        *contents = c;
#else
        if (ti->flags & 0x10)
            *contents |= 0x8000000;
        if (ti->flags & 0x400)
            *contents |= 0x8000080;
#endif
    }
}

#ifdef SHINEMAP_V51
// @va v51=0x004317f0
int RemoveDuplicateBrushPlanes(MapBrushLocal* b) {
    int i, j, k;
    MapSide* sides = b->pSides;
    for (i = 1; i < b->nSideCount; i++) {
        int p = sides[i].nPlaneIndex;
        if (p == -1) {
            PrintCompilerWarning("Object %i, Brush %i: degenerate plane\n",
                                 b->nObjectIndex, b->nBrushIndex);
            for (k = i + 1; k < b->nSideCount; k++)
                sides[k - 1] = sides[k];
            b->nSideCount--;
            i--;
            continue;
        }
        for (j = 0; j < i; j++) {
            if (sides[j].nPlaneIndex == p) {
                PrintCompilerWarning("Object %i, Brush %i: duplicate plane\n",
                                     b->nObjectIndex, b->nBrushIndex);
                for (k = i + 1; k < b->nSideCount; k++)
                    sides[k - 1] = sides[k];
                b->nSideCount--;
                i--;
                break;
            }
            if ((sides[j].nPlaneIndex ^ 1) == p) {
                PrintCompilerWarning("Object %i, Brush %i: mirrored plane\n",
                                     b->nObjectIndex, b->nBrushIndex);
                return 0;
            }
        }
    }
    return 1;
}
#else
// @va v50=0x0042fcd0
int ValidateBrushPlanes(MapBrushLocal* b) {
    int i, j;
    for (i = 1; i < b->nSideCount; i++) {
        MapSide* s = b->pSides;
        int p = s[i].nPlaneIndex;
        if (p == -1) {
            PrintCompilerWarning("Object %i, Brush %i: degenerate plane\n",
                                 b->nObjectIndex, b->nBrushIndex);
            for (j = i; j < b->nSideCount; j++) {
                s = &b->pSides[i + 1];
                b->pSides[i] = *s;
            }
            i = j - 1;
            continue;
        }
        for (j = 0; j < i; j++) {
            if (s[j].nPlaneIndex == p) {
                PrintCompilerWarning("Object %i, Brush %i: duplicate plane\n",
                                     b->nObjectIndex, b->nBrushIndex);
                return 0;
            }
            if (s[j].nPlaneIndex == (p ^ 1)) {
                PrintCompilerWarning("Object %i, Brush %i: mirrored plane\n",
                                     b->nObjectIndex, b->nBrushIndex);
                return 0;
            }
        }
    }
    return 1;
}
#endif

#ifndef SHINEMAP_V51
// @va v50=0x0042f290
void AddAxialBrushBevels(MapBrushLocal* b) {
    int axis, dir;
    int i, order;
    MapSide temp;
    float normal[3];
    float dist;
    MapSide* s;

    order = 0;
    for (axis = 0; axis < 3; axis++) {
        for (dir = -1; dir <= 1; dir += 2, order++) {
            for (i = 0, s = b->pSides; i < b->nSideCount; i++, s++) {
                if (g_aMapPlanes[s->nPlaneIndex].aNormal[axis] == dir)
                    break;
            }
            if (i == b->nSideCount) {
                if (g_nTotalSides == 0x10000)
                    AbortCompiler("MAX_MAP_BRUSHSIDES");
                g_nTotalSides++;
                b->nSideCount++;
                memset(s, 0, sizeof(*s));
                normal[0] = normal[1] = normal[2] = 0;
                normal[axis] = (float)dir;
                if (dir == 1)
                    dist = b->aMaxs[axis];
                else
                    dist = -b->aMins[axis];
                s->nPlaneIndex = FindOrCreatePlaneInline(normal, dist);
                s->nTextureInfo = b->pSides[0].nTextureInfo;
                s->dwContents = b->pSides[0].dwContents;
                s->nField24 = 1;
                g_nBoxBevels++;
            }
            if (i != order) {
                MapSide* dst = &b->pSides[order];
                temp = *dst;
                *dst = b->pSides[i];
                b->pSides[i] = temp;
            }
        }
    }
}
#endif

// @va v50=0x0042fda0 v51=0x00431970
void ParseMapBrush(MapObject* object) {
    ParseBrushSides();
    g_pScratchBrush->aPortalAreas[0] = -1;
    g_pScratchBrush->aPortalAreas[1] = -1;
    g_pScratchBrush->nObjectIndex = g_nMapObjects - 1;
    g_pScratchBrush->nBrushIndex = g_nTotalBrushes;

#ifdef SHINEMAP_V51
    if (!RemoveDuplicateBrushPlanes(g_pScratchBrush))
        return;
#else
    if (!ValidateBrushPlanes(g_pScratchBrush))
        return;
#endif

    ResolveBrushContentsFromSides(g_pScratchBrush);

    if (g_bNoDetail && (g_pScratchBrush->dwContents & 0x8000000)) {
        g_pScratchBrush->nSideCount = 0;
        return;
    }
    if (g_bNoWater && (g_pScratchBrush->dwContents & (0x20 | 0x10 | 0x8))) {
        g_pScratchBrush->nSideCount = 0;
        return;
    }

    if (!BuildBrushWindings(g_pScratchBrush))
        return;

    if (g_pScratchBrush->dwContents & 0x30000) {
        g_nClipBrushes++;
        g_pScratchBrush->nDetail = 1;
        for (int i = 0; i < g_pScratchBrush->nSideCount; i++)
            g_pScratchBrush->pSides[i].nTextureInfo = -1;
    }
#ifndef SHINEMAP_V51
    if (g_pScratchBrush->dwContents & 0x8000000) {
        g_nDetailBrushes++;
        g_pScratchBrush->nDetail = 1;
    }
#endif
    if (g_pScratchBrush->dwContents & 1)
        g_pScratchBrush->nSolid = 1;

    if (g_pScratchBrush->dwContents & 0x1000000) {
        if (g_nMapObjects == 1) {
            AbortCompiler("Object %i, Brush %i: origin brushes not allowed in world",
                          g_pScratchBrush->nObjectIndex, g_pScratchBrush->nBrushIndex);
            return;
        }
        float origin[3];
        origin[0] = g_pScratchBrush->aMins[0] + g_pScratchBrush->aMaxs[0];
        origin[1] = g_pScratchBrush->aMins[1] + g_pScratchBrush->aMaxs[1];
        origin[2] = g_pScratchBrush->aMins[2] + g_pScratchBrush->aMaxs[2];
        origin[0] *= 0.5f;
        origin[1] *= 0.5f;
        origin[2] *= 0.5f;
        char str[32];
        sprintf(str, "%i %i %i", (int)origin[0], (int)origin[1], (int)origin[2]);
        SetObjectKeyValue(&g_aMapObjects[g_pScratchBrush->nObjectIndex], "origin", str);
        g_aMapObjects[g_pScratchBrush->nObjectIndex].aOrigin[0] = origin[0];
        g_aMapObjects[g_pScratchBrush->nObjectIndex].aOrigin[1] = origin[1];
        g_aMapObjects[g_pScratchBrush->nObjectIndex].aOrigin[2] = origin[2];
        g_pScratchBrush->nSideCount = 0;
        return;
    }

#ifdef SHINEMAP_V51
    AddBrushBevels(g_pScratchBrush);
#else
    AddAxialBrushBevels(g_pScratchBrush);
#endif

    if (g_pScratchBrush->dwContents & 0x100) {
        ConvertCurvedBrushToPatches(g_pScratchBrush, object);
        g_nCurveBrushes++;
        g_pScratchBrush->nSideCount = 0;
        return;
    }

    MapBrushLocal* b = CopyMapBrush(g_pScratchBrush);
    g_nTotalBrushes++;
    b->pOriginalBrush = b;
    b->pNext = (MapBrushLocal*)object->pBrushes;
    object->pBrushes = (MapBrush*)b;
}

#ifdef SHINEMAP_V51
// @va v51=0x00431c10
void TranslateInlineModelToOrigin(MapObject* e) {
    for (MapBrushLocal* b = (MapBrushLocal*)e->pBrushes; b; b = b->pNext) {
        for (int i = 0; i < b->nSideCount; i++) {
            MapSide* s = &b->pSides[i];
            int plane = s->nPlaneIndex;
            MapPlane* p = &g_aMapPlanes[plane];
            float dist = p->flDistance - (p->aNormal[2] * e->aOrigin[2] +
                                          p->aNormal[1] * e->aOrigin[1] +
                                          p->aNormal[0] * e->aOrigin[0]);
            s->nPlaneIndex = FindOrCreatePlaneInline(p->aNormal, dist);
            s->nTextureInfo = FindOrCreateSlvTextureInfo(g_aMapPlanes[s->nPlaneIndex].aNormal,
                                                         &s->td, e->aOrigin);
        }
        BuildBrushWindings(b);
    }
    for (MapPatchLocal* patch = (MapPatchLocal*)e->pPatches; patch; patch = patch->next) {
        for (int i = 0; i < patch->width * patch->height; i++) {
            float* v = (float*)((unsigned char*)patch->vertices + i * 0x2c);
            v[0] -= e->aOrigin[0];
            v[1] -= e->aOrigin[1];
            v[2] -= e->aOrigin[2];
        }
    }
}

extern void ExpandBrushesForDebug();
#endif

// @va v50=0x00430590 v51=0x00432280
void LoadMapFile(const char* path) {
    PrintVerboseMessage("----- LoadMapFile -----\n");
#ifdef SHINEMAP_V51
    if (!OpenMapScript(path))
        return;
#else
    OpenMapScript(path);
#endif
    g_nTotalSides = 0;
    g_nMapObjects = 0;
    g_pScratchBrush = AllocateMapBrush(300);
    while (ParseMapObject()) {}
    FreeMapBrush(g_pScratchBrush);

    g_aMapMins[0] = g_aMapMins[1] = g_aMapMins[2] = 99999.0f;
    g_aMapMaxs[0] = g_aMapMaxs[1] = g_aMapMaxs[2] = -99999.0f;

    for (MapBrushLocal* b = (MapBrushLocal*)g_aMapObjects[0].pBrushes; b; b = b->pNext) {
        if (b->aMins[0] > 32768.0f)
            continue;
        AddPointToBounds(b->aMins, g_aMapMins, g_aMapMaxs);
        AddPointToBounds(b->aMaxs, g_aMapMins, g_aMapMaxs);
    }

#ifdef SHINEMAP_V51
    PrintCompilerMessage("%5i Total brushes\n", g_nTotalBrushes);
    PrintCompilerMessage("%5i Detail brushes\n", g_nDetailBrushes);
    PrintCompilerMessage("%5i Structural brushes\n", g_nStructuralBrushes);
    PrintCompilerMessage("%5i Patches\n", g_nMapPatches);
    PrintCompilerMessage("%5i Curve brushes\n", g_nCurveBrushes);
    PrintCompilerMessage("%5i Clip brushes\n", g_nClipBrushes);
    PrintCompilerMessage("%5i Total sides\n", g_nTotalSides);
    PrintCompilerMessage("%5i Box bevels\n", g_nBoxBevels);
    PrintCompilerMessage("%5i Edge bevels\n", g_nEdgeBevels);
    PrintCompilerMessage("%5i Objects\n", g_nMapObjects);
    PrintCompilerMessage("%5i Planes\n", g_nMapPlanes);
    PrintCompilerMessage("%5i Area portals\n\n", g_nAreaPortals);
    PrintCompilerMessage("%5i Texinfo\n\n", g_nTexInfo);
    PrintCompilerMessage("Size: (%5.1f, %5.1f, %5.1f)\n",
                         g_aMapMins[0], g_aMapMins[1], g_aMapMins[2]);
    PrintCompilerMessage("      (%5.1f, %5.1f, %5.1f)\n",
                         g_aMapMaxs[0], g_aMapMaxs[1], g_aMapMaxs[2]);
    if (g_bFakeMap)
        WriteDebugMapFile("fakemap.map", (MapBrushLocal*)g_aMapObjects[0].pBrushes);
    if (g_bExpandBrushes)
        ExpandBrushesForDebug();
#else
    PrintCompilerMessage("%5i brushes\n", g_nTotalBrushes);
    PrintCompilerMessage("%5i detail brushes\n", g_nDetailBrushes);
    PrintCompilerMessage("%5i patchs\n", g_nMapPatches);
    PrintCompilerMessage("%5i curve brushes\n", g_nCurveBrushes);
    PrintCompilerMessage("%5i clipbrushes\n", g_nClipBrushes);
    PrintCompilerMessage("%5i total sides\n", g_nTotalSides);
    PrintCompilerMessage("%5i boxbevels\n", g_nBoxBevels);
    PrintCompilerMessage("%5i edgebevels\n", g_nEdgeBevels);
    PrintCompilerMessage("%5i bsp_objects\n", g_nMapObjects);
    PrintCompilerMessage("%5i planes\n", g_nMapPlanes);
    PrintCompilerMessage("%5i areaportals\n\n", g_nAreaportals);
    PrintCompilerMessage("%5i texinfo\n\n", g_nTexInfo);
    PrintCompilerMessage("size: (%5.1f, %5.1f, %5.1f)\n",
                         g_aMapMins[0], g_aMapMins[1], g_aMapMins[2]);
    PrintCompilerMessage("      (%5.1f, %5.1f, %5.1f)\n",
                         g_aMapMaxs[0], g_aMapMaxs[1], g_aMapMaxs[2]);
#endif
}

#ifdef SHINEMAP_V51
// @va v51=0x00432550
void ExpandBrushesForDebug() {
    MapBrushLocal* list = 0;
    for (MapBrushLocal* b = (MapBrushLocal*)g_aMapObjects[0].pBrushes; b; b = b->pNext) {
        MapBrushLocal* copy = CopyMapBrush(b);
        copy->pNext = list;
        list = copy;
        for (int i = 0; i < b->nSideCount; i++) {
            MapSide* s = &b->pSides[i];
            MapPlane* p = &g_aMapPlanes[s->nPlaneIndex];
            float dist = p->flDistance;
            for (int j = 0; j < 3; j++)
                dist = (float)fabs(p->aNormal[j] * 16.0f) + dist;
            s->nPlaneIndex = FindOrCreatePlaneInline(p->aNormal, dist);
        }
    }
    WriteDebugMapFile("expanded.map", (MapBrushLocal*)g_aMapObjects[0].pBrushes);
    AbortCompiler("can't proceed after expanding brushes");
}
#endif

}
