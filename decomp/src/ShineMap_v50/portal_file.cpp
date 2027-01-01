#include "../ShineMap/bsp.h"

extern "C" {
extern void PrintCompilerMessage(const char*, ...);
extern void PrintVerboseMessage(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern char* ExtractFileName(char*);
extern char g_szSource[];
extern int g_nVisClusters, g_nVisPortals, g_nSolidFaces;
struct MapFile;
extern MapFile* g_pPortalFile;
extern int sprintf(char*, const char*, ...);
extern MapFile* fopen(const char*, const char*);
extern int fprintf(MapFile*, const char*, ...);
extern int fclose(MapFile*);
extern int CanFloodThroughPortal(BspBuildPortal*);
extern void ComputeWindingPlane(MapWinding*, float*, float*);
extern double floor(double);
extern double fabs(double);
#pragma intrinsic(fabs)

static inline void WriteCoordinate(MapFile* file, float value) {
    if (fabs(value - (float)floor(value + 0.5)) < 0.001)
        fprintf(file, "%i ", (int)floor(value + 0.5));
    else
        fprintf(file, "%f ", value);
}

// Keep all three indexed loads in the loop so VC6 bases the cursor on Y.
#define WRITE_PORTAL_POINT(point) do { \
    fprintf(g_pPortalFile, "("); \
    WriteCoordinate(g_pPortalFile, (point)[0]); \
    WriteCoordinate(g_pPortalFile, (point)[1]); \
    WriteCoordinate(g_pPortalFile, (point)[2]); \
    fprintf(g_pPortalFile, ") "); \
} while (0)

// v50 0x00432290, v51 0x00434210
void WriteTreePortalRecords(BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        WriteTreePortalRecords(node->pFront);
        WriteTreePortalRecords(node->pBack);
        return;
    }
    if (node->nOpaque) return;
    int side;
    float normal[3], dist;
    for (BspBuildPortal* p = node->pPortals; p; p = p->next[side]) {
        MapWinding* w = p->pWinding;
        side = p->nodes[1] == node;
        if (!w || p->nodes[0] != node || !CanFloodThroughPortal(p)) continue;
        ComputeWindingPlane(w, normal, &dist);
        if (normal[0] * p->plane.aNormal[0] + normal[1] * p->plane.aNormal[1]
            + normal[2] * p->plane.aNormal[2] < 0.99)
            fprintf(g_pPortalFile, "%i %i %i ", w->numpoints, p->nodes[1]->nCluster, p->nodes[0]->nCluster);
        else
            fprintf(g_pPortalFile, "%i %i %i ", w->numpoints, p->nodes[0]->nCluster, p->nodes[1]->nCluster);
#ifdef SHINEMAP_V51
        if (p->nHint) fprintf(g_pPortalFile, "1 ");
        else fprintf(g_pPortalFile, "0 ");
#endif
        for (int i = 0; i < w->numpoints; i++) WRITE_PORTAL_POINT(w->p[i]);
        fprintf(g_pPortalFile, "\n");
    }
}

#ifdef SHINEMAP_V51
// v51 0x00434530: orient each solid face toward its open leaf.
void WritePortalFile_Recursive(BspBuildNode* node) {
    if (node->nPlaneIndex != -1) {
        WritePortalFile_Recursive(node->pFront);
        WritePortalFile_Recursive(node->pBack);
        return;
    }
    if (node->nOpaque) return;
    int side;
    for (BspBuildPortal* p = node->pPortals; p; p = p->next[side]) {
        MapWinding* w = p->pWinding;
        side = p->nodes[1] == node;
        if (!w || CanFloodThroughPortal(p)) continue;
        if (p->nodes[0] == node) {
            fprintf(g_pPortalFile, "%i %i ", w->numpoints, p->nodes[0]->nCluster);
            for (int i = 0; i < w->numpoints; i++) WRITE_PORTAL_POINT(w->p[i]);
        } else {
            fprintf(g_pPortalFile, "%i %i ", w->numpoints, p->nodes[1]->nCluster);
            for (int i = w->numpoints - 1; i >= 0; i--) WRITE_PORTAL_POINT(w->p[i]);
        }
        fprintf(g_pPortalFile, "\n");
    }
}
#endif

#undef WRITE_PORTAL_POINT

// v50 0x00432580, v51 0x004349b0
void WritePortalFile(BspBuildTree* tree) {
    char path[1024];
    PrintVerboseMessage("----- WritePortalFile -----\n");
    sprintf(path, "%s.spt", g_szSource);
    PrintCompilerMessage("Writing %s\n", ExtractFileName(path));
    g_pPortalFile = fopen(path, "w");
    if (!g_pPortalFile) AbortCompiler("Error opening %s", path);
#ifdef SHINEMAP_V51
    fprintf(g_pPortalFile, "%s\n", "SPRT1");
#else
    fprintf(g_pPortalFile, "%s\n", "PRT1");
#endif
    fprintf(g_pPortalFile, "%i\n", g_nVisClusters);
    fprintf(g_pPortalFile, "%i\n", g_nVisPortals);
#ifdef SHINEMAP_V51
    fprintf(g_pPortalFile, "%i\n", g_nSolidFaces);
#endif
    WriteTreePortalRecords(tree->pRoot);
#ifdef SHINEMAP_V51
    WritePortalFile_Recursive(tree->pRoot);
#endif
    fclose(g_pPortalFile);
}
}
