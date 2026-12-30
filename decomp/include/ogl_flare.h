#ifndef SHINE_DECOMP_OGL_FLARE_H
#define SHINE_DECOMP_OGL_FLARE_H

#include "ogl_shader_eval.h"

struct OGLLightFlareElement : OGLClientEffect {
    OGLEffector* flare_effector;
    int rgb_style_mode;
    float color_scale, fixed_color[4];
    int light_style_index;
    float offset;
    int emit_type;

    virtual void* EmitInstance(int, int, int);
    virtual int ParseParameters(OGLEffector*, char*);
    OGLLightFlareElement();
    virtual ~OGLLightFlareElement();
};
typedef char CheckLightFlareElement[sizeof(OGLLightFlareElement) == 64 ? 1 : -1];

struct OGLLightFlareInstance : OGLClientEffect {
    struct Occlusion {
        int frame;
        float transition;
        int visible, x, y;
        float depth, rgba[4];
        int reserved;
    } views[8];
    float color[4], normal[3];
    int light_style, secondary_light_style;
    float fade_start, fade_end;

    OGLLightFlareInstance() { kind = 11; active = 1; }
    virtual void QueueSurface(OGLBspSurfaceLightmap*);
    virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
    void ComputeDepthOccludedSpriteColor(float*);
    int QueueDepthTestedSpriteIfVisible(OGLSceneRenderEntry*, OGLLightFlareElement*);
};
typedef char CheckFlareSize[sizeof(OGLLightFlareInstance) == 420 ? 1 : -1];

#endif
