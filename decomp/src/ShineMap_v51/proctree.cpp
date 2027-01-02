#include "../ShineMap/proctree.h"

extern "C" {
int __cdecl rand();
int __cdecl AddSurfacePointToLeaves(float* point, void* surface, void* root_node);
void __cdecl ProcTree_FacetHelper(float* p0, float* p1, float* p2, float* p3);
void __cdecl BuildTriangleFacet(void* facet, void* v0, void* v1, void* v2, void* surf, BakeEffector* mat);
void __cdecl BuildQuadFacet(void* facet, void* v0, void* v1, void* v2, void* v3, void* surf, BakeEffector* mat);
extern int g_bNoTreeFacets;
}

struct BakeVertexStub {
    float aPosition[3];
    float aNormal[3];
    float aTextureUv[2];
    float aPad[3];
};
typedef char CheckBakeVertexStubSize[sizeof(BakeVertexStub) == 0x2c ? 1 : -1];

struct SlvDiskSurfaceFacetStub {
    unsigned char aPad00[0x40];
    float aOrigin[3];
};

struct BakeSurfaceFacetsStub {
    float aMins[3];
    float aMaxs[3];
    float aCenter[3];
    float flRadius;
    int nUnused28;
    int nFacetCount;
    void* pFacets;
    BakeEffector* pMaterial;
};
typedef char CheckBakeSurfaceFacetsStubSize[sizeof(BakeSurfaceFacetsStub) == 0x38 ? 1 : -1];

static inline void ExpandBranchBounds(float* low, float* high, const float* p) {
    for (int axis = 0; axis < 3; ++axis) {
        float value = p[axis];
        if (value < low[axis]) low[axis] = value;
        if (value > high[axis]) high[axis] = value;
    }
}

