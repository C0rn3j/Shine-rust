#include "ogl_types.h"

// Terrain and procedural branches share the dispatch prefix at slots 0..3.
struct OGLProceduralElement {
    virtual void Slot0();
    virtual void Slot4();
    virtual void Slot8(void* object, int flags);
    virtual void InvokeSlot8WithZeroFlag(void* object);
    uint header[5];
};

struct OGLTerrain : OGLProceduralElement {
    void InvokeSlot8WithOffset2cAnd8(void** context);
};

struct OGLProceduralBranch : OGLProceduralElement {
    int detail_level;
    float step;
    int detail, circular, iterations, subdivisions;
    float pitch, scale;
    int param38;
    float angle, decay, smoothness;
    int param48, needs_rebuild;

    void SetProceduralCircularParam(int value);
    void SetProceduralDetailParam(int value);
    void SetProceduralDetailSubdivisions(int* value);
    void SetProceduralDetailLevel(int* value);
    void SetProceduralBranchStep(float* value);
    void SetProceduralSmoothness(float* value);
    void SetProceduralBranchPitch(float* value);
    void SetProceduralBranchScale(float* value);
    void SetProceduralBranchCharacter(int* value);
    void SetProceduralBranchParam38(int* value);
    void SetProceduralBranchParam48(int* value);
    void SetProceduralBranchAngle(float* value);
    void InvokeSlot8WithOffset2c(void** context);
};

void OGLProceduralBranch::SetProceduralCircularParam(int value) {
    circular = value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralDetailParam(int value) {
    detail = value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralDetailSubdivisions(int* value) {
    subdivisions = *value;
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
    smoothness = *value;
    float t = (float)(1.0 - *value);
    decay = t * t * t * t * 0.49f + 0.01f;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchPitch(float* value) {
    pitch = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchScale(float* value) {
    scale = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchCharacter(int* value) {
    iterations = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchParam38(int* value) {
    param38 = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchParam48(int* value) {
    param48 = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::SetProceduralBranchAngle(float* value) {
    angle = *value;
    needs_rebuild = 1;
}

void OGLProceduralBranch::InvokeSlot8WithOffset2c(void** context) {
    Slot8(context[11], 0);
}

void OGLTerrain::InvokeSlot8WithOffset2cAnd8(void** context) {
    Slot8(context[11], (int)context[2]);
}

void OGLProceduralElement::InvokeSlot8WithZeroFlag(void* object) {
    Slot8(object, 0);
}
