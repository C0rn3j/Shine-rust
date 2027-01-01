#include "facet.h"
#include "lighting_vectors.inl"

extern "C" {
extern int ComputePlaneFromTriangle(float*, float*, float*, float*);
extern void ComputeFacetTextureProjection(BakeFacet*, MapDrawVertex*, MapDrawVertex*,
                                          MapDrawVertex*, SlvDiskSurface*, BakeEffector*);

// Only the first normalization is inline in the original.
#pragma inline_depth(0)
static inline void NormalizeEdge(float* edge) {
    NormalizeLightingVector(edge, edge);
}
#pragma inline_depth()

int BuildTriangleFacet(BakeFacet* facet, MapDrawVertex* a, MapDrawVertex* b, MapDrawVertex* c,
                       SlvDiskSurface* surface, BakeEffector* material) {
    if (!ComputePlaneFromTriangle(facet->normal, a->position, b->position, c->position)) {
        facet->edgeCount = 0;
        return 0;
    }
    facet->edgeCount = 3;
    float dir[3];
    float* edge = facet->edges[0];
    dir[0] = b->position[0] - a->position[0];
    dir[1] = b->position[1] - a->position[1];
    dir[2] = b->position[2] - a->position[2];
    CrossLightingVectors(facet->normal, dir, edge);
    NormalizeLightingVector(edge, edge);
    edge[3] = a->position[0]*edge[0] + a->position[1]*edge[1] + a->position[2]*edge[2];

    dir[0] = c->position[0] - b->position[0];
    dir[1] = c->position[1] - b->position[1];
    dir[2] = c->position[2] - b->position[2];
    edge = facet->edges[1];
    CrossLightingVectors(facet->normal, dir, edge);
    NormalizeEdge(edge);
    edge[3] = b->position[0]*edge[0] + b->position[1]*edge[1] + b->position[2]*edge[2];

    edge = facet->edges[2];
    dir[0] = a->position[0] - c->position[0];
    dir[1] = a->position[1] - c->position[1];
    dir[2] = a->position[2] - c->position[2];
    CrossLightingVectors(facet->normal, dir, edge);
    NormalizeEdge(edge);
    edge[3] = c->position[0]*edge[0] + c->position[1]*edge[1] + c->position[2]*edge[2];

    facet->vertices[0][0] = a->position[0];
    facet->vertices[0][1] = a->position[1];
    facet->vertices[0][2] = a->position[2];
    facet->vertices[1][0] = b->position[0];
    facet->vertices[1][1] = b->position[1];
    facet->vertices[1][2] = b->position[2];
    facet->vertices[2][0] = c->position[0];
    facet->vertices[2][1] = c->position[1];
    facet->vertices[2][2] = c->position[2];
    ComputeFacetTextureProjection(facet, a, b, c, surface, material);
    return 1;
}
}
