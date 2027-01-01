#include "facet.h"

extern "C" void BuildIndexedSurfaceFacets(SlvDiskSurface* surface, BakeEffector* material,
                                        BakeTraceSurface* out) {
    out->isPatch = 0;
    int triangles = surface->indexCount / 3;
    out->facetCount = triangles;
    out->facets = (BakeFacet*)AllocateCompilerMemory(triangles * sizeof(BakeFacet));
    out->material = material;
    int count = 0;
    for (int i = 0; i < triangles; i++) {
        int first = surface->firstVertex;
        MapDrawVertex* c = &g_aSlvVertexes[g_aSlvIndexes[i*3+2+surface->firstIndex] + first];
        MapDrawVertex* a = &g_aSlvVertexes[g_aSlvIndexes[i*3+0+surface->firstIndex] + first];
        MapDrawVertex* b = &g_aSlvVertexes[g_aSlvIndexes[i*3+1+surface->firstIndex] + first];
        if (i != triangles - 1 &&
            g_aSlvIndexes[i*3+3+surface->firstIndex] == g_aSlvIndexes[i*3+2+surface->firstIndex] &&
            g_aSlvIndexes[i*3+4+surface->firstIndex] == g_aSlvIndexes[i*3+1+surface->firstIndex] &&
            BuildQuadFacet(&out->facets[count], a, b,
                           &g_aSlvVertexes[g_aSlvIndexes[i*3+5+surface->firstIndex] + first],
                           c, surface, material)) {
            i++;
            count++;
            continue;
        }
        BuildTriangleFacet(&out->facets[count++], a, b, c, surface, material);
    }
    out->facetCount = count;
}
