#define SHINEMAP_V51
#define SHINEMAP_NEED_NEW
#include "../ShineMap/effector.h"

extern "C" {
int __cdecl _stricmp(const char* a, const char* b);
int __cdecl sscanf(const char* str, const char* fmt, ...);
int __cdecl rand();
}

struct ProcTree {
    unsigned char aPad[0x90];

    ProcTree();
    void SetParamA(BakeEffector* ef);
    void SetParamB(BakeEffector* ef);
    void SetParamC(float* v);
    void SetParamD(int* v);
    void SetParamE(float* v);
    void SetParamF(float* v);
    void SetParamG(float* v);
    void SetParamH(float* v);
    void SetParamI(int* v);
    void SetParamJ(float* v);
    void SetParamK(float* v);
    void SetParamL(float* v);
    void Generate();
};

typedef char _check_ProcTree_size[sizeof(ProcTree) == 0x90 ? 1 : -1];

static EffectorKeyword g_kwTree[] = {
    {1, "EfBark"},
    {2, "EfLeaves"},
    {3, "LeafSize"},
    {4, "BranchSize"},
    {5, "Fullness"},
    {6, "Depth"},
    {7, "Spread"},
    {8, "Balance"},
    {9, "Twist"},
    {10, "Scale"},
    {12, "Character"},
    {11, "TreeDepth"},
    {0, 0}
};

static __forceinline float ParseRandRange(char* val) {
    float r[2];
    r[0] = 0.5f;
    if (sscanf(val, "%f %f", &r[0], &r[1]) <= 1) r[1] = r[0];
    return (r[1] - r[0]) * (float)rand() * (1.0f / 32767.0f) + r[0];
}

// @va name=BakeEffectorManager::ParseTreeClientEffect v51=0x0044d040
void BakeEffectorManager::ParseTreeClientEffect(BakeEffector* effect, char* text) {
    ProcTree* tree = new ProcTree;
    effect->pProcTree = tree;

    char *tokName, *tokVal;
    int token;
    while ((token = ReadEffectorDirective(&text, g_kwTree, &tokName, &tokVal)) > 0) {
        char* val = 0;
        if (tokName) val = tokName;
        else if (tokVal) val = tokVal;
        switch (token) {
        case 1:
            tree->SetParamA(ResolveBakeEffector(val, -1, 8, 0));
            break;
        case 2:
            tree->SetParamB(ResolveBakeEffector(val, -1, 7, 0));
            break;
        case 3: {
            float v = ParseRandRange(val);
            tree->SetParamC(&v);
            break;
        }
        case 4: {
            float v = ParseRandRange(val);
            tree->SetParamE(&v);
            break;
        }
        case 5: {
            float v = ParseRandRange(val);
            tree->SetParamG(&v);
            break;
        }
        case 6: {
            float v = ParseRandRange(val);
            tree->SetParamF(&v);
            break;
        }
        case 11: {
            int v = (int)ParseRandRange(val);
            tree->SetParamD(&v);
            break;
        }
        case 7: {
            float v = ParseRandRange(val);
            tree->SetParamH(&v);
            break;
        }
        case 8: {
            float v = ParseRandRange(val);
            tree->SetParamJ(&v);
            break;
        }
        case 9: {
            float v = ParseRandRange(val);
            tree->SetParamL(&v);
            break;
        }
        case 12: {
            int v = (int)ParseRandRange(val);
            tree->SetParamI(&v);
            break;
        }
        case 10: {
            float v = ParseRandRange(val);
            tree->SetParamK(&v);
            break;
        }
        }
    }
    tree->Generate();
}

// @va name=ParseClientEffect v51=0x0044d590
void BakeEffectorManager::ParseClientEffect(BakeEffector* effect, char* body, char* typeName) {
    if (!typeName || !*typeName) {
        PrintCompilerDiagnostic(3, "missing parameter in ClientEffect for Effector '%s' (skipping)\n", effect->aName);
        return;
    }
    if (!_stricmp(typeName, "PolyBlend"))
        return;
    if (!_stricmp(typeName, "AnimPolyBlend"))
        return;
    if (!_stricmp(typeName, "ParticleSpray"))
        return;
    if (!_stricmp(typeName, "Tree")) {
        ParseTreeClientEffect(effect, body);
        return;
    }
    if (!_stricmp(typeName, "Terrain"))
        return;
    PrintCompilerDiagnostic(3, "unknown ClientEffect (%s) in Effector '%s' (skipping)\n", typeName, effect->aName);
}
