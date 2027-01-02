#include "../ShineMap/bsp.h"

extern "C" {

struct MapFile;
extern void PrintVerboseMessage(const char*, ...);
extern void AbortCompiler(const char*, ...);
extern int sprintf(char*, const char*, ...);
extern MapFile* fopen(const char*, const char*);
extern int fprintf(MapFile*, const char*, ...);
extern int fclose(MapFile*);
extern void AverageWindingPoints(MapWinding*, float*);
extern void GetObjectVector(MapObject*, const char*, float*);
extern char g_szSource[];

#ifndef SHINEMAP_V51
// @va v50=0x0042e8c0
void NoOpStub() {
}
#endif

// @va v50=0x0042e8d0 v51=0x0042fc80
void WriteLeakTrail(BspBuildTree* tree) {
    float mid[3];
    char filename[1024];
    int count;
    BspBuildNode* node;
    BspBuildPortal* p;
    BspBuildPortal* nextportal;
    BspBuildNode* nextnode;
    int s;

    if (!tree->outside.nFloodDepth) {
        return;
    }

    PrintVerboseMessage("----- LeakFile -----\n");
    sprintf(filename, "%s.lin", g_szSource);
    MapFile* linefile = fopen(filename, "w");
    if (!linefile) {
        AbortCompiler("Couldn't open %s\n", filename);
    }

    count = 0;
    node = &tree->outside;
    while (node->nFloodDepth > 1) {
        int next = node->nFloodDepth;
        for (p = node->pPortals; p; p = p->next[!s]) {
            s = (p->nodes[0] == node);
            if (p->nodes[s]->nFloodDepth && p->nodes[s]->nFloodDepth < next) {
                nextportal = p;
                nextnode = p->nodes[s];
                next = nextnode->nFloodDepth;
            }
        }
        node = nextnode;
        AverageWindingPoints(nextportal->pWinding, mid);
        fprintf(linefile, "%f %f %f\n", mid[0], mid[1], mid[2]);
        count++;
    }
    GetObjectVector((MapObject*)node->pOccupant, "origin", mid);
    fprintf(linefile, "%f %f %f\n", mid[0], mid[1], mid[2]);
    PrintVerboseMessage("%5i point linefile\n", count + 1);
    fclose(linefile);
}

}
