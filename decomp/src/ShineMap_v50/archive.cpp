#include "../ShineMap/slv_surface.h"
#include "../ShineMap/slv_tree.h"
#include "../ShineMap/visibility.h"

struct SlvBrush { int firstSide, sideCount; unsigned int contents; };
struct SlvBrushSide { int plane, texture; };

extern "C" {
extern void AbortCompiler(const char*, ...);
extern void PrintCompilerMessage(const char*, ...);
extern void PrintVerboseMessage(const char*, ...);
extern void SerializeSlvObjectText();
extern char* ExtractFileName(char*);
extern void WriteSlvVersion50Archive(char*);
extern void WriteSlvArchive_v51(char*);
extern char g_szSlvPath[];
extern int g_nMapPlanes, g_nSlvPlanes, g_nSlvModels, g_nSlvNodes, g_nSlvLeaves;
extern int g_nSlvBrushSides, g_nSlvBrushes, g_nSlvLeafFaces, g_nSlvLeafBrushes, g_nSlvSurfaces;
extern MapPlane g_aMapPlanes[];
extern SlvBrush g_aSlvBrushes[];
extern SlvBrushSide g_aSlvBrushSides[];
extern int g_aSlvLeafFaces[], g_aSlvLeafBrushes[];
extern int g_nCurrentObject;
extern MapObject g_aMapObjects[];
extern SlvDiskSurface g_aSlvSurfaces[];
extern int g_nSlvLightingBytes;

// Each group is a face normal followed by its U and V axes.
float g_aTextureAxes[18][3] = {
    {0,0,1},  {1,0,0}, {0,-1,0},
    {0,0,-1}, {1,0,0}, {0,-1,0},
    {1,0,0},  {0,1,0}, {0,0,-1},
    {-1,0,0}, {0,1,0}, {0,0,-1},
    {0,1,0},  {1,0,0}, {0,0,-1},
    {0,-1,0}, {1,0,0}, {0,0,-1}
};

void SelectTextureAxisFromNormal(float* normal, float* u, float* v) {
    float best = 0;
    int axis = 0;
    for (int i = 0; i < 6; i++) {
        float* face = g_aTextureAxes[i*3];
        float dot = normal[0]*face[0] + normal[1]*face[1] + normal[2]*face[2];
        if (dot > best) {
            best = dot;
            axis = i;
        }
    }
    u[0] = g_aTextureAxes[axis*3+1][0];
    u[1] = g_aTextureAxes[axis*3+1][1];
    u[2] = g_aTextureAxes[axis*3+1][2];
    v[0] = g_aTextureAxes[axis*3+2][0];
    v[1] = g_aTextureAxes[axis*3+2][1];
    v[2] = g_aTextureAxes[axis*3+2][2];
}

void InitializeBspOutputCounters() {
    g_nSlvModels = 0;
    g_nSlvNodes = 0;
    g_nSlvBrushSides = 0;
    g_nSlvLeafFaces = 0;
    g_nSlvLeafBrushes = 0;
    g_nSlvLeaves = 1;
    g_aSlvLeaves[0].contents = 1;
}

void FinishBspArchive() {
    int i;
    for (i = 0; i < g_nMapPlanes; i++) {
        MapPlane* src = &g_aMapPlanes[i];
        SlvPlane* dst = &g_aSlvPlanes[i];
        dst->normal[0] = src->aNormal[0];
        dst->normal[1] = src->aNormal[1];
        dst->normal[2] = src->aNormal[2];
        dst->distance = src->flDistance;
        dst->type = src->nPlaneType;
    }
    g_nSlvPlanes = i;
    SerializeSlvObjectText();
    PrintCompilerMessage("Writing %s\n", ExtractFileName(g_szSlvPath));
#ifdef SHINEMAP_V51
    WriteSlvArchive_v51(g_szSlvPath);
#else
    WriteSlvVersion50Archive(g_szSlvPath);
#endif
}

void EmitSlvBrushesAndSides(MapBrush* brush) {
    for (; brush; brush = brush->pNext) {
        if (g_nSlvBrushes == 8192) AbortCompiler("MAX_MAP_BRUSHES");
        brush->nOutputIndex = g_nSlvBrushes;
        SlvBrush* out = &g_aSlvBrushes[g_nSlvBrushes++];
        out->firstSide = g_nSlvBrushSides;
        out->sideCount = 0;
        out->contents = brush->dwContents;
        for (int i = 0; i < brush->nSideCount; i++) {
            if (brush->pSides[i].nSkipEmission) continue;
            if (g_nSlvBrushSides == 65536) AbortCompiler("MAX_MAP_BRUSHSIDES");
            SlvBrushSide* dst = &g_aSlvBrushSides[g_nSlvBrushSides++];
            out->sideCount++;
            dst->plane = brush->pSides[i].nPlaneIndex;
            dst->texture = brush->pSides[i].nTextureInfo;
        }
    }
}

static inline void AddPointToBounds(float* point, float* mins, float* maxs) {
    for (int j = 0; j < 3; j++) {
        float value = point[j];
        if (value < mins[j]) mins[j] = value;
        if (value > maxs[j]) maxs[j] = value;
    }
}

void BeginSlvModelRecord() {
    if (g_nSlvModels == 1024) AbortCompiler("MAX_MAP_MODELS");
    SlvModel* model = &g_aSlvModels[g_nSlvModels];
    MapObject* object = &g_aMapObjects[g_nCurrentObject];
    float mins[3], maxs[3];
    mins[0] = mins[1] = mins[2] = 99999;
    maxs[0] = maxs[1] = maxs[2] = -99999;
    MapBrush* brush = object->pBrushes;
    while (brush) {
        // Both binaries advance only after processing a nonempty brush.
        if (!brush->nSideCount) continue;
        AddPointToBounds(brush->aMins, mins, maxs);
        AddPointToBounds(brush->aMaxs, mins, maxs);
        brush = brush->pNext;
    }
    for (MapPatch* p = (MapPatch*)object->pPatches; p; p = p->next) {
        for (int y = 0; y < p->mesh.height; y++)
            for (int x = 0; x < p->mesh.width; x++)
                AddPointToBounds(p->mesh.vertices[y * p->mesh.width + x].position, mins, maxs);
    }
    model->mins[0] = mins[0];
    model->mins[1] = mins[1];
    model->mins[2] = mins[2];
    model->maxs[0] = maxs[0];
    model->maxs[1] = maxs[1];
    model->maxs[2] = maxs[2];
    model->firstSurface = g_nSlvSurfaces;
    model->firstBrush = g_nSlvBrushes;
    EmitSlvBrushesAndSides(object->pBrushes);
}

void EmitBspLeaf(BspBuildNode* node) {
    if (g_nSlvLeaves == 256000) AbortCompiler("MAX_MAP_LEAFS");
    SlvLeaf* leaf = &g_aSlvLeaves[g_nSlvLeaves++];
    leaf->cluster = node->nCluster;
    leaf->area = node->nArea;
    leaf->mins[0] = (int)node->aMins[0];
    leaf->mins[1] = (int)node->aMins[1];
    leaf->mins[2] = (int)node->aMins[2];
    leaf->maxs[0] = (int)node->aMaxs[0];
    leaf->maxs[1] = (int)node->aMaxs[1];
    leaf->maxs[2] = (int)node->aMaxs[2];
    leaf->firstBrush = g_nSlvLeafBrushes;
    unsigned int contents = 0;
    for (MapBrush* b = node->pBrushes; b; b = b->pNext) {
        if (g_nSlvLeafBrushes == 65536) AbortCompiler("MAX_MAP_LEAFBRUSHES");
        g_aSlvLeafBrushes[g_nSlvLeafBrushes++] = b->pOriginalBrush->nOutputIndex;
        contents |= b->dwContents;
    }
    leaf->brushCount = g_nSlvLeafBrushes - leaf->firstBrush;
    leaf->contents = contents;
    if (node->nOpaque) return;
    leaf->firstFace = g_nSlvLeafFaces;
    for (BspSurfaceRef* ref = node->pSurfaceList; ref; ref = ref->next) {
        if (g_nSlvLeafFaces == 128000) AbortCompiler("MAX_MAP_LEAFFACES");
        g_aSlvLeafFaces[g_nSlvLeafFaces++] = ref->index;
    }
    leaf->faceCount = g_nSlvLeafFaces - leaf->firstFace;
}

int EmitBspNodeRecursive(BspBuildNode* node) {
    if (node->nPlaneIndex == -1) {
        EmitBspLeaf(node);
        return -g_nSlvLeaves;
    }
    if (g_nSlvNodes == 128000) AbortCompiler("MAX_MAP_NODES");
    SlvNode* out = &g_aSlvNodes[g_nSlvNodes++];
    out->mins[0] = (int)node->aMins[0];
    out->mins[1] = (int)node->aMins[1];
    out->mins[2] = (int)node->aMins[2];
    out->maxs[0] = (int)node->aMaxs[0];
    out->maxs[1] = (int)node->aMaxs[1];
    out->maxs[2] = (int)node->aMaxs[2];
    if (node->nPlaneIndex & 1) AbortCompiler("WriteDrawNodes_r: odd planenum");
    out->plane = node->nPlaneIndex;
    for (int i = 0; i < 2; i++) {
        if (node->children[i]->nPlaneIndex == -1) {
            out->children[i] = -1 - g_nSlvLeaves;
            EmitBspLeaf(node->children[i]);
        } else {
            out->children[i] = g_nSlvNodes;
            EmitBspNodeRecursive(node->children[i]);
        }
    }
    return out - g_aSlvNodes;
}

void FinishSlvModelRecord(BspBuildNode* root) {
    PrintVerboseMessage("----- EndModel -----\n");
    SlvModel* model = &g_aSlvModels[g_nSlvModels];
    model->root = EmitBspNodeRecursive(root);
    model->surfaceCount = g_nSlvSurfaces - model->firstSurface;
    model->brushCount = g_nSlvBrushes - model->firstBrush;
    g_nSlvModels++;
}

void CountLightmapPages() {
    PrintVerboseMessage("----- CountLightmaps -----\n");
    int pages = 0;
    for (int i = 0; i < g_nSlvSurfaces; i++)
        if (g_aSlvSurfaces[i].page > pages) pages = g_aSlvSurfaces[i].page;
    pages++;
    g_nSlvLightingBytes = pages * 128 * 128 * 3;
    if (g_nSlvLightingBytes > 0x1000000) AbortCompiler("MAX_MAP_LIGHTING");
    PrintVerboseMessage("%5i drawSurfaces\n", g_nSlvSurfaces);
    PrintVerboseMessage("%5i lightmaps\n", pages);
}

int CountSetBits(const unsigned char* data, int bitCount) {
    int count = 0;
    for (int i = 0; i < bitCount; i++)
        if (data[i >> 3] & (1 << (i & 7))) count++;
    return count;
}

int CompressVisibilityRow(unsigned char* row, unsigned char* output) {
    int bytes = (g_pVisibilityHeader->clusterCount + 7) >> 3;
    unsigned char* dst = output;
    for (int i = 0; i < bytes; i++) {
        *dst++ = row[i];
        if (row[i]) continue;
        int run = 1;
        for (i++; i < bytes && !row[i] && run != 255; i++) run++;
        *dst++ = run;
        i--;
    }
    return dst - output;
}
}
