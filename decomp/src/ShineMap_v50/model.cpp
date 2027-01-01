#include "../ShineMap/bsp.h"
#include "../ShineMap/slv_tree.h"

extern "C" {
extern MapObject g_aMapObjects[];
extern int g_nMapObjects;
extern int sprintf(char*, const char*, ...);
extern char* strcpy(char*, const char*);
extern char* GetObjectString(MapObject* object, const char* key);
extern void GetObjectVector(MapObject*, const char*, float*);
extern int ConvertStringToInteger(const char*);
extern float g_aSurfaceOrigins[][3];
#ifdef SHINEMAP_V51
extern int g_aInlineSurfaces[];
#endif

void AssignInlineSurfaceOrigins() {
    float origin[3];
    for (int i = 0; i < g_nMapObjects; i++) {
        MapObject* object = &g_aMapObjects[i];
        char* name = GetObjectString(object, "model");
        if (*name != '*') continue;
        int num = ConvertStringToInteger(name + 1);
        SlvModel* model = &g_aSlvModels[num];
#ifdef SHINEMAP_V51
        for (int j = 0; j < model->surfaceCount; j++)
            g_aInlineSurfaces[model->firstSurface + j] = 1;
#endif
        name = GetObjectString(object, "origin");
        if (!*name) continue;
        GetObjectVector(object, "origin", origin);
        for (int k = 0; k < model->surfaceCount; k++) {
            int index = model->firstSurface + k;
            g_aSurfaceOrigins[index][0] = origin[0];
            g_aSurfaceOrigins[index][1] = origin[1];
            g_aSurfaceOrigins[index][2] = origin[2];
        }
    }
}

extern void SetObjectKeyValue(MapObject* object, const char* key, const char* value);
extern int CompareStringsPrefixNoCase(const char*, const char*, int);
extern int CompareStringsIgnoreCase(const char*, const char*);
extern void AbortCompiler(const char*, ...);
extern void PrintCompilerMessage(const char*, ...);
extern void PrintCompilerWarning(const char*, ...);
extern char g_szSource[];
extern int g_nCurrentObject, g_nMapDrawSurfaces;
extern int g_bIgnoreLeak, g_bLeakTest, g_bGlView, g_bSkipFog, g_bSkipTJunctions;
extern __declspec(noreturn) void exit(int);
extern void WritePortalFile(BspBuildTree*);
extern void BeginSlvModelRecord();
extern void FinishSlvModelRecord(BspBuildNode*);
extern void BuildPatchDrawSurfaces(MapObject*);
extern BspBuildTree* BuildFaceBsp(BspSplitFace*);
extern BspBuildTree* AllocateBspTree();
extern MapBrush* CopyMapBrush(MapBrush*);
extern void FreeBspTree(BspBuildTree*);
extern void FilterStructuralBrushesIntoTree(MapObject*, BspBuildTree*);
extern int FloodFromObjects(BspBuildTree*);
extern void WriteLeakTrail(BspBuildTree*);
extern void FillOutsideTree(BspBuildNode*);
extern void ClipBrushSidesIntoTree(MapObject*, BspBuildTree*);
extern void FloodBspAreas(BspBuildTree*);
extern void FilterDetailBrushesIntoTree(MapObject*, BspBuildTree*);
extern void AddWorldModels(BspBuildTree*);
extern void AddWorldEffects(BspBuildTree*);
extern void AssignFogToDrawSurfaces();
extern void FixTJunctions(MapObject*);
extern void AllocateDrawSurfaceLightmaps(MapObject*);
extern void FilterDrawSurfacesIntoTree(MapObject*, BspBuildTree*);

#ifdef SHINEMAP_V51
extern BspSplitFace* CollectStructuralDrawFaces(MapBrush*);
extern BspSplitFace* CollectStructuralFaces(MapBrush*);
extern void MakeTreePortals(BspBuildTree*);
extern void MakeVisClusters(BspBuildTree*);
extern void ProcTree_NoopCallback(BspBuildTree*, const char*);
extern BspBuildNode* AllocInlineSurfaceNode();
#else
extern BspSplitFace* CollectStructuralFaces(MapBrush*);
extern BspSplitFace* CollectClippedFaces(MapBrush*);
extern void BuildTreePortals(BspBuildTree*);
extern void NumberBspClusters(BspBuildTree*);
extern void NoOpStub(BspBuildTree*, const char*);
extern BspBuildNode* AllocateBspNode();
#endif

static inline MapObject* BeginModel() {
    BeginSlvModelRecord();
    MapObject* object = &g_aMapObjects[g_nCurrentObject];
    object->nFirstDrawSurface = g_nMapDrawSurfaces;
    BuildPatchDrawSurfaces(object);
    return object;
}

static inline void FinishModel(MapObject* object, BspBuildTree* tree) {
    if (!g_bSkipTJunctions) FixTJunctions(object);
    AllocateDrawSurfaceLightmaps(object);
    FilterDrawSurfacesIntoTree(object, tree);
    FinishSlvModelRecord(tree->pRoot);
    FreeBspTree(tree);
}

static inline void PortalizeModel(MapObject* object, BspBuildTree* tree) {
#ifdef SHINEMAP_V51
    MakeTreePortals(tree);
#else
    BuildTreePortals(tree);
#endif
    FilterStructuralBrushesIntoTree(object, tree);
}

// v50 0x00432650, v51 0x00434ab0
void CompileWorldModel() {
    MapObject* object = BeginModel();
#ifdef SHINEMAP_V51
    BspSplitFace* faces = CollectStructuralDrawFaces(object->pBrushes);
#else
    BspSplitFace* faces = CollectStructuralFaces(object->pBrushes);
#endif
    BspBuildTree* tree = BuildFaceBsp(faces);
    PortalizeModel(object, tree);
    int leaked;
    if (!FloodFromObjects(tree) && !g_bIgnoreLeak) {
        PrintCompilerMessage("****************\n");
        PrintCompilerMessage("**** Leaked ****\n");
        PrintCompilerMessage("****************\n");
        WriteLeakTrail(tree);
        if (g_bLeakTest) {
            PrintCompilerWarning("--- MAP LEAKED, ABORTING LEAKTEST---\n");
            exit(0);
        }
        ClipBrushSidesIntoTree(object, tree);
        leaked = 1;
    } else {
        FillOutsideTree(tree->pRoot);
        ClipBrushSidesIntoTree(object, tree);
#ifdef SHINEMAP_V51
        faces = CollectStructuralFaces(object->pBrushes);
#else
        faces = CollectClippedFaces(object->pBrushes);
#endif
        FreeBspTree(tree);
        tree = BuildFaceBsp(faces);
        PortalizeModel(object, tree);
        leaked = 0;
    }
#ifdef SHINEMAP_V51
    MakeVisClusters(tree);
#else
    NumberBspClusters(tree);
#endif
    if (!leaked) WritePortalFile(tree);
#ifdef SHINEMAP_V51
    if (g_bGlView) ProcTree_NoopCallback(tree, g_szSource);
#else
    if (g_bGlView) NoOpStub(tree, g_szSource);
#endif
    FloodBspAreas(tree);
    FilterDetailBrushesIntoTree(object, tree);
    AddWorldModels(tree);
    AddWorldEffects(tree);
    if (!g_bSkipFog) AssignFogToDrawSurfaces();
    FinishModel(object, tree);
}

// v50 0x004327d0, v51 0x00434c30
void CompileInlineModel() {
    MapObject* object = BeginModel();
#ifdef SHINEMAP_V51
    BspBuildNode* leaf = AllocInlineSurfaceNode();
#else
    BspBuildNode* leaf = AllocateBspNode();
#endif
    leaf->nPlaneIndex = -1;
    for (MapBrush* brush = object->pBrushes; brush; brush = brush->pNext) {
        MapBrush* copy = CopyMapBrush(brush);
        copy->pNext = leaf->pBrushes;
        leaf->pBrushes = copy;
    }
    BspBuildTree* tree = AllocateBspTree();
    tree->pRoot = leaf;
    ClipBrushSidesIntoTree(object, tree);
    FinishModel(object, tree);
}

void AssignInlineModelKeys() {
    int model = 1;
    for (int i = 1; i < g_nMapObjects; i++) {
        MapObject* object = &g_aMapObjects[i];
        if (!object->pBrushes && !object->pPatches) continue;
        char value[10];
        sprintf(value, "*%i", model);
        model++;
        SetObjectKeyValue(object, "model", value);
    }
}

void AssignSwitchedLightStyles() {
    char names[223][64];
    int count = 0;
    for (int i = 1; i < g_nMapObjects; i++) {
        MapObject* object = &g_aMapObjects[i];
        char* classname = GetObjectString(object, "classname");
        if (CompareStringsPrefixNoCase(classname, "light", 5)) continue;
        char* target = GetObjectString(object, "targetname");
        if (!*target) continue;
        for (int j = 0; j < count; j++) {
            if (!CompareStringsIgnoreCase(names[j], target)) break;
        }
        if (j == count) {
            if (count == 223) AbortCompiler("stylenum == MAX_SWITCHED_LIGHTS");
            strcpy(names[j], target);
            count++;
        }
        char value[10];
        sprintf(value, "%i", j + 32);
        SetObjectKeyValue(object, "style", value);
    }
}
}
