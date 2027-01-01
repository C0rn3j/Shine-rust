#define SHINEMAP_V51
#include "facet.h"

extern "C" {
extern BakeMesh* SubdivideBakeMesh(BakeMesh, float, float);
extern void SmoothPatchMeshCorners(BakeMesh);
extern void ComputePatchMeshNormals(BakeMesh);
extern BakeMesh* CreateMeshFromPatch(BakeMesh*);
extern void FreeBakeMesh(BakeMesh*);

void BuildPatchLightingFacets(SlvDiskSurface* surface, BakeEffector* material, BakeTraceSurface* out) {
    BakeMesh patch;
    patch.width = surface->patchWidth;
    patch.height = surface->patchHeight;
    patch.vertices = &g_aSlvVertexes[surface->firstVertex];
    BakeMesh* smooth = SubdivideBakeMesh(patch, 8, 999);
    SmoothPatchMeshCorners(*smooth);
    ComputePatchMeshNormals(*smooth);
    BakeMesh* reduced = CreateMeshFromPatch(smooth);
    FreeBakeMesh(smooth);
    BakeMesh& mesh = *reduced;
    int width = mesh.width;
    out->isPatch = 1;
    out->facetCount = (width - 1) * (mesh.height - 1) * 2;
    out->facets = (BakeFacet*)AllocateCompilerMemory(out->facetCount * sizeof(BakeFacet));
    out->material = material;
    int count = 0;
    for (int x = 0; x < width - 1; x++) {
        for (int y = 0; y < mesh.height - 1; y++) {
            MapDrawVertex* a = &mesh.vertices[y*width + x];
            MapDrawVertex* b = &mesh.vertices[(y+1)*width + x];
            MapDrawVertex* c = &mesh.vertices[(y+1)*width + x+1];
            MapDrawVertex* d = &mesh.vertices[y*width + x+1];
            if (BuildQuadFacet(&out->facets[count], a, b, c, d, surface, material)) {
                count++;
            } else {
                if (BuildTriangleFacet(&out->facets[count], a, b, c, surface, material)) count++;
                if (BuildTriangleFacet(&out->facets[count], a, c, d, surface, material)) count++;
            }
        }
    }
    out->facetCount = count;
    FreeBakeMesh(reduced);
}
}
