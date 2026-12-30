#include "ogl_branch.h"
#include "ogl_lightmap.h"

struct OGLTerrain : OGLClientEffect {
    virtual void QueueSurface(OGLBspSurfaceLightmap*);
};

void OGLProceduralBranch::SetProceduralCircularParam(OGLEffector* value) {
    bark = value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralDetailParam(OGLEffector* value) {
    leaves = value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralDetailSubdivisions(float* value) {
    leaf_size = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralDetailLevel(int* value) {
    detail_level = *value;
    detail_level = detail_level < 10 ? 10 : detail_level >= 64 ? 64 : detail_level;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchStep(float* value) {
    step = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralSmoothness(float* value) {
    depth = *value;
    float t = (float)(1.0 - *value);
    decay = t * t * t * t * 0.49f + 0.01f;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchPitch(float* value) {
    fullness = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchScale(float* value) {
    spread = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchCharacter(int* value) {
    iterations = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchParam38(float* value) {
    balance = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchParam48(float* value) {
    tree_scale = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchAngle(float* value) {
    twist = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::QueueSurface(OGLBspSurfaceLightmap* surface) {
    Slot08((uint)surface->client, 0);
}

void OGLTerrain::QueueSurface(OGLBspSurfaceLightmap* surface) {
    Slot08((uint)surface->client, (uint)surface->effector);
}

int OGLProceduralBranch::Slot0c(uint object) {
    return Slot08(object, 0);
}

void OGLProceduralBranch::QueueSurfaceWithLights(OGLBspSurfaceLightmap* surface, uint) {
    QueueSurface(surface);
}
