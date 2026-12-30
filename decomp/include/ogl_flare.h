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

#endif