// @va name=ProcTree_SetParamA v51=0x00447cd0
void ProcTree::SetParamA(BakeEffector* value) {
    bark = value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamB v51=0x00447cf0
void ProcTree::SetParamB(BakeEffector* value) {
    leaves = value;
    needs_rebuild = 1;
}

// @va name=ProcTree_GenerateRandom v51=0x00447d10
ProcTree::ProcTree()
    : detail_level(31), step(0.12f), iterations((int)(rand() * (10.0f / 32768))),
      leaf_size(1.0f), fullness(0), spread(1.0f), twist(30.0f), decay(0.07f),
      needs_rebuild(0), detail_mesh(0), circular_mesh(0),
      random_tree(new ProcRandomTreeNode), unknown_54(0), unknown_58(0),
      unknown_60(0), unknown_64(0) {
    kind = 12;
    Generate();
}

// @va name=ProcTree_Destroy v51=0x00448310
ProcTree::~ProcTree() {
    delete detail_mesh;
    delete circular_mesh;
    delete random_tree;
}

// @va name=ProcTree_Generate v51=0x00447e20
void ProcTree::Generate() {
    if (!needs_rebuild) return;
    needs_rebuild = 0;
    delete detail_mesh;
    detail_mesh = new ProcDetailMesh(leaves, 7, leaf_size);
    delete circular_mesh;
    circular_mesh = new ProcStripMesh(bark, 6);
    for (int i = 0; i < iterations; ++i) {
        delete random_tree;
        random_tree = new ProcRandomTreeNode;
        needs_rebuild = 1;
    }
    ProcMeshBranch root(this, circular_mesh, detail_mesh, random_tree);
    detail_mesh->positions.Shrink();
    detail_mesh->colors.Shrink();
    circular_mesh->positions.Shrink();
    circular_mesh->normals.Shrink();
    circular_mesh->indices.Shrink();
    circular_mesh->texcoords.Shrink();
    circular_mesh->Slot2c();
    detail_mesh->Slot2c();
    float *low = mins, *high = maxs;
    low[0] = low[1] = low[2] = 99999;
    high[0] = high[1] = high[2] = -99999;
    for (i = 0; i < circular_mesh->positions.count; ++i)
        ExpandBranchBounds(low, high, &circular_mesh->positions[i].flX);
    for (i = 0; i < detail_mesh->positions.count; ++i)
        ExpandBranchBounds(low, high, &detail_mesh->positions[i].flX);
    center[0] = (float)((high[0] + low[0]) * 0.5);
    center[1] = (float)((maxs[1] + mins[1]) * 0.5);
    center[2] = (float)((maxs[2] + mins[2]) * 0.5);
    float x = low[0] - center[0];
    float y = mins[1] - center[1];
    float z = mins[2] - center[2];
    radius = (float)sqrt(x*x + y*y + z*z);
}

// @va name=ProcTree_SetParamC v51=0x00448390
void ProcTree::SetParamC(float* value) {
    leaf_size = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamD v51=0x004483b0
void ProcTree::SetParamD(int* value) {
    detail_level = *value;
    detail_level = detail_level < 10 ? 10 : detail_level >= 64 ? 64 : detail_level;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamE v51=0x004483f0
void ProcTree::SetParamE(float* value) {
    step = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamF v51=0x00448410
void ProcTree::SetParamF(float* value) {
    float t = (float)(1.0 - *value);
    decay = t * t * t * t * 0.49f + 0.01f;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamG v51=0x00448440
void ProcTree::SetParamG(float* value) {
    fullness = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamH v51=0x00448460
void ProcTree::SetParamH(float* value) {
    spread = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamI v51=0x00448480
void ProcTree::SetParamI(int* value) {
    iterations = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamJ v51=0x004484a0
void ProcTree::SetParamJ(float* value) {
    balance = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamK v51=0x004484c0
void ProcTree::SetParamK(float* value) {
    tree_scale = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_SetParamL v51=0x004484e0
void ProcTree::SetParamL(float* value) {
    twist = *value;
    needs_rebuild = 1;
}

// @va name=ProcTree_BuildLightingFacets v51=0x00448500
int ProcTree::Slot10(void* matArg, void* surfArg) {
    BakeEffector* mat = (BakeEffector*)matArg;
    SlvDiskSurfaceFacetStub* surf = (SlvDiskSurfaceFacetStub*)surfArg;
    ProcTArray<int> triIndices;
    if (g_bNoTreeFacets)
        return 0;

    BakeSurfaceFacetsStub* info = (BakeSurfaceFacetsStub*)AllocateCompilerMemory(0x38);
    info->aMins[0] = mins[0] + surf->aOrigin[0];
    info->aMins[1] = mins[1] + surf->aOrigin[1];
    info->aMins[2] = mins[2] + surf->aOrigin[2];
    info->aMaxs[0] = maxs[0] + surf->aOrigin[0];
    info->aMaxs[1] = maxs[1] + surf->aOrigin[1];
    info->aMaxs[2] = maxs[2] + surf->aOrigin[2];
    ProcTree_FacetHelper(info->aMins, info->aMaxs, info->aCenter, &info->flRadius);

    int totalIdx = circular_mesh->indices.count;
    int width = circular_mesh->strip_width;
    int stripLen = width * 2 + 2;
    int extraTris = width * 2 - 1;
    for (int base = 0; base < totalIdx; base += stripLen) {
        int flip = 0;
        int* idx = (int*)circular_mesh->indices.data + base;
        int a = idx[0];
        int b = idx[1];
        int c = idx[2];
        triIndices.Append(a);
        triIndices.Append(b);
        triIndices.Append(c);
        for (int k = 0; k < extraTris; ++k) {
            flip = !flip;
            int i0 = idx[k + 1];
            int i1 = idx[k + 2];
            int i2 = idx[k + 3];
            if (flip) {
                int tmp = i0;
                i0 = i2;
                i2 = tmp;
            }
            triIndices.Append(i0);
            triIndices.Append(i1);
            triIndices.Append(i2);
        }
    }

    int triCount = triIndices.count / 3;
    int totalFacets = detail_mesh->quad_count + triCount;
    info->nFacetCount = totalFacets;
    info->pFacets = AllocateCompilerMemory(totalFacets * 0xa4);
    info->pMaterial = mat;
    info->nUnused28 = 0;

    BakeVertexStub v0, v1, v2, v3;
    memset(&v0, 0, sizeof(v0));
    memset(&v1, 0, sizeof(v1));
    memset(&v2, 0, sizeof(v2));
    memset(&v3, 0, sizeof(v3));

    int facetOffset = 0;
    for (int t = 0; t < triCount; ++t) {
        int i0 = triIndices[t * 3 + 0];
        int i1 = triIndices[t * 3 + 1];
        int i2 = triIndices[t * 3 + 2];
        ProcStripMesh* sm = circular_mesh;

        v0.aPosition[0] = sm->positions[i0].flX + surf->aOrigin[0];
        v0.aPosition[1] = sm->positions[i0].flY + surf->aOrigin[1];
        v0.aPosition[2] = sm->positions[i0].flZ + surf->aOrigin[2];
        v0.aNormal[0] = sm->normals[i0].flX;
        v0.aNormal[1] = sm->normals[i0].flY;
        v0.aNormal[2] = sm->normals[i0].flZ;
        v0.aTextureUv[0] = sm->texcoords[i0].u;
        v0.aTextureUv[1] = sm->texcoords[i0].v;

        v1.aPosition[0] = sm->positions[i1].flX + surf->aOrigin[0];
        v1.aPosition[1] = sm->positions[i1].flY + surf->aOrigin[1];
        v1.aPosition[2] = sm->positions[i1].flZ + surf->aOrigin[2];
        v1.aNormal[0] = sm->normals[i1].flX;
        v1.aNormal[1] = sm->normals[i1].flY;
        v1.aNormal[2] = sm->normals[i1].flZ;
        v1.aTextureUv[0] = sm->texcoords[i1].u;
        v1.aTextureUv[1] = sm->texcoords[i1].v;

        v2.aPosition[0] = sm->positions[i2].flX + surf->aOrigin[0];
        v2.aPosition[1] = sm->positions[i2].flY + surf->aOrigin[1];
        v2.aPosition[2] = sm->positions[i2].flZ + surf->aOrigin[2];
        v2.aNormal[0] = sm->normals[i2].flX;
        v2.aNormal[1] = sm->normals[i2].flY;
        v2.aNormal[2] = sm->normals[i2].flZ;
        v2.aTextureUv[0] = sm->texcoords[i2].u;
        v2.aTextureUv[1] = sm->texcoords[i2].v;

        BuildTriangleFacet((char*)info->pFacets + facetOffset, &v0, &v1, &v2, surf, mat);
        facetOffset += 0xa4;
    }

    for (int q = 0; q < detail_mesh->quad_count; ++q) {
        ProcDetailMesh* dm = detail_mesh;
        int vb = q * 4;

        v0.aPosition[0] = dm->positions[vb + 0].flX + surf->aOrigin[0];
        v0.aPosition[1] = dm->positions[vb + 0].flY + surf->aOrigin[1];
        v0.aPosition[2] = dm->positions[vb + 0].flZ + surf->aOrigin[2];
        v0.aNormal[0] = dm->normals[q].flX;
        v0.aNormal[1] = dm->normals[q].flY;
        v0.aNormal[2] = dm->normals[q].flZ;
        v0.aTextureUv[0] = dm->texcoords[vb + 0].u;
        v0.aTextureUv[1] = dm->texcoords[vb + 0].v;

        v1.aPosition[0] = dm->positions[vb + 1].flX + surf->aOrigin[0];
        v1.aPosition[1] = dm->positions[vb + 1].flY + surf->aOrigin[1];
        v1.aPosition[2] = dm->positions[vb + 1].flZ + surf->aOrigin[2];
        v1.aNormal[0] = dm->normals[q].flX;
        v1.aNormal[1] = dm->normals[q].flY;
        v1.aNormal[2] = dm->normals[q].flZ;
        v1.aTextureUv[0] = dm->texcoords[vb + 1].u;
        v1.aTextureUv[1] = dm->texcoords[vb + 1].v;

        v2.aPosition[0] = dm->positions[vb + 2].flX + surf->aOrigin[0];
        v2.aPosition[1] = dm->positions[vb + 2].flY + surf->aOrigin[1];
        v2.aPosition[2] = dm->positions[vb + 2].flZ + surf->aOrigin[2];
        v2.aNormal[0] = dm->normals[q].flX;
        v2.aNormal[1] = dm->normals[q].flY;
        v2.aNormal[2] = dm->normals[q].flZ;
        v2.aTextureUv[0] = dm->texcoords[vb + 2].u;
        v2.aTextureUv[1] = dm->texcoords[vb + 2].v;

        v3.aPosition[0] = dm->positions[vb + 3].flX + surf->aOrigin[0];
        v3.aPosition[1] = dm->positions[vb + 3].flY + surf->aOrigin[1];
        v3.aPosition[2] = dm->positions[vb + 3].flZ + surf->aOrigin[2];
        v3.aNormal[0] = dm->normals[q].flX;
        v3.aNormal[1] = dm->normals[q].flY;
        v3.aNormal[2] = dm->normals[q].flZ;
        v3.aTextureUv[0] = dm->texcoords[vb + 3].u;
        v3.aTextureUv[1] = dm->texcoords[vb + 3].v;

        BuildQuadFacet((char*)info->pFacets + facetOffset, &v0, &v1, &v2, &v3, surf, mat);
        facetOffset += 0xa4;
    }

    return (int)info;
}

// @va name=ProcTree_BranchVtableHelper v51=0x00448cc0
int ProcTree::Slot14(void* surfArg, void* nodeArg) {
    struct SlvDiskSurfaceLeafStub {
        unsigned char aPad00[0x3c];
        float aOrigin[3];
    };
    SlvDiskSurfaceLeafStub* surf = (SlvDiskSurfaceLeafStub*)surfArg;
    int total = 0;
    for (int i = 0; i < circular_mesh->positions.count; ++i) {
        float pt[3];
        pt[0] = circular_mesh->positions[i].flX + surf->aOrigin[0];
        pt[1] = circular_mesh->positions[i].flY + surf->aOrigin[1];
        pt[2] = circular_mesh->positions[i].flZ + surf->aOrigin[2];
        total += AddSurfacePointToLeaves(pt, surf, *(void**)nodeArg);
    }
    return total;
}

// @va name=FUN_00448d50 v51=0x00448d50
int ProcTree::Slot0c(uint arg) {
    return Slot08(arg, 0);
}

// @va name=FUN_00448d60 v51=0x00448d60
int ProcTree::Slot08(uint, uint) {
    return 0;
}
