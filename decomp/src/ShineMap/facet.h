#ifndef SHINEMAP_FACET_H
#define SHINEMAP_FACET_H

#include "slv_surface.h"

struct BakeFacet {
    float normal[3], distance;
    int edgeCount;
    float edges[4][4], vertices[4][3], s[4], t[4];
};
struct BakeEffector {
#ifdef SHINEMAP_V51
    unsigned char field00[0x2190];
#else
    unsigned char field00[0x2150];
#endif
    int lightFlowType;
    unsigned char tail[28];
};
struct BakeTraceSurface {
    float mins[3], maxs[3], center[3], radius;
    int isPatch, facetCount;
    BakeFacet* facets;
    BakeEffector* material;
};
typedef char CheckFacetSize[sizeof(BakeFacet) == 164 ? 1 : -1];
typedef char CheckTraceSurfaceSize[sizeof(BakeTraceSurface) == 56 ? 1 : -1];

extern "C" {
extern MapDrawVertex g_aSlvVertexes[];
extern int g_aSlvIndexes[];
extern int BuildTriangleFacet(BakeFacet*, MapDrawVertex*, MapDrawVertex*, MapDrawVertex*,
                              SlvDiskSurface*, BakeEffector*);
extern int BuildQuadFacet(BakeFacet*, MapDrawVertex*, MapDrawVertex*, MapDrawVertex*,
                          MapDrawVertex*, SlvDiskSurface*, BakeEffector*);
}
#endif
