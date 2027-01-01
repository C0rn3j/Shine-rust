#ifndef SHINE_DECOMP_OGL_POLY_BLEND_H
#define SHINE_DECOMP_OGL_POLY_BLEND_H

#include "ogl_types.h"

struct OGLSpriteOrientBasis;
struct OGLPolyBlendSelf {
    uchar pad_00[0x18];
    float width, height;
    int orient_count;
    OGLSpriteOrientBasis* orients[16];
    int rgb_style, alpha_style, sprite_type;
    float rgb_decay_duration, alpha_decay_duration;
    float rgb_decay_start, rgb_decay_end, alpha_decay_start, alpha_decay_end;

    int ComputeSpritePositionAndColor(void* entity, float* pos, float* color);
    void EmitSpriteQuadVertices(void* entity, float* pos, uint color, float* offset);
    void PrepareBlendedPolygonRenderElement();
    void PrepareAnimatedBlendedPolygonRenderElement();
};
typedef char CheckPolyBlendSelfSize[sizeof(OGLPolyBlendSelf) == 0x88 ? 1 : -1];

#endif
